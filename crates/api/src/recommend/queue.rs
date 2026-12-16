//! 한 문장 추천 작업 대기열(Phase 32, ADR-0020). 사이트가 요청을 쌓고, 데스크톱 워커가 가져가 답을 올린다.
//! 사진 작업(`crate::jobs`)과 같은 풀 방식이라 데스크톱을 인터넷에 열지 않는다.

use serde::Serialize;
use sqlx::PgPool;

use crate::jobs::AfterFailure;
use crate::preview::new_preview_id;
use crate::recommend::parse::Recommendation;

/// 요청 문장의 최대 글자 수 (바이트가 아니라 글자로 센다)
pub const MAX_REQUEST_CHARS: usize = 200;
/// IP 하나가 최근 24시간에 보낼 수 있는 추천 요청 수 (미리보기 한도와 따로 센다)
pub const IP_RECOMMEND_LIMIT: i64 = 30;
/// 요청 문장을 받은 뒤 이 날수가 지나면 지운다(개인정보가 섞일 수 있어서)
pub const REQUEST_KEEP_DAYS: i32 = 7;
/// 가져간 뒤 이 시간(분)이 지나도 답이 없으면 워커가 죽은 것으로 보고 다시 내준다 (측정한 가장 긴 추천이 44초)
pub const RECOMMEND_CLAIM_TIMEOUT_MINUTES: i32 = 2;
/// 한 작업을 가져갈 수 있는 최대 횟수 (사람이 화면 앞에서 기다리는 짧은 일이라 사진보다 적다)
pub const RECOMMEND_MAX_ATTEMPTS: i16 = 2;
/// 이보다 오래 기다린 작업은 하지 않고 포기한다 (데스크톱이 늦게 켜지면 요청한 사람은 이미 떠났다)
pub const RECOMMEND_STALE_MINUTES: i32 = 10;

#[derive(Debug, thiserror::Error)]
pub enum QueueError {
    #[error("요청 문장이 비어 있다")]
    Empty,
    #[error("요청 문장이 {MAX_REQUEST_CHARS}자를 넘는다")]
    TooLong,
    #[error("이 IP의 최근 24시간 추천 한도({IP_RECOMMEND_LIMIT}개)를 넘었다")]
    IpLimit,
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

/// 추천 요청을 대기 작업으로 쌓고 작업 id를 돌려준다. 앞뒤 공백은 지운다.
/// IP를 알면 IP당 한도를 보고 기록한다. 24시간 지난 IP 기록과 7일 지난 요청 문장은 이때 지운다
pub async fn create_recommend_job(
    pool: &PgPool,
    request: &str,
    ip: Option<&str>,
) -> Result<String, QueueError> {
    let request = request.trim();
    if request.is_empty() {
        return Err(QueueError::Empty);
    }
    // .len()은 바이트 수라 한글은 3배로 센다. chars()로 글자를 하나씩 센다
    if request.chars().count() > MAX_REQUEST_CHARS {
        return Err(QueueError::TooLong);
    }

    let mut tx = pool.begin().await?;
    if let Some(ip) = ip {
        let from_ip: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM recommend_requests
             WHERE ip = $1 AND created_at > now() - interval '24 hours'",
        )
        .bind(ip)
        .fetch_one(&mut *tx)
        .await?;
        if from_ip >= IP_RECOMMEND_LIMIT {
            return Err(QueueError::IpLimit);
        }
        sqlx::query("INSERT INTO recommend_requests (ip) VALUES ($1)")
            .bind(ip)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM recommend_requests WHERE created_at <= now() - interval '24 hours'",
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE recommend_jobs SET request = NULL
         WHERE request IS NOT NULL AND created_at <= now() - make_interval(days => $1)",
    )
    .bind(REQUEST_KEEP_DAYS)
    .execute(&mut *tx)
    .await?;
    // id가 겹칠 확률은 10^-17 정도라 다시 뽑지 않는다(겹치면 DB 에러로 끝난다)
    let id = new_preview_id();
    sqlx::query("INSERT INTO recommend_jobs (id, request) VALUES ($1, $2)")
        .bind(&id)
        .bind(request)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

/// 워커에게 내주는 추천 작업
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaimedRecommend {
    pub id: String,
    pub request: String,
    /// 이번이 몇 번째 시도인가 (1부터)
    pub attempt: i16,
}

/// 기다리는 추천 작업 하나를 running으로 바꿔 내준다. 없으면 None.
/// 오래 기다린 것부터 내주고, 여러 워커가 동시에 불러도 같은 작업을 받지 않는다
pub async fn claim_recommend_job(pool: &PgPool) -> Result<Option<ClaimedRecommend>, sqlx::Error> {
    // 1. 너무 오래 기다린 작업은 하지 않는다. 워커가 가져간 채 멈춘 작업(running)도 다시 내주지 않는다
    sqlx::query(
        "UPDATE recommend_jobs
         SET status = 'failed', finished_at = now(), error = '너무 오래 기다려서 하지 않았다'
         WHERE status IN ('queued', 'running') AND created_at < now() - make_interval(mins => $1)",
    )
    .bind(RECOMMEND_STALE_MINUTES)
    .execute(pool)
    .await?;

    // 2. 오래 소식이 없는데 시도 횟수도 다 쓴 작업은 포기한다
    sqlx::query(
        "UPDATE recommend_jobs
         SET status = 'failed', finished_at = now(),
             error = '워커가 제한 시간 안에 끝내지 못했다 (' || attempts || '번 시도)'
         WHERE status = 'running'
           AND claimed_at < now() - make_interval(mins => $1)
           AND attempts >= $2",
    )
    .bind(RECOMMEND_CLAIM_TIMEOUT_MINUTES)
    .bind(RECOMMEND_MAX_ATTEMPTS)
    .execute(pool)
    .await?;

    // 3. 대기 중이거나 오래 소식이 없는 작업 중 가장 오래된 것 하나를 running으로.
    // FOR UPDATE SKIP LOCKED: 다른 워커가 잠근 행은 건너뛴다(사진 작업과 같은 패턴)
    let row: Option<(String, Option<String>, i16)> = sqlx::query_as(
        "UPDATE recommend_jobs
         SET status = 'running', attempts = attempts + 1, claimed_at = now()
         WHERE id = (
             SELECT id FROM recommend_jobs
             WHERE status = 'queued'
                OR (status = 'running' AND claimed_at < now() - make_interval(mins => $1))
             ORDER BY created_at, id
             LIMIT 1
             FOR UPDATE SKIP LOCKED
         )
         RETURNING id, request, attempts",
    )
    .bind(RECOMMEND_CLAIM_TIMEOUT_MINUTES)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(id, request, attempt)| ClaimedRecommend {
        id,
        // 문장은 7일 뒤에야 지우고, 10분 넘은 작업은 위에서 모두 포기했으니 여기서는 항상 있다
        request: request.expect("10분 안의 작업은 요청 문장이 있다"),
        attempt,
    }))
}

/// 답을 올려 작업을 끝낸다. running인 작업만 끝낼 수 있다(아니면 false).
/// answer 칸에는 {"input": 꽃다발 입력, "reason": 고른 이유}를 저장한다
pub async fn complete_recommend_job(
    pool: &PgPool,
    id: &str,
    rec: &Recommendation,
    answer_no: u8,
    model: &str,
    duration_ms: u64,
) -> Result<bool, sqlx::Error> {
    let answer = serde_json::json!({ "input": rec.input, "reason": rec.reason });
    let done = sqlx::query(
        "UPDATE recommend_jobs
         SET status = 'done', answer = $2, answer_no = $3, model = $4, duration_ms = $5,
             error = NULL, finished_at = now()
         WHERE id = $1 AND status = 'running'",
    )
    .bind(id)
    .bind(answer)
    .bind(i16::from(answer_no))
    .bind(model)
    // 추천 한 번은 길어야 수십 초라 i32(약 24일)를 넘지 않는다. 넘으면 끝까지로 자른다
    .bind(i32::try_from(duration_ms).unwrap_or(i32::MAX))
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// 실패를 알린다. 시도가 남았으면 다시 대기(Some(Queued)), 다 썼으면 포기(Some(Failed)).
/// running인 작업이 아니면 None
pub async fn fail_recommend_job(
    pool: &PgPool,
    id: &str,
    error: &str,
) -> Result<Option<AfterFailure>, sqlx::Error> {
    // attempts는 가져갈 때 이미 올렸으므로, 지금 값이 최대면 이번이 마지막 시도였다
    let status: Option<String> = sqlx::query_scalar(
        "UPDATE recommend_jobs
         SET status = CASE WHEN attempts >= $3 THEN 'failed' ELSE 'queued' END,
             error = $2,
             finished_at = CASE WHEN attempts >= $3 THEN now() END
         WHERE id = $1 AND status = 'running'
         RETURNING status",
    )
    .bind(id)
    .bind(error)
    .bind(RECOMMEND_MAX_ATTEMPTS)
    .fetch_optional(pool)
    .await?;
    Ok(status.map(|s| match s.as_str() {
        "queued" => AfterFailure::Queued,
        "failed" => AfterFailure::Failed,
        other => unreachable!("CASE가 만들 수 없는 상태: {other}"),
    }))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};

    async fn status(pool: &PgPool, id: &str) -> (String, i16, Option<String>) {
        sqlx::query_as("SELECT status, attempts, error FROM recommend_jobs WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    // created_at 또는 claimed_at을 minutes분 전으로 옮긴다
    // (sqlx는 format!으로 만든 SQL을 막아서 칸마다 정해진 문장을 고른다)
    async fn shift(pool: &PgPool, id: &str, column: &str, minutes: i32) {
        let sql = match column {
            "created_at" => {
                "UPDATE recommend_jobs SET created_at = now() - make_interval(mins => $2) WHERE id = $1"
            }
            "claimed_at" => {
                "UPDATE recommend_jobs SET claimed_at = now() - make_interval(mins => $2) WHERE id = $1"
            }
            other => panic!("모르는 칸: {other}"),
        };
        sqlx::query(sql)
            .bind(id)
            .bind(minutes)
            .execute(pool)
            .await
            .unwrap();
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_request_becomes_a_queued_job(pool: PgPool) {
        let id = create_recommend_job(&pool, "  엄마 생신, 3만 원 안쪽  ", None)
            .await
            .unwrap();
        let (request, status): (Option<String>, String) =
            sqlx::query_as("SELECT request, status FROM recommend_jobs WHERE id = $1")
                .bind(&id)
                .fetch_one(&pool)
                .await
                .unwrap();
        // 앞뒤 공백은 지운다
        assert_eq!(request.as_deref(), Some("엄마 생신, 3만 원 안쪽"));
        assert_eq!(status, "queued");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_empty_request_is_refused(pool: PgPool) {
        assert!(matches!(
            create_recommend_job(&pool, "   ", None).await,
            Err(QueueError::Empty)
        ));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_request_over_200_characters_is_refused(pool: PgPool) {
        // 글자 수로 센다(한글 한 글자 = 3바이트라 바이트로 세면 안 된다)
        assert!(
            create_recommend_job(&pool, &"꽃".repeat(200), None)
                .await
                .is_ok()
        );
        assert!(matches!(
            create_recommend_job(&pool, &"꽃".repeat(201), None).await,
            Err(QueueError::TooLong)
        ));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn one_ip_gets_30_requests_a_day(pool: PgPool) {
        for _ in 0..30 {
            create_recommend_job(&pool, "장미", Some("1.2.3.4"))
                .await
                .unwrap();
        }
        assert!(matches!(
            create_recommend_job(&pool, "장미", Some("1.2.3.4")).await,
            Err(QueueError::IpLimit)
        ));
        // 다른 IP와 IP를 모르는 요청은 그대로 된다
        assert!(
            create_recommend_job(&pool, "장미", Some("5.6.7.8"))
                .await
                .is_ok()
        );
        assert!(create_recommend_job(&pool, "장미", None).await.is_ok());
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn ip_rows_older_than_a_day_do_not_count_and_are_removed(pool: PgPool) {
        for _ in 0..30 {
            create_recommend_job(&pool, "장미", Some("1.2.3.4"))
                .await
                .unwrap();
        }
        sqlx::query("UPDATE recommend_requests SET created_at = now() - interval '25 hours'")
            .execute(&pool)
            .await
            .unwrap();
        create_recommend_job(&pool, "장미", Some("1.2.3.4"))
            .await
            .unwrap();
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM recommend_requests")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(rows, 1);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn request_text_is_erased_7_days_after_it_was_sent(pool: PgPool) {
        let old = create_recommend_job(&pool, "오래된 요청", None)
            .await
            .unwrap();
        let recent = create_recommend_job(&pool, "최근 요청", None)
            .await
            .unwrap();
        let age = |id: String, days: i32| {
            let pool = pool.clone();
            async move {
                sqlx::query(
                    "UPDATE recommend_jobs SET created_at = now() - make_interval(days => $2)
                     WHERE id = $1",
                )
                .bind(id)
                .bind(days)
                .execute(&pool)
                .await
                .unwrap();
            }
        };
        age(old.clone(), 8).await;
        age(recent.clone(), 6).await;

        // 새 요청이 들어올 때 지운다
        create_recommend_job(&pool, "새 요청", None).await.unwrap();

        let text = |id: String| {
            let pool = pool.clone();
            async move {
                sqlx::query_scalar::<_, Option<String>>(
                    "SELECT request FROM recommend_jobs WHERE id = $1",
                )
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap()
            }
        };
        assert_eq!(text(old).await, None);
        assert_eq!(text(recent).await.as_deref(), Some("최근 요청"));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn nothing_waiting_gives_none(pool: PgPool) {
        assert_eq!(claim_recommend_job(&pool).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn gives_the_oldest_waiting_job_once(pool: PgPool) {
        let first = create_recommend_job(&pool, "첫 요청", None).await.unwrap();
        // 같은 시각이면 순서가 흔들리지 않게 1분 앞으로
        shift(&pool, &first, "created_at", 1).await;
        let second = create_recommend_job(&pool, "둘째 요청", None)
            .await
            .unwrap();

        assert_eq!(
            claim_recommend_job(&pool).await.unwrap(),
            Some(ClaimedRecommend {
                id: first.clone(),
                request: "첫 요청".into(),
                attempt: 1,
            })
        );
        assert_eq!(status(&pool, &first).await, ("running".into(), 1, None));
        // 방금 가져간 작업은 다시 내주지 않는다
        assert_eq!(
            claim_recommend_job(&pool).await.unwrap().unwrap().id,
            second
        );
        assert_eq!(claim_recommend_job(&pool).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_job_silent_for_2_minutes_is_given_again(pool: PgPool) {
        let id = create_recommend_job(&pool, "장미", None).await.unwrap();
        claim_recommend_job(&pool).await.unwrap();
        shift(&pool, &id, "claimed_at", 1).await;
        // 1분은 아직 기다린다
        assert_eq!(claim_recommend_job(&pool).await.unwrap(), None);
        shift(&pool, &id, "claimed_at", 3).await;
        assert_eq!(
            claim_recommend_job(&pool).await.unwrap().unwrap().attempt,
            2
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_job_silent_after_its_last_attempt_fails(pool: PgPool) {
        let id = create_recommend_job(&pool, "장미", None).await.unwrap();
        for _ in 0..RECOMMEND_MAX_ATTEMPTS {
            claim_recommend_job(&pool).await.unwrap().unwrap();
            shift(&pool, &id, "claimed_at", 3).await;
        }
        assert_eq!(claim_recommend_job(&pool).await.unwrap(), None);
        let (state, attempts, error) = status(&pool, &id).await;
        assert_eq!((state.as_str(), attempts), ("failed", 2));
        assert!(error.unwrap().contains("제한 시간"));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_job_waiting_over_10_minutes_is_given_up(pool: PgPool) {
        // 데스크톱이 꺼져 있다 켜졌을 때, 사람이 이미 떠난 오래된 요청은 하지 않는다
        let old = create_recommend_job(&pool, "오래된 요청", None)
            .await
            .unwrap();
        shift(&pool, &old, "created_at", 11).await;
        let fresh = create_recommend_job(&pool, "새 요청", None).await.unwrap();

        assert_eq!(claim_recommend_job(&pool).await.unwrap().unwrap().id, fresh);
        let (state, attempts, error) = status(&pool, &old).await;
        assert_eq!((state.as_str(), attempts), ("failed", 0));
        assert!(error.unwrap().contains("너무 오래"));
    }

    pub(crate) fn roses() -> Recommendation {
        Recommendation {
            input: BouquetInput {
                shape: Shape::Round,
                size: Some(Size::S),
                wrapping: "kraft".into(),
                items: vec![ItemInput {
                    flower: "rose".into(),
                    color: "red".into(),
                    stems: 5,
                }],
            },
            reason: "고백에는 빨간 장미".into(),
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_running_job_is_completed_with_its_answer(pool: PgPool) {
        let id = create_recommend_job(&pool, "고백할 때 줄 장미", None)
            .await
            .unwrap();
        claim_recommend_job(&pool).await.unwrap();

        assert!(
            complete_recommend_job(&pool, &id, &roses(), 2, "qwen3-vl:8b-instruct", 8_400)
                .await
                .unwrap()
        );

        let (state, answer, answer_no, model, duration_ms, finished): (
            String,
            serde_json::Value,
            i16,
            String,
            i32,
            bool,
        ) = sqlx::query_as(
            "SELECT status, answer, answer_no, model, duration_ms, finished_at IS NOT NULL
             FROM recommend_jobs WHERE id = $1",
        )
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(state, "done");
        assert_eq!(answer["reason"], "고백에는 빨간 장미");
        assert_eq!(answer["input"]["items"][0]["flower"], "rose");
        assert_eq!(
            (answer_no, model.as_str(), duration_ms, finished),
            (2, "qwen3-vl:8b-instruct", 8_400, true)
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn only_a_running_job_can_be_completed(pool: PgPool) {
        let id = create_recommend_job(&pool, "장미", None).await.unwrap();
        // 아직 가져가지 않은 작업
        assert!(
            !complete_recommend_job(&pool, &id, &roses(), 1, "m", 1)
                .await
                .unwrap()
        );
        // 이미 끝난 작업
        claim_recommend_job(&pool).await.unwrap();
        assert!(
            complete_recommend_job(&pool, &id, &roses(), 1, "m", 1)
                .await
                .unwrap()
        );
        assert!(
            !complete_recommend_job(&pool, &id, &roses(), 1, "m", 1)
                .await
                .unwrap()
        );
        // 없는 작업
        assert!(
            !complete_recommend_job(&pool, "nope", &roses(), 1, "m", 1)
                .await
                .unwrap()
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_failure_with_attempts_left_waits_again(pool: PgPool) {
        let id = create_recommend_job(&pool, "장미", None).await.unwrap();
        claim_recommend_job(&pool).await.unwrap();
        assert_eq!(
            fail_recommend_job(&pool, &id, "Ollama에 묻지 못했다")
                .await
                .unwrap(),
            Some(AfterFailure::Queued)
        );
        assert_eq!(
            status(&pool, &id).await,
            ("queued".into(), 1, Some("Ollama에 묻지 못했다".into()))
        );
        // 다시 가져갈 수 있다
        assert_eq!(
            claim_recommend_job(&pool).await.unwrap().unwrap().attempt,
            2
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_failure_on_the_last_attempt_gives_up(pool: PgPool) {
        let id = create_recommend_job(&pool, "장미", None).await.unwrap();
        claim_recommend_job(&pool).await.unwrap();
        fail_recommend_job(&pool, &id, "첫 실패").await.unwrap();
        claim_recommend_job(&pool).await.unwrap();
        assert_eq!(
            fail_recommend_job(&pool, &id, "둘째 실패").await.unwrap(),
            Some(AfterFailure::Failed)
        );
        assert_eq!(
            status(&pool, &id).await,
            ("failed".into(), 2, Some("둘째 실패".into()))
        );
        assert_eq!(claim_recommend_job(&pool).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn only_a_running_job_can_fail(pool: PgPool) {
        let id = create_recommend_job(&pool, "장미", None).await.unwrap();
        assert_eq!(fail_recommend_job(&pool, &id, "x").await.unwrap(), None);
        assert_eq!(fail_recommend_job(&pool, "nope", "x").await.unwrap(), None);
    }
}

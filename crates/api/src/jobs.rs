//! 사진화 작업 대기열. 데스크톱 AI 워커가 작업을 가져가고(claim), 사진을 올리거나 실패를 알린다.
//! 워커가 API에 접속하는 풀 방식이라 데스크톱을 인터넷에 열지 않는다(ADR-0002).

use bouquet_core::input::BouquetInput;
use serde::Serialize;
use sqlx::PgPool;
use sqlx::types::Json as SqlJson;

/// 한 작업을 가져갈 수 있는 최대 횟수. 이만큼 실패하면 포기(failed)
pub const MAX_ATTEMPTS: i16 = 3;
/// 가져간 뒤 이 시간(분)이 지나도 끝나지 않으면 워커가 죽은 것으로 보고 다시 내준다.
/// 사진화는 장당 약 1분이라 넉넉하게
pub const CLAIM_TIMEOUT_MINUTES: i32 = 10;

/// 워커에게 내주는 작업
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaimedJob {
    pub preview_id: String,
    pub input: BouquetInput,
    pub seed: u32,
    /// 이번이 몇 번째 시도인가 (1부터)
    pub attempt: i16,
    pub guide_url: String,
}

/// 가장 오래 기다린 작업 하나를 running으로 바꿔 내준다. 없으면 None.
/// 여러 워커가 동시에 불러도 같은 작업을 받지 않는다
pub async fn claim_job(pool: &PgPool) -> Result<Option<ClaimedJob>, sqlx::Error> {
    // 1. 오래 소식이 없는데 시도 횟수도 다 쓴 작업은 포기한다
    sqlx::query(
        "UPDATE photo_jobs
         SET status = 'failed', finished_at = now(),
             error = '워커가 제한 시간 안에 끝내지 못했다 (' || attempts || '번 시도)'
         WHERE status = 'running'
           AND claimed_at < now() - make_interval(mins => $1)
           AND attempts >= $2",
    )
    .bind(CLAIM_TIMEOUT_MINUTES)
    .bind(MAX_ATTEMPTS)
    .execute(pool)
    .await?;

    // 2. 대기 중이거나 오래 소식이 없는 작업 중 가장 오래된 것 하나를 running으로.
    // FOR UPDATE SKIP LOCKED: 고른 행을 잠그고, 다른 워커가 이미 잠근 행은 건너뛴다.
    // 그래서 동시에 불러도 같은 작업을 두 워커가 받지 않는다(Postgres로 만드는 작업 대기열의 기본 패턴)
    let row: Option<(String, i16, SqlJson<BouquetInput>, i64)> = sqlx::query_as(
        "WITH claimed AS (
             UPDATE photo_jobs
             SET status = 'running', attempts = attempts + 1, claimed_at = now()
             WHERE preview_id = (
                 SELECT preview_id FROM photo_jobs
                 WHERE status = 'queued'
                    OR (status = 'running' AND claimed_at < now() - make_interval(mins => $1))
                 ORDER BY created_at, preview_id
                 LIMIT 1
                 FOR UPDATE SKIP LOCKED
             )
             RETURNING preview_id, attempts
         )
         SELECT c.preview_id, c.attempts, p.input, p.seed
         FROM claimed c JOIN previews p ON p.id = c.preview_id",
    )
    .bind(CLAIM_TIMEOUT_MINUTES)
    .fetch_optional(pool)
    .await?;

    Ok(
        row.map(|(preview_id, attempt, SqlJson(input), seed)| ClaimedJob {
            guide_url: format!("/api/previews/{preview_id}/guide.png"),
            preview_id,
            input,
            seed: u32::try_from(seed).expect("0 ~ 2^32-1 (CHECK)"),
            attempt,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::create_preview;
    use crate::routes::AppState;
    use crate::test_support::test_state;
    use bouquet_core::input::{ItemInput, Shape, Size};

    fn roses() -> BouquetInput {
        BouquetInput {
            shape: Shape::Round,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items: vec![ItemInput {
                flower: "rose".into(),
                color: "red".into(),
                stems: 10,
            }],
        }
    }

    // seed마다 다른 미리보기(와 작업)를 하나씩 만든다
    async fn preview(state: &AppState, seed: u32) -> String {
        create_preview(state, roses(), seed, 5).await.unwrap().id
    }

    async fn status(pool: &PgPool, id: &str) -> (String, i16, Option<String>) {
        sqlx::query_as("SELECT status, attempts, error FROM photo_jobs WHERE preview_id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    // 가져간 시각을 minutes분 전으로 돌린다 (워커가 그동안 소식이 없었던 것처럼)
    async fn claimed_ago(pool: &PgPool, id: &str, minutes: i32) {
        sqlx::query(
            "UPDATE photo_jobs SET claimed_at = now() - make_interval(mins => $2)
             WHERE preview_id = $1",
        )
        .bind(id)
        .bind(minutes)
        .execute(pool)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn nothing_to_do_gives_none(pool: PgPool) {
        test_state(pool.clone()).await;
        assert_eq!(claim_job(&pool).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn gives_the_oldest_waiting_job_once(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let first = preview(&state, 1).await;
        let second = preview(&state, 2).await;

        let job = claim_job(&pool).await.unwrap().unwrap();
        assert_eq!(
            job,
            ClaimedJob {
                preview_id: first.clone(),
                input: roses(),
                seed: 1,
                attempt: 1,
                guide_url: format!("/api/previews/{first}/guide.png"),
            }
        );
        assert_eq!(status(&pool, &first).await, ("running".into(), 1, None));

        // 방금 가져간 작업은 다시 내주지 않는다
        assert_eq!(claim_job(&pool).await.unwrap().unwrap().preview_id, second);
        assert_eq!(claim_job(&pool).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_job_silent_for_too_long_is_given_again(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool).await.unwrap().unwrap();

        claimed_ago(&pool, &id, CLAIM_TIMEOUT_MINUTES - 1).await;
        assert_eq!(claim_job(&pool).await.unwrap(), None, "아직 기다린다");

        claimed_ago(&pool, &id, CLAIM_TIMEOUT_MINUTES + 1).await;
        let again = claim_job(&pool).await.unwrap().unwrap();
        assert_eq!((again.preview_id, again.attempt), (id, 2));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_silent_job_out_of_attempts_is_given_up(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        for _ in 0..MAX_ATTEMPTS {
            claim_job(&pool).await.unwrap().unwrap();
            claimed_ago(&pool, &id, CLAIM_TIMEOUT_MINUTES + 1).await;
        }
        assert_eq!(claim_job(&pool).await.unwrap(), None);
        let (state_name, attempts, error) = status(&pool, &id).await;
        assert_eq!((state_name.as_str(), attempts), ("failed", MAX_ATTEMPTS));
        assert!(error.is_some());
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn workers_asking_at_once_get_different_jobs(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        preview(&state, 1).await;
        preview(&state, 2).await;
        let (a, b) = tokio::join!(claim_job(&pool), claim_job(&pool));
        let (a, b) = (a.unwrap().unwrap(), b.unwrap().unwrap());
        assert_ne!(a.preview_id, b.preview_id);
    }
}

//! 한 문장 추천 작업 대기열(Phase 32, ADR-0020). 사이트가 요청을 쌓고, 데스크톱 워커가 가져가 답을 올린다.
//! 사진 작업(`crate::jobs`)과 같은 풀 방식이라 데스크톱을 인터넷에 열지 않는다.

use sqlx::PgPool;

use crate::preview::new_preview_id;

/// 요청 문장의 최대 글자 수 (바이트가 아니라 글자로 센다)
pub const MAX_REQUEST_CHARS: usize = 200;
/// IP 하나가 최근 24시간에 보낼 수 있는 추천 요청 수 (미리보기 한도와 따로 센다)
pub const IP_RECOMMEND_LIMIT: i64 = 30;
/// 요청 문장을 받은 뒤 이 날수가 지나면 지운다(개인정보가 섞일 수 있어서)
pub const REQUEST_KEEP_DAYS: i32 = 7;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}

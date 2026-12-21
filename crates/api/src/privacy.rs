//! 기한이 지난 개인정보 지우기(Phase 36). 개인정보 안내의 약속: IP는 24시간, 한 문장 추천에 쓴 문장은 7일.
//! 새 요청이 들어올 때도 지우지만(preview.rs, recommend/queue.rs), 요청이 한동안 없으면 그때까지 남는다.
//! 그래서 매시간 운영 점검(`GET /api/ops/status`)이 이 함수를 부른다.

use serde::Serialize;
use sqlx::PgPool;

use crate::recommend::queue::REQUEST_KEEP_DAYS;

/// 지운 줄 수. 운영 점검 결과에 그대로 실린다(숫자만, 개인정보 없음)
// Default: 모든 필드가 0인 값을 `Erased::default()`로 만들 수 있게 한다
#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Erased {
    /// 사진 미리보기 요청 IP(`preview_requests`)
    pub preview_ips: u64,
    /// 한 문장 추천 요청 IP(`recommend_requests`)
    pub recommend_ips: u64,
    /// 한 문장 추천에 쓴 문장(`recommend_jobs.request`를 NULL로)
    pub recommend_texts: u64,
}

/// 24시간 지난 IP 기록과 7일 지난 추천 문장을 지운다
pub async fn erase_expired(pool: &PgPool) -> Result<Erased, sqlx::Error> {
    // 기준은 요청 때 지우는 코드와 같다(24시간이 지났거나 꼭 24시간이면 지운다).
    // rows_affected(): DELETE·UPDATE가 바꾼 줄 수
    let preview_ips =
        sqlx::query("DELETE FROM preview_requests WHERE created_at <= now() - interval '24 hours'")
            .execute(pool)
            .await?
            .rows_affected();
    let recommend_ips = sqlx::query(
        "DELETE FROM recommend_requests WHERE created_at <= now() - interval '24 hours'",
    )
    .execute(pool)
    .await?
    .rows_affected();
    let recommend_texts = sqlx::query(
        "UPDATE recommend_jobs SET request = NULL
         WHERE request IS NOT NULL AND created_at <= now() - make_interval(days => $1)",
    )
    .bind(REQUEST_KEEP_DAYS)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(Erased {
        preview_ips,
        recommend_ips,
        recommend_texts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // IP 기록 한 줄을 hours_ago시간 전으로 넣는다(table: preview_requests 또는 recommend_requests)
    async fn ip_row(pool: &PgPool, table: &str, hours_ago: i32) {
        // 표 이름은 바인딩할 수 없고, sqlx는 만든 문자열 SQL을 막는다(주입 방지). 그래서 표마다 고정 SQL을 고른다
        let sql = match table {
            "preview_requests" => {
                "INSERT INTO preview_requests (ip, created_at) VALUES ('203.0.113.7', now() - make_interval(hours => $1))"
            }
            "recommend_requests" => {
                "INSERT INTO recommend_requests (ip, created_at) VALUES ('203.0.113.7', now() - make_interval(hours => $1))"
            }
            _ => unreachable!("{table}"),
        };
        sqlx::query(sql)
            .bind(hours_ago)
            .execute(pool)
            .await
            .unwrap();
    }

    // 답이 있는 추천 작업 하나를 days_ago일 전으로 넣는다. request: 사용자가 쓴 문장(이미 지워졌으면 None)
    async fn recommend_job(pool: &PgPool, id: &str, request: Option<&str>, days_ago: i32) {
        sqlx::query(
            "INSERT INTO recommend_jobs (id, request, status, answer, created_at, finished_at)
             VALUES ($1, $2, 'done', '{}', now() - make_interval(days => $3), now())",
        )
        .bind(id)
        .bind(request)
        .bind(days_ago)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn count(pool: &PgPool, table: &str) -> i64 {
        let sql = match table {
            "preview_requests" => "SELECT count(*) FROM preview_requests",
            "recommend_requests" => "SELECT count(*) FROM recommend_requests",
            _ => unreachable!("{table}"),
        };
        sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
    }

    // (사용자가 쓴 문장, 답이 있나)
    async fn job_row(pool: &PgPool, id: &str) -> (Option<String>, bool) {
        sqlx::query_as("SELECT request, answer IS NOT NULL FROM recommend_jobs WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn ips_older_than_a_day_and_texts_older_than_a_week_are_erased(pool: PgPool) {
        ip_row(&pool, "preview_requests", 25).await;
        ip_row(&pool, "recommend_requests", 25).await;
        recommend_job(&pool, "Recomm0001", Some("엄마 생신 꽃"), 8).await;

        let erased = erase_expired(&pool).await.unwrap();
        assert_eq!(
            erased,
            Erased {
                preview_ips: 1,
                recommend_ips: 1,
                recommend_texts: 1
            }
        );
        // 표가 비고, 문장만 지워지며 추천 답은 남는다
        assert_eq!(count(&pool, "preview_requests").await, 0);
        assert_eq!(count(&pool, "recommend_requests").await, 0);
        assert_eq!(job_row(&pool, "Recomm0001").await, (None, true));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn newer_records_are_kept(pool: PgPool) {
        ip_row(&pool, "preview_requests", 23).await;
        ip_row(&pool, "recommend_requests", 23).await;
        recommend_job(&pool, "Recomm0001", Some("엄마 생신 꽃"), 6).await;

        assert_eq!(erase_expired(&pool).await.unwrap(), Erased::default());
        assert_eq!(count(&pool, "preview_requests").await, 1);
        assert_eq!(count(&pool, "recommend_requests").await, 1);
        assert_eq!(
            job_row(&pool, "Recomm0001").await.0.as_deref(),
            Some("엄마 생신 꽃")
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_already_erased_text_is_not_counted_again(pool: PgPool) {
        recommend_job(&pool, "Recomm0001", None, 8).await;
        assert_eq!(erase_expired(&pool).await.unwrap().recommend_texts, 0);
    }
}

//! 운영 상태(Phase 21, ADR-0013). 매시간 GitHub Actions가 `GET /api/ops/status`를 부르고,
//! `ok`가 false면 워크플로가 실패해 GitHub가 메일을 보낸다. 개인정보 없이 숫자만 돌려준다.

use axum::Json;
use axum::extract::State;
use serde::Serialize;
use sqlx::PgPool;

use crate::error::ApiError;
use crate::privacy::{Erased, erase_expired};
use crate::routes::AppState;

/// 이 시간 안에 실패한 사진 작업이 있으면 문제로 본다
pub const FAILED_WINDOW_MINUTES: i32 = 60;
/// 이보다 오래 끝나지 않은(대기·만드는 중) 사진 작업이 있으면 문제로 본다. 보통 사진은 2~3분 걸린다
pub const STUCK_MINUTES: i32 = 30;

#[derive(Debug, Serialize, PartialEq)]
pub struct OpsStatus {
    pub ok: bool,
    /// 지난 FAILED_WINDOW_MINUTES분 동안 실패한 사진 작업 수
    pub failed_recently: i64,
    /// 끝나지 않은 사진 작업 중 가장 오래 기다린 것이 몇 분째인가. 없으면 None
    pub oldest_unfinished_minutes: Option<i64>,
    /// 사람이 읽을 문제 설명. ok면 비어 있다
    pub problems: Vec<String>,
}

/// 사진 작업 표를 보고 지금 상태를 정한다
pub async fn status(pool: &PgPool) -> Result<OpsStatus, sqlx::Error> {
    // 한 번에 두 숫자를 센다. FILTER: 조건에 맞는 행만 세는 집계(count에 WHERE를 붙인 것과 같다).
    // 기다린 시간은 작업이 생긴 때부터 잰다(다시 시도해도 사용자는 처음부터 기다리고 있다)
    let (failed_recently, oldest_unfinished_minutes): (i64, Option<i64>) = sqlx::query_as(
        "SELECT
             count(*) FILTER (WHERE status = 'failed'
                                AND finished_at > now() - make_interval(mins => $1)),
             floor(extract(epoch FROM now() - min(created_at)
                                FILTER (WHERE status IN ('queued', 'running'))) / 60)::bigint
         FROM photo_jobs",
    )
    .bind(FAILED_WINDOW_MINUTES)
    .fetch_one(pool)
    .await?;

    let mut problems = Vec::new();
    if failed_recently > 0 {
        problems.push(format!(
            "지난 {FAILED_WINDOW_MINUTES}분 동안 사진 작업 {failed_recently}개가 실패했다"
        ));
    }
    // if let ... && ...: 값이 있을 때만 꺼내 조건까지 한 번에 본다(let chain)
    if let Some(minutes) = oldest_unfinished_minutes
        && minutes >= i64::from(STUCK_MINUTES)
    {
        problems.push(format!("사진 작업 하나가 {minutes}분째 끝나지 않았다"));
    }
    Ok(OpsStatus {
        ok: problems.is_empty(),
        failed_recently,
        oldest_unfinished_minutes,
        problems,
    })
}

/// `GET /api/ops/status`의 응답: 상태와, 이번에 지운 기한 지난 개인정보 줄 수
#[derive(Debug, Serialize)]
pub struct OpsResponse {
    // flatten: OpsStatus의 필드(ok, problems 등)를 따로 묶지 않고 이 JSON의 맨 위에 그대로 펼친다
    #[serde(flatten)]
    pub status: OpsStatus,
    pub erased: Erased,
}

/// GET /api/ops/status. 매시간 불리므로 기한 지난 개인정보도 여기서 지운다(Phase 36)
pub async fn get_status(State(state): State<AppState>) -> Result<Json<OpsResponse>, ApiError> {
    let erased = erase_expired(&state.pool).await?;
    let status = status(&state.pool).await?;
    Ok(Json(OpsResponse { status, erased }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // 미리보기 하나와 그 정면 사진 작업 하나를 넣는다. minutes_ago: 작업이 몇 분 전에 생겼나(실패면 몇 분 전에 끝났나)
    async fn job(pool: &PgPool, id: &str, status: &str, minutes_ago: i32) {
        sqlx::query(
            "INSERT INTO previews (id, input, seed, engine_version, scene, guide_png)
             VALUES ($1, jsonb_build_object('id', $1), 1, 'test', '{}', '\\x89')",
        )
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO photo_jobs (preview_id, status, attempts, claimed_at, error, created_at, finished_at)
             VALUES ($1, $2, 1, now() - make_interval(mins => $3), 'x',
                     now() - make_interval(mins => $3),
                     CASE WHEN $2 = 'failed' THEN now() - make_interval(mins => $3) END)",
        )
        .bind(id)
        .bind(status)
        .bind(minutes_ago)
        .execute(pool)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn with_no_jobs_everything_is_ok(pool: PgPool) {
        let s = status(&pool).await.unwrap();
        assert_eq!(
            s,
            OpsStatus {
                ok: true,
                failed_recently: 0,
                oldest_unfinished_minutes: None,
                problems: vec![],
            }
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_recent_failure_is_a_problem(pool: PgPool) {
        // 오늘 403 장애: 사진이 모두 failed가 됐다
        job(&pool, "Failed0001", "failed", 10).await;
        job(&pool, "Failed0002", "failed", 50).await;
        let s = status(&pool).await.unwrap();
        assert!(!s.ok);
        assert_eq!(s.failed_recently, 2);
        assert_eq!(s.problems.len(), 1, "{:?}", s.problems);
        assert!(s.problems[0].contains('2'), "{:?}", s.problems);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_old_failure_is_not_alerted_again(pool: PgPool) {
        job(&pool, "Failed0001", "failed", 61).await;
        let s = status(&pool).await.unwrap();
        assert!(s.ok, "{:?}", s.problems);
        assert_eq!(s.failed_recently, 0);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_job_waiting_too_long_is_a_problem(pool: PgPool) {
        // 데스크톱이 꺼져 있거나 GPU를 다른 일에 쓰고 있으면 대기가 길어진다. 사용자가 기다리고 있으니 알린다
        job(&pool, "Queued0001", "queued", 31).await;
        job(&pool, "Runnin0001", "running", 5).await;
        let s = status(&pool).await.unwrap();
        assert!(!s.ok);
        assert_eq!(s.oldest_unfinished_minutes, Some(31));
        assert_eq!(s.problems.len(), 1, "{:?}", s.problems);
        assert!(s.problems[0].contains("31"), "{:?}", s.problems);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_running_job_stuck_too_long_is_a_problem(pool: PgPool) {
        job(&pool, "Runnin0001", "running", 45).await;
        let s = status(&pool).await.unwrap();
        assert!(!s.ok);
        assert_eq!(s.oldest_unfinished_minutes, Some(45));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn short_waits_and_finished_photos_are_ok(pool: PgPool) {
        job(&pool, "Queued0001", "queued", 29).await;
        let s = status(&pool).await.unwrap();
        assert!(s.ok, "{:?}", s.problems);
        assert_eq!(s.oldest_unfinished_minutes, Some(29));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn both_problems_are_listed(pool: PgPool) {
        job(&pool, "Failed0001", "failed", 5).await;
        job(&pool, "Queued0001", "queued", 40).await;
        let s = status(&pool).await.unwrap();
        assert!(!s.ok);
        assert_eq!(s.problems.len(), 2, "{:?}", s.problems);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_hourly_check_erases_expired_records_and_reports_them(pool: PgPool) {
        use axum::http::StatusCode;
        use serde_json::json;

        use crate::routes::tests::{get, json_of};
        use crate::test_support::test_state;

        // 며칠 동안 새 요청이 없어도 매시간 점검이 지운다
        sqlx::query(
            "INSERT INTO preview_requests (ip, created_at)
             VALUES ('203.0.113.7', now() - interval '25 hours')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let state = test_state(pool.clone()).await;

        let response = get(&state, "/api/ops/status").await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_of(response).await;
        assert_eq!(body["ok"], true);
        assert_eq!(
            body["erased"],
            json!({ "preview_ips": 1, "recommend_ips": 0, "recommend_texts": 0 })
        );
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM preview_requests")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(left, 0);
    }
}

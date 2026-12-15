//! 운영자용 사용 통계(`db::stats::daily_stats`) 테스트. 기준 시각은 모두 2026-12-16 12:00(한국).

use db::stats::{DayStats, StatsError, daily_stats};
use sqlx::PgPool;

const AT: &str = "2026-12-16T12:00:00+09:00";

// 숫자가 모두 0이고 대기 시간이 없는 줄
fn zero(day: &str) -> DayStats {
    DayStats {
        day: day.to_string(),
        previews: 0,
        front_done: 0,
        front_failed: 0,
        front_unfinished: 0,
        wait_median_secs: None,
        wait_max_secs: None,
        left_done: 0,
        left_failed: 0,
    }
}

// 미리보기 id는 10글자여야 한다(표 제약). 테스트에서는 짧은 이름을 0으로 채워 쓴다: "A" → "A000000000"
fn pid(id: &str) -> String {
    format!("{id:0<10}")
}

async fn insert_preview(pool: &PgPool, id: &str, created: &str) {
    sqlx::query(
        "INSERT INTO previews (id, input, seed, engine_version, scene, guide_png, created_at)
         VALUES ($1, jsonb_build_object('id', $1::text), 7, '1', '{}', '\\x89', $2::timestamptz)",
    )
    .bind(pid(id))
    .bind(created)
    .execute(pool)
    .await
    .expect("미리보기 저장");
}

// 사진 작업 하나. 상태마다 표의 제약(만드는 중이면 claimed_at, 끝났으면 사진·버전·seed)을 맞춰 넣는다
async fn insert_job(
    pool: &PgPool,
    id: &str,
    view: &str,
    status: &str,
    created: &str,
    finished: Option<&str>,
) {
    sqlx::query(
        "INSERT INTO photo_jobs
             (preview_id, view, status, created_at, finished_at, claimed_at, photo, workflow_version, photo_seed, error)
         VALUES ($1, $2, $3, $4::timestamptz, $5::timestamptz,
                 CASE WHEN $3 IN ('running', 'done', 'failed') THEN $4::timestamptz END,
                 CASE WHEN $3 = 'done' THEN '\\x89'::bytea END,
                 CASE WHEN $3 = 'done' THEN 'wf' END,
                 CASE WHEN $3 = 'done' THEN 1 END,
                 CASE WHEN $3 = 'failed' THEN 'boom' END)",
    )
    .bind(pid(id))
    .bind(view)
    .bind(status)
    .bind(created)
    .bind(finished)
    .execute(pool)
    .await
    .expect("사진 작업 저장");
}

// 미리보기와 끝난 정면 사진. wait초 뒤에 끝났다
async fn insert_finished_front(pool: &PgPool, id: &str, created: &str, wait: i64) {
    insert_preview(pool, id, created).await;
    let finished: String = sqlx::query_scalar(
        "SELECT to_char(($1::timestamptz + make_interval(secs => $2)) AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(created)
    .bind(wait as f64)
    .fetch_one(pool)
    .await
    .expect("끝난 시각 계산");
    insert_job(pool, id, "front", "done", created, Some(&finished)).await;
}

#[sqlx::test]
async fn an_empty_db_shows_every_day_with_zeros(pool: PgPool) {
    let stats = daily_stats(&pool, 14, AT).await.unwrap();

    assert_eq!(stats.days.len(), 14);
    assert_eq!(stats.days[0].day, "2026-12-03");
    assert_eq!(stats.days[13].day, "2026-12-16");
    assert!(stats.days.iter().all(|d| *d == zero(&d.day)));
    assert_eq!(stats.total, zero("합계"));
}

#[sqlx::test]
async fn days_follow_korean_time(pool: PgPool) {
    insert_preview(&pool, "A", "2026-12-15T14:30:00Z").await; // 한국 12-15 23:30
    insert_preview(&pool, "B", "2026-12-15T15:30:00Z").await; // 한국 12-16 00:30

    let stats = daily_stats(&pool, 2, AT).await.unwrap();
    assert_eq!(
        (stats.days[0].day.as_str(), stats.days[0].previews),
        ("2026-12-15", 1)
    );
    assert_eq!(
        (stats.days[1].day.as_str(), stats.days[1].previews),
        ("2026-12-16", 1)
    );
}

#[sqlx::test]
async fn front_photos_are_counted_by_status_and_left_separately(pool: PgPool) {
    let t = "2026-12-16T01:00:00Z";
    for id in ["A", "B", "C", "D"] {
        insert_preview(&pool, id, t).await;
    }
    insert_job(&pool, "A", "front", "done", t, Some("2026-12-16T01:02:00Z")).await;
    insert_job(
        &pool,
        "B",
        "front",
        "failed",
        t,
        Some("2026-12-16T01:05:00Z"),
    )
    .await;
    insert_job(&pool, "C", "front", "queued", t, None).await;
    insert_job(&pool, "D", "front", "running", t, None).await;
    insert_job(&pool, "A", "left", "done", t, Some("2026-12-16T01:04:00Z")).await;
    insert_job(
        &pool,
        "B",
        "left",
        "failed",
        t,
        Some("2026-12-16T01:06:00Z"),
    )
    .await;

    let today = daily_stats(&pool, 1, AT).await.unwrap().days.remove(0);
    assert_eq!(today.previews, 4);
    assert_eq!(
        (today.front_done, today.front_failed, today.front_unfinished),
        (1, 1, 2)
    );
    assert_eq!((today.left_done, today.left_failed), (1, 1));
}

#[sqlx::test]
async fn waits_use_finished_front_photos_only(pool: PgPool) {
    let t = "2026-12-16T01:00:00Z";
    insert_finished_front(&pool, "A", t, 60).await;
    insert_finished_front(&pool, "B", t, 120).await;
    insert_finished_front(&pool, "C", t, 600).await;
    // 실패한 정면(900초 뒤 끝남)과 끝난 왼쪽(1,000초)은 대기 시간에 넣지 않는다
    insert_preview(&pool, "D", t).await;
    insert_job(
        &pool,
        "D",
        "front",
        "failed",
        t,
        Some("2026-12-16T01:15:00Z"),
    )
    .await;
    insert_job(&pool, "A", "left", "done", t, Some("2026-12-16T01:16:40Z")).await;

    let today = daily_stats(&pool, 1, AT).await.unwrap().days.remove(0);
    assert_eq!(
        (today.wait_median_secs, today.wait_max_secs),
        (Some(120), Some(600))
    );
}

#[sqlx::test]
async fn older_than_the_window_is_not_counted(pool: PgPool) {
    // days = 3 → 12-14~12-16. 12-13(한국)에 만든 것은 어느 줄에도, 합계에도 없다
    insert_finished_front(&pool, "OLD", "2026-12-13T03:00:00Z", 60).await;

    let stats = daily_stats(&pool, 3, AT).await.unwrap();
    assert_eq!(stats.days[0].day, "2026-12-14");
    assert!(stats.days.iter().all(|d| *d == zero(&d.day)));
    assert_eq!(stats.total, zero("합계"));
}

#[sqlx::test]
async fn the_total_row_covers_the_whole_window(pool: PgPool) {
    insert_finished_front(&pool, "A", "2026-12-15T03:00:00Z", 60).await;
    insert_finished_front(&pool, "B", "2026-12-16T01:00:00Z", 120).await;
    insert_finished_front(&pool, "C", "2026-12-16T02:00:00Z", 300).await;

    let total = daily_stats(&pool, 2, AT).await.unwrap().total;
    assert_eq!((total.previews, total.front_done), (3, 3));
    // 날짜별 중앙값을 다시 고르는 것이 아니라, 세 값 전체의 중앙값
    assert_eq!(
        (total.wait_median_secs, total.wait_max_secs),
        (Some(120), Some(300))
    );
}

#[sqlx::test]
async fn days_outside_1_to_365_are_rejected(pool: PgPool) {
    for days in [0, 366] {
        // matches!(값, 패턴 if 조건): 모양이 패턴과 맞고, 그 안에서 꺼낸 값(d)이 조건까지 만족하면 true.
        // 패턴 뒤의 `if`를 "가드"라고 한다
        assert!(
            matches!(daily_stats(&pool, days, AT).await, Err(StatsError::BadDays(d)) if d == days),
            "{days}일"
        );
    }
}

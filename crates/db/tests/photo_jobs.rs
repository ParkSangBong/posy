//! `photo_jobs` 테이블 제약조건 테스트. 미리보기 하나에 각도(정면·왼쪽·오른쪽)마다 작업 하나.
//! 상태: queued(대기) → running(워커가 가져감) → done(사진 있음) / failed(포기). 실패하면 다시 queued.

mod common;

use common::{assert_check_violation, assert_violation};
use sqlx::PgPool;
use sqlx::error::ErrorKind;

const PREVIEW: &str = "Ab3dE6gH9k";

async fn insert_preview(pool: &PgPool, id: &str) {
    sqlx::query(
        "INSERT INTO previews (id, input, seed, engine_version, scene, guide_png)
         VALUES ($1, '{}', 7, '1', '{}', '\\x89')",
    )
    .bind(id)
    .execute(pool)
    .await
    .expect("기준 미리보기");
}

// 상태·가져간 시각·사진·워크플로 버전·사진 seed를 정해 작업 하나를 넣는다
async fn insert_job(
    pool: &PgPool,
    status: &str,
    claimed: bool,
    photo: Option<&[u8]>,
    workflow: Option<&str>,
    seed: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO photo_jobs (preview_id, status, claimed_at, photo, workflow_version, photo_seed)
         VALUES ($1, $2, CASE WHEN $3 THEN now() END, $4, $5, $6)",
    )
    .bind(PREVIEW)
    .bind(status)
    .bind(claimed)
    .bind(photo)
    .bind(workflow)
    .bind(seed)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test]
async fn a_new_job_waits_with_no_attempts(pool: PgPool) {
    insert_preview(&pool, PREVIEW).await;
    sqlx::query("INSERT INTO photo_jobs (preview_id) VALUES ($1)")
        .bind(PREVIEW)
        .execute(&pool)
        .await
        .expect("기본값만으로 작업");
    let (status, attempts, has_time): (String, i16, bool) = sqlx::query_as(
        "SELECT status, attempts, created_at IS NOT NULL FROM photo_jobs WHERE preview_id = $1",
    )
    .bind(PREVIEW)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((status.as_str(), attempts, has_time), ("queued", 0, true));
}

#[sqlx::test]
async fn one_job_per_existing_preview(pool: PgPool) {
    insert_preview(&pool, PREVIEW).await;
    insert_job(&pool, "queued", false, None, None, None)
        .await
        .unwrap();
    assert_violation(
        insert_job(&pool, "queued", false, None, None, None).await,
        ErrorKind::UniqueViolation,
        "같은 미리보기에 작업 둘",
    );
    let orphan = sqlx::query("INSERT INTO photo_jobs (preview_id) VALUES ('NoPreview0')")
        .execute(&pool)
        .await
        .map(|_| ());
    assert_violation(orphan, ErrorKind::ForeignKeyViolation, "없는 미리보기");
}

#[sqlx::test]
async fn status_is_one_of_four(pool: PgPool) {
    insert_preview(&pool, PREVIEW).await;
    assert_check_violation(
        insert_job(&pool, "pending", false, None, None, None).await,
        "모르는 상태",
    );
}

#[sqlx::test]
async fn a_running_job_knows_when_it_was_claimed(pool: PgPool) {
    // 오래 끝나지 않은 작업을 되찾으려면 가져간 시각이 필요하다
    insert_preview(&pool, PREVIEW).await;
    assert_check_violation(
        insert_job(&pool, "running", false, None, None, None).await,
        "가져간 시각 없는 running",
    );
    insert_job(&pool, "running", true, None, None, None)
        .await
        .expect("가져간 시각 있는 running");
}

#[sqlx::test]
async fn only_a_done_job_has_a_photo_and_it_must(pool: PgPool) {
    insert_preview(&pool, PREVIEW).await;
    let png: &[u8] = &[0x89, b'P', b'N', b'G'];
    for (status, photo, workflow, case) in [
        ("done", None, Some("w1"), "사진 없는 done"),
        ("done", Some(png), None, "워크플로 버전 없는 done"),
        ("done", Some(&[][..]), Some("w1"), "빈 사진"),
        ("queued", Some(png), Some("w1"), "사진 있는 queued"),
        ("failed", Some(png), Some("w1"), "사진 있는 failed"),
    ] {
        assert_check_violation(
            insert_job(&pool, status, false, photo, workflow, Some(7)).await,
            case,
        );
    }
    insert_job(&pool, "done", false, Some(png), Some("w1"), Some(7))
        .await
        .expect("사진·버전·seed가 있는 done");
}

#[sqlx::test]
async fn a_done_photo_keeps_its_32_bit_seed(pool: PgPool) {
    // AI 결과는 결정적이지 않아서 같은 사진을 다시 만들려면 seed가 필요하다
    insert_preview(&pool, PREVIEW).await;
    let png: &[u8] = &[0x89, b'P', b'N', b'G'];
    for (seed, case) in [
        (None, "seed 없는 done"),
        (Some(-1), "음수 seed"),
        (Some(4_294_967_296), "2^32 seed"),
    ] {
        assert_check_violation(
            insert_job(&pool, "done", false, Some(png), Some("w1"), seed).await,
            case,
        );
    }
    insert_job(
        &pool,
        "done",
        false,
        Some(png),
        Some("w1"),
        Some(4_294_967_295),
    )
    .await
    .expect("2^32 - 1");
}

#[sqlx::test]
async fn attempts_are_not_negative(pool: PgPool) {
    insert_preview(&pool, PREVIEW).await;
    let negative = sqlx::query("INSERT INTO photo_jobs (preview_id, attempts) VALUES ($1, -1)")
        .bind(PREVIEW)
        .execute(&pool)
        .await
        .map(|_| ());
    assert_check_violation(negative, "음수 시도 횟수");
}

#[sqlx::test]
async fn a_job_without_a_view_is_the_front_photo(pool: PgPool) {
    // 기존 작업과 예전 API가 넣는 작업은 view를 모른다. 모두 정면 사진이다
    insert_preview(&pool, PREVIEW).await;
    sqlx::query("INSERT INTO photo_jobs (preview_id) VALUES ($1)")
        .bind(PREVIEW)
        .execute(&pool)
        .await
        .unwrap();
    let view: String = sqlx::query_scalar("SELECT view FROM photo_jobs WHERE preview_id = $1")
        .bind(PREVIEW)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(view, "front");
}

// 각도를 정해 대기 중인 작업 하나를 넣는다
async fn insert_view(pool: &PgPool, view: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO photo_jobs (preview_id, view) VALUES ($1, $2)")
        .bind(PREVIEW)
        .bind(view)
        .execute(pool)
        .await
        .map(|_| ())
}

#[sqlx::test]
async fn one_job_per_preview_and_view(pool: PgPool) {
    insert_preview(&pool, PREVIEW).await;
    for view in ["front", "left", "right"] {
        insert_view(&pool, view).await.expect("각도마다 작업 하나");
    }
    assert_violation(
        insert_view(&pool, "left").await,
        ErrorKind::UniqueViolation,
        "같은 미리보기의 같은 각도에 작업 둘",
    );
}

#[sqlx::test]
async fn view_is_front_left_or_right(pool: PgPool) {
    // 바로 위(90도)에서 본 모습은 예쁘지 않아 만들지 않는다(Phase 11 실험)
    insert_preview(&pool, PREVIEW).await;
    assert_check_violation(insert_view(&pool, "top").await, "모르는 각도");
}

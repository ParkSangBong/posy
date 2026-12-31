//! `drafts` 테이블 제약조건 테스트. 모양 고르는 화면의 그림마다 작은 사진 작업 하나.

mod common;

use common::{assert_check_violation, assert_violation};
use sqlx::PgPool;
use sqlx::error::ErrorKind;

const SET: &str = "Ab3dE6gH9k";

// 묶음 번호·자리·상태·사진을 정해 작은 사진 하나를 넣는다
async fn insert(
    pool: &PgPool,
    set: &str,
    position: i16,
    status: &str,
    photo: Option<&[u8]>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO drafts (set_id, position, input, seed, status, photo)
         VALUES ($1, $2, '{}', 7, $3, $4)",
    )
    .bind(set)
    .bind(position)
    .bind(status)
    .bind(photo)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test]
async fn a_new_draft_waits_and_counts_as_just_seen(pool: PgPool) {
    sqlx::query("INSERT INTO drafts (set_id, position, input, seed) VALUES ($1, 0, '{}', 7)")
        .bind(SET)
        .execute(&pool)
        .await
        .unwrap();
    let (status, seen_now): (String, bool) =
        sqlx::query_as("SELECT status, seen_at = created_at FROM drafts WHERE set_id = $1")
            .bind(SET)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((status.as_str(), seen_now), ("queued", true));
}

#[sqlx::test]
async fn one_draft_per_place_in_a_set(pool: PgPool) {
    insert(&pool, SET, 0, "queued", None).await.unwrap();
    insert(&pool, SET, 1, "queued", None).await.unwrap();
    insert(&pool, "Zz3dE6gH9k", 0, "queued", None)
        .await
        .unwrap();
    let again = insert(&pool, SET, 1, "queued", None).await;
    assert_violation(again, ErrorKind::UniqueViolation, "같은 자리 두 번");
}

#[sqlx::test]
async fn a_photo_is_there_exactly_when_done(pool: PgPool) {
    insert(&pool, SET, 0, "done", Some(b"jpeg")).await.unwrap();
    insert(&pool, SET, 1, "running", None).await.unwrap();
    insert(&pool, SET, 2, "failed", None).await.unwrap();
    for (status, photo, case) in [
        ("done", None, "사진 없는 done"),
        ("queued", Some(&b"jpeg"[..]), "사진 있는 queued"),
        ("done", Some(&b""[..]), "빈 사진"),
        ("lost", None, "모르는 상태"),
    ] {
        assert_check_violation(insert(&pool, SET, 9, status, photo).await, case);
    }
}

#[sqlx::test]
async fn bad_ids_and_places_are_refused(pool: PgPool) {
    for (set, position, case) in [
        ("짧다", 0, "번호 모양"),
        ("Ab3dE6gH9k1", 0, "열한 글자"),
        (SET, -1, "0보다 앞자리"),
    ] {
        assert_check_violation(insert(&pool, set, position, "queued", None).await, case);
    }
}

//! 운영자 삭제(`db::delete::delete_preview`)와 삭제 기록(`deletions` 테이블) 테스트.
//! 이용자가 공유 링크를 보내 삭제를 요청하면, 미리보기와 사진을 지우고 지웠다는 기록을 남긴다.
//! 지우는 일과 기록이 한 트랜잭션이라, 하나만 되는 경우가 없어야 한다.

mod common;

use common::assert_check_violation;
use db::delete::{DeleteError, delete_preview};
use sqlx::PgPool;

const TARGET: &str = "Ab3dE6gH9k";
const OTHER: &str = "Zz9yX8wV7u";

async fn insert_preview(pool: &PgPool, id: &str) {
    sqlx::query(
        "INSERT INTO previews (id, input, seed, engine_version, scene, guide_png)
         VALUES ($1, jsonb_build_object('id', $1::text), 7, '1', '{}', '\\x89')",
    )
    .bind(id)
    .execute(pool)
    .await
    .expect("미리보기 저장");
}

// 끝난 사진 작업 하나 (각도 view)
async fn insert_done_job(pool: &PgPool, id: &str, view: &str) {
    sqlx::query(
        "INSERT INTO photo_jobs (preview_id, view, status, claimed_at, photo, workflow_version, photo_seed)
         VALUES ($1, $2, 'done', now(), '\\x89', 'wf', 1)",
    )
    .bind(id)
    .bind(view)
    .execute(pool)
    .await
    .expect("사진 작업 저장");
}

// &'static str: 프로그램이 끝날 때까지 살아 있는 글(코드에 직접 쓴 문자열)만 받는다.
// sqlx 0.9는 SQL에 이것을 요구한다. 실행 중에 조립한 문자열이 SQL로 들어가 주입 공격이 되는 것을 막으려는 것이다
async fn count(pool: &PgPool, sql: &'static str, id: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("개수 세기")
}

async fn previews(pool: &PgPool, id: &str) -> i64 {
    count(pool, "SELECT count(*) FROM previews WHERE id = $1", id).await
}

async fn jobs(pool: &PgPool, id: &str) -> i64 {
    count(
        pool,
        "SELECT count(*) FROM photo_jobs WHERE preview_id = $1",
        id,
    )
    .await
}

async fn deletions(pool: &PgPool, id: &str) -> i64 {
    count(
        pool,
        "SELECT count(*) FROM deletions WHERE preview_id = $1",
        id,
    )
    .await
}

#[sqlx::test]
async fn deletes_preview_and_all_angle_photos_and_leaves_a_record(pool: PgPool) {
    insert_preview(&pool, TARGET).await;
    for view in ["front", "left", "right"] {
        insert_done_job(&pool, TARGET, view).await;
    }

    delete_preview(&pool, TARGET, "이용자 요청")
        .await
        .expect("삭제");

    assert_eq!(previews(&pool, TARGET).await, 0, "미리보기가 남았다");
    assert_eq!(jobs(&pool, TARGET).await, 0, "사진 작업이 남았다");
    let (reason, has_time): (String, bool) = sqlx::query_as(
        "SELECT reason, deleted_at IS NOT NULL FROM deletions WHERE preview_id = $1",
    )
    .bind(TARGET)
    .fetch_one(&pool)
    .await
    .expect("삭제 기록 한 줄");
    assert_eq!(reason, "이용자 요청");
    assert!(has_time, "삭제 시각이 없다");
}

#[sqlx::test]
async fn deletes_a_preview_that_has_no_photo_job(pool: PgPool) {
    insert_preview(&pool, TARGET).await;

    delete_preview(&pool, TARGET, "이용자 요청")
        .await
        .expect("삭제");

    assert_eq!(previews(&pool, TARGET).await, 0);
    assert_eq!(deletions(&pool, TARGET).await, 1);
}

#[sqlx::test]
async fn leaves_other_previews_alone(pool: PgPool) {
    insert_preview(&pool, TARGET).await;
    insert_preview(&pool, OTHER).await;
    insert_done_job(&pool, OTHER, "front").await;

    delete_preview(&pool, TARGET, "이용자 요청")
        .await
        .expect("삭제");

    assert_eq!(previews(&pool, OTHER).await, 1, "다른 미리보기가 지워졌다");
    assert_eq!(jobs(&pool, OTHER).await, 1, "다른 사진이 지워졌다");
    assert_eq!(deletions(&pool, OTHER).await, 0);
}

#[sqlx::test]
async fn unknown_id_is_an_error_and_records_nothing(pool: PgPool) {
    insert_preview(&pool, OTHER).await;

    let err = delete_preview(&pool, TARGET, "이용자 요청")
        .await
        .expect_err("없는 id인데 성공했다");

    assert!(
        matches!(err, DeleteError::NotFound(ref id) if id == TARGET),
        "{err}"
    );
    assert_eq!(
        deletions(&pool, TARGET).await,
        0,
        "지우지 않았는데 기록이 남았다"
    );
    assert_eq!(previews(&pool, OTHER).await, 1);
}

#[sqlx::test]
async fn blank_reason_is_rejected_before_touching_the_db(pool: PgPool) {
    insert_preview(&pool, TARGET).await;

    for reason in ["", "   ", "\n\t"] {
        let err = delete_preview(&pool, TARGET, reason)
            .await
            .expect_err("이유 없이 지웠다");
        assert!(matches!(err, DeleteError::EmptyReason), "{reason:?}: {err}");
    }

    assert_eq!(previews(&pool, TARGET).await, 1, "이유 없이 지워졌다");
    assert_eq!(deletions(&pool, TARGET).await, 0);
}

#[sqlx::test]
async fn deleting_twice_fails_the_second_time(pool: PgPool) {
    insert_preview(&pool, TARGET).await;
    delete_preview(&pool, TARGET, "이용자 요청")
        .await
        .expect("첫 삭제");

    let err = delete_preview(&pool, TARGET, "이용자 요청")
        .await
        .expect_err("두 번째도 성공했다");

    assert!(matches!(err, DeleteError::NotFound(_)), "{err}");
    assert_eq!(deletions(&pool, TARGET).await, 1, "기록이 두 줄이 됐다");
}

// 함수를 거치지 않고 표에 바로 넣어도 빈 이유는 DB가 막는다
#[sqlx::test]
async fn deletions_table_rejects_blank_reason(pool: PgPool) {
    for reason in ["", "   "] {
        let result = sqlx::query("INSERT INTO deletions (preview_id, reason) VALUES ($1, $2)")
            .bind(TARGET)
            .bind(reason)
            .execute(&pool)
            .await
            .map(|_| ());
        assert_check_violation(result, &format!("이유 {reason:?}"));
    }
}

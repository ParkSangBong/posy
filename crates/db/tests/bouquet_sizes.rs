//! `bouquet_sizes` 테이블 제약조건 테스트.
//!
//! 크기마다 송이 수 범위가 두 겹이다.
//! 절대 범위(hard): 이 밖은 고를 수 없다. 권장 범위(recommended): 이 밖이면 경고만 한다.
//! 따라서 항상 1 <= hard_min <= recommended_min <= recommended_max <= hard_max 여야 한다.

mod common;

use common::{assert_check_violation, assert_violation};
use sqlx::PgPool;
use sqlx::error::ErrorKind;

// (code, hard_min, recommended_min, recommended_max, hard_max)
// 튜플: 이름 없이 값 여러 개를 묶은 타입. 구조체를 따로 만들 만큼 쓰이지 않을 때 편하다
type Size = (&'static str, i16, i16, i16, i16);

async fn insert(pool: &PgPool, s: Size) -> Result<(), sqlx::Error> {
    // 튜플을 풀어서 변수 다섯 개로 받는다 (구조 분해)
    let (code, hard_min, rec_min, rec_max, hard_max) = s;
    sqlx::query(
        "INSERT INTO bouquet_sizes
           (code, stems_hard_min, stems_recommended_min, stems_recommended_max, stems_hard_max)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(code)
    .bind(hard_min)
    .bind(rec_min)
    .bind(rec_max)
    .bind(hard_max)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test]
async fn accepts_every_size_code(pool: PgPool) {
    for s in [
        ("SINGLE", 1, 1, 1, 3),
        ("S", 3, 5, 10, 15),
        ("M", 8, 11, 20, 30),
        ("L", 15, 21, 35, 50),
    ] {
        insert(&pool, s).await.expect(s.0);
    }
}

#[sqlx::test]
async fn accepts_all_bounds_equal(pool: PgPool) {
    // 경계값: 네 값이 모두 같아도 순서 조건(<=)은 만족한다
    insert(&pool, ("SINGLE", 1, 1, 1, 1))
        .await
        .expect("1,1,1,1은 저장되어야 한다");
}

#[sqlx::test]
async fn rejects_unknown_code(pool: PgPool) {
    for code in ["", "XL", "m", "single"] {
        assert_check_violation(
            insert(&pool, (code, 8, 11, 20, 30)).await,
            &format!("{code:?}"),
        );
    }
}

#[sqlx::test]
async fn rejects_bounds_out_of_order(pool: PgPool) {
    for (case, s) in [
        ("hard_min > recommended_min", ("M", 12, 11, 20, 30)),
        ("recommended_min > recommended_max", ("M", 8, 21, 20, 30)),
        ("recommended_max > hard_max", ("M", 8, 11, 31, 30)),
    ] {
        assert_check_violation(insert(&pool, s).await, case);
    }
}

#[sqlx::test]
async fn rejects_hard_min_below_one(pool: PgPool) {
    for hard_min in [0, -1] {
        assert_check_violation(
            insert(&pool, ("SINGLE", hard_min, 1, 1, 3)).await,
            &hard_min.to_string(),
        );
    }
}

#[sqlx::test]
async fn rejects_same_code_twice(pool: PgPool) {
    insert(&pool, ("M", 8, 11, 20, 30)).await.unwrap();
    assert_violation(
        insert(&pool, ("M", 9, 12, 21, 31)).await,
        ErrorKind::UniqueViolation,
        "M 중복",
    );
}

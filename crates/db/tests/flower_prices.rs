//! `flower_prices` 테이블 제약조건 테스트.

mod common;

use common::{assert_check_violation, assert_violation, insert_rose};
use sqlx::PgPool;
use sqlx::error::ErrorKind;

async fn insert(pool: &PgPool, flower: &str, won: i32, stems: i16) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO flower_prices (flower_slug, won_per_bunch, stems_per_bunch) VALUES ($1, $2, $3)",
    )
    .bind(flower)
    .bind(won)
    .bind(stems)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test]
async fn accepts_valid_price(pool: PgPool) {
    insert_rose(&pool).await;
    insert(&pool, "rose", 9734, 10)
        .await
        .expect("정상 행은 저장되어야 한다");
}

#[sqlx::test]
async fn rejects_non_positive_price(pool: PgPool) {
    insert_rose(&pool).await;
    for won in [0, -1] {
        assert_check_violation(insert(&pool, "rose", won, 10).await, &format!("{won}원"));
    }
}

#[sqlx::test]
async fn rejects_non_positive_stems_per_bunch(pool: PgPool) {
    // 한 송이 값은 이 수로 나눠 구하므로 0이면 안 된다
    insert_rose(&pool).await;
    for stems in [0, -1] {
        assert_check_violation(
            insert(&pool, "rose", 9734, stems).await,
            &format!("{stems}송이"),
        );
    }
}

#[sqlx::test]
async fn rejects_unknown_flower(pool: PgPool) {
    assert_violation(
        insert(&pool, "rose", 9734, 10).await,
        ErrorKind::ForeignKeyViolation,
        "없는 꽃",
    );
}

#[sqlx::test]
async fn rejects_same_flower_twice(pool: PgPool) {
    insert_rose(&pool).await;
    insert(&pool, "rose", 9734, 10).await.unwrap();
    assert_violation(
        insert(&pool, "rose", 8000, 10).await,
        ErrorKind::UniqueViolation,
        "같은 꽃 두 번",
    );
}

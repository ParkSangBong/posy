//! `wrappings` 테이블 제약조건 테스트.

mod common;

use common::{assert_check_violation, assert_violation};
use sqlx::PgPool;
use sqlx::error::ErrorKind;

struct Wrapping {
    slug: &'static str,
    name_ko: &'static str,
    name_en: &'static str,
    hex: &'static str,
}

// 모든 제약을 통과하는 기준 행
fn kraft() -> Wrapping {
    Wrapping {
        slug: "kraft",
        name_ko: "크라프트",
        name_en: "brown kraft paper",
        hex: "#C8A27A",
    }
}

async fn insert(pool: &PgPool, w: &Wrapping) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO wrappings (slug, name_ko, name_en, hex) VALUES ($1, $2, $3, $4)")
        .bind(w.slug)
        .bind(w.name_ko)
        .bind(w.name_en)
        .bind(w.hex)
        .execute(pool)
        .await?;
    Ok(())
}

#[sqlx::test]
async fn accepts_valid_wrapping(pool: PgPool) {
    insert(&pool, &kraft())
        .await
        .expect("정상 행은 저장되어야 한다");
}

#[sqlx::test]
async fn rejects_invalid_slug(pool: PgPool) {
    for slug in ["", "Kraft", "pastel pink", "1kraft", "크라프트"] {
        let w = Wrapping { slug, ..kraft() };
        assert_check_violation(insert(&pool, &w).await, &format!("{slug:?}"));
    }
}

#[sqlx::test]
async fn rejects_blank_names(pool: PgPool) {
    for name in ["", "   "] {
        let ko = Wrapping {
            name_ko: name,
            ..kraft()
        };
        assert_check_violation(insert(&pool, &ko).await, "name_ko");
        let en = Wrapping {
            name_en: name,
            ..kraft()
        };
        assert_check_violation(insert(&pool, &en).await, "name_en");
    }
}

#[sqlx::test]
async fn rejects_invalid_hex(pool: PgPool) {
    for hex in [
        "", "#12345", "#1234567", "C8A27A", "#c8a27a", "#GG0000", "brown",
    ] {
        let w = Wrapping { hex, ..kraft() };
        assert_check_violation(insert(&pool, &w).await, &format!("{hex:?}"));
    }
}

#[sqlx::test]
async fn rejects_same_slug_twice(pool: PgPool) {
    insert(&pool, &kraft()).await.unwrap();
    let again = Wrapping {
        name_en: "kraft paper",
        ..kraft()
    };
    assert_violation(
        insert(&pool, &again).await,
        ErrorKind::UniqueViolation,
        "slug 중복",
    );
}

#[sqlx::test]
async fn rejects_same_english_name_twice(pool: PgPool) {
    // 포장지도 AI 프롬프트에 영어 이름으로 들어간다. 겹치면 AI가 구분할 수 없다
    insert(&pool, &kraft()).await.unwrap();
    let other = Wrapping {
        slug: "brown",
        ..kraft()
    };
    assert_violation(
        insert(&pool, &other).await,
        ErrorKind::UniqueViolation,
        "name_en 중복",
    );
}

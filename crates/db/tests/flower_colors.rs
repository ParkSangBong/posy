//! `flower_colors` 테이블 제약조건 테스트.

mod common;

use common::{assert_check_violation, assert_violation, insert_rose};
use sqlx::PgPool;
use sqlx::error::ErrorKind;

struct Color {
    flower_slug: &'static str,
    color_slug: &'static str,
    name_ko: &'static str,
    name_en: &'static str,
    hex: &'static str,
}

// 모든 제약을 통과하는 기준 행 (장미 연핑크)
fn light_pink() -> Color {
    Color {
        flower_slug: "rose",
        color_slug: "light_pink",
        name_ko: "연핑크",
        name_en: "light pink",
        hex: "#F4C2CF",
    }
}

async fn insert(pool: &PgPool, c: &Color) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO flower_colors (flower_slug, color_slug, name_ko, name_en, hex)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(c.flower_slug)
    .bind(c.color_slug)
    .bind(c.name_ko)
    .bind(c.name_en)
    .bind(c.hex)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test]
async fn accepts_valid_color(pool: PgPool) {
    insert_rose(&pool).await;
    insert(&pool, &light_pink())
        .await
        .expect("정상 행은 저장되어야 한다");
}

#[sqlx::test]
async fn rejects_color_of_unknown_flower(pool: PgPool) {
    // flowers에 없는 꽃의 색은 외래 키 위반
    let c = Color {
        flower_slug: "cactus",
        ..light_pink()
    };
    assert_violation(
        insert(&pool, &c).await,
        ErrorKind::ForeignKeyViolation,
        "없는 꽃",
    );
}

#[sqlx::test]
async fn rejects_invalid_color_slug(pool: PgPool) {
    insert_rose(&pool).await;
    for color_slug in ["", "Pink", "light pink", "1pink", "분홍"] {
        let c = Color {
            color_slug,
            ..light_pink()
        };
        assert_check_violation(insert(&pool, &c).await, &format!("{color_slug:?}"));
    }
}

#[sqlx::test]
async fn rejects_blank_names(pool: PgPool) {
    insert_rose(&pool).await;
    for name in ["", "   "] {
        let ko = Color {
            name_ko: name,
            ..light_pink()
        };
        assert_check_violation(insert(&pool, &ko).await, "name_ko");
        let en = Color {
            name_en: name,
            ..light_pink()
        };
        assert_check_violation(insert(&pool, &en).await, "name_en");
    }
}

#[sqlx::test]
async fn rejects_invalid_hex(pool: PgPool) {
    insert_rose(&pool).await;
    // 형식을 하나로 통일한다: '#' + 대문자 16진수 6자리
    for hex in [
        "", "#12345", "#1234567", "F4C2CF", "#f4c2cf", "#GG0000", "pink",
    ] {
        let c = Color {
            hex,
            ..light_pink()
        };
        assert_check_violation(insert(&pool, &c).await, &format!("{hex:?}"));
    }
}

#[sqlx::test]
async fn rejects_same_color_twice_for_one_flower(pool: PgPool) {
    insert_rose(&pool).await;
    insert(&pool, &light_pink()).await.unwrap();
    let again = Color {
        name_ko: "다른 이름",
        name_en: "pale pink",
        ..light_pink()
    };
    assert_violation(
        insert(&pool, &again).await,
        ErrorKind::UniqueViolation,
        "같은 꽃·같은 color_slug",
    );
}

#[sqlx::test]
async fn rejects_same_english_name_twice_for_one_flower(pool: PgPool) {
    // AI 프롬프트는 영어 이름으로 색을 구분한다. 한 꽃 안에서 겹치면 AI도 구분할 수 없다
    insert_rose(&pool).await;
    insert(&pool, &light_pink()).await.unwrap();
    let other = Color {
        color_slug: "baby_pink",
        ..light_pink()
    };
    assert_violation(
        insert(&pool, &other).await,
        ErrorKind::UniqueViolation,
        "같은 꽃·같은 name_en",
    );
}

#[sqlx::test]
async fn allows_same_color_on_different_flowers(pool: PgPool) {
    insert_rose(&pool).await;
    sqlx::query(
        "INSERT INTO flowers (slug, name_ko, name_en, role, available_months, head_size_mm)
         VALUES ('tulip', '튤립', 'tulip', 'main', '{3,4,5}', 50)",
    )
    .execute(&pool)
    .await
    .unwrap();

    insert(&pool, &light_pink()).await.unwrap();
    let tulip = Color {
        flower_slug: "tulip",
        ..light_pink()
    };
    insert(&pool, &tulip)
        .await
        .expect("다른 꽃은 같은 색을 가질 수 있다");
}

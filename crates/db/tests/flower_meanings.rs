//! `flower_meanings` 테이블 제약조건 테스트.
//!
//! 꽃말은 꽃 전체에 붙거나(color_slug = NULL), 특정 색에 붙는다(빨간 장미 = 열정).

mod common;

use common::{assert_check_violation, assert_violation, insert_rose};
use sqlx::PgPool;
use sqlx::error::ErrorKind;

struct Meaning {
    flower_slug: &'static str,
    // Option<T>: 값이 있거나(Some) 없거나(None). Rust에는 null이 없고 이것으로 표현한다.
    // DB에 넣을 때 None은 NULL이 된다. 여기서 None은 "꽃 전체의 꽃말"이라는 뜻
    color_slug: Option<&'static str>,
    culture: &'static str,
    meaning: &'static str,
}

// 모든 제약을 통과하는 기준 행 (장미 전체의 한국 꽃말)
fn rose_kr() -> Meaning {
    Meaning {
        flower_slug: "rose",
        color_slug: None,
        culture: "KR",
        meaning: "사랑, 아름다움",
    }
}

async fn insert(pool: &PgPool, m: &Meaning) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO flower_meanings (flower_slug, color_slug, culture, meaning)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(m.flower_slug)
    .bind(m.color_slug)
    .bind(m.culture)
    .bind(m.meaning)
    .execute(pool)
    .await?;
    Ok(())
}

// 장미와 장미의 빨간색을 넣는다
async fn insert_rose_with_red(pool: &PgPool) {
    insert_rose(pool).await;
    sqlx::query(
        "INSERT INTO flower_colors (flower_slug, color_slug, name_ko, name_en, hex)
         VALUES ('rose', 'red', '빨강', 'red', '#C8102E')",
    )
    .execute(pool)
    .await
    .expect("기준 색 저장");
}

#[sqlx::test]
async fn accepts_meaning_for_whole_flower_and_for_color(pool: PgPool) {
    insert_rose_with_red(&pool).await;
    insert(&pool, &rose_kr()).await.expect("꽃 전체 꽃말");
    let red = Meaning {
        color_slug: Some("red"),
        meaning: "열정",
        ..rose_kr()
    };
    insert(&pool, &red)
        .await
        .expect("같은 꽃·문화권이라도 색별 꽃말은 따로 둘 수 있다");
}

#[sqlx::test]
async fn is_caution_defaults_to_false(pool: PgPool) {
    insert_rose(&pool).await;
    insert(&pool, &rose_kr()).await.unwrap();
    let caution: bool = sqlx::query_scalar("SELECT is_caution FROM flower_meanings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!caution);
}

#[sqlx::test]
async fn rejects_meaning_of_unknown_flower(pool: PgPool) {
    let m = Meaning {
        flower_slug: "cactus",
        ..rose_kr()
    };
    assert_violation(
        insert(&pool, &m).await,
        ErrorKind::ForeignKeyViolation,
        "없는 꽃",
    );
}

#[sqlx::test]
async fn rejects_color_the_flower_does_not_have(pool: PgPool) {
    // 장미에 파란색이 등록되어 있지 않으면 "파란 장미 꽃말"은 넣을 수 없다
    insert_rose_with_red(&pool).await;
    let m = Meaning {
        color_slug: Some("blue"),
        ..rose_kr()
    };
    assert_violation(
        insert(&pool, &m).await,
        ErrorKind::ForeignKeyViolation,
        "없는 색",
    );
}

#[sqlx::test]
async fn rejects_unknown_culture(pool: PgPool) {
    insert_rose(&pool).await;
    for culture in ["", "kr", "JP", "WESTERN"] {
        let m = Meaning {
            culture,
            ..rose_kr()
        };
        assert_check_violation(insert(&pool, &m).await, &format!("{culture:?}"));
    }
}

#[sqlx::test]
async fn rejects_blank_meaning(pool: PgPool) {
    insert_rose(&pool).await;
    for meaning in ["", "   "] {
        let m = Meaning {
            meaning,
            ..rose_kr()
        };
        assert_check_violation(insert(&pool, &m).await, &format!("{meaning:?}"));
    }
}

#[sqlx::test]
async fn rejects_second_whole_flower_meaning_in_same_culture(pool: PgPool) {
    // SQL의 UNIQUE는 보통 NULL끼리는 다르다고 본다. color_slug가 NULL인 행도
    // 중복으로 막히는지 확인한다
    insert_rose(&pool).await;
    insert(&pool, &rose_kr()).await.unwrap();
    let again = Meaning {
        meaning: "다른 꽃말",
        ..rose_kr()
    };
    assert_violation(
        insert(&pool, &again).await,
        ErrorKind::UniqueViolation,
        "꽃 전체 꽃말 중복",
    );
}

#[sqlx::test]
async fn rejects_second_color_meaning_in_same_culture(pool: PgPool) {
    insert_rose_with_red(&pool).await;
    let red = Meaning {
        color_slug: Some("red"),
        ..rose_kr()
    };
    insert(&pool, &red).await.unwrap();
    assert_violation(
        insert(&pool, &red).await,
        ErrorKind::UniqueViolation,
        "색별 꽃말 중복",
    );
}

#[sqlx::test]
async fn allows_same_flower_in_both_cultures(pool: PgPool) {
    insert_rose(&pool).await;
    insert(&pool, &rose_kr()).await.unwrap();
    let west = Meaning {
        culture: "WEST",
        meaning: "love, beauty",
        ..rose_kr()
    };
    insert(&pool, &west)
        .await
        .expect("한국과 서양 꽃말은 따로 둔다");
}

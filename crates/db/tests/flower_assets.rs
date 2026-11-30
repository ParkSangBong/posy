//! `flower_assets` 테이블 제약조건 테스트. render가 꽃·색마다 쓸 재료 이미지를 고른다.
//! seed·프롬프트는 목록 파일(assets/manifest.json)에만 두고, DB에는 render에 필요한 것만 둔다.

mod common;

use common::{assert_check_violation, assert_violation, insert_rose};
use sqlx::PgPool;
use sqlx::error::ErrorKind;

struct Asset {
    flower_slug: &'static str,
    color_slug: &'static str,
    variant: i16,
    file: &'static str,
    width: i32,
    height: i32,
    workflow: &'static str,
}

// 모든 제약을 통과하는 기준 행 (빨간 장미 1번 재료)
fn red_rose_1() -> Asset {
    Asset {
        flower_slug: "rose",
        color_slug: "red",
        variant: 1,
        file: "flowers/rose/red/1.png",
        width: 412,
        height: 398,
        workflow: "qwen-image-edit-2511-q4km-lightning4+birefnet-matting/1",
    }
}

async fn insert(pool: &PgPool, a: &Asset) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO flower_assets (flower_slug, color_slug, variant, file, width, height, workflow)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(a.flower_slug)
    .bind(a.color_slug)
    .bind(a.variant)
    .bind(a.file)
    .bind(a.width)
    .bind(a.height)
    .bind(a.workflow)
    .execute(pool)
    .await?;
    Ok(())
}

async fn insert_red_rose(pool: &PgPool) {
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
async fn accepts_a_valid_asset_and_a_second_variant(pool: PgPool) {
    insert_red_rose(&pool).await;
    insert(&pool, &red_rose_1()).await.expect("1번 재료");
    let second = Asset {
        variant: 2,
        file: "flowers/rose/red/2.png",
        ..red_rose_1()
    };
    insert(&pool, &second).await.expect("같은 꽃·색의 2번 재료");
}

#[sqlx::test]
async fn rejects_an_asset_for_a_color_the_flower_does_not_have(pool: PgPool) {
    insert_red_rose(&pool).await;
    let blue = Asset {
        color_slug: "blue",
        file: "flowers/rose/blue/1.png",
        ..red_rose_1()
    };
    assert_violation(
        insert(&pool, &blue).await,
        ErrorKind::ForeignKeyViolation,
        "없는 색",
    );
}

#[sqlx::test]
async fn rejects_non_positive_variant_and_size(pool: PgPool) {
    insert_red_rose(&pool).await;
    let cases = [
        (
            "variant 0",
            Asset {
                variant: 0,
                ..red_rose_1()
            },
        ),
        (
            "width 0",
            Asset {
                width: 0,
                ..red_rose_1()
            },
        ),
        (
            "height -1",
            Asset {
                height: -1,
                ..red_rose_1()
            },
        ),
    ];
    for (case, asset) in cases {
        assert_check_violation(insert(&pool, &asset).await, case);
    }
}

#[sqlx::test]
async fn rejects_blank_file_and_workflow(pool: PgPool) {
    insert_red_rose(&pool).await;
    for blank in ["", "   "] {
        let file = Asset {
            file: blank,
            ..red_rose_1()
        };
        assert_check_violation(insert(&pool, &file).await, "file");
        let workflow = Asset {
            workflow: blank,
            ..red_rose_1()
        };
        assert_check_violation(insert(&pool, &workflow).await, "workflow");
    }
}

#[sqlx::test]
async fn rejects_the_same_variant_twice(pool: PgPool) {
    insert_red_rose(&pool).await;
    insert(&pool, &red_rose_1()).await.unwrap();
    let again = Asset {
        file: "flowers/rose/red/1-again.png",
        ..red_rose_1()
    };
    assert_violation(
        insert(&pool, &again).await,
        ErrorKind::UniqueViolation,
        "같은 번호",
    );
}

#[sqlx::test]
async fn rejects_two_assets_pointing_at_the_same_file(pool: PgPool) {
    insert_red_rose(&pool).await;
    insert(&pool, &red_rose_1()).await.unwrap();
    let other = Asset {
        variant: 2,
        ..red_rose_1()
    };
    assert_violation(
        insert(&pool, &other).await,
        ErrorKind::UniqueViolation,
        "같은 파일",
    );
}

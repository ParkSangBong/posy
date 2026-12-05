//! load_catalog_view: 웹 선택 화면용 카탈로그(이름, 색 hex, 꽃말 문장).

use std::path::Path;

use api::catalog::{MeaningView, SizeView, WrappingView, load_catalog_view};
use sqlx::PgPool;

async fn seeded(pool: &PgPool) {
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../db/seed");
    db::seed::load_seed(pool, &seed).await.unwrap();
}

fn meaning(culture: &str, meaning: &str, caution: bool) -> MeaningView {
    MeaningView {
        culture: culture.into(),
        meaning: meaning.into(),
        caution,
    }
}

#[sqlx::test(migrations = "../db/migrations")]
async fn flowers_have_names_roles_and_meanings(pool: PgPool) {
    seeded(&pool).await;
    let view = load_catalog_view(&pool).await.unwrap();

    assert_eq!(view.flowers.len(), 20);
    assert!(view.flowers.windows(2).all(|w| w[0].slug < w[1].slug));
    let rose = view.flowers.iter().find(|f| f.slug == "rose").unwrap();
    assert_eq!(rose.name_ko, "장미");
    assert_eq!(rose.role, "main");
    assert_eq!(rose.available_months, (1..=12).collect::<Vec<u8>>());
    // 꽃 전체 꽃말 (색이 없는 행), KR → WEST 순
    assert_eq!(
        rose.meanings,
        [
            meaning("kr", "사랑, 아름다움", false),
            meaning("west", "love, beauty", false)
        ]
    );
    let roles: Vec<&str> = ["gypsophila", "pampas"]
        .iter()
        .map(|slug| {
            view.flowers
                .iter()
                .find(|f| f.slug == *slug)
                .unwrap()
                .role
                .as_str()
        })
        .collect();
    assert_eq!(roles, ["filler", "greenery"]);
}

#[sqlx::test(migrations = "../db/migrations")]
async fn colors_have_names_hex_and_their_own_meanings(pool: PgPool) {
    seeded(&pool).await;
    let view = load_catalog_view(&pool).await.unwrap();
    let rose = view.flowers.iter().find(|f| f.slug == "rose").unwrap();

    let slugs: Vec<&str> = rose.colors.iter().map(|c| c.slug.as_str()).collect();
    assert_eq!(
        slugs,
        ["cream", "hot_pink", "light_pink", "red", "white", "yellow"]
    );
    let yellow = rose.colors.iter().find(|c| c.slug == "yellow").unwrap();
    assert_eq!(
        (yellow.name_ko.as_str(), yellow.hex.as_str()),
        ("노랑", "#F6D13A")
    );
    assert_eq!(
        yellow.meanings,
        [
            meaning("kr", "질투, 이별", true),
            meaning("west", "friendship, joy", false)
        ]
    );
    // 꽃말이 없는 색은 빈 목록
    let cream = rose.colors.iter().find(|c| c.slug == "cream").unwrap();
    assert!(cream.meanings.is_empty());
}

#[sqlx::test(migrations = "../db/migrations")]
async fn sizes_and_wrappings_use_lowercase_codes(pool: PgPool) {
    seeded(&pool).await;
    let view = load_catalog_view(&pool).await.unwrap();

    let codes: Vec<&str> = view.sizes.iter().map(|s| s.code.as_str()).collect();
    assert_eq!(codes, ["single", "s", "m", "l"]);
    assert_eq!(
        view.sizes[1],
        SizeView {
            code: "s".into(),
            stems_hard_min: 3,
            stems_recommended_min: 5,
            stems_recommended_max: 10,
            stems_hard_max: 15,
        }
    );
    // 첫 포장지가 빌더의 기본값이다
    assert_eq!(
        view.wrappings[0],
        WrappingView {
            slug: "kraft".into(),
            name_ko: "크라프트".into(),
            hex: "#C8A27A".into(),
        }
    );
    assert_eq!(view.wrappings.len(), 8);
}

#[sqlx::test(migrations = "../db/migrations")]
async fn serializes_to_the_json_the_web_reads(pool: PgPool) {
    seeded(&pool).await;
    let view = load_catalog_view(&pool).await.unwrap();
    let json = serde_json::to_value(&view).unwrap();

    let hydrangea = json["flowers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["slug"] == "hydrangea")
        .unwrap();
    assert_eq!(hydrangea["name_ko"], "수국");
    assert_eq!(hydrangea["meanings"][0]["culture"], "kr");
    assert_eq!(hydrangea["meanings"][0]["caution"], true);
    assert_eq!(json["sizes"][2]["code"], "m");
}

#[sqlx::test(migrations = "../db/migrations")]
async fn retired_flowers_are_left_out(pool: PgPool) {
    seeded(&pool).await;
    sqlx::query("UPDATE flowers SET retired = true WHERE slug = 'tulip'")
        .execute(&pool)
        .await
        .unwrap();

    let catalog = load_catalog_view(&pool).await.unwrap();
    assert_eq!(catalog.flowers.len(), 19);
    assert!(catalog.flowers.iter().all(|f| f.slug != "tulip"));
}

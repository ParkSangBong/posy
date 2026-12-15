//! load_catalog: 실제 시드 CSV를 넣은 DB에서 카탈로그를 읽는다.

use std::path::Path;

use api::catalog::load_catalog;
use bouquet_core::catalog::{Culture, Role, SizeCode, SizeSpec};
use sqlx::PgPool;

async fn seeded(pool: &PgPool) {
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../db/seed");
    db::seed::load_seed(pool, &seed).await.unwrap();
}

#[sqlx::test(migrations = "../db/migrations")]
async fn loads_flowers_in_slug_order_and_wrappings_in_seed_order(pool: PgPool) {
    seeded(&pool).await;
    let catalog = load_catalog(&pool).await.unwrap();

    let slugs: Vec<&str> = catalog.flowers.iter().map(|f| f.slug.as_str()).collect();
    assert_eq!(
        slugs,
        [
            "calla",
            "carnation",
            "delphinium",
            "freesia",
            "gerbera",
            "gypsophila",
            "hydrangea",
            "lagurus",
            "lily",
            "lisianthus",
            "matricaria",
            "pampas",
            "peony",
            "ranunculus",
            "rose",
            "statice",
            "stock",
            "sunflower",
            "tulip",
            "waxflower",
        ]
    );
    assert_eq!(
        catalog.wrappings,
        [
            "kraft", "white", "pink", "lavender", "sky", "mint", "burgundy", "black"
        ]
    );
}

#[sqlx::test(migrations = "../db/migrations")]
async fn flower_fields_and_colors_come_from_their_tables(pool: PgPool) {
    seeded(&pool).await;
    let catalog = load_catalog(&pool).await.unwrap();
    let find = |slug: &str| catalog.flowers.iter().find(|f| f.slug == slug).unwrap();

    let rose = find("rose");
    assert_eq!(rose.role, Role::Main);
    assert_eq!(rose.head_size_mm, 70);
    assert_eq!(rose.available_months, (1..=12).collect::<Vec<u8>>());
    let colors: Vec<&str> = rose.colors.iter().map(|c| c.slug.as_str()).collect();
    assert_eq!(
        colors,
        ["cream", "hot_pink", "light_pink", "red", "white", "yellow"]
    );

    assert_eq!(find("gypsophila").role, Role::Filler);
    assert_eq!(find("pampas").role, Role::Greenery);
    // 제철이 일부 달뿐인 꽃 (시드: 겨울~봄)
    assert_eq!(find("tulip").available_months, [12, 1, 2, 3, 4]);
}

#[sqlx::test(migrations = "../db/migrations")]
async fn caution_meanings_go_to_the_flower_or_the_color(pool: PgPool) {
    seeded(&pool).await;
    let catalog = load_catalog(&pool).await.unwrap();
    let find = |slug: &str| catalog.flowers.iter().find(|f| f.slug == slug).unwrap();
    let color = |flower: &str, color: &str| {
        find(flower)
            .colors
            .iter()
            .find(|c| c.slug == color)
            .unwrap()
            .caution_in
            .clone()
    };

    // 색 꽃말: 노란 장미는 한국에서만 조심
    assert_eq!(color("rose", "yellow"), [Culture::Kr]);
    assert!(find("rose").caution_in.is_empty());
    // 조심할 꽃말이 아닌 것은 넣지 않는다
    assert!(color("rose", "red").is_empty());
    // 문화권 둘 다
    assert_eq!(color("carnation", "yellow"), [Culture::Kr, Culture::West]);
    // 꽃 전체 꽃말: 수국
    assert_eq!(find("hydrangea").caution_in, [Culture::Kr]);
}

#[sqlx::test(migrations = "../db/migrations")]
async fn size_ranges_come_from_bouquet_sizes(pool: PgPool) {
    seeded(&pool).await;
    let catalog = load_catalog(&pool).await.unwrap();

    let codes: Vec<SizeCode> = catalog.sizes.iter().map(|s| s.code).collect();
    assert_eq!(
        codes,
        [SizeCode::Single, SizeCode::S, SizeCode::M, SizeCode::L]
    );
    assert_eq!(
        catalog.sizes[2],
        SizeSpec {
            code: SizeCode::M,
            stems_hard_min: 8,
            stems_recommended_min: 11,
            stems_recommended_max: 20,
            stems_hard_max: 30,
        }
    );
}

#[sqlx::test(migrations = "../db/migrations")]
async fn empty_database_gives_an_empty_catalog(pool: PgPool) {
    let catalog = load_catalog(&pool).await.unwrap();
    assert!(catalog.flowers.is_empty() && catalog.wrappings.is_empty() && catalog.sizes.is_empty());
}

#[sqlx::test(migrations = "../db/migrations")]
async fn retired_flowers_are_left_out(pool: PgPool) {
    seeded(&pool).await;
    sqlx::query("UPDATE flowers SET retired = true WHERE slug = 'tulip'")
        .execute(&pool)
        .await
        .unwrap();

    let catalog = load_catalog(&pool).await.unwrap();
    assert_eq!(catalog.flowers.len(), 19);
    assert!(catalog.flowers.iter().all(|f| f.slug != "tulip"));
}

#[sqlx::test(migrations = "../db/migrations")]
async fn loads_flower_prices(pool: PgPool) {
    seeded(&pool).await;
    let catalog = load_catalog(&pool).await.unwrap();
    // 고를 수 있는 꽃마다 꽃값이 실린다
    for f in &catalog.flowers {
        assert!(
            catalog.prices.iter().any(|p| p.flower == f.slug),
            "{}: 꽃값이 없다",
            f.slug
        );
    }
    // 열이 뒤바뀌지 않았는지 실제 값 하나로 확인한다(시드 꽃값을 새로 고치면 이 숫자도 바꾼다)
    let rose = catalog.prices.iter().find(|p| p.flower == "rose").unwrap();
    assert_eq!((rose.won_per_bunch, rose.stems_per_bunch), (9_734, 10));
}

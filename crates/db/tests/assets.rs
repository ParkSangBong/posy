//! `load_assets` 통합 테스트. 시드(seed_ok: 장미 빨강·연핑크, 튤립 노랑)를 먼저 넣고
//! tests/fixtures/assets_*/manifest.json을 가져온다.
//! - assets_ok: 빨간 장미 1·2번, 노란 튤립 1번
//! - assets_unknown_color: 위 + 장미에 없는 파란색 재료
//! - assets_broken: 깨진 JSON

use std::path::PathBuf;

use db::seed::{SeedError, load_assets, load_seed};
use sqlx::PgPool;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

async fn seeded(pool: &PgPool) {
    load_seed(pool, &fixture("seed_ok")).await.unwrap();
}

async fn count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM flower_assets")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn loads_every_entry_of_the_manifest(pool: PgPool) {
    seeded(&pool).await;
    let n = load_assets(&pool, &fixture("assets_ok/manifest.json"))
        .await
        .unwrap();
    assert_eq!(n, 3);
    assert_eq!(count(&pool).await, 3);
    let (file, width, height): (String, i32, i32) = sqlx::query_as(
        "SELECT file, width, height FROM flower_assets WHERE flower_slug = 'tulip' AND variant = 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (file.as_str(), width, height),
        ("flowers/tulip/yellow/1.png", 260, 512)
    );
}

#[sqlx::test]
async fn loading_twice_keeps_the_same_rows_and_restores_values(pool: PgPool) {
    seeded(&pool).await;
    let manifest = fixture("assets_ok/manifest.json");
    load_assets(&pool, &manifest).await.unwrap();
    sqlx::query("UPDATE flower_assets SET width = 1 WHERE variant = 2")
        .execute(&pool)
        .await
        .unwrap();
    load_assets(&pool, &manifest).await.unwrap();
    assert_eq!(count(&pool).await, 3);
    let width: i32 = sqlx::query_scalar("SELECT width FROM flower_assets WHERE variant = 2")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(width, 400);
}

#[sqlx::test]
async fn missing_manifest_loads_nothing(pool: PgPool) {
    seeded(&pool).await;
    let n = load_assets(&pool, &fixture("no_such_dir/manifest.json"))
        .await
        .unwrap();
    assert_eq!((n, count(&pool).await), (0, 0));
}

#[sqlx::test]
async fn rolls_back_when_an_entry_has_an_unknown_color(pool: PgPool) {
    seeded(&pool).await;
    let result = load_assets(&pool, &fixture("assets_unknown_color/manifest.json")).await;
    assert!(matches!(result, Err(SeedError::Db(_))), "{result:?}");
    assert_eq!(count(&pool).await, 0);
}

#[sqlx::test]
async fn broken_manifest_is_reported_with_its_file(pool: PgPool) {
    seeded(&pool).await;
    let result = load_assets(&pool, &fixture("assets_broken/manifest.json")).await;
    assert!(
        matches!(&result, Err(SeedError::Json { file, .. }) if file.ends_with("manifest.json")),
        "{result:?}"
    );
}

//! `load_seed` 통합 테스트. 시드 CSV는 `tests/fixtures/` 아래 폴더에 있다.
//! - seed_ok: 정상 시드 (꽃 2, 색 3, 꽃말 4, 크기 2, 포장지 2, 꽃값 2)
//! - seed_unknown_color: 꽃말 하나가 장미에 없는 색(blue)을 가리킨다
//! - seed_bad_months: 3번째 줄 튤립의 달에 3월이 두 번 있다
//! - seed_retired: seed_ok에 retired 칸을 더하고 튤립만 숨겼다
//! - seed_wrapping_order: seed_ok에서 포장지 순서만 화이트, 크라프트로 뒤집었다

use std::path::PathBuf;

use db::seed::{SeedError, load_seed};
use sqlx::PgPool;

fn fixture(name: &str) -> PathBuf {
    // env!: 컴파일할 때 환경 변수 값을 문자열로 넣는다.
    // CARGO_MANIFEST_DIR은 이 크레이트(crates/db)의 경로라서 어디서 실행해도 같은 폴더를 찾는다
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    // 테이블 이름은 바인딩($1)으로 넘길 수 없어서 문자열로 만든다. sqlx 0.9는 이렇게 만든 SQL을
    // 기본으로 거부한다(SQL 주입 방지). 테스트 코드의 고정값만 넣으므로 AssertSqlSafe로 허용한다
    let sql = format!("SELECT count(*) FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .unwrap()
}

// (테이블, 기대 행 수) 목록을 한 번에 확인한다
async fn assert_counts(pool: &PgPool, expected: [(&str, i64); 6]) {
    for (table, n) in expected {
        assert_eq!(count(pool, table).await, n, "{table}");
    }
}

const SEED_OK_COUNTS: [(&str, i64); 6] = [
    ("flowers", 2),
    ("flower_colors", 3),
    ("flower_meanings", 4),
    ("bouquet_sizes", 2),
    ("wrappings", 2),
    ("flower_prices", 2),
];

#[sqlx::test]
async fn loads_every_table(pool: PgPool) {
    load_seed(&pool, &fixture("seed_ok")).await.unwrap();
    assert_counts(&pool, SEED_OK_COUNTS).await;
}

#[sqlx::test]
async fn keeps_months_in_written_order(pool: PgPool) {
    load_seed(&pool, &fixture("seed_ok")).await.unwrap();
    let months: Vec<i16> =
        sqlx::query_scalar("SELECT available_months FROM flowers WHERE slug = 'tulip'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(months, vec![12, 1, 2, 3, 4]);
}

#[sqlx::test]
async fn stores_empty_color_cell_as_null(pool: PgPool) {
    // 꽃말 CSV의 빈 color_slug 칸은 "꽃 전체 꽃말"(NULL)이어야 한다. 빈 문자열이면 안 된다
    load_seed(&pool, &fixture("seed_ok")).await.unwrap();
    let whole: i64 =
        sqlx::query_scalar("SELECT count(*) FROM flower_meanings WHERE color_slug IS NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(whole, 2);
}

#[sqlx::test]
async fn loading_twice_gives_same_counts(pool: PgPool) {
    load_seed(&pool, &fixture("seed_ok")).await.unwrap();
    load_seed(&pool, &fixture("seed_ok"))
        .await
        .expect("두 번째 적재도 성공해야 한다");
    assert_counts(&pool, SEED_OK_COUNTS).await;
}

#[sqlx::test]
async fn reloading_restores_csv_values(pool: PgPool) {
    // upsert 확인: DB 값이 CSV와 달라졌으면 다시 적재할 때 CSV 값으로 돌아온다
    load_seed(&pool, &fixture("seed_ok")).await.unwrap();
    sqlx::query("UPDATE flowers SET name_ko = '바뀐 이름' WHERE slug = 'rose'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE flower_meanings SET meaning = '바뀐 꽃말' WHERE color_slug = 'red'")
        .execute(&pool)
        .await
        .unwrap();

    load_seed(&pool, &fixture("seed_ok")).await.unwrap();

    let name: String = sqlx::query_scalar("SELECT name_ko FROM flowers WHERE slug = 'rose'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "장미");
    let meaning: String =
        sqlx::query_scalar("SELECT meaning FROM flower_meanings WHERE color_slug = 'red'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(meaning, "열정");
}

#[sqlx::test]
async fn reloading_restores_flower_prices(pool: PgPool) {
    load_seed(&pool, &fixture("seed_ok")).await.unwrap();
    sqlx::query(
        "UPDATE flower_prices SET won_per_bunch = 1, stems_per_bunch = 1 WHERE flower_slug = 'rose'",
    )
    .execute(&pool)
    .await
    .unwrap();

    load_seed(&pool, &fixture("seed_ok")).await.unwrap();

    let price: (i32, i16) = sqlx::query_as(
        "SELECT won_per_bunch, stems_per_bunch FROM flower_prices WHERE flower_slug = 'rose'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(price, (9734, 10));
}

#[sqlx::test]
async fn rolls_back_everything_when_a_row_fails(pool: PgPool) {
    let result = load_seed(&pool, &fixture("seed_unknown_color")).await;
    assert!(matches!(result, Err(SeedError::Db(_))), "{result:?}");
    // 꽃과 색은 꽃말보다 먼저 들어가지만, 트랜잭션이 취소되어 남지 않아야 한다
    assert_counts(
        &pool,
        [
            ("flowers", 0),
            ("flower_colors", 0),
            ("flower_meanings", 0),
            ("bouquet_sizes", 0),
            ("wrappings", 0),
            ("flower_prices", 0),
        ],
    )
    .await;
}

#[sqlx::test]
async fn reports_bad_months_with_file_and_line(pool: PgPool) {
    let result = load_seed(&pool, &fixture("seed_bad_months")).await;
    match result {
        Err(SeedError::Csv { file, source }) => {
            assert_eq!(file, "flowers.csv");
            assert_eq!(source.position().map(|p| p.line()), Some(3), "{source}");
        }
        other => panic!("Csv 에러여야 한다: {other:?}"),
    }
}

#[sqlx::test]
async fn reports_missing_file_by_name(pool: PgPool) {
    let result = load_seed(&pool, &fixture("no_such_dir")).await;
    match result {
        Err(SeedError::Io { file, .. }) => assert_eq!(file, "flowers.csv"),
        other => panic!("Io 에러여야 한다: {other:?}"),
    }
}

// 시드에서 숨긴 꽃 slug 목록
async fn retired(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT slug FROM flowers WHERE retired ORDER BY slug")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn flowers_without_a_retired_column_stay_visible(pool: PgPool) {
    load_seed(&pool, &fixture("seed_ok")).await.unwrap();
    assert!(retired(&pool).await.is_empty());
}

#[sqlx::test]
async fn reads_the_retired_column(pool: PgPool) {
    load_seed(&pool, &fixture("seed_retired")).await.unwrap();
    assert_eq!(retired(&pool).await, ["tulip"]);
}

#[sqlx::test]
async fn reloading_without_the_flag_brings_a_flower_back(pool: PgPool) {
    // upsert가 retired도 CSV 값으로 되돌린다
    load_seed(&pool, &fixture("seed_retired")).await.unwrap();
    load_seed(&pool, &fixture("seed_ok")).await.unwrap();
    assert!(retired(&pool).await.is_empty());
}

#[sqlx::test]
async fn keeps_wrappings_in_csv_order(pool: PgPool) {
    load_seed(&pool, &fixture("seed_wrapping_order"))
        .await
        .unwrap();
    let slugs: Vec<String> = sqlx::query_scalar("SELECT slug FROM wrappings ORDER BY position")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(slugs, ["white", "kraft"]);
}

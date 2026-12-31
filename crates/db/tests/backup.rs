//! 백업에 개인정보가 들어가지 않는지 확인한다(ADR-0014).
//! 내용을 백업하지 않는 표는 `scripts/db-backup.filter`에 적는다.

use std::collections::BTreeSet;

use sqlx::PgPool;

/// 내용까지 백업하는 표. 개인정보(IP, 이용자가 쓴 글)가 없어야 한다
const BACKED_UP: &[&str] = &[
    "_sqlx_migrations",
    "bouquet_sizes",
    "deletions",
    "flower_assets",
    "flower_colors",
    "flower_meanings",
    "flower_prices",
    "flowers",
    "photo_jobs",
    "previews",
    "wrappings",
];

// 내용을 빼는 표. include_str!: 컴파일할 때 파일 내용을 문자열로 넣는다
fn left_out() -> BTreeSet<String> {
    include_str!("../../../scripts/db-backup.filter")
        .lines()
        .filter_map(|line| line.strip_prefix("exclude table_data public."))
        .map(str::to_string)
        .collect()
}

#[sqlx::test]
async fn every_table_is_either_backed_up_or_left_out(pool: PgPool) {
    let tables: Vec<String> =
        sqlx::query_scalar("SELECT tablename::text FROM pg_tables WHERE schemaname = 'public'")
            .fetch_all(&pool)
            .await
            .unwrap();
    let mut decided = left_out();
    decided.extend(BACKED_UP.iter().map(|t| t.to_string()));
    assert_eq!(
        BTreeSet::from_iter(tables),
        decided,
        "새 표는 백업할지 정한다: 개인정보가 있거나 곧 지울 내용이면 db-backup.filter에, 아니면 BACKED_UP에 적는다"
    );
}

#[sqlx::test]
async fn tables_with_an_ip_or_a_user_sentence_are_left_out(pool: PgPool) {
    // ip: 요청한 사람의 주소, request: 추천받으려고 쓴 문장
    let private: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT table_name::text FROM information_schema.columns
         WHERE table_schema = 'public' AND column_name IN ('ip', 'request')",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(!private.is_empty());
    for table in private {
        assert!(left_out().contains(&table), "{table}의 내용이 백업된다");
    }
}

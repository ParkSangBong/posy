// migrations = false: 마이그레이션을 하나도 적용하지 않은 빈 DB로 시작한다(운영 DB를 처음 켤 때와 같다)
use sqlx::PgPool;

async fn photo_column_exists(pool: &PgPool) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
                        WHERE table_name = 'photo_jobs' AND column_name = 'photo')",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn an_empty_database_gets_every_table(pool: PgPool) {
    assert!(!photo_column_exists(&pool).await);
    db::migrate(&pool).await.unwrap();
    // 마지막 마이그레이션(0010: photo_png → photo)까지 적용됐다
    assert!(photo_column_exists(&pool).await);
}

#[sqlx::test(migrations = false)]
async fn migrating_again_changes_nothing(pool: PgPool) {
    // API는 켜질 때마다 부른다. 이미 적용된 것은 건너뛴다
    db::migrate(&pool).await.unwrap();
    db::migrate(&pool).await.unwrap();
    assert!(photo_column_exists(&pool).await);
}

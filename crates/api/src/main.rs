//! API 서버 실행 파일. `just api`로 실행한다(시드를 먼저 넣는다).
//!
//! 환경 변수: DATABASE_URL(필수, justfile이 넣어 준다), API_ADDR(기본 127.0.0.1:8080)

use std::error::Error;
use std::sync::Arc;

use api::catalog::load_catalog_view;
use api::routes::{AppState, router};
use sqlx::PgPool;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // 로그를 터미널에 찍는다 (tracing::info! 등)
    tracing_subscriber::fmt::init();

    let database_url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL이 없다")?;
    let addr = std::env::var("API_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());

    let pool = PgPool::connect(&database_url).await?;
    let catalog_view = load_catalog_view(&pool).await?;
    if catalog_view.flowers.is_empty() {
        tracing::warn!("카탈로그가 비어 있다. `just seed`로 시드를 먼저 넣는다");
    }
    let app = router(AppState {
        catalog_view: Arc::new(catalog_view),
    });

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("API 서버: http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

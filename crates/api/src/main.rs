//! API 서버 실행 파일. `just api`로 실행한다(시드를 먼저 넣는다).
//!
//! 환경 변수: DATABASE_URL(필수, justfile이 넣어 준다), API_ADDR(기본 127.0.0.1:8080),
//! ASSETS_DIR(꽃 재료 폴더, 기본 레포의 assets/), WORKER_TOKEN(워커 API 토큰, 없으면 워커 API를 끈다),
//! PUBSUB_TOPIC(새 작업을 알릴 토픽 projects/…/topics/…, 없으면 알리지 않는다. Cloud Run에서만 쓴다),
//! WORKER_SUBSCRIPTION·WORKER_PUBSUB_SA(워커가 신호를 받을 구독과 구독 전용 서비스 계정. 둘 다 있어야 토큰을 대신 받아 준다),
//! PROXY_SECRET(웹 서버만 아는 비밀값. 있으면 Vercel을 거친 요청만 받는다. 없으면 검사하지 않는다, ADR-0011)

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use api::catalog::{load_catalog, load_catalog_view};
use api::routes::{AppState, router};
use api::wake::{SubscriberTokens, Waker};
use render::assets::AssetLibrary;
use sqlx::PgPool;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // 로그를 터미널에 찍는다 (tracing::info! 등)
    tracing_subscriber::fmt::init();

    let database_url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL이 없다")?;
    let addr = std::env::var("API_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let assets_dir = std::env::var("ASSETS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets"));

    let pool = PgPool::connect(&database_url).await?;
    // 배포한 코드가 기대하는 표 모양을 맞춘다. 표를 바꾸는 배포에서 마이그레이션을 깜빡해도 API가 깨지지 않는다.
    // 꽃 데이터(시드)는 자주 바뀌지 않아서 지금처럼 `just seed`로 따로 넣는다
    db::migrate(&pool).await?;
    let catalog = load_catalog(&pool).await?;
    let catalog_view = load_catalog_view(&pool).await?;
    if catalog_view.flowers.is_empty() {
        tracing::warn!("카탈로그가 비어 있다. `just seed`로 시드를 먼저 넣는다");
    }
    let library = AssetLibrary::load(&assets_dir)?;
    let worker_token = std::env::var("WORKER_TOKEN").ok().filter(|t| !t.is_empty());
    if worker_token.is_none() {
        tracing::warn!("WORKER_TOKEN이 없어서 워커 API를 모두 거절한다");
    }
    let proxy_secret = std::env::var("PROXY_SECRET").ok().filter(|t| !t.is_empty());
    if proxy_secret.is_none() {
        tracing::warn!("PROXY_SECRET이 없어서 Vercel을 거치지 않은 요청도 받는다(로컬 개발용)");
    }
    let topic = std::env::var("PUBSUB_TOPIC").ok().filter(|t| !t.is_empty());
    if topic.is_none() {
        tracing::info!("PUBSUB_TOPIC이 없어서 새 작업을 워커에게 알리지 않는다");
    }
    let subscriber = match (
        env_nonempty("WORKER_SUBSCRIPTION"),
        env_nonempty("WORKER_PUBSUB_SA"),
    ) {
        (Some(subscription), Some(account)) => Some(Arc::new(SubscriberTokens::on_cloud_run(
            account,
            subscription,
        ))),
        _ => None,
    };
    let app = router(AppState {
        pool,
        catalog: Arc::new(catalog),
        catalog_view: Arc::new(catalog_view),
        library: Arc::new(library),
        sketches: Arc::default(),
        drafts: Arc::default(),
        worker_token: worker_token.map(Arc::from),
        proxy_secret: proxy_secret.map(Arc::from),
        waker: topic.map(|t| Arc::new(Waker::on_cloud_run(t))),
        subscriber,
    });

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("API 서버: http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

// 비어 있지 않은 환경 변수만
fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

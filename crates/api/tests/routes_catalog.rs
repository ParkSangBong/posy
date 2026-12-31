//! GET /api/catalog: 서버를 띄우지 않고 라우터에 요청을 바로 넣어 확인한다.

use std::path::Path;
use std::sync::Arc;

use api::catalog::{load_catalog, load_catalog_view};
use api::routes::{AppState, router};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use sqlx::PgPool;
// oneshot: 라우터(tower 서비스)에 요청 하나를 넣고 응답을 받는다
use tower::ServiceExt;

async fn app(pool: &PgPool) -> axum::Router {
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../db/seed");
    db::seed::load_seed(pool, &seed).await.unwrap();
    router(AppState {
        pool: pool.clone(),
        catalog: Arc::new(load_catalog(pool).await.unwrap()),
        catalog_view: Arc::new(load_catalog_view(pool).await.unwrap()),
        // 카탈로그 응답에는 꽃 재료가 필요 없다
        library: Arc::new(render::assets::AssetLibrary::default()),
        sketches: Arc::default(),
        drafts: Arc::default(),
        worker_token: None,
        proxy_secret: None,
        waker: None,
        subscriber: None,
    })
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

#[sqlx::test(migrations = "../db/migrations")]
async fn catalog_is_served_as_json(pool: PgPool) {
    let response = app(&pool).await.oneshot(get("/api/catalog")).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["flowers"].as_array().unwrap().len(), 20);
    assert_eq!(json["flowers"][0]["slug"], "calla");
    assert_eq!(json["sizes"][0]["code"], "single");
    assert_eq!(json["wrappings"][0]["slug"], "kraft");
}

#[sqlx::test(migrations = "../db/migrations")]
async fn unknown_path_is_404(pool: PgPool) {
    let response = app(&pool).await.oneshot(get("/api/nope")).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../db/migrations")]
async fn catalog_only_answers_get(pool: PgPool) {
    let request = Request::post("/api/catalog").body(Body::empty()).unwrap();
    let response = app(&pool).await.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

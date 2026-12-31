//! 테스트 도우미: 실제 시드를 넣은 DB와, 재료 PNG 없이 만든 꽃 재료로 AppState를 만든다.

use std::path::Path;
use std::sync::Arc;

use render::assets::{AssetImage, AssetLibrary};
use render::png::svg_to_png;
use sqlx::PgPool;

use crate::catalog::{CatalogView, load_catalog, load_catalog_view};
use crate::routes::AppState;

/// 시드를 넣고 카탈로그·꽃 재료까지 갖춘 상태
pub async fn test_state(pool: PgPool) -> AppState {
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../db/seed");
    db::seed::load_seed(&pool, &seed).await.unwrap();
    let catalog = load_catalog(&pool).await.unwrap();
    let view = load_catalog_view(&pool).await.unwrap();
    let library = fake_library(&view);
    AppState {
        pool,
        catalog: Arc::new(catalog),
        catalog_view: Arc::new(view),
        library: Arc::new(library),
        sketches: Arc::default(),
        drafts: Arc::default(),
        worker_token: Some(WORKER_TOKEN.into()),
        proxy_secret: None,
        waker: None,
        subscriber: None,
    }
}

/// 왼쪽 절반은 빨강, 오른쪽 절반은 파랑인 16×8 PNG (좌우 뒤집기 확인용)
pub fn red_blue_png() -> Vec<u8> {
    // RgbImage::from_fn: (x, y)마다 색을 정해 이미지를 만든다
    let image = image::RgbImage::from_fn(16, 8, |x, _| {
        if x < 8 {
            image::Rgb([255, 0, 0])
        } else {
            image::Rgb([0, 0, 255])
        }
    });
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

/// 테스트 상태의 워커 토큰
pub const WORKER_TOKEN: &str = "test-worker-token";

// 카탈로그의 꽃·색마다 그 색 hex로 칠한 작은 PNG 한 장 (CI에는 진짜 재료가 없다)
fn fake_library(view: &CatalogView) -> AssetLibrary {
    let kinds = view
        .flowers
        .iter()
        .flat_map(|f| f.colors.iter().map(move |c| (f.slug.as_str(), c)))
        .map(|(flower, color)| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="{}"/></svg>"#,
                color.hex
            );
            let image = AssetImage {
                png: svg_to_png(&svg).unwrap(),
                width: 16,
                height: 16,
                lean_deg: 0.0,
            };
            (flower, color.slug.as_str(), vec![image])
        })
        .collect();
    AssetLibrary::from_images(kinds)
}

/// photo_jobs 행 수
pub async fn job_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM photo_jobs")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// previews 행 수
pub async fn preview_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM previews")
        .fetch_one(pool)
        .await
        .unwrap()
}

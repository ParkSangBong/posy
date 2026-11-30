//! 여러 모듈의 테스트가 함께 쓰는 도우미: 가짜 ComfyUI와 테스트용 PNG.

use std::time::Duration;

use image::{Rgba, RgbaImage};
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::generate::GenerateOptions;

pub(crate) fn fast() -> GenerateOptions {
    GenerateOptions {
        max_attempts: 3,
        poll: Duration::from_millis(5),
        timeout: Duration::from_secs(5),
    }
}

// 투명 캔버스 가운데에 rgb 색 사각형이 있는 PNG (ComfyUI가 돌려줄 재료 흉내)
pub(crate) fn png(rgb: [u8; 3]) -> Vec<u8> {
    let image = RgbaImage::from_fn(64, 64, |x, y| {
        if (16..48).contains(&x) && (16..48).contains(&y) {
            Rgba([rgb[0], rgb[1], rgb[2], 255])
        } else {
            Rgba([255, 255, 255, 0])
        }
    });
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    bytes
}

pub(crate) const YELLOW: [u8; 3] = [246, 209, 58];
pub(crate) const ORANGE: [u8; 3] = [232, 115, 30];

// 업로드·작업 넣기·완료 응답을 갖춘 가짜 ComfyUI. /view 응답은 테스트마다 붙인다
pub(crate) async fn fake_comfyui() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/upload/image"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({ "name": "white.png" })),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/prompt"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({ "prompt_id": "p1" })),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path_regex("^/history/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({ "p1": {
            "status": { "status_str": "success", "completed": true },
            "outputs": { "20": { "images": [{ "filename": "a.png", "subfolder": "", "type": "output" }] } }
        } })))
        .mount(&server)
        .await;
    server
}

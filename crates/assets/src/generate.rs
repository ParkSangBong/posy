//! 재료 한 장을 끝까지 만든다: 흰 캔버스 올리기 → 워크플로 실행 → 결과 받기 → 투명 여백 잘라내기
//! → 큰 색 실수 검사. 실수가 있으면 seed를 바꿔 다시 만든다.

use std::time::Duration;

use comfy::{Client, ComfyError};
use image::RgbaImage;

use crate::image_ops::{ColorProblem, MAX_SIDE, check_color, parse_hex, trim_to_alpha};
use crate::prompt::{AssetSpec, build_prompt};
use crate::workflow::{SAVE_NODE, asset_workflow};

/// 흰 캔버스 크기 (재료 실험과 같음)
pub const CANVAS_SIZE: u32 = 1024;

#[derive(Debug, Clone)]
pub struct GenerateOptions {
    /// 색 검사에 떨어지면 seed를 바꿔 이 횟수까지 만든다
    pub max_attempts: u32,
    /// 작업이 끝났는지 확인하는 간격
    pub poll: Duration,
    /// 한 장을 기다리는 최대 시간
    pub timeout: Duration,
}

impl Default for GenerateOptions {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            poll: Duration::from_secs(2),
            // 첫 장은 모델을 불러오느라 3분 가까이 걸렸다
            timeout: Duration::from_secs(600),
        }
    }
}

/// 검사를 통과한 재료
#[derive(Debug, Clone)]
pub struct GeneratedAsset {
    /// 투명 여백을 잘라낸 이미지 (긴 변 최대 512px)
    pub image: RgbaImage,
    /// 통과한 시도의 seed (같은 seed로 다시 만들 수 있게 기록한다)
    pub seed: u64,
    /// 몇 번째 시도에서 통과했나 (1부터)
    pub attempts: u32,
    pub prompt: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error(transparent)]
    Comfy(#[from] ComfyError),
    #[error("결과 이미지를 읽을 수 없다: {0}")]
    Image(#[from] image::ImageError),
    #[error("{attempts}번 만들어도 색 검사를 통과하지 못했다 (마지막: {last:?})")]
    ColorRejected { attempts: u32, last: ColorProblem },
}

/// 재료 한 장을 만든다. 시도마다 seed는 base_seed, base_seed + 1, ... 이다
pub async fn generate_asset(
    client: &Client,
    spec: &AssetSpec,
    base_seed: u64,
    options: &GenerateOptions,
) -> Result<GeneratedAsset, AssetError> {
    let canvas = client
        .upload_image("posy_white_canvas.png", white_canvas_png()?)
        .await?;
    let prompt = build_prompt(spec);
    let target = parse_hex(&spec.hex).expect("시드 hex는 DB CHECK로 형식이 보장된다");

    let mut last = ColorProblem::NoColor;
    for attempt in 1..=options.max_attempts {
        let seed = base_seed + u64::from(attempt - 1);
        let prompt_id = client
            .queue_prompt(&asset_workflow(&canvas, &prompt, seed))
            .await?;
        let output = client
            .wait_for_output(&prompt_id, SAVE_NODE, options.poll, options.timeout)
            .await?;
        let png = client.download_image(&output).await?;
        let image = image::load_from_memory(&png)?.to_rgba8();

        // 전부 투명(꽃을 못 그림)이면 색 검사처럼 실패로 보고 다음 seed로
        let Some(trimmed) = trim_to_alpha(&image, MAX_SIDE) else {
            last = ColorProblem::NoColor;
            continue;
        };
        match check_color(&trimmed, target) {
            Ok(()) => {
                return Ok(GeneratedAsset {
                    image: trimmed,
                    seed,
                    attempts: attempt,
                    prompt,
                });
            }
            Err(problem) => last = problem,
        }
    }
    Err(AssetError::ColorRejected {
        attempts: options.max_attempts,
        last,
    })
}

// 1024×1024 흰 캔버스 PNG (Qwen에게 "이 캔버스를 꽃 사진으로 바꿔라"고 시킨다)
fn white_canvas_png() -> Result<Vec<u8>, image::ImageError> {
    let canvas = RgbaImage::from_pixel(CANVAS_SIZE, CANVAS_SIZE, image::Rgba([255, 255, 255, 255]));
    let mut bytes = Vec::new();
    canvas.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::catalog::Role;
    use image::Rgba;
    use wiremock::matchers::{method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn yellow_tulip() -> AssetSpec {
        AssetSpec {
            flower_slug: "tulip".into(),
            flower_en: "tulip".into(),
            role: Role::Main,
            color_slug: "yellow".into(),
            color_en: "yellow".into(),
            hex: "#F6D13A".into(),
        }
    }

    fn fast() -> GenerateOptions {
        GenerateOptions {
            max_attempts: 3,
            poll: Duration::from_millis(5),
            timeout: Duration::from_secs(5),
        }
    }

    // 투명 캔버스 가운데에 rgb 색 사각형이 있는 PNG (ComfyUI가 돌려줄 재료 흉내)
    fn png(rgb: [u8; 3]) -> Vec<u8> {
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

    const YELLOW: [u8; 3] = [246, 209, 58];
    const ORANGE: [u8; 3] = [232, 115, 30];

    // 업로드·작업 넣기·완료 응답을 갖춘 가짜 ComfyUI. /view 응답은 테스트마다 붙인다
    async fn fake_comfyui() -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/upload/image"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({ "name": "white.png" })),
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

    // 가짜 서버가 받은 /prompt 요청들의 seed
    async fn queued_seeds(server: &MockServer) -> Vec<u64> {
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.url.path() == "/prompt")
            .map(|r| {
                let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
                body["prompt"]["14"]["inputs"]["seed"].as_u64().unwrap()
            })
            .collect()
    }

    #[tokio::test]
    async fn makes_a_trimmed_asset_on_the_first_try() {
        let server = fake_comfyui().await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(YELLOW)))
            .mount(&server)
            .await;

        let asset = generate_asset(&Client::new(server.uri()), &yellow_tulip(), 100, &fast())
            .await
            .unwrap();
        assert_eq!((asset.seed, asset.attempts), (100, 1));
        // 32×32 꽃 + 여백 4px
        assert_eq!(asset.image.dimensions(), (40, 40));
        assert_eq!(asset.prompt, crate::prompt::build_prompt(&yellow_tulip()));
        assert_eq!(queued_seeds(&server).await, vec![100]);
    }

    #[tokio::test]
    async fn retries_with_the_next_seed_when_the_color_is_wrong() {
        let server = fake_comfyui().await;
        // 첫 결과는 주황(실패), 그다음은 노랑
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(ORANGE)))
            .up_to_n_times(1)
            .with_priority(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(YELLOW)))
            .mount(&server)
            .await;

        let asset = generate_asset(&Client::new(server.uri()), &yellow_tulip(), 100, &fast())
            .await
            .unwrap();
        assert_eq!((asset.seed, asset.attempts), (101, 2));
        assert_eq!(queued_seeds(&server).await, vec![100, 101]);
    }

    #[tokio::test]
    async fn gives_up_after_max_attempts() {
        let server = fake_comfyui().await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(ORANGE)))
            .mount(&server)
            .await;

        let err = generate_asset(&Client::new(server.uri()), &yellow_tulip(), 100, &fast())
            .await
            .unwrap_err();
        assert!(
            matches!(
                err,
                AssetError::ColorRejected {
                    attempts: 3,
                    last: ColorProblem::HueOff { .. }
                }
            ),
            "{err:?}"
        );
        assert_eq!(queued_seeds(&server).await, vec![100, 101, 102]);
    }

    #[tokio::test]
    async fn uploads_a_white_canvas_once() {
        let server = fake_comfyui().await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(YELLOW)))
            .mount(&server)
            .await;
        generate_asset(&Client::new(server.uri()), &yellow_tulip(), 1, &fast())
            .await
            .unwrap();

        let uploads: Vec<_> = server
            .received_requests()
            .await
            .unwrap()
            .into_iter()
            .filter(|r| r.url.path() == "/upload/image")
            .collect();
        assert_eq!(uploads.len(), 1);
        // 올린 PNG가 1024×1024 흰 캔버스인지 본문에서 이미지를 찾아 확인한다
        let body = &uploads[0].body;
        let start = body
            .windows(8)
            .position(|w| w == b"\x89PNG\r\n\x1a\n")
            .unwrap();
        let canvas = image::load_from_memory(&body[start..]).unwrap().to_rgba8();
        assert_eq!(canvas.dimensions(), (CANVAS_SIZE, CANVAS_SIZE));
        assert!(canvas.pixels().all(|p| p.0 == [255, 255, 255, 255]));
    }

    #[tokio::test]
    async fn comfyui_errors_are_passed_through() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/upload/image"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&server)
            .await;
        let err = generate_asset(&Client::new(server.uri()), &yellow_tulip(), 1, &fast())
            .await
            .unwrap_err();
        assert!(
            matches!(
                err,
                AssetError::Comfy(ComfyError::Status { status: 500, .. })
            ),
            "{err:?}"
        );
    }

    /// 실제 데스크톱 ComfyUI로 끝까지 확인한다. 터널(127.0.0.1:8188)이 열려 있을 때만:
    /// cargo test -p assets -- --ignored real_comfyui
    #[tokio::test]
    #[ignore]
    async fn real_comfyui_makes_a_yellow_tulip() {
        let asset = generate_asset(
            &Client::new("http://127.0.0.1:8188"),
            &yellow_tulip(),
            1,
            &GenerateOptions::default(),
        )
        .await
        .unwrap();
        let out = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/real-yellow-tulip.png"
        );
        asset.image.save(out).unwrap();
        println!(
            "{out} ({:?}, seed {}, {}번째)",
            asset.image.dimensions(),
            asset.seed,
            asset.attempts
        );
    }
}

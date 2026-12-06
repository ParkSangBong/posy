//! 작업 하나 처리: 밑그림 받기 → ComfyUI로 사진화 → 사진 올리기. 사진화가 실패하면 이유를 알린다.
//! 각도 작업(왼쪽·오른쪽)은 밑그림 대신 정면 사진을 받아 다른 각도에서 다시 그린다.

use std::time::Duration;

use comfy::ComfyError;

use crate::api::{ApiClient, ApiError};
use crate::job::{Job, View};
use crate::jpeg::png_to_jpeg;
use crate::prompt::{angle_prompt, photo_prompt};
use crate::workflow::{ANGLE_WORKFLOW_VERSION, SAVE_NODE, WORKFLOW_VERSION, photo_workflow};

/// 사진화를 기다리는 방법
#[derive(Debug, Clone)]
pub struct PhotoOptions {
    /// 작업이 끝났는지 확인하는 간격
    pub poll: Duration,
    /// 한 장을 기다리는 최대 시간. 장당 약 1분이고, API가 10분 뒤 작업을 되찾으므로 그보다 짧게
    pub timeout: Duration,
}

impl Default for PhotoOptions {
    fn default() -> Self {
        Self {
            poll: Duration::from_secs(2),
            timeout: Duration::from_secs(5 * 60),
        }
    }
}

/// 작업 하나를 처리한 결과
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// 사진을 올렸다
    Done { photo_seed: u32 },
    /// 사진화에 실패해서 이유를 알렸다 (API가 다시 대기시키거나 포기한다)
    Failed { reason: String },
    /// 그사이 시간 초과로 넘어가 다른 워커가 끝낸 작업이라 결과를 받지 않았다(409)
    Lost,
}

/// 사진 seed = 미리보기 seed + (시도 번호 − 1). 같은 작업·같은 시도면 같은 seed(다시 만들 수 있다),
/// 다시 시도하면 다른 seed라 다른 사진이 나온다
pub fn photo_seed(job: &Job) -> u32 {
    // 시도 번호는 1부터라 0보다 작을 일이 없다. wrapping_add: 2^32를 넘으면 0부터 다시
    let extra = u32::try_from(job.attempt - 1).unwrap_or(0);
    job.seed.wrapping_add(extra)
}

/// 작업 하나를 처리한다. API에 닿지 않으면(밑그림·결과 올리기) Err — 작업은 API가 시간 초과 뒤 되찾는다
pub async fn process_job(
    api: &ApiClient,
    comfy: &comfy::Client,
    job: &Job,
    options: &PhotoOptions,
) -> Result<Outcome, ApiError> {
    // 정면은 밑그림을, 각도는 정면 사진을 ComfyUI에 올린다
    let recipe = match job.view {
        View::Front => Recipe {
            image: api.guide_png(job).await?,
            file_name: format!("guide-{}.png", job.preview_id),
            prompt: photo_prompt(job),
            version: WORKFLOW_VERSION,
        },
        View::Left | View::Right => Recipe {
            image: api.front_photo(job).await?,
            file_name: format!("front-{}.jpg", job.preview_id),
            prompt: angle_prompt(job),
            version: ANGLE_WORKFLOW_VERSION,
        },
    };
    let version = recipe.version;
    let seed = photo_seed(job);
    // ComfyUI가 준 PNG를 JPEG로 바꾼다. 어느 단계든 실패하면 이유 문장으로 모은다
    let photo = match photoize(comfy, recipe, seed, options).await {
        Ok(png) => png_to_jpeg(&png).map_err(|e| format!("사진을 JPEG로 바꾸지 못했다: {e}")),
        Err(e) => Err(e.to_string()),
    };
    let reported = match photo {
        Ok(photo) => api
            .complete(&job.preview_id, job.view, photo, version, seed)
            .await
            .map(|()| Outcome::Done { photo_seed: seed }),
        // ComfyUI·변환 실패는 이 작업의 실패로 알린다 (API가 다시 대기시키거나 3번째면 포기한다)
        Err(reason) => api
            .fail(&job.preview_id, job.view, &reason)
            .await
            .map(|()| Outcome::Failed { reason }),
    };
    match reported {
        // 409: 이미 running이 아니다(시간 초과로 넘어가 다른 워커가 끝냈다) → 결과를 버린다
        Err(ApiError::Status { status: 409, .. }) => Ok(Outcome::Lost),
        other => other,
    }
}

// ComfyUI에 무엇을 올려 어떤 프롬프트로 그릴지
struct Recipe {
    image: Vec<u8>,
    file_name: String,
    prompt: String,
    version: &'static str,
}

// 입력 이미지 올리기 → 워크플로 넣기 → 끝날 때까지 기다리기 → 사진 받기
async fn photoize(
    comfy: &comfy::Client,
    recipe: Recipe,
    seed: u32,
    options: &PhotoOptions,
) -> Result<Vec<u8>, ComfyError> {
    let uploaded = comfy.upload_image(&recipe.file_name, recipe.image).await?;
    let workflow = photo_workflow(&uploaded, &recipe.prompt, u64::from(seed));
    let prompt_id = comfy.queue_prompt(&workflow).await?;
    let image = comfy
        .wait_for_output(&prompt_id, SAVE_NODE, options.poll, options.timeout)
        .await?;
    comfy.download_image(&image).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::View;
    use crate::jpeg::test_png;
    use crate::prompt::{angle_prompt, photo_prompt};
    use crate::workflow::{ANGLE_WORKFLOW_VERSION, SAVE_NODE, WORKFLOW_VERSION};
    use serde_json::json;
    use wiremock::matchers::{body_bytes, header, method, path, path_regex, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const GUIDE: &[u8] = &[0x89, b'P', b'N', b'G', 1, 1, 1];
    // 정면 사진(JPEG)
    const FRONT: &[u8] = &[0xFF, 0xD8, 0xFF, 9, 9, 9];

    fn job(seed: u32, attempt: i16) -> Job {
        serde_json::from_value(json!({
            "preview_id": "Ab3dE6gH9k",
            "input": {
                "shape": "round", "size": "m", "wrapping": "kraft",
                "items": [{ "flower": "rose", "color": "red", "stems": 10 }]
            },
            "seed": seed,
            "attempt": attempt,
            "guide_url": "/api/previews/Ab3dE6gH9k/guide.png",
            "flowers": [{ "flower_en": "rose", "color_en": "red", "role": "main", "stems": 10 }],
            "wrapping_en": "brown kraft paper"
        }))
        .unwrap()
    }

    fn angle_job() -> Job {
        let mut job = job(7, 1);
        job.view = View::Left;
        job
    }

    fn fast() -> PhotoOptions {
        PhotoOptions {
            poll: Duration::from_millis(5),
            timeout: Duration::from_secs(5),
        }
    }

    // 밑그림을 주는 가짜 API
    async fn fake_api() -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/previews/Ab3dE6gH9k/guide.png"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(GUIDE))
            .mount(&server)
            .await;
        server
    }

    // ComfyUI가 만들어 준 사진(PNG)
    fn photo() -> Vec<u8> {
        test_png(16, 16)
    }

    // 업로드·작업 넣기를 받고, history는 `history`로 답하는 가짜 ComfyUI. /view는 photo()
    async fn fake_comfy(history: serde_json::Value) -> MockServer {
        fake_comfy_giving(history, photo()).await
    }

    // /view가 `image`를 주는 가짜 ComfyUI
    async fn fake_comfy_giving(history: serde_json::Value, image: Vec<u8>) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/upload/image"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "name": "guide-Ab3dE6gH9k.png" })),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/prompt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "prompt_id": "p1" })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex("^/history/"))
            .respond_with(ResponseTemplate::new(200).set_body_json(history))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(image))
            .mount(&server)
            .await;
        server
    }

    fn finished() -> serde_json::Value {
        json!({ "p1": {
            "status": { "status_str": "success", "completed": true },
            "outputs": { SAVE_NODE: { "images": [{ "filename": "posy_photo_00001_.png", "subfolder": "", "type": "output" }] } }
        } })
    }

    fn crashed() -> serde_json::Value {
        json!({ "p1": {
            "status": { "status_str": "error", "completed": false, "messages": ["CUDA out of memory"] },
            "outputs": {}
        } })
    }

    #[test]
    fn each_attempt_photographs_with_its_own_seed() {
        assert_eq!(photo_seed(&job(7, 1)), 7);
        assert_eq!(photo_seed(&job(7, 2)), 8);
        // 끝에서 넘치면 0부터 (2^32 - 1 + 1)
        assert_eq!(photo_seed(&job(u32::MAX, 2)), 0);
    }

    #[tokio::test]
    async fn a_finished_photo_is_uploaded_as_jpeg_with_its_version_and_seed() {
        let api = fake_api().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/complete"))
            .and(query_param("view", "front"))
            .and(header("content-type", "image/jpeg"))
            .and(header("x-workflow-version", WORKFLOW_VERSION))
            .and(header("x-photo-seed", "8"))
            // 같은 PNG는 항상 같은 JPEG가 된다
            .and(body_bytes(png_to_jpeg(&photo()).unwrap()))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&api)
            .await;
        let comfy = fake_comfy(finished()).await;

        let outcome = process_job(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &job(7, 2),
            &fast(),
        )
        .await
        .unwrap();
        assert_eq!(outcome, Outcome::Done { photo_seed: 8 });

        // ComfyUI에 보낸 워크플로: 올린 밑그림, 이 작업의 프롬프트, 사진 seed
        let requests = comfy.received_requests().await.unwrap();
        let queued = requests.iter().find(|r| r.url.path() == "/prompt").unwrap();
        let workflow: serde_json::Value = serde_json::from_slice(&queued.body).unwrap();
        let text = workflow.to_string();
        assert!(text.contains("guide-Ab3dE6gH9k.png"), "{text}");
        assert!(
            text.contains(&photo_prompt(&job(7, 2)).replace('"', "\\\"")),
            "{text}"
        );
        assert_eq!(workflow["prompt"]["14"]["inputs"]["seed"], 8);
        // 업로드한 파일은 밑그림 그대로
        let upload = requests
            .iter()
            .find(|r| r.url.path() == "/upload/image")
            .unwrap();
        assert!(upload.body.windows(GUIDE.len()).any(|w| w == GUIDE));
    }

    #[tokio::test]
    async fn an_angle_photo_redraws_the_front_photo() {
        let api = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/previews/Ab3dE6gH9k/photo"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(FRONT))
            .expect(1)
            .mount(&api)
            .await;
        // 밑그림은 받지 않는다
        Mock::given(method("GET"))
            .and(path("/api/previews/Ab3dE6gH9k/guide.png"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(GUIDE))
            .expect(0)
            .mount(&api)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/complete"))
            .and(query_param("view", "left"))
            .and(header("x-workflow-version", ANGLE_WORKFLOW_VERSION))
            .and(header("x-photo-seed", "7"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&api)
            .await;
        let comfy = fake_comfy(finished()).await;

        let outcome = process_job(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &angle_job(),
            &fast(),
        )
        .await
        .unwrap();
        assert_eq!(outcome, Outcome::Done { photo_seed: 7 });

        // ComfyUI에 올린 것은 정면 사진, 넣은 프롬프트는 각도 프롬프트
        let requests = comfy.received_requests().await.unwrap();
        let upload = requests
            .iter()
            .find(|r| r.url.path() == "/upload/image")
            .unwrap();
        assert!(upload.body.windows(FRONT.len()).any(|w| w == FRONT));
        assert!(String::from_utf8_lossy(&upload.body).contains("front-Ab3dE6gH9k.jpg"));
        let queued = requests.iter().find(|r| r.url.path() == "/prompt").unwrap();
        let text = String::from_utf8_lossy(&queued.body);
        assert!(
            text.contains(&angle_prompt(&angle_job()).replace('"', "\\\"")),
            "{text}"
        );
    }

    #[tokio::test]
    async fn a_failed_angle_photo_is_reported_for_its_view() {
        let api = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/previews/Ab3dE6gH9k/photo"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(FRONT))
            .mount(&api)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/fail"))
            .and(query_param("view", "left"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&api)
            .await;
        let comfy = fake_comfy(crashed()).await;

        let outcome = process_job(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &angle_job(),
            &fast(),
        )
        .await
        .unwrap();
        assert!(matches!(outcome, Outcome::Failed { .. }), "{outcome:?}");
    }

    #[tokio::test]
    async fn a_photo_that_fails_in_comfyui_is_reported_with_the_reason() {
        let api = fake_api().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/fail"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&api)
            .await;
        let comfy = fake_comfy(crashed()).await;

        let outcome = process_job(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &job(7, 1),
            &fast(),
        )
        .await
        .unwrap();
        let Outcome::Failed { reason } = outcome else {
            panic!("실패를 알려야 한다: {outcome:?}");
        };
        assert!(reason.contains("CUDA out of memory"), "{reason}");
        // API에 보낸 이유도 같다
        let requests = api.received_requests().await.unwrap();
        let sent = requests
            .iter()
            .find(|r| r.url.path().ends_with("/fail"))
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&sent.body).unwrap();
        assert_eq!(body["error"], reason);
    }

    #[tokio::test]
    async fn a_photo_that_cannot_become_jpeg_is_reported_as_a_failure() {
        let api = fake_api().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/fail"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&api)
            .await;
        // 사진 대신 깨진 바이트가 왔다
        let comfy = fake_comfy_giving(finished(), b"not a png".to_vec()).await;

        let outcome = process_job(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &job(7, 1),
            &fast(),
        )
        .await
        .unwrap();
        let Outcome::Failed { reason } = outcome else {
            panic!("실패를 알려야 한다: {outcome:?}");
        };
        assert!(reason.contains("JPEG"), "{reason}");
    }

    #[tokio::test]
    async fn a_comfyui_that_went_away_is_a_failure_too() {
        let api = fake_api().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/fail"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&api)
            .await;
        let outcome = process_job(
            &ApiClient::new(api.uri(), "t"),
            // 9번 포트에는 아무도 없다
            &comfy::Client::new("http://127.0.0.1:9"),
            &job(7, 1),
            &fast(),
        )
        .await
        .unwrap();
        assert!(matches!(outcome, Outcome::Failed { .. }), "{outcome:?}");
    }

    #[tokio::test]
    async fn a_job_finished_elsewhere_is_let_go() {
        let api = fake_api().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/complete"))
            .respond_with(ResponseTemplate::new(409))
            .mount(&api)
            .await;
        let comfy = fake_comfy(finished()).await;
        let outcome = process_job(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &job(7, 1),
            &fast(),
        )
        .await
        .unwrap();
        assert_eq!(outcome, Outcome::Lost);
    }

    #[tokio::test]
    async fn without_the_guide_nothing_is_sent_to_comfyui() {
        let api = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/previews/Ab3dE6gH9k/guide.png"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&api)
            .await;
        let comfy = fake_comfy(finished()).await;
        let err = process_job(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &job(7, 1),
            &fast(),
        )
        .await
        .unwrap_err();
        assert!(
            matches!(err, ApiError::Status { status: 500, .. }),
            "{err:?}"
        );
        assert!(comfy.received_requests().await.unwrap().is_empty());
    }
}

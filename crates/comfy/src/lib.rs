//! ComfyUI HTTP 클라이언트. 데스크톱의 ComfyUI에 이미지를 올리고, 작업(워크플로)을 넣고,
//! 끝나면 결과 이미지를 받아 온다. 꽃 재료 생성 도구(assets)와 Phase 6의 AI 워커가 함께 쓴다.
//!
//! ComfyUI는 127.0.0.1에만 열려 있고, 맥에서는 SSH 터널(Tailscale)로 접속한다.

use std::collections::HashMap;

pub mod flux3;
pub mod qwen;

/// ComfyUI와 주고받다가 생기는 에러
#[derive(Debug, thiserror::Error)]
pub enum ComfyError {
    /// 연결 실패, 응답 읽기 실패 등 (데스크톱이 꺼졌거나 터널이 끊긴 경우가 많다)
    #[error("ComfyUI 요청 실패: {0}")]
    Http(#[from] reqwest::Error),
    /// ComfyUI가 실패 상태 코드로 답했다
    #[error("ComfyUI가 {status}로 답했다: {body}")]
    Status { status: u16, body: String },
    /// 작업을 실행하다가 실패했다 (모델 로드 실패, 메모리 부족 등)
    #[error("작업 {prompt_id} 실패: {message}")]
    Failed { prompt_id: String, message: String },
    /// 정해진 시간 안에 끝나지 않았다 (다른 프로그램이 GPU를 쓰고 있는 경우 등)
    #[error("작업 {prompt_id}이 {waited_secs}초 안에 끝나지 않았다")]
    Timeout { prompt_id: String, waited_secs: u64 },
    /// 작업은 끝났지만 기대한 노드의 이미지 결과가 없다 (워크플로 노드 번호가 틀린 경우 등)
    #[error("작업 {prompt_id}의 노드 {node_id}에 이미지 결과가 없다")]
    MissingOutput { prompt_id: String, node_id: String },
}

/// ComfyUI가 저장한 결과 이미지 하나의 위치. `download_image`에 넘긴다
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct OutputImage {
    pub filename: String,
    pub subfolder: String,
    /// ComfyUI의 "type" 필드 (보통 "output"). type은 Rust 예약어라 이름을 바꿔 받는다
    #[serde(rename = "type")]
    pub kind: String,
}

/// ComfyUI 서버 하나에 연결하는 클라이언트
#[derive(Debug, Clone)]
pub struct Client {
    base_url: String,
    http: reqwest::Client,
}

impl Client {
    /// `base_url` 예: `http://127.0.0.1:8188`
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            http: reqwest::Client::new(),
        }
    }

    /// PNG를 ComfyUI의 입력 폴더에 올리고, ComfyUI가 저장한 파일 이름을 돌려준다.
    /// 같은 이름이 있으면 덮어쓴다. 워크플로의 LoadImage 노드에 이 이름을 넣는다.
    pub async fn upload_image(&self, file_name: &str, png: Vec<u8>) -> Result<String, ComfyError> {
        // multipart/form-data: 파일 한 개("image")와 텍스트 필드("overwrite")를 함께 보낸다
        let image = reqwest::multipart::Part::bytes(png)
            .file_name(file_name.to_string())
            .mime_str("image/png")?;
        let form = reqwest::multipart::Form::new()
            .part("image", image)
            .text("overwrite", "true");
        let response = self
            .http
            .post(format!("{}/upload/image", self.base_url))
            .multipart(form)
            .send()
            .await?;
        let uploaded: Uploaded = check_status(response).await?.json().await?;
        Ok(uploaded.name)
    }
}

impl Client {
    /// 워크플로(ComfyUI API 형식 JSON)를 작업 줄에 넣고 작업 id(prompt_id)를 돌려준다.
    /// 워크플로가 잘못됐으면 ComfyUI가 400과 이유(node_errors)를 답한다.
    pub async fn queue_prompt(&self, workflow: &serde_json::Value) -> Result<String, ComfyError> {
        let response = self
            .http
            .post(format!("{}/prompt", self.base_url))
            .json(&serde_json::json!({ "prompt": workflow }))
            .send()
            .await?;
        let queued: Queued = check_status(response).await?.json().await?;
        Ok(queued.prompt_id)
    }
}

impl Client {
    /// 작업이 끝날 때까지 `poll` 간격으로 /history를 확인하고, `node_id` 노드(SaveImage)의
    /// 첫 번째 결과 이미지 위치를 돌려준다. `timeout`이 지나면 Timeout 에러.
    pub async fn wait_for_output(
        &self,
        prompt_id: &str,
        node_id: &str,
        poll: std::time::Duration,
        timeout: std::time::Duration,
    ) -> Result<OutputImage, ComfyError> {
        let started = tokio::time::Instant::now();
        loop {
            let response = self
                .http
                .get(format!("{}/history/{prompt_id}", self.base_url))
                .send()
                .await?;
            // 아직 끝나지 않았으면 빈 객체 {}가 온다. 끝나면 { prompt_id: 기록 }
            let history: HashMap<String, History> = check_status(response).await?.json().await?;
            if let Some(entry) = history.get(prompt_id) {
                if entry.status.status_str == "error" {
                    return Err(ComfyError::Failed {
                        prompt_id: prompt_id.to_string(),
                        message: entry.status.messages.to_string(),
                    });
                }
                if entry.status.completed {
                    // and_then: 노드가 있으면 그 첫 이미지를 꺼낸다. ok_or_else: 없으면(None) 에러로 바꾼다
                    return entry
                        .outputs
                        .get(node_id)
                        .and_then(|output| output.images.first().cloned())
                        .ok_or_else(|| ComfyError::MissingOutput {
                            prompt_id: prompt_id.to_string(),
                            node_id: node_id.to_string(),
                        });
                }
            }
            if started.elapsed() >= timeout {
                return Err(ComfyError::Timeout {
                    prompt_id: prompt_id.to_string(),
                    waited_secs: started.elapsed().as_secs(),
                });
            }
            tokio::time::sleep(poll).await;
        }
    }
}

impl Client {
    /// ComfyUI가 켜져 있고 답하는가 (`/system_stats`가 200). 워커는 꺼져 있으면 작업을 가져가지 않는다
    pub async fn is_up(&self) -> bool {
        // 연결이 안 되거나(Err) 200이 아니면 꺼진 것으로 본다
        match self
            .http
            .get(format!("{}/system_stats", self.base_url))
            .send()
            .await
        {
            Ok(response) => response.status().is_success(),
            Err(_) => false,
        }
    }
}

impl Client {
    /// 불러 둔 모델을 내리고 VRAM을 비운다 (`POST /free`). ComfyUI는 다음 작업을 빨리 하려고
    /// 모델을 VRAM에 남겨 두는데, 같은 GPU를 다른 일에 쓰려면 작업이 끝날 때마다 비워야 한다
    pub async fn free_memory(&self) -> Result<(), ComfyError> {
        let response = self
            .http
            .post(format!("{}/free", self.base_url))
            .json(&serde_json::json!({ "unload_models": true, "free_memory": true }))
            .send()
            .await?;
        check_status(response).await?;
        Ok(())
    }
}

impl Client {
    /// 결과 이미지(`wait_for_output`이 돌려준 위치)의 바이트를 받는다
    pub async fn download_image(&self, image: &OutputImage) -> Result<Vec<u8>, ComfyError> {
        // query(): 주소 파라미터를 붙인다. 공백·괄호 같은 문자를 알아서 인코딩한다
        let response = self
            .http
            .get(format!("{}/view", self.base_url))
            .query(&[
                ("filename", image.filename.as_str()),
                ("subfolder", image.subfolder.as_str()),
                ("type", image.kind.as_str()),
            ])
            .send()
            .await?;
        let bytes = check_status(response).await?.bytes().await?;
        Ok(bytes.to_vec())
    }
}

// /upload/image 응답 중 필요한 부분만 읽는다 (subfolder, type 등은 무시)
#[derive(serde::Deserialize)]
struct Uploaded {
    name: String,
}

// /prompt 응답 중 작업 id만 읽는다
#[derive(serde::Deserialize)]
struct Queued {
    prompt_id: String,
}

// /history/{id} 응답의 기록 하나 중 필요한 부분
#[derive(serde::Deserialize)]
struct History {
    status: RunStatus,
    #[serde(default)]
    outputs: HashMap<String, NodeOutput>,
}

#[derive(serde::Deserialize)]
struct RunStatus {
    status_str: String,
    completed: bool,
    // 실패 이유가 담긴 메시지 목록. 모양이 일정하지 않아 그대로 받는다
    #[serde(default)]
    messages: serde_json::Value,
}

#[derive(serde::Deserialize)]
struct NodeOutput {
    // 이미지가 아닌 결과(텍스트 등)만 내는 노드도 있어서 없으면 빈 목록
    #[serde(default)]
    images: Vec<OutputImage>,
}

// 2xx가 아니면 상태 코드와 본문을 담은 에러로 바꾼다
async fn check_status(response: reqwest::Response) -> Result<reqwest::Response, ComfyError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    Err(ComfyError::Status {
        status: status.as_u16(),
        body: response.text().await.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_json, body_string_contains, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    // #[tokio::test]: async 테스트 함수를 tokio 실행기 위에서 돌린다
    #[tokio::test]
    async fn upload_sends_multipart_with_overwrite_and_returns_saved_name() {
        // 가짜 ComfyUI: 조건에 맞는 요청이 오면 정해진 JSON으로 답한다
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/upload/image"))
            .and(body_string_contains(r#"filename="white.png""#))
            .and(body_string_contains("PNGDATA"))
            .and(body_string_contains(r#"name="overwrite""#))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "name": "white.png", "subfolder": "", "type": "input"
            })))
            // 정확히 한 번 불려야 한다 (테스트가 끝날 때 확인)
            .expect(1)
            .mount(&server)
            .await;

        let client = Client::new(server.uri());
        let name = client
            .upload_image("white.png", b"PNGDATA".to_vec())
            .await
            .unwrap();
        assert_eq!(name, "white.png");
    }

    #[tokio::test]
    async fn returns_the_name_comfyui_chose() {
        // ComfyUI는 이름이 겹치면 다른 이름으로 저장할 수 있다. 그 이름을 그대로 써야 한다
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/upload/image"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "name": "white (1).png", "subfolder": "", "type": "input"
            })))
            .mount(&server)
            .await;

        let name = Client::new(server.uri())
            .upload_image("white.png", vec![1, 2, 3])
            .await
            .unwrap();
        assert_eq!(name, "white (1).png");
    }

    #[tokio::test]
    async fn reports_error_status_with_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/upload/image"))
            .respond_with(ResponseTemplate::new(400).set_body_string("bad image"))
            .mount(&server)
            .await;

        let err = Client::new(server.uri())
            .upload_image("x.png", vec![])
            .await
            .unwrap_err();
        assert!(
            matches!(&err, ComfyError::Status { status: 400, body } if body == "bad image"),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn reports_connection_failure_as_http_error() {
        // 아무도 듣지 않는 포트 (데스크톱이 꺼졌거나 터널이 끊긴 상황)
        let err = Client::new("http://127.0.0.1:9")
            .upload_image("x.png", vec![])
            .await
            .unwrap_err();
        assert!(matches!(err, ComfyError::Http(_)), "{err:?}");
    }

    // ---- queue_prompt ----

    #[tokio::test]
    async fn queue_posts_the_workflow_and_returns_prompt_id() {
        let server = MockServer::start().await;
        let workflow =
            serde_json::json!({"1": {"class_type": "LoadImage", "inputs": {"image": "white.png"}}});
        Mock::given(method("POST"))
            .and(path("/prompt"))
            // ComfyUI는 워크플로를 {"prompt": ...} 안에 넣어 받는다
            .and(body_json(serde_json::json!({ "prompt": workflow.clone() })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "prompt_id": "abc-123", "number": 7, "node_errors": {}
            })))
            .expect(1)
            .mount(&server)
            .await;

        let id = Client::new(server.uri())
            .queue_prompt(&workflow)
            .await
            .unwrap();
        assert_eq!(id, "abc-123");
    }

    #[tokio::test]
    async fn rejected_workflow_is_a_status_error_with_reason() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/prompt"))
            .respond_with(ResponseTemplate::new(400).set_body_string(
                r#"{"error": {"type": "invalid_prompt"}, "node_errors": {"9": "missing clip"}}"#,
            ))
            .mount(&server)
            .await;

        let err = Client::new(server.uri())
            .queue_prompt(&serde_json::json!({}))
            .await
            .unwrap_err();
        assert!(
            matches!(&err, ComfyError::Status { status: 400, body } if body.contains("missing clip")),
            "{err:?}"
        );
    }

    // ---- wait_for_output ----

    use std::time::Duration;

    const FAST: Duration = Duration::from_millis(10);

    fn done(node: &str) -> serde_json::Value {
        serde_json::json!({ "p1": {
            "status": { "status_str": "success", "completed": true, "messages": [] },
            "outputs": { node: { "images": [
                { "filename": "posy_asset_00001_.png", "subfolder": "", "type": "output" }
            ] } }
        } })
    }

    #[tokio::test]
    async fn waits_while_pending_then_returns_the_image() {
        let server = MockServer::start().await;
        // 처음 두 번은 아직 안 끝남(빈 객체), 그다음부터 완료
        Mock::given(method("GET"))
            .and(path("/history/p1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .up_to_n_times(2)
            .with_priority(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/history/p1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(done("16")))
            .mount(&server)
            .await;

        let image = Client::new(server.uri())
            .wait_for_output("p1", "16", FAST, Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(
            image,
            OutputImage {
                filename: "posy_asset_00001_.png".into(),
                subfolder: "".into(),
                kind: "output".into(),
            }
        );
    }

    #[tokio::test]
    async fn failed_run_is_reported_with_its_message() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/history/p1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({ "p1": {
                "status": { "status_str": "error", "completed": false,
                            "messages": [["execution_error", { "exception_message": "CUDA out of memory" }]] },
                "outputs": {}
            } })))
            .mount(&server)
            .await;

        let err = Client::new(server.uri())
            .wait_for_output("p1", "16", FAST, Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(
            matches!(&err, ComfyError::Failed { prompt_id, message } if prompt_id == "p1" && message.contains("CUDA out of memory")),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn gives_up_after_the_timeout() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/history/p1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .mount(&server)
            .await;

        let err = Client::new(server.uri())
            .wait_for_output("p1", "16", FAST, Duration::from_millis(60))
            .await
            .unwrap_err();
        assert!(matches!(err, ComfyError::Timeout { .. }), "{err:?}");
    }

    #[tokio::test]
    async fn finished_without_the_expected_node_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/history/p1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(done("9")))
            .mount(&server)
            .await;

        let err = Client::new(server.uri())
            .wait_for_output("p1", "16", FAST, Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(
            matches!(&err, ComfyError::MissingOutput { node_id, .. } if node_id == "16"),
            "{err:?}"
        );
    }

    // ---- download_image ----

    #[tokio::test]
    async fn downloads_bytes_using_filename_subfolder_and_type() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .and(query_param("filename", "posy cut (1).png"))
            .and(query_param("subfolder", "flowers"))
            .and(query_param("type", "output"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"\x89PNG...".to_vec()))
            .expect(1)
            .mount(&server)
            .await;

        // 파일 이름의 공백·괄호가 주소에서 깨지지 않아야 한다
        let image = OutputImage {
            filename: "posy cut (1).png".into(),
            subfolder: "flowers".into(),
            kind: "output".into(),
        };
        let bytes = Client::new(server.uri())
            .download_image(&image)
            .await
            .unwrap();
        assert_eq!(bytes, b"\x89PNG...".to_vec());
    }

    #[tokio::test]
    async fn missing_file_is_a_status_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
            .mount(&server)
            .await;

        let image = OutputImage {
            filename: "gone.png".into(),
            subfolder: "".into(),
            kind: "output".into(),
        };
        let err = Client::new(server.uri())
            .download_image(&image)
            .await
            .unwrap_err();
        assert!(
            matches!(err, ComfyError::Status { status: 404, .. }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn is_up_when_system_stats_answers_200() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/system_stats"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .mount(&server)
            .await;
        assert!(Client::new(server.uri()).is_up().await);
    }

    #[tokio::test]
    async fn is_not_up_when_it_errors_or_is_unreachable() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/system_stats"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        assert!(!Client::new(server.uri()).is_up().await);
        // 9번 포트에는 아무도 없다 (데스크톱이 꺼졌거나 터널이 끊긴 경우)
        assert!(!Client::new("http://127.0.0.1:9").is_up().await);
    }

    // ---- free_memory ----

    #[tokio::test]
    async fn free_asks_comfyui_to_unload_models() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/free"))
            .and(body_json(serde_json::json!({
                "unload_models": true, "free_memory": true
            })))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;
        Client::new(server.uri()).free_memory().await.unwrap();
    }

    #[tokio::test]
    async fn free_reports_an_error_status() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/free"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let err = Client::new(server.uri()).free_memory().await.unwrap_err();
        assert!(
            matches!(err, ComfyError::Status { status: 500, .. }),
            "{err:?}"
        );
    }
}

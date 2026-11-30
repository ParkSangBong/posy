//! ComfyUI HTTP 클라이언트. 데스크톱의 ComfyUI에 이미지를 올리고, 작업(워크플로)을 넣고,
//! 끝나면 결과 이미지를 받아 온다. 꽃 재료 생성 도구(assets)와 Phase 6의 AI 워커가 함께 쓴다.
//!
//! ComfyUI는 127.0.0.1에만 열려 있고, 맥에서는 SSH 터널(Tailscale)로 접속한다.

/// ComfyUI와 주고받다가 생기는 에러
#[derive(Debug, thiserror::Error)]
pub enum ComfyError {
    /// 연결 실패, 응답 읽기 실패 등 (데스크톱이 꺼졌거나 터널이 끊긴 경우가 많다)
    #[error("ComfyUI 요청 실패: {0}")]
    Http(#[from] reqwest::Error),
    /// ComfyUI가 실패 상태 코드로 답했다
    #[error("ComfyUI가 {status}로 답했다: {body}")]
    Status { status: u16, body: String },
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
    use wiremock::matchers::{body_json, body_string_contains, method, path};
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
}

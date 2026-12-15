//! Ollama 대화 클라이언트. 데스크톱 GPU의 Ollama(SSH 터널로 맥의 127.0.0.1:11434)에 묻는다.
//! 평가 명령이 쓰고, 운영에는 아직 쓰지 않는다(Phase 30은 오프라인 평가만).

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

/// Ollama 서버 하나에 묻는 클라이언트
pub struct OllamaClient {
    http: reqwest::Client,
    base_url: String,
}

/// 모델의 답 하나
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatAnswer {
    /// 답 글 (parse_answer에 넣는다)
    pub content: String,
    /// Ollama가 알려 준 전체 시간(밀리초). 모델끼리 속도도 비교한다
    pub duration_ms: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum OllamaError {
    /// 연결 안 됨, 시간 초과 등
    #[error("Ollama에 묻지 못했다: {0}")]
    Http(#[from] reqwest::Error),
    /// Ollama가 오류 상태 코드를 줬다 (예: 모델 이름이 틀림)
    #[error("Ollama 오류 {0}: {1}")]
    Status(u16, String),
}

impl OllamaClient {
    /// `timeout`: 답 하나를 기다리는 최대 시간
    pub fn new(base_url: &str, timeout: Duration) -> Self {
        Self {
            // 설정값(시간 초과)만 정하는 빌더라 실패할 일이 없다. 실패하면 프로그램 설정이 잘못된 것이라 멈춘다
            http: reqwest::Client::builder()
                .timeout(timeout)
                .build()
                .expect("HTTP 클라이언트 만들기"),
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    /// 대화 한 번: 시스템 지시문 + 사용자 문장 → 모델의 답 글. `format`은 답이 따를 JSON 스키마
    pub async fn chat(
        &self,
        model: &str,
        system: &str,
        user: &str,
        format: &Value,
    ) -> Result<ChatAnswer, OllamaError> {
        let body = json!({
            "model": model,
            // 답을 조각으로 나눠 받지 않고 한 번에 받는다
            "stream": false,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}
            ],
            "format": format,
            // num_ctx: 대화 길이 한도(프롬프트가 한국어 4KB라 넉넉히).
            // temperature 0 + seed 고정: 같은 질문에 최대한 같은 답(모델끼리 공정하게 비교하려고)
            "options": {"num_ctx": 8192, "temperature": 0, "seed": 1}
        });
        // async 함수가 돌려주는 Future는 .await하기 전까지 아무것도 하지 않는다(JS Promise는 만들자마자 실행된다)
        let response = self
            .http
            .post(format!("{}/api/chat", self.base_url))
            .json(&body)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            // 본문을 읽지 못해도 상태 코드는 알린다
            let text = response.text().await.unwrap_or_default();
            return Err(OllamaError::Status(status.as_u16(), text));
        }
        let reply: ChatReply = response.json().await?;
        Ok(ChatAnswer {
            content: reply.message.content,
            // total_duration은 나노초
            duration_ms: reply.total_duration / 1_000_000,
        })
    }
}

// Ollama 답에서 쓰는 칸만 받는다
#[derive(Deserialize)]
struct ChatReply {
    message: ChatMessage,
    #[serde(default)]
    total_duration: u64,
}

#[derive(Deserialize)]
struct ChatMessage {
    content: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn client(server: &MockServer, timeout: Duration) -> OllamaClient {
        OllamaClient::new(&server.uri(), timeout)
    }

    #[tokio::test]
    async fn a_chat_sends_the_model_messages_format_and_options() {
        let server = MockServer::start().await;
        // 요청 본문이 이것과 똑같을 때만 가짜 서버가 답한다
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_json(json!({
                "model": "qwen-test",
                "stream": false,
                "messages": [
                    {"role": "system", "content": "지시문"},
                    {"role": "user", "content": "엄마 생신"}
                ],
                "format": {"type": "object"},
                "options": {"num_ctx": 8192, "temperature": 0, "seed": 1}
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "model": "qwen-test",
                "message": {"role": "assistant", "content": "{\"shape\":\"round\"}"},
                "done": true,
                "total_duration": 1_500_000_000u64
            })))
            .mount(&server)
            .await;

        let answer = client(&server, Duration::from_secs(5))
            .chat(
                "qwen-test",
                "지시문",
                "엄마 생신",
                &json!({"type": "object"}),
            )
            .await
            .unwrap();
        assert_eq!(
            answer,
            ChatAnswer {
                content: "{\"shape\":\"round\"}".into(),
                duration_ms: 1500,
            }
        );
    }

    #[tokio::test]
    async fn an_error_status_is_returned_with_its_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(
                ResponseTemplate::new(404).set_body_string(r#"{"error":"model 'x' not found"}"#),
            )
            .mount(&server)
            .await;

        let err = client(&server, Duration::from_secs(5))
            .chat("x", "s", "u", &json!({}))
            .await
            .unwrap_err();
        match err {
            OllamaError::Status(404, body) => assert!(body.contains("not found"), "{body}"),
            other => panic!("Status(404)여야 한다: {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_slow_server_times_out() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(2)))
            .mount(&server)
            .await;

        let err = client(&server, Duration::from_millis(200))
            .chat("m", "s", "u", &json!({}))
            .await
            .unwrap_err();
        assert!(
            matches!(&err, OllamaError::Http(e) if e.is_timeout()),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn a_closed_port_is_an_http_error() {
        // 빈 포트를 하나 잡았다가 놓아서, 아무도 듣지 않는 주소를 만든다
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let err = OllamaClient::new(&format!("http://127.0.0.1:{port}"), Duration::from_secs(5))
            .chat("m", "s", "u", &json!({}))
            .await
            .unwrap_err();
        assert!(matches!(err, OllamaError::Http(_)), "{err:?}");
    }
}

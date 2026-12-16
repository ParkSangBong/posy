//! Ollama 대화 클라이언트. 데스크톱 GPU의 Ollama(SSH 터널로 맥의 127.0.0.1:11434)에 묻는다.
//! 평가 명령과, 운영에서는 데스크톱 워커(같은 PC의 Ollama)가 쓴다(Phase 32).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Ollama 서버 하나에 묻는 클라이언트
pub struct OllamaClient {
    http: reqwest::Client,
    base_url: String,
}

/// 대화 메시지의 말하는 쪽. JSON에는 "system", "user", "assistant"로 나간다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

/// 대화 메시지 하나. 다시 물을 때는 앞의 대화(질문, 모델의 답, 고칠 점)를 모두 보낸다
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

impl Message {
    // impl Into<String>: &str도 String도 받는다. 안에서 .into()로 String으로 바꾼다
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: Role::System,
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            content: content.into(),
        }
    }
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

    /// Ollama가 켜져 있고 답하는가 (`GET /api/version`이 200). 워커는 꺼져 있으면 추천 작업을 가져가지 않는다
    /// (ComfyUI의 is_up과 같은 방식)
    pub async fn is_up(&self) -> bool {
        // 연결이 안 되거나(Err) 200이 아니면 꺼진 것으로 본다
        match self
            .http
            .get(format!("{}/api/version", self.base_url))
            .send()
            .await
        {
            Ok(response) => response.status().is_success(),
            Err(_) => false,
        }
    }

    /// 대화 한 번: 메시지 목록(시스템 지시문, 사용자 문장, 앞의 답…) → 모델의 답 글. `format`은 답이 따를 JSON 스키마
    pub async fn chat(
        &self,
        model: &str,
        messages: &[Message],
        format: &Value,
    ) -> Result<ChatAnswer, OllamaError> {
        let body = json!({
            "model": model,
            // 답을 조각으로 나눠 받지 않고 한 번에 받는다
            "stream": false,
            "messages": messages,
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
    use wiremock::matchers::{body_json, body_partial_json, method, path};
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
                &[Message::system("지시문"), Message::user("엄마 생신")],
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
    async fn a_follow_up_sends_the_whole_conversation_in_order() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_partial_json(json!({
                "messages": [
                    {"role": "system", "content": "지시문"},
                    {"role": "user", "content": "엄마 생신"},
                    {"role": "assistant", "content": "{\"shape\":\"round\"}"},
                    {"role": "user", "content": "예산을 넘어요"}
                ]
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "message": {"role": "assistant", "content": "{}"},
                "total_duration": 0
            })))
            .mount(&server)
            .await;

        let messages = [
            Message::system("지시문"),
            Message::user("엄마 생신"),
            Message::assistant("{\"shape\":\"round\"}"),
            Message::user("예산을 넘어요"),
        ];
        let answer = client(&server, Duration::from_secs(5))
            .chat("m", &messages, &json!({}))
            .await
            .unwrap();
        assert_eq!(answer.content, "{}");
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
            .chat("x", &[Message::user("u")], &json!({}))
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
            .chat("m", &[Message::user("u")], &json!({}))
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
            .chat("m", &[Message::user("u")], &json!({}))
            .await
            .unwrap_err();
        assert!(matches!(err, OllamaError::Http(_)), "{err:?}");
    }

    #[tokio::test]
    async fn is_up_when_the_version_answers_200() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "version": "0.40.19" })))
            .expect(1)
            .mount(&server)
            .await;
        assert!(client(&server, Duration::from_secs(1)).is_up().await);
    }

    #[tokio::test]
    async fn is_not_up_when_it_errors_or_is_unreachable() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        assert!(!client(&server, Duration::from_secs(1)).is_up().await);
        // 9번 포트에는 아무도 없다
        assert!(
            !OllamaClient::new("http://127.0.0.1:9", Duration::from_secs(1))
                .is_up()
                .await
        );
    }
}

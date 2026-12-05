//! 새 작업 신호 기다리기. 할 일이 없는 동안 그냥 쉬는 대신 Pub/Sub 구독에서 신호를 기다린다.
//! 신호가 오면 바로 깨어나 claim한다. 기다리는 동안 API·DB를 건드리지 않아 Neon이 잠들 수 있다.
//! 신호는 "일 생김"뿐이다. 어떤 작업을 할지는 claim이 DB에서 고르므로, 신호를 놓쳐도 쉬는 간격대로 찾아간다.

use std::time::{Duration, Instant};

use crate::api::{ApiClient, PubSubToken};

/// Pub/Sub이 빈 응답을 주기까지 약 20초 기다린다(측정). 그보다 넉넉한 요청 한도
pub const PULL_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, thiserror::Error)]
pub enum PullError {
    /// 토큰이 만료됐거나 틀렸다. 새로 받아야 한다
    #[error("Pub/Sub이 토큰을 거절했다")]
    Unauthorized,
    #[error("Pub/Sub 요청 실패: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Pub/Sub이 {0}로 답했다")]
    Status(u16),
}

/// 구독에서 메시지를 기다려 받는다. 받았으면 모두 확인(ack)하고 true, 빈 응답이면 false
pub async fn pull(
    http: &reqwest::Client,
    pubsub_url: &str,
    token: &PubSubToken,
) -> Result<bool, PullError> {
    let url = format!("{pubsub_url}/v1/{}", token.subscription);
    let response = http
        .post(format!("{url}:pull"))
        .bearer_auth(&token.access_token)
        .timeout(PULL_TIMEOUT)
        .json(&serde_json::json!({ "maxMessages": 10 }))
        .send()
        .await?;
    let pulled: Pulled = checked(response)?.json().await?;
    if pulled.received_messages.is_empty() {
        return Ok(false);
    }
    // 받은 신호는 모두 확인한다. 확인하지 않으면 10초 뒤 다시 온다
    let ack_ids: Vec<&str> = pulled
        .received_messages
        .iter()
        .map(|m| m.ack_id.as_str())
        .collect();
    let response = http
        .post(format!("{url}:acknowledge"))
        .bearer_auth(&token.access_token)
        .json(&serde_json::json!({ "ackIds": ack_ids }))
        .send()
        .await?;
    checked(response)?;
    Ok(true)
}

/// pull 응답. 메시지가 없으면 receivedMessages가 아예 빠진 `{}`가 온다
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pulled {
    // default: 필드가 없으면 빈 Vec으로 채운다
    #[serde(default)]
    received_messages: Vec<Received>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Received {
    ack_id: String,
}

fn checked(response: reqwest::Response) -> Result<reqwest::Response, PullError> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        401 => Err(PullError::Unauthorized),
        status => Err(PullError::Status(status)),
    }
}

/// 신호를 기다리는 쪽. 토큰을 받아 두고 다시 쓴다
#[derive(Debug)]
pub struct Signal {
    api: ApiClient,
    http: reqwest::Client,
    pubsub_url: String,
    /// pull 사이 최소 간격. Pub/Sub이 바로 빈 응답을 주더라도 쉴 새 없이 묻지 않게 한다
    min_gap: Duration,
    /// 토큰(1시간짜리)을 이보다 오래 쓰지 않는다
    token_max_age: Duration,
    /// 받아 둔 토큰과 받은 때. 안의 None은 "API에 Pub/Sub이 없다"를 받아 둔 것
    token: Option<(Option<PubSubToken>, Instant)>,
}

impl Signal {
    pub fn new(
        api: ApiClient,
        pubsub_url: impl Into<String>,
        min_gap: Duration,
        token_max_age: Duration,
    ) -> Self {
        Self {
            api,
            http: reqwest::Client::new(),
            pubsub_url: pubsub_url.into(),
            min_gap,
            token_max_age,
            token: None,
        }
    }

    /// 최대 `max` 동안 신호를 기다린다. 신호가 오면 바로 true, 끝내 오지 않으면 false.
    /// Pub/Sub을 쓸 수 없으면(설정 없음, 오류) 그냥 `max`만큼 쉰다(신호 없이 쉬던 원래 방식)
    pub async fn wait(&mut self, max: Duration) -> bool {
        let deadline = Instant::now() + max;
        loop {
            // saturating_duration_since: 이미 지났으면 0 (음수가 되어 멈추는 일이 없다)
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            let Some(token) = self.current_token().await else {
                // Pub/Sub을 쓸 수 없다 → 원래대로 남은 시간만큼 쉰다
                tokio::time::sleep(left).await;
                return false;
            };
            // pull은 메시지가 없으면 약 20초 기다린다. 남은 시간이 그보다 짧으면 중간에 그만둔다
            // (그만둔 pull이 받았던 신호는 확인되지 않았으니 10초 뒤 다시 온다)
            match tokio::time::timeout(left, pull(&self.http, &self.pubsub_url, &token)).await {
                Err(_) => return false,
                Ok(Ok(true)) => return true,
                Ok(Ok(false)) => {}
                Ok(Err(PullError::Unauthorized)) => self.token = None,
                Ok(Err(e)) => {
                    tracing::warn!(error = %e, "새 작업 신호를 받지 못했다. 그냥 쉬었다 묻는다");
                    tokio::time::sleep(deadline.saturating_duration_since(Instant::now())).await;
                    return false;
                }
            }
            tokio::time::sleep(
                self.min_gap
                    .min(deadline.saturating_duration_since(Instant::now())),
            )
            .await;
        }
    }

    /// 받아 둔 토큰이 있고 오래되지 않았으면 그것을, 아니면 API에서 새로 받는다.
    /// API에 Pub/Sub이 없거나 닿지 않으면 None
    async fn current_token(&mut self) -> Option<PubSubToken> {
        // if let ... && 조건: 받아 둔 값이 있고, 오래되지 않았을 때만
        if let Some((token, at)) = &self.token
            && at.elapsed() < self.token_max_age
        {
            return token.clone();
        }
        match self.api.pubsub_token().await {
            Ok(token) => {
                // 없음(404)도 받아 둔다. 토큰 나이만큼 지나면 다시 물어 배포 뒤 켜진 설정을 알아챈다
                self.token = Some((token.clone(), Instant::now()));
                token
            }
            Err(e) => {
                tracing::warn!(error = %e, "Pub/Sub 토큰을 받지 못했다");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const PULL: &str = "/v1/projects/p/subscriptions/posy-worker:pull";
    const ACK: &str = "/v1/projects/p/subscriptions/posy-worker:acknowledge";

    fn token(access: &str) -> PubSubToken {
        PubSubToken {
            access_token: access.into(),
            subscription: "projects/p/subscriptions/posy-worker".into(),
        }
    }

    fn one_message() -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({ "receivedMessages": [
            { "ackId": "a", "message": { "attributes": { "kind": "new_job" } } }
        ] }))
    }

    async fn ack_ok(server: &MockServer, times: impl Into<wiremock::Times>) {
        Mock::given(method("POST"))
            .and(path(ACK))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(times)
            .mount(server)
            .await;
    }

    // ---- pull ----

    #[tokio::test]
    async fn pull_acks_every_received_message_and_says_yes() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .and(header("authorization", "Bearer sub-tok"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "receivedMessages": [
                { "ackId": "a", "message": { "attributes": { "kind": "new_job" } } },
                { "ackId": "b", "message": { "attributes": { "kind": "new_job" } } }
            ] })),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(ACK))
            .and(body_json(json!({ "ackIds": ["a", "b"] })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;

        let got = pull(&reqwest::Client::new(), &server.uri(), &token("sub-tok")).await;
        assert!(got.unwrap());
    }

    #[tokio::test]
    async fn pull_with_no_messages_says_no_and_acks_nothing() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;
        ack_ok(&server, 0).await;

        let got = pull(&reqwest::Client::new(), &server.uri(), &token("sub-tok")).await;
        assert!(!got.unwrap());
    }

    #[tokio::test]
    async fn pull_reports_an_expired_token() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;

        let got = pull(&reqwest::Client::new(), &server.uri(), &token("old")).await;
        assert!(matches!(got, Err(PullError::Unauthorized)));
    }

    // ---- Signal::wait: 가짜 API(토큰 경로)와 가짜 Pub/Sub을 한 서버에 ----

    const TOKEN_PATH: &str = "/api/worker/pubsub-token";

    fn token_json(access: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "access_token": access,
            "subscription": "projects/p/subscriptions/posy-worker"
        }))
    }

    fn signal(server: &MockServer) -> Signal {
        Signal::new(
            ApiClient::new(server.uri(), "worker-token"),
            server.uri(),
            Duration::from_millis(20),
            Duration::from_secs(50 * 60),
        )
    }

    #[tokio::test]
    async fn wait_returns_as_soon_as_a_message_arrives() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(TOKEN_PATH))
            .respond_with(token_json("sub-tok"))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .respond_with(one_message())
            .mount(&server)
            .await;
        ack_ok(&server, 1).await;

        let started = Instant::now();
        assert!(signal(&server).wait(Duration::from_secs(10)).await);
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[tokio::test]
    async fn wait_gives_up_after_max_when_pulls_are_empty() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(TOKEN_PATH))
            .respond_with(token_json("sub-tok"))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1..)
            .mount(&server)
            .await;

        let started = Instant::now();
        assert!(!signal(&server).wait(Duration::from_millis(300)).await);
        let took = started.elapsed();
        assert!(took >= Duration::from_millis(300), "{took:?}");
        assert!(took < Duration::from_secs(1), "{took:?}");
    }

    #[tokio::test]
    async fn without_pubsub_on_the_api_wait_just_sleeps() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(TOKEN_PATH))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .respond_with(one_message())
            .expect(0)
            .mount(&server)
            .await;

        let started = Instant::now();
        assert!(!signal(&server).wait(Duration::from_millis(200)).await);
        assert!(started.elapsed() >= Duration::from_millis(200));
    }

    #[tokio::test]
    async fn wait_gets_a_new_token_after_a_401() {
        let server = MockServer::start().await;
        // 처음엔 t1, 그다음부터 t2 (up_to_n_times(1): 한 번만 이 응답을 쓰고 다음 mock으로 넘어간다)
        Mock::given(method("POST"))
            .and(path(TOKEN_PATH))
            .respond_with(token_json("t1"))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(TOKEN_PATH))
            .respond_with(token_json("t2"))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .and(header("authorization", "Bearer t1"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .and(header("authorization", "Bearer t2"))
            .respond_with(one_message())
            .mount(&server)
            .await;
        ack_ok(&server, 1).await;

        assert!(signal(&server).wait(Duration::from_secs(5)).await);
    }

    #[tokio::test]
    async fn the_token_is_reused_between_waits() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(TOKEN_PATH))
            .respond_with(token_json("sub-tok"))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(PULL))
            .respond_with(one_message())
            .mount(&server)
            .await;
        ack_ok(&server, 2).await;

        let mut signal = signal(&server);
        assert!(signal.wait(Duration::from_secs(5)).await);
        assert!(signal.wait(Duration::from_secs(5)).await);
    }
}

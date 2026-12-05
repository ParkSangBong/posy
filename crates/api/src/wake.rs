//! 새 사진화 작업이 생겼다고 Pub/Sub에 알린다. 데스크톱 워커는 이 신호를 기다리다 바로 작업을 가져간다.
//! 신호에는 내용이 없다. 어떤 작업을 할지는 지금처럼 워커가 claim으로 DB에서 고른다(메시지가 사라지거나 두 번 와도 된다).

use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum WakeError {
    #[error("요청 실패: {0}")]
    Http(#[from] reqwest::Error),
    #[error("{what}이(가) {status}로 답했다")]
    Status { what: &'static str, status: u16 },
    #[error("{0:?} 안에 끝나지 않았다")]
    Timeout(Duration),
}

/// Pub/Sub 토픽에 "일 생김"을 보내는 쪽. 배포에서만 만든다(PUBSUB_TOPIC이 있을 때)
#[derive(Debug)]
pub struct Waker {
    http: reqwest::Client,
    /// Cloud Run 안의 메타데이터 서버. 이 서비스 계정(posy-api)의 토큰을 준다
    metadata_url: String,
    /// Pub/Sub REST API 주소
    pubsub_url: String,
    /// 예: projects/posy-prod-516520/topics/posy-jobs
    topic: String,
    /// 이보다 오래 걸리면 포기한다. 미리보기 응답이 이만큼만 늦어진다
    timeout: Duration,
}

impl Waker {
    pub fn new(
        metadata_url: impl Into<String>,
        pubsub_url: impl Into<String>,
        topic: impl Into<String>,
        timeout: Duration,
    ) -> Self {
        Self {
            http: reqwest::Client::new(),
            metadata_url: metadata_url.into(),
            pubsub_url: pubsub_url.into(),
            topic: topic.into(),
            timeout,
        }
    }

    /// 배포 환경의 기본 주소로 만든다
    pub fn on_cloud_run(topic: impl Into<String>) -> Self {
        Self::new(
            "http://metadata.google.internal",
            "https://pubsub.googleapis.com",
            topic,
            Duration::from_secs(2),
        )
    }

    /// 토픽에 신호 하나를 보낸다. 토큰 받기부터 발행까지 합쳐 timeout 안에 끝나야 한다
    pub async fn publish(&self) -> Result<(), WakeError> {
        // timeout: 안의 Future가 시간 안에 끝나지 않으면 Err(Elapsed)를 돌려주고 기다리기를 그만둔다
        tokio::time::timeout(self.timeout, self.token_then_publish())
            .await
            .map_err(|_| WakeError::Timeout(self.timeout))?
    }

    async fn token_then_publish(&self) -> Result<(), WakeError> {
        let token: AccessToken = check(
            "메타데이터 서버",
            self.http
                .get(format!(
                    "{}/computeMetadata/v1/instance/service-accounts/default/token",
                    self.metadata_url
                ))
                // 이 헤더가 없으면 메타데이터 서버가 거절한다(다른 곳으로 가는 요청이 토큰을 빼 가지 못하게)
                .header("Metadata-Flavor", "Google")
                .send()
                .await?,
        )?
        .json()
        .await?;
        check(
            "Pub/Sub",
            self.http
                .post(format!("{}/v1/{}:publish", self.pubsub_url, self.topic))
                .bearer_auth(token.access_token)
                // 내용 없는 신호. Pub/Sub은 data나 attributes 중 하나는 있어야 받는다
                .json(&serde_json::json!({ "messages": [{ "attributes": { "kind": "new_job" } }] }))
                .send()
                .await?,
        )?;
        Ok(())
    }
}

/// 메타데이터 서버의 토큰 응답 (expires_in 등 나머지 필드는 쓰지 않는다)
#[derive(serde::Deserialize)]
struct AccessToken {
    access_token: String,
}

fn check(what: &'static str, response: reqwest::Response) -> Result<reqwest::Response, WakeError> {
    if response.status().is_success() {
        Ok(response)
    } else {
        Err(WakeError::Status {
            what,
            status: response.status().as_u16(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Instant;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    // 가짜 메타데이터 서버와 가짜 Pub/Sub을 한 서버(wiremock)에 띄운다
    const TOPIC: &str = "projects/p/topics/posy-jobs";

    fn waker(server: &MockServer, timeout: Duration) -> Waker {
        Waker::new(server.uri(), server.uri(), TOPIC, timeout)
    }

    async fn token_ok(server: &MockServer) {
        Mock::given(method("GET"))
            .and(path(
                "/computeMetadata/v1/instance/service-accounts/default/token",
            ))
            .and(header("Metadata-Flavor", "Google"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "access_token": "tok", "expires_in": 3599, "token_type": "Bearer" }),
            ))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn publish_sends_a_new_job_signal_with_the_metadata_token() {
        let server = MockServer::start().await;
        token_ok(&server).await;
        Mock::given(method("POST"))
            .and(path("/v1/projects/p/topics/posy-jobs:publish"))
            .and(header("Authorization", "Bearer tok"))
            .and(body_json(
                json!({ "messages": [{ "attributes": { "kind": "new_job" } }] }),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "messageIds": ["1"] })))
            .expect(1)
            .mount(&server)
            .await;

        waker(&server, Duration::from_secs(2))
            .publish()
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn publish_fails_when_pubsub_refuses() {
        let server = MockServer::start().await;
        token_ok(&server).await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;

        assert!(
            waker(&server, Duration::from_secs(2))
                .publish()
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn publish_gives_up_after_the_timeout() {
        let server = MockServer::start().await;
        token_ok(&server).await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(5)))
            .mount(&server)
            .await;

        let started = Instant::now();
        assert!(
            waker(&server, Duration::from_millis(100))
                .publish()
                .await
                .is_err()
        );
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}

//! posy API 클라이언트(워커 쪽). 작업 가져오기, 밑그림 받기, 사진 올리기, 실패 알리기.
//! 모든 요청에 `Authorization: Bearer <WORKER_TOKEN>`을 붙인다.

use recommend::parse::Recommendation;

use crate::job::{Job, RecommendJob, View};

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// 연결 실패, 응답 읽기 실패 등 (API 서버가 꺼졌거나 네트워크가 끊긴 경우)
    #[error("API 요청 실패: {0}")]
    Http(#[from] reqwest::Error),
    /// API가 실패 상태 코드로 답했다 (401 토큰, 409 이미 끝난 작업 등)
    #[error("API가 {status}로 답했다: {body}")]
    Status { status: u16, body: String },
}

/// Pub/Sub 구독에서 새 작업 신호를 받을 토큰(1시간짜리)과 구독 이름. API가 대신 받아 준다
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct PubSubToken {
    pub access_token: String,
    /// 예: projects/posy-prod-516520/subscriptions/posy-worker
    pub subscription: String,
}

/// API 서버 하나에 연결하는 클라이언트
#[derive(Debug, Clone)]
pub struct ApiClient {
    base_url: String,
    token: String,
    http: reqwest::Client,
}

impl ApiClient {
    /// `base_url` 예: `http://127.0.0.1:8080`
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            token: token.into(),
            http: reqwest::Client::new(),
        }
    }

    /// 작업 하나를 가져온다. 할 일이 없으면(204) None. 각도 사진도 만들 수 있다고 알린다(angles=true)
    pub async fn claim(&self) -> Result<Option<Job>, ApiError> {
        let response = self
            .http
            .post(self.url("/api/worker/jobs/claim?angles=true"))
            .bearer_auth(&self.token)
            // 본문이 없는 POST에도 Content-Length: 0을 붙인다. 없으면 Cloud Run 앞단이 411로 거절한다
            // (reqwest는 빈 본문만으로는 이 헤더를 붙이지 않는다)
            .header(reqwest::header::CONTENT_LENGTH, 0)
            .send()
            .await?;
        let response = check_status(response).await?;
        if response.status() == reqwest::StatusCode::NO_CONTENT {
            return Ok(None);
        }
        Ok(Some(response.json().await?))
    }

    /// 작업의 밑그림 PNG를 받는다
    pub async fn guide_png(&self, job: &Job) -> Result<Vec<u8>, ApiError> {
        // 공개 주소지만 Cloud Run을 바로 부르므로 토큰을 붙인다(없으면 프록시 보호에 막혀 403)
        let response = self
            .http
            .get(self.url(&job.guide_url))
            .bearer_auth(&self.token)
            .send()
            .await?;
        Ok(check_status(response).await?.bytes().await?.to_vec())
    }

    /// 각도 사진의 재료인 정면 사진을 받는다. 밑그림처럼 토큰을 붙인다
    pub async fn front_photo(&self, job: &Job) -> Result<Vec<u8>, ApiError> {
        let url = self.url(&format!("/api/previews/{}/photo", job.preview_id));
        let response = self.http.get(url).bearer_auth(&self.token).send().await?;
        Ok(check_status(response).await?.bytes().await?.to_vec())
    }

    /// 사진(JPEG)을 올려 그 각도의 작업을 끝낸다. 사진을 만든 워크플로 버전과 seed를 헤더로 함께 보낸다
    pub async fn complete(
        &self,
        preview_id: &str,
        view: View,
        photo_jpeg: Vec<u8>,
        workflow_version: &str,
        photo_seed: u32,
    ) -> Result<(), ApiError> {
        let response = self
            .http
            .post(self.url(&format!(
                "/api/worker/jobs/{preview_id}/complete?view={}",
                view.as_str()
            )))
            .bearer_auth(&self.token)
            .header("content-type", "image/jpeg")
            .header("x-workflow-version", workflow_version)
            .header("x-photo-seed", photo_seed.to_string())
            .body(photo_jpeg)
            .send()
            .await?;
        check_status(response).await?;
        Ok(())
    }

    /// 그 각도의 실패를 알린다(이유는 API에 저장된다)
    pub async fn fail(&self, preview_id: &str, view: View, reason: &str) -> Result<(), ApiError> {
        let response = self
            .http
            .post(self.url(&format!(
                "/api/worker/jobs/{preview_id}/fail?view={}",
                view.as_str()
            )))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({ "error": reason }))
            .send()
            .await?;
        check_status(response).await?;
        Ok(())
    }

    /// Pub/Sub 구독 토큰을 받는다. API에 Pub/Sub 설정이 없으면(404) None
    pub async fn pubsub_token(&self) -> Result<Option<PubSubToken>, ApiError> {
        let response = self
            .http
            .post(self.url("/api/worker/pubsub-token"))
            .bearer_auth(&self.token)
            // claim과 같은 이유(Cloud Run 앞단의 411)
            .header(reqwest::header::CONTENT_LENGTH, 0)
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Ok(Some(check_status(response).await?.json().await?))
    }

    /// 추천 작업 하나를 가져온다. 할 일이 없으면(204) None
    pub async fn claim_recommend(&self) -> Result<Option<RecommendJob>, ApiError> {
        let response = self
            .http
            .post(self.url("/api/worker/recommend/claim"))
            .bearer_auth(&self.token)
            // claim과 같은 이유(Cloud Run 앞단의 411)
            .header(reqwest::header::CONTENT_LENGTH, 0)
            .send()
            .await?;
        let response = check_status(response).await?;
        if response.status() == reqwest::StatusCode::NO_CONTENT {
            return Ok(None);
        }
        Ok(Some(response.json().await?))
    }

    /// 추천 답을 올려 작업을 끝낸다
    pub async fn complete_recommend(
        &self,
        id: &str,
        rec: &Recommendation,
        answer_no: u8,
        model: &str,
        duration_ms: u64,
    ) -> Result<(), ApiError> {
        let response = self
            .http
            .post(self.url(&format!("/api/worker/recommend/{id}/complete")))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({
                "input": rec.input,
                "reason": rec.reason,
                "answer_no": answer_no,
                "model": model,
                "duration_ms": duration_ms,
            }))
            .send()
            .await?;
        check_status(response).await?;
        Ok(())
    }

    /// 추천 작업의 실패를 알린다
    pub async fn fail_recommend(&self, id: &str, reason: &str) -> Result<(), ApiError> {
        let response = self
            .http
            .post(self.url(&format!("/api/worker/recommend/{id}/fail")))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({ "error": reason }))
            .send()
            .await?;
        check_status(response).await?;
        Ok(())
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }
}

// 2xx가 아니면 상태 코드와 본문을 에러로 (comfy 클라이언트와 같은 방식)
async fn check_status(response: reqwest::Response) -> Result<reqwest::Response, ApiError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    Err(ApiError::Status {
        status: status.as_u16(),
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::View;
    use serde_json::json;
    use wiremock::matchers::{body_bytes, body_json, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const TOKEN: &str = "test-token";
    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];

    fn job_json() -> serde_json::Value {
        json!({
            "preview_id": "Ab3dE6gH9k",
            "input": {
                "shape": "round", "size": "m", "wrapping": "kraft",
                "items": [{ "flower": "rose", "color": "red", "stems": 10 }]
            },
            "seed": 7,
            "attempt": 1,
            "guide_url": "/api/previews/Ab3dE6gH9k/guide.png",
            "flowers": [{ "flower_en": "rose", "color_en": "red", "role": "main", "stems": 10 }],
            "wrapping_en": "brown kraft paper"
        })
    }

    fn job() -> Job {
        serde_json::from_value(job_json()).unwrap()
    }

    async fn server() -> (MockServer, ApiClient) {
        let server = MockServer::start().await;
        let client = ApiClient::new(server.uri(), TOKEN);
        (server, client)
    }

    #[tokio::test]
    async fn claim_sends_the_token_and_reads_the_job() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/claim"))
            .and(header("authorization", "Bearer test-token"))
            // Cloud Run(Google Front End)은 길이를 모르는 POST를 411로 거절한다
            .and(header("content-length", "0"))
            // 각도 사진도 만들 수 있다고 알린다
            .and(query_param("angles", "true"))
            .respond_with(ResponseTemplate::new(200).set_body_json(job_json()))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(client.claim().await.unwrap(), Some(job()));
    }

    #[tokio::test]
    async fn claim_with_nothing_to_do_is_none() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/claim"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;
        assert_eq!(client.claim().await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_rejected_token_is_a_status_error_with_the_body() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/claim"))
            .respond_with(ResponseTemplate::new(401).set_body_string(r#"{"error":"unauthorized"}"#))
            .mount(&server)
            .await;
        let err = client.claim().await.unwrap_err();
        assert!(
            matches!(&err, ApiError::Status { status: 401, body } if body.contains("unauthorized")),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn the_guide_comes_from_the_job_s_guide_url() {
        let (server, client) = server().await;
        Mock::given(method("GET"))
            .and(path("/api/previews/Ab3dE6gH9k/guide.png"))
            // Cloud Run을 바로 부르므로 토큰을 붙인다(없으면 프록시 보호에 막혀 403, Phase 20)
            .and(header("authorization", "Bearer test-token"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(PNG))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(client.guide_png(&job()).await.unwrap(), PNG);
    }

    #[tokio::test]
    async fn the_front_photo_comes_from_the_preview_s_photo_url() {
        let (server, client) = server().await;
        Mock::given(method("GET"))
            .and(path("/api/previews/Ab3dE6gH9k/photo"))
            // Cloud Run을 바로 부르므로 토큰을 붙인다(없으면 프록시 보호에 막혀 403, Phase 20)
            .and(header("authorization", "Bearer test-token"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(PNG))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(client.front_photo(&job()).await.unwrap(), PNG);
    }

    #[tokio::test]
    async fn complete_sends_the_jpeg_with_its_version_and_seed() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/complete"))
            .and(header("authorization", "Bearer test-token"))
            .and(header("content-type", "image/jpeg"))
            .and(header("x-workflow-version", "qwen/photo-1"))
            .and(header("x-photo-seed", "4294967295"))
            .and(query_param("view", "left"))
            .and(body_bytes(PNG))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "done" })))
            .expect(1)
            .mount(&server)
            .await;
        client
            .complete(
                "Ab3dE6gH9k",
                View::Left,
                PNG.to_vec(),
                "qwen/photo-1",
                u32::MAX,
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn completing_a_job_that_is_no_longer_running_is_409() {
        // 시간 초과로 다른 워커가 이미 끝낸 경우 등
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/complete"))
            .respond_with(ResponseTemplate::new(409).set_body_string("conflict"))
            .mount(&server)
            .await;
        let err = client
            .complete("Ab3dE6gH9k", View::Front, PNG.to_vec(), "v", 1)
            .await
            .unwrap_err();
        assert!(
            matches!(err, ApiError::Status { status: 409, .. }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn fail_sends_the_reason() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/Ab3dE6gH9k/fail"))
            .and(header("authorization", "Bearer test-token"))
            .and(query_param("view", "right"))
            .and(body_json(json!({ "error": "ComfyUI에 연결할 수 없다" })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "queued" })))
            .expect(1)
            .mount(&server)
            .await;
        client
            .fail("Ab3dE6gH9k", View::Right, "ComfyUI에 연결할 수 없다")
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn an_unreachable_api_is_an_http_error() {
        // 9번 포트에는 아무도 없다
        let client = ApiClient::new("http://127.0.0.1:9", TOKEN);
        assert!(matches!(
            client.claim().await.unwrap_err(),
            ApiError::Http(_)
        ));
    }

    #[tokio::test]
    async fn an_https_api_is_reached_over_tls() {
        // 배포한 API(Cloud Run)는 https다. TLS 없이 빌드하면 "invalid URL, scheme is not http"로
        // 실패한다(이것도 연결 에러로 분류돼서 에러 종류만으로는 구분되지 않는다).
        // TLS가 있으면 실제로 연결을 시도하고, 9번 포트에 아무도 없어 다른 이유로 실패한다
        let client = ApiClient::new("https://127.0.0.1:9", TOKEN);
        let error = format!("{:?}", client.claim().await.unwrap_err());
        assert!(!error.contains("scheme is not http"), "{error}");
    }

    #[tokio::test]
    async fn pubsub_token_returns_the_token_and_subscription() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/pubsub-token"))
            .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "access_token": "sub-tok",
                "subscription": "projects/p/subscriptions/posy-worker"
            })))
            .expect(1)
            .mount(&server)
            .await;

        assert_eq!(
            client.pubsub_token().await.unwrap(),
            Some(PubSubToken {
                access_token: "sub-tok".into(),
                subscription: "projects/p/subscriptions/posy-worker".into(),
            })
        );
    }

    #[tokio::test]
    async fn pubsub_token_is_none_when_the_api_has_no_pubsub() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/pubsub-token"))
            .respond_with(ResponseTemplate::new(404))
            .expect(1)
            .mount(&server)
            .await;

        assert_eq!(client.pubsub_token().await.unwrap(), None);
    }

    fn recommend_job_json() -> serde_json::Value {
        json!({
            "id": "Rc3dE6gH9k",
            "request": "엄마 생신, 3만 원",
            "attempt": 1,
            "system": "You recommend bouquets.",
            "budget": 30000,
            "month": 12,
            // API가 core Catalog를 serde로 그대로 보낸 모양
            "catalog": serde_json::to_value(recommend::fixtures::catalog()).unwrap()
        })
    }

    #[tokio::test]
    async fn claim_recommend_sends_the_token_and_reads_the_job() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/recommend/claim"))
            .and(header("authorization", "Bearer test-token"))
            // 사진 작업 claim과 같은 이유(Cloud Run 앞단의 411)
            .and(header("content-length", "0"))
            .respond_with(ResponseTemplate::new(200).set_body_json(recommend_job_json()))
            .expect(1)
            .mount(&server)
            .await;
        let job = client.claim_recommend().await.unwrap().unwrap();
        assert_eq!(job.id, "Rc3dE6gH9k");
        assert_eq!(job.request, "엄마 생신, 3만 원");
        assert_eq!((job.attempt, job.budget, job.month), (1, Some(30_000), 12));
        assert_eq!(job.catalog, recommend::fixtures::catalog());
    }

    #[tokio::test]
    async fn claim_recommend_with_nothing_to_do_is_none() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/recommend/claim"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;
        assert_eq!(client.claim_recommend().await.unwrap(), None);
    }

    #[tokio::test]
    async fn complete_recommend_sends_the_answer_as_json() {
        let (server, client) = server().await;
        let rec = recommend::fixtures::answer("rose", "red", 5).unwrap();
        Mock::given(method("POST"))
            .and(path("/api/worker/recommend/Rc3dE6gH9k/complete"))
            .and(header("authorization", "Bearer test-token"))
            .and(body_json(json!({
                "input": rec.input,
                "reason": rec.reason,
                "answer_no": 2,
                "model": "qwen3-vl:8b-instruct",
                "duration_ms": 8400
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "done" })))
            .expect(1)
            .mount(&server)
            .await;
        client
            .complete_recommend("Rc3dE6gH9k", &rec, 2, "qwen3-vl:8b-instruct", 8_400)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_refused_recommend_answer_is_a_status_error() {
        // API의 검사에 걸린 답(422)
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/recommend/Rc3dE6gH9k/complete"))
            .respond_with(ResponseTemplate::new(422).set_body_string("invalid"))
            .mount(&server)
            .await;
        let rec = recommend::fixtures::answer("rose", "red", 99).unwrap();
        let err = client
            .complete_recommend("Rc3dE6gH9k", &rec, 1, "m", 1)
            .await
            .unwrap_err();
        assert!(
            matches!(err, ApiError::Status { status: 422, .. }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn fail_recommend_sends_the_reason() {
        let (server, client) = server().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/recommend/Rc3dE6gH9k/fail"))
            .and(header("authorization", "Bearer test-token"))
            .and(body_json(json!({ "error": "Ollama에 묻지 못했다" })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "queued" })))
            .expect(1)
            .mount(&server)
            .await;
        client
            .fail_recommend("Rc3dE6gH9k", "Ollama에 묻지 못했다")
            .await
            .unwrap();
    }
}

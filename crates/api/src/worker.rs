//! 워커 API: 데스크톱 AI 워커가 작업을 가져가고(claim) 사진을 올리거나(complete) 실패를 알린다(fail).
//! 모든 요청에 `Authorization: Bearer <WORKER_TOKEN>`이 있어야 한다.

use axum::body::Bytes;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use bouquet_core::areas::Areas;
use bouquet_core::layout::Scene;
use render::areas::areas;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

use crate::drafts::{DRAFT, claim_draft, complete_draft, fail_draft};
use crate::error::ApiError;
use crate::jobs::{AfterFailure, ClaimedJob, claim_job, complete_job, complete_left_job, fail_job};
use crate::photo::mirror_photo;
use crate::routes::AppState;

/// PNG 파일의 첫 8바이트
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// JPEG 파일의 첫 3바이트
const JPEG_SIGNATURE: &[u8] = &[0xff, 0xd8, 0xff];

/// 파일 앞부분(서명)으로 사진 형식(Content-Type)을 알아낸다. PNG·JPEG가 아니면 None.
/// 사진 주소에는 확장자가 없어서, 보여 줄 때도 이것으로 형식을 정한다
pub fn photo_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(PNG_SIGNATURE) {
        Some("image/png")
    } else if bytes.starts_with(JPEG_SIGNATURE) {
        Some("image/jpeg")
    } else {
        None
    }
}

/// 사진 업로드 최대 크기. axum 기본값(2MB)은 사진 한 장에 빠듯하다
pub const MAX_PHOTO_BYTES: usize = 20 * 1024 * 1024;

/// `/api/worker/...` 경로. 토큰 검사 미들웨어를 모든 경로에 건다
pub fn worker_router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/api/worker/jobs/claim", post(claim))
        .route(
            "/api/worker/jobs/{id}/complete",
            // 이 경로만 본문 한도를 늘린다
            post(complete).layer(DefaultBodyLimit::max(MAX_PHOTO_BYTES)),
        )
        .route("/api/worker/jobs/{id}/fail", post(fail))
        .route("/api/worker/pubsub-token", post(pubsub_token))
        // 한 문장 추천 작업(Phase 32). 핸들러는 recommend/http.rs
        .route(
            "/api/worker/recommend/claim",
            post(crate::recommend::http::claim_recommend),
        )
        .route(
            "/api/worker/recommend/{id}/complete",
            post(crate::recommend::http::complete_recommend),
        )
        .route(
            "/api/worker/recommend/{id}/fail",
            post(crate::recommend::http::fail_recommend),
        )
        // route_layer: 위 경로에 맞는 요청에만 미들웨어를 건다(모르는 경로는 401이 아니라 404)
        .route_layer(middleware::from_fn_with_state(state, require_token))
}

// 미들웨어: 핸들러 앞에서 요청을 먼저 보고, 통과시키거나(next.run) 바로 응답한다(Express의 미들웨어와 같다)
async fn require_token(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let expected = state
        .worker_token
        .as_deref()
        .ok_or(ApiError::Unauthorized)?;
    let given = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(ApiError::Unauthorized)?;
    // ct_eq: 앞 글자가 틀리면 바로 멈추는 ==와 달리 항상 끝까지 비교한다.
    // 응답 시간 차이로 토큰을 한 글자씩 알아내는 공격(타이밍 공격)을 막는다
    if bool::from(given.as_bytes().ct_eq(expected.as_bytes())) {
        Ok(next.run(request).await)
    } else {
        Err(ApiError::Unauthorized)
    }
}

// 워커가 Pub/Sub에서 신호를 기다릴 수 있게 구독 토큰을 준다. DB를 건드리지 않는다(Neon을 깨우지 않게)
async fn pubsub_token(State(state): State<AppState>) -> Result<Response, ApiError> {
    let subscriber = state.subscriber.as_deref().ok_or(ApiError::NotFound)?;
    let issued = subscriber
        .issue()
        .await
        .map_err(|e| ApiError::Internal(format!("Pub/Sub 구독 토큰을 받지 못했다: {e}")))?;
    Ok(Json(issued).into_response())
}

/// `claim?angles=true&drafts=true`: 각도 사진과 작은 사진도 만들 줄 아는 워커. 없으면 false(정면만 받는 예전 워커)
#[derive(Debug, Deserialize)]
struct ClaimQuery {
    // #[serde(default)]: 주소에 이 값이 없으면 bool의 기본값(false)으로 채운다
    #[serde(default)]
    angles: bool,
    #[serde(default)]
    drafts: bool,
}

/// `complete?view=left`처럼 어느 각도의 작업인지. 없으면 정면(예전 워커)
#[derive(Debug, Deserialize)]
pub(crate) struct ViewQuery {
    #[serde(default = "front")]
    view: String,
}

fn front() -> String {
    "front".into()
}

// 주소의 view를 확인해 꺼낸다. 만들지 않는 각도(예: top)는 400
pub(crate) fn view_of(query: Result<Query<ViewQuery>, QueryRejection>) -> Result<String, ApiError> {
    let Query(query) = query.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    if ["front", "left", "right"].contains(&query.view.as_str()) {
        Ok(query.view)
    } else {
        Err(ApiError::BadRequest(format!("모르는 각도: {}", query.view)))
    }
}

// 워커가 결과를 알리는 작업의 종류: 각도 사진이거나 작은 사진(draft)
fn job_view_of(query: Result<Query<ViewQuery>, QueryRejection>) -> Result<String, ApiError> {
    match query {
        Ok(Query(query)) if query.view == DRAFT => Ok(query.view),
        other => view_of(other),
    }
}

// 다음 작업 하나. 이미 모양을 고른 사람의 큰 사진 → 고르는 사람의 작은 사진 → 각도 사진 순서다
async fn next_job(state: &AppState, query: &ClaimQuery) -> Result<Option<ClaimedJob>, sqlx::Error> {
    if query.drafts {
        if let Some(front) = claim_job(&state.pool, false).await? {
            return Ok(Some(front));
        }
        if let Some(draft) = claim_draft(state).await? {
            return Ok(Some(draft));
        }
    }
    claim_job(&state.pool, query.angles).await
}

/// 워커에게 보내는 작업: 작업 내용에 사진 AI가 쓸 자리 표를 더한 것
#[derive(Debug, Serialize)]
struct JobWithAreas {
    // flatten: 안의 필드들을 한 단계 위로 펼친다. JSON에는 job이라는 이름 없이 바로 보인다
    #[serde(flatten)]
    job: ClaimedJob,
    /// 저장해 둔 장면을 읽을 수 없으면 null (모양 변형이 없던 엔진 6까지의 미리보기)
    areas: Option<Areas>,
}

// 작업이 있으면 200 + 작업, 없으면 204(본문 없음). 워커는 204면 잠시 쉬었다 다시 묻는다
async fn claim(
    State(state): State<AppState>,
    query: Result<Query<ClaimQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let Query(query) = query.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let Some(mut job) = next_job(&state, &query).await? else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    // take(): 값을 꺼내 가져오고 그 자리에는 기본값(null)을 남긴다. 큰 JSON을 복사하지 않는다
    let areas = serde_json::from_value::<Scene>(job.scene.take())
        .map_err(|e| e.to_string())
        .and_then(|scene| areas(&scene, &state.library).map_err(|e| e.to_string()))
        .inspect_err(|e| tracing::warn!(preview = %job.preview_id, "자리 표를 만들지 못했다: {e}"))
        .ok();
    Ok(Json(JobWithAreas { job, areas }).into_response())
}

// 본문은 사진(PNG·JPEG) 그대로(Bytes), 워크플로 버전과 사진 seed는 헤더로 받는다(base64 JSON보다 작고 단순하다)
async fn complete(
    State(state): State<AppState>,
    Path(id): Path<String>,
    view: Result<Query<ViewQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let view = job_view_of(view)?;
    let version = headers
        .get("x-workflow-version")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::BadRequest("X-Workflow-Version 헤더가 필요하다".into()))?;
    // parse::<u32>(): 숫자가 아니거나 음수, 2^32 이상이면 에러
    let seed = headers
        .get("x-photo-seed")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| ApiError::BadRequest("X-Photo-Seed 헤더(0 ~ 2^32-1)가 필요하다".into()))?;
    if photo_type(&body).is_none() {
        return Err(ApiError::BadRequest("본문이 PNG·JPEG가 아니다".into()));
    }
    // 왼쪽 사진은 뒤집어 오른쪽 사진도 만든다. 읽을 수 없는 사진이면 400(작업은 running 그대로)
    let done = if view == "left" {
        let mirrored = mirror_photo(&body)
            .map_err(|e| ApiError::BadRequest(format!("사진을 읽을 수 없다: {e}")))?;
        complete_left_job(&state.pool, &id, &body, &mirrored, version, seed).await?
    } else if view == DRAFT {
        complete_draft(&state.pool, &id, &body).await?
    } else {
        complete_job(&state.pool, &id, &view, &body, version, seed).await?
    };
    if done {
        Ok(Json(json!({ "status": "done" })))
    } else {
        Err(ApiError::Conflict("running인 작업이 아니다".into()))
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FailRequest {
    error: String,
}

async fn fail(
    State(state): State<AppState>,
    Path(id): Path<String>,
    view: Result<Query<ViewQuery>, QueryRejection>,
    body: Result<Json<FailRequest>, JsonRejection>,
) -> Result<Json<Value>, ApiError> {
    let view = job_view_of(view)?;
    let Json(request) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    if request.error.trim().is_empty() {
        return Err(ApiError::BadRequest("실패 이유가 비어 있다".into()));
    }
    let after = if view == DRAFT {
        fail_draft(&state.pool, &id, &request.error).await?
    } else {
        fail_job(&state.pool, &id, &view, &request.error).await?
    };
    let status = match after {
        Some(AfterFailure::Queued) => "queued",
        Some(AfterFailure::Failed) => "failed",
        None => return Err(ApiError::Conflict("running인 작업이 아니다".into())),
    };
    Ok(Json(json!({ "status": status })))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::photo_type;
    use crate::routes::tests::{get, json_of, post_at};
    use crate::routes::{AppState, router};
    use crate::test_support::{WORKER_TOKEN, red_blue_png, test_state};
    use crate::wake::SubscriberTokens;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use bouquet_core::input::BouquetInput;
    use bouquet_core::layout::layout;
    use render::areas::areas;
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use std::sync::Arc;
    use tower::ServiceExt;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 1, 2, 3];
    const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];

    #[test]
    fn a_photo_s_type_comes_from_its_first_bytes() {
        assert_eq!(photo_type(PNG), Some("image/png"));
        assert_eq!(photo_type(JPEG), Some("image/jpeg"));
    }

    #[test]
    fn anything_else_is_not_a_photo() {
        let cases: [(&[u8], &str); 4] = [
            (b"", "빈 본문"),
            (b"GIF89a....", "GIF"),
            (&[0xff, 0xd8], "잘린 JPEG 서명"),
            (&[0x89, b'P', b'N', b'G'], "잘린 PNG 서명"),
        ];
        for (bytes, case) in cases {
            assert_eq!(photo_type(bytes), None, "{case}");
        }
    }

    // (이름, 값) 헤더 한 줄
    pub(crate) type Header<'a> = (&'a str, &'a str);

    // 워커처럼 토큰을 붙여 POST한다. (상태 코드, 본문 JSON — 본문이 없으면 Null)
    pub(crate) async fn worker_post(
        state: &AppState,
        uri: &str,
        token: Option<&str>,
        headers: &[Header<'_>],
        body: Vec<u8>,
    ) -> (StatusCode, Value) {
        let mut request = Request::post(uri);
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = router(state.clone())
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (status, json)
    }

    async fn claim(state: &AppState) -> (StatusCode, Value) {
        worker_post(
            state,
            "/api/worker/jobs/claim",
            Some(WORKER_TOKEN),
            &[],
            vec![],
        )
        .await
    }

    // 웹처럼 미리보기를 하나 만든다(작업도 하나 쌓인다)
    async fn new_preview(state: &AppState, seed: u32) -> String {
        let body = json!({
            "input": {
                "shape": "round", "size": "m", "wrapping": "kraft",
                "items": [{ "flower": "rose", "color": "red", "stems": 10 }]
            },
            "seed": seed
        });
        let request = Request::post("/api/previews")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = router(state.clone()).oneshot(request).await.unwrap();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        json["id"].as_str().unwrap().to_string()
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn every_worker_route_needs_the_token(pool: PgPool) {
        let state = test_state(pool).await;
        let routes = [
            "/api/worker/jobs/claim",
            "/api/worker/jobs/Ab3dE6gH9k/complete",
            "/api/worker/jobs/Ab3dE6gH9k/fail",
            "/api/worker/pubsub-token",
        ];
        for uri in routes {
            for token in [None, Some("wrong-token"), Some("test-worker-toke")] {
                let (status, body) = worker_post(&state, uri, token, &[], vec![]).await;
                assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} {token:?}");
                assert_eq!(body, json!({ "error": "unauthorized" }), "{uri}");
            }
        }
        // "Bearer " 없이 토큰만 보내도 거절
        let (status, _) = worker_post(
            &state,
            "/api/worker/jobs/claim",
            None,
            &[("authorization", WORKER_TOKEN)],
            vec![],
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn without_a_configured_token_the_worker_api_is_closed(pool: PgPool) {
        let state = AppState {
            worker_token: None,
            ..test_state(pool).await
        };
        let (status, _) = claim(&state).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn claim_gives_a_job_or_204_when_there_is_none(pool: PgPool) {
        let state = test_state(pool).await;
        let (status, body) = claim(&state).await;
        assert_eq!((status, body), (StatusCode::NO_CONTENT, Value::Null));

        let id = new_preview(&state, 7).await;
        let (status, job) = claim(&state).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(job["preview_id"], id.as_str());
        assert_eq!(job["seed"], 7);
        assert_eq!(job["attempt"], 1);
        assert_eq!(job["input"]["items"][0]["flower"], "rose");
        assert_eq!(job["guide_url"], format!("/api/previews/{id}/guide.png"));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn complete_takes_a_png_body_and_its_workflow_version(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        claim(&state).await;
        let uri = format!("/api/worker/jobs/{id}/complete");
        let version = [
            ("x-workflow-version", "qwen-2511-q4km/1"),
            ("x-photo-seed", "77"),
        ];

        let (status, body) =
            worker_post(&state, &uri, Some(WORKER_TOKEN), &version, PNG.to_vec()).await;
        assert_eq!(
            (status, body),
            (StatusCode::OK, json!({ "status": "done" }))
        );
        // 이미 끝났다
        let (status, body) =
            worker_post(&state, &uri, Some(WORKER_TOKEN), &version, PNG.to_vec()).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["error"], "conflict");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn complete_takes_a_jpeg_body_too(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        claim(&state).await;
        let (status, _) = worker_post(
            &state,
            &format!("/api/worker/jobs/{id}/complete"),
            Some(WORKER_TOKEN),
            &[
                ("x-workflow-version", "qwen-2511-q4km/1"),
                ("x-photo-seed", "77"),
            ],
            JPEG.to_vec(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn complete_rejects_a_non_png_or_a_missing_version(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        claim(&state).await;
        let uri = format!("/api/worker/jobs/{id}/complete");
        let version = [
            ("x-workflow-version", "qwen-2511-q4km/1"),
            ("x-photo-seed", "77"),
        ];
        let v = ("x-workflow-version", "qwen-2511-q4km/1");
        let cases: [(&[Header], Vec<u8>, &str); 8] = [
            (&version, vec![], "빈 본문"),
            (&version, b"GIF89a....".to_vec(), "PNG·JPEG가 아님"),
            (&[("x-photo-seed", "77")], PNG.to_vec(), "버전 없음"),
            (
                &[("x-workflow-version", " "), ("x-photo-seed", "77")],
                PNG.to_vec(),
                "빈 버전",
            ),
            (&[v], PNG.to_vec(), "seed 없음"),
            (
                &[v, ("x-photo-seed", "abc")],
                PNG.to_vec(),
                "숫자가 아닌 seed",
            ),
            (&[v, ("x-photo-seed", "-1")], PNG.to_vec(), "음수 seed"),
            (
                &[v, ("x-photo-seed", "4294967296")],
                PNG.to_vec(),
                "2^32 seed",
            ),
        ];
        for (headers, body, case) in cases {
            let (status, json) = worker_post(&state, &uri, Some(WORKER_TOKEN), headers, body).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{case}");
            assert_eq!(json["error"], "bad_request", "{case}");
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_photo_larger_than_axum_s_default_limit_is_accepted(pool: PgPool) {
        // axum은 기본으로 본문을 2MB까지만 받는다. 사진은 그보다 클 수 있다
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        claim(&state).await;
        let mut big = PNG.to_vec();
        big.resize(3 * 1024 * 1024, 0);
        let (status, _) = worker_post(
            &state,
            &format!("/api/worker/jobs/{id}/complete"),
            Some(WORKER_TOKEN),
            &[
                ("x-workflow-version", "qwen-2511-q4km/1"),
                ("x-photo-seed", "77"),
            ],
            big,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn fail_tells_whether_the_job_waits_again(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        let uri = format!("/api/worker/jobs/{id}/fail");
        let reason = json!({ "error": "ComfyUI에 연결할 수 없다" })
            .to_string()
            .into_bytes();
        let json_header = [("content-type", "application/json")];

        // 아직 가져가지 않았다
        let (status, _) = worker_post(
            &state,
            &uri,
            Some(WORKER_TOKEN),
            &json_header,
            reason.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);

        claim(&state).await;
        let (status, body) = worker_post(
            &state,
            &uri,
            Some(WORKER_TOKEN),
            &json_header,
            reason.clone(),
        )
        .await;
        assert_eq!(
            (status, body),
            (StatusCode::OK, json!({ "status": "queued" }))
        );

        // 이유가 없으면 400
        claim(&state).await;
        let (status, _) = worker_post(
            &state,
            &uri,
            Some(WORKER_TOKEN),
            &json_header,
            b"{}".to_vec(),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn without_subscriber_config_the_pubsub_token_route_is_404(pool: PgPool) {
        let state = test_state(pool).await;
        let (status, _) = worker_post(
            &state,
            "/api/worker/pubsub-token",
            Some(WORKER_TOKEN),
            &[],
            vec![],
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_pubsub_token_route_gives_the_token_without_touching_the_db(pool: PgPool) {
        // 가짜 메타데이터 서버와 가짜 IAM
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(
                "/computeMetadata/v1/instance/service-accounts/default/token",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "access_token": "tok", "expires_in": 3599, "token_type": "Bearer" }),
            ))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(
                "/v1/projects/-/serviceAccounts/posy-worker@p.iam.gserviceaccount.com:generateAccessToken",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "accessToken": "sub-tok", "expireTime": "2026-12-05T13:00:00Z" }),
            ))
            .mount(&server)
            .await;
        let state = AppState {
            subscriber: Some(Arc::new(SubscriberTokens::new(
                server.uri(),
                server.uri(),
                "posy-worker@p.iam.gserviceaccount.com",
                "projects/p/subscriptions/posy-worker",
            ))),
            ..test_state(pool).await
        };
        // DB 연결을 닫아 둔다. 그래도 200이면 이 경로가 DB를 건드리지 않는다(Neon을 깨우지 않는다)
        state.pool.close().await;

        let (status, body) = worker_post(
            &state,
            "/api/worker/pubsub-token",
            Some(WORKER_TOKEN),
            &[],
            vec![],
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({
                "access_token": "sub-tok",
                "subscription": "projects/p/subscriptions/posy-worker"
            })
        );
    }

    // ---- 각도 사진 (Phase 11) ----

    // 정면 사진을 끝내 각도 작업 둘을 쌓는다(예전 워커처럼 view 없이)
    async fn finish_front(state: &AppState, id: &str) {
        claim(state).await;
        let uri = format!("/api/worker/jobs/{id}/complete");
        let headers = [("x-workflow-version", "qwen/1"), ("x-photo-seed", "77")];
        let (status, _) =
            worker_post(state, &uri, Some(WORKER_TOKEN), &headers, PNG.to_vec()).await;
        assert_eq!(status, StatusCode::OK);
    }

    const CLAIM_ANGLES: &str = "/api/worker/jobs/claim?angles=true";
    const ANGLE_HEADERS: [Header; 2] = [
        ("x-workflow-version", "qwen/angle-1"),
        ("x-photo-seed", "78"),
    ];

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_job_tells_the_worker_where_every_flower_goes(pool: PgPool) {
        let state = test_state(pool).await;
        new_preview(&state, 7).await;
        let (_, job) = claim(&state).await;

        // 화면에서 본 밑그림과 같은 장면(같은 입력, 같은 seed)의 자리 표다
        let input: BouquetInput = serde_json::from_value(job["input"].clone()).unwrap();
        let scene = layout(&input, &state.catalog, 7);
        let expected = areas(&scene, &state.library).unwrap();
        assert_eq!(expected.flowers.len(), 10);
        assert_eq!(job["areas"], serde_json::to_value(&expected).unwrap());
        // 장면은 크고 워커가 쓰지 않으니 보내지 않는다
        assert_eq!(job.get("scene"), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_preview_from_before_the_forms_has_no_areas(pool: PgPool) {
        // 엔진 6까지의 장면에는 변형(form)이 없다. 배포할 때 기다리던 작업이 이럴 수 있다.
        // 작업을 내주는 일 자체가 에러가 되면 뒤에 기다리는 작업까지 막힌다
        let state = test_state(pool.clone()).await;
        new_preview(&state, 7).await;
        sqlx::query("UPDATE previews SET scene = scene - 'form'")
            .execute(&pool)
            .await
            .unwrap();
        let (status, job) = claim(&state).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(job["areas"], Value::Null);
        assert_eq!(job["seed"], 7);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn only_a_worker_asking_for_angles_gets_angle_jobs(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        finish_front(&state, &id).await;

        // 지금 데스크톱의 worker.exe처럼 묻지 않으면 각도 작업은 없다
        let (status, _) = claim(&state).await;
        assert_eq!(status, StatusCode::NO_CONTENT);

        let (status, job) =
            worker_post(&state, CLAIM_ANGLES, Some(WORKER_TOKEN), &[], vec![]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (job["preview_id"].as_str(), job["view"].as_str()),
            (Some(id.as_str()), Some("left"))
        );
        // 누운 꽃다발인지 알아야 옆모습 문장을 고를 수 있다
        assert!(job["areas"]["form"].is_string(), "{}", job["areas"]);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn complete_and_fail_name_their_view(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        finish_front(&state, &id).await;
        worker_post(&state, CLAIM_ANGLES, Some(WORKER_TOKEN), &[], vec![]).await; // left

        let (status, body) = worker_post(
            &state,
            &format!("/api/worker/jobs/{id}/fail?view=left"),
            Some(WORKER_TOKEN),
            &[("content-type", "application/json")],
            json!({ "error": "ComfyUI에 연결할 수 없다" })
                .to_string()
                .into_bytes(),
        )
        .await;
        assert_eq!(
            (status, body),
            (StatusCode::OK, json!({ "status": "queued" }))
        );

        worker_post(&state, CLAIM_ANGLES, Some(WORKER_TOKEN), &[], vec![]).await; // left 다시
        let (status, body) = worker_post(
            &state,
            &format!("/api/worker/jobs/{id}/complete?view=left"),
            Some(WORKER_TOKEN),
            &ANGLE_HEADERS,
            red_blue_png(),
        )
        .await;
        assert_eq!(
            (status, body),
            (StatusCode::OK, json!({ "status": "done" }))
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_left_photo_that_cannot_be_mirrored_is_400_and_stays_running(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        finish_front(&state, &id).await;
        worker_post(&state, CLAIM_ANGLES, Some(WORKER_TOKEN), &[], vec![]).await; // left
        let uri = format!("/api/worker/jobs/{id}/complete?view=left");

        let (status, body) = worker_post(
            &state,
            &uri,
            Some(WORKER_TOKEN),
            &ANGLE_HEADERS,
            PNG.to_vec(),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], "bad_request");
        // 아직 running이라 제대로 된 사진으로 끝낼 수 있다
        let (status, _) = worker_post(
            &state,
            &uri,
            Some(WORKER_TOKEN),
            &ANGLE_HEADERS,
            red_blue_png(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_unknown_view_is_400(pool: PgPool) {
        // 바로 위(top) 같은 각도는 만들지 않는다
        let state = test_state(pool).await;
        let id = new_preview(&state, 7).await;
        let (status, _) = worker_post(
            &state,
            &format!("/api/worker/jobs/{id}/complete?view=top"),
            Some(WORKER_TOKEN),
            &[("x-workflow-version", "v"), ("x-photo-seed", "1")],
            PNG.to_vec(),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    // 작은 사진도 만들 줄 아는 워커로 작업을 가져간다
    async fn claim_any(state: &AppState) -> (StatusCode, Value) {
        let uri = "/api/worker/jobs/claim?angles=true&drafts=true";
        worker_post(state, uri, Some(WORKER_TOKEN), &[], vec![]).await
    }

    fn ten_roses() -> Value {
        json!({
            "shape": "round", "size": "m", "wrapping": "kraft",
            "items": [{ "flower": "rose", "color": "red", "stems": 10 }]
        })
    }

    // 웹처럼 모양 고르는 화면의 묶음을 하나 만든다(작은 사진 작업 네 개)
    async fn new_drafts(state: &AppState) -> String {
        let body = json!({ "input": ten_roses(), "start": 7, "skip": 0 });
        let (status, body) = post_at(state, "/api/drafts", body.to_string()).await;
        assert_eq!(status, StatusCode::CREATED);
        body["id"].as_str().unwrap().to_string()
    }

    // 사진(또는 다른 본문)을 올린다
    async fn hand_in(state: &AppState, id: &str, view: &str, body: &[u8]) -> StatusCode {
        let uri = format!("/api/worker/jobs/{id}/complete?view={view}");
        let headers = [
            ("x-workflow-version", "flux3/draft-1"),
            ("x-photo-seed", "7"),
        ];
        let (status, _) =
            worker_post(state, &uri, Some(WORKER_TOKEN), &headers, body.to_vec()).await;
        status
    }

    // 이 화면의 핵심: 작은 사진을 고르면 나오는 큰 사진과 같은 꽃다발이어야 한다
    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_draft_job_is_the_same_bouquet_as_the_big_photo(pool: PgPool) {
        let state = test_state(pool).await;
        let body = json!({ "input": ten_roses(), "start": 7, "skip": 0 });
        let (_, drawn) = post_at(&state, "/api/sketches", body.to_string()).await;
        let id = new_drafts(&state).await;
        for (i, sketch) in drawn["sketches"].as_array().unwrap().iter().enumerate() {
            let (status, draft) = claim_any(&state).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(draft["view"], "draft");
            assert_eq!(draft["preview_id"], format!("{id}-{i}"));
            assert_eq!(draft["attempt"], 1);

            // 이 그림을 골라 큰 사진을 만든다
            let mut input = ten_roses();
            input["shape"] = sketch["shape"].clone();
            let chosen = json!({ "input": input, "seed": sketch["seed"] });
            post_at(&state, "/api/previews", chosen.to_string()).await;
            let (_, big) = claim_any(&state).await;
            assert_eq!(big["view"], "front");
            for same in ["input", "seed", "flowers", "wrapping_en", "areas"] {
                assert_eq!(draft[same], big[same], "{same}");
            }
            assert!(draft["areas"].is_object());
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn big_photos_come_first_then_drafts_then_side_views(pool: PgPool) {
        let state = test_state(pool).await;
        // 정면이 끝난 미리보기(왼쪽 작업이 기다린다), 그 뒤에 묶음, 맨 나중에 새 미리보기
        let first = new_preview(&state, 1).await;
        claim_any(&state).await;
        assert_eq!(hand_in(&state, &first, "front", JPEG).await, StatusCode::OK);
        let drafts = new_drafts(&state).await;
        let second = new_preview(&state, 2).await;

        let mut order = vec![];
        while let (StatusCode::OK, job) = claim_any(&state).await {
            order.push(format!(
                "{} {}",
                job["view"].as_str().unwrap(),
                job["preview_id"].as_str().unwrap()
            ));
        }
        assert_eq!(
            order,
            [
                format!("front {second}"),
                format!("draft {drafts}-0"),
                format!("draft {drafts}-1"),
                format!("draft {drafts}-2"),
                format!("draft {drafts}-3"),
                format!("left {first}"),
            ]
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_screen_nobody_looks_at_gets_no_photos(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = new_drafts(&state).await;
        sqlx::query("UPDATE drafts SET seen_at = now() - interval '11 seconds'")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(claim_any(&state).await.0, StatusCode::NO_CONTENT);
        // 다시 묻기 시작하면(잠깐 끊겼던 휴대폰) 이어서 만든다
        get(&state, &format!("/api/drafts/{id}")).await;
        assert_eq!(claim_any(&state).await.0, StatusCode::OK);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_worker_that_does_not_know_drafts_never_gets_one(pool: PgPool) {
        let state = test_state(pool).await;
        new_drafts(&state).await;
        assert_eq!(claim(&state).await.0, StatusCode::NO_CONTENT);
        let uri = "/api/worker/jobs/claim?angles=true";
        let (status, _) = worker_post(&state, uri, Some(WORKER_TOKEN), &[], vec![]).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_draft_is_handed_in_once_and_then_shown(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_drafts(&state).await;
        let job = format!("{id}-0");
        // 아직 가져가지 않은 작업, 사진이 아닌 본문
        assert_eq!(
            hand_in(&state, &job, "draft", JPEG).await,
            StatusCode::CONFLICT
        );
        claim_any(&state).await;
        assert_eq!(
            hand_in(&state, &job, "draft", b"no").await,
            StatusCode::BAD_REQUEST
        );

        assert_eq!(hand_in(&state, &job, "draft", JPEG).await, StatusCode::OK);
        assert_eq!(
            hand_in(&state, &job, "draft", JPEG).await,
            StatusCode::CONFLICT
        );
        let body = json_of(get(&state, &format!("/api/drafts/{id}")).await).await;
        assert_eq!(body["drafts"][0]["status"], "done");
        assert_eq!(body["drafts"][1]["status"], "queued");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_failed_draft_is_not_tried_again(pool: PgPool) {
        // 없어도 그림이 보인다. 다시 만드느라 다음 사진을 늦추지 않는다
        let state = test_state(pool).await;
        let id = new_drafts(&state).await;
        claim_any(&state).await;
        let uri = format!("/api/worker/jobs/{id}-0/fail?view=draft");
        let body = br#"{"error":"ComfyUI"}"#.to_vec();
        let headers = [("content-type", "application/json")];
        let (status, answer) =
            worker_post(&state, &uri, Some(WORKER_TOKEN), &headers, body.clone()).await;
        assert_eq!(
            (status, &answer["status"]),
            (StatusCode::OK, &json!("failed"))
        );
        let (status, _) = worker_post(&state, &uri, Some(WORKER_TOKEN), &headers, body).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(claim_any(&state).await.1["preview_id"], format!("{id}-1"));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn strange_draft_names_are_not_jobs(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_drafts(&state).await;
        claim_any(&state).await;
        for name in [
            id.clone(),
            format!("{id}-"),
            format!("{id}-x"),
            format!("{id}--1"),
        ] {
            let status = hand_in(&state, &name, "draft", JPEG).await;
            assert_eq!(status, StatusCode::CONFLICT, "{name}");
        }
    }
}

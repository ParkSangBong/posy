//! HTTP 경로와 핸들러. 요청을 받아 카탈로그·미리보기 함수를 부르고 JSON으로 답한다.

use std::sync::Arc;

use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bouquet_core::catalog::Catalog;
use bouquet_core::input::BouquetInput;
use bouquet_core::price::{PriceRange, price_range};
use bouquet_core::validate::{Warning, validate};
use render::assets::AssetLibrary;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use sqlx::types::Json as SqlJson;
use time::{OffsetDateTime, UtcOffset};
use ts_rs::TS;

use crate::catalog::CatalogView;
use crate::drafts::{DraftGate, get_draft_photo, get_drafts, post_drafts};
use crate::error::ApiError;
use crate::guard::{CLIENT_IP_HEADER, require_proxy};
use crate::preview::create_preview_for;
use crate::sketches::{SketchGate, post_sketches};
use crate::wake::{SubscriberTokens, Waker};
use crate::worker::{ViewQuery, photo_type, view_of, worker_router};

/// 모든 요청이 함께 쓰는 상태. 서버가 켜질 때 한 번 만든다.
// Arc: 여러 스레드가 같은 값을 함께 읽게 하는 "참조 개수를 세는" 포인터.
// 요청마다 AppState를 복제(clone)해도 카탈로그 자체는 복사되지 않고 개수만 1 늘어난다
// PgPool은 안에서 이미 Arc로 공유하는 연결 묶음이라 그대로 복제해도 된다
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// 검사·레이아웃·예상 가격용
    pub catalog: Arc<Catalog>,
    /// 웹 화면용 (포장지 색 hex도 여기서 찾는다)
    pub catalog_view: Arc<CatalogView>,
    /// 꽃 재료 이미지 (약 36MB). 서버가 켜질 때 한 번 읽는다
    pub library: Arc<AssetLibrary>,
    /// 모양 그림을 하루에 몇 번, 동시에 몇 명까지 그릴지 지킨다
    pub sketches: Arc<SketchGate>,
    /// 한 사람이 하루에 몇 번까지 모양을 사진으로 볼지 지킨다
    pub drafts: Arc<DraftGate>,
    /// 워커 API 토큰(`Authorization: Bearer …`). 없으면 워커 API를 모두 거절한다
    pub worker_token: Option<Arc<str>>,
    /// 웹 서버만 아는 비밀값(`x-posy-proxy-secret`). 없으면(로컬 개발) 공개 경로를 검사하지 않는다(ADR-0011)
    pub proxy_secret: Option<Arc<str>>,
    /// 새 사진화 작업을 Pub/Sub으로 워커에게 알린다. 없으면(로컬 개발) 알리지 않고, 워커는 묻는 간격대로 찾아간다
    pub waker: Option<Arc<Waker>>,
    /// 워커에게 Pub/Sub 구독 토큰을 대신 받아 준다. 없으면 `/api/worker/pubsub-token`이 404
    pub subscriber: Option<Arc<SubscriberTokens>>,
}

/// API 경로 전체
pub fn router(state: AppState) -> Router {
    Router::new()
        // get(...): 이 경로의 GET만 받는다. 다른 메서드는 axum이 405로 답한다
        .route("/api/catalog", get(get_catalog))
        .route("/api/previews", post(post_preview))
        // 고르는 화면이 꽃·송이 수를 바꿀 때마다 부른다(Phase 28). 저장하지 않는다
        .route("/api/price", post(post_price))
        // 모양 고르는 화면의 작은 그림들(Phase 41). 저장하지 않는다
        .route("/api/sketches", post(post_sketches))
        // 그 그림들을 진짜 사진으로 바꾸기(Phase 46): 묶음을 만들고, 끝난 사진을 물어 간다
        .route("/api/drafts", post(post_drafts))
        .route("/api/drafts/{id}", get(get_drafts))
        .route("/api/drafts/{id}/{position}", get(get_draft_photo))
        .route("/api/previews/{id}", get(get_preview))
        .route("/api/previews/{id}/guide.png", get(get_guide))
        .route("/api/previews/{id}/photo", get(get_photo))
        // 한 문장 추천(Phase 32): 요청을 쌓고, 데스크톱 워커가 답을 올리면 웹이 물어 간다
        .route(
            "/api/recommend",
            post(crate::recommend::http::post_recommend),
        )
        .route(
            "/api/recommend/{id}",
            get(crate::recommend::http::get_recommend),
        )
        // 운영 상태: 매시간 GitHub Actions가 사이트 주소로 부른다(Phase 21)
        .route("/api/ops/status", get(crate::ops::get_status))
        // route_layer는 위에 적은 경로에만 걸린다. 그래서 아래 health와 워커 경로는 비밀 헤더 검사를 받지 않는다
        .route_layer(middleware::from_fn_with_state(state.clone(), require_proxy))
        // Cloud Run은 /healthz처럼 z로 끝나는 경로를 자기가 쓰므로 이 이름을 쓴다
        .route("/api/health", get(|| async { "ok" }))
        // merge: 다른 Router의 경로를 합친다(워커 경로에는 토큰 검사가 따로 걸려 있다)
        .merge(worker_router(state.clone()))
        // with_state: 핸들러들이 State(...) 추출기로 이 값을 꺼내 쓴다
        .with_state(state)
}

/// `POST /api/previews` 요청 본문
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreatePreviewRequest {
    pub input: BouquetInput,
    /// 없으면 서버가 뽑는다. 모양 고르는 화면은 고른 그림의 seed를 보낸다
    // ts(optional): TS에서 `seed?: number`(빼도 되는 필드)로 만든다
    #[ts(optional)]
    pub seed: Option<u32>,
}

/// `POST /api/price` 요청 본문. 고르는 중인 꽃다발
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PriceRequest {
    pub input: BouquetInput,
}

/// `POST /api/price` 응답. 꽃값이 없는 꽃이 있으면 price는 null
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PriceEstimate {
    pub price: Option<PriceRange>,
}

/// `POST /api/previews` 응답
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PreviewCreated {
    pub id: String,
    pub seed: u32,
    pub reused: bool,
    pub warnings: Vec<Warning>,
    pub guide_url: String,
}

/// `GET /api/previews/{id}` 응답. 공유 링크 화면이 쓴다
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PreviewView {
    pub id: String,
    pub seed: u32,
    /// 정리된 입력 (꽃 줄은 (꽃, 색) 순)
    pub input: BouquetInput,
    /// UTC, RFC 3339 (예: 2026-12-01T07:21:05Z)
    pub created_at: String,
    pub guide_url: String,
    /// 정면 사진
    pub photo: PhotoView,
    /// 조금 위에서 왼쪽·오른쪽으로 돌린 사진. 정면이 끝나야 생기고, 한 송이와 Phase 11 전 미리보기는 비어 있다
    pub views: Vec<AnglePhotoView>,
    /// 예상 가격 범위. 저장하지 않고 지금 꽃값으로 계산한다. 꽃값이 없는 꽃이 있으면 null
    pub price: Option<PriceRange>,
}

/// 각도 사진 하나의 상태
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AnglePhotoView {
    #[ts(type = r#""left" | "right""#)]
    pub view: String,
    #[ts(type = r#""queued" | "running" | "done" | "failed""#)]
    pub status: String,
    /// done일 때만
    pub url: Option<String>,
}

/// 사진화 상태. 웹은 queued·running이면 밑그림을 보여 주며 기다리고, done이면 사진으로 바꾼다
#[derive(Debug, Serialize, TS)]
pub struct PhotoView {
    /// "queued" | "running" | "done" | "failed"
    #[ts(type = r#""queued" | "running" | "done" | "failed""#)]
    pub status: String,
    /// done일 때만
    pub url: Option<String>,
}

// 핸들러: 인자 자리에 "요청에서 무엇을 꺼낼지"(추출기)를 적으면 axum이 채워 준다.
// Json(...)으로 돌려주면 JSON 본문 + Content-Type: application/json 응답이 된다
async fn get_catalog(State(state): State<AppState>) -> Json<Arc<CatalogView>> {
    Json(state.catalog_view)
}

// 미리보기 만들기와 같은 검사를 먼저 한다. 틀린 입력은 422이고, 송이 수 한도 검사 덕에 가격 계산이 넘치지 않는다
async fn post_price(
    State(state): State<AppState>,
    body: Result<Json<PriceRequest>, JsonRejection>,
) -> Result<Json<PriceEstimate>, ApiError> {
    let Json(request) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let month = month_in_korea(OffsetDateTime::now_utc());
    let report = validate(&request.input, &state.catalog, month);
    if !report.errors.is_empty() {
        return Err(ApiError::Invalid(report));
    }
    let price = price_range(&request.input, &state.catalog.prices);
    Ok(Json(PriceEstimate { price }))
}

// 본문은 Result로 받아 JSON 모양이 틀린 경우도 우리 에러 형식(400)으로 답한다
async fn post_preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<CreatePreviewRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<PreviewCreated>), ApiError> {
    let Json(request) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let seed = request.seed.unwrap_or_else(rand::random);
    let month = month_in_korea(OffsetDateTime::now_utc());
    let ip = headers
        .get(CLIENT_IP_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|ip| !ip.is_empty());
    let created = create_preview_for(&state, request.input, seed, month, ip).await?;
    // 새 사진화 작업이 생겼으니 워커를 깨운다. 실패해도 미리보기는 이미 저장됐고,
    // 워커가 묻는 간격대로 결국 찾아가므로 로그만 남긴다
    if !created.reused
        && let Some(waker) = &state.waker
        && let Err(e) = waker.publish().await
    {
        tracing::warn!(preview = %created.id, error = %e, "워커를 깨우지 못했다");
    }
    // 새로 만들었으면 201, 같은 꽃다발을 다시 썼으면 200
    let status = if created.reused {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((
        status,
        Json(PreviewCreated {
            guide_url: format!("/api/previews/{}/guide.png", created.id),
            id: created.id,
            seed,
            reused: created.reused,
            warnings: created.warnings,
        }),
    ))
}

// Path(id): 경로의 {id} 자리 값을 꺼낸다
async fn get_preview(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<PreviewView>, ApiError> {
    // created_at은 RFC 3339 문자열로 바로 만들어 읽는다(시각 타입·변환 기능을 따로 켜지 않는다).
    // 사진화 작업은 미리보기와 한 트랜잭션으로 만들어서 항상 있다. 그래도 LEFT JOIN으로 읽어,
    // 없으면 404가 아니라 "있어야 할 것이 없다"(500 + 로그)로 드러낸다
    let row: Option<(i64, SqlJson<BouquetInput>, String, Option<String>)> = sqlx::query_as(
        r#"SELECT p.seed, p.input,
                  to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'),
                  j.status
           FROM previews p LEFT JOIN photo_jobs j ON j.preview_id = p.id AND j.view = 'front'
           WHERE p.id = $1"#,
    )
    .bind(&id)
    .fetch_optional(&state.pool)
    .await?;
    let (seed, SqlJson(input), created_at, status) = row.ok_or(ApiError::NotFound)?;
    let status =
        status.ok_or_else(|| ApiError::Internal(format!("미리보기 {id}에 사진화 작업이 없다")))?;
    let url = (status == "done").then(|| format!("/api/previews/{id}/photo"));
    // 각도는 정면 다음이라 left, right 순(글자 순서와 같다)
    let angle_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT view, status FROM photo_jobs WHERE preview_id = $1 AND view <> 'front' ORDER BY view",
    )
    .bind(&id)
    .fetch_all(&state.pool)
    .await?;
    let views = angle_rows
        .into_iter()
        .map(|(view, status)| AnglePhotoView {
            url: (status == "done").then(|| format!("/api/previews/{id}/photo?view={view}")),
            view,
            status,
        })
        .collect();
    // 예상 가격은 저장하지 않고 지금 꽃값으로 계산한다(꽃값을 새로 고치면 옛 미리보기도 따라 바뀐다).
    // input이 아래 PreviewView로 옮겨지기(move) 전에 빌려서 계산한다
    let price = price_range(&input, &state.catalog.prices);
    Ok(Json(PreviewView {
        seed: u32::try_from(seed).expect("0 ~ 2^32-1 (CHECK)"),
        input,
        created_at,
        guide_url: format!("/api/previews/{id}/guide.png"),
        photo: PhotoView { status, url },
        views,
        price,
        id,
    }))
}

// ?download=1이면 저장용: 오른쪽 아래 "posy · AI 생성" 글자와 AI 메타데이터를 얹은 PNG (AI 기본법의 결과물 표시)
#[derive(Deserialize)]
struct DownloadQuery {
    download: Option<String>,
}

// ?view=left처럼 각도를 고른다. 없으면 정면
async fn get_photo(
    State(state): State<AppState>,
    Path(id): Path<String>,
    view: Result<Query<ViewQuery>, QueryRejection>,
    Query(download): Query<DownloadQuery>,
) -> Result<Response, ApiError> {
    let view = view_of(view)?;
    // done이 아니면 사진이 없다(CHECK) → 404. 웹은 상태가 done일 때만 이 주소를 쓴다
    let photo: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT photo FROM photo_jobs WHERE preview_id = $1 AND view = $2 AND status = 'done'",
    )
    .bind(&id)
    .bind(&view)
    .fetch_optional(&state.pool)
    .await?;
    let photo = photo.ok_or(ApiError::NotFound)?;
    // 올릴 때 PNG·JPEG인지 확인했으니 None은 DB를 손으로 고친 경우뿐이다
    let content_type = photo_type(&photo)
        .ok_or_else(|| ApiError::Internal(format!("미리보기 {id}의 사진 형식을 모른다")))?;
    let for_download = download.download.as_deref() == Some("1");
    if !for_download {
        return Ok(immutable_image(content_type, photo));
    }
    // 그림 합성은 CPU를 쓰는 일이라 밑그림처럼 별도 스레드에서 한다. 같은 사진이면 결과도 같아서 캐시해도 된다
    let labeled = tokio::task::spawn_blocking(move || {
        render::label::label_photo(&photo, render::label::AI_LABEL_PNG)
    })
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .map_err(|e| ApiError::Internal(format!("미리보기 {id}의 저장용 사진: {e}")))?;
    Ok(immutable_image("image/png", labeled))
}

// 한 번 만든 밑그림·사진은 바뀌지 않는다 → 1년 동안 다시 묻지 않아도 된다(immutable)
pub(crate) fn immutable_image(content_type: &'static str, bytes: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        bytes,
    )
        .into_response()
}

async fn get_guide(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let png: Option<Vec<u8>> = sqlx::query_scalar("SELECT guide_png FROM previews WHERE id = $1")
        .bind(&id)
        .fetch_optional(&state.pool)
        .await?;
    Ok(immutable_image("image/png", png.ok_or(ApiError::NotFound)?))
}

/// 제철 검사에 쓰는 이번 달(1~12). 사용자는 한국에 있으므로 한국 시간(UTC+9) 기준
pub(crate) fn month_in_korea(now: OffsetDateTime) -> u8 {
    let korea = UtcOffset::from_hms(9, 0, 0).expect("+9시간은 올바른 시차다");
    u8::from(now.to_offset(korea).month())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::jobs::{claim_job, complete_job, complete_left_job, fail_job};
    use crate::preview::{DAILY_PREVIEW_LIMIT, IP_PREVIEW_LIMIT};
    use crate::test_support::{job_count, preview_count, test_state};
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use bouquet_core::price::FlowerPrice;
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use std::time::Duration;
    use time::macros::datetime;
    use tower::ServiceExt;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn month_follows_korean_time() {
        // UTC 12월 31일 15:00 = 한국 1월 1일 0:00
        assert_eq!(month_in_korea(datetime!(2026-12-31 14:59 UTC)), 12);
        assert_eq!(month_in_korea(datetime!(2026-12-31 15:00 UTC)), 1);
        assert_eq!(month_in_korea(datetime!(2027-06-15 03:00 UTC)), 6);
    }

    // 꽃 줄을 일부러 정렬되지 않은 순서(white → red)로 보낸다
    fn ten_roses() -> Value {
        json!({
            "shape": "round", "size": "m", "wrapping": "kraft",
            "items": [
                { "flower": "rose", "color": "white", "stems": 4 },
                { "flower": "rose", "color": "red", "stems": 6 }
            ]
        })
    }

    // 라우터에 POST 하나를 넣고 (상태 코드, JSON 본문)을 받는다
    async fn post(state: &AppState, body: String) -> (StatusCode, Value) {
        post_at(state, "/api/previews", body).await
    }

    pub(crate) async fn post_at(state: &AppState, uri: &str, body: String) -> (StatusCode, Value) {
        let request = Request::post(uri)
            .header("content-type", "application/json")
            .body(Body::from(body))
            .unwrap();
        let response = router(state.clone()).oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn creates_a_preview_with_201_and_its_guide_url(pool: PgPool) {
        let state = test_state(pool).await;
        let (status, body) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;

        assert_eq!(status, StatusCode::CREATED);
        let id = body["id"].as_str().unwrap();
        assert_eq!(id.len(), 10);
        assert_eq!(body["seed"], 7);
        assert_eq!(body["reused"], false);
        assert_eq!(body["guide_url"], format!("/api/previews/{id}/guide.png"));
        assert!(body["warnings"].is_array());
    }

    // 가짜 메타데이터 서버(토큰)와 가짜 Pub/Sub을 한 서버에 띄우고, 발행이 `publish`로 답하게 한다.
    // expect(n): 서버가 사라질 때(drop) 발행이 정확히 n번 불렸는지 확인한다
    pub(crate) async fn fake_pubsub(publish: ResponseTemplate, expected: u64) -> MockServer {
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
            .and(path("/v1/projects/p/topics/posy-jobs:publish"))
            .respond_with(publish)
            .expect(expected)
            .mount(&server)
            .await;
        server
    }

    // test_state에 가짜 Pub/Sub을 가리키는 Waker를 붙인다.
    // `..test_state(...)`: 적은 필드(waker)만 바꾸고 나머지는 뒤의 값에서 가져온다(JS의 { ...base, waker })
    pub(crate) async fn state_with_waker(pool: PgPool, server: &MockServer) -> AppState {
        AppState {
            waker: Some(Arc::new(Waker::new(
                server.uri(),
                server.uri(),
                "projects/p/topics/posy-jobs",
                Duration::from_millis(200),
            ))),
            ..test_state(pool).await
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_preview_wakes_the_worker_once(pool: PgPool) {
        let server = fake_pubsub(
            ResponseTemplate::new(200).set_body_json(json!({ "messageIds": ["1"] })),
            1,
        )
        .await;
        let state = state_with_waker(pool, &server).await;
        let (status, _) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;

        assert_eq!(status, StatusCode::CREATED);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_reused_preview_does_not_wake_the_worker_again(pool: PgPool) {
        let server = fake_pubsub(
            ResponseTemplate::new(200).set_body_json(json!({ "messageIds": ["1"] })),
            1,
        )
        .await;
        let state = state_with_waker(pool, &server).await;
        let request = json!({ "input": ten_roses(), "seed": 7 }).to_string();
        post(&state, request.clone()).await;
        let (status, _) = post(&state, request).await;

        assert_eq!(status, StatusCode::OK);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_failed_wake_still_creates_the_preview(pool: PgPool) {
        let server = fake_pubsub(ResponseTemplate::new(500), 1).await;
        let state = state_with_waker(pool.clone(), &server).await;
        let (status, _) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(preview_count(&pool).await, 1);
        assert_eq!(job_count(&pool).await, 1);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_same_request_again_is_200_with_the_same_id(pool: PgPool) {
        let state = test_state(pool).await;
        let request = json!({ "input": ten_roses(), "seed": 7 }).to_string();
        let (_, first) = post(&state, request.clone()).await;
        let (status, second) = post(&state, request).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(second["id"], first["id"]);
        assert_eq!(second["reused"], true);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_server_picks_a_seed_when_none_is_given(pool: PgPool) {
        let state = test_state(pool).await;
        let (status, a) = post(&state, json!({ "input": ten_roses() }).to_string()).await;
        let (_, b) = post(&state, json!({ "input": ten_roses() }).to_string()).await;

        assert_eq!(status, StatusCode::CREATED);
        assert!(a["seed"].as_u64().unwrap() <= u64::from(u32::MAX));
        // 2^32가지 중 둘이 같을 확률은 무시할 만하다
        assert_ne!(a["id"], b["id"]);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_invalid_bouquet_is_422_with_errors_and_warnings(pool: PgPool) {
        let state = test_state(pool).await;
        let input = json!({
            "shape": "round", "size": "m", "wrapping": "kraft",
            "items": [
                { "flower": "rose", "color": "blue", "stems": 10 },
                { "flower": "rose", "color": "yellow", "stems": 1 }
            ]
        });
        let (status, body) = post(&state, json!({ "input": input, "seed": 1 }).to_string()).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body["errors"],
            json!([{ "kind": "unknown_color", "flower": "rose", "color": "blue" }])
        );
        // 노란 장미 조심 꽃말 (한국)
        assert!(
            body["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["kind"] == "caution_meaning" && w["culture"] == "kr")
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_malformed_request_is_400(pool: PgPool) {
        let state = test_state(pool).await;
        let cases = [
            ("{ not json".to_string(), "JSON 문법"),
            (json!({ "seed": 1 }).to_string(), "input 없음"),
            (
                json!({ "input": ten_roses(), "seed": -1 }).to_string(),
                "음수 seed",
            ),
            (
                json!({ "input": ten_roses(), "seed": 4_294_967_296u64 }).to_string(),
                "2^32 seed",
            ),
            (
                json!({ "input": ten_roses(), "sead": 1 }).to_string(),
                "모르는 필드",
            ),
            (
                json!({ "input": { "shape": "heart" } }).to_string(),
                "없는 모양",
            ),
        ];
        for (body, case) in cases {
            let (status, json) = post(&state, body).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{case}");
            assert_eq!(json["error"], "bad_request", "{case}");
            assert!(json["message"].is_string(), "{case}");
        }
    }

    // ---- GET /api/previews/{id}, guide.png ----

    pub(crate) async fn get(state: &AppState, uri: &str) -> axum::response::Response {
        let request = Request::get(uri).body(Body::empty()).unwrap();
        router(state.clone()).oneshot(request).await.unwrap()
    }

    pub(crate) async fn json_of(response: axum::response::Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_preview_shows_its_sorted_input_seed_and_guide(pool: PgPool) {
        let state = test_state(pool).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();

        let response = get(&state, &format!("/api/previews/{id}")).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_of(response).await;
        assert_eq!(body["id"], id);
        assert_eq!(body["seed"], 7);
        // 꽃 줄은 (꽃, 색) 순으로 정리된 채 저장돼 있다: red → white
        assert_eq!(body["input"]["items"][0]["color"], "red");
        assert_eq!(body["input"]["items"][1]["color"], "white");
        assert_eq!(body["input"]["shape"], "round");
        assert_eq!(body["guide_url"], format!("/api/previews/{id}/guide.png"));
        // 정면 사진이 끝나기 전에는 각도 사진이 없다
        assert_eq!(body["views"], json!([]));
        // 2026-12-01T07:21:05Z 모양
        let created_at = body["created_at"].as_str().unwrap();
        assert_eq!(created_at.len(), 20, "{created_at}");
        assert!(
            created_at.ends_with('Z') && created_at.as_bytes()[10] == b'T',
            "{created_at}"
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_guide_is_a_png_cached_for_good(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();

        let response = get(&state, &format!("/api/previews/{id}/guide.png")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "image/png");
        // 한 번 만든 밑그림은 바뀌지 않으므로 브라우저가 다시 묻지 않게 한다
        let cache = response.headers()["cache-control"]
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            cache.contains("immutable") && cache.contains("max-age=31536000"),
            "{cache}"
        );
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let stored: Vec<u8> = sqlx::query_scalar("SELECT guide_png FROM previews WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(bytes.as_ref(), stored.as_slice());
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_unknown_preview_is_404(pool: PgPool) {
        let state = test_state(pool).await;
        for uri in [
            "/api/previews/NoSuchId00",
            "/api/previews/NoSuchId00/guide.png",
        ] {
            let response = get(&state, uri).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(
                json_of(response).await,
                json!({ "error": "not_found" }),
                "{uri}"
            );
        }
    }

    // ---- 예상 가격 ----

    // 카탈로그의 꽃값만 바꾼 상태. 시드 꽃값을 새로 고쳐도 이 테스트들은 흔들리지 않는다
    fn with_prices(state: AppState, prices: Vec<FlowerPrice>) -> AppState {
        // state.catalog.clone()은 Arc 포인터만 복사해 같은 카탈로그를 가리킨다.
        // (*state.catalog).clone()은 * 로 안의 카탈로그를 꺼내 통째로 복사하므로 고쳐도 된다
        let mut catalog = (*state.catalog).clone();
        catalog.prices = prices;
        // ..state: 적지 않은 나머지 칸은 state의 값을 그대로 옮겨 온다
        AppState {
            catalog: Arc::new(catalog),
            ..state
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_preview_shows_its_estimated_price(pool: PgPool) {
        // 장미 한 단 10,000원/10송이 → 한 송이 1,000원. 장미 10송이(M):
        // 최저 5,000 + 10×(1,000×2 + 1,000) = 35,000 / 최고 10,000 + 10×(1,000×3 + 1,500) = 55,000
        let rose = FlowerPrice {
            flower: "rose".into(),
            won_per_bunch: 10_000,
            stems_per_bunch: 10,
        };
        let state = with_prices(test_state(pool).await, vec![rose]);
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();

        let body = json_of(get(&state, &format!("/api/previews/{id}")).await).await;
        assert_eq!(
            body["price"],
            json!({ "min_won": 35_000, "max_won": 55_000 })
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_preview_with_an_unpriced_flower_has_no_price(pool: PgPool) {
        // 꽃값이 없는 꽃(예: 나중에 숨긴 꽃)이 든 옛 미리보기는 가격을 지어내지 않고 null
        let state = with_prices(test_state(pool).await, vec![]);
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();

        let body = json_of(get(&state, &format!("/api/previews/{id}")).await).await;
        assert_eq!(body["price"], Value::Null);
    }

    // ---- 고르는 중인 꽃다발의 예상 가격 ----

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_estimate_uses_the_flower_prices_and_saves_nothing(pool: PgPool) {
        // 장미 한 단 10,000원/10송이, 장미 10송이(M) → 35,000~55,000 (미리보기 가격 테스트와 같은 계산)
        let rose = FlowerPrice {
            flower: "rose".into(),
            won_per_bunch: 10_000,
            stems_per_bunch: 10,
        };
        let state = with_prices(test_state(pool.clone()).await, vec![rose]);
        let (status, body) = post_at(
            &state,
            "/api/price",
            json!({ "input": ten_roses() }).to_string(),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({ "price": { "min_won": 35_000, "max_won": 55_000 } })
        );
        // 고르는 동안 여러 번 부르므로 미리보기를 만들거나 저장하지 않는다
        assert_eq!(preview_count(&pool).await, 0);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_estimate_with_an_unpriced_flower_is_null(pool: PgPool) {
        let state = with_prices(test_state(pool).await, vec![]);
        let (status, body) = post_at(
            &state,
            "/api/price",
            json!({ "input": ten_roses() }).to_string(),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "price": null }));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_invalid_estimate_is_422(pool: PgPool) {
        // 미리보기 만들기와 같은 검사. 송이 수 한도도 여기서 막혀 계산이 넘치지 않는다
        let state = test_state(pool).await;
        let input = json!({
            "shape": "round", "size": "m", "wrapping": "kraft",
            "items": [{ "flower": "rose", "color": "blue", "stems": 10 }]
        });
        let (status, body) =
            post_at(&state, "/api/price", json!({ "input": input }).to_string()).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body["errors"],
            json!([{ "kind": "unknown_color", "flower": "rose", "color": "blue" }])
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_malformed_estimate_is_400(pool: PgPool) {
        let state = test_state(pool).await;
        let cases = [
            ("{ not json".to_string(), "JSON 문법"),
            (json!({}).to_string(), "input 없음"),
            (
                json!({ "input": ten_roses(), "seed": 1 }).to_string(),
                "모르는 칸(seed)",
            ),
        ];
        for (body, why) in cases {
            let (status, _) = post_at(&state, "/api/price", body).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{why}");
        }
    }

    // ---- 사진화 상태, 사진 ----

    const PHOTO: &[u8] = &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 7, 7, 7];

    async fn photo_of(state: &AppState, id: &str) -> Value {
        json_of(get(state, &format!("/api/previews/{id}")).await).await["photo"].clone()
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_preview_shows_how_its_photo_is_going(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();

        assert_eq!(
            photo_of(&state, id).await,
            json!({ "status": "queued", "url": null })
        );
        claim_job(&pool, false).await.unwrap().unwrap();
        assert_eq!(
            photo_of(&state, id).await,
            json!({ "status": "running", "url": null })
        );
        complete_job(&pool, id, "front", PHOTO, "qwen/1", 77)
            .await
            .unwrap();
        assert_eq!(
            photo_of(&state, id).await,
            json!({ "status": "done", "url": format!("/api/previews/{id}/photo") })
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_photo_that_kept_failing_shows_failed(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();
        for _ in 0..crate::jobs::MAX_ATTEMPTS {
            claim_job(&pool, false).await.unwrap().unwrap();
            fail_job(&pool, id, "front", "송이 수가 틀렸다")
                .await
                .unwrap();
        }
        assert_eq!(
            photo_of(&state, id).await,
            json!({ "status": "failed", "url": null })
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_photo_is_served_only_once_it_is_done(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();
        let uri = format!("/api/previews/{id}/photo");

        let waiting = get(&state, &uri).await;
        assert_eq!(waiting.status(), StatusCode::NOT_FOUND);
        assert_eq!(json_of(waiting).await, json!({ "error": "not_found" }));

        claim_job(&pool, false).await.unwrap().unwrap();
        complete_job(&pool, id, "front", PHOTO, "qwen/1", 77)
            .await
            .unwrap();
        let response = get(&state, &uri).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "image/png");
        // 한 번 끝난 사진도 바뀌지 않는다
        let cache = response.headers()["cache-control"]
            .to_str()
            .unwrap()
            .to_string();
        assert!(cache.contains("immutable"), "{cache}");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), PHOTO);

        assert_eq!(
            get(&state, "/api/previews/NoSuchId00/photo").await.status(),
            StatusCode::NOT_FOUND
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_jpeg_photo_is_served_as_jpeg(pool: PgPool) {
        // 워커는 JPEG로 올린다. 주소에 확장자가 없으니 형식은 Content-Type으로만 알린다
        const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 7, 7, 7];
        let state = test_state(pool.clone()).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();
        claim_job(&pool, false).await.unwrap().unwrap();
        complete_job(&pool, id, "front", JPEG, "qwen/1", 77)
            .await
            .unwrap();

        let response = get(&state, &format!("/api/previews/{id}/photo")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "image/jpeg");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), JPEG);
    }

    // ---- 저장용 사진 (?download=1, Phase 19) ----

    // 실제로 읽을 수 있는 40×30 JPEG (render 테스트와 같은 파일)
    const REAL_JPEG: &[u8] = include_bytes!("../../render/tests/fixtures/photo-40x30.jpg");

    async fn preview_with_front_photo(state: &AppState, pool: &PgPool, photo: &[u8]) -> String {
        let (_, created) = post(
            state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap().to_string();
        claim_job(pool, false).await.unwrap().unwrap();
        complete_job(pool, &id, "front", photo, "qwen/1", 77)
            .await
            .unwrap();
        id
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_download_photo_is_a_labeled_png_that_says_ai(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview_with_front_photo(&state, &pool, REAL_JPEG).await;

        let response = get(&state, &format!("/api/previews/{id}/photo?download=1")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "image/png");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        // 크기는 원래 사진 그대로, 안에 "AI로 만든 이미지" 표시가 있다
        assert_eq!(render::label::image_size(&bytes), Some((40, 30)));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("trainedAlgorithmicMedia"));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn without_download_the_original_photo_is_served(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview_with_front_photo(&state, &pool, REAL_JPEG).await;

        let response = get(&state, &format!("/api/previews/{id}/photo")).await;
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), REAL_JPEG);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_angle_photo_can_be_downloaded_too(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview_with_front_photo(&state, &pool, REAL_JPEG).await;
        finish_angle(&pool, &id, REAL_JPEG).await;

        let response = get(
            &state,
            &format!("/api/previews/{id}/photo?view=left&download=1"),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "image/png");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn downloading_a_photo_that_is_not_there_is_404(pool: PgPool) {
        let state = test_state(pool).await;
        let response = get(&state, "/api/previews/NoSuchId00/photo?download=1").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    // ---- GET /api/health ----

    // 배포 뒤 확인(smoke test)과 컨테이너 검사가 부른다. DB를 건드리지 않아
    // 무료 DB(Neon)를 깨우지 않는다
    #[sqlx::test(migrations = "../db/migrations")]
    async fn health_answers_ok(pool: PgPool) {
        let state = test_state(pool).await;
        let response = get(&state, "/api/health").await;

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), b"ok");
    }

    // ---- 하루 새 미리보기 한도 ----

    // 미리보기 n개를 hours_ago시간 전에 만든 것처럼 바로 넣는다(그리기 없이)
    async fn insert_previews(pool: &PgPool, n: i64, hours_ago: i32) {
        sqlx::query(
            "INSERT INTO previews (id, input, seed, engine_version, scene, guide_png, created_at)
             SELECT 'x' || lpad(i::text, 9, '0'), '{}', i, 'test', '{}', '\\x00',
                    now() - make_interval(hours => $2)
             FROM generate_series(1, $1) AS i",
        )
        .bind(n)
        .bind(hours_ago)
        .execute(pool)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_preview_is_made_just_under_the_daily_limit(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        insert_previews(&pool, DAILY_PREVIEW_LIMIT - 1, 1).await;

        let (status, _) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_preview_over_the_daily_limit_is_429(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        insert_previews(&pool, DAILY_PREVIEW_LIMIT, 1).await;

        let (status, body) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body["error"], "daily_limit");
        // 그리지도, 사진화 작업을 만들지도 않았다
        assert_eq!(crate::test_support::job_count(&pool).await, 0);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn reusing_a_bouquet_is_allowed_over_the_daily_limit(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let request = json!({ "input": ten_roses(), "seed": 7 }).to_string();
        let (_, first) = post(&state, request.clone()).await;
        insert_previews(&pool, DAILY_PREVIEW_LIMIT, 1).await;

        // 이미 있는 꽃다발은 새로 그리지 않으니(사진화도 없다) 한도와 상관없다
        let (status, second) = post(&state, request).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(second["id"], first["id"]);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn previews_older_than_a_day_do_not_count(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        insert_previews(&pool, DAILY_PREVIEW_LIMIT, 25).await;

        let (status, _) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    // ---- IP당 한도 ----

    const IP_A: &str = "203.0.113.7";
    const IP_B: &str = "198.51.100.9";

    // ip의 요청 기록 n줄을 hours_ago시간 전으로 넣는다
    async fn insert_requests(pool: &PgPool, ip: &str, n: i64, hours_ago: i32) {
        sqlx::query(
            "INSERT INTO preview_requests (ip, created_at)
             SELECT $1, now() - make_interval(hours => $3) FROM generate_series(1, $2)",
        )
        .bind(ip)
        .bind(n)
        .bind(hours_ago)
        .execute(pool)
        .await
        .unwrap();
    }

    // ip의 요청 기록 수(전체 기간)
    async fn request_count(pool: &PgPool, ip: &str) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM preview_requests WHERE ip = $1")
            .bind(ip)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    // post와 같고, ip가 있으면 x-posy-client-ip 헤더를 붙인다
    async fn post_from(state: &AppState, body: String, ip: Option<&str>) -> (StatusCode, Value) {
        let mut request = Request::post("/api/previews").header("content-type", "application/json");
        if let Some(ip) = ip {
            request = request.header(CLIENT_IP_HEADER, ip);
        }
        let response = router(state.clone())
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    fn roses_request() -> String {
        json!({ "input": ten_roses(), "seed": 7 }).to_string()
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_preview_records_its_ip(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (status, _) = post_from(&state, roses_request(), Some(IP_A)).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(request_count(&pool, IP_A).await, 1);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_preview_is_made_just_under_the_ip_limit(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        insert_requests(&pool, IP_A, IP_PREVIEW_LIMIT - 1, 1).await;
        let (status, _) = post_from(&state, roses_request(), Some(IP_A)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_preview_over_the_ip_limit_is_429(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        insert_requests(&pool, IP_A, IP_PREVIEW_LIMIT, 1).await;
        let (status, body) = post_from(&state, roses_request(), Some(IP_A)).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body["error"], "ip_limit");
        // 그리지도, 작업을 만들지도, 기록을 늘리지도 않았다
        assert_eq!(job_count(&pool).await, 0);
        assert_eq!(request_count(&pool, IP_A).await, IP_PREVIEW_LIMIT);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn another_ip_is_not_limited(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        insert_requests(&pool, IP_A, IP_PREVIEW_LIMIT, 1).await;
        let (status, _) = post_from(&state, roses_request(), Some(IP_B)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn requests_older_than_a_day_do_not_count_and_are_deleted(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        insert_requests(&pool, IP_A, IP_PREVIEW_LIMIT, 25).await;
        let (status, _) = post_from(&state, roses_request(), Some(IP_A)).await;
        assert_eq!(status, StatusCode::CREATED);
        // 24시간 지난 IP는 남기지 않는다. 방금 것 하나만 남는다
        assert_eq!(request_count(&pool, IP_A).await, 1);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn reusing_a_bouquet_is_allowed_over_the_ip_limit(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, first) = post_from(&state, roses_request(), Some(IP_A)).await;
        insert_requests(&pool, IP_A, IP_PREVIEW_LIMIT, 1).await;
        let (status, second) = post_from(&state, roses_request(), Some(IP_A)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(second["id"], first["id"]);
        // 다시 쓴 것은 세지 않는다
        assert_eq!(request_count(&pool, IP_A).await, IP_PREVIEW_LIMIT + 1);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn without_an_ip_header_there_is_no_ip_limit(pool: PgPool) {
        // 로컬 개발: 웹 proxy가 없으니 IP 헤더도 없다
        let state = test_state(pool.clone()).await;
        insert_requests(&pool, IP_A, IP_PREVIEW_LIMIT, 1).await;
        let (status, _) = post_from(&state, roses_request(), None).await;
        assert_eq!(status, StatusCode::CREATED);
        let total: i64 = sqlx::query_scalar("SELECT count(*) FROM preview_requests")
            .fetch_one(&pool)
            .await
            .unwrap();
        // 새로 기록하지 않았다
        assert_eq!(total, IP_PREVIEW_LIMIT);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn angle_jobs_do_not_change_the_front_photo(pool: PgPool) {
        // 미리보기의 photo는 계속 정면 사진이다(각도는 따로 보여 준다)
        let state = test_state(pool.clone()).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();
        claim_job(&pool, true).await.unwrap().unwrap();
        complete_job(&pool, id, "front", PHOTO, "qwen/1", 77)
            .await
            .unwrap();

        let preview = get(&state, &format!("/api/previews/{id}")).await;
        assert_eq!(preview.status(), StatusCode::OK);
        assert_eq!(json_of(preview).await["photo"]["status"], "done");
        let photo = get(&state, &format!("/api/previews/{id}/photo")).await;
        assert_eq!(photo.status(), StatusCode::OK);
        let bytes = to_bytes(photo.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), PHOTO);
    }

    // ---- 각도 사진 (Phase 11) ----

    const ANGLE: &[u8] = &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 9, 9, 9];

    // 각도 작업을 하나 가져가 끝낸다(새 워커처럼)
    async fn finish_angle(pool: &PgPool, id: &str, bytes: &[u8]) {
        let job = claim_job(pool, true).await.unwrap().unwrap();
        // 새 흐름에서 각도 작업은 왼쪽뿐이고, 오른쪽은 뒤집은 사진(여기서는 같은 바이트)으로 함께 생긴다
        assert_eq!(job.view, "left");
        complete_left_job(pool, id, bytes, bytes, "qwen/angle-1", 78)
            .await
            .unwrap();
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_preview_lists_its_angle_photos(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();
        let uri = format!("/api/previews/{id}");

        // 정면이 끝나기 전에는 각도가 없다
        assert_eq!(json_of(get(&state, &uri).await).await["views"], json!([]));

        claim_job(&pool, false).await.unwrap().unwrap();
        complete_job(&pool, id, "front", PHOTO, "qwen/1", 77)
            .await
            .unwrap();
        finish_angle(&pool, id, ANGLE).await; // left
        assert_eq!(
            json_of(get(&state, &uri).await).await["views"],
            json!([
                { "view": "left", "status": "done", "url": format!("/api/previews/{id}/photo?view=left") },
                { "view": "right", "status": "done", "url": format!("/api/previews/{id}/photo?view=right") },
            ])
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_angle_photo_is_served_once_it_is_done(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, created) = post(
            &state,
            json!({ "input": ten_roses(), "seed": 7 }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();
        let left = format!("/api/previews/{id}/photo?view=left");
        claim_job(&pool, false).await.unwrap().unwrap();
        complete_job(&pool, id, "front", PHOTO, "qwen/1", 77)
            .await
            .unwrap();
        assert_eq!(get(&state, &left).await.status(), StatusCode::NOT_FOUND);

        finish_angle(&pool, id, ANGLE).await;
        let response = get(&state, &left).await;
        assert_eq!(response.status(), StatusCode::OK);
        let cache = response.headers()["cache-control"]
            .to_str()
            .unwrap()
            .to_string();
        assert!(cache.contains("immutable"), "{cache}");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), ANGLE);
        // 오른쪽은 왼쪽과 함께 생긴 뒤집은 사진
        let right = get(&state, &format!("/api/previews/{id}/photo?view=right")).await;
        assert_eq!(right.status(), StatusCode::OK);
        let bytes = to_bytes(right.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), ANGLE);
        // 각도 없이 부르면 여전히 정면
        let front = get(&state, &format!("/api/previews/{id}/photo")).await;
        let bytes = to_bytes(front.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), PHOTO);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_unknown_photo_view_is_400(pool: PgPool) {
        let state = test_state(pool).await;
        let response = get(&state, "/api/previews/Ab3dE6gH9k/photo?view=top").await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}

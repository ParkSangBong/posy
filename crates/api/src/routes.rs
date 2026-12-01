//! HTTP 경로와 핸들러. 요청을 받아 카탈로그·미리보기 함수를 부르고 JSON으로 답한다.

use std::sync::Arc;

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use bouquet_core::catalog::Catalog;
use bouquet_core::input::BouquetInput;
use bouquet_core::validate::Warning;
use render::assets::AssetLibrary;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::{OffsetDateTime, UtcOffset};

use crate::catalog::CatalogView;
use crate::error::ApiError;
use crate::preview::create_preview;

/// 모든 요청이 함께 쓰는 상태. 서버가 켜질 때 한 번 만든다.
// Arc: 여러 스레드가 같은 값을 함께 읽게 하는 "참조 개수를 세는" 포인터.
// 요청마다 AppState를 복제(clone)해도 카탈로그 자체는 복사되지 않고 개수만 1 늘어난다
// PgPool은 안에서 이미 Arc로 공유하는 연결 묶음이라 그대로 복제해도 된다
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// 검사·레이아웃용
    pub catalog: Arc<Catalog>,
    /// 웹 화면용 (포장지 색 hex도 여기서 찾는다)
    pub catalog_view: Arc<CatalogView>,
    /// 꽃 재료 이미지 (약 36MB). 서버가 켜질 때 한 번 읽는다
    pub library: Arc<AssetLibrary>,
}

/// API 경로 전체
pub fn router(state: AppState) -> Router {
    Router::new()
        // get(...): 이 경로의 GET만 받는다. 다른 메서드는 axum이 405로 답한다
        .route("/api/catalog", get(get_catalog))
        .route("/api/previews", post(post_preview))
        // with_state: 핸들러들이 State(...) 추출기로 이 값을 꺼내 쓴다
        .with_state(state)
}

/// `POST /api/previews` 요청 본문
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatePreviewRequest {
    pub input: BouquetInput,
    /// 없으면 서버가 뽑는다. "다른 배치 보기"는 새 seed로 다시 요청한다
    pub seed: Option<u32>,
}

/// `POST /api/previews` 응답
#[derive(Debug, Serialize)]
pub struct PreviewCreated {
    pub id: String,
    pub seed: u32,
    pub reused: bool,
    pub warnings: Vec<Warning>,
    pub guide_url: String,
}

// 핸들러: 인자 자리에 "요청에서 무엇을 꺼낼지"(추출기)를 적으면 axum이 채워 준다.
// Json(...)으로 돌려주면 JSON 본문 + Content-Type: application/json 응답이 된다
async fn get_catalog(State(state): State<AppState>) -> Json<Arc<CatalogView>> {
    Json(state.catalog_view)
}

// 본문은 Result로 받아 JSON 모양이 틀린 경우도 우리 에러 형식(400)으로 답한다
async fn post_preview(
    State(state): State<AppState>,
    body: Result<Json<CreatePreviewRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<PreviewCreated>), ApiError> {
    let Json(request) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let seed = request.seed.unwrap_or_else(rand::random);
    let month = month_in_korea(OffsetDateTime::now_utc());
    let created = create_preview(&state, request.input, seed, month).await?;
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

/// 제철 검사에 쓰는 이번 달(1~12). 사용자는 한국에 있으므로 한국 시간(UTC+9) 기준
fn month_in_korea(now: OffsetDateTime) -> u8 {
    let korea = UtcOffset::from_hms(9, 0, 0).expect("+9시간은 올바른 시차다");
    u8::from(now.to_offset(korea).month())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::test_state;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use time::macros::datetime;
    use tower::ServiceExt;

    #[test]
    fn month_follows_korean_time() {
        // UTC 12월 31일 15:00 = 한국 1월 1일 0:00
        assert_eq!(month_in_korea(datetime!(2026-12-31 14:59 UTC)), 12);
        assert_eq!(month_in_korea(datetime!(2026-12-31 15:00 UTC)), 1);
        assert_eq!(month_in_korea(datetime!(2027-06-15 03:00 UTC)), 6);
    }

    fn ten_roses() -> Value {
        json!({
            "shape": "round", "size": "m", "wrapping": "kraft",
            "items": [
                { "flower": "rose", "color": "red", "stems": 6 },
                { "flower": "rose", "color": "white", "stems": 4 }
            ]
        })
    }

    // 라우터에 POST 하나를 넣고 (상태 코드, JSON 본문)을 받는다
    async fn post(state: &AppState, body: String) -> (StatusCode, Value) {
        let request = Request::post("/api/previews")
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
}

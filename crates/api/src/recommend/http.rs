//! 한 문장 추천의 공개 경로(Phase 32). 웹이 요청을 보내고(POST), 답이 나올 때까지 물어 간다(GET).
//! 답은 데스크톱 워커가 만들어 워커 경로로 올린다.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use bouquet_core::input::BouquetInput;
use bouquet_core::price::{PriceRange, price_range};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as SqlJson;
use ts_rs::TS;

use crate::error::ApiError;
use crate::guard::CLIENT_IP_HEADER;
use crate::recommend::queue::create_recommend_job;
use crate::routes::AppState;

/// `POST /api/recommend` 요청 본문
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateRecommendRequest {
    /// 사용자가 쓴 한 문장 (200자까지)
    pub request: String,
}

/// `POST /api/recommend` 응답
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RecommendCreated {
    pub id: String,
}

/// `GET /api/recommend/{id}` 응답. 웹은 queued·running이면 조금 뒤 다시 묻는다
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RecommendView {
    pub id: String,
    #[ts(type = r#""queued" | "running" | "done" | "failed""#)]
    pub status: String,
    /// done일 때만
    pub recommendation: Option<RecommendationView>,
}

/// 추천 답: 고르는 화면을 채울 입력과 고른 이유, 지금 꽃값으로 계산한 예상 가격
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RecommendationView {
    pub input: BouquetInput,
    pub reason: String,
    /// 꽃값이 없는 꽃이 있으면 null
    pub price: Option<PriceRange>,
}

pub async fn post_recommend(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<CreateRecommendRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<RecommendCreated>), ApiError> {
    let Json(body) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let ip = headers
        .get(CLIENT_IP_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|ip| !ip.is_empty());
    let id = create_recommend_job(&state.pool, &body.request, ip).await?;
    // 사진 작업과 같은 Pub/Sub 신호로 워커를 깨운다. 실패해도 워커가 묻는 간격대로 찾아간다
    if let Some(waker) = &state.waker
        && let Err(e) = waker.publish().await
    {
        tracing::warn!(recommend = %id, error = %e, "워커를 깨우지 못했다");
    }
    Ok((StatusCode::CREATED, Json(RecommendCreated { id })))
}

pub async fn get_recommend(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<RecommendView>, ApiError> {
    let row: Option<(String, Option<SqlJson<StoredAnswer>>)> =
        sqlx::query_as("SELECT status, answer FROM recommend_jobs WHERE id = $1")
            .bind(&id)
            .fetch_optional(&state.pool)
            .await?;
    let (status, answer) = row.ok_or(ApiError::NotFound)?;
    let recommendation = answer.map(|SqlJson(answer)| RecommendationView {
        price: price_range(&answer.input, &state.catalog.prices),
        input: answer.input,
        reason: answer.reason,
    });
    Ok(Json(RecommendView {
        id,
        status,
        recommendation,
    }))
}

// answer 칸에 저장한 모양 ({"input": …, "reason": …}, queue::complete_recommend_job)
#[derive(Deserialize)]
struct StoredAnswer {
    input: BouquetInput,
    reason: String,
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::json;
    use sqlx::PgPool;
    use tower::ServiceExt;
    use wiremock::ResponseTemplate;

    use crate::guard::CLIENT_IP_HEADER;
    use crate::recommend::queue::tests::roses;
    use crate::recommend::queue::{
        IP_RECOMMEND_LIMIT, claim_recommend_job, complete_recommend_job,
    };
    use crate::routes::tests::{fake_pubsub, get, json_of, post_at, state_with_waker};
    use crate::routes::{AppState, router};
    use crate::test_support::test_state;

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_request_becomes_a_job_with_201(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (status, body) = post_at(
            &state,
            "/api/recommend",
            json!({ "request": "엄마 생신, 3만 원" }).to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let id = body["id"].as_str().unwrap();
        let queued: String = sqlx::query_scalar("SELECT status FROM recommend_jobs WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(queued, "queued");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_empty_long_or_malformed_request_is_400(pool: PgPool) {
        let state = test_state(pool).await;
        for body in [
            json!({ "request": "  " }).to_string(),
            json!({ "request": "꽃".repeat(201) }).to_string(),
            json!({ "text": "장미" }).to_string(), // 모르는 칸
            "not json".to_string(),
        ] {
            let (status, _) = post_at(&state, "/api/recommend", body.clone()).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn one_ip_over_its_daily_limit_is_429(pool: PgPool) {
        let state = test_state(pool).await;
        let send = |state: AppState| async move {
            let request = Request::post("/api/recommend")
                .header("content-type", "application/json")
                .header(CLIENT_IP_HEADER, "1.2.3.4")
                .body(Body::from(json!({ "request": "장미" }).to_string()))
                .unwrap();
            router(state).oneshot(request).await.unwrap()
        };
        for _ in 0..IP_RECOMMEND_LIMIT {
            assert_eq!(send(state.clone()).await.status(), StatusCode::CREATED);
        }
        let response = send(state.clone()).await;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(json_of(response).await["error"], "ip_limit");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_request_wakes_the_worker_once(pool: PgPool) {
        let server = fake_pubsub(
            ResponseTemplate::new(200).set_body_json(json!({ "messageIds": ["1"] })),
            1,
        )
        .await;
        let state = state_with_waker(pool, &server).await;
        let (status, _) = post_at(
            &state,
            "/api/recommend",
            json!({ "request": "장미" }).to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_waiting_job_has_no_recommendation_yet(pool: PgPool) {
        let state = test_state(pool).await;
        let (_, created) = post_at(
            &state,
            "/api/recommend",
            json!({ "request": "장미" }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();

        let response = get(&state, &format!("/api/recommend/{id}")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            json_of(response).await,
            json!({ "id": id, "status": "queued", "recommendation": null })
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_done_job_shows_its_bouquet_reason_and_price(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, created) = post_at(
            &state,
            "/api/recommend",
            json!({ "request": "고백할 때 장미" }).to_string(),
        )
        .await;
        let id = created["id"].as_str().unwrap();
        claim_recommend_job(&pool).await.unwrap();
        // 빨간 장미 5송이, round s kraft (score::tests 등과 같은 꼴)
        complete_recommend_job(&pool, id, &roses(), 1, "m", 1)
            .await
            .unwrap();

        let body = json_of(get(&state, &format!("/api/recommend/{id}")).await).await;
        assert_eq!(body["status"], "done");
        let rec = &body["recommendation"];
        assert_eq!(rec["input"]["items"][0]["flower"], "rose");
        assert_eq!(rec["reason"], "고백에는 빨간 장미");
        // 가격은 저장하지 않고 지금 꽃값으로 계산한다(시드에 장미 값이 있다)
        assert!(rec["price"]["min_won"].as_u64().unwrap() > 0);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_unknown_recommend_job_is_404(pool: PgPool) {
        let state = test_state(pool).await;
        assert_eq!(
            get(&state, "/api/recommend/nope").await.status(),
            StatusCode::NOT_FOUND
        );
    }
}

//! 한 문장 추천의 공개 경로(Phase 32). 웹이 요청을 보내고(POST), 답이 나올 때까지 물어 간다(GET).
//! 답은 데스크톱 워커가 만들어 워커 경로로 올린다.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use bouquet_core::catalog::Catalog;
use bouquet_core::input::BouquetInput;
use bouquet_core::price::{PriceRange, price_range};
use bouquet_core::validate::validate;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as SqlJson;
use time::OffsetDateTime;
use ts_rs::TS;

use crate::error::ApiError;
use crate::guard::CLIENT_IP_HEADER;
use crate::jobs::AfterFailure;
use crate::recommend::budget_from_request;
use crate::recommend::offer::catalogs_for;
use crate::recommend::parse::Recommendation;
use crate::recommend::prompt::system_prompt;
use crate::recommend::queue::{
    claim_recommend_job, complete_recommend_job, create_recommend_job, fail_recommend_job,
};
use crate::recommend::reason::honest_reason;
use crate::routes::{AppState, month_in_korea};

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

// ---- 워커 경로 (워커 토큰 검사는 worker_router가 건다) ----

/// 워커에게 내주는 추천 작업. 워커는 카탈로그 화면 데이터가 없어서 프롬프트를 API가 만들어 준다
#[derive(Debug, Serialize)]
pub struct RecommendJob {
    pub id: String,
    pub request: String,
    pub attempt: i16,
    /// 시스템 프롬프트 (평가 명령과 같은 함수로 만든다)
    pub system: String,
    /// 문장에서 꺼낸 예산. 없으면 null (고쳐 묻기가 예산 초과를 볼지 정한다)
    pub budget: Option<u32>,
    /// 한국 시간 이번 달 (제철 검사)
    pub month: u8,
    /// 고칠 점 찾기용 카탈로그. 지시문에 적은 꽃과 같다
    pub catalog: Catalog,
}

// 작업이 있으면 200 + 작업, 없으면 204
pub async fn claim_recommend(State(state): State<AppState>) -> Result<Response, ApiError> {
    let Some(job) = claim_recommend_job(&state.pool).await? else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let (view, catalog) = catalogs_for(&job.request, &state.catalog_view, &state.catalog);
    let month = month_in_korea(OffsetDateTime::now_utc());
    Ok(Json(RecommendJob {
        budget: budget_from_request(&job.request),
        id: job.id,
        request: job.request,
        attempt: job.attempt,
        system: system_prompt(&view, &catalog.prices, month),
        month,
        catalog,
    })
    .into_response())
}

/// 워커가 올리는 추천 답
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompleteRecommend {
    pub input: BouquetInput,
    pub reason: String,
    pub answer_no: u8,
    pub model: String,
    pub duration_ms: u64,
}

// 워커가 올린 답도 다시 검사한다(워커를 믿지 않는다). 걸리면 422이고 작업은 running 그대로
pub async fn complete_recommend(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Result<Json<CompleteRecommend>, JsonRejection>,
) -> Result<Json<Value>, ApiError> {
    let Json(answer) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    if answer.model.trim().is_empty() {
        return Err(ApiError::BadRequest("모델 이름이 비어 있다".into()));
    }
    let month = month_in_korea(OffsetDateTime::now_utc());
    let report = validate(&answer.input, &state.catalog, month);
    if !report.errors.is_empty() {
        return Err(ApiError::Invalid(report));
    }
    let rec = Recommendation {
        reason: honest_reason(&answer.reason, &answer.input, &state.catalog_view),
        input: answer.input,
    };
    let done = complete_recommend_job(
        &state.pool,
        &id,
        &rec,
        answer.answer_no,
        &answer.model,
        answer.duration_ms,
    )
    .await?;
    if done {
        Ok(Json(json!({ "status": "done" })))
    } else {
        Err(ApiError::Conflict("running인 작업이 아니다".into()))
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FailRecommend {
    pub error: String,
}

pub async fn fail_recommend(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Result<Json<FailRecommend>, JsonRejection>,
) -> Result<Json<Value>, ApiError> {
    let Json(request) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    if request.error.trim().is_empty() {
        return Err(ApiError::BadRequest("실패 이유가 비어 있다".into()));
    }
    let status = match fail_recommend_job(&state.pool, &id, &request.error).await? {
        Some(AfterFailure::Queued) => "queued",
        Some(AfterFailure::Failed) => "failed",
        None => return Err(ApiError::Conflict("running인 작업이 아니다".into())),
    };
    Ok(Json(json!({ "status": status })))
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
    use bouquet_core::catalog::Catalog;
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use tower::ServiceExt;
    use wiremock::ResponseTemplate;

    use crate::guard::CLIENT_IP_HEADER;
    use crate::recommend::offer::catalogs_for;
    use crate::recommend::queue::tests::roses;
    use crate::recommend::queue::{
        IP_RECOMMEND_LIMIT, claim_recommend_job, complete_recommend_job,
    };
    use crate::routes::tests::{fake_pubsub, get, json_of, post_at, state_with_waker};
    use crate::routes::{AppState, router};
    use crate::test_support::{WORKER_TOKEN, test_state};
    use crate::worker::tests::worker_post;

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

    async fn new_request(state: &AppState, text: &str) -> String {
        let (_, body) = post_at(
            state,
            "/api/recommend",
            json!({ "request": text }).to_string(),
        )
        .await;
        body["id"].as_str().unwrap().to_string()
    }

    async fn worker_json(state: &AppState, uri: &str, body: Value) -> (StatusCode, Value) {
        worker_post(
            state,
            uri,
            Some(WORKER_TOKEN),
            &[("content-type", "application/json")],
            body.to_string().into_bytes(),
        )
        .await
    }

    fn red_roses(stems: u16) -> Value {
        json!({
            "input": { "shape": "round", "size": "s", "wrapping": "kraft",
                       "items": [{ "flower": "rose", "color": "red", "stems": stems }] },
            "reason": "고백에는 빨간 장미", "answer_no": 1, "model": "qwen3-vl:8b-instruct", "duration_ms": 4200
        })
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn every_recommend_worker_route_needs_the_token(pool: PgPool) {
        let state = test_state(pool).await;
        for uri in [
            "/api/worker/recommend/claim",
            "/api/worker/recommend/Ab3dE6gH9k/complete",
            "/api/worker/recommend/Ab3dE6gH9k/fail",
        ] {
            let (status, _) = worker_post(&state, uri, None, &[], vec![]).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
            let (status, _) = worker_post(&state, uri, Some("wrong"), &[], vec![]).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn claim_gives_the_request_with_its_prompt_budget_and_catalog(pool: PgPool) {
        let state = test_state(pool).await;
        let (status, body) = worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        let text = "엄마 생신, 3만 원 안쪽";
        let id = new_request(&state, text).await;
        let (status, job) = worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(job["id"], id);
        assert_eq!(job["request"], text);
        assert_eq!(job["attempt"], 1);
        assert_eq!(job["budget"], 30_000);
        assert!((1..=12).contains(&job["month"].as_u64().unwrap()));
        // 프롬프트는 평가 명령과 같은 함수로 만든다(꽃 목록과 가격 줄이 있다)
        let system = job["system"].as_str().unwrap();
        assert!(system.contains("- rose:") && system.contains("Approximate florist prices"));
        assert!(system.contains(&format!("This month is {}.", job["month"])));
        // 카탈로그는 워커가 그대로 core Catalog로 읽을 수 있다
        let catalog: Catalog = serde_json::from_value(job["catalog"].clone()).unwrap();
        let (_, offered) = catalogs_for(text, &state.catalog_view, &state.catalog);
        assert_eq!(catalog, offered);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn claim_offers_white_carnations_only_for_a_memorial(pool: PgPool) {
        let state = test_state(pool).await;
        for (text, offered) in [("엄마 생신", false), ("엄마 제사에 올릴 꽃", true)] {
            new_request(&state, text).await;
            let (_, job) = worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;
            assert_eq!(job["request"], text);
            // 지시문과 검사용 카탈로그에서 함께 빠져야 한다
            let system = job["system"].as_str().unwrap();
            let line = system.lines().find(|l| l.starts_with("- carnation |"));
            assert_eq!(
                line.unwrap().contains("white="),
                offered,
                "{text}: {line:?}"
            );
            let catalog: Catalog = serde_json::from_value(job["catalog"].clone()).unwrap();
            let carnation = catalog.flowers.iter().find(|f| f.slug == "carnation");
            let white = carnation.unwrap().colors.iter().any(|c| c.slug == "white");
            assert_eq!(white, offered, "{text}");
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_request_without_an_amount_has_no_budget(pool: PgPool) {
        let state = test_state(pool).await;
        new_request(&state, "어버이날 부모님께 드릴 꽃").await;
        let (_, job) = worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;
        assert_eq!(job["budget"], Value::Null);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn complete_saves_a_valid_answer(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_request(&state, "고백할 때 장미").await;
        worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;

        let uri = format!("/api/worker/recommend/{id}/complete");
        assert_eq!(
            worker_json(&state, &uri, red_roses(5)).await,
            (StatusCode::OK, json!({ "status": "done" }))
        );
        let view = json_of(get(&state, &format!("/api/recommend/{id}")).await).await;
        assert_eq!(view["status"], "done");
        assert_eq!(view["recommendation"]["input"]["items"][0]["stems"], 5);

        // 이미 끝난 작업은 409
        assert_eq!(
            worker_json(&state, &uri, red_roses(5)).await.0,
            StatusCode::CONFLICT
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_reason_about_a_flower_that_was_not_chosen_is_not_shown(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_request(&state, "고백할 때 장미").await;
        worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;

        let mut answer = red_roses(5);
        answer["reason"] = json!("작약으로 풍성하게 골랐어요.");
        worker_json(
            &state,
            &format!("/api/worker/recommend/{id}/complete"),
            answer,
        )
        .await;
        let view = json_of(get(&state, &format!("/api/recommend/{id}")).await).await;
        assert_eq!(view["recommendation"]["reason"], "빨강 장미를 골랐어요.");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn complete_refuses_an_answer_that_fails_validation(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = new_request(&state, "장미").await;
        worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;

        // S 크기 최대 송이 수를 넘는다 → 422, 작업은 running 그대로
        let (status, _) = worker_json(
            &state,
            &format!("/api/worker/recommend/{id}/complete"),
            red_roses(99),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let still: String = sqlx::query_scalar("SELECT status FROM recommend_jobs WHERE id = $1")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(still, "running");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn fail_tells_whether_the_job_waits_again(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_request(&state, "장미").await;
        let uri = format!("/api/worker/recommend/{id}/fail");

        // 가져가기 전에는 409, 빈 이유는 400
        assert_eq!(
            worker_json(&state, &uri, json!({ "error": "x" })).await.0,
            StatusCode::CONFLICT
        );
        worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;
        assert_eq!(
            worker_json(&state, &uri, json!({ "error": " " })).await.0,
            StatusCode::BAD_REQUEST
        );

        assert_eq!(
            worker_json(&state, &uri, json!({ "error": "Ollama에 묻지 못했다" })).await,
            (StatusCode::OK, json!({ "status": "queued" }))
        );
        worker_json(&state, "/api/worker/recommend/claim", Value::Null).await;
        assert_eq!(
            worker_json(&state, &uri, json!({ "error": "또 실패" })).await,
            (StatusCode::OK, json!({ "status": "failed" }))
        );
    }
}

//! 모양 고르는 화면의 작은 사진(ADR-0026): 그림들과 같은 꽃다발을 데스크톱 워커에게 작은 사진으로 맡긴다.
//! 없어도 화면은 그림으로 돌아간다. 그래서 몫을 다 썼거나 워커가 바쁘면 그림만 보여 주고, 실패해도 다시 만들지 않는다.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use bouquet_core::input::BouquetInput;
use bouquet_core::layout::layout;
use bouquet_core::validate::validate;
use serde::Serialize;
use sqlx::PgPool;
use sqlx::types::Json as SqlJson;
use time::OffsetDateTime;
use ts_rs::TS;

use crate::error::ApiError;
use crate::guard::CLIENT_IP_HEADER;
use crate::jobs::{AfterFailure, ClaimedJob, english_names};
use crate::preview::{new_preview_id, normalize};
use crate::routes::{AppState, immutable_image, month_in_korea};
use crate::sketches::{SketchesRequest, page};
use crate::worker::photo_type;

/// 최근 24시간 동안 사진으로 바꿔 주는 횟수(전체). 한 번에 네 장, 데스크톱 그래픽카드를 40초쯤 쓴다
pub const DAILY_DRAFT_LIMIT: i64 = 100;

/// 한 IP가 24시간 동안 사진으로 볼 수 있는 횟수(서버 하나마다). 한 사람이 전체 몫을 다 쓰지 못하게 한다
pub const IP_DRAFT_LIMIT: u32 = 10;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// `POST /api/drafts` 응답
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct DraftsCreated {
    /// 묶음 번호. `GET /api/drafts/{id}`로 끝난 사진을 묻는다
    pub id: String,
}

/// `GET /api/drafts/{id}` 응답
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct DraftsView {
    /// 그림과 같은 순서
    pub drafts: Vec<DraftView>,
}

/// 작은 사진 한 장의 상태
#[derive(Debug, Serialize, TS)]
pub struct DraftView {
    #[ts(type = r#""queued" | "running" | "done" | "failed""#)]
    pub status: String,
    /// done일 때만
    pub url: Option<String>,
}

/// 한 사람이 하루에 몇 번 썼는지 센다. IP는 서버 메모리에만 두고 저장하지 않는다
#[derive(Default)]
pub struct DraftGate {
    /// IP → (세기 시작한 때, 그 뒤로 쓴 횟수)
    used: Mutex<HashMap<String, (Instant, u32)>>,
}

impl DraftGate {
    /// 한 번 쓴다. 이 IP의 오늘 몫이 남아 있었으면 true
    fn take(&self, ip: &str, now: Instant) -> bool {
        let mut used = self.used.lock().expect("잠근 채 패닉하는 코드가 없다");
        // retain: 조건에 맞는 것만 남긴다. 하루 지난 IP를 잊어서 표가 계속 커지지 않는다
        used.retain(|_, (since, _)| now.duration_since(*since) < DAY);
        let (_, count) = used.entry(ip.to_string()).or_insert((now, 0));
        if *count >= IP_DRAFT_LIMIT {
            return false;
        }
        *count += 1;
        true
    }
}

/// `POST /api/drafts`: 같은 요청(`SketchesRequest`)의 그림들을 사진으로 바꿀 묶음을 만들고 워커를 깨운다
pub async fn post_drafts(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<SketchesRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<DraftsCreated>), ApiError> {
    let Json(request) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    // 그림을 그릴 때와 똑같이 정리하고 검사한다
    let input = normalize(request.input);
    let report = validate(
        &input,
        &state.catalog,
        month_in_korea(OffsetDateTime::now_utc()),
    );
    if !report.errors.is_empty() {
        return Err(ApiError::Invalid(report));
    }
    // 하루 지난 사진은 이때 지운다. 새 묶음이 없으면 표도 커지지 않는다
    sqlx::query("DELETE FROM drafts WHERE created_at <= now() - interval '24 hours'")
        .execute(&state.pool)
        .await?;
    // 위에서 지웠으니 남은 묶음이 모두 최근 24시간 것이다. 묶음마다 첫 그림(position 0)이 하나씩 있다
    let today: i64 = sqlx::query_scalar("SELECT count(*) FROM drafts WHERE position = 0")
        .fetch_one(&state.pool)
        .await?;
    if today >= DAILY_DRAFT_LIMIT {
        return Err(ApiError::DraftLimit);
    }
    let ip = headers
        .get(CLIENT_IP_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|ip| !ip.is_empty());
    if let Some(ip) = ip
        && !state.drafts.take(ip, Instant::now())
    {
        return Err(ApiError::DraftLimit);
    }

    let id = new_preview_id();
    let sketches = page(&input, request.start, u32::from(request.skip));
    create_drafts(&state.pool, &id, &sketches).await?;
    // 실패해도 워커가 묻는 간격대로 찾아간다. 그때까지는 그림이 보인다
    if let Some(waker) = &state.waker
        && let Err(e) = waker.publish().await
    {
        tracing::warn!(drafts = %id, error = %e, "워커를 깨우지 못했다");
    }
    Ok((StatusCode::CREATED, Json(DraftsCreated { id })))
}

// 묶음의 그림마다 작업을 하나씩 넣는다. 한 트랜잭션이라 일부만 들어가지 않는다
async fn create_drafts(
    pool: &PgPool,
    id: &str,
    sketches: &[(BouquetInput, u32)],
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    // (0i16..): 0부터 끝없이 세는 범위. zip은 짧은 쪽(그림들)이 끝나면 멈춘다
    for (position, (input, seed)) in (0i16..).zip(sketches) {
        sqlx::query("INSERT INTO drafts (set_id, position, input, seed) VALUES ($1, $2, $3, $4)")
            .bind(id)
            .bind(position)
            .bind(SqlJson(input))
            .bind(i64::from(*seed))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

/// `GET /api/drafts/{id}`: 끝난 사진을 알려 준다. 웹이 이렇게 묻는 동안만 남은 사진을 만든다
pub async fn get_drafts(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<DraftsView>, ApiError> {
    let mut rows: Vec<(i16, String)> = sqlx::query_as(
        "UPDATE drafts SET seen_at = now() WHERE set_id = $1 RETURNING position, status",
    )
    .bind(&id)
    .fetch_all(&state.pool)
    .await?;
    if rows.is_empty() {
        return Err(ApiError::NotFound);
    }
    // RETURNING은 순서를 정해 주지 않는다
    rows.sort();
    let drafts = rows
        .into_iter()
        .map(|(position, status)| DraftView {
            url: (status == "done").then(|| format!("/api/drafts/{id}/{position}")),
            status,
        })
        .collect();
    Ok(Json(DraftsView { drafts }))
}

/// `GET /api/drafts/{id}/{position}`: 작은 사진(JPEG)
pub async fn get_draft_photo(
    State(state): State<AppState>,
    Path((id, position)): Path<(String, i16)>,
) -> Result<Response, ApiError> {
    let photo: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT photo FROM drafts WHERE set_id = $1 AND position = $2 AND status = 'done'",
    )
    .bind(&id)
    .bind(position)
    .fetch_optional(&state.pool)
    .await?;
    let photo = photo.ok_or(ApiError::NotFound)?;
    // 받을 때 PNG·JPEG인지 확인했으니 None은 DB를 손으로 고친 경우뿐이다
    let content_type = photo_type(&photo)
        .ok_or_else(|| ApiError::Internal(format!("작은 사진 {id}/{position}의 형식을 모른다")))?;
    Ok(immutable_image(content_type, photo))
}

// ---- 워커 쪽. 작은 사진도 큰 사진과 같은 모양의 작업(`ClaimedJob`)으로 내준다 ----

/// 작은 사진 작업의 `view`
pub const DRAFT: &str = "draft";

/// 웹은 2초마다 묻는다. 이 시간(초) 동안 묻지 않으면 화면을 떠난 것으로 보고 남은 사진을 만들지 않는다
const LEFT_AFTER_SECONDS: f64 = 10.0;

/// 기다리는 작은 사진 하나를 내준다. 보고 있는 사람이 없으면 None
pub(crate) async fn claim_draft(state: &AppState) -> Result<Option<ClaimedJob>, sqlx::Error> {
    // 사진 작업(`claim_job`)과 같은 패턴. 다시 시도하지 않으므로 오래된 running을 되찾지는 않는다
    let row: Option<(String, i16, SqlJson<BouquetInput>, i64)> = sqlx::query_as(
        "UPDATE drafts SET status = 'running'
         WHERE (set_id, position) = (
             SELECT set_id, position FROM drafts
             WHERE status = 'queued' AND seen_at > now() - make_interval(secs => $1)
             ORDER BY created_at, set_id, position
             LIMIT 1
             FOR UPDATE SKIP LOCKED
         )
         RETURNING set_id, position, input, seed",
    )
    .bind(LEFT_AFTER_SECONDS)
    .fetch_optional(&state.pool)
    .await?;
    let Some((set_id, position, SqlJson(input), seed)) = row else {
        return Ok(None);
    };
    let seed = u32::try_from(seed).expect("0 ~ 2^32-1 (CHECK)");
    let (flowers, wrapping_en) = english_names(&state.pool, &input).await?;
    // 큰 사진은 저장해 둔 장면을 쓴다. 같은 입력과 seed라 여기서 만든 장면도 같다
    let scene = layout(&input, &state.catalog, u64::from(seed));
    Ok(Some(ClaimedJob {
        preview_id: format!("{set_id}-{position}"),
        view: DRAFT.into(),
        attempt: 1,
        guide_url: String::new(),
        scene: serde_json::to_value(scene).expect("장면은 JSON으로 바꿀 수 있다"),
        input,
        seed,
        flowers,
        wrapping_en,
    }))
}

// 작업 이름 "묶음번호-자리"를 나눈다. 모양이 다르면 None
fn split_name(name: &str) -> Option<(&str, i16)> {
    let (set_id, position) = name.split_once('-')?;
    Some((set_id, position.parse().ok()?))
}

/// 작은 사진을 받아 끝낸다. running인 작업이 아니면 false
pub(crate) async fn complete_draft(
    pool: &PgPool,
    name: &str,
    photo: &[u8],
) -> Result<bool, sqlx::Error> {
    let Some((set_id, position)) = split_name(name) else {
        return Ok(false);
    };
    let result = sqlx::query(
        "UPDATE drafts SET status = 'done', photo = $3
         WHERE set_id = $1 AND position = $2 AND status = 'running'",
    )
    .bind(set_id)
    .bind(position)
    .bind(photo)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// 실패를 알린다. 이유는 로그에만 남기고 다시 만들지 않는다. running인 작업이 아니면 None
pub(crate) async fn fail_draft(
    pool: &PgPool,
    name: &str,
    error: &str,
) -> Result<Option<AfterFailure>, sqlx::Error> {
    let Some((set_id, position)) = split_name(name) else {
        return Ok(None);
    };
    let result = sqlx::query(
        "UPDATE drafts SET status = 'failed'
         WHERE set_id = $1 AND position = $2 AND status = 'running'",
    )
    .bind(set_id)
    .bind(position)
    .execute(pool)
    .await?;
    if result.rows_affected() != 1 {
        return Ok(None);
    }
    tracing::warn!(draft = name, error, "작은 사진을 만들지 못했다");
    Ok(Some(AfterFailure::Failed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::router;
    use crate::routes::tests::{fake_pubsub, get, json_of, post_at, state_with_waker};
    use crate::test_support::test_state;
    use axum::body::Body;
    use axum::http::Request;
    use serde_json::{Value, json};
    use tower::ServiceExt;
    use wiremock::ResponseTemplate;

    const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];

    // 꽃 줄을 일부러 정렬되지 않은 순서(white → red)로 보낸다
    fn roses(shape: &str) -> Value {
        json!({
            "shape": shape, "size": if shape == "single" { Value::Null } else { json!("m") }, "wrapping": "kraft",
            "items": if shape == "single" {
                json!([{ "flower": "rose", "color": "red", "stems": 1 }])
            } else {
                json!([
                    { "flower": "rose", "color": "white", "stems": 4 },
                    { "flower": "rose", "color": "red", "stems": 6 }
                ])
            }
        })
    }

    fn request(shape: &str, skip: u16) -> String {
        json!({ "input": roses(shape), "start": 7, "skip": skip }).to_string()
    }

    // 묶음을 하나 만들고 번호를 받는다
    async fn new_set(state: &AppState) -> String {
        let (status, body) = post_at(state, "/api/drafts", request("round", 0)).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        body["id"].as_str().unwrap().to_string()
    }

    // 묶음의 한 장을 다 만든 것으로 바꾼다
    async fn finish(pool: &PgPool, id: &str, position: i16) {
        sqlx::query(
            "UPDATE drafts SET status = 'done', photo = $3 WHERE set_id = $1 AND position = $2",
        )
        .bind(id)
        .bind(position)
        .bind(JPEG)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn draft_count(pool: &PgPool) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM drafts")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    // 이 화면의 핵심: 사진으로 바뀌어도 그림과 같은 꽃다발이어야 한다
    #[sqlx::test(migrations = "../db/migrations")]
    async fn drafts_are_the_same_bouquets_as_the_sketches(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        for (shape, skip, expected) in [("round", 0, 4), ("round", 4, 4), ("single", 0, 2)] {
            let (_, drawn) = post_at(&state, "/api/sketches", request(shape, skip)).await;
            let sketches = drawn["sketches"].as_array().unwrap();
            let (status, body) = post_at(&state, "/api/drafts", request(shape, skip)).await;
            assert_eq!(status, StatusCode::CREATED);

            let rows: Vec<(i16, SqlJson<Value>, i64)> = sqlx::query_as(
                "SELECT position, input, seed FROM drafts WHERE set_id = $1 ORDER BY position",
            )
            .bind(body["id"].as_str().unwrap())
            .fetch_all(&pool)
            .await
            .unwrap();
            assert_eq!(rows.len(), expected, "{shape}");
            assert_eq!(rows.len(), sketches.len(), "{shape}");
            for (i, ((position, SqlJson(input), seed), sketch)) in
                rows.iter().zip(sketches).enumerate()
            {
                assert_eq!(usize::try_from(*position).unwrap(), i);
                assert_eq!(input["shape"], sketch["shape"]);
                assert_eq!(json!(seed), sketch["seed"]);
                // 미리보기를 만들 때처럼 꽃 줄을 정리해 둔다. 순서까지 같아야 배치가 같다
                let sent: BouquetInput = serde_json::from_value(roses(shape)).unwrap();
                assert_eq!(input["items"], json!(normalize(sent).items));
            }
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_bouquet_that_cannot_be_made_gets_no_photos(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let mut input = roses("round");
        input["items"][0]["flower"] = json!("no_such_flower");
        let body = json!({ "input": input, "start": 7, "skip": 0 });
        let (status, _) = post_at(&state, "/api/drafts", body.to_string()).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(draft_count(&pool).await, 0);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn asking_tells_which_photos_are_ready(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = new_set(&state).await;
        finish(&pool, &id, 1).await;

        let body = json_of(get(&state, &format!("/api/drafts/{id}")).await).await;
        let url = format!("/api/drafts/{id}/1");
        assert_eq!(
            body["drafts"],
            json!([
                { "status": "queued", "url": null },
                { "status": "done", "url": url },
                { "status": "queued", "url": null },
                { "status": "queued", "url": null },
            ])
        );

        let photo = get(&state, &url).await;
        assert_eq!(photo.status(), StatusCode::OK);
        assert_eq!(photo.headers()["content-type"], "image/jpeg");
        // 한 번 만든 사진은 바뀌지 않는다
        assert!(
            photo.headers()["cache-control"]
                .to_str()
                .unwrap()
                .contains("immutable")
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_photo_that_is_not_ready_or_not_there_is_not_found(pool: PgPool) {
        let state = test_state(pool).await;
        let id = new_set(&state).await;
        for uri in [
            format!("/api/drafts/{id}/0"),
            format!("/api/drafts/{id}/9"),
            "/api/drafts/Zz9zZ9zZ9z/0".to_string(),
            "/api/drafts/Zz9zZ9zZ9z".to_string(),
        ] {
            assert_eq!(
                get(&state, &uri).await.status(),
                StatusCode::NOT_FOUND,
                "{uri}"
            );
        }
    }

    // 웹이 묻는 것이 곧 "아직 화면을 보고 있다"는 신호다
    #[sqlx::test(migrations = "../db/migrations")]
    async fn asking_counts_as_still_looking(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (mine, other) = (new_set(&state).await, new_set(&state).await);
        sqlx::query("UPDATE drafts SET seen_at = now() - interval '1 minute'")
            .execute(&pool)
            .await
            .unwrap();
        get(&state, &format!("/api/drafts/{mine}")).await;

        let looking: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT set_id FROM drafts WHERE seen_at > now() - interval '5 seconds'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(looking, [mine]);
        assert_ne!(looking, [other]);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_day_has_room_for_so_many_sets(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        // 어제 몫은 세지 않고, 새로 만들 때 지운다
        sqlx::query(
            "INSERT INTO drafts (set_id, position, input, seed, created_at)
             SELECT lpad(n::text, 10, 'a'), 0, '{}', 7, now() - interval '25 hours'
             FROM generate_series(1, $1) n",
        )
        .bind(DAILY_DRAFT_LIMIT)
        .execute(&pool)
        .await
        .unwrap();
        new_set(&state).await;
        assert_eq!(draft_count(&pool).await, 4, "하루 지난 것은 지웠다");

        // 오늘 몫이 하나 남을 때까지 채운다(네 장짜리도 한 묶음으로 센다)
        sqlx::query(
            "INSERT INTO drafts (set_id, position, input, seed)
             SELECT lpad(n::text, 10, 'b'), p, '{}', 7
             FROM generate_series(1, $1) n, generate_series(0, 3) p",
        )
        .bind(DAILY_DRAFT_LIMIT - 2)
        .execute(&pool)
        .await
        .unwrap();
        new_set(&state).await;
        let (status, body) = post_at(&state, "/api/drafts", request("round", 0)).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body["error"], "draft_limit");
    }

    #[test]
    fn one_person_has_a_share_of_the_day() {
        let gate = DraftGate::default();
        let start = Instant::now();
        for i in 0..IP_DRAFT_LIMIT {
            assert!(gate.take("203.0.113.7", start), "{i}");
        }
        assert!(!gate.take("203.0.113.7", start));
        // 다른 사람은 따로 센다
        assert!(gate.take("203.0.113.8", start));
        // 하루가 지나면 다시 처음부터, 지난 IP는 잊는다
        assert!(gate.take("203.0.113.7", start + DAY));
        assert_eq!(gate.used.lock().unwrap().len(), 1);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_visitor_s_address_is_counted_but_not_stored(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let from = |ip: &'static str| {
            let request = Request::post("/api/drafts")
                .header("content-type", "application/json")
                .header(CLIENT_IP_HEADER, ip)
                .body(Body::from(request("round", 0)))
                .unwrap();
            let app = router(state.clone());
            async move { app.oneshot(request).await.unwrap().status() }
        };
        for _ in 0..IP_DRAFT_LIMIT {
            assert_eq!(from("203.0.113.7").await, StatusCode::CREATED);
        }
        assert_eq!(from("203.0.113.7").await, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(from("203.0.113.8").await, StatusCode::CREATED);

        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM preview_requests")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(stored, 0);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_set_wakes_the_worker(pool: PgPool) {
        let published = ResponseTemplate::new(200).set_body_json(json!({ "messageIds": ["1"] }));
        let server = fake_pubsub(published, 1).await;
        let state = state_with_waker(pool, &server).await;
        new_set(&state).await;
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_failed_wake_still_makes_the_set(pool: PgPool) {
        let server = fake_pubsub(ResponseTemplate::new(500), 1).await;
        let state = state_with_waker(pool, &server).await;
        new_set(&state).await;
    }
}

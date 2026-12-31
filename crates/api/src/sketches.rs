//! 모양 고르는 화면(ADR-0024): 같은 꽃다발을 여러 모양으로 작게 그려 준다. 아무것도 저장하지 않는다.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use bouquet_core::form::{browse, browse_order};
use bouquet_core::input::{BouquetInput, Shape};
use bouquet_core::layout::layout;
use bouquet_core::validate::validate;
use render::assets::RenderError;
use render::png::{data_url, svg_to_small_png};
use render::svg::scene_svg;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio::sync::Semaphore;
use tokio::task::JoinError;
use ts_rs::TS;

use crate::error::ApiError;
use crate::preview::{normalize, wrapping_hex};
use crate::routes::{AppState, month_in_korea};

/// 서버 하나가 24시간 동안 그려 주는 횟수(한 번에 최대 네 장)
pub const DAILY_SKETCH_LIMIT: u32 = 1000;

/// `POST /api/sketches` 요청 본문
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SketchesRequest {
    pub input: BouquetInput,
    /// 배치를 고르는 난수의 시작 값. 웹이 화면을 열 때 한 번 뽑고, "모양 더 보기"에도 같은 값을 보낸다
    pub start: u32,
    /// 이미 본 그림 수. 그다음 그림부터 그린다
    pub skip: u16,
}

/// `POST /api/sketches` 응답
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SketchesView {
    pub sketches: Vec<SketchView>,
}

/// 모양 하나의 작은 그림
#[derive(Debug, Serialize, TS)]
pub struct SketchView {
    pub shape: Shape,
    /// 고른 모양을 이 shape과 seed로 `POST /api/previews`에 보내면 같은 꽃다발이 나온다
    pub seed: u32,
    /// `<img src>`에 바로 넣는 PNG(data: 주소)
    pub image: String,
}

/// 그림을 너무 많이, 너무 한꺼번에 그리지 않게 지킨다. 서버 하나의 메모리에서만 세고 DB에 쓰지 않는다
pub struct SketchGate {
    /// (세기 시작한 때, 그 뒤로 그린 횟수)
    day: Mutex<(Instant, u32)>,
    slots: Arc<Semaphore>,
}

// Default: 켜질 때부터 세는 문. AppState를 만드는 곳에서 Arc::default()로 쓴다
impl Default for SketchGate {
    fn default() -> SketchGate {
        SketchGate::new(Instant::now())
    }
}

impl SketchGate {
    fn new(now: Instant) -> SketchGate {
        SketchGate {
            day: Mutex::new((now, 0)),
            // 서버 메모리가 512MB다. 50송이 꽃다발을 네 명이 함께 그리면 약 280MB, 두 명이면 약 200MB를 썼다
            slots: Arc::new(Semaphore::new(2)),
        }
    }

    /// 한 번 쓴다. 오늘 몫이 남아 있었으면 true.
    /// 하루 1000번이면 서버 두 대가 매일 꽉 채워도 Cloud Run의 무료 CPU 안이다(ADR-0024)
    fn take(&self, now: Instant) -> bool {
        // Mutex: 한 번에 한 요청만 안의 값을 만진다. lock()이 돌려준 값이 사라지면 저절로 풀린다
        let mut day = self.day.lock().expect("잠근 채 패닉하는 코드가 없다");
        if now.duration_since(day.0) >= Duration::from_secs(24 * 60 * 60) {
            *day = (now, 0);
        }
        if day.1 >= DAILY_SKETCH_LIMIT {
            return false;
        }
        day.1 += 1;
        true
    }

    /// 자리가 나면 별도 스레드에서 그린다. 브라우저가 떠나 요청이 버려져도 이미 시작한 그리기는 멈추지 않으므로,
    /// 자리를 요청이 아니라 그리는 스레드가 쥐고 있다가 끝나면 돌려준다
    async fn draw<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, JoinError> {
        // acquire_owned: 빌린 자리가 아니라 통째로 가진 자리라 다른 스레드로 옮길 수 있다
        let slots = Arc::clone(&self.slots);
        let slot = slots
            .acquire_owned()
            .await
            .expect("Semaphore를 닫지 않는다");
        tokio::task::spawn_blocking(move || {
            // 이 이름이 살아 있는 동안 자리를 쥔다. 클로저가 끝나 사라지면(drop) 자리가 돌아간다
            let _slot = slot;
            work()
        })
        .await
    }
}

/// `POST /api/sketches`: 꽃다발이면 네 장, 한 송이면 두 장을 그려 준다
pub async fn post_sketches(
    State(state): State<AppState>,
    body: Result<Json<SketchesRequest>, JsonRejection>,
) -> Result<Json<SketchesView>, ApiError> {
    let Json(request) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    // 미리보기 만들기와 똑같이 정리하고 검사한다. 꽃 줄 순서까지 같아야 고른 그림과 미리보기가 같은 배치다
    let input = normalize(request.input);
    let month = month_in_korea(OffsetDateTime::now_utc());
    let report = validate(&input, &state.catalog, month);
    if !report.errors.is_empty() {
        return Err(ApiError::Invalid(report));
    }
    if !state.sketches.take(Instant::now()) {
        return Err(ApiError::SketchLimit);
    }

    let gate = Arc::clone(&state.sketches);
    let (start, skip) = (request.start, u32::from(request.skip));
    let sketches = gate
        .draw(move || draw(&state, &input, start, skip))
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(SketchesView { sketches }))
}

/// 한 번에 보여 주는 그림 수
const PAGE: usize = 4;

/// 한 화면에 나오는 그림들: 모양까지 정한 입력과 배치 seed.
/// 그림(`draw`)과 작은 사진(`drafts`)이 같은 꽃다발이 되게 함께 쓴다
pub(crate) fn page(input: &BouquetInput, start: u32, skip: u32) -> Vec<(BouquetInput, u32)> {
    let page = browse_order(input.shape).len().min(PAGE) as u32;
    (skip..skip + page)
        .map(|index| {
            let (form, seed) = browse(input.shape, start, index);
            let input = BouquetInput {
                shape: form.shape(),
                ..input.clone()
            };
            (input, seed)
        })
        .collect()
}

fn draw(
    state: &AppState,
    input: &BouquetInput,
    start: u32,
    skip: u32,
) -> Result<Vec<SketchView>, RenderError> {
    let hex = wrapping_hex(state, &input.wrapping);
    // Result의 모음도 collect할 수 있다: 하나라도 Err면 그 에러를, 아니면 Ok(Vec)를 준다
    page(input, start, skip)
        .into_iter()
        .map(|(input, seed)| {
            let scene = layout(&input, &state.catalog, u64::from(seed));
            let png = svg_to_small_png(&scene_svg(&scene, &state.library, &hex)?)?;
            Ok(SketchView {
                shape: input.shape,
                seed,
                image: data_url(&png),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::tests::post_at;
    use crate::test_support::{job_count, preview_count, test_state};
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use std::collections::HashSet;

    // 꽃 줄을 일부러 정렬되지 않은 순서(white → red)로 보낸다
    fn roses(shape: &str) -> Value {
        json!({
            "shape": shape, "size": "m", "wrapping": "kraft",
            "items": [
                { "flower": "rose", "color": "white", "stems": 4 },
                { "flower": "rose", "color": "red", "stems": 6 }
            ]
        })
    }

    async fn sketches(
        state: &AppState,
        input: &Value,
        start: u32,
        skip: u16,
    ) -> (StatusCode, Value) {
        let body = json!({ "input": input, "start": start, "skip": skip });
        post_at(state, "/api/sketches", body.to_string()).await
    }

    // 응답의 모양 이름들
    fn shapes(body: &Value) -> Vec<&str> {
        let list = body["sketches"].as_array().unwrap();
        list.iter().map(|s| s["shape"].as_str().unwrap()).collect()
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn draws_the_same_bouquet_in_four_forms_whatever_shape_was_sent(pool: PgPool) {
        let state = test_state(pool).await;
        for shape in ["round", "natural"] {
            let (status, body) = sketches(&state, &roses(shape), 7, 0).await;

            assert_eq!(status, StatusCode::OK);
            assert_eq!(shapes(&body), ["natural", "round", "one_side", "natural"]);
            for sketch in body["sketches"].as_array().unwrap() {
                let image = sketch["image"].as_str().unwrap();
                assert!(image.starts_with("data:image/png;base64,"), "{:.40}", image);
            }
        }
    }

    // 이 화면의 핵심: 고른 그림과 만들어진 미리보기가 같은 꽃다발이어야 한다
    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_chosen_sketch_becomes_the_same_bouquet(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let (_, body) = sketches(&state, &roses("round"), 7, 0).await;
        let list = body["sketches"].as_array().unwrap();
        assert_eq!(list.len(), 4);
        for sketch in list {
            let mut input = roses("round");
            input["shape"] = sketch["shape"].clone();
            let request = json!({ "input": input, "seed": sketch["seed"] });
            let (status, created) = post_at(&state, "/api/previews", request.to_string()).await;
            assert_eq!(status, StatusCode::CREATED);

            // 저장된 장면은 화면에 준 그림의 장면과 같다
            let scene: Value = sqlx::query_scalar("SELECT scene FROM previews WHERE id = $1")
                .bind(created["id"].as_str().unwrap())
                .fetch_one(&pool)
                .await
                .unwrap();
            let input = normalize(serde_json::from_value(input).unwrap());
            let seed = sketch["seed"].as_u64().unwrap();
            let drawn = layout(&input, &state.catalog, seed);
            assert_eq!(scene, serde_json::to_value(&drawn).unwrap());
            // 그 장면을 작게 그리면 고른 그림과 글자 하나까지 같다
            let svg = scene_svg(&drawn, &state.library, "#C8A27A").unwrap();
            let image = data_url(&svg_to_small_png(&svg).unwrap());
            assert!(
                sketch["image"] == image,
                "{} {}",
                sketch["shape"],
                sketch["seed"]
            );
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn more_sketches_follow_the_ones_already_seen(pool: PgPool) {
        let state = test_state(pool).await;
        let (_, first) = sketches(&state, &roses("round"), 7, 0).await;
        let (_, more) = sketches(&state, &roses("round"), 7, 4).await;
        assert_eq!(shapes(&more), ["natural", "round", "one_side", "natural"]);

        let images = |body: &Value| -> Vec<String> {
            let list = body["sketches"].as_array().unwrap();
            list.iter().map(|s| s["image"].to_string()).collect()
        };
        let all: HashSet<String> = images(&first).into_iter().chain(images(&more)).collect();
        assert_eq!(all.len(), 8, "여덟 장이 모두 다르다");
        // 같은 요청은 같은 그림
        let (_, again) = sketches(&state, &roses("round"), 7, 4).await;
        assert_eq!(images(&again), images(&more));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_single_flower_has_two_sketches(pool: PgPool) {
        let state = test_state(pool).await;
        let input = json!({
            "shape": "single", "size": null, "wrapping": "kraft",
            "items": [{ "flower": "rose", "color": "red", "stems": 1 }]
        });
        let (status, body) = sketches(&state, &input, 7, 0).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(shapes(&body), ["single", "single"]);
        assert_ne!(body["sketches"][0]["image"], body["sketches"][1]["image"]);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn drawing_stores_nothing(pool: PgPool) {
        // 미리보기를 만들면 사진화가 시작된다. 둘러보기만 해서 데스크톱 GPU가 돌면 안 된다
        let state = test_state(pool.clone()).await;
        let (_, body) = sketches(&state, &roses("round"), 7, 0).await;
        assert_eq!(shapes(&body).len(), 4);
        assert_eq!(preview_count(&pool).await, 0);
        assert_eq!(job_count(&pool).await, 0);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_bouquet_that_cannot_be_made_is_not_drawn_or_counted(pool: PgPool) {
        let state = test_state(pool).await;
        let mut input = roses("round");
        input["items"][0]["flower"] = json!("no_such_flower");
        let (status, body) = sketches(&state, &input, 7, 0).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["errors"][0]["kind"], "unknown_flower");
        assert_eq!(state.sketches.day.lock().unwrap().1, 0);

        // 모르는 칸이 있는 본문은 400
        let (status, _) = post_at(&state, "/api/sketches", "{}".into()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn after_the_daily_limit_it_answers_429(pool: PgPool) {
        let state = test_state(pool).await;
        state.sketches.day.lock().unwrap().1 = DAILY_SKETCH_LIMIT - 1;
        assert_eq!(
            sketches(&state, &roses("round"), 7, 0).await.0,
            StatusCode::OK
        );
        let (status, body) = sketches(&state, &roses("round"), 7, 0).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body, json!({ "error": "sketch_limit" }));
    }

    // 요청을 보내고 바로 끊기를 되풀이해도 한꺼번에 두 명분까지만 그려야 한다(서버 메모리 512MB)
    #[tokio::test]
    async fn an_abandoned_request_keeps_its_slot_until_the_drawing_ends() {
        let gate = Arc::new(SketchGate::default());
        // 그리기 흉내: 시작했다고 알리고, 끝내라는 신호가 올 때까지 멈춰 있는다
        let (started, wait_start) = tokio::sync::oneshot::channel();
        let (finish, wait_finish) = std::sync::mpsc::channel::<()>();
        let request = tokio::spawn({
            let gate = Arc::clone(&gate);
            async move {
                gate.draw(move || {
                    started.send(()).unwrap();
                    wait_finish.recv().unwrap();
                })
                .await
            }
        });
        wait_start.await.unwrap();

        // 브라우저가 떠나면 axum은 처리하던 요청을 버린다
        request.abort();
        assert!(request.await.unwrap_err().is_cancelled());
        assert_eq!(gate.slots.available_permits(), 1, "아직 그리는 중이다");

        finish.send(()).unwrap();
        // 그리기가 끝나면 자리 두 개가 모두 돌아온다
        let _both = gate.slots.acquire_many(2).await.unwrap();
    }

    #[test]
    fn the_gate_opens_again_a_day_after_it_started_counting() {
        let start = Instant::now();
        let gate = SketchGate::new(start);
        for _ in 0..DAILY_SKETCH_LIMIT {
            assert!(gate.take(start));
        }
        let day = Duration::from_secs(24 * 60 * 60);
        assert!(!gate.take(start));
        assert!(!gate.take(start + day - Duration::from_secs(1)));
        // 24시간이 지나면 0부터 다시 센다
        assert!(gate.take(start + day));
        assert_eq!(gate.day.lock().unwrap().1, 1);
    }
}

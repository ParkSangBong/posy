//! 반복 실행: ComfyUI가 켜져 있으면 작업을 하나 가져와 처리하고, 할 일이 없으면 쉰다.
//! 멈추라는 신호(Ctrl+C)가 오면 하던 작업은 마치고 멈춘다.

use std::time::Duration;

use tokio::sync::watch;

use crate::api::ApiClient;
use crate::gpu::{MIN_FREE_MIB, RECOMMEND_MIN_FREE_MIB, can_work};
use crate::job::View;
use crate::process::{Outcome, PhotoOptions, process_job};
use crate::pubsub::Signal;
use crate::recommend::{RecommendOutcome, process_recommend};
use recommend::ollama::OllamaClient;

#[derive(Debug, Clone)]
pub struct LoopOptions {
    /// 할 일이 없을 때 처음 쉬는 시간
    pub idle: Duration,
    /// 할 일이 계속 없을 때 쉬는 시간의 최대
    pub max_idle: Duration,
    /// ComfyUI나 API에 닿지 않을 때 쉬는 시간
    pub retry: Duration,
    pub photo: PhotoOptions,
    /// 새 작업 신호를 받을 Pub/Sub 주소
    pub pubsub_url: String,
    /// 신호를 기다릴 때 pull 사이 최소 간격
    pub signal_gap: Duration,
    /// Pub/Sub 토큰(1시간짜리)을 이보다 오래 쓰지 않는다
    pub token_max_age: Duration,
}

impl Default for LoopOptions {
    fn default() -> Self {
        Self {
            idle: Duration::from_secs(10),
            // DB가 깨어 있는 시간이 약 1/3이 된다(5분 깨어 있고 10분 잠든다)
            max_idle: Duration::from_secs(15 * 60),
            retry: Duration::from_secs(30),
            photo: PhotoOptions::default(),
            pubsub_url: "https://pubsub.googleapis.com".into(),
            signal_gap: Duration::from_secs(1),
            token_max_age: Duration::from_secs(50 * 60),
        }
    }
}

/// 할 일이 없을 때 쉬는 시간: 처음엔 짧게, 계속 없으면 두 배씩 늘려 최대에서 멈춘다.
/// 묻기마다 API가 DB를 깨우는데, 무료 DB(Neon)는 5분 동안 요청이 없어야 잠든다.
/// 최대를 5분보다 길게 해야 DB가 잠들 틈이 생겨 무료 사용 시간을 아낀다
pub struct IdleBackoff {
    start: Duration,
    max: Duration,
    current: Duration,
}

impl IdleBackoff {
    pub fn new(start: Duration, max: Duration) -> Self {
        Self {
            start,
            max,
            current: start,
        }
    }

    /// 이번에 쉴 시간을 돌려주고, 다음 번은 두 배로(최대까지) 늘린다
    // &mut self: 자기 값을 고쳐야 하므로 "바꿀 수 있게 빌린" self를 받는다
    pub fn next_wait(&mut self) -> Duration {
        let wait = self.current;
        self.current = (self.current * 2).min(self.max);
        wait
    }

    /// 일을 하나 했으면 처음(짧은 간격)부터 다시 (이어서 요청이 올 가능성이 크다)
    pub fn reset(&mut self) {
        self.current = self.start;
    }
}

/// 작업을 가져가기 전에 GPU의 남은 VRAM을 볼지, 봤다면 얼마였는지
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VramCheck {
    /// 확인하지 않는다 (맥에서 SSH 터널로 돌릴 때. 맥에는 nvidia-smi가 없다)
    Off,
    /// 방금 작은 사진을 만들어 우리 모델이 올라가 있다. 남은 VRAM이 적은 것이 당연하니 보지 않는다
    Warm,
    /// nvidia-smi로 읽은 남은 VRAM(MiB). 읽지 못했으면 None
    Read(Option<u64>),
}

/// 추천 작업을 처리할 Ollama와 모델 (Phase 32)
pub struct Recommender {
    pub ollama: OllamaClient,
    pub model: String,
}

/// 한 바퀴의 결과
#[derive(Debug, Clone, PartialEq)]
pub enum Tick {
    /// 남은 VRAM이 모자라거나 읽지 못해 작업을 가져가지 않았다 (다른 프로그램이 GPU를 쓰는 중 등)
    GpuBusy {
        free: Option<u64>,
    },
    /// ComfyUI가 꺼져 있어 작업을 가져가지 않았다 (다른 프로그램이 GPU를 쓰는 중 등. 시도 횟수를 낭비하지 않게)
    ComfyDown,
    /// 할 일이 없다
    Idle,
    Processed(Outcome),
    /// 작은 사진을 하나 만들었다. 이어서 올 사진을 위해 모델을 올려 둔 채다
    Drafted(Outcome),
    /// 추천 작업을 하나 처리했다
    Recommended(RecommendOutcome),
    /// API에 닿지 않았다
    ApiDown(String),
}

/// 한 바퀴: 추천 작업 먼저(추천이 켜져 있고, VRAM이 넉넉하고, Ollama가 켜져 있으면) →
/// VRAM 확인 → ComfyUI 확인 → 사진 작업 가져오기 → 처리.
/// 추천은 사람이 화면 앞에서 기다리는 짧은 일이라 사진보다 먼저 한다
pub async fn tick(
    api: &ApiClient,
    comfy: &comfy::Client,
    photo: &PhotoOptions,
    recommender: Option<&Recommender>,
    vram: VramCheck,
) -> Tick {
    let warm = vram == VramCheck::Warm;
    let vram_for_recommend = match vram {
        // 우리 모델이면 내리고 쓰면 된다
        VramCheck::Off | VramCheck::Warm => true,
        VramCheck::Read(free) => can_work(free, RECOMMEND_MIN_FREE_MIB),
    };
    if let Some(r) = recommender
        && vram_for_recommend
        && r.ollama.is_up().await
    {
        let claimed = api.claim_recommend().await;
        // 추천 모델이 들어갈 자리를 비운다. 추천 작업이 없으면(Ok(None)) 올려 둔 모델을 계속 쓴다
        if warm && !matches!(claimed, Ok(None)) {
            unload(comfy).await;
        }
        match claimed {
            Ok(Some(job)) => {
                tracing::info!(recommend = %job.id, attempt = job.attempt, "추천 시작");
                return match process_recommend(api, &r.ollama, &r.model, &job).await {
                    Ok(outcome) => Tick::Recommended(outcome),
                    Err(e) => Tick::ApiDown(e.to_string()),
                };
            }
            // 추천 작업이 없으면 사진 작업을 본다
            Ok(None) => {}
            Err(e) => return Tick::ApiDown(e.to_string()),
        }
    }
    // if let: 값이 이 모양(Read)일 때만 안으로 들어가고, 안의 값(free)을 꺼내 쓴다
    if let VramCheck::Read(free) = vram
        && !can_work(free, MIN_FREE_MIB)
    {
        return Tick::GpuBusy { free };
    }
    if !comfy.is_up().await {
        return Tick::ComfyDown;
    }
    let claimed = api.claim().await;
    // 이어서 할 일이 같은 모델을 쓰는 정면 사진이 아니면, 작은 사진을 만들며 올려 둔 모델을 내린다.
    // matches!의 if: 모양이 맞고 이 조건까지 참일 때만 true
    if warm && !matches!(&claimed, Ok(Some(job)) if matches!(job.view, View::Front | View::Draft)) {
        unload(comfy).await;
    }
    let job = match claimed {
        Ok(Some(job)) => job,
        Ok(None) => return Tick::Idle,
        Err(e) => return Tick::ApiDown(e.to_string()),
    };
    tracing::info!(preview = %job.preview_id, view = job.view.as_str(), attempt = job.attempt, "사진화 시작");
    let processed = process_job(api, comfy, &job, photo).await;
    // 작은 사진은 네 장이 잇달아 온다. 장마다 모델을 다시 올리면 5초씩 더 걸려서, 다음 바퀴까지 올려 둔다.
    // 그 밖에는 성공이든 실패든 내려서 VRAM을 비운다. 사용자가 바로 다른 프로그램을 켜도 모자라지 않게
    let drafted = job.view == View::Draft && processed.is_ok();
    if !drafted {
        unload(comfy).await;
    }
    match processed {
        Ok(outcome) if drafted => Tick::Drafted(outcome),
        Ok(outcome) => Tick::Processed(outcome),
        Err(e) => Tick::ApiDown(e.to_string()),
    }
}

// ComfyUI에 올려 둔 모델을 내린다. 실패해도 사진은 이미 올렸으니 경고만 남긴다
async fn unload(comfy: &comfy::Client) {
    if let Err(e) = comfy.free_memory().await {
        tracing::warn!(error = %e, "ComfyUI VRAM을 비우지 못했다");
    }
}

/// `stop`이 true가 될 때까지 반복한다. 쉬는 동안에는 바로 멈추고, 작업 중이면 마친 뒤 멈춘다
// watch::Receiver: 값 하나를 여러 곳이 지켜보는 채널. main이 Ctrl+C를 받으면 true를 보낸다
pub async fn run(
    api: &ApiClient,
    comfy: &comfy::Client,
    recommender: Option<&Recommender>,
    options: &LoopOptions,
    mut stop: watch::Receiver<bool>,
) {
    let mut idle = IdleBackoff::new(options.idle, options.max_idle);
    let mut signal = Signal::new(
        api.clone(),
        options.pubsub_url.clone(),
        options.signal_gap,
        options.token_max_age,
    );
    // 바로 앞에서 작은 사진을 만들어 모델이 올라가 있는가
    let mut warm = false;
    while !*stop.borrow() {
        // cfg!(windows): Windows용으로 빌드했으면 true. 데스크톱 worker.exe는 GPU 옆에서 돌고,
        // 맥 워커는 SSH 터널로 돌아 nvidia-smi가 없으므로 Windows에서만 확인한다
        let vram = if warm {
            VramCheck::Warm
        } else if cfg!(windows) {
            VramCheck::Read(crate::gpu::read_free_mib())
        } else {
            VramCheck::Off
        };
        let tick = tick(api, comfy, &options.photo, recommender, vram).await;
        warm = matches!(tick, Tick::Drafted(_));
        let wait = match &tick {
            // 하나 끝냈으면 쉬지 않고 다음 작업을 본다
            Tick::Processed(outcome) | Tick::Drafted(outcome) => {
                tracing::info!(?outcome, "작업 끝");
                idle.reset();
                Duration::ZERO
            }
            Tick::Recommended(outcome) => {
                tracing::info!(?outcome, "추천 끝");
                idle.reset();
                Duration::ZERO
            }
            Tick::Idle => idle.next_wait(),
            Tick::GpuBusy { free } => {
                tracing::info!(
                    free_mib = ?free,
                    min_mib = MIN_FREE_MIB,
                    "남은 VRAM이 모자라거나 읽지 못했다. 작업을 가져가지 않고 기다린다"
                );
                options.retry
            }
            Tick::ComfyDown => {
                tracing::warn!("ComfyUI가 꺼져 있다. 작업을 가져가지 않고 기다린다");
                options.retry
            }
            Tick::ApiDown(reason) => {
                tracing::warn!(%reason, "API에 닿지 않는다");
                options.retry
            }
        };
        // select!: 먼저 끝나는 쪽을 따른다. 쉬는 중에 멈추라는 신호가 오면 바로 빠져나간다
        if tick == Tick::Idle {
            // 할 일이 없으면 쉬는 동안 새 작업 신호를 기다린다. 신호가 오면 바로 다시 묻는다
            tokio::select! {
                signalled = signal.wait(wait) => {
                    if signalled {
                        tracing::info!("새 작업 신호를 받았다");
                        // 새 작업이 생겼으니 이어서 요청이 올 수 있다. 짧은 간격부터 다시
                        idle.reset();
                    }
                }
                _ = stop.changed() => {}
            }
        } else {
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = stop.changed() => {}
            }
        }
    }
    if warm {
        unload(comfy).await;
    }
    tracing::info!("워커를 멈춘다");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn fast() -> LoopOptions {
        LoopOptions {
            idle: Duration::from_secs(10),
            max_idle: Duration::from_secs(10),
            retry: Duration::from_secs(10),
            photo: PhotoOptions {
                poll: Duration::from_millis(5),
                timeout: Duration::from_secs(5),
            },
            // 닿지 않는 주소. 가짜 API에 토큰 경로가 없으면(404) 신호 없이 쉰다
            pubsub_url: "http://127.0.0.1:9".into(),
            signal_gap: Duration::from_millis(20),
            token_max_age: Duration::from_secs(50 * 60),
        }
    }

    // claim이 `claim`으로 답하는 가짜 API (결과 올리기도 받는다)
    async fn fake_api(
        claim: ResponseTemplate,
        expected_claims: impl Into<wiremock::Times>,
    ) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/claim"))
            .respond_with(claim)
            .expect(expected_claims)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path_regex("/complete$"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;
        server
    }

    fn a_job() -> ResponseTemplate {
        a_job_of("front")
    }

    fn a_job_of(view: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "preview_id": "Ab3dE6gH9k",
            "view": view,
            "input": { "shape": "single", "size": null, "wrapping": "kraft",
                       "items": [{ "flower": "rose", "color": "red", "stems": 1 }] },
            "seed": 7, "attempt": 1,
            "flowers": [{ "flower_en": "rose", "color_en": "red", "role": "main", "stems": 1 }],
            "wrapping_en": "brown kraft paper",
            "areas": {
                "form": "sleeve", "paper": [50, 300, 950, 700], "ribbon": [600, 400, 760, 600],
                "flowers": [{ "flower": "rose", "color": "red", "area": [100, 400, 250, 600] }],
                "bare": []
            }
        }))
    }

    // 켜져 있고 사진화까지 해 주는 가짜 ComfyUI. /free는 아무렇게나 불려도 된다
    async fn comfy_up() -> MockServer {
        comfy_with_free(ResponseTemplate::new(200), 0..).await
    }

    // /free가 `free`로 답하고, 정확히 `times`번 불려야 하는 가짜 ComfyUI
    // impl Into<Times>: 숫자(1)든 범위(0..)든 Times로 바꿀 수 있는 값이면 받는다
    async fn comfy_with_free(
        free: ResponseTemplate,
        times: impl Into<wiremock::Times>,
    ) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/free"))
            .respond_with(free)
            .expect(times)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/system_stats"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/upload/image"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "name": "g.png" })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/prompt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "prompt_id": "p1" })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex("^/history/"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "p1": {
                "status": { "status_str": "success", "completed": true },
                "outputs": { "16": { "images": [{ "filename": "a.png", "subfolder": "", "type": "output" }] } }
            } })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/view"))
            // 워커가 JPEG로 바꿀 수 있는 진짜 PNG
            .respond_with(ResponseTemplate::new(200).set_body_bytes(crate::jpeg::test_png(4, 4)))
            .mount(&server)
            .await;
        server
    }

    fn comfy_down() -> comfy::Client {
        comfy::Client::new("http://127.0.0.1:9")
    }

    // ---- 할 일이 없을 때 쉬는 시간 ----

    fn backoff() -> IdleBackoff {
        IdleBackoff::new(Duration::from_secs(10), Duration::from_secs(15 * 60))
    }

    #[test]
    fn idle_waits_double_from_the_start() {
        let mut idle = backoff();
        let waits: Vec<u64> = (0..4).map(|_| idle.next_wait().as_secs()).collect();
        assert_eq!(waits, [10, 20, 40, 80]);
    }

    #[test]
    fn idle_waits_stop_growing_at_the_max() {
        let mut idle = backoff();
        // 10 → 20 → … → 640 → 900(15분, 1280 대신) → 900
        let waits: Vec<u64> = (0..9).map(|_| idle.next_wait().as_secs()).collect();
        assert_eq!(waits, [10, 20, 40, 80, 160, 320, 640, 900, 900]);
    }

    #[test]
    fn after_a_job_the_wait_starts_over() {
        let mut idle = backoff();
        for _ in 0..5 {
            idle.next_wait();
        }
        idle.reset();
        assert_eq!(idle.next_wait(), Duration::from_secs(10));
    }

    #[tokio::test]
    async fn with_comfyui_down_no_job_is_taken() {
        // 가져가면 시도 횟수만 쓰고 실패한다
        let api = fake_api(a_job(), 0).await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy_down(),
            &fast().photo,
            None,
            VramCheck::Off,
        )
        .await;
        assert_eq!(tick, Tick::ComfyDown);
    }

    #[tokio::test]
    async fn with_nothing_to_do_it_is_idle() {
        let api = fake_api(ResponseTemplate::new(204), 1).await;
        // 사진을 만들지 않았으니 비울 것도 없다
        let comfy = comfy_with_free(ResponseTemplate::new(200), 0).await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            None,
            VramCheck::Off,
        )
        .await;
        assert_eq!(tick, Tick::Idle);
    }

    #[tokio::test]
    async fn a_job_is_taken_and_processed() {
        let api = fake_api(a_job(), 1).await;
        // 끝나면 모델을 내려 VRAM을 다른 프로그램에 돌려준다
        let comfy = comfy_with_free(ResponseTemplate::new(200), 1).await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            None,
            VramCheck::Off,
        )
        .await;
        assert_eq!(tick, Tick::Processed(Outcome::Done { photo_seed: 7 }));
    }

    #[tokio::test]
    async fn an_unreachable_api_is_reported() {
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new("http://127.0.0.1:9", "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            None,
            VramCheck::Off,
        )
        .await;
        assert!(matches!(tick, Tick::ApiDown(_)), "{tick:?}");
    }

    #[tokio::test]
    async fn already_told_to_stop_it_does_nothing() {
        let api = fake_api(a_job(), 0).await;
        let comfy = comfy_up().await;
        let (_send, stop) = watch::channel(true);
        run(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            None,
            &fast(),
            stop,
        )
        .await;
    }

    #[tokio::test]
    async fn a_stop_during_the_idle_wait_ends_it_at_once() {
        // 할 일이 없어 10초 쉬는 중이라도 바로 멈춘다
        let api = fake_api(ResponseTemplate::new(204), 1).await;
        let comfy = comfy_up().await;
        let (send, stop) = watch::channel(false);
        let started = std::time::Instant::now();
        let api_client = ApiClient::new(api.uri(), "t");
        let comfy_client = comfy::Client::new(comfy.uri());
        let options = fast();
        let running = run(&api_client, &comfy_client, None, &options, stop);
        let stopper = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            send.send(true).unwrap();
        };
        tokio::join!(running, stopper);
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "{:?}",
            started.elapsed()
        );
    }

    // ---- 남은 VRAM 확인 ----

    #[tokio::test]
    async fn with_the_gpu_busy_no_job_is_taken() {
        // 다른 프로그램이 GPU를 쓰는 중에 잰 값. 작업을 가져가면 사진이 실패하거나 그 프로그램이 끊긴다
        let api = fake_api(a_job(), 0).await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            None,
            VramCheck::Read(Some(2899)),
        )
        .await;
        assert_eq!(tick, Tick::GpuBusy { free: Some(2899) });
    }

    #[tokio::test]
    async fn with_unreadable_vram_no_job_is_taken() {
        let api = fake_api(a_job(), 0).await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            None,
            VramCheck::Read(None),
        )
        .await;
        assert_eq!(tick, Tick::GpuBusy { free: None });
    }

    #[tokio::test]
    async fn with_enough_vram_a_job_is_taken() {
        let api = fake_api(a_job(), 1).await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            None,
            VramCheck::Read(Some(7467)),
        )
        .await;
        assert_eq!(tick, Tick::Processed(Outcome::Done { photo_seed: 7 }));
    }

    #[tokio::test]
    async fn a_failing_free_does_not_change_the_outcome() {
        // 사진은 이미 올렸으니 비우기 실패는 경고만 남긴다
        let api = fake_api(a_job(), 1).await;
        let comfy = comfy_with_free(ResponseTemplate::new(500), 1).await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            None,
            VramCheck::Off,
        )
        .await;
        assert_eq!(tick, Tick::Processed(Outcome::Done { photo_seed: 7 }));
    }

    #[tokio::test]
    async fn an_idle_worker_claims_right_away_when_signalled() {
        // 할 일은 늘 없다(204). 신호가 없으면 10초 쉬는 동안 claim은 1번뿐이다
        let api = fake_api(ResponseTemplate::new(204), 2..).await;
        Mock::given(method("POST"))
            .and(path("/api/worker/pubsub-token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "access_token": "sub-tok",
                "subscription": "projects/p/subscriptions/posy-worker"
            })))
            .mount(&api)
            .await;
        // 가짜 Pub/Sub: 묻기만 하면 신호가 있다
        Mock::given(method("POST"))
            .and(path_regex(":pull$"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "receivedMessages": [
                { "ackId": "a", "message": { "attributes": { "kind": "new_job" } } }
            ] })),
            )
            .mount(&api)
            .await;
        Mock::given(method("POST"))
            .and(path_regex(":acknowledge$"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .mount(&api)
            .await;
        let options = LoopOptions {
            pubsub_url: api.uri(),
            ..fast()
        };
        let (send, stop) = watch::channel(false);
        let api_client = ApiClient::new(api.uri(), "t");
        let comfy_client = comfy_up().await;
        let comfy_client = comfy::Client::new(comfy_client.uri());

        let running = run(&api_client, &comfy_client, None, &options, stop);
        let stopper = async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            send.send(true).unwrap();
        };
        tokio::join!(running, stopper);
        // fake_api의 claim mock은 expect(2..): 서버가 사라질 때 2번 이상 불렸는지 확인한다
    }

    // ---- 작은 사진 이어 만들기 (Phase 46). 네 장이 잇달아 오므로 그동안은 모델을 내리지 않는다 ----

    // 가져간 작업이 `claim`일 때 한 바퀴. 모델 내리기(/free)가 정확히 `frees`번 불려야 한다
    async fn tick_with(claim: ResponseTemplate, vram: VramCheck, frees: u64) -> Tick {
        let api = fake_api(claim, 1).await;
        // 각도 사진의 재료인 정면 사진
        Mock::given(method("GET"))
            .and(path("/api/previews/Ab3dE6gH9k/photo"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes([0xff, 0xd8, 0xff]))
            .mount(&api)
            .await;
        let comfy = comfy_with_free(ResponseTemplate::new(200), frees).await;
        tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            None,
            vram,
        )
        .await
    }

    const DONE: Outcome = Outcome::Done { photo_seed: 7 };

    #[tokio::test]
    async fn a_draft_leaves_the_model_loaded_for_the_next_one() {
        let first = tick_with(a_job_of("draft"), VramCheck::Read(Some(7_000)), 0).await;
        assert_eq!(first, Tick::Drafted(DONE));
        // 우리 모델이 올라가 있어 남은 VRAM이 적지만, 이어서 만든다
        let next = tick_with(a_job_of("draft"), VramCheck::Warm, 0).await;
        assert_eq!(next, Tick::Drafted(DONE));
    }

    #[tokio::test]
    async fn when_no_draft_follows_the_model_is_unloaded() {
        let tick = tick_with(ResponseTemplate::new(204), VramCheck::Warm, 1).await;
        assert_eq!(tick, Tick::Idle);
        let tick = tick_with(ResponseTemplate::new(500), VramCheck::Warm, 1).await;
        assert!(matches!(tick, Tick::ApiDown(_)), "{tick:?}");
    }

    #[tokio::test]
    async fn a_big_photo_after_drafts_uses_the_loaded_model() {
        // 같은 모델이라 내렸다 다시 올리지 않는다. 다 만들면 평소처럼 내린다
        let tick = tick_with(a_job_of("front"), VramCheck::Warm, 1).await;
        assert_eq!(tick, Tick::Processed(DONE));
    }

    #[tokio::test]
    async fn a_side_view_after_drafts_starts_on_an_empty_card() {
        // 각도 사진은 다른 모델이다. 만들기 전에 한 번, 만든 뒤에 한 번 내린다
        let tick = tick_with(a_job_of("left"), VramCheck::Warm, 2).await;
        assert_eq!(tick, Tick::Processed(DONE));
    }

    #[tokio::test]
    async fn a_recommendation_after_drafts_starts_on_an_empty_card() {
        let api = fake_api(a_job_of("draft"), 0).await;
        mount_recommend_claim(&api, a_recommend_job(), 1).await;
        let llm = ollama_up().await;
        let comfy = comfy_with_free(ResponseTemplate::new(200), 1).await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            Some(&recommender(&llm.uri())),
            VramCheck::Warm,
        )
        .await;
        assert_eq!(
            tick,
            Tick::Recommended(RecommendOutcome::Done { answer_no: 1 })
        );
    }

    #[tokio::test]
    async fn four_drafts_in_a_row_unload_the_model_once() {
        let api = MockServer::start().await;
        let claim = || Mock::given(method("POST")).and(path("/api/worker/jobs/claim"));
        // 네 번은 작은 사진, 그 뒤로는 할 일이 없다
        claim()
            .respond_with(a_job_of("draft"))
            .up_to_n_times(4)
            .expect(4)
            .mount(&api)
            .await;
        claim()
            .respond_with(ResponseTemplate::new(204))
            .mount(&api)
            .await;
        Mock::given(method("POST"))
            .and(path_regex("/complete$"))
            .respond_with(ResponseTemplate::new(200))
            .expect(4)
            .mount(&api)
            .await;
        let comfy = comfy_with_free(ResponseTemplate::new(200), 1).await;
        let (send, stop) = watch::channel(false);
        let (api_client, comfy_client) = (
            ApiClient::new(api.uri(), "t"),
            comfy::Client::new(comfy.uri()),
        );
        let options = fast();
        let running = run(&api_client, &comfy_client, None, &options, stop);
        let stopper = async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            send.send(true).unwrap();
        };
        tokio::join!(running, stopper);
    }

    // ---- 추천 작업 (Phase 32) ----

    async fn mount_recommend_claim(api: &MockServer, claim: ResponseTemplate, expected: u64) {
        Mock::given(method("POST"))
            .and(path("/api/worker/recommend/claim"))
            .respond_with(claim)
            .expect(expected)
            .mount(api)
            .await;
        Mock::given(method("POST"))
            .and(path_regex("^/api/worker/recommend/.+/complete$"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "done" })))
            .mount(api)
            .await;
    }

    fn a_recommend_job() -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "id": "Rc3dE6gH9k", "request": "장미", "attempt": 1, "system": "sys",
            "budget": null, "month": 12,
            "catalog": serde_json::to_value(recommend::fixtures::catalog()).unwrap()
        }))
    }

    // 켜져 있고 장미 5송이를 답하는 가짜 Ollama
    async fn ollama_up() -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "version": "x" })))
            .mount(&server)
            .await;
        Mock::given(method("POST")).and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "message": { "role": "assistant", "content":
                    r#"{"shape":"round","size":"s","wrapping":"kraft","items":[{"flower":"rose","color":"red","stems":5}],"reason":"r"}"# },
                "total_duration": 1_000_000_000u64
            })))
            .mount(&server).await;
        server
    }

    fn recommender(uri: &str) -> Recommender {
        Recommender {
            ollama: OllamaClient::new(uri, Duration::from_secs(5)),
            model: "m".into(),
        }
    }

    #[tokio::test]
    async fn a_recommend_job_comes_before_a_photo_job() {
        let api = fake_api(a_job(), 0).await; // 사진 작업은 묻지도 않는다
        mount_recommend_claim(&api, a_recommend_job(), 1).await;
        let llm = ollama_up().await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            Some(&recommender(&llm.uri())),
            VramCheck::Off,
        )
        .await;
        assert_eq!(
            tick,
            Tick::Recommended(RecommendOutcome::Done { answer_no: 1 })
        );
    }

    #[tokio::test]
    async fn with_no_recommend_job_the_photo_job_is_done() {
        let api = fake_api(a_job(), 1).await;
        mount_recommend_claim(&api, ResponseTemplate::new(204), 1).await;
        let llm = ollama_up().await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            Some(&recommender(&llm.uri())),
            VramCheck::Off,
        )
        .await;
        assert_eq!(tick, Tick::Processed(Outcome::Done { photo_seed: 7 }));
    }

    #[tokio::test]
    async fn with_ollama_down_recommend_jobs_wait_and_photos_go_on() {
        let api = fake_api(a_job(), 1).await;
        mount_recommend_claim(&api, a_recommend_job(), 0).await; // 가져가면 시도 횟수만 쓴다
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            Some(&recommender("http://127.0.0.1:9")),
            VramCheck::Off,
        )
        .await;
        assert_eq!(tick, Tick::Processed(Outcome::Done { photo_seed: 7 }));
    }

    #[tokio::test]
    async fn with_vram_enough_for_a_photo_but_not_for_a_recommend_only_photos_go_on() {
        // 6,500MiB: 사진(6,144) 기준은 넘고 추천(6,800) 기준은 못 넘는다
        let api = fake_api(a_job(), 1).await;
        mount_recommend_claim(&api, a_recommend_job(), 0).await;
        let llm = ollama_up().await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            Some(&recommender(&llm.uri())),
            VramCheck::Read(Some(6_500)),
        )
        .await;
        assert_eq!(tick, Tick::Processed(Outcome::Done { photo_seed: 7 }));
    }

    #[tokio::test]
    async fn with_enough_vram_a_recommend_job_is_taken() {
        let api = fake_api(a_job(), 0).await;
        mount_recommend_claim(&api, a_recommend_job(), 1).await;
        let llm = ollama_up().await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
            Some(&recommender(&llm.uri())),
            VramCheck::Read(Some(7_400)),
        )
        .await;
        assert_eq!(
            tick,
            Tick::Recommended(RecommendOutcome::Done { answer_no: 1 })
        );
    }
}

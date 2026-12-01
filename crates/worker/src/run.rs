//! 반복 실행: ComfyUI가 켜져 있으면 작업을 하나 가져와 처리하고, 할 일이 없으면 쉰다.
//! 멈추라는 신호(Ctrl+C)가 오면 하던 작업은 마치고 멈춘다.

use std::time::Duration;

use tokio::sync::watch;

use crate::api::ApiClient;
use crate::process::{Outcome, PhotoOptions, process_job};

#[derive(Debug, Clone)]
pub struct LoopOptions {
    /// 할 일이 없을 때 쉬는 시간
    pub idle: Duration,
    /// ComfyUI나 API에 닿지 않을 때 쉬는 시간
    pub retry: Duration,
    pub photo: PhotoOptions,
}

impl Default for LoopOptions {
    fn default() -> Self {
        Self {
            idle: Duration::from_secs(10),
            retry: Duration::from_secs(30),
            photo: PhotoOptions::default(),
        }
    }
}

/// 한 바퀴의 결과
#[derive(Debug, Clone, PartialEq)]
pub enum Tick {
    /// ComfyUI가 꺼져 있어 작업을 가져가지 않았다 (게임 중 등. 시도 횟수를 낭비하지 않게)
    ComfyDown,
    /// 할 일이 없다
    Idle,
    Processed(Outcome),
    /// API에 닿지 않았다
    ApiDown(String),
}

/// 한 바퀴: ComfyUI 확인 → 작업 가져오기 → 처리
pub async fn tick(api: &ApiClient, comfy: &comfy::Client, photo: &PhotoOptions) -> Tick {
    if !comfy.is_up().await {
        return Tick::ComfyDown;
    }
    let job = match api.claim().await {
        Ok(Some(job)) => job,
        Ok(None) => return Tick::Idle,
        Err(e) => return Tick::ApiDown(e.to_string()),
    };
    tracing::info!(preview = %job.preview_id, attempt = job.attempt, "사진화 시작");
    match process_job(api, comfy, &job, photo).await {
        Ok(outcome) => Tick::Processed(outcome),
        Err(e) => Tick::ApiDown(e.to_string()),
    }
}

/// `stop`이 true가 될 때까지 반복한다. 쉬는 동안에는 바로 멈추고, 작업 중이면 마친 뒤 멈춘다
// watch::Receiver: 값 하나를 여러 곳이 지켜보는 채널. main이 Ctrl+C를 받으면 true를 보낸다
pub async fn run(
    api: &ApiClient,
    comfy: &comfy::Client,
    options: &LoopOptions,
    mut stop: watch::Receiver<bool>,
) {
    while !*stop.borrow() {
        let tick = tick(api, comfy, &options.photo).await;
        let wait = match &tick {
            // 하나 끝냈으면 쉬지 않고 다음 작업을 본다
            Tick::Processed(outcome) => {
                tracing::info!(?outcome, "작업 끝");
                Duration::ZERO
            }
            Tick::Idle => options.idle,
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
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = stop.changed() => {}
        }
    }
    tracing::info!("워커를 멈춘다");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1];

    fn fast() -> LoopOptions {
        LoopOptions {
            idle: Duration::from_secs(10),
            retry: Duration::from_secs(10),
            photo: PhotoOptions {
                poll: Duration::from_millis(5),
                timeout: Duration::from_secs(5),
            },
        }
    }

    // claim이 `claim`으로 답하는 가짜 API (밑그림·결과 올리기도 받는다)
    async fn fake_api(claim: ResponseTemplate, expected_claims: u64) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/worker/jobs/claim"))
            .respond_with(claim)
            .expect(expected_claims)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex("guide.png$"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(PNG))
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
        ResponseTemplate::new(200).set_body_json(json!({
            "preview_id": "Ab3dE6gH9k",
            "input": { "shape": "single", "size": null, "wrapping": "kraft",
                       "items": [{ "flower": "rose", "color": "red", "stems": 1 }] },
            "seed": 7, "attempt": 1,
            "guide_url": "/api/previews/Ab3dE6gH9k/guide.png",
            "flowers": [{ "flower_en": "rose", "color_en": "red", "role": "main", "stems": 1 }],
            "wrapping_en": "brown kraft paper"
        }))
    }

    // 켜져 있고 사진화까지 해 주는 가짜 ComfyUI
    async fn comfy_up() -> MockServer {
        let server = MockServer::start().await;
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
            .respond_with(ResponseTemplate::new(200).set_body_bytes(PNG))
            .mount(&server)
            .await;
        server
    }

    fn comfy_down() -> comfy::Client {
        comfy::Client::new("http://127.0.0.1:9")
    }

    #[tokio::test]
    async fn with_comfyui_down_no_job_is_taken() {
        // 가져가면 시도 횟수만 쓰고 실패한다
        let api = fake_api(a_job(), 0).await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy_down(),
            &fast().photo,
        )
        .await;
        assert_eq!(tick, Tick::ComfyDown);
    }

    #[tokio::test]
    async fn with_nothing_to_do_it_is_idle() {
        let api = fake_api(ResponseTemplate::new(204), 1).await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
        )
        .await;
        assert_eq!(tick, Tick::Idle);
    }

    #[tokio::test]
    async fn a_job_is_taken_and_processed() {
        let api = fake_api(a_job(), 1).await;
        let comfy = comfy_up().await;
        let tick = tick(
            &ApiClient::new(api.uri(), "t"),
            &comfy::Client::new(comfy.uri()),
            &fast().photo,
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
        let running = run(&api_client, &comfy_client, &options, stop);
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
}

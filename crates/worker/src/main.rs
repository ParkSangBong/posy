//! 워커 실행 파일. `just worker`로 실행한다.
//!
//! 환경 변수: WORKER_TOKEN(필수, API와 같은 값), API_URL(기본 http://127.0.0.1:8080),
//! COMFY_URL(기본 http://127.0.0.1:8188, 맥에서는 데스크톱으로 가는 SSH 터널)

use std::error::Error;

use tokio::sync::watch;
use worker::api::ApiClient;
use worker::run::{LoopOptions, run};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt::init();

    let token = std::env::var("WORKER_TOKEN").map_err(|_| "WORKER_TOKEN이 없다")?;
    let api_url = std::env::var("API_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into());
    let comfy_url = std::env::var("COMFY_URL").unwrap_or_else(|_| "http://127.0.0.1:8188".into());

    // Ctrl+C를 받으면 true를 보낸다. run은 하던 작업을 마치고 멈춘다
    let (send_stop, stop) = watch::channel(false);
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            tracing::info!("멈추라는 신호를 받았다. 하던 작업을 마치고 멈춘다");
            let _ = send_stop.send(true);
        }
    });

    tracing::info!(%api_url, %comfy_url, "워커 시작");
    run(
        &ApiClient::new(api_url, token),
        &comfy::Client::new(comfy_url),
        &LoopOptions::default(),
        stop,
    )
    .await;
    Ok(())
}

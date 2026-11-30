//! 로컬 DB에 마이그레이션을 적용하고 시드 CSV와 꽃 재료 목록(assets/manifest.json)을 넣는다.
//! `just seed`로 실행한다.
//!
//! 사용법: seed [시드 폴더]  (기본: crates/db/seed)

use std::path::PathBuf;
use std::process::ExitCode;

use db::seed::{load_assets, load_seed};
use sqlx::PgPool;

// #[tokio::main]: async fn main을 실제로 돌릴 비동기 실행기를 만들어 준다.
// main이 Err를 돌려주면 Rust는 에러를 디버그 형식으로 출력해서 읽기 어렵다.
// 그래서 일은 run()에 맡기고, 에러면 사람이 읽을 메시지({e})만 출력하고 실패 코드로 끝낸다
#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("시드 적재 실패: {e}");
            ExitCode::FAILURE
        }
    }
}

// Box<dyn Error>: "어떤 종류든 에러 하나". 여러 라이브러리의 에러를 `?`로 그대로 올려보낼 수 있다.
// 실행 파일에서는 에러 종류를 나눠 처리할 일이 없어서 이렇게 받는다
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL이 없다. `just seed`로 실행하거나 .env.example을 참고하자")?;
    let dir = match std::env::args().nth(1) {
        Some(arg) => PathBuf::from(arg),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("seed"),
    };

    let pool = PgPool::connect(&url).await?;
    // migrations/의 SQL 중 아직 적용하지 않은 것만 차례로 적용한다
    sqlx::migrate!().run(&pool).await?;
    load_seed(&pool, &dir).await?;
    // 재료 목록 파일이 있으면 재료 정보도 넣는다 (재료를 만들기 전에는 파일이 없어 0개)
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/manifest.json");
    let assets = load_assets(&pool, &manifest).await?;

    println!("시드 적재 완료: {} (꽃 재료 {assets}개)", dir.display());
    Ok(())
}

//! 꽃 재료 일괄 생성. `just assets`로 실행한다.
//!
//! 사용법: generate_assets [--variants N] [--only 꽃 또는 꽃/색] [--dry-run]
//! 재료 번호는 정면 1·2, 비스듬 3·4, 봉오리 5. --variants N이면 N번까지만 만든다(기본 5, 꽃마다 있는 만큼).
//! 데스크톱 ComfyUI(기본 http://127.0.0.1:8188, SSH 터널)가 켜져 있어야 한다. COMFY_URL로 바꿀 수 있다.

use std::path::PathBuf;
use std::process::ExitCode;

use assets::batch::{load_specs, plan_jobs, run_batch, select_specs, views_for};
use assets::generate::GenerateOptions;
use assets::manifest::Manifest;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("재료 생성 실패: {e}");
            ExitCode::FAILURE
        }
    }
}

struct Args {
    variants: u32,
    only: Option<String>,
    dry_run: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        variants: 5,
        only: None,
        dry_run: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--variants" => {
                let value = it.next().ok_or("--variants 뒤에 숫자가 필요하다")?;
                args.variants = value
                    .parse()
                    .map_err(|_| format!("--variants {value}: 숫자가 아니다"))?;
            }
            "--only" => args.only = Some(it.next().ok_or("--only 뒤에 꽃 또는 꽃/색이 필요하다")?),
            "--dry-run" => args.dry_run = true,
            other => return Err(format!("알 수 없는 옵션: {other}")),
        }
    }
    Ok(args)
}

// 성공하면 Ok(실패 없이 끝났나)
async fn run() -> Result<bool, Box<dyn std::error::Error>> {
    let args = parse_args()?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let seed_dir = root.join("crates/db/seed");
    let assets_dir = root.join("assets");

    let specs = select_specs(load_specs(&seed_dir)?, args.only.as_deref());
    let manifest = Manifest::load(&assets_dir.join("manifest.json"))?;
    let jobs = plan_jobs(&specs, args.variants, &manifest, &assets_dir);
    // 꽃마다 방향 수가 달라서(정면만 2장, 비스듬·봉오리까지 5장) 꽃별로 더한다
    let total: usize = specs
        .iter()
        .map(|s| views_for(&s.flower_slug).len().min(args.variants as usize))
        .sum();
    println!(
        "재료 {}가지, {}번까지 {}장 중 할 일 {}개 (이미 있는 것 {}개)",
        specs.len(),
        args.variants,
        total,
        jobs.len(),
        total - jobs.len()
    );

    if args.dry_run {
        for job in &jobs {
            println!("  {} {:?} (seed {})", job.file, job.view, job.seed);
        }
        return Ok(true);
    }

    let url = std::env::var("COMFY_URL").unwrap_or_else(|_| "http://127.0.0.1:8188".into());
    let client = comfy::Client::new(url);
    let report = run_batch(
        &client,
        &jobs,
        &assets_dir,
        &GenerateOptions::default(),
        |line| {
            println!("{line}");
        },
    )
    .await?;

    println!(
        "\n만든 재료 {}개, 실패 {}개",
        report.made.len(),
        report.failed.len()
    );
    for (file, reason) in &report.failed {
        println!("  실패: {file}: {reason}");
    }
    if let Some(reason) = &report.stopped {
        println!("멈춤: {reason}");
    }
    Ok(report.failed.is_empty() && report.stopped.is_none())
}

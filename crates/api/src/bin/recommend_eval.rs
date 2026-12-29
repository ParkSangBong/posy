//! 추천 평가(Phase 30): 고정 질문 20개를 Ollama 모델에 묻고 채점한다. 답에 고칠 점이 있으면 다시 묻는다(Phase 31).
//! `just recommend-eval <모델> [모델…]`로 실행한다. Ollama는 데스크톱 GPU에서 켜고 SSH 터널로 맥의 11434에 잇는다.
//! 카탈로그는 DATABASE_URL에서 읽는다(`just recommend-eval`은 레포 시드만 넣은 평가용 DB posy_eval을 쓴다). 결과표는 target/recommend-eval/<모델>.md에 쓴다.

use std::process::ExitCode;
use std::time::Duration;

use api::catalog::{load_catalog, load_catalog_view};
use api::recommend::eval::{
    HOLDOUT_QUESTIONS, PARENT_QUESTIONS, QUESTIONS, Row, parse_questions, render_report, summarize,
};
use api::recommend::offer::catalogs_for;
use api::recommend::ollama::OllamaClient;
use api::recommend::parse::{ParseError, Recommendation};
use api::recommend::prompt::system_prompt;
use api::recommend::recommend;
use api::recommend::score::score;
use bouquet_core::input::BouquetInput;
use bouquet_core::price::price_range;
use sqlx::PgPool;

/// 질문 하나를 기다리는 최대 시간. 8GB GPU에서 모델을 처음 올릴 때 오래 걸린다
const TIMEOUT: Duration = Duration::from_secs(180);
/// validate의 제철 검사에 넘기는 달. 제철은 점수에 쓰지 않아서 고정해 둔다(같은 입력이면 같은 결과)
const MONTH: u8 = 12;
const USAGE: &str = "사용법: just recommend-eval [--holdout | --parents] <모델> [모델…] (예: just recommend-eval qwen3-vl:8b-instruct)";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("평가 실패: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut models: Vec<String> = std::env::args().skip(1).collect();
    // 첫 인자로 질문 묶음을 고른다(없으면 고정 질문). 결과 파일 이름 뒤에 묶음 이름을 붙인다
    let (file, suffix) = match models.first().map(String::as_str) {
        Some("--holdout") => (HOLDOUT_QUESTIONS, "-holdout"),
        Some("--parents") => (PARENT_QUESTIONS, "-parents"),
        _ => (QUESTIONS, ""),
    };
    if !suffix.is_empty() {
        models.remove(0);
    }
    if models.is_empty() {
        return Err(USAGE.into());
    }
    let db_url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL이 없다")?;
    let ollama_url =
        std::env::var("OLLAMA_URL").unwrap_or_else(|_| "http://127.0.0.1:11434".to_string());

    let pool = PgPool::connect(&db_url).await?;
    let view = load_catalog_view(&pool).await?;
    let catalog = load_catalog(&pool).await?;
    let questions = parse_questions(file)?;
    let client = OllamaClient::new(&ollama_url, TIMEOUT);
    std::fs::create_dir_all("target/recommend-eval")?;

    for model in &models {
        println!("== {model}");
        let mut rows = Vec::new();
        for q in &questions {
            // 운영과 똑같이 요청에 맞춘 꽃 목록으로 묻고 채점한다
            let (view, catalog) = catalogs_for(&q.request, &view, &catalog);
            let system = system_prompt(&view, &catalog.prices, MONTH);
            // 묻지 못한 것(연결 실패, 시간 초과)도 그 질문의 형식 실패로 치고 다음 질문으로 넘어간다
            // 이유 칸에는 묻지 못한 이유를 그대로 쓴다(JSON 모양 오류와 헷갈리지 않게)
            let (answer, duration_ms, attempts, failure) = match recommend(
                &client,
                model,
                &system,
                &q.request,
                q.expect.budget_won,
                &catalog,
                MONTH,
            )
            .await
            {
                Ok(o) => (o.answer, Some(o.duration_ms), Some(o.attempts), None),
                Err(e) => (Err(ParseError::NoJson), None, None, Some(e.to_string())),
            };
            let s = score(&answer, &q.expect, &catalog, MONTH);
            let row = Row {
                id: q.id.clone(),
                request: q.request.clone(),
                score: s,
                bouquet: answer
                    .as_ref()
                    .map(|r| bouquet_text(&r.input))
                    .unwrap_or_default(),
                price: answer
                    .as_ref()
                    .ok()
                    .and_then(|r| price_range(&r.input, &catalog.prices)),
                duration_ms,
                attempts,
                note: failure.unwrap_or_else(|| note(&answer)),
            };
            println!("{} {}", row.id, row.note);
            rows.push(row);
        }
        let scores: Vec<_> = rows.iter().map(|r| r.score).collect();
        let report = render_report(model, &rows, &summarize(&scores));
        // 모델 이름의 ':'와 '/'는 파일 이름에 쓰지 않는다
        let path = format!(
            "target/recommend-eval/{}{suffix}.md",
            model.replace([':', '/'], "_")
        );
        std::fs::write(&path, &report)?;
        // 결과표 앞부분(합계 여섯 줄과 다시 물음)만 화면에 보여 준다
        for line in report.lines().take(9) {
            println!("{line}");
        }
        println!("결과표: {path}");
    }
    Ok(())
}

// "round s kraft: rose/red×5, gypsophila/white×3"
fn bouquet_text(input: &BouquetInput) -> String {
    let word = |v: serde_json::Value| v.as_str().unwrap_or("-").to_string();
    let items: Vec<String> = input
        .items
        .iter()
        .map(|i| format!("{}/{}×{}", i.flower, i.color, i.stems))
        .collect();
    format!(
        "{} {} {}: {}",
        word(serde_json::json!(input.shape)),
        word(serde_json::json!(input.size)),
        input.wrapping,
        items.join(", ")
    )
}

fn note(answer: &Result<Recommendation, ParseError>) -> String {
    match answer {
        Ok(r) => r.reason.clone(),
        Err(e) => e.to_string(),
    }
}

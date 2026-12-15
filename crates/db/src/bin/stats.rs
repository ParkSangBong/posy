//! 운영자 사용 통계(Phase 29): 최근 N일(기본 14일)의 한국 날짜별 미리보기·사진 숫자를 표로 보여 준다.
//! `just stats [일수]`로 실행한다. 운영 DB는 README의 "사용 통계 보기" 순서를 따른다.
//!
//! 사용법: stats [일수(1~365)]

use std::process::ExitCode;

use db::stats::{daily_stats, render_table};
use sqlx::PgPool;

const DEFAULT_DAYS: u32 = 14;
const USAGE: &str = "사용법: just stats [일수(1~365)]";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(table) => {
            print!("{table}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("통계 실패: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<String, Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    // 인자는 없거나(기본 14일) 숫자 하나. 숫자가 아니거나 남으면 사용법을 알려 준다
    let days = match (args.next(), args.next()) {
        (None, _) => DEFAULT_DAYS,
        (Some(days), None) => days.parse().map_err(|_| USAGE)?,
        (Some(_), Some(_)) => return Err(USAGE.into()),
    };
    let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL이 없다")?;

    let pool = PgPool::connect(&url).await?;
    // "now": PostgreSQL이 지금 시각으로 읽는다
    Ok(render_table(&daily_stats(&pool, days, "now").await?))
}

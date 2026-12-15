//! 운영자 삭제(Phase 26): 미리보기 하나와 그 사진(모든 각도)을 지우고 삭제 기록(deletions)을 남긴다.
//! `just delete-preview <id> "<이유>"`로 실행한다. 운영 DB에서 지울 때는 README의 "삭제 요청 처리" 순서를 따른다.
//!
//! 사용법: delete_preview <미리보기 id> <이유>

use std::process::ExitCode;

use db::delete::delete_preview;
use sqlx::PgPool;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(id) => {
            println!("삭제 완료: {id}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("삭제 실패: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<String, Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    // 인자가 정확히 두 개(id, 이유)일 때만 진행한다. 모자라거나 남으면 사용법을 알려 준다
    let (Some(id), Some(reason), None) = (args.next(), args.next(), args.next()) else {
        return Err("사용법: just delete-preview <미리보기 id> \"<이유>\"".into());
    };
    let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL이 없다")?;

    let pool = PgPool::connect(&url).await?;
    delete_preview(&pool, &id, &reason).await?;
    Ok(id)
}

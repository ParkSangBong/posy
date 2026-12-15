//! 운영자 삭제(Phase 26): 이용자가 공유 링크를 보내 삭제를 요청하면 미리보기와 사진을 지우고, 지웠다는 기록을 남긴다.
//! API에는 열지 않는다. 로그인이 없어 요청한 사람을 확인할 수 없어서, 운영자가 `just delete-preview`로만 실행한다.

use sqlx::PgPool;

/// 삭제가 실패한 이유
#[derive(Debug, thiserror::Error)]
pub enum DeleteError {
    #[error("삭제 이유가 비어 있다. 짧게라도 적는다(예: \"이용자 요청\")")]
    EmptyReason,
    #[error("미리보기 {0}이(가) 없다. id가 틀렸거나 이미 지웠다")]
    NotFound(String),
    #[error("DB 오류: {0}")]
    Db(#[from] sqlx::Error),
}

/// 미리보기 하나와 그 사진(모든 각도)을 지우고, `deletions`에 id·이유·시각을 남긴다.
/// 셋을 한 트랜잭션으로 묶어서, 지웠는데 기록이 없거나 기록만 남는 일이 없다
pub async fn delete_preview(pool: &PgPool, id: &str, reason: &str) -> Result<(), DeleteError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(DeleteError::EmptyReason);
    }

    let mut tx = pool.begin().await?;
    // 사진 작업이 미리보기를 참조(외래 키)하므로 사진부터 지운다
    sqlx::query("DELETE FROM photo_jobs WHERE preview_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // rows_affected(): 이 쿼리로 바뀐(여기서는 지워진) 줄 수
    let deleted = sqlx::query("DELETE FROM previews WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if deleted == 0 {
        // commit() 없이 돌아가면 tx가 사라지면서 위의 삭제도 모두 되돌려진다(롤백)
        return Err(DeleteError::NotFound(id.to_owned()));
    }
    sqlx::query("INSERT INTO deletions (preview_id, reason) VALUES ($1, $2)")
        .bind(id)
        .bind(reason)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

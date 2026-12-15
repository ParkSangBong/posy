//! posy의 데이터베이스 계층: 마이그레이션, 시드 데이터 적재, DB 테스트.
//!
//! 도메인 로직은 `bouquet-core`에 두고, 이 크레이트는 PostgreSQL과 주고받는 일만 한다.

pub mod delete;
pub mod seed;
pub mod stats;

use sqlx::PgPool;
use sqlx::migrate::MigrateError;

/// migrations/의 SQL 중 아직 적용하지 않은 것만 차례로 적용한다. 이미 다 적용했으면 아무것도 하지 않는다.
/// 시드 프로그램과 API(켜질 때)가 함께 쓴다
pub async fn migrate(pool: &PgPool) -> Result<(), MigrateError> {
    // migrate!(): 컴파일할 때 migrations/의 SQL을 바이너리에 넣는다(실행 이미지에 SQL 파일이 없어도 된다).
    // PostgreSQL에서는 DB 잠금(advisory lock)을 잡고 적용해서, 인스턴스 두 대가 함께 켜져도 한 번만 적용된다
    sqlx::migrate!().run(pool).await
}

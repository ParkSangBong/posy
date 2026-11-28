//! posy의 데이터베이스 계층: 마이그레이션, 시드 데이터 적재, DB 테스트.
//!
//! 도메인 로직은 `bouquet-core`에 두고, 이 크레이트는 PostgreSQL과 주고받는 일만 한다.

pub mod seed;

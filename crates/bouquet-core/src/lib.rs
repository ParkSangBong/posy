//! posy의 도메인 로직: 입력 유효성 검사, 가격 계산, 꽃다발 레이아웃 엔진.
//!
//! 파일·네트워크·DB 같은 I/O를 하지 않는 순수 로직만 둔다.

pub mod catalog;
pub mod input;
pub mod layout;
pub mod rng;
pub mod validate;

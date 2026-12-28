//! posy의 도메인 로직: 입력 유효성 검사, 꽃다발 레이아웃 엔진, 예상 가격 범위.
//!
//! 파일·네트워크·DB 같은 I/O를 하지 않는 순수 로직만 둔다.

pub mod areas;
pub mod catalog;
pub mod form;
pub mod gather;
pub mod input;
pub mod layout;
pub mod price;
pub mod rng;
pub mod validate;

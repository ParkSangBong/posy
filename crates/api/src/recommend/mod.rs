//! 꽃다발 추천(Phase 30): 사용자가 쓴 한 문장을 오픈 LLM에 보내 posy 입력(`BouquetInput`)으로 받는다.
//! 프롬프트 만들기·응답 파싱·채점은 I/O 없는 순수 함수로 두고, LLM 호출은 따로 둔다.
//!
//! 폴더 모듈: `recommend/mod.rs`가 이 모듈의 본문이고, 같은 폴더의 파일을 `pub mod 이름;`으로 하위 모듈로 붙인다
//! (`recommend/prompt.rs` → `crate::recommend::prompt`).

pub mod eval;
pub mod fix;
pub mod ollama;
pub mod parse;
pub mod prompt;
pub mod score;

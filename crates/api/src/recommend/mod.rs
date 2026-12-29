//! 꽃다발 추천(Phase 30): 사용자가 쓴 한 문장을 오픈 LLM에 보내 posy 입력(`BouquetInput`)으로 받는다.
//! 프롬프트 만들기·응답 파싱·채점은 I/O 없는 순수 함수로 두고, LLM 호출은 따로 둔다.
//! Ollama 대화·파싱·고칠 점·고쳐 묻기 반복은 워커도 쓰도록 `recommend` 크레이트로 옮겼다(Phase 32).
//!
//! 폴더 모듈: `recommend/mod.rs`가 이 모듈의 본문이고, 같은 폴더의 파일을 `pub mod 이름;`으로 하위 모듈로 붙인다
//! (`recommend/prompt.rs` → `crate::recommend::prompt`).

pub mod eval;
pub mod http;
pub mod mixes;
pub mod offer;
pub mod prompt;
pub mod queue;
pub mod reason;
pub mod score;

// 옮긴 것들을 예전 경로(`crate::recommend::parse` 등)로도 쓸 수 있게 다시 내보낸다.
// 이 모듈 이름도 recommend라, 앞에 ::를 붙여 "바깥 크레이트 recommend"임을 밝힌다
pub use ::recommend::budget::budget_from_request;
pub use ::recommend::leave_out::is_left_out;
pub use ::recommend::memorial::allows_white_carnation;
pub use ::recommend::{MAX_RETRIES, Outcome, fix, ollama, parse, recommend};

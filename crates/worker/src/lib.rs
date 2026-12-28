//! 데스크톱 AI 워커. API에서 사진화 작업을 가져와 밑그림을 ComfyUI의 Qwen으로 사진처럼 바꾸고,
//! 사진을 올리거나 실패를 알린다. 데스크톱을 인터넷에 열지 않는 풀 방식이다(ADR-0002, ADR-0004).

pub mod api;
pub mod front_prompt;
pub mod gpu;
pub mod job;
pub mod jpeg;
pub mod process;
pub mod prompt;
pub mod pubsub;
pub mod recommend;
pub mod run;
pub mod workflow;

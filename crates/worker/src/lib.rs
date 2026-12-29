//! 데스크톱 AI 워커. API에서 사진 작업을 가져와 ComfyUI로 꽃다발 사진을 만들고(정면은 FLUX 3, 각도는 Qwen),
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

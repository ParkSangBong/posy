//! 꽃 재료(한 송이 이미지) 생성 도구. 데스크톱 ComfyUI의 Qwen-Image-Edit-2511로 흰 캔버스에
//! 꽃 한 송이를 그리게 하고, BiRefNet으로 배경을 지운 뒤, 색을 검사해 assets/에 저장한다.

pub mod batch;
pub mod generate;
pub mod image_ops;
pub mod manifest;
pub mod prompt;
pub mod workflow;

// cfg(test): 테스트를 빌드할 때만 들어가는 모듈
#[cfg(test)]
mod test_support;

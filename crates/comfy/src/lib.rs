//! ComfyUI HTTP 클라이언트. 데스크톱의 ComfyUI에 이미지를 올리고, 작업(워크플로)을 넣고,
//! 끝나면 결과 이미지를 받아 온다. 꽃 재료 생성 도구(assets)와 Phase 6의 AI 워커가 함께 쓴다.
//!
//! ComfyUI는 127.0.0.1에만 열려 있고, 맥에서는 SSH 터널(Tailscale)로 접속한다.

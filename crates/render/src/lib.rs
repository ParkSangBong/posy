//! 장면(Scene) → 밑그림 PNG. 꽃 재료 이미지를 장면대로 합성하고 포장지·리본·줄기를 그린다.
//! 장면 → SVG 문자열 → PNG(resvg) 순서라, 중간 SVG를 브라우저로 열어 확인할 수 있다.
//! 같은 장면이면 항상 같은 PNG가 나온다(결정적).

pub mod areas;
pub mod assets;
pub mod frame;
pub mod label;
pub mod png;
pub mod svg;
pub mod wrap;

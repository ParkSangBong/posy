//! 사용자가 고른 꽃다발 구성.
//! 웹이 JSON으로 보내고 DB에도 JSON으로 저장한다. 값은 소문자 snake_case("one_side", "m").

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 꽃다발 모양
// rename_all: Rust 이름(OneSide)을 JSON 이름("one_side")으로 바꾸는 규칙
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Round,
    OneSide,
    Natural,
    /// 한 송이. 크기를 고르지 않는다
    Single,
}

/// 꽃다발 크기. 한 송이 모양에서는 고르지 않는다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    S,
    M,
    L,
}

/// 꽃 한 종류(꽃 + 색)와 송이 수
// deny_unknown_fields: 모르는 필드가 오면 에러. 웹의 오타("colour")를 조용히 넘기지 않는다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ItemInput {
    pub flower: String,
    pub color: String,
    // u16: 0 이상의 정수만 담는 타입. 음수 송이 수는 타입 단계에서 불가능하다
    pub stems: u16,
}

// TS: 같은 모양의 TypeScript 타입을 만들어 준다(ts-rs). serde 규칙(rename_all, tag)도 그대로 따른다.
// export: `cargo test` 때 .ts 파일로 써 낸다(위치는 .cargo/config.toml의 TS_RS_EXPORT_DIR)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct BouquetInput {
    pub shape: Shape,
    // Option: 한 송이 모양이면 None
    pub size: Option<Size>,
    pub wrapping: String,
    pub items: Vec<ItemInput>,
}

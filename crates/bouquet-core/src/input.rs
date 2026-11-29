//! 사용자가 고른 꽃다발 구성.

/// 꽃다발 모양
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Round,
    OneSide,
    Natural,
    /// 한 송이. 크기를 고르지 않는다
    Single,
}

/// 꽃다발 크기. 한 송이 모양에서는 고르지 않는다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    S,
    M,
    L,
}

/// 꽃 한 종류(꽃 + 색)와 송이 수
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInput {
    pub flower: String,
    pub color: String,
    // u16: 0 이상의 정수만 담는 타입. 음수 송이 수는 타입 단계에서 불가능하다
    pub stems: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BouquetInput {
    pub shape: Shape,
    // Option: 한 송이 모양이면 None
    pub size: Option<Size>,
    pub wrapping: String,
    pub items: Vec<ItemInput>,
}

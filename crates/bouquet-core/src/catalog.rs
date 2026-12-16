//! 검사·레이아웃·예상 가격 계산에 필요한 꽃 카탈로그. DB를 읽는 쪽(api)이 만들어서 넘겨준다.
//! core는 DB를 모르고 이 구조체만 본다.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::price::FlowerPrice;

/// 꽃다발 안에서 꽃이 맡는 역할. 레이아웃 배치 방식과 송이 수 세기가 달라진다.
// #[derive(...)]: 자주 쓰는 기능을 자동으로 만들어 준다.
// Debug = {:?} 출력, Clone = 복사, Copy = 대입할 때 값이 그대로 복사됨(작은 값만),
// PartialEq/Eq = == 비교
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// 주인공 꽃 (장미, 튤립)
    Main,
    /// 사이를 채우는 작은 꽃 (안개꽃)
    Filler,
    /// 잎 (유칼립투스). 송이 수에 세지 않는다
    Greenery,
}

/// 꽃말 문화권
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Culture {
    Kr,
    West,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorSpec {
    pub slug: String,
    /// 이 색에만 붙은 주의 꽃말이 있는 문화권 (예: 노란 장미는 한국에서 "질투, 이별")
    pub caution_in: Vec<Culture>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowerSpec {
    pub slug: String,
    pub role: Role,
    /// 꽃다발 안에서 한 줄기가 차지하는 크기(mm). 주인공 꽃은 꽃송이 지름,
    /// 필러는 한 줄기 덩어리(안개꽃 약 45mm), 잎은 잎 줄기 길이
    pub head_size_mm: u16,
    pub available_months: Vec<u8>,
    pub colors: Vec<ColorSpec>,
    /// 꽃 전체에 붙은 주의 꽃말이 있는 문화권 (예: 수국은 한국에서 "진심, 변덕")
    pub caution_in: Vec<Culture>,
}

/// 송이 수 범위를 찾는 열쇠. 한 송이 모양은 크기를 고르지 않아서 Single을 따로 둔다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeCode {
    Single,
    S,
    M,
    L,
}

/// 크기별 송이 수 범위. 절대 범위 밖은 에러, 권장 범위 밖은 경고
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeSpec {
    pub code: SizeCode,
    pub stems_hard_min: u16,
    pub stems_recommended_min: u16,
    pub stems_recommended_max: u16,
    pub stems_hard_max: u16,
}

// Serialize/Deserialize: 워커가 추천 답을 검사하려고 API에서 JSON으로 받는다(Phase 32)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub flowers: Vec<FlowerSpec>,
    pub wrappings: Vec<String>,
    pub sizes: Vec<SizeSpec>,
    /// 꽃 도매가 (예상 가격 계산용)
    pub prices: Vec<FlowerPrice>,
}

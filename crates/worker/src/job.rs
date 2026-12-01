//! API가 내주는 사진화 작업 (`POST /api/worker/jobs/claim`의 응답).

use bouquet_core::input::BouquetInput;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Job {
    pub preview_id: String,
    pub input: BouquetInput,
    pub seed: u32,
    /// 이번이 몇 번째 시도인가 (1부터)
    pub attempt: i16,
    /// 밑그림 주소 (API 기준 경로, 예: /api/previews/{id}/guide.png)
    pub guide_url: String,
    /// 꽃 줄마다 영어 이름과 송이 수
    pub flowers: Vec<JobFlower>,
    /// 포장지 영어 이름 (예: "brown kraft paper")
    pub wrapping_en: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct JobFlower {
    pub flower_en: String,
    pub color_en: String,
    /// "main" | "filler" | "greenery"
    pub role: String,
    pub stems: u16,
}

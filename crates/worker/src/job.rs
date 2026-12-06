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
    /// 어느 각도의 사진인가. 예전 API는 보내지 않으니 없으면 정면
    #[serde(default)]
    pub view: View,
}

/// 사진의 각도. 정면은 밑그림을, 왼쪽·오른쪽은 정면 사진을 다시 그린다
// enum: 정해진 값 중 하나. rename_all이 JSON의 "left"를 View::Left로 읽고, 모르는 글자는 읽기 오류가 된다.
// Default + #[default]: 값이 없을 때 쓸 기본값(Front)
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Front,
    Left,
    Right,
}

impl View {
    /// API 주소(`?view=`)와 프롬프트에 쓰는 이름
    pub fn as_str(self) -> &'static str {
        match self {
            View::Front => "front",
            View::Left => "left",
            View::Right => "right",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct JobFlower {
    pub flower_en: String,
    pub color_en: String,
    /// "main" | "filler" | "greenery"
    pub role: String,
    pub stems: u16,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn job_json(view: Option<&str>) -> serde_json::Value {
        let mut job = json!({
            "preview_id": "Ab3dE6gH9k",
            "input": {
                "shape": "round", "size": "m", "wrapping": "kraft",
                "items": [{ "flower": "rose", "color": "red", "stems": 10 }]
            },
            "seed": 7,
            "attempt": 1,
            "guide_url": "/api/previews/Ab3dE6gH9k/guide.png",
            "flowers": [{ "flower_en": "rose", "color_en": "red", "role": "main", "stems": 10 }],
            "wrapping_en": "brown kraft paper"
        });
        if let Some(view) = view {
            job["view"] = json!(view);
        }
        job
    }

    #[test]
    fn a_job_without_a_view_is_the_front_photo() {
        // 예전 API는 view를 보내지 않는다
        let job: Job = serde_json::from_value(job_json(None)).unwrap();
        assert_eq!(job.view, View::Front);
    }

    #[test]
    fn a_job_names_its_view() {
        let job: Job = serde_json::from_value(job_json(Some("left"))).unwrap();
        assert_eq!(job.view, View::Left);
        assert_eq!(job.view.as_str(), "left");
    }
}

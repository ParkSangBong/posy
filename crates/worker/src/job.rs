//! API가 내주는 사진화 작업 (`POST /api/worker/jobs/claim`의 응답).

use bouquet_core::areas::Areas;
use bouquet_core::catalog::Catalog;
use bouquet_core::input::BouquetInput;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Job {
    pub preview_id: String,
    pub input: BouquetInput,
    pub seed: u32,
    /// 이번이 몇 번째 시도인가 (1부터)
    pub attempt: i16,
    /// 꽃 줄마다 영어 이름과 송이 수
    pub flowers: Vec<JobFlower>,
    /// 포장지 영어 이름 (예: "brown kraft paper")
    pub wrapping_en: String,
    /// 어느 각도의 사진인가. 예전 API는 보내지 않으니 없으면 정면
    #[serde(default)]
    pub view: View,
    /// 꽃마다의 자리 표. 예전 API의 작업이나 예전 엔진의 미리보기에는 없다
    pub areas: Option<Areas>,
}

/// 사진의 각도. 정면은 글과 자리 표로 새로 그리고, 왼쪽·오른쪽은 정면 사진을 다시 그린다.
/// Draft는 모양 고르는 화면에 보여 줄 작은 정면 사진이다
// enum: 정해진 값 중 하나. rename_all이 JSON의 "left"를 View::Left로 읽고, 모르는 글자는 읽기 오류가 된다.
// Default + #[default]: 값이 없을 때 쓸 기본값(Front)
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Front,
    Left,
    Right,
    Draft,
}

impl View {
    /// API 주소(`?view=`)와 프롬프트에 쓰는 이름
    pub fn as_str(self) -> &'static str {
        match self {
            View::Front => "front",
            View::Left => "left",
            View::Right => "right",
            View::Draft => "draft",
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
    use bouquet_core::form::Form;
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
            // 밑그림을 받던 예전 워커가 쓰는 칸. API가 아직 보내지만 읽지 않고 지나간다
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
    fn a_small_photo_for_the_shape_screen_is_a_draft() {
        let job: Job = serde_json::from_value(job_json(Some("draft"))).unwrap();
        assert_eq!(job.view, View::Draft);
        assert_eq!(job.view.as_str(), "draft");
    }

    #[test]
    fn a_job_without_a_view_is_the_front_photo() {
        // 예전 API는 view를 보내지 않는다
        let job: Job = serde_json::from_value(job_json(None)).unwrap();
        assert_eq!(job.view, View::Front);
    }

    #[test]
    fn a_job_may_carry_the_place_of_every_flower() {
        let mut json = job_json(None);
        // 예전 API는 자리 표를 보내지 않는다
        assert_eq!(
            serde_json::from_value::<Job>(json.clone()).unwrap().areas,
            None
        );
        json["areas"] = json!({
            "form": "from_above", "paper": [0, 0, 1000, 1000], "ribbon": null,
            "flowers": [{ "flower": "rose", "color": "red", "area": [300, 400, 420, 550] }],
            "bare": [[100, 100, 200, 225]]
        });
        let areas = serde_json::from_value::<Job>(json).unwrap().areas.unwrap();
        assert_eq!(areas.form, Form::FromAbove);
        assert_eq!(areas.flowers[0].area, [300, 400, 420, 550]);
    }

    #[test]
    fn a_job_names_its_view() {
        let job: Job = serde_json::from_value(job_json(Some("left"))).unwrap();
        assert_eq!(job.view, View::Left);
        assert_eq!(job.view.as_str(), "left");
    }
}

/// API가 내주는 추천 작업 (`POST /api/worker/recommend/claim`의 응답, Phase 32)
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RecommendJob {
    pub id: String,
    /// 사용자가 쓴 한 문장
    pub request: String,
    /// 이번이 몇 번째 시도인가 (1부터)
    pub attempt: i16,
    /// API가 만든 시스템 프롬프트 (꽃·꽃말·가격)
    pub system: String,
    /// 문장에서 꺼낸 예산. 없으면 None (고쳐 묻기가 예산 초과를 보지 않는다)
    pub budget: Option<u32>,
    /// 한국 시간 이번 달 (제철 검사)
    pub month: u8,
    /// 고칠 점 찾기용 카탈로그
    pub catalog: Catalog,
}

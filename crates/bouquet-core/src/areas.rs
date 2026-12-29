//! 사진 AI에 알려 줄 자리 표. API가 장면에서 뽑아(`render::areas`) 사진 작업과 함께 보내고,
//! 워커가 글로 바꾼다. 두 쪽이 같은 모양을 쓰도록 여기에 둔다.

use serde::{Deserialize, Serialize};

use crate::form::Form;

/// 그림의 가로와 세로를 각각 1000으로 본 네모: [위, 왼쪽, 아래, 오른쪽].
/// 순서와 범위는 FLUX 3의 자리 표(bbox) 형식을 따른다
// type: 이미 있는 타입에 붙이는 별명. [u16; 4]는 u16 네 개짜리 고정 길이 배열이다
pub type Area = [u16; 4];

/// 꽃다발 하나의 자리 표
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Areas {
    /// 종이를 어떻게 감쌌는지. 설명 글을 고르는 데 쓴다
    pub form: Form,
    pub paper: Area,
    /// 리본이나 끈. 위에서 내려다본 꽃다발에는 보이지 않아 없다
    pub ribbon: Option<Area>,
    /// 꽃 한 송이마다 하나. 장면의 순서(뒤 → 앞) 그대로다
    pub flowers: Vec<FlowerArea>,
    /// 종이만 보여야 하는 곳. 알려 주지 않으면 AI가 여기에 꽃을 더 그렸다
    pub bare: Vec<Area>,
}

/// 꽃 한 송이(또는 잎 한 줄기)의 자리
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowerArea {
    pub flower: String,
    pub color: String,
    pub area: Area,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_api_and_the_worker_agree_on_this_json() {
        // API와 워커는 따로 배포한다. 이 모양이 바뀌면 한쪽만 새 버전일 때 자리를 읽지 못한다
        let areas = Areas {
            form: Form::TallBack,
            paper: [50, 100, 950, 900],
            ribbon: None,
            flowers: vec![FlowerArea {
                flower: "rose".into(),
                color: "light_pink".into(),
                area: [200, 300, 320, 450],
            }],
            bare: vec![[100, 400, 200, 525]],
        };
        let saved = json!({
            "form": "tall_back",
            "paper": [50, 100, 950, 900],
            "ribbon": null,
            "flowers": [{ "flower": "rose", "color": "light_pink", "area": [200, 300, 320, 450] }],
            "bare": [[100, 400, 200, 525]]
        });
        assert_eq!(serde_json::to_value(&areas).unwrap(), saved);
        assert_eq!(serde_json::from_value::<Areas>(saved).unwrap(), areas);
    }
}

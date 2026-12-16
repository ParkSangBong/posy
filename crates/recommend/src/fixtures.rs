//! 테스트용 작은 카탈로그와 답 (lib.rs의 `fixtures` 설명 참고)

use bouquet_core::catalog::{Catalog, ColorSpec, Culture, FlowerSpec, Role, SizeCode, SizeSpec};
use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
use bouquet_core::price::FlowerPrice;

use crate::parse::{ParseError, Recommendation};

// 장미(빨강, 노랑=한국 주의)와 안개꽃, S 크기, 크라프트 포장지, 둘 다 꽃값 있음
pub fn catalog() -> Catalog {
    let color = |slug: &str, caution_in: Vec<Culture>| ColorSpec {
        slug: slug.into(),
        caution_in,
    };
    Catalog {
        flowers: vec![
            FlowerSpec {
                slug: "rose".into(),
                role: Role::Main,
                head_size_mm: 70,
                available_months: (1..=12).collect(),
                colors: vec![color("red", vec![]), color("yellow", vec![Culture::Kr])],
                caution_in: vec![],
            },
            FlowerSpec {
                slug: "gypsophila".into(),
                role: Role::Filler,
                head_size_mm: 45,
                available_months: (1..=12).collect(),
                colors: vec![color("white", vec![])],
                caution_in: vec![],
            },
        ],
        wrappings: vec!["kraft".into()],
        sizes: vec![SizeSpec {
            code: SizeCode::S,
            stems_hard_min: 3,
            stems_recommended_min: 5,
            stems_recommended_max: 10,
            stems_hard_max: 15,
        }],
        prices: vec![
            FlowerPrice {
                flower: "rose".into(),
                won_per_bunch: 10_000,
                stems_per_bunch: 10,
            },
            FlowerPrice {
                flower: "gypsophila".into(),
                won_per_bunch: 8_000,
                stems_per_bunch: 10,
            },
        ],
    }
}

// 꽃 한 종류로 만든 S 크기 둥근 꽃다발 추천
pub fn answer(flower: &str, color: &str, stems: u16) -> Result<Recommendation, ParseError> {
    Ok(Recommendation {
        input: BouquetInput {
            shape: Shape::Round,
            size: Some(Size::S),
            wrapping: "kraft".into(),
            items: vec![ItemInput {
                flower: flower.into(),
                color: color.into(),
                stems,
            }],
        },
        reason: String::new(),
    })
}

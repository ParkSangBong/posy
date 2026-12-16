//! 예상 가격 범위. 꽃 도매가(aT 화훼공판장 평균 경매가)에 꽃집 몫과 포장·제작비를 더해 어림한다.
//! 꽃집·지역·시기마다 값이 달라서 한 값이 아니라 범위로 내놓는다. 배율·손질비·포장비는
//! 공식 자료가 없는 가정이다(ADR-0016).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::input::{BouquetInput, Shape, Size};

/// 꽃 한 종류의 도매가 (DB `flower_prices`)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowerPrice {
    pub flower: String,
    /// 한 단(속)의 평균 경매가(원)
    pub won_per_bunch: u32,
    /// 한 단의 송이 수. 0이 아니다(DB CHECK)
    pub stems_per_bunch: u16,
}

/// 예상 가격 범위(원). 최저는 1,000원 아래를 버리고 최고는 1,000원 단위로 올린다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PriceRange {
    pub min_won: u32,
    pub max_won: u32,
}

/// 꽃집이 도매가에 곱하는 배율 (최저, 최고)
pub const MARKUP: (u32, u32) = (2, 3);
/// 송이마다 더하는 손질·수고비(원) (최저, 최고). 배율만 쓰면 프리지아처럼 도매가가 싼 꽃이 너무 싸게 나온다
pub const PER_STEM_WON: (u32, u32) = (1_000, 1_500);

/// 크기별 포장·제작비(원) (최저, 최고). 크기가 없으면(검사를 통과한 입력에는 없다) 모른다
pub fn wrapping_fee(shape: Shape, size: Option<Size>) -> Option<(u32, u32)> {
    // validate의 송이 수 검사처럼 (모양, 크기) 조합을 모두 따진다
    match (shape, size) {
        (Shape::Single, _) => Some((2_000, 4_000)),
        (_, Some(Size::S)) => Some((3_000, 6_000)),
        (_, Some(Size::M)) => Some((5_000, 10_000)),
        (_, Some(Size::L)) => Some((8_000, 15_000)),
        (_, None) => None,
    }
}

/// 꽃 한 송이의 꽃집 값(원) (최저, 최고): 한 송이 도매가 × 배율 + 손질비.
/// 추천 프롬프트에도 같은 값을 보여 줘서 가격 공식이 한곳에만 있다
pub fn stem_price(price: &FlowerPrice) -> (u32, u32) {
    let per_bunch = u32::from(price.stems_per_bunch);
    // 한 송이 도매가(원). 정수 나눗셈은 버림이라 절반을 더해 반올림한다
    let wholesale = (price.won_per_bunch + per_bunch / 2) / per_bunch;
    (
        wholesale * MARKUP.0 + PER_STEM_WON.0,
        wholesale * MARKUP.1 + PER_STEM_WON.1,
    )
}

/// 고른 꽃다발의 예상 가격 범위. 꽃값이 없는 꽃이 하나라도 있으면 값을 지어내지 않고 None
pub fn price_range(input: &BouquetInput, prices: &[FlowerPrice]) -> Option<PriceRange> {
    // `?`는 Option에도 쓸 수 있다: None이면 이 함수도 그 자리에서 None을 돌려준다
    let (mut low, mut high) = wrapping_fee(input.shape, input.size)?;
    for item in &input.items {
        let price = prices.iter().find(|p| p.flower == item.flower)?;
        let (stem_low, stem_high) = stem_price(price);
        // u32::from: u16을 u32로 늘린다. 값이 잘릴 수 없는 변환이라 `as` 대신 쓴다
        let stems = u32::from(item.stems);
        low += stems * stem_low;
        high += stems * stem_high;
    }
    // 범위가 좁아지지 않게 최저는 버리고 최고는 올린다. div_ceil: 나눈 뒤 올림
    Some(PriceRange {
        min_won: low / 1_000 * 1_000,
        max_won: high.div_ceil(1_000) * 1_000,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::ItemInput;

    fn price(flower: &str, won_per_bunch: u32, stems_per_bunch: u16) -> FlowerPrice {
        FlowerPrice {
            flower: flower.to_string(),
            won_per_bunch,
            stems_per_bunch,
        }
    }

    // aT 2026 평균. "even"은 한 송이 500원이라 계산이 천 원에 딱 떨어지는 시험용 꽃이다
    fn prices() -> Vec<FlowerPrice> {
        vec![
            price("rose", 9_734, 10),        // 한 송이 973원
            price("gypsophila", 15_001, 20), // 750원
            price("lagurus", 3_747, 10),     // 375원 (374.7을 반올림)
            price("hydrangea", 3_438, 1),    // 3,438원 (20종 중 가장 비쌈)
            price("even", 500, 1),
        ]
    }

    fn bouquet(shape: Shape, size: Option<Size>, items: &[(&str, u16)]) -> BouquetInput {
        BouquetInput {
            shape,
            size,
            wrapping: "kraft".to_string(),
            items: items
                .iter()
                .map(|&(flower, stems)| ItemInput {
                    flower: flower.to_string(),
                    color: "red".to_string(),
                    stems,
                })
                .collect(),
        }
    }

    fn won(min_won: u32, max_won: u32) -> Option<PriceRange> {
        Some(PriceRange { min_won, max_won })
    }

    #[test]
    fn one_rose_uses_the_single_fee() {
        // 최저 973×2 + 1,000 + 2,000 = 4,946 → 4,000 / 최고 973×3 + 1,500 + 4,000 = 8,419 → 9,000
        let input = bouquet(Shape::Single, None, &[("rose", 1)]);
        assert_eq!(price_range(&input, &prices()), won(4_000, 9_000));
    }

    #[test]
    fn adds_every_item_including_greenery() {
        // 잎 소재(라그라스)도 돈이 들어서 센다. 송이 수 검사(잎 제외)와 다르다
        // 최저 5,000 + 7×2,946 + 3×2,500 + 3×1,750 = 38,372 / 최고 10,000 + 7×4,419 + 3×3,750 + 3×2,625 = 60,058
        let input = bouquet(
            Shape::Round,
            Some(Size::M),
            &[("rose", 7), ("gypsophila", 3), ("lagurus", 3)],
        );
        assert_eq!(price_range(&input, &prices()), won(38_000, 61_000));
    }

    #[test]
    fn size_changes_only_the_wrapping_fee() {
        // 500원짜리 10송이 = 꽃집 값 20,000~30,000원 + 크기별 포장비. 라운드·원사이드·내추럴은 값이 같다
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            for (size, expected) in [
                (Size::S, won(23_000, 36_000)),
                (Size::M, won(25_000, 40_000)),
                (Size::L, won(28_000, 45_000)),
            ] {
                let input = bouquet(shape, Some(size), &[("even", 10)]);
                assert_eq!(
                    price_range(&input, &prices()),
                    expected,
                    "{shape:?} {size:?}"
                );
            }
        }
    }

    #[test]
    fn exact_thousands_stay() {
        // 최저 500×2 + 1,000 + 2,000 = 4,000, 최고 500×3 + 1,500 + 4,000 = 7,000. 버리거나 올리지 않는다
        let input = bouquet(Shape::Single, None, &[("even", 1)]);
        assert_eq!(price_range(&input, &prices()), won(4_000, 7_000));
    }

    #[test]
    fn largest_bouquet() {
        // L 최대 50송이를 가장 비싼 수국으로: 최저 8,000 + 50×7,876 = 401,800 / 최고 15,000 + 50×11,814 = 605,700
        let input = bouquet(Shape::Round, Some(Size::L), &[("hydrangea", 50)]);
        assert_eq!(price_range(&input, &prices()), won(401_000, 606_000));
    }

    #[test]
    fn flower_without_a_price_hides_the_price() {
        // 꽃값이 없는 꽃(예: 숨긴 꽃)이 하나라도 있으면 값을 지어내지 않는다
        let input = bouquet(Shape::Round, Some(Size::M), &[("rose", 10), ("peony", 5)]);
        assert_eq!(price_range(&input, &prices()), None);
    }

    #[test]
    fn missing_size_hides_the_price() {
        // 검사를 통과한 입력에는 없지만, 크기가 없으면 포장비를 모르므로 None
        let input = bouquet(Shape::Round, None, &[("rose", 10)]);
        assert_eq!(price_range(&input, &prices()), None);
    }

    #[test]
    fn stem_price_is_wholesale_times_markup_plus_handling() {
        // 장미 한 송이 도매가 973원: 최저 973×2 + 1,000 = 2,946 / 최고 973×3 + 1,500 = 4,419
        assert_eq!(stem_price(&price("rose", 9_734, 10)), (2_946, 4_419));
        // 500원짜리: 2,000 / 3,000
        assert_eq!(stem_price(&price("even", 500, 1)), (2_000, 3_000));
    }

    #[test]
    fn stem_price_rounds_the_wholesale_price() {
        // 3,747원 ÷ 10송이 = 374.7 → 375원으로 반올림(price_range와 같다): 375×2 + 1,000 = 1,750 / 375×3 + 1,500 = 2,625
        assert_eq!(stem_price(&price("lagurus", 3_747, 10)), (1_750, 2_625));
        // 3,745 ÷ 10 = 374.5 → 375(절반은 올림), 3,744 ÷ 10 = 374.4 → 374
        assert_eq!(stem_price(&price("x", 3_745, 10)).0, 1_750);
        assert_eq!(stem_price(&price("x", 3_744, 10)).0, 1_748);
    }

    #[test]
    fn min_never_exceeds_max() {
        // 나중에 배율이나 손질비를 바꿔도 최저가 최고를 넘지 않는지 지킨다
        for (shape, size) in [
            (Shape::Single, None),
            (Shape::Round, Some(Size::S)),
            (Shape::Round, Some(Size::M)),
            (Shape::Round, Some(Size::L)),
        ] {
            let range = price_range(
                &bouquet(shape, size, &[("rose", 3), ("lagurus", 1)]),
                &prices(),
            )
            .unwrap();
            assert!(
                range.min_won <= range.max_won,
                "{shape:?} {size:?}: {range:?}"
            );
        }
    }
}

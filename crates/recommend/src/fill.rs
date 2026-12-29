//! 예산 채우기(Phase 44): 꽃과 색은 모델이 고르고, 송이 수는 코드가 예산에 맞게 늘린다.
//! 작은 모델은 예시의 송이 수를 베껴서, 예산이 5만 원이어도 2만 원대 꽃다발을 골랐다(ADR-0019).

use bouquet_core::catalog::{Catalog, Role, SizeCode};
use bouquet_core::input::{BouquetInput, Size};
use bouquet_core::price::price_range;

/// 고른 꽃의 비율을 지키며, 예상 가격의 최고값이 예산을 넘기 직전까지 한 송이씩 늘린다. 크기는 송이 수에 맞춰 키운다.
/// 한 송이 모양이거나 값을 모르는 꽃이 있으면 그대로 둔다
pub fn fill_budget(input: &BouquetInput, budget: u32, catalog: &Catalog) -> BouquetInput {
    let mut filled = input.clone();
    // while let: 패턴이 맞는 동안(다음 꽃다발이 Some인 동안) 되풀이한다
    while let Some(next) = one_more(&filled, input, catalog) {
        // is_none_or: 값을 모르거나(None) 예산을 넘으면 앞의 꽃다발에서 멈춘다
        if price_range(&next, &catalog.prices).is_none_or(|p| p.max_won > budget) {
            break;
        }
        filled = next;
    }
    filled
}

/// 고를 수 있는 크기, 작은 것부터
const SIZES: [(Size, SizeCode); 3] = [
    (Size::S, SizeCode::S),
    (Size::M, SizeCode::M),
    (Size::L, SizeCode::L),
];

// 처음 비율에 견줘 가장 덜 늘어난 꽃을 한 송이 더한 꽃다발. 크기가 없거나(한 송이 모양),
// 가장 큰 크기의 권장 송이 수를 넘으면 None
fn one_more(now: &BouquetInput, first: &BouquetInput, catalog: &Catalog) -> Option<BouquetInput> {
    let mut next = now.clone();
    let grown = |i: usize| f64::from(now.items[i].stems) / f64::from(first.items[i].stems);
    // min_by는 똑같이 작은 것이 여럿이면 앞의 것을 준다. 그래서 주인공 꽃(첫 줄)부터 늘어난다
    let least = (0..now.items.len()).min_by(|&a, &b| grown(a).total_cmp(&grown(b)))?;
    next.items[least].stems += 1;

    let is_leaf = |slug: &str| {
        let flower = catalog.flowers.iter().find(|f| f.slug == slug);
        flower.is_some_and(|f| f.role == Role::Greenery)
    };
    let counted = next.items.iter().filter(|i| !is_leaf(&i.flower));
    let total: u16 = counted.map(|i| i.stems).sum();
    // 지금 크기부터 시작해, 이 송이 수를 권장 범위에 담는 가장 작은 크기를 고른다
    let from = SIZES.iter().position(|(size, _)| now.size == Some(*size))?;
    let fits = |code: SizeCode| {
        let mut sizes = catalog.sizes.iter();
        sizes.any(|s| s.code == code && total <= s.stems_recommended_max)
    };
    let (size, _) = SIZES[from..].iter().find(|(_, code)| fits(*code))?;
    next.size = Some(*size);
    Some(next)
}

#[cfg(test)]
mod tests {
    use bouquet_core::catalog::{FlowerSpec, SizeSpec};
    use bouquet_core::input::{ItemInput, Shape};
    use bouquet_core::price::FlowerPrice;
    use bouquet_core::validate::validate;

    use super::*;
    use crate::fixtures;

    // fixtures의 카탈로그(장미 한 송이 최고 4,500원, 안개꽃 3,900원)에 M과 L 크기를 더한다
    fn catalog() -> Catalog {
        let mut catalog = fixtures::catalog();
        for (code, [hard_min, min, max, hard_max]) in [
            (SizeCode::M, [8, 11, 20, 30]),
            (SizeCode::L, [15, 21, 35, 50]),
        ] {
            catalog.sizes.push(SizeSpec {
                code,
                stems_hard_min: hard_min,
                stems_recommended_min: min,
                stems_recommended_max: max,
                stems_hard_max: hard_max,
            });
        }
        catalog
    }

    // 장미 3송이에 다른 꽃 1송이, S 크기
    fn three_roses_and(flower: &str, color: &str) -> BouquetInput {
        let mut input = fixtures::answer("rose", "red", 3).unwrap().input;
        input.items.push(ItemInput {
            flower: flower.into(),
            color: color.into(),
            stems: 1,
        });
        input
    }

    // (첫 꽃 송이 수, 둘째 꽃 송이 수, 크기)
    fn filled(input: &BouquetInput, budget: u32, catalog: &Catalog) -> (u16, u16, Option<Size>) {
        let out = fill_budget(input, budget, catalog);
        (out.items[0].stems, out.items[1].stems, out.size)
    }

    #[test]
    fn stems_grow_in_the_chosen_ratio_until_the_budget_is_used() {
        let input = three_roses_and("gypsophila", "white");
        // 장미 7 + 안개꽃 3 = 최고 49,200원. 한 송이 더하면 M이 되어 57,700원이다
        assert_eq!(filled(&input, 50_000, &catalog()), (7, 3, Some(Size::S)));
    }

    #[test]
    fn the_size_follows_the_number_of_stems() {
        let input = three_roses_and("gypsophila", "white");
        assert_eq!(filled(&input, 100_000, &catalog()), (15, 5, Some(Size::M)));
    }

    #[test]
    fn a_filled_bouquet_passes_the_checks_without_a_warning() {
        let input = three_roses_and("gypsophila", "white");
        for budget in (30_000..200_000).step_by(1_000) {
            let out = fill_budget(&input, budget, &catalog());
            let report = validate(&out, &catalog(), 12);
            assert!(report.errors.is_empty(), "{budget}: {report:?}");
            let price = price_range(&out, &catalog().prices).unwrap();
            assert!(price.max_won <= budget, "{budget}: {price:?}");
        }
    }

    #[test]
    fn it_stops_at_the_most_stems_a_big_bouquet_should_have() {
        let input = three_roses_and("gypsophila", "white");
        let (roses, sprigs, size) = filled(&input, 1_000_000, &catalog());
        assert_eq!((roses + sprigs, size), (35, Some(Size::L)));
    }

    #[test]
    fn a_bouquet_that_already_uses_the_budget_stays() {
        // 최고 23,400원. 장미를 한 송이 더하면 27,900원
        let input = three_roses_and("gypsophila", "white");
        for budget in [27_899, 23_400, 10_000] {
            assert_eq!(fill_budget(&input, budget, &catalog()), input, "{budget}");
        }
    }

    #[test]
    fn a_single_stem_gift_stays() {
        let mut input = fixtures::answer("rose", "red", 1).unwrap().input;
        (input.shape, input.size) = (Shape::Single, None);
        assert_eq!(fill_budget(&input, 50_000, &catalog()), input);
    }

    #[test]
    fn a_flower_without_a_price_stops_it() {
        let mut catalog = catalog();
        catalog.prices.retain(|p| p.flower != "gypsophila");
        let input = three_roses_and("gypsophila", "white");
        assert_eq!(fill_budget(&input, 50_000, &catalog), input);
    }

    #[test]
    fn leaves_grow_too_but_do_not_count_toward_the_size() {
        let mut catalog = catalog();
        catalog.flowers.push(FlowerSpec {
            slug: "lagurus".into(),
            role: Role::Greenery,
            ..catalog.flowers[0].clone()
        });
        catalog.prices.push(FlowerPrice {
            flower: "lagurus".into(),
            won_per_bunch: 10_000,
            stems_per_bunch: 10,
        });
        // 장미 9 + 라그라스 3: 모두 12줄기지만 송이 수로는 9라서 S다. 최고 60,000원
        let input = three_roses_and("lagurus", "red");
        assert_eq!(filled(&input, 60_000, &catalog), (9, 3, Some(Size::S)));
    }
}

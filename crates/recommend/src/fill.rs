//! 송이 수 맞추기(Phase 44): 꽃과 색은 모델이 고르고, 송이 수는 코드가 예산이나 손님이 말한 수에 맞춘다.
//! 작은 모델은 예시의 송이 수를 베껴서, 예산이 5만 원이어도 2만 원대를 고르고 열 송이라고 해도 세 송이를 골랐다(ADR-0019).

use bouquet_core::catalog::{Catalog, Role, SizeCode};
use bouquet_core::input::{BouquetInput, Shape, Size};
use bouquet_core::price::price_range;

/// 고른 꽃의 비율을 지키며, 예상 가격의 최고값이 예산을 넘기 직전까지 한 송이씩 늘린다. 크기는 송이 수에 맞춰 키운다.
/// 낱송이(한 송이 모양)를 골랐어도 예산으로 작은 꽃다발을 살 수 있으면 꽃다발로 바꾼다. 값을 모르는 꽃이 있으면 그대로 둔다
pub fn fill_budget(input: &BouquetInput, budget: u32, catalog: &Catalog) -> BouquetInput {
    // is_some_and: 값을 알고(Some) 예산 안일 때만 true
    let fits = |bouquet: &BouquetInput| {
        price_range(bouquet, &catalog.prices).is_some_and(|p| p.max_won <= budget)
    };
    let first = small_bouquet(input, catalog)
        .filter(fits)
        .unwrap_or_else(|| input.clone());
    let mut filled = first.clone();
    // while let: 패턴이 맞는 동안(다음 꽃다발이 Some인 동안) 되풀이한다
    while let Some(next) = one_more(&filled, &first, catalog) {
        if !fits(&next) {
            break;
        }
        filled = next;
    }
    filled
}

/// 손님이 말한 송이 수를 주인공 꽃(첫 번째 꽃)에 쓰고, 나머지는 고른 비율대로 따라가게 한다. 모양과 크기도 송이 수에 맞춘다.
/// 만들 수 있는 가장 많은 송이를 넘으면 곁들이는 꽃부터 줄이고, 그래도 넘으면 거기까지만 담는다
pub fn set_stems(input: &BouquetInput, stems: u16, catalog: &Catalog) -> BouquetInput {
    let mut next = input.clone();
    let (flowers, leaves) = flowers_and_leaves(input, catalog);
    // 잎만 고른 답에는 셀 송이가 없다. 그대로 두면 검사에서 걸린다
    let Some(&star) = flowers.first() else {
        return next;
    };
    let most = most_stems(catalog);
    // 모델이 0송이라고 답해도 나눌 수 있게 1송이로 본다
    let scale = f64::from(stems.min(most)) / f64::from(input.items[star].stems.max(1));
    for item in &mut next.items {
        item.stems = ((f64::from(item.stems) * scale).round() as u16).clamp(1, most);
    }
    for rows in [&flowers, &leaves] {
        while total(&next, rows) > most {
            // 곁들이는 것 가운데 가장 많은 것을 줄이고, 모두 한 송이면 주인공을 줄인다.
            // 종류가 너무 많아 줄일 것이 없으면 그대로 둔다. 검사에서 걸려 다시 묻는다
            let more = rows.iter().copied().filter(|&i| next.items[i].stems > 1);
            let Some(i) = more.max_by_key(|&i| (i != star, next.items[i].stems)) else {
                break;
            };
            next.items[i].stems -= 1;
        }
    }

    let total = total(&next, &flowers);
    let smallest = catalog.sizes.iter().find(|s| s.code == SizeCode::S);
    if smallest.is_some_and(|s| total < s.stems_hard_min) {
        (next.shape, next.size) = (Shape::Single, None);
    } else {
        if next.shape == Shape::Single {
            next.shape = Shape::Round;
        }
        // 권장 범위를 넘는 송이 수는 가장 큰 크기에 담는다
        next.size = size_for(total, 0, catalog).or(Some(Size::L));
    }
    next
}

/// 고를 수 있는 크기, 작은 것부터
const SIZES: [(Size, SizeCode); 3] = [
    (Size::S, SizeCode::S),
    (Size::M, SizeCode::M),
    (Size::L, SizeCode::L),
];

// 낱송이를 가장 작은 꽃다발로 바꾼 것. 낱송이가 아니면 None
fn small_bouquet(input: &BouquetInput, catalog: &Catalog) -> Option<BouquetInput> {
    let smallest = catalog.sizes.iter().find(|s| s.code == SizeCode::S)?;
    (input.shape == Shape::Single).then(|| set_stems(input, smallest.stems_hard_min, catalog))
}

// 처음 비율에 견줘 가장 덜 늘어난 꽃을 한 송이 더한 꽃다발. 크기가 없거나(한 송이 모양),
// 가장 큰 크기의 권장 송이 수를 넘거나, 잎이 너무 많아지면 None
fn one_more(now: &BouquetInput, first: &BouquetInput, catalog: &Catalog) -> Option<BouquetInput> {
    let mut next = now.clone();
    let grown = |i: usize| f64::from(now.items[i].stems) / f64::from(first.items[i].stems);
    // min_by는 똑같이 작은 것이 여럿이면 앞의 것을 준다. 그래서 주인공 꽃(첫 줄)부터 늘어난다
    let least = (0..now.items.len()).min_by(|&a, &b| grown(a).total_cmp(&grown(b)))?;
    next.items[least].stems = now.items[least].stems.saturating_add(1);
    let (flowers, leaves) = flowers_and_leaves(&next, catalog);
    // 잎은 크기를 정할 때 세지 않아서 따로 막는다. 막지 않으면 잎만 고른 답이 끝없이 늘어난다
    if total(&next, &leaves) > most_stems(catalog) {
        return None;
    }
    let from = SIZES.iter().position(|(size, _)| now.size == Some(*size))?;
    next.size = Some(size_for(total(&next, &flowers), from, catalog)?);
    Some(next)
}

// 이 송이 수를 권장 범위에 담는 가장 작은 크기. `from`번째 크기부터 본다
fn size_for(total: u16, from: usize, catalog: &Catalog) -> Option<Size> {
    let fits = |code: SizeCode| {
        let mut sizes = catalog.sizes.iter();
        sizes.any(|s| s.code == code && total <= s.stems_recommended_max)
    };
    let mut sizes = SIZES[from..].iter();
    sizes.find(|(_, code)| fits(*code)).map(|(size, _)| *size)
}

// 답의 몇 번째 줄이 꽃(주인공 꽃과 필러)이고 몇 번째 줄이 잎인가. 잎은 송이 수에 세지 않는다
fn flowers_and_leaves(input: &BouquetInput, catalog: &Catalog) -> (Vec<usize>, Vec<usize>) {
    let is_leaf = |slug: &str| {
        let flower = catalog.flowers.iter().find(|f| f.slug == slug);
        flower.is_some_and(|f| f.role == Role::Greenery)
    };
    // partition: 조건이 참인 것과 거짓인 것으로 나눠 목록 두 개를 만든다
    (0..input.items.len()).partition(|&i| !is_leaf(&input.items[i].flower))
}

// 그 줄들의 송이 수 합. 아주 큰 수면 넘치지 않고 u16의 최댓값에 멈춘다
fn total(input: &BouquetInput, rows: &[usize]) -> u16 {
    let stems = rows.iter().map(|&i| input.items[i].stems);
    stems.fold(0, u16::saturating_add)
}

// 만들 수 있는 가장 큰 꽃다발의 송이 수
fn most_stems(catalog: &Catalog) -> u16 {
    let most = catalog.sizes.iter().map(|s| s.stems_hard_max);
    most.fold(1, u16::max)
}

#[cfg(test)]
mod tests {
    use bouquet_core::catalog::{FlowerSpec, SizeSpec};
    use bouquet_core::input::ItemInput;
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
            (SizeCode::Single, [1, 1, 3, 3]),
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

    // 낱송이(한 송이 모양) 장미
    fn loose_roses(stems: u16) -> BouquetInput {
        let mut input = fixtures::answer("rose", "red", stems).unwrap().input;
        (input.shape, input.size) = (Shape::Single, None);
        input
    }

    #[test]
    fn loose_stems_become_a_bouquet_when_the_budget_allows_it() {
        // "꽃 한 송이도 사 본 적 없는데 … 오만원 정도요"에 모델이 장미 세 대(최고 18,000원)를 골랐다
        for stems in 1..=3 {
            let out = fill_budget(&loose_roses(stems), 50_000, &catalog());
            assert_eq!((out.shape, out.size), (Shape::Round, Some(Size::S)));
            // 장미 10송이는 최고 51,000원이다
            assert_eq!(out.items[0].stems, 9, "{stems}");
        }
    }

    #[test]
    fn loose_stems_stay_when_the_smallest_bouquet_costs_too_much() {
        // 장미 세 송이 꽃다발이 최고 20,000원이다(19,500원을 천 원 단위로 올린 값)
        let input = loose_roses(2);
        assert_eq!(fill_budget(&input, 19_999, &catalog()), input);
        let out = fill_budget(&input, 20_000, &catalog());
        assert_eq!((out.shape, out.items[0].stems), (Shape::Round, 3));
    }

    #[test]
    fn a_flower_without_a_price_stops_it() {
        let mut catalog = catalog();
        catalog.prices.retain(|p| p.flower != "gypsophila");
        let input = three_roses_and("gypsophila", "white");
        assert_eq!(fill_budget(&input, 50_000, &catalog), input);
    }

    // 말한 송이 수로 바꾼 꽃다발의 (첫 꽃 송이 수, 둘째 꽃 송이 수, 크기)
    fn counted(stems: u16) -> (u16, u16, Option<Size>) {
        let out = set_stems(&three_roses_and("gypsophila", "white"), stems, &catalog());
        (out.items[0].stems, out.items[1].stems, out.size)
    }

    #[test]
    fn the_named_number_goes_to_the_star_and_the_rest_follows() {
        assert_eq!(counted(3), (3, 1, Some(Size::S)));
        assert_eq!(counted(6), (6, 2, Some(Size::S)));
        assert_eq!(counted(10), (10, 3, Some(Size::M)));
        assert_eq!(counted(24), (24, 8, Some(Size::L)));
    }

    #[test]
    fn too_many_stems_become_the_biggest_bouquet_with_as_many_of_the_star_as_fit() {
        assert_eq!(counted(45), (45, 5, Some(Size::L)));
        assert_eq!(counted(100), (49, 1, Some(Size::L)));
        assert_eq!(counted(u16::MAX), (49, 1, Some(Size::L)));
    }

    #[test]
    fn the_shape_changes_when_the_number_does_not_fit_it() {
        // 모델이 세 송이짜리 한 송이 모양을 골랐는데 손님은 열 송이라고 했다
        let mut single = fixtures::answer("rose", "red", 3).unwrap().input;
        (single.shape, single.size) = (Shape::Single, None);
        let ten = set_stems(&single, 10, &catalog());
        assert_eq!((ten.shape, ten.size), (Shape::Round, Some(Size::S)));
        assert_eq!(ten.items[0].stems, 10);

        let round = fixtures::answer("rose", "red", 5).unwrap().input;
        let two = set_stems(&round, 2, &catalog());
        assert_eq!((two.shape, two.size), (Shape::Single, None));
        assert_eq!(two.items[0].stems, 2);
    }

    #[test]
    fn any_number_gives_a_bouquet_that_can_be_made() {
        let mut single = fixtures::answer("rose", "red", 1).unwrap().input;
        (single.shape, single.size) = (Shape::Single, None);
        for input in [three_roses_and("gypsophila", "white"), single] {
            for stems in 1..=120 {
                let out = set_stems(&input, stems, &catalog());
                let report = validate(&out, &catalog(), 12);
                assert!(report.errors.is_empty(), "{stems}: {out:?} {report:?}");
            }
        }
    }

    // 위 카탈로그에 잎 소재인 라그라스를 더한 것
    fn catalog_with_leaves() -> Catalog {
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
        catalog
    }

    #[test]
    fn leaves_grow_too_but_do_not_count_toward_the_size() {
        // 장미 9 + 라그라스 3: 모두 12줄기지만 송이 수로는 9라서 S다. 최고 60,000원
        let input = three_roses_and("lagurus", "red");
        assert_eq!(
            filled(&input, 60_000, &catalog_with_leaves()),
            (9, 3, Some(Size::S))
        );
    }

    #[test]
    fn the_star_is_the_first_flower_even_when_leaves_come_first() {
        let mut input = three_roses_and("lagurus", "red");
        input.items.swap(0, 1);
        let out = set_stems(&input, 9, &catalog_with_leaves());
        assert_eq!((out.items[0].stems, out.items[1].stems), (3, 9));
    }

    // 아래 네 개는 손님의 말이나 모델의 답이 아무리 이상해도 끝나는지 본다. 끝나지 않으면 워커가 멈춰 사진까지 못 만든다

    #[test]
    fn a_huge_budget_ends_even_when_only_leaves_were_picked() {
        let mut input = three_roses_and("lagurus", "red");
        input.items.remove(0);
        let out = fill_budget(&input, u32::MAX, &catalog_with_leaves());
        assert_eq!(out.items[0].stems, 50);
    }

    #[test]
    fn leaves_stop_at_the_most_stems_of_the_biggest_bouquet() {
        // 비율대로면 장미 6에 라그라스 60이 된다
        let mut input = three_roses_and("lagurus", "red");
        (input.items[0].stems, input.items[1].stems) = (1, 10);
        let catalog = catalog_with_leaves();
        assert_eq!(filled(&input, u32::MAX, &catalog).1, 50);
        let out = set_stems(&input, 30, &catalog);
        assert_eq!((out.items[0].stems, out.items[1].stems), (30, 50));
    }

    #[test]
    fn more_kinds_than_can_be_made_are_left_for_the_checks() {
        // "모든 꽃을 한 송이씩"에 쉰 종류를 넘게 답하면 줄일 송이가 없다
        let mut input = three_roses_and("gypsophila", "white");
        input.items = vec![input.items[1].clone(); 60];
        let out = set_stems(&input, 1, &catalog());
        assert!(out.items.iter().all(|i| i.stems == 1), "{out:?}");
        assert!(!validate(&out, &catalog(), 12).errors.is_empty());
    }

    #[test]
    fn numbers_too_big_to_add_up_do_not_stop_it() {
        let mut input = three_roses_and("gypsophila", "white");
        for item in &mut input.items {
            item.stems = u16::MAX;
        }
        assert_eq!(fill_budget(&input, u32::MAX, &catalog()), input);
        let out = set_stems(&input, 10, &catalog());
        assert_eq!((out.items[0].stems, out.items[1].stems), (10, 10));
    }
}

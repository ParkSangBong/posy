//! 미리보기 만들기: 입력 정리 → 검사 → 레이아웃 → 밑그림 → 저장.

use bouquet_core::input::BouquetInput;

/// 꽃 줄을 (꽃, 색) 순으로 정렬한다. 레이아웃은 꽃 줄 순서에 따라 배치가 달라지므로,
/// 웹에서 고른 순서와 상관없이 같은 꽃다발이면 같은 입력 → 같은 장면·같은 미리보기가 되게 한다
pub fn normalize(mut input: BouquetInput) -> BouquetInput {
    // mut input: 값을 넘겨받았으니(소유권) 복사하지 않고 그 자리에서 정렬해 그대로 돌려준다.
    // 튜플은 앞 칸부터 비교한다 → 꽃이 같으면 색으로
    input
        .items
        .sort_by(|a, b| (&a.flower, &a.color).cmp(&(&b.flower, &b.color)));
    input
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::input::{ItemInput, Shape, Size};

    fn item(flower: &str, color: &str, stems: u16) -> ItemInput {
        ItemInput {
            flower: flower.into(),
            color: color.into(),
            stems,
        }
    }

    fn input(items: Vec<ItemInput>) -> BouquetInput {
        BouquetInput {
            shape: Shape::OneSide,
            size: Some(Size::L),
            wrapping: "pink".into(),
            items,
        }
    }

    #[test]
    fn sorts_items_by_flower_then_color() {
        let sorted = normalize(input(vec![
            item("tulip", "yellow", 3),
            item("rose", "white", 2),
            item("rose", "red", 5),
        ]));
        assert_eq!(
            sorted.items,
            [
                item("rose", "red", 5),
                item("rose", "white", 2),
                item("tulip", "yellow", 3)
            ]
        );
    }

    #[test]
    fn keeps_everything_else() {
        let sorted = normalize(input(vec![item("rose", "red", 5)]));
        assert_eq!(sorted, input(vec![item("rose", "red", 5)]));
    }

    #[test]
    fn any_order_of_the_same_items_gives_the_same_input() {
        let items = [
            item("gypsophila", "white", 6),
            item("rose", "red", 5),
            item("rose", "cream", 2),
            item("eucalyptus", "sage_green", 4),
        ];
        let expected = normalize(input(items.to_vec()));
        // 꽃 줄 4개의 순서를 모두(4! = 24가지) 바꿔 본다
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        let order = [a, b, c, d];
                        if (0..4).all(|i| order.contains(&i)) {
                            let shuffled = order.iter().map(|&i| items[i].clone()).collect();
                            assert_eq!(normalize(input(shuffled)), expected, "{order:?}");
                        }
                    }
                }
            }
        }
    }
}

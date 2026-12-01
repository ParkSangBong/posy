//! 미리보기 만들기: 입력 정리 → 검사 → 레이아웃 → 밑그림 → 저장.

use bouquet_core::input::BouquetInput;
// RngExt: 난수 생성기에 sample_iter 같은 편의 메서드를 붙이는 트레이트(가져와야 메서드가 보인다)
use rand::RngExt;
use rand::distr::Alphanumeric;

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

/// 미리보기 id 길이. 62^10 ≈ 8×10^17가지라 남의 공유 링크를 추측하기 어렵다
pub const ID_LEN: usize = 10;

/// 공유 링크에도 쓰는 미리보기 id: 영문 대소문자·숫자 ID_LEN자
pub fn new_preview_id() -> String {
    // rand::rng(): 스레드마다 하나씩 있는, OS 난수로 시작한 암호용 난수 생성기.
    // Alphanumeric: 62글자 중 하나를 고르게(치우침 없이) 뽑는다
    rand::rng()
        .sample_iter(Alphanumeric)
        .take(ID_LEN)
        .map(char::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::input::{ItemInput, Shape, Size};

    #[test]
    fn preview_id_is_ten_letters_or_digits() {
        // DB CHECK(^[A-Za-z0-9]{10}$)와 같은 모양
        for _ in 0..1000 {
            let id = new_preview_id();
            assert_eq!(id.len(), ID_LEN, "{id}");
            assert!(id.chars().all(|c| c.is_ascii_alphanumeric()), "{id}");
        }
    }

    #[test]
    fn preview_ids_do_not_repeat_and_use_every_kind_of_character() {
        let ids: Vec<String> = (0..1000).map(|_| new_preview_id()).collect();
        // 1000개가 겹칠 확률은 약 10^-12
        let unique: std::collections::HashSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
        // 1만 글자 안에 대문자·소문자·숫자가 모두 나온다 (한 종류만 쓰면 추측하기 쉬워진다)
        let all: String = ids.concat();
        assert!(all.chars().any(|c| c.is_ascii_uppercase()));
        assert!(all.chars().any(|c| c.is_ascii_lowercase()));
        assert!(all.chars().any(|c| c.is_ascii_digit()));
    }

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

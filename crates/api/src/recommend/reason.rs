//! 추천 이유가 고른 꽃과 맞는지 본다(Phase 44). 작은 모델은 마트리카리아를 고르고 "안개꽃으로 마무리했어요"라고 쓰곤 한다.

use bouquet_core::input::{BouquetInput, ItemInput};

use crate::catalog::CatalogView;

/// 손님에게 보여 줄 이유. 예산과 송이 수를 말하는 문장은 빼고, 고르지 않은 꽃이나 다른 색을 적었으면
/// 고른 꽃을 그대로 적은 문장으로 바꾼다
pub fn honest_reason(reason: &str, input: &BouquetInput, view: &CatalogView) -> String {
    // split_inclusive: 마침표를 앞 문장에 붙여 둔 채로 나눈다
    let sentences = reason.split_inclusive(['.', '!']);
    let reason: String = sentences.filter(|s| !is_about_numbers(s)).collect();
    let reason = reason.trim();
    let chosen = |flower: &str, color: &str| {
        let mut items = input.items.iter();
        items.any(|i| i.flower == flower && i.color == color)
    };
    let is_wrong = view.flowers.iter().any(|f| {
        if !input.items.iter().any(|i| i.flower == f.slug) {
            return reason.contains(&f.name_ko);
        }
        // 고른 꽃이면 바로 앞에 적은 색만 본다. "하얀", "분홍"처럼 다르게 부른 색은 그대로 둔다
        f.colors.iter().any(|c| {
            !chosen(&f.slug, &c.slug) && reason.contains(&format!("{} {}", c.name_ko, f.name_ko))
        })
    });
    if !is_wrong && !reason.is_empty() {
        return reason.to_string();
    }
    // ?: 목록에 없는 꽃이나 색이면 None으로 빠져나가고, filter_map이 건너뛴다(검사를 통과한 답에는 없다)
    let name = |item: &ItemInput| {
        let flower = view.flowers.iter().find(|f| f.slug == item.flower)?;
        let color = flower.colors.iter().find(|c| c.slug == item.color)?;
        Some(format!("{} {}", color.name_ko, flower.name_ko))
    };
    let names: Vec<String> = input.items.iter().filter_map(name).collect();
    let names = names.join(", ");
    format!("{names}{} 골랐어요.", object_particle(&names))
}

// 예산이나 송이 수를 말하는 문장인가. 다시 물은 답에는 "예산을 넘지 않게 송이 수를 줄였어요"처럼 고친 과정이 적혀
// 있곤 했다. 송이 수는 그 뒤에 코드가 또 바꾸므로 맞지도 않는다
fn is_about_numbers(sentence: &str) -> bool {
    // "2송이", "7,000원", "5천 원"은 숫자 이야기고, "응원"이나 "열 송이"는 아니다
    let after_number = |word: &str| {
        let mut found = sentence.match_indices(word);
        found.any(|(at, _)| {
            let before = sentence[..at].trim_end();
            before.ends_with(|c: char| c.is_ascii_digit() || c == '만' || c == '천')
        })
    };
    ["예산", "송이 수"].iter().any(|w| sentence.contains(w))
        || after_number("송이")
        || after_number("원")
}

// 받침이 있으면 "을", 없으면 "를". 한글은 가(U+AC00)부터 받침 28가지씩 차례로 놓여 있다
fn object_particle(word: &str) -> &'static str {
    let last = word.chars().last().map_or(0, u32::from);
    if last >= 0xAC00 && !(last - 0xAC00).is_multiple_of(28) {
        "을"
    } else {
        "를"
    }
}

#[cfg(test)]
mod tests {
    use bouquet_core::input::{Shape, Size};
    use sqlx::PgPool;

    use super::*;
    use crate::test_support::test_state;

    fn bouquet(items: &[(&str, &str)]) -> BouquetInput {
        BouquetInput {
            shape: Shape::Round,
            size: Some(Size::S),
            wrapping: "kraft".into(),
            items: items
                .iter()
                .map(|(flower, color)| ItemInput {
                    flower: flower.to_string(),
                    color: color.to_string(),
                    stems: 2,
                })
                .collect(),
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn talk_about_the_budget_or_the_number_of_stems_is_left_out(pool: PgPool) {
        // 다시 물은 답에는 고친 과정이 적혀 있곤 했다. 송이 수는 그 뒤에 코드가 또 바꿔서 맞지도 않는다
        let view = test_state(pool).await.catalog_view;
        let input = bouquet(&[("gypsophila", "white")]);
        for (reason, want) in [
            (
                "안개꽃은 친구 응원에 딱 맞아요. 예산 15,000원을 넘지 않도록 송이 수를 줄여서 단일 모양으로 조정했어요.",
                "안개꽃은 친구 응원에 딱 맞아요.",
            ),
            (
                "안개꽃을 1송이로 줄여 7,000원 내외로 맞췄어요. 깔끔한 느낌이에요.",
                "깔끔한 느낌이에요.",
            ),
            (
                "안개꽃 2송이로 깔끔하게, 예산에 맞게 줄였어요.",
                "화이트 안개꽃을 골랐어요.",
            ),
            (
                "안개꽃으로 1만 5천 원 이내에 맞췄어요!",
                "화이트 안개꽃을 골랐어요.",
            ),
        ] {
            assert_eq!(honest_reason(reason, &input, &view), want);
        }
        let reason = "안개꽃은 100일 선물에도, 응원하는 마음에도 어울려요.";
        assert_eq!(honest_reason(reason, &input, &view), reason);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_reason_about_the_chosen_flowers_stays(pool: PgPool) {
        let view = test_state(pool).await.catalog_view;
        let input = bouquet(&[("lisianthus", "light_pink"), ("gypsophila", "white")]);
        for reason in [
            "연핑크 리시안셔스로 우아하게, 안개꽃으로 부드럽게 마무리했어요.",
            // 꽃 이름을 말하지 않았거나, 색을 다른 말로 불러도 된다
            "차분한 색으로 골랐어요.",
            "분홍 리시안셔스와 하얀 안개꽃이 잘 어울려요.",
        ] {
            assert_eq!(honest_reason(reason, &input, &view), reason);
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_reason_that_names_another_flower_or_color_is_replaced(pool: PgPool) {
        let view = test_state(pool).await.catalog_view;
        let cases = [
            (
                bouquet(&[("lisianthus", "lavender"), ("matricaria", "white")]),
                "연보라 리시안셔스로 은은하게, 안개꽃으로 부드럽게 마무리했어요.",
                "연보라 리시안셔스, 화이트 마트리카리아를 골랐어요.",
            ),
            (
                bouquet(&[("calla", "white"), ("lisianthus", "light_pink")]),
                "하얀 카라와 연보라 리시안셔스로 고급스럽게 골랐어요.",
                "화이트 카라, 연핑크 리시안셔스를 골랐어요.",
            ),
            // 주인공 꽃(첫 줄)부터 적고, 받침에 맞춰 을이나 를을 붙인다
            (
                bouquet(&[("tulip", "white"), ("rose", "red"), ("lily", "white")]),
                "하얀 튤립과 작약이에요.",
                "화이트 튤립, 빨강 장미, 화이트 백합을 골랐어요.",
            ),
        ];
        for (input, reason, want) in cases {
            assert_eq!(honest_reason(reason, &input, &view), want);
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn two_colors_of_one_flower_may_both_be_named(pool: PgPool) {
        let view = test_state(pool).await.catalog_view;
        let input = bouquet(&[("rose", "red"), ("rose", "white")]);
        let reason = "빨강 장미와 화이트 장미를 섞었어요.";
        assert_eq!(honest_reason(reason, &input, &view), reason);
    }
}

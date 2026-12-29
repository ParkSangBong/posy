//! 지시문에 예시로 넣는 꽃다발 여덟 개(Phase 44).
//! 작은 모델은 예시를 베낀다. 예시가 "둥근 S, 장미 5송이" 하나였을 때 답 60개 중 39개가 같은 꼴이었다.
//! 그래서 베껴도 좋은 조합을 분위기별로 둔다(ADR-0019).

use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};

/// 예시 하나
pub struct Mix {
    /// 어떤 느낌이고 어떤 자리에 어울리는가
    pub mood: &'static str,
    pub input: BouquetInput,
    /// 고른 이유. 모델이 이런 말투로 쓰게 한다
    pub reason: &'static str,
}

/// 분위기별 예시. 어느 달에 물어도 되게 일 년 내내 나오는 꽃만 쓴다.
/// 흔한 예산(2만~4만 원)에 들어가게 작게 만들고, 큰 꽃다발은 하나만 둔다
/// 처음 보는 질문(holdout)에만 나오는 말은 쓰지 않는다. 점수를 공정하게 보려고 남겨 둔 질문이다(ADR-0019)
pub fn mixes() -> Vec<Mix> {
    vec![
        mix(
            "따뜻하고 포근한 느낌 (부모님 생신, 감사)",
            (Shape::Round, Size::S, "pink"),
            &[
                ("carnation", "light_pink", 3),
                ("rose", "cream", 2),
                ("gypsophila", "white", 1),
            ],
            "연핑크 카네이션에 크림 장미를 더해 따뜻하게, 안개꽃으로 부드럽게 마무리했어요.",
        ),
        mix(
            "사랑을 전하는 느낌 (고백, 기념일)",
            (Shape::Round, Size::S, "black"),
            &[("rose", "red", 5), ("gypsophila", "white", 2)],
            "빨간 장미로 마음을 또렷하게 전하고, 안개꽃으로 장미가 돋보이게 했어요.",
        ),
        mix(
            "밝고 산뜻한 느낌 (졸업, 생일, 작은 선물)",
            (Shape::Natural, Size::S, "sky"),
            &[("gerbera", "orange", 3), ("carnation", "light_pink", 2)],
            "주황 거베라로 밝게, 연핑크 카네이션으로 산뜻하게 골랐어요.",
        ),
        mix(
            "깔끔하고 우아한 느낌 (집들이, 하얀 톤)",
            (Shape::OneSide, Size::S, "mint"),
            &[
                ("calla", "white", 3),
                ("lisianthus", "light_green", 2),
                ("statice", "white", 1),
            ],
            "하얀 카라와 연두 리시안셔스로 깔끔하게, 하얀 스타티스로 가볍게 채웠어요.",
        ),
        mix(
            "차분하고 은은한 느낌 (병문안, 사과, 퇴임)",
            (Shape::Natural, Size::S, "lavender"),
            &[
                ("lisianthus", "lavender", 2),
                ("carnation", "light_pink", 2),
                ("statice", "purple", 1),
            ],
            "연보라 리시안셔스와 연핑크 카네이션으로 은은하게, 보라 스타티스로 차분하게 맞췄어요.",
        ),
        mix(
            "크고 화려한 느낌 (환갑, 결혼기념일, 승진)",
            (Shape::Round, Size::M, "white"),
            &[
                ("rose", "hot_pink", 5),
                ("lily", "light_pink", 2),
                ("lisianthus", "light_pink", 3),
                ("gypsophila", "white", 2),
            ],
            "진핑크 장미와 연핑크 백합으로 화려하게, 연핑크 리시안셔스와 안개꽃으로 넉넉하게 채웠어요.",
        ),
        mix(
            "고급스러운 느낌 (어른께 드리는 선물, 4만~5만 원)",
            (Shape::Round, Size::S, "burgundy"),
            &[
                ("rose", "cream", 4),
                ("lisianthus", "light_pink", 3),
                ("statice", "purple", 2),
            ],
            "크림 장미와 연핑크 리시안셔스로 고급스럽게, 보라 스타티스로 깊이를 더했어요.",
        ),
        mix(
            "자연스럽고 빈티지한 느낌 (일상, 책상 위)",
            (Shape::Natural, Size::S, "kraft"),
            &[
                ("rose", "cream", 3),
                ("carnation", "light_pink", 2),
                ("lagurus", "cream", 2),
            ],
            "크림 장미와 연핑크 카네이션에 라그라스를 섞어 들꽃처럼 자연스럽게 묶었어요.",
        ),
    ]
}

// 위 목록을 짧게 쓰려고 둔다. &[(&str, &str, u16)]: 길이가 다른 목록을 모두 받는 빌린 조각(슬라이스)
fn mix(
    mood: &'static str,
    (shape, size, wrapping): (Shape, Size, &str),
    items: &[(&str, &str, u16)],
    reason: &'static str,
) -> Mix {
    Mix {
        mood,
        input: BouquetInput {
            shape,
            size: Some(size),
            wrapping: wrapping.into(),
            items: items
                .iter()
                .map(|&(flower, color, stems)| ItemInput {
                    flower: flower.into(),
                    color: color.into(),
                    stems,
                })
                .collect(),
        },
        reason,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use bouquet_core::catalog::Role;
    use bouquet_core::validate::validate;
    use sqlx::PgPool;

    use super::*;
    use crate::test_support::test_state;

    #[sqlx::test(migrations = "../db/migrations")]
    async fn every_mix_passes_the_checks_without_a_warning_in_any_month(pool: PgPool) {
        let state = test_state(pool).await;
        assert_eq!(mixes().len(), 8);
        for mix in mixes() {
            for month in 1..=12 {
                // 경고에는 제철이 아님, 조심할 꽃말, 권장 송이 수 밖이 있다
                let report = validate(&mix.input, &state.catalog, month);
                assert!(
                    report.errors.is_empty() && report.warnings.is_empty(),
                    "{} {month}월: {report:?}",
                    mix.mood
                );
            }
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn every_mix_has_two_to_four_kinds_led_by_a_main_flower(pool: PgPool) {
        let state = test_state(pool).await;
        for mix in mixes() {
            let items = &mix.input.items;
            let kinds: HashSet<&str> = items.iter().map(|i| i.flower.as_str()).collect();
            assert!((2..=4).contains(&kinds.len()), "{}", mix.mood);
            // 첫 줄이 주인공 꽃이다
            let star = state
                .catalog
                .flowers
                .iter()
                .find(|f| f.slug == items[0].flower);
            assert_eq!(star.unwrap().role, Role::Main, "{}", mix.mood);
        }
    }

    #[test]
    fn the_mixes_do_not_lean_to_one_look() {
        // 예시를 베껴도 답이 한 가지로 몰리지 않게 포장지를 모두 다르게 둔다
        let all = mixes();
        let wrappings: HashSet<&str> = all.iter().map(|m| m.input.wrapping.as_str()).collect();
        assert_eq!(wrappings.len(), 8);
    }
}

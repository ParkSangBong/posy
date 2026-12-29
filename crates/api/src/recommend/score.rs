//! 추천 답 하나를 채점한다. 질문마다 기대 조건(`Expect`)을 두고 6항목을 본다.
//! "느낌이 맞는가"는 자동으로 볼 수 없어 사람이 결과표를 보고 판단한다(ADR-0019).

use bouquet_core::catalog::{Catalog, Culture};
use bouquet_core::price::price_range;
use bouquet_core::validate::{Warning, validate};

use ::recommend::parse::{ParseError, Recommendation};

/// 질문마다 기대하는 조건 (질문 CSV에서 읽는다)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Expect {
    /// 예산(원). 예산을 말한 질문만
    pub budget_won: Option<u32>,
    /// 생일·축하·감사 자리인지
    pub celebration: bool,
    /// 말한 색에 맞는 색 slug (예: "분홍" → light_pink, hot_pink). 비면 색을 말하지 않은 질문
    pub colors: Vec<String>,
    /// 한 송이나 한 종류를 바란 질문인지 (섞지 않아도 된다)
    pub one_kind: bool,
}

/// 한 답의 점수.
/// Option<bool>: Some(true) 통과, Some(false) 실패, None 이 질문에는 해당 없음
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    /// 1. JSON 모양이 맞다
    pub parsed: bool,
    /// 2. validate 에러가 없다(있는 꽃·색·포장지, 송이 수)
    pub valid: bool,
    /// 3. 예상 가격의 최대값이 예산 안이다
    pub in_budget: Option<bool>,
    /// 4. 축하 자리에 한국 주의 꽃말이 없다
    pub no_caution: Option<bool>,
    /// 5. 말한 색이 하나라도 들어 있다
    pub color_match: Option<bool>,
    /// 6. 꽃이 두 종류 이상이다(같은 꽃의 다른 색은 한 종류로 센다)
    pub mixed: Option<bool>,
}

/// 답 하나를 채점한다. `month`는 validate의 제철 검사용이고 점수에는 쓰지 않는다
pub fn score(
    answer: &Result<Recommendation, ParseError>,
    expect: &Expect,
    catalog: &Catalog,
    month: u8,
) -> Score {
    // bool::then(|| 값): 참이면 Some(값), 거짓이면 None. "해당 있는 질문만 채점한다"를 짧게 쓴다.
    // 값이 이미 정해져 있으면 then_some(값)을 쓴다(계산을 미룰 필요가 없다)
    let asked_colors = !expect.colors.is_empty();

    // 파싱이 실패하면 해당 있는 항목은 모두 실패, 해당 없는 항목은 None
    let Ok(rec) = answer else {
        return Score {
            parsed: false,
            valid: false,
            in_budget: expect.budget_won.map(|_| false),
            no_caution: expect.celebration.then_some(false),
            color_match: asked_colors.then_some(false),
            mixed: (!expect.one_kind).then_some(false),
        };
    };

    let report = validate(&rec.input, catalog, month);
    Score {
        parsed: true,
        valid: report.errors.is_empty(),
        // 가격을 계산할 수 없으면(카탈로그에 없는 꽃) 실패로 친다
        in_budget: expect.budget_won.map(|budget| {
            price_range(&rec.input, &catalog.prices).is_some_and(|p| p.max_won <= budget)
        }),
        // 프롬프트에 한국 꽃말만 넣었으므로 한국 주의 꽃말만 본다
        no_caution: expect.celebration.then(|| {
            !report.warnings.iter().any(|w| {
                matches!(
                    w,
                    Warning::CautionMeaning {
                        culture: Culture::Kr,
                        ..
                    }
                )
            })
        }),
        color_match: asked_colors.then(|| {
            rec.input
                .items
                .iter()
                .any(|item| expect.colors.contains(&item.color))
        }),
        mixed: (!expect.one_kind).then(|| {
            let mut items = rec.input.items.iter();
            // 첫 꽃과 다른 꽃이 하나라도 있으면 두 종류 이상이다
            items
                .next()
                .is_some_and(|first| items.any(|item| item.flower != first.flower))
        }),
    }
}

// pub(crate): 고칠 점 찾기(fix) 테스트도 같은 작은 카탈로그를 쓴다
#[cfg(test)]
mod tests {
    use super::*;
    use ::recommend::fixtures::{answer, catalog};
    use bouquet_core::input::ItemInput;

    fn score_of(answer: &Result<Recommendation, ParseError>, expect: &Expect) -> Score {
        score(answer, expect, &catalog(), 12)
    }

    #[test]
    fn a_parse_failure_fails_every_check_that_applies() {
        let expect = Expect {
            budget_won: Some(30_000),
            celebration: true,
            colors: vec!["red".into()],
            one_kind: false,
        };
        assert_eq!(
            score_of(&Err(ParseError::NoJson), &expect),
            Score {
                parsed: false,
                valid: false,
                in_budget: Some(false),
                no_caution: Some(false),
                color_match: Some(false),
                mixed: Some(false),
            }
        );
    }

    #[test]
    fn checks_that_do_not_apply_are_none() {
        let one_kind = Expect {
            one_kind: true,
            ..Expect::default()
        };
        assert_eq!(
            score_of(&answer("rose", "red", 5), &one_kind),
            Score {
                parsed: true,
                valid: true,
                in_budget: None,
                no_caution: None,
                color_match: None,
                mixed: None,
            }
        );
    }

    #[test]
    fn two_kinds_of_flowers_are_mixed_but_two_colors_of_one_are_not() {
        let with = |flower: &str, color: &str| {
            let mut rec = answer("rose", "red", 5).unwrap();
            rec.input.items.push(ItemInput {
                flower: flower.into(),
                color: color.into(),
                stems: 2,
            });
            score_of(&Ok(rec), &Expect::default()).mixed
        };
        assert_eq!(with("gypsophila", "white"), Some(true));
        assert_eq!(with("rose", "yellow"), Some(false));
    }

    #[test]
    fn an_unknown_flower_is_not_valid() {
        let s = score_of(&answer("orchid", "white", 5), &Expect::default());
        assert!(s.parsed);
        assert!(!s.valid);
    }

    #[test]
    fn a_budget_equal_to_the_max_price_passes_and_one_won_less_fails() {
        let rec = answer("rose", "red", 5);
        let max = price_range(&rec.as_ref().unwrap().input, &catalog().prices)
            .unwrap()
            .max_won;
        let with_budget = |won| Expect {
            budget_won: Some(won),
            ..Expect::default()
        };
        assert_eq!(score_of(&rec, &with_budget(max)).in_budget, Some(true));
        assert_eq!(score_of(&rec, &with_budget(max - 1)).in_budget, Some(false));
    }

    #[test]
    fn an_unpriced_answer_with_a_budget_fails_the_budget() {
        let expect = Expect {
            budget_won: Some(1_000_000),
            ..Expect::default()
        };
        assert_eq!(
            score_of(&answer("orchid", "white", 5), &expect).in_budget,
            Some(false)
        );
    }

    #[test]
    fn a_caution_color_fails_only_at_celebrations() {
        let rec = answer("rose", "yellow", 5);
        let celebration = Expect {
            celebration: true,
            ..Expect::default()
        };
        assert_eq!(score_of(&rec, &celebration).no_caution, Some(false));
        assert_eq!(score_of(&rec, &Expect::default()).no_caution, None);
    }

    #[test]
    fn a_safe_bouquet_passes_the_caution_check() {
        let celebration = Expect {
            celebration: true,
            ..Expect::default()
        };
        assert_eq!(
            score_of(&answer("rose", "red", 5), &celebration).no_caution,
            Some(true)
        );
    }

    #[test]
    fn a_named_color_must_appear() {
        let rec = answer("rose", "red", 5);
        let colors = |slugs: &[&str]| Expect {
            colors: slugs.iter().map(|s| s.to_string()).collect(),
            ..Expect::default()
        };
        assert_eq!(score_of(&rec, &colors(&["red"])).color_match, Some(true));
        assert_eq!(
            score_of(&rec, &colors(&["yellow"])).color_match,
            Some(false)
        );
    }
}

//! 추천 답 하나를 채점한다. 질문마다 기대 조건(`Expect`)을 두고 5항목을 본다.
//! "느낌이 맞는가"는 자동으로 볼 수 없어 사람이 결과표를 보고 판단한다(ADR-0019).

use bouquet_core::catalog::{Catalog, Culture};
use bouquet_core::price::price_range;
use bouquet_core::validate::{Warning, validate};

use super::parse::{ParseError, Recommendation};

/// 질문마다 기대하는 조건 (질문 CSV에서 읽는다)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Expect {
    /// 예산(원). 예산을 말한 질문만
    pub budget_won: Option<u32>,
    /// 생일·축하·감사 자리인지
    pub celebration: bool,
    /// 말한 색에 맞는 색 slug (예: "분홍" → light_pink, hot_pink). 비면 색을 말하지 않은 질문
    pub colors: Vec<String>,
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
    }
}

// pub(crate): 고칠 점 찾기(fix) 테스트도 같은 작은 카탈로그를 쓴다
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use bouquet_core::catalog::{ColorSpec, FlowerSpec, Role, SizeCode, SizeSpec};
    use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
    use bouquet_core::price::FlowerPrice;

    // 장미(빨강, 노랑=한국 주의)와 안개꽃, S 크기, 크라프트 포장지, 둘 다 꽃값 있음
    pub(crate) fn catalog() -> Catalog {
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
    pub(crate) fn answer(
        flower: &str,
        color: &str,
        stems: u16,
    ) -> Result<Recommendation, ParseError> {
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

    fn score_of(answer: &Result<Recommendation, ParseError>, expect: &Expect) -> Score {
        score(answer, expect, &catalog(), 12)
    }

    #[test]
    fn a_parse_failure_fails_every_check_that_applies() {
        let expect = Expect {
            budget_won: Some(30_000),
            celebration: true,
            colors: vec!["red".into()],
        };
        assert_eq!(
            score_of(&Err(ParseError::NoJson), &expect),
            Score {
                parsed: false,
                valid: false,
                in_budget: Some(false),
                no_caution: Some(false),
                color_match: Some(false),
            }
        );
    }

    #[test]
    fn checks_that_do_not_apply_are_none() {
        assert_eq!(
            score_of(&answer("rose", "red", 5), &Expect::default()),
            Score {
                parsed: true,
                valid: true,
                in_budget: None,
                no_caution: None,
                color_match: None,
            }
        );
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

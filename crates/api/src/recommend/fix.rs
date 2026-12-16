//! 고쳐 묻기(Phase 31): 추천 답에서 고칠 점을 찾아 모델에게 다시 물을 문장을 만든다.
//! Phase 30 평가에서 프롬프트를 다듬는 것보다 검사 결과를 돌려주고 다시 묻는 것이 점수를 가장 많이 올렸다(ADR-0019).

use bouquet_core::catalog::Catalog;
use bouquet_core::price::price_range;
use bouquet_core::validate::validate;

use super::eval::won;
use super::parse::Recommendation;

/// 고칠 점 목록. 비면 고칠 것이 없다
pub fn problems(
    rec: &Recommendation,
    budget: Option<u32>,
    catalog: &Catalog,
    month: u8,
) -> Vec<String> {
    // validate 에러는 Debug 모양 그대로 보낸다(예: StemTotalAboveMax { max: 15, got: 20 }).
    // Phase 30 실험에서 이 모양으로도 모델이 고쳤다
    let mut problems: Vec<String> = validate(&rec.input, catalog, month)
        .errors
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    // 예산을 말했을 때만 가격을 본다
    if let Some(budget) = budget {
        match price_range(&rec.input, &catalog.prices) {
            Some(p) if p.max_won > budget => problems.push(format!(
                "예상 가격이 {}~{}원이라 예산 {}원을 넘는다. 송이 수나 크기를 줄이고, 그래도 넘으면 한 송이 모양(single)을 고른다",
                won(p.min_won),
                won(p.max_won),
                won(budget)
            )),
            None => problems.push("가격을 알 수 없는 꽃이 있다. 가격 목록에 있는 꽃만 고른다".to_string()),
            Some(_) => {}
        }
    }
    problems
}

/// 고칠 점을 알려 주고 같은 JSON 형식으로 다시 고르게 하는 사용자 메시지
pub fn fix_message(problems: &[String]) -> String {
    format!(
        "이 답은 다음 문제가 있어요: {}. 문제를 고쳐서 같은 JSON 형식으로 다시 골라 주세요.",
        problems.join(" / ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recommend::parse::ParseError;
    use crate::recommend::score::tests::{answer, catalog};

    fn problems_of(rec: &Result<Recommendation, ParseError>, budget: Option<u32>) -> Vec<String> {
        problems(rec.as_ref().unwrap(), budget, &catalog(), 12)
    }

    #[test]
    fn a_valid_answer_within_budget_has_no_problems() {
        assert!(problems_of(&answer("rose", "red", 5), Some(29_000)).is_empty());
    }

    #[test]
    fn validation_errors_become_problems() {
        // S 크기 최대 15송이인데 20송이
        let p = problems_of(&answer("rose", "red", 20), None);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(
            p[0].contains("StemTotalAboveMax") && p[0].contains("20"),
            "{p:?}"
        );
    }

    #[test]
    fn over_budget_names_the_price_and_the_budget() {
        let p = problems_of(&answer("rose", "red", 5), Some(28_000));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(
            p[0].contains("18,000~29,000원") && p[0].contains("28,000원"),
            "{p:?}"
        );
    }

    #[test]
    fn a_flower_without_a_price_is_a_problem_only_with_a_budget() {
        let mut catalog = catalog();
        catalog.prices.retain(|p| p.flower != "gypsophila");
        let rec = answer("gypsophila", "white", 5).unwrap();
        let with_budget = problems(&rec, Some(50_000), &catalog, 12);
        assert_eq!(with_budget.len(), 1, "{with_budget:?}");
        assert!(with_budget[0].contains("가격"), "{with_budget:?}");
        assert!(problems(&rec, None, &catalog, 12).is_empty());
    }

    #[test]
    fn fix_message_lists_every_problem_and_asks_for_the_same_json() {
        let m = fix_message(&["문제 하나".to_string(), "문제 둘".to_string()]);
        assert!(m.contains("문제 하나") && m.contains("문제 둘"), "{m}");
        assert!(m.contains("JSON"), "{m}");
    }
}

//! 사용자 문장에서 예산(원)을 꺼낸다(Phase 32). 운영에서는 평가처럼 정답 칸이 없어서,
//! 고쳐 묻기가 예산 초과를 알아채려면 문장에서 직접 읽어야 한다. 정규식 없이 글자를 하나씩 본다.

/// 문장에서 예산(원)을 꺼낸다. 없으면 None. 금액이 여럿이면 가장 큰 값(예산의 위쪽).
/// 알아듣는 꼴: "3만 원", "3만원", "10만"(만은 원 없이도 돈), "1만 5천 원", "1만5천원", "5천 원",
/// "15,000원", "15000원"(숫자만 쓴 금액은 원이 있어야 한다. "10주년", "장미 10송이"는 돈이 아니다)
pub fn budget_from_request(text: &str) -> Option<u32> {
    // Vec<char>: 한글은 한 글자가 여러 바이트라, 글자 단위로 앞뒤를 보려고 글자 목록으로 바꾼다
    let chars: Vec<char> = text.chars().collect();
    let mut amounts = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let (won, next) = amount_at(&chars, i);
            // extend(Option): Some이면 그 값을 넣고 None이면 아무것도 넣지 않는다
            amounts.extend(won);
            i = next;
        } else {
            i += 1;
        }
    }
    amounts.into_iter().max()
}

// i(숫자)에서 시작하는 금액 하나를 읽고 뒤의 단위(만·천·원)를 본다.
// (돈이면 Some(원), 돈이 아니거나 u32를 넘으면 None, 다음에 볼 자리)
fn amount_at(chars: &[char], i: usize) -> (Option<u32>, usize) {
    let skip_spaces = |mut k: usize| {
        while chars.get(k) == Some(&' ') {
            k += 1;
        }
        k
    };
    let (n, end) = number_at(chars, i);
    let k = skip_spaces(end);
    match chars.get(k) {
        // "3만", "1만 5천": 만은 원이 없어도 돈이다
        Some('만') => {
            let man = n.and_then(|n| n.checked_mul(10_000));
            let after = skip_spaces(k + 1);
            if chars.get(after).is_some_and(char::is_ascii_digit) {
                let (m, m_end) = number_at(chars, after);
                if chars.get(m_end) == Some(&'천') {
                    let cheon = m.and_then(|m| m.checked_mul(1_000));
                    let won = man.zip(cheon).and_then(|(a, b)| a.checked_add(b));
                    return (won, m_end + 1);
                }
            }
            (man, k + 1)
        }
        // "5천 원": 천만 쓴 금액은 원이 있어야 한다
        Some('천') if chars.get(skip_spaces(k + 1)) == Some(&'원') => {
            (n.and_then(|n| n.checked_mul(1_000)), k + 1)
        }
        // "15,000원"
        Some('원') => (n, k + 1),
        _ => (None, end),
    }
}

// i(숫자)에서 시작하는 숫자를 읽는다(숫자 사이의 쉼표 허용). (값, 숫자 다음 자리).
// u32를 넘으면 값은 None이지만 숫자 끝까지는 건너뛴다(넘친 숫자의 뒷부분을 다시 읽지 않게)
fn number_at(chars: &[char], i: usize) -> (Option<u32>, usize) {
    let mut n: Option<u32> = Some(0);
    let mut j = i;
    while let Some(&c) = chars.get(j) {
        if let Some(d) = c.to_digit(10) {
            n = n
                .and_then(|n| n.checked_mul(10))
                .and_then(|n| n.checked_add(d));
            j += 1;
        } else if c == ',' && j > i && chars.get(j + 1).is_some_and(char::is_ascii_digit) {
            j += 1;
        } else {
            break;
        }
    }
    (n, j)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixed_eval_questions_give_their_budgets() {
        // 고정 질문 20개 중 예산이 있는 9개와, 숫자가 있지만 예산이 아닌 것 몇 개
        // (처음 보는 질문은 쓰지 않는다: ADR-0019 덧붙임 규칙)
        let cases = [
            (
                "엄마 생신 선물이에요. 3만 원 안쪽으로 따뜻한 느낌이면 좋겠어요.",
                Some(30_000),
            ),
            (
                "친구 졸업식에 들고 갈 거예요. 노란색으로 밝게, 5만 원 이하로요.",
                Some(50_000),
            ),
            (
                "선생님께 감사 인사로 드릴 작은 꽃다발, 2만 원 정도요.",
                Some(20_000),
            ),
            (
                "승진한 팀장님께 드릴 꽃, 10만 원까지 괜찮아요.",
                Some(100_000),
            ),
            (
                "싸운 친구에게 사과하고 싶어요. 3만 원 이하로요.",
                Some(30_000),
            ),
            ("봄 느낌 나는 파스텔 꽃다발, 4만 원 안쪽이요.", Some(40_000)),
            ("1만 5천 원으로 살 수 있는 작은 꽃이요.", Some(15_000)),
            ("백일 기념 빨간 장미 꽃다발, 5만 원 이하로요.", Some(50_000)),
            ("회사 동료 송별회 꽃다발, 3만 원이요.", Some(30_000)),
            ("결혼 10주년이라 크고 화려하게 해 주세요.", None),
            ("고백할 때 줄 빨간 장미 한 송이요.", None),
            ("어버이날 부모님께 드릴 꽃이요.", None),
        ];
        for (text, expected) in cases {
            assert_eq!(budget_from_request(text), expected, "{text}");
        }
    }

    #[test]
    fn other_ways_of_writing_an_amount() {
        let cases = [
            ("3만원", Some(30_000)),
            ("10만 이하", Some(100_000)),
            ("1만5천원", Some(15_000)),
            ("5천 원짜리", Some(5_000)),
            ("15,000원", Some(15_000)),
            ("15000 원", Some(15_000)),
        ];
        for (text, expected) in cases {
            assert_eq!(budget_from_request(text), expected, "{text}");
        }
    }

    #[test]
    fn a_bare_number_is_not_money() {
        for text in ["장미 10송이", "2026년 12월", "100일", "", "만원 버스"] {
            assert_eq!(budget_from_request(text), None, "{text}");
        }
    }

    #[test]
    fn with_several_amounts_the_largest_is_the_budget() {
        assert_eq!(budget_from_request("2만 원에서 3만 원 사이"), Some(30_000));
    }

    #[test]
    fn an_amount_too_large_for_u32_is_ignored() {
        // u32 최대는 약 42억. 넘치면 예산으로 보지 않는다(패닉하지 않는다)
        assert_eq!(budget_from_request("99999999만 원"), None);
        // 넘친 숫자의 뒷부분("999999999원")을 다시 금액으로 읽지 않는다
        assert_eq!(budget_from_request("99999999999원"), None);
    }
}

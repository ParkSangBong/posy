//! 사용자 문장에서 예산(원)을 꺼낸다(Phase 32). 운영에서는 평가처럼 정답 칸이 없어서,
//! 고쳐 묻기가 예산 초과를 알아채려면 문장에서 직접 읽어야 한다. 정규식 없이 글자를 하나씩 본다.

/// 문장에서 예산(원)을 꺼낸다. 없으면 None. 금액이 여럿이면 가장 큰 값(예산의 위쪽).
/// 알아듣는 꼴: "3만 원", "3만원", "10만"(만은 원 없이도 돈), "1만 5천 원", "1만5천원", "5천 원",
/// "15,000원", "15000원"(숫자만 쓴 금액은 원이 있어야 한다. "10주년", "장미 10송이"는 돈이 아니다),
/// 한글로 쓴 "만 원으로", "오만원", "만오천 원"
pub fn budget_from_request(text: &str) -> Option<u32> {
    // Vec<char>: 한글은 한 글자가 여러 바이트라, 글자 단위로 앞뒤를 보려고 글자 목록으로 바꾼다
    let chars: Vec<char> = text.chars().collect();
    let mut amounts = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (won, next) = if chars[i].is_ascii_digit() {
            amount_at(&chars, i)
        } else {
            words_at(&chars, i)
        };
        // extend(Option): Some이면 그 값을 넣고 None이면 아무것도 넣지 않는다
        amounts.extend(won);
        i = next;
    }
    amounts.into_iter().max()
}

/// 앞에 수가 없는 "만 원" 뒤에 이런 말이 오거나 문장이 끝날 때만 돈으로 본다. "만원 버스"는 돈이 아니다
const AFTER_MONEY: [&str; 11] = [
    "으로", "짜리", "정도", "안쪽", "대", "까지", "어치", "쯤", "선", "이", "에",
];

// i에서 시작하는 한글 금액 "오만 원", "만오천 원", "오천 원"을 읽는다. (돈이면 Some(원), 다음에 볼 자리)
fn words_at(chars: &[char], i: usize) -> (Option<u32>, usize) {
    let none = (None, i + 1);
    let digit = |k: usize| {
        let c = chars.get(k)?;
        "일이삼사오육칠팔구"
            .chars()
            .zip(1u32..)
            .find_map(|(name, n)| (name == *c).then_some(n))
    };
    let skip_spaces = |mut k: usize| {
        while chars.get(k) == Some(&' ') {
            k += 1;
        }
        k
    };
    // "수만 원", "몇만 원", "백만 원"의 뒷부분만 읽지 않는다
    let before = i.checked_sub(1).map(|k| chars[k]);
    if before.is_some_and(|c| "수몇십백천만".contains(c)) {
        return none;
    }

    // 만 앞의 수: "오", "십", "이십", "십오". 없으면 0
    let mut k = i;
    let mut n = 0;
    if let Some(d) = digit(k) {
        (n, k) = (d, k + 1);
    }
    if chars.get(k) == Some(&'십') {
        (n, k) = (n.max(1) * 10, k + 1);
        if let Some(d) = digit(k) {
            (n, k) = (n + d, k + 1);
        }
    }
    let named = n > 0;
    let mut won = 0;
    if chars.get(skip_spaces(k)) == Some(&'만') {
        (won, k) = (n.max(1) * 10_000, skip_spaces(k) + 1);
        // 만 뒤의 천: "만오천", "사만 오천"
        let thousands = skip_spaces(k);
        if let Some(d) = digit(thousands).filter(|_| chars.get(thousands + 1) == Some(&'천')) {
            (won, k) = (won + d * 1_000, thousands + 2);
        }
    } else if named && n < 10 && chars.get(k) == Some(&'천') {
        (won, k) = (n * 1_000, k + 1);
    }
    k = skip_spaces(k);
    if won == 0 || chars.get(k) != Some(&'원') {
        return none;
    }
    if !named {
        // "꽃만 원해요"의 "만 원"은 돈이 아니다. 앞이 낱말의 끝이고, 뒤에 돈을 말하는 말이 와야 한다
        let after: String = chars[k + 1..].iter().collect();
        let after = after.trim_start();
        let starts = before.is_none_or(|c| !c.is_alphanumeric());
        let ends = after.is_empty() || AFTER_MONEY.iter().any(|word| after.starts_with(word));
        if !(starts && ends) {
            return none;
        }
    }
    (Some(won), k + 1)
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
    fn an_amount_written_in_words_is_read_too() {
        let cases = [
            ("만 원으로 살 수 있는 꽃다발", Some(10_000)),
            ("예산은 만원이요", Some(10_000)),
            ("사무실 책상에 둘 작은 꽃 만오천원", Some(15_000)),
            ("오만원", Some(50_000)),
            ("삼만 원 정도로요", Some(30_000)),
            ("예산오만원", Some(50_000)),
            ("사만 오천 원까지요", Some(45_000)),
            ("십만원 이하", Some(100_000)),
            ("십오만 원", Some(150_000)),
            ("이십만 원까지 괜찮아요", Some(200_000)),
            ("오천 원짜리", Some(5_000)),
            ("이만 원에서 5만 원 사이", Some(50_000)),
        ];
        for (text, expected) in cases {
            assert_eq!(budget_from_request(text), expected, "{text}");
        }
    }

    #[test]
    fn words_that_only_look_like_money_are_not() {
        for text in [
            "꽃만 원해요",
            "장미만 원합니다",
            "만원 버스",
            "이만 마칠게요",
            "오만 가지 꽃이요",
            "병원에 가요",
            "이 원장님께 드려요",
            "수만 원짜리",
            "몇만 원이면 될까요",
            "몇십만 원이면 될까요",
            "수십만 원짜리",
        ] {
            assert_eq!(budget_from_request(text), None, "{text}");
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

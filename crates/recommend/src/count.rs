//! 손님이 말한 송이 수를 꺼낸다(Phase 44): "장미 열 송이", "빨간 장미 100송이".
//! 작은 모델은 열 송이를 달라고 해도 세 송이를 골라서, 송이 수는 코드가 지킨다(ADR-0019).

const ONES: [(&str, u16); 9] = [
    ("한", 1),
    ("두", 2),
    ("세", 3),
    ("네", 4),
    ("다섯", 5),
    ("여섯", 6),
    ("일곱", 7),
    ("여덟", 8),
    ("아홉", 9),
];
const TENS: [(&str, u16); 7] = [
    ("열", 10),
    ("스물", 20),
    ("스무", 20),
    ("서른", 30),
    ("마흔", 40),
    ("쉰", 50),
    ("백", 100),
];

/// 바로 뒤에 이 말이 오면 그만큼 달라는 뜻이 아니다: "꽃 한 송이도 사 본 적 없어요", "한 송이 말고 꽃다발로"
const NOT_WANTED: [&str; 4] = ["도", "말고", " 말고", "보다"];

/// 요청에 적힌, 손님이 원하는 송이 수를 나온 순서대로
pub fn stem_counts(text: &str) -> Vec<u16> {
    text.match_indices("송이")
        .filter(|(at, word)| {
            let after = &text[at + word.len()..];
            !NOT_WANTED.iter().any(|not| after.starts_with(not))
        })
        .filter_map(|(at, _)| number_before(text[..at].trim_end()))
        .collect()
}

// 글의 끝에 붙은 수. "장미10"은 10, "장미 스물다섯"은 25, "두세"는 3
fn number_before(text: &str) -> Option<u16> {
    // 끝에 이어진 숫자를 떼면 남는 글의 길이가 숫자가 시작하는 자리다
    let start = text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if start < text.len() {
        return text[start..].parse().ok().filter(|n| *n > 0);
    }
    // 낱말 하나가 통째로 수여야 한다. "큼직한 송이"의 "한"은 1이 아니다
    let word = text.split_whitespace().last()?;
    let (rest, ones) = strip_number(word, &ONES);
    let (rest, tens) = strip_number(rest, &TENS);
    let is_whole = rest.is_empty() || ONES.iter().any(|(name, _)| *name == rest);
    (is_whole && ones + tens > 0).then_some(ones + tens)
}

// 끝에서 수 이름을 뗀다: ("스물다섯", ONES) → ("스물", 5). 없으면 그대로 0
fn strip_number<'a>(word: &'a str, names: &[(&str, u16)]) -> (&'a str, u16) {
    names
        .iter()
        .find_map(|(name, n)| Some((word.strip_suffix(name)?, *n)))
        .unwrap_or((word, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_before_the_word_is_a_stem_count() {
        for (text, want) in [
            ("빨간 장미 100송이", vec![100]),
            ("장미 10 송이로 해 주세요", vec![10]),
            ("고백할 때 줄 빨간 장미 한 송이요.", vec![1]),
            ("튤립 두 송이만요", vec![2]),
            ("노란 장미만 열 송이요", vec![10]),
            ("장미 열두송이", vec![12]),
            ("장미 스무 송이", vec![20]),
            ("장미 스물다섯 송이", vec![25]),
            ("서른세 송이요", vec![33]),
            ("장미 백 송이", vec![100]),
            ("장미 두세 송이", vec![3]),
            ("장미 5송이랑 안개꽃 3송이요", vec![5, 3]),
            ("빨간 장미 말고 분홍 장미 열 송이", vec![10]),
        ] {
            assert_eq!(stem_counts(text), want, "{text}");
        }
    }

    #[test]
    fn other_uses_of_the_word_are_not_counts() {
        for text in [
            "",
            "엄마 생신, 3만 원 안쪽",
            "꽃송이가 큰 걸로요",
            "몇 송이가 좋을까요",
            "여러 송이로 해 주세요",
            "큼직한 송이로 골라 주세요",
            "송이 수는 알아서 해 주세요",
            "꽃 한 송이도 사 본 적 없어요",
            "장미 한 송이 말고 꽃다발로 주세요",
            "한 송이말고 여러 가지 섞어서요",
            "한 송이보다는 풍성하게요",
            "장미 0송이",
            "장미 99999999송이",
        ] {
            assert_eq!(stem_counts(text), Vec::<u16>::new(), "{text}");
        }
    }
}

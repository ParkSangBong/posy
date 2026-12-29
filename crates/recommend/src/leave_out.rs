//! "장미 말고", "흰색은 빼 주세요"처럼 빼 달라는 말을 찾는다(Phase 44).
//! 작은 모델은 이런 말을 자주 놓쳐서(장미 말고 다른 꽃을 물었는데 장미를 권했다) 꽃 목록에서 미리 뺀다(ADR-0019).

/// 빼 달라는 말. "빼곡한"은 반대 뜻이라 "빼"만으로는 보지 않는다
const LEAVE_OUT: [&str; 13] = [
    "말고",
    "빼고",
    "빼주",
    "빼줘",
    "뺀",
    "제외",
    "없이",
    "없는",
    "싫",
    "안좋아",
    "아닌",
    "알레르기",
    "알러지",
];

/// 원한다는 말. "빨간 장미 말고 분홍 장미로"는 장미를 빼 달라는 말이 아니다
const WANTED: [&str; 8] = ["로", "으로", "만", "랑", "이랑", "하고", "위주", "좋"];

/// 낱말과 빼 달라는 말 사이에 차례로 올 수 있는 말: "흰(색)(계열)(은) 빼고"
const BETWEEN: [&[&str]; 3] = [
    &["색", "꽃"],
    &["계열", "톤"],
    &["은", "는", "을", "를", "이", "가"],
];

/// 요청이 `word`(꽃 이름이나 색)를 빼 달라고 하는가
pub fn is_left_out(request: &str, word: &str) -> bool {
    // 띄어쓰기는 사람마다 달라서 지우고 본다
    let text: String = request.split_whitespace().collect();
    let mut left_out = false;
    for (start, found) in text.match_indices(word) {
        // "연핑크 말고"의 "핑크"는 핑크 전체가 아니라 연핑크 하나를 가리킨다
        if text[..start].ends_with(['연', '진']) {
            continue;
        }
        let mut after = &text[start + found.len()..];
        for words in BETWEEN {
            // find_map: 처음으로 Some이 나오는 결과를 준다. strip_prefix: 그 말로 시작하면 뗀 나머지를 Some으로 준다
            if let Some(rest) = words.iter().find_map(|w| after.strip_prefix(w)) {
                after = rest;
            }
        }
        // "흰색만 빼고"의 "만"은 원한다는 말이 아니다
        let phrase = after.strip_prefix('만').unwrap_or(after);
        if LEAVE_OUT.iter().any(|p| phrase.starts_with(p)) {
            left_out = true;
        } else if WANTED.iter().any(|p| after.starts_with(p)) {
            return false;
        }
    }
    left_out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_followed_by_a_leaving_out_phrase_is_left_out() {
        for text in [
            "장미 말고 다른 꽃으로요",
            "장미말고 여자친구 생일 꽃다발이요",
            "장미는 빼고 만들어 주세요",
            "장미는 빼 주세요",
            "장미 뺀 꽃다발이요",
            "장미를 제외하고요",
            "장미 없이 부탁해요",
            "엄마가 장미는 싫어하세요",
            "장미를 안 좋아해요",
            "빨간 장미가 아닌 꽃으로요",
            "장미 알레르기가 있어요",
            "장미 말고요. 장미는 엄마가 안 좋아하세요",
        ] {
            assert!(is_left_out(text, "장미"), "{text}");
        }
    }

    #[test]
    fn a_color_may_be_followed_by_the_word_color_or_flower() {
        for (text, word) in [
            ("흰색은 빼 주세요", "흰"),
            ("하얀 꽃 말고요", "하얀"),
            ("노란색 계열은 싫어해요", "노란"),
            ("핑크톤은 빼고요", "핑크"),
            ("흰색만 빼고 다 좋아요", "흰"),
        ] {
            assert!(is_left_out(text, word), "{text}");
        }
    }

    #[test]
    fn a_pale_or_deep_color_is_not_the_whole_color() {
        assert!(is_left_out("연핑크 말고 진한 핑크로요", "연핑크"));
        assert!(!is_left_out("연핑크 말고 진한 핑크로요", "핑크"));
        assert!(is_left_out("핑크 말고요", "핑크"));
    }

    #[test]
    fn a_word_that_is_wanted_or_missing_stays() {
        for text in [
            "장미로 해 주세요",
            "장미가 빼곡한 꽃다발이요",
            "장미랑 안개꽃이요",
            "튤립 말고 장미로요",
            "튤립은 빼고 장미만요",
            "빨간 장미 말고 분홍 장미로요",
            "빨간 장미 말고 분홍 장미만요",
            "엄마 생신이에요",
            "",
        ] {
            assert!(!is_left_out(text, "장미"), "{text}");
        }
    }
}

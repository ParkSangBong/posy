//! 흰 카네이션을 권해도 되는 요청인지 본다(Phase 44). 한국에서 흰 카네이션은 돌아가신 부모님을 기리는 꽃이다.
//! 꽃말에 적어 두어도 모델이 부모님 생신에 계속 골라서, 권해도 되는 요청이 아니면 꽃 목록에서 뺀다(ADR-0019).

/// 추모하는 자리에서 쓰는 말
const MEMORIAL_WORDS: [&str; 9] = [
    "돌아가신",
    "돌아가셨",
    "추모",
    "제사",
    "기일",
    "성묘",
    "산소",
    "납골",
    "장례",
];

/// 흰색을 말하는 법. "카네이션" 바로 앞이나 뒤에 붙어 있을 때만 센다
const WHITE_WORDS: [&str; 6] = ["흰", "흰색", "하얀", "하얀색", "화이트", "백색"];

/// 이 요청에 흰 카네이션을 권해도 되는가. 추모하는 자리이거나 흰 카네이션을 직접 말했을 때만 참
pub fn allows_white_carnation(request: &str) -> bool {
    MEMORIAL_WORDS.iter().any(|word| request.contains(word)) || names_white_carnation(request)
}

// "흰 카네이션", "하얀색카네이션", "카네이션은 하얀색으로". 띄어쓰기는 사람마다 달라서 지우고 본다
fn names_white_carnation(request: &str) -> bool {
    let text: String = request.split_whitespace().collect();
    // match_indices: 찾은 자리(바이트 위치)와 찾은 글을 하나씩 내준다. 그 앞뒤를 잘라서 본다
    text.match_indices("카네이션").any(|(start, found)| {
        let before = &text[..start];
        let after = text[start + found.len()..].trim_start_matches(['은', '는', '을', '를']);
        WHITE_WORDS
            .iter()
            .any(|white| before.ends_with(white) || after.starts_with(white))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_memorial_request_allows_it() {
        for text in [
            "돌아가신 어머니께 드릴 꽃이요.",
            "할머니가 작년에 돌아가셨어요. 하얀 꽃으로요.",
            "아버지 제사에 올릴 꽃, 3만 원이요.",
            "추석에 성묘 가져갈 꽃다발이요.",
            "엄마 산소에 놓을 꽃이요.",
            "내일이 할아버지 기일이에요.",
            "외할머니 뵈러 납골당에 가요.",
            "추모 꽃다발이요.",
            "장례식장에 가져갈 꽃이요.",
        ] {
            assert!(allows_white_carnation(text), "{text}");
        }
    }

    #[test]
    fn naming_white_carnations_allows_it() {
        for text in [
            "흰 카네이션으로 해 주세요.",
            "흰색 카네이션 다섯 송이요.",
            "하얀카네이션 꽃다발이요.",
            "하얀색 카네이션이 좋아요.",
            "화이트 카네이션으로요.",
            "카네이션 하얀색으로 해 주세요.",
            "카네이션은 흰색으로요.",
        ] {
            assert!(allows_white_carnation(text), "{text}");
        }
    }

    #[test]
    fn an_ordinary_request_does_not() {
        for text in [
            "엄마 생신, 3만 원 안쪽, 따뜻한 느낌",
            "어버이날 부모님께 드릴 꽃이요.",
            // 카네이션만 말했거나 흰 꽃만 말했다
            "어버이날 카네이션 꽃다발, 3만 원이요.",
            "어머니 생신 선물, 하얀색 꽃으로 해 주세요.",
            // 흰색은 안개꽃 이야기다
            "카네이션이랑 하얀 안개꽃을 섞어 주세요.",
            // 추모하는 말과 글자가 겹치는 말
            "퇴근하고 집에 돌아가는 길에 살 꽃이요.",
            "부산 소풍에 들고 갈 꽃이요.",
            "어제 사귄 여자친구에게 줄 꽃이요.",
            "",
        ] {
            assert!(!allows_white_carnation(text), "{text}");
        }
    }
}

//! LLM 답을 posy 입력으로 바꾼다. 여기서는 JSON 모양만 본다.
//! 있는 꽃·색인지, 송이 수가 크기에 맞는지 같은 뜻은 채점(`validate`)이 본다.

use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
use serde::Deserialize;
use serde_json::Value;

/// 추천 하나: 그대로 미리보기·가격 API에 넣을 수 있는 입력과 고른 이유
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recommendation {
    pub input: BouquetInput,
    /// 고른 이유 (한국어). 답에 없으면 빈 글
    pub reason: String,
}

/// 답을 입력으로 바꿀 수 없는 이유
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("답에 JSON({{ … }})이 없다")]
    NoJson,
    #[error("JSON 모양이 다르다: {0}")]
    BadShape(String),
}

/// LLM 답(글 전체)을 추천으로 바꾼다
pub fn parse_answer(text: &str) -> Result<Recommendation, ParseError> {
    // 첫 `{`부터 마지막 `}`까지만 본다. 앞뒤 설명이나 ```json 울타리는 버린다
    let (Some(start), Some(end)) = (text.find('{'), text.rfind('}')) else {
        return Err(ParseError::NoJson);
    };
    if end < start {
        return Err(ParseError::NoJson);
    }
    let answer: Answer = serde_json::from_str(&text[start..=end])
        .map_err(|e| ParseError::BadShape(e.to_string()))?;

    Ok(Recommendation {
        input: BouquetInput {
            shape: answer.shape,
            size: answer.size,
            wrapping: answer.wrapping,
            items: answer
                .items
                .into_iter()
                .map(|i| ItemInput {
                    flower: i.flower,
                    color: i.color,
                    stems: i.stems,
                })
                .collect(),
        },
        reason: answer.reason,
    })
}

// LLM 답의 모양. BouquetInput은 모르는 칸을 거절하므로(deny_unknown_fields) 따로 받아서 옮긴다.
// 여기에는 deny_unknown_fields를 붙이지 않아 모르는 칸은 무시한다
#[derive(Deserialize)]
struct Answer {
    shape: Shape,
    // #[serde(default)]: 칸이 없으면 그 타입의 기본값을 넣는다(Option은 None, String은 빈 글).
    // Option 칸은 null도 None으로 읽는다
    #[serde(default)]
    size: Option<Size>,
    wrapping: String,
    items: Vec<AnswerItem>,
    #[serde(default)]
    reason: String,
}

#[derive(Deserialize)]
struct AnswerItem {
    flower: String,
    color: String,
    // u16이라 음수나 소수는 여기서 거절된다. 0은 통과하고 validate가 본다
    stems: u16,
}

/// Ollama에 넘길 답 JSON 스키마. Ollama가 이 모양대로 답을 만든다. 그래도 parse_answer와 validate로 다시 본다.
/// 모델은 적힌 순서대로 칸을 채운다. 색을 먼저 고르면 흰 꽃으로 몰려서 꽃을 먼저, 크기는 송이 수를 정한 뒤에 고르게 한다
pub fn answer_schema() -> Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "flower": {"type": "string"},
                        "color": {"type": "string"},
                        "stems": {"type": "integer", "minimum": 1}
                    },
                    "required": ["flower", "color", "stems"]
                }
            },
            "reason": {"type": "string"},
            "shape": {"type": "string", "enum": ["round", "one_side", "natural", "single"]},
            "size": {"type": ["string", "null"], "enum": ["s", "m", "l", null]},
            "wrapping": {"type": "string"}
        },
        "required": ["items", "reason", "shape", "size", "wrapping"]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: &str = r#"{"shape":"round","size":"s","wrapping":"kraft","items":[{"flower":"rose","color":"red","stems":5}],"reason":"빨간 장미로 마음을 전해요"}"#;

    fn expected() -> Recommendation {
        Recommendation {
            input: BouquetInput {
                shape: Shape::Round,
                size: Some(Size::S),
                wrapping: "kraft".into(),
                items: vec![ItemInput {
                    flower: "rose".into(),
                    color: "red".into(),
                    stems: 5,
                }],
            },
            reason: "빨간 장미로 마음을 전해요".into(),
        }
    }

    #[test]
    fn a_plain_answer_becomes_an_input_and_a_reason() {
        assert_eq!(parse_answer(PLAIN), Ok(expected()));
    }

    #[test]
    fn text_and_fences_around_the_json_are_ignored() {
        let text = format!("여기 추천이에요:\n```json\n{PLAIN}\n```\n마음에 드시길!");
        assert_eq!(parse_answer(&text), Ok(expected()));
    }

    #[test]
    fn a_null_or_missing_size_is_none() {
        let null = r#"{"shape":"single","size":null,"wrapping":"white","items":[{"flower":"rose","color":"red","stems":1}]}"#;
        let missing = r#"{"shape":"single","wrapping":"white","items":[{"flower":"rose","color":"red","stems":1}]}"#;
        for text in [null, missing] {
            let rec = parse_answer(text).unwrap();
            assert_eq!(
                (rec.input.shape, rec.input.size),
                (Shape::Single, None),
                "{text}"
            );
        }
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let text = r#"{"shape":"round","size":"s","wrapping":"kraft","note":"x","items":[{"flower":"rose","color":"red","stems":5,"note":"y"}],"reason":"빨간 장미로 마음을 전해요"}"#;
        assert_eq!(parse_answer(text), Ok(expected()));
    }

    #[test]
    fn a_missing_reason_is_empty() {
        let text = r#"{"shape":"round","size":"s","wrapping":"kraft","items":[{"flower":"rose","color":"red","stems":5}]}"#;
        assert_eq!(parse_answer(text).unwrap().reason, "");
    }

    #[test]
    fn missing_items_is_a_bad_shape() {
        let text = r#"{"shape":"round","size":"s","wrapping":"kraft","reason":"?"}"#;
        match parse_answer(text) {
            Err(ParseError::BadShape(message)) => assert!(message.contains("items"), "{message}"),
            other => panic!("BadShape여야 한다: {other:?}"),
        }
    }

    #[test]
    fn negative_stems_are_a_bad_shape_but_zero_is_left_to_validation() {
        let negative = PLAIN.replace("\"stems\":5", "\"stems\":-1");
        assert!(matches!(
            parse_answer(&negative),
            Err(ParseError::BadShape(_))
        ));

        let zero = PLAIN.replace("\"stems\":5", "\"stems\":0");
        assert_eq!(parse_answer(&zero).unwrap().input.items[0].stems, 0);
    }

    #[test]
    fn the_answer_schema_requires_the_input_fields_and_lists_the_shapes() {
        let schema = answer_schema();
        let required = schema["required"].as_array().expect("required 목록");
        for field in ["shape", "wrapping", "items"] {
            assert!(required.iter().any(|r| r == field), "{field}: {schema}");
        }
        assert_eq!(
            schema["properties"]["shape"]["enum"],
            serde_json::json!(["round", "one_side", "natural", "single"])
        );
    }

    #[test]
    fn an_answer_without_json_is_no_json() {
        assert_eq!(
            parse_answer("죄송해요, 추천할 수 없어요"),
            Err(ParseError::NoJson)
        );
    }
}

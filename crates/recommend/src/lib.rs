//! 꽃다발 추천의 LLM 부분(Phase 30~32): Ollama 대화, 답 파싱, 고칠 점 찾기, 고쳐 묻기 반복.
//! bouquet-core만 쓰므로 API 서버(평가 명령)와 데스크톱 워커(운영 추천)가 함께 쓴다.
//! 프롬프트는 카탈로그 화면 데이터(api의 `CatalogView`)가 필요해서 API가 만들어 넘긴다(ADR-0020).

pub mod budget;
pub mod count;
pub mod fill;
pub mod fix;
pub mod leave_out;
pub mod memorial;
pub mod ollama;
pub mod parse;

// 테스트용 작은 카탈로그와 답. 이 크레이트의 테스트와, `test-fixtures` 기능을 켠 다른 크레이트(api)의 테스트가 쓴다.
// cfg(any(...)): 둘 중 하나라도 맞으면 이 모듈을 컴파일한다(보통 빌드에는 들어가지 않는다)
#[cfg(any(test, feature = "test-fixtures"))]
pub mod fixtures;

use bouquet_core::catalog::Catalog;
use bouquet_core::price::price_range;

use count::stem_counts;
use fill::{fill_budget, set_stems};
use fix::{fix_message, problems};
use ollama::{Message, OllamaClient, OllamaError};
use parse::{ParseError, Recommendation, answer_schema, parse_answer};

// 17000 → "17,000" (고칠 점, 프롬프트의 가격 줄, 평가 결과표가 같이 쓴다)
pub fn won(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 처음 답 뒤에 다시 묻는 최대 횟수 (Phase 30 실험과 같다)
pub const MAX_RETRIES: u8 = 2;

/// 추천 한 번의 결과
#[derive(Debug)]
pub struct Outcome {
    /// 마지막 답 (고칠 점이 남아 있을 수도 있다)
    pub answer: Result<Recommendation, ParseError>,
    /// 몇 번째 답인가 (1이면 처음 답이 통과)
    pub attempts: u8,
    /// 모든 대화 시간의 합(밀리초)
    pub duration_ms: u64,
}

/// 한 문장을 추천으로 바꾼다. 답에 고칠 점(검사 에러, 예산 초과)이 있으면 알려 주고 최대 MAX_RETRIES번 다시 묻는다.
/// 예산이 남으면 고른 꽃의 비율대로 송이 수를 늘린다
pub async fn recommend(
    client: &OllamaClient,
    model: &str,
    system: &str,
    request: &str,
    budget: Option<u32>,
    catalog: &Catalog,
    month: u8,
) -> Result<Outcome, OllamaError> {
    // "장미 5송이랑 안개꽃 3송이"처럼 여럿이면 어느 꽃인지 몰라서 모델에 맡긴다
    let counts = stem_counts(request);
    let named_stems = match counts[..] {
        [stems] => Some(stems),
        _ => None,
    };
    let schema = answer_schema();
    let mut messages = vec![Message::system(system), Message::user(request)];
    let mut attempts = 0;
    let mut duration_ms = 0;
    // loop는 break 값으로 결과를 돌려줄 수 있다(식으로 쓰는 반복)
    let answer = loop {
        attempts += 1;
        // `?`: Ollama에 묻지 못하면 다시 묻지 않고 바로 Err를 돌려준다
        let chat = client.chat(model, &messages, &schema).await?;
        duration_ms += chat.duration_ms;
        // 고칠 점을 찾기 전에 송이 수부터 바꾼다. "100송이"를 만들 수 있는 수로 줄이면 다시 묻지 않아도 된다
        let answer = parse_answer(&chat.content).map(|rec| match named_stems {
            Some(stems) => with_stems(rec, stems, budget, catalog),
            None => rec,
        });
        // JSON으로 읽히지 않으면 다시 묻지 않는다(Phase 30에서 형식 실패는 없었다)
        let Ok(rec) = &answer else { break answer };
        let found = problems(rec, budget, catalog, month);
        if found.is_empty() || attempts > MAX_RETRIES {
            break answer;
        }
        messages.push(Message::assistant(chat.content));
        messages.push(Message::user(fix_message(&found)));
    };
    // 예산을 말했으면 송이 수를 예산에 맞게 늘린다. "장미 열 송이"처럼 송이 수를 말한 요청은 그대로 둔다
    let to_fill = budget.filter(|_| counts.is_empty());
    let answer = answer.map(|rec| match to_fill {
        // ..rec: 나머지 칸(이유)은 원래 값을 그대로 쓴다
        Some(budget) => Recommendation {
            input: fill_budget(&rec.input, budget, catalog),
            ..rec
        },
        None => rec,
    });
    Ok(Outcome {
        answer,
        attempts,
        duration_ms,
    })
}

// 손님이 말한 송이 수로 바꾼다. 그러면 예산을 넘을 때는 모델이 고른 대로 둔다
fn with_stems(
    rec: Recommendation,
    stems: u16,
    budget: Option<u32>,
    catalog: &Catalog,
) -> Recommendation {
    let input = set_stems(&rec.input, stems, catalog);
    let price = price_range(&input, &catalog.prices);
    // zip: 둘 다 Some일 때만 (값, 예산) 짝이 된다
    if price.zip(budget).is_some_and(|(p, b)| p.max_won > b) {
        rec
    } else {
        Recommendation { input, ..rec }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{Value, json};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::fixtures::catalog;

    // 장미 빨강 n송이 S 둥근 꽃다발 답 (Ollama 응답 모양, 한 번에 1초)
    fn roses(stems: u16) -> ResponseTemplate {
        reply(&format!(
            r#"{{"shape":"round","size":"s","wrapping":"kraft","items":[{{"flower":"rose","color":"red","stems":{stems}}}],"reason":"r"}}"#
        ))
    }

    fn reply(content: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "message": {"role": "assistant", "content": content},
            "total_duration": 1_000_000_000u64
        }))
    }

    fn stems(outcome: &Outcome) -> u16 {
        outcome.answer.as_ref().unwrap().input.items[0].stems
    }

    async fn ask(server: &MockServer, budget: Option<u32>) -> Result<Outcome, OllamaError> {
        ask_for(server, "엄마 생신", budget).await
    }

    async fn ask_for(
        server: &MockServer,
        request: &str,
        budget: Option<u32>,
    ) -> Result<Outcome, OllamaError> {
        let client = OllamaClient::new(&server.uri(), Duration::from_secs(5));
        recommend(&client, "m", "지시문", request, budget, &catalog(), 12).await
    }

    #[tokio::test]
    async fn a_good_first_answer_is_asked_once() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(roses(5))
            .expect(1)
            .mount(&server)
            .await;
        let outcome = ask(&server, None).await.unwrap();
        assert_eq!(outcome.attempts, 1);
        assert_eq!(stems(&outcome), 5);
    }

    #[tokio::test]
    async fn a_named_number_of_stems_is_kept_when_the_budget_allows_it() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(roses(3))
            .mount(&server)
            .await;
        for (request, budget, want) in [
            ("빨간 장미만 열 송이요", None, 10),
            ("장미 6송이, 4만 원", Some(40_000), 6),
            // 열 송이는 최고 51,000원이라 모델이 고른 세 송이로 둔다
            ("장미 열 송이, 3만 원", Some(30_000), 3),
        ] {
            let outcome = ask_for(&server, request, budget).await.unwrap();
            assert_eq!(stems(&outcome), want, "{request}");
            assert_eq!(outcome.attempts, 1, "{request}");
        }
    }

    #[tokio::test]
    async fn the_stems_are_filled_up_to_the_budget_unless_the_user_named_a_number() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(roses(5))
            .mount(&server)
            .await;
        for (request, budget, want) in [
            // 7송이가 최고 37,500원, 8송이는 42,000원
            ("엄마 생신, 4만 원", Some(40_000), 7),
            ("엄마 생신", None, 5),
            ("장미 다섯 송이, 4만 원", Some(40_000), 5),
            ("장미 5송이랑 안개꽃 2송이, 4만 원", Some(40_000), 5),
            // "송이"가 있어도 수를 말하지 않았으면 예산을 채운다
            ("꽃송이가 큰 장미로, 4만 원", Some(40_000), 7),
        ] {
            let outcome = ask_for(&server, request, budget).await.unwrap();
            assert_eq!(stems(&outcome), want, "{request}");
            assert_eq!(outcome.attempts, 1, "{request}");
        }
    }

    // 모델은 답 형식에 적힌 순서대로 칸을 채운다. JSON으로 읽으면 순서를 알 수 없어서 보낸 글자 그대로 본다
    #[tokio::test]
    async fn the_model_picks_the_flower_before_its_color_and_the_size_after_the_flowers() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(roses(5))
            .mount(&server)
            .await;
        ask(&server, None).await.unwrap();
        let requests = server.received_requests().await.unwrap();
        let body = String::from_utf8(requests[0].body.clone()).unwrap();
        let places = [
            "items", "flower", "color", "stems", "reason", "shape", "size", "wrapping",
        ]
        .map(|key| body.find(&format!("\"{key}\":")));
        assert!(
            places.iter().all(Option::is_some) && places.is_sorted(),
            "{places:?}: {body}"
        );
    }

    #[tokio::test]
    async fn a_fixed_second_answer_stops_the_loop() {
        let server = MockServer::start().await;
        // 먼저 붙인 가짜 답이 한 번 쓰이고 나면 다음 요청은 뒤에 붙인 답이 받는다
        Mock::given(method("POST"))
            .respond_with(roses(20))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(roses(5))
            .mount(&server)
            .await;
        let outcome = ask(&server, None).await.unwrap();
        assert_eq!(outcome.attempts, 2);
        assert_eq!(stems(&outcome), 5);
        assert_eq!(outcome.duration_ms, 2_000);

        // 두 번째 요청에는 첫 답과 고칠 점이 붙어 있다
        let requests = server.received_requests().await.unwrap();
        let body: Value = serde_json::from_slice(&requests[1].body).unwrap();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 4, "{messages:?}");
        assert_eq!(messages[2]["role"], "assistant");
        assert!(
            messages[2]["content"]
                .as_str()
                .unwrap()
                .contains("\"stems\":20")
        );
        assert_eq!(messages[3]["role"], "user");
        assert!(
            messages[3]["content"]
                .as_str()
                .unwrap()
                .contains("StemTotalAboveMax")
        );
    }

    #[tokio::test]
    async fn it_stops_after_max_retries_and_returns_the_last_answer() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(roses(20))
            .expect(3)
            .mount(&server)
            .await;
        let outcome = ask(&server, None).await.unwrap();
        assert_eq!(outcome.attempts, 3);
        assert_eq!(stems(&outcome), 20);
    }

    #[tokio::test]
    async fn an_unparsable_answer_is_not_asked_again() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(reply("모르겠어요"))
            .expect(1)
            .mount(&server)
            .await;
        let outcome = ask(&server, None).await.unwrap();
        assert_eq!(outcome.attempts, 1);
        assert!(
            matches!(outcome.answer, Err(ParseError::NoJson)),
            "{:?}",
            outcome.answer
        );
    }

    #[tokio::test]
    async fn over_budget_is_asked_again_with_the_budget() {
        let server = MockServer::start().await;
        // 5송이는 최대 29,000원이라 예산 20,000원을 넘는다. 3송이는 12,000~20,000원이라 통과
        Mock::given(method("POST"))
            .respond_with(roses(5))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(roses(3))
            .mount(&server)
            .await;
        let outcome = ask(&server, Some(20_000)).await.unwrap();
        assert_eq!(outcome.attempts, 2);
        assert_eq!(stems(&outcome), 3);
    }

    #[tokio::test]
    async fn an_ollama_error_is_returned() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let client = OllamaClient::new(&format!("http://127.0.0.1:{port}"), Duration::from_secs(5));
        let result = recommend(&client, "m", "s", "u", None, &catalog(), 12).await;
        assert!(matches!(result, Err(OllamaError::Http(_))), "{result:?}");
    }
}

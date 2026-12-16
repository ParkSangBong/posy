//! 추천 작업 하나 처리(Phase 32): 고쳐 묻기 반복(recommend 크레이트) → 답 올리기 또는 실패 알리기.
//! 사진 작업(process.rs)과 같은 방식으로 결과를 알린다.

use bouquet_core::validate::validate;
use recommend::ollama::OllamaClient;

use crate::api::{ApiClient, ApiError};
use crate::job::RecommendJob;

/// 추천 작업 하나를 처리한 결과
#[derive(Debug, Clone, PartialEq)]
pub enum RecommendOutcome {
    /// 답을 올렸다 (몇 번째 답인가)
    Done { answer_no: u8 },
    /// 실패를 알렸다 (API가 다시 대기시키거나 포기한다)
    Failed { reason: String },
    /// 409: 시간 초과로 이미 running이 아니라 결과를 버렸다
    Lost,
}

/// 추천 작업 하나를 처리한다.
/// Ollama에 묻지 못함, 답을 JSON으로 못 읽음, 마지막 답도 검사(validate)에 걸림 → 실패를 알린다.
/// 예산만 넘은 답은 그대로 올린다(가격은 어림값이고, 화면이 예상 가격을 보여 준다).
/// API에 닿지 않으면 Err (사진 작업과 같다)
pub async fn process_recommend(
    api: &ApiClient,
    ollama: &OllamaClient,
    model: &str,
    job: &RecommendJob,
) -> Result<RecommendOutcome, ApiError> {
    let outcome = recommend::recommend(
        ollama,
        model,
        &job.system,
        &job.request,
        job.budget,
        &job.catalog,
        job.month,
    )
    .await;
    // 올릴 답 또는 실패 이유
    let result = match outcome {
        Err(e) => Err(e.to_string()),
        Ok(outcome) => match outcome.answer {
            Err(e) => Err(format!("답을 읽지 못했다: {e}")),
            Ok(rec) => {
                let errors = validate(&rec.input, &job.catalog, job.month).errors;
                if errors.is_empty() {
                    Ok((rec, outcome.attempts, outcome.duration_ms))
                } else {
                    Err(format!(
                        "{}번 물어도 검사에 걸렸다: {errors:?}",
                        outcome.attempts
                    ))
                }
            }
        },
    };
    let reported = match result {
        Ok((rec, answer_no, duration_ms)) => api
            .complete_recommend(&job.id, &rec, answer_no, model, duration_ms)
            .await
            .map(|()| RecommendOutcome::Done { answer_no }),
        Err(reason) => api
            .fail_recommend(&job.id, &reason)
            .await
            .map(|()| RecommendOutcome::Failed { reason }),
    };
    match reported {
        // 409: 이미 running이 아니다(시간 초과로 넘어갔다) → 결과를 버린다
        Err(ApiError::Status { status: 409, .. }) => Ok(RecommendOutcome::Lost),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{Value, json};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    // 장미 빨강 n송이 S 둥근 꽃다발 답 (Ollama 응답 모양, 한 번에 1초)
    fn roses(stems: u16) -> ResponseTemplate {
        reply(&format!(
            r#"{{"shape":"round","size":"s","wrapping":"kraft","items":[{{"flower":"rose","color":"red","stems":{stems}}}],"reason":"r"}}"#
        ))
    }

    fn reply(content: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "message": { "role": "assistant", "content": content },
            "total_duration": 1_000_000_000u64
        }))
    }

    // 작은 테스트 카탈로그(장미 3,000~4,500원/송이, S 3~15송이, S 포장비 3,000~6,000원)로 만든 작업
    fn job(budget: Option<u32>) -> RecommendJob {
        RecommendJob {
            id: "Rc3dE6gH9k".into(),
            request: "장미".into(),
            attempt: 1,
            system: "sys".into(),
            budget,
            month: 12,
            catalog: recommend::fixtures::catalog(),
        }
    }

    // Ollama가 차례대로 이 답들을 준다
    async fn ollama_answers(answers: Vec<ResponseTemplate>) -> MockServer {
        let server = MockServer::start().await;
        for answer in answers {
            Mock::given(method("POST"))
                .and(path("/api/chat"))
                .respond_with(answer)
                .up_to_n_times(1)
                .mount(&server)
                .await;
        }
        server
    }

    async fn api_expecting(route: &str, status: u16, times: u64) -> (MockServer, ApiClient) {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(format!("/api/worker/recommend/Rc3dE6gH9k/{route}")))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({ "status": "x" })))
            .expect(times)
            .mount(&server)
            .await;
        let client = ApiClient::new(server.uri(), "t");
        (server, client)
    }

    fn ollama(server: &MockServer) -> OllamaClient {
        OllamaClient::new(&server.uri(), Duration::from_secs(5))
    }

    #[tokio::test]
    async fn a_good_first_answer_is_completed() {
        let llm = ollama_answers(vec![roses(5)]).await;
        let (api_server, api) = api_expecting("complete", 200, 1).await;
        let outcome = process_recommend(&api, &ollama(&llm), "qwen3-vl:8b-instruct", &job(None))
            .await
            .unwrap();
        assert_eq!(outcome, RecommendOutcome::Done { answer_no: 1 });
        // 몇 번째 답인지, 모델, 걸린 시간을 함께 올린다
        let sent: Value =
            serde_json::from_slice(&api_server.received_requests().await.unwrap()[0].body).unwrap();
        assert_eq!(sent["answer_no"], 1);
        assert_eq!(sent["model"], "qwen3-vl:8b-instruct");
        assert_eq!(sent["duration_ms"], 1000);
        assert_eq!(sent["input"]["items"][0]["stems"], 5);
    }

    #[tokio::test]
    async fn an_answer_fixed_on_the_second_try_says_so() {
        // 99송이는 S 최대(15)를 넘어 다시 묻고, 두 번째 답은 통과
        let llm = ollama_answers(vec![roses(99), roses(5)]).await;
        let (_api_server, api) = api_expecting("complete", 200, 1).await;
        let outcome = process_recommend(&api, &ollama(&llm), "m", &job(None))
            .await
            .unwrap();
        assert_eq!(outcome, RecommendOutcome::Done { answer_no: 2 });
    }

    #[tokio::test]
    async fn an_unreachable_ollama_is_reported_as_a_failure() {
        let (_api_server, api) = api_expecting("fail", 200, 1).await;
        let down = OllamaClient::new("http://127.0.0.1:9", Duration::from_secs(1));
        let outcome = process_recommend(&api, &down, "m", &job(None))
            .await
            .unwrap();
        assert!(
            matches!(&outcome, RecommendOutcome::Failed { reason } if reason.contains("Ollama")),
            "{outcome:?}"
        );
    }

    #[tokio::test]
    async fn an_unreadable_answer_is_reported_as_a_failure() {
        let llm = ollama_answers(vec![reply("모르겠어요")]).await;
        let (_api_server, api) = api_expecting("fail", 200, 1).await;
        let outcome = process_recommend(&api, &ollama(&llm), "m", &job(None))
            .await
            .unwrap();
        assert!(
            matches!(&outcome, RecommendOutcome::Failed { reason } if reason.contains("읽지 못했다")),
            "{outcome:?}"
        );
    }

    #[tokio::test]
    async fn an_answer_still_invalid_after_every_retry_is_not_uploaded() {
        let llm = ollama_answers(vec![roses(99), roses(99), roses(99)]).await;
        let (_fail_server, api) = api_expecting("fail", 200, 1).await; // complete는 마운트하지 않았다(불리면 404 → 에러)
        let outcome = process_recommend(&api, &ollama(&llm), "m", &job(None))
            .await
            .unwrap();
        assert!(
            matches!(&outcome, RecommendOutcome::Failed { reason } if reason.contains("검사")),
            "{outcome:?}"
        );
    }

    #[tokio::test]
    async fn an_answer_only_over_budget_is_still_uploaded() {
        // 장미 5송이 S = 18,000~28,500원 > 예산 10,000원. 세 번 다 넘어도 꽃다발 자체는 올바르니 올린다
        let llm = ollama_answers(vec![roses(5), roses(5), roses(5)]).await;
        let (_api_server, api) = api_expecting("complete", 200, 1).await;
        let outcome = process_recommend(&api, &ollama(&llm), "m", &job(Some(10_000)))
            .await
            .unwrap();
        assert_eq!(outcome, RecommendOutcome::Done { answer_no: 3 });
    }

    #[tokio::test]
    async fn a_job_no_longer_running_is_lost() {
        let llm = ollama_answers(vec![roses(5)]).await;
        let (_api_server, api) = api_expecting("complete", 409, 1).await;
        let outcome = process_recommend(&api, &ollama(&llm), "m", &job(None))
            .await
            .unwrap();
        assert_eq!(outcome, RecommendOutcome::Lost);
    }
}

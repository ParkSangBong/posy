//! Vercel을 거친 요청만 받는다(ADR-0011). 웹 서버(proxy.ts)가 `x-posy-proxy-secret` 헤더에 비밀값을 붙이고,
//! API는 공개 경로에서 그 값을 확인한다. Cloud Run 주소로 바로 부르면 403이다.
//! `/api/health`(Cloud Run 상태 확인)와 `/api/worker/*`(워커 토큰으로 따로 검사)는 이 검사를 받지 않는다.
//! 워커가 공개 경로(밑그림·정면 사진)를 부를 때는 비밀 헤더 대신 워커 토큰으로 통과한다.

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use subtle::ConstantTimeEq;

use crate::error::ApiError;
use crate::routes::AppState;

/// 웹 서버가 비밀값을 넣는 헤더
pub const PROXY_SECRET_HEADER: &str = "x-posy-proxy-secret";

/// 웹 서버가 사용자의 IP를 넣는 헤더. 운영에서는 비밀 헤더를 통과한 요청만 오므로 브라우저가 지어낼 수 없다
pub const CLIENT_IP_HEADER: &str = "x-posy-client-ip";

/// 비밀값이 맞을 때만 통과시킨다. 비밀값 설정이 없으면(로컬 개발) 검사하지 않는다
pub async fn require_proxy(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    // let-else: 패턴이 맞지 않으면(여기서는 None) else 블록을 실행하고 함수를 빠져나간다
    let Some(expected) = state.proxy_secret.as_deref() else {
        return Ok(next.run(request).await);
    };
    let headers = request.headers();
    // 워커 토큰과 같은 상수 시간 비교(타이밍 공격 방지)
    let proxy_ok = headers
        .get(PROXY_SECRET_HEADER)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|given| bool::from(given.as_bytes().ct_eq(expected.as_bytes())));
    // 데스크톱 워커는 Vercel을 거치지 않고 밑그림·정면 사진을 받는다. 워커 토큰이 맞으면 통과시킨다(Phase 20)
    let worker_ok = match (state.worker_token.as_deref(), bearer(headers)) {
        (Some(token), Some(given)) => bool::from(given.as_bytes().ct_eq(token.as_bytes())),
        _ => false,
    };
    if proxy_ok || worker_ok {
        Ok(next.run(request).await)
    } else {
        Err(ApiError::Forbidden)
    }
}

/// `Authorization: Bearer <값>`의 값
fn bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

#[cfg(test)]
mod tests {
    use super::PROXY_SECRET_HEADER;
    use crate::routes::{AppState, router};
    use crate::test_support::{WORKER_TOKEN, test_state};
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use tower::ServiceExt;

    const SECRET: &str = "test-proxy-secret";

    // 비밀값을 설정한 상태
    async fn guarded(pool: PgPool) -> AppState {
        AppState {
            proxy_secret: Some(SECRET.into()),
            ..test_state(pool).await
        }
    }

    // method·uri로 부르고, secret이 있으면 비밀 헤더를 붙인다. (상태 코드, 본문 JSON — 비었거나 JSON이 아니면 Null)
    async fn call(
        state: &AppState,
        method: &str,
        uri: &str,
        secret: Option<&str>,
        extra: &[(&str, &str)],
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(uri);
        if let Some(secret) = secret {
            request = request.header(PROXY_SECRET_HEADER, secret);
        }
        for (name, value) in extra {
            request = request.header(*name, *value);
        }
        let response = router(state.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn with_a_secret_every_public_route_needs_the_header(pool: PgPool) {
        let state = guarded(pool).await;
        let routes = [
            ("GET", "/api/catalog"),
            ("POST", "/api/previews"),
            ("POST", "/api/price"),
            ("POST", "/api/sketches"),
            ("GET", "/api/previews/Ab3dE6gH9k"),
            ("GET", "/api/previews/Ab3dE6gH9k/guide.png"),
            ("GET", "/api/previews/Ab3dE6gH9k/photo"),
            ("GET", "/api/ops/status"),
        ];
        for (method, uri) in routes {
            // 없음, 틀림, 한 글자 모자람
            for secret in [None, Some("wrong"), Some("test-proxy-secre")] {
                let (status, body) = call(&state, method, uri, secret, &[]).await;
                assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri} {secret:?}");
                assert_eq!(body, json!({ "error": "forbidden" }));
            }
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_right_header_passes(pool: PgPool) {
        let state = guarded(pool).await;
        let (status, body) = call(&state, "GET", "/api/catalog", Some(SECRET), &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body["flowers"].is_array());
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn ops_status_answers_through_the_proxy(pool: PgPool) {
        // 매시간 GitHub Actions가 사이트 주소로 부른다(Phase 21)
        let state = guarded(pool).await;
        let (status, body) = call(&state, "GET", "/api/ops/status", Some(SECRET), &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["ok"], json!(true));
        assert_eq!(body["problems"], json!([]));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn health_needs_no_header(pool: PgPool) {
        // Cloud Run 상태 확인은 Vercel을 거치지 않는다
        let state = guarded(pool).await;
        let (status, _) = call(&state, "GET", "/api/health", None, &[]).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn worker_routes_use_only_the_worker_token(pool: PgPool) {
        // 데스크톱 워커는 Cloud Run을 바로 부른다. 비밀 헤더 없이 토큰만으로 통과해야 한다
        let state = guarded(pool).await;
        let auth = format!("Bearer {WORKER_TOKEN}");
        let (status, _) = call(
            &state,
            "POST",
            "/api/worker/jobs/claim",
            None,
            &[("authorization", &auth)],
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_worker_token_also_opens_the_guide_and_photo(pool: PgPool) {
        // 워커는 Cloud Run을 바로 불러 밑그림과 정면 사진을 받는다(Phase 20). 비밀 헤더 대신 워커 토큰으로 통과한다.
        // 없는 미리보기라 검사를 통과하면 404, 막히면 403이다
        let state = guarded(pool).await;
        let right = format!("Bearer {WORKER_TOKEN}");
        for uri in [
            "/api/previews/Ab3dE6gH9k/guide.png",
            "/api/previews/Ab3dE6gH9k/photo",
        ] {
            let (status, _) = call(&state, "GET", uri, None, &[("authorization", &right)]).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");

            for wrong in ["Bearer wrong", "Bearer ", WORKER_TOKEN] {
                let (status, _) = call(&state, "GET", uri, None, &[("authorization", wrong)]).await;
                assert_eq!(status, StatusCode::FORBIDDEN, "{uri} {wrong}");
            }
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn unknown_paths_stay_404(pool: PgPool) {
        let state = guarded(pool).await;
        let (status, _) = call(&state, "GET", "/api/nope", None, &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn without_a_secret_the_guard_is_off(pool: PgPool) {
        // 로컬 개발(just api)은 비밀값 없이 지금처럼 쓴다
        let state = test_state(pool).await;
        let (status, _) = call(&state, "GET", "/api/catalog", None, &[]).await;
        assert_eq!(status, StatusCode::OK);
    }
}

//! API 에러 응답. 핸들러는 `Result<_, ApiError>`를 돌려주고, 에러는 여기서 상태 코드 + JSON이 된다.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use bouquet_core::validate::Report;
use serde_json::json;

use crate::preview::PreviewError;
use crate::recommend::queue::QueueError;

#[derive(Debug)]
pub enum ApiError {
    /// 요청 모양이 잘못됐다(JSON 문법, 모르는 필드, 범위 밖 숫자). 웹의 버그라 400
    BadRequest(String),
    /// 모양은 맞지만 꽃다발을 만들 수 없다(카탈로그에 없는 꽃, 송이 수 범위 등). 사용자가 고칠 일이라 422
    Invalid(Report),
    NotFound,
    /// 워커 토큰이 없거나 틀렸다
    Unauthorized,
    /// 웹 서버(Vercel)를 거치지 않은 요청이다(비밀 헤더가 없거나 틀렸다)
    Forbidden,
    /// 지금 상태에서는 할 수 없다(예: running이 아닌 작업을 끝내기)
    Conflict(String),
    /// 하루 새 미리보기 한도를 넘었다. 웹은 내일 다시 오라고 안내한다
    DailyLimit,
    /// 한 IP의 하루 새 미리보기 한도를 넘었다
    IpLimit,
    /// 오늘 모양 그림을 그릴 몫을 다 썼다. 웹은 모양 고르기 없이 바로 사진을 만들게 한다
    SketchLimit,
    /// 오늘 모양을 사진으로 바꿀 몫을 다 썼다. 웹은 그림을 그대로 둔다
    DraftLimit,
    /// 서버 쪽 문제. 자세한 내용은 로그에만 남기고 응답에는 숨긴다
    Internal(String),
}

// IntoResponse: 핸들러가 돌려준 값을 HTTP 응답으로 바꾸는 트레이트.
// (상태 코드, Json(...)) 튜플도 IntoResponse라 그대로 응답이 된다
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::BadRequest(message) => (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "bad_request", "message": message })),
            )
                .into_response(),
            // { "errors": [...], "warnings": [...] } (core의 Report 그대로)
            ApiError::Invalid(report) => {
                (StatusCode::UNPROCESSABLE_ENTITY, Json(report)).into_response()
            }
            ApiError::NotFound => {
                (StatusCode::NOT_FOUND, Json(json!({ "error": "not_found" }))).into_response()
            }
            ApiError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "unauthorized" })),
            )
                .into_response(),
            ApiError::Forbidden => {
                (StatusCode::FORBIDDEN, Json(json!({ "error": "forbidden" }))).into_response()
            }
            ApiError::Conflict(message) => (
                StatusCode::CONFLICT,
                Json(json!({ "error": "conflict", "message": message })),
            )
                .into_response(),
            ApiError::DailyLimit => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({ "error": "daily_limit" })),
            )
                .into_response(),
            ApiError::IpLimit => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({ "error": "ip_limit" })),
            )
                .into_response(),
            ApiError::SketchLimit => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({ "error": "sketch_limit" })),
            )
                .into_response(),
            ApiError::DraftLimit => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({ "error": "draft_limit" })),
            )
                .into_response(),
            ApiError::Internal(detail) => {
                tracing::error!("{detail}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "internal" })),
                )
                    .into_response()
            }
        }
    }
}

// DB 에러는 모두 서버 쪽 문제(500)다. 핸들러에서 DB 호출 뒤 ?만 붙이면 된다
impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> ApiError {
        ApiError::Internal(e.to_string())
    }
}

// From을 구현해 두면 핸들러에서 `create_preview(..).await?`의 ?가 알아서 ApiError로 바꾼다
impl From<PreviewError> for ApiError {
    fn from(e: PreviewError) -> ApiError {
        match e {
            PreviewError::Invalid(report) => ApiError::Invalid(report),
            PreviewError::DailyLimit => ApiError::DailyLimit,
            PreviewError::IpLimit => ApiError::IpLimit,
            other => ApiError::Internal(other.to_string()),
        }
    }
}

// 추천 요청: 빈 문장·긴 문장은 웹이 먼저 막아야 하는 일이라 400, IP 한도는 미리보기와 같은 429
impl From<QueueError> for ApiError {
    fn from(e: QueueError) -> ApiError {
        match e {
            QueueError::Empty | QueueError::TooLong => ApiError::BadRequest(e.to_string()),
            QueueError::IpLimit => ApiError::IpLimit,
            QueueError::Db(e) => e.into(),
        }
    }
}

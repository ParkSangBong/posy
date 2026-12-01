//! HTTP 경로와 핸들러. 요청을 받아 카탈로그·미리보기 함수를 부르고 JSON으로 답한다.

use std::sync::Arc;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::catalog::CatalogView;

/// 모든 요청이 함께 쓰는 상태. 서버가 켜질 때 한 번 만든다.
// Arc: 여러 스레드가 같은 값을 함께 읽게 하는 "참조 개수를 세는" 포인터.
// 요청마다 AppState를 복제(clone)해도 카탈로그 자체는 복사되지 않고 개수만 1 늘어난다
#[derive(Clone)]
pub struct AppState {
    pub catalog_view: Arc<CatalogView>,
}

/// API 경로 전체
pub fn router(state: AppState) -> Router {
    Router::new()
        // get(...): 이 경로의 GET만 받는다. 다른 메서드는 axum이 405로 답한다
        .route("/api/catalog", get(get_catalog))
        // with_state: 핸들러들이 State(...) 추출기로 이 값을 꺼내 쓴다
        .with_state(state)
}

// 핸들러: 인자 자리에 "요청에서 무엇을 꺼낼지"(추출기)를 적으면 axum이 채워 준다.
// Json(...)으로 돌려주면 JSON 본문 + Content-Type: application/json 응답이 된다
async fn get_catalog(State(state): State<AppState>) -> Json<Arc<CatalogView>> {
    Json(state.catalog_view)
}

//! posy API 서버. 웹이 쓰는 카탈로그·미리보기 API와, 데스크톱 AI 워커가 쓰는 사진화 작업 API.
//! 검사·레이아웃은 `bouquet-core`, 밑그림은 `render`가 하고, 이 크레이트는 HTTP와 DB를 잇는다.

pub mod catalog;
pub mod drafts;
pub mod error;
pub mod guard;
pub mod jobs;
pub mod ops;
pub mod photo;
pub mod preview;
pub mod privacy;
pub mod recommend;
pub mod routes;
pub mod sketches;
pub mod wake;
pub mod worker;

#[cfg(test)]
mod test_support;

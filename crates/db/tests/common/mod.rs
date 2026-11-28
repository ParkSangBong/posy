//! 여러 테스트 파일이 함께 쓰는 도우미.
//!
//! `tests/` 아래의 파일은 하나하나가 독립된 크레이트로 컴파일된다. 그래서 공용 코드는
//! `tests/common/mod.rs`에 두고 각 파일에서 `mod common;`으로 가져온다.
//! (`tests/common.rs`로 두면 cargo가 그 파일도 테스트 파일로 여겨 따로 실행한다.)

// 어떤 테스트 파일은 도우미 중 일부만 쓴다. 안 쓰는 함수가 경고(→ clippy 실패)가 되지 않게 한다.
#![allow(dead_code)]

use sqlx::PgPool;
use sqlx::error::ErrorKind;

/// 저장이 실패했고, 그 이유가 기대한 제약 위반(`kind`)인지 확인한다.
/// 테이블이 없어서 실패한 경우 등과 구분하려고 에러 종류까지 본다.
pub fn assert_violation(result: Result<(), sqlx::Error>, kind: ErrorKind, case: &str) {
    let err = result.expect_err(&format!("{case}: 거부되어야 하는데 저장됐다"));
    let db_err = err
        .as_database_error()
        .unwrap_or_else(|| panic!("{case}: DB 에러가 아니다: {err}"));
    assert_eq!(db_err.kind(), kind, "{case}: {db_err}");
}

pub fn assert_check_violation(result: Result<(), sqlx::Error>, case: &str) {
    assert_violation(result, ErrorKind::CheckViolation, case);
}

/// 다른 테이블이 참조할 기준 꽃(장미)을 넣는다.
pub async fn insert_rose(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO flowers (slug, name_ko, name_en, role, available_months, head_size_mm)
         VALUES ('rose', '장미', 'rose', 'main', '{1,2,3,4,5,6,7,8,9,10,11,12}', 70)",
    )
    .execute(pool)
    .await
    .expect("기준 꽃 저장");
}

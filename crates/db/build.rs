// 빌드 스크립트: cargo가 이 크레이트를 컴파일하기 전에 실행한다.
// #[sqlx::test]는 migrations/의 SQL을 컴파일할 때 바이너리에 넣는다. 그런데 cargo는
// .rs 파일만 보고 다시 컴파일할지 정하므로, SQL을 고쳐도 옛 마이그레이션으로 테스트가 돈다.
// 이 줄이 "migrations/가 바뀌면 다시 빌드하라"고 cargo에 알려 준다.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}

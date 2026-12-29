# posy 작업 명령 모음. `just <이름>`으로 실행한다. https://just.systems

# 명령 목록 보기 (그냥 `just`만 입력했을 때)
default:
    @just --list

# DB 테스트(#[sqlx::test])가 접속할 주소. 환경 변수가 있으면 그 값을 쓴다
export DATABASE_URL := env("DATABASE_URL", "postgres://posy:posy@127.0.0.1:5433/posy")

# API와 워커가 함께 쓰는 워커 토큰. 로컬 개발용 기본값(API는 127.0.0.1에만 열린다). 배포 때는 환경 변수로 바꾼다
export WORKER_TOKEN := env("WORKER_TOKEN", "local-dev-worker-token")

# 커밋 전 필수 검사: CI와 같은 검사를 로컬에서 한 번에 돌린다
check: rust-check web-check infra-check

# 인프라 스크립트 테스트 (예산 초과 시 결제를 끊는 함수)
infra-check:
    node --test 'infra/budget-guard/*.test.js'

# 로컬 Postgres 실행 (이미 떠 있으면 그대로 두고, 접속 가능할 때까지 기다린다)
db-up:
    docker compose up -d --wait

# 로컬 DB에 마이그레이션을 적용하고 시드와 꽃 재료 목록(있으면)을 넣는다. 다른 폴더를 넣으려면 `just seed <폴더>`
seed *dir: db-up
    cargo run -q -p db --bin seed -- {{dir}}

# API 서버 실행 (http://127.0.0.1:8080). 시드를 먼저 넣는다. 주소를 바꾸려면 API_ADDR=0.0.0.0:9000 just api
api: seed
    cargo run -q -p api --bin api

# 웹 개발 서버 실행 (http://localhost:3000). /api/*는 just api로 켠 API 서버로 넘어간다
web:
    pnpm --filter web dev

# AI 워커 실행: 작업을 가져와 데스크톱 ComfyUI로 사진화한다(just api가 켜져 있고, 데스크톱 ComfyUI 터널 필요)
worker:
    cargo run -q -p worker

# 데스크톱 AI 워커 배포: main에서 빌드된 최신 worker.exe를 데스크톱에 옮기고 다시 켠다 (ssh posy-desktop 필요)
deploy-worker:
    scripts/deploy-worker.sh

# 배포 확인: 주소 하나로 API가 DB까지 닿는지 본다. 예: just smoke http://127.0.0.1:8080, just smoke https://posy.quitelog.com
smoke url:
    scripts/smoke.sh {{url}}

# 되살리기 연습: 버킷의 최근 백업(또는 주어진 파일)을 새 컨테이너에 되살리고 API로 열어 본다. 예: just restore-drill
restore-drill *file:
    scripts/restore-drill.sh {{file}}

# 운영자 삭제: 미리보기 하나와 사진을 지우고 삭제 기록을 남긴다. 운영 DB는 README "삭제 요청 처리" 순서대로. 예: just delete-preview Ab3dE6gH9k "이용자 요청"
[positional-arguments]
delete-preview id reason:
    cargo run -q -p db --bin delete_preview -- "$@"

# 운영자 사용 통계: 최근 N일(기본 14일)의 한국 날짜별 미리보기·사진 숫자. 운영 DB는 README "사용 통계 보기". 예: just stats, just stats 30
[positional-arguments]
stats *days:
    cargo run -q -p db --bin stats -- "$@"

# 추천 평가용 DB(posy_eval)를 새로 만들고 레포 시드만 넣는다. 로컬 DB(posy)에 실험으로 들어간 꽃이 평가에 섞이지 않게 한다
eval-db: db-up
    docker compose exec -T db psql -q -U posy -d posy -c "DROP DATABASE IF EXISTS posy_eval" -c "CREATE DATABASE posy_eval"
    DATABASE_URL=postgres://posy:posy@127.0.0.1:5433/posy_eval cargo run -q -p db --bin seed

# 추천 평가: 질문 20개를 Ollama 모델에 묻고 채점한다(데스크톱 Ollama SSH 터널 필요). 평가용 DB를 새로 만들어 쓴다. 결과표는 target/recommend-eval/.
# 예: just recommend-eval qwen3-vl:8b-instruct, 처음 보는 질문으로: just recommend-eval --holdout qwen3-vl:8b-instruct, 부모님 질문으로: just recommend-eval --parents qwen3-vl:8b-instruct
[positional-arguments]
recommend-eval *args: eval-db
    DATABASE_URL=postgres://posy:posy@127.0.0.1:5433/posy_eval cargo run -q -p api --bin recommend_eval -- "$@"

# 꽃 재료 일괄 생성 (데스크톱 ComfyUI 터널 필요). 예: just assets --only tulip/yellow --variants 1, just assets --dry-run
assets *args:
    cargo run -q --release -p assets --bin generate_assets -- {{args}}

# 실제 꽃 재료로 시험 꽃다발 밑그림을 그린다 (재료 PNG 필요). 예: just guide, just guide target/guide 2
guide *args:
    cargo run -q --release -p render --example guide -- {{args}}

# Rust: 포맷 확인, clippy(경고도 실패 처리), 테스트. DB 테스트를 위해 DB를 먼저 띄운다
rust-check: db-up
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

# 웹: lint, 테스트, 빌드
web-check:
    pnpm --filter web lint
    pnpm --filter web test
    pnpm --filter web build

# Rust 코드 자동 포맷 (rust-check의 fmt 검사가 실패했을 때)
fmt:
    cargo fmt --all

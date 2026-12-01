# Phase 5 — API

- 기간: 2026-12-01
- 브랜치: `phase-5/catalog`(PR #9) → `phase-5/previews`(PR #10) → `phase-5/jobs`
- 목표: 웹(Phase 7)과 데스크톱 AI 워커(Phase 6)가 쓸 Rust API 서버 `crates/api`(Axum)를 만든다. 선택 화면용 카탈로그, 미리보기 만들기(밑그림 저장 + 공유 링크), 사진화 작업 대기열과 워커 API. 데스크톱 없이 전부 테스트한다.

## 커밋 기록

**5-1 API 뼈대 + 카탈로그 (PR #9)**

| # | 커밋 | 한 줄 요약 |
|---|---|---|
| 1 | `chore(api): 카탈로그·미리보기 API를 제공할 api 크레이트와 의존성 추가` | axum 0.8, sqlx는 db와 같은 버전 |
| 2 | `feat(api): DB에서 검사·레이아웃용 카탈로그를 읽는 load_catalog 추가` | DB → core `Catalog`, slug 순 |
| 3 | `feat(api): 웹 선택 화면용 카탈로그를 읽는 load_catalog_view 추가` | 이름·hex·꽃말, 값은 소문자 |
| 4 | `feat(api): 라우터와 카탈로그를 JSON으로 주는 GET /api/catalog 추가` | `Arc`로 공유, 요청마다 DB 안 읽음 |
| 5 | `feat(api): API 서버 실행 파일과 just api 추가` | DB → 시드 → 서버 |

**5-2 미리보기 (PR #10)**

| # | 커밋 | 한 줄 요약 |
|---|---|---|
| 6 | `feat(core): 입력·검사 결과·장면을 JSON으로 주고받게 serde 붙이기` | `kind` 태그, 모르는 필드는 에러 |
| 7 | `feat(db): 밑그림과 공유 링크를 저장하는 previews 마이그레이션 추가` | `UNIQUE(input, seed, engine_version)` |
| 8 | `feat(api): 꽃 줄 순서와 상관없이 같은 입력이 되게 정렬하는 normalize 추가` | 고른 순서 ≠ 다른 꽃다발 |
| 9 | `feat(api): 공유 링크에도 쓰는 미리보기 id를 만드는 new_preview_id 추가` | OS 난수 10자 |
| 10 | `feat(api): 검사·레이아웃·밑그림을 거쳐 미리보기를 저장하는 create_preview 추가` | 재사용, 별도 스레드, 동시 요청 |
| 11 | `feat(api): 미리보기를 만드는 POST /api/previews와 에러 응답 형식 추가` | 201/200/422/400, 한국 시간 |
| 12 | `feat(api): 공유 링크 화면이 쓰는 미리보기 조회와 밑그림 PNG 응답 추가` | immutable 캐시 |
| 13 | `test(api): 엔진이 바뀌면 알려 주는 밑그림 골든 테스트 추가` | 맥(ARM)과 CI(x86) 같은 해시 |

**5-3 사진화 작업 대기열**

| # | 커밋 | 한 줄 요약 |
|---|---|---|
| 14 | `feat(db): 사진화 작업 대기열 photo_jobs 마이그레이션 추가` | 미리보기 하나에 작업 하나 |
| 15 | `feat(api): 미리보기를 만들 때 사진화 작업도 함께 쌓기` | 한 트랜잭션 |
| 16 | `feat(api): 워커가 사진화 작업을 하나씩 가져가는 claim_job 추가` | `FOR UPDATE SKIP LOCKED`, 10분 되찾기 |
| 17 | `feat(api): 워커가 사진을 올리거나 실패를 알리는 complete_job, fail_job 추가` | 3번 실패하면 포기 |
| 18 | `feat(api): 토큰으로 보호한 워커 API(claim, complete, fail) 추가` | Bearer 토큰, 상수 시간 비교 |
| 19 | `feat(api): 미리보기 조회에 사진화 상태를 넣고 사진 PNG 응답 추가` | queued·running·done·failed |
| 20 | `docs(adr): 미리보기 저장과 사진화 작업 대기열 방식 기록(ADR-0004)` | |
| 21 | `docs: README·CLAUDE.md에 Phase 5 결과 반영` | API 표, `ENGINE_VERSION` 규칙 |
| 22 | `docs(devlog): Phase 5 회고와 학습 노트 작성` | 이 문서 |

테스트: api 54개, core 94개, db 89개, comfy 12개, assets 60개(+ `#[ignore]` 1개), render 52개. `just check` 약 30초.

## 만든 API

| 메서드·경로 | 쓰는 곳 | 응답 |
|---|---|---|
| `GET /api/catalog` | 웹 | 꽃·색(이름, hex)·꽃말·크기별 송이 수·포장지 |
| `POST /api/previews` | 웹 | 201 새로 / 200 재사용(`id`, `seed`, `warnings`, `guide_url`) / 422 `{errors, warnings}` / 400 |
| `GET /api/previews/{id}` | 웹(공유 링크) | 정리된 입력, seed, 만든 시각, `photo: {status, url}` / 404 |
| `GET /api/previews/{id}/guide.png`, `photo.png` | 웹 | PNG + `immutable` 캐시(사진은 done일 때만) / 404 |
| `POST /api/worker/jobs/claim` | 워커 | 200 작업 / 204 없음 |
| `POST /api/worker/jobs/{id}/complete` | 워커 | 본문 PNG + `X-Workflow-Version` → 200 / 400 / 409 |
| `POST /api/worker/jobs/{id}/fail` | 워커 | `{error}` → 200 `{status: queued·failed}` / 409 |

워커 API는 모두 `Authorization: Bearer <WORKER_TOKEN>`. 실제로 띄워 확인: 장미 10송이 POST 201(디버그 빌드 2.4초) → 같은 요청 200(3ms) → 빈 꽃다발 422, 원사이드 + 핑크 포장지 밑그림을 GET으로 받아 눈으로 확인.

## 설계 결정 (자세한 이유는 ADR-0004)

| 결정 | 이유 |
|---|---|
| 카탈로그는 서버가 켜질 때 한 번 읽는다(검사용 `Catalog` + 화면용 `CatalogView`) | 시드를 다시 넣을 때만 바뀐다. 요청마다 DB를 읽지 않는다 |
| 값 문자열은 소문자 snake_case(`one_side`, `m`, `kr`), 에러·경고는 `kind` 태그 | 웹이 카탈로그의 코드를 그대로 입력으로 보내고, `kind`로 문장을 고른다(TS 판별 유니온) |
| core 타입에 serde만 붙이고 api에 DTO를 따로 두지 않는다 | 타입이 두 벌이면 어긋난다. core는 여전히 I/O가 없다 |
| 같은 (정리된 입력, seed, 엔진 버전)은 한 행, 다시 쓴다 | 흔한 꽃다발을 GPU로 1분씩 반복하지 않는다 |
| 꽃 줄을 (꽃, 색) 순으로 정렬해 저장 | 레이아웃은 꽃 줄 순서에 따라 배치가 달라진다 |
| `ENGINE_VERSION` + 골든 테스트(SVG 해시) | 엔진이 바뀌면 버전을 올리게. 픽셀은 CPU마다 다를 수 있어 SVG를 해시 |
| 밑그림·사진은 Postgres `bytea` | DB 하나로 백업·배포. 배포 서버 디스크가 지워져도 안전 |
| 미리보기 id는 OS 난수 10자 | 공유 링크를 추측하기 어렵게. 레이아웃 seed(결정적)와는 목적이 반대 |
| seed는 u32 | JS number로 정확히 다룰 수 있다 |
| 모양이 틀린 요청 400 / 만들 수 없는 꽃다발 422 | 웹의 버그와 사용자가 고칠 일을 나눈다. axum 기본(모양 오류도 422)을 바꿨다 |
| 이번 달은 한국 시간(UTC+9) | 사용자가 한국에 있다. 웹이 보내면 조작할 수 있다 |
| 작업 대기열은 Postgres + `FOR UPDATE SKIP LOCKED` | Redis 없이 여러 워커가 안전하게 나눠 가진다. 미리보기와 한 트랜잭션 |
| 10분 되찾기, 3번 시도 | 워커가 죽어도 작업이 영원히 멈추지 않고, 계속 실패하는 작업이 끝없이 돌지 않는다 |
| 워커 토큰은 `subtle`로 상수 시간 비교 | 타이밍 공격. 보안 코드는 직접 짜지 않는다 |
| 사진은 PNG 그대로 + 워크플로 버전 헤더 | base64 JSON보다 작고 단순. AI 결과는 결정적이지 않아 버전을 남긴다 |

## 학습 노트

### Rust 개념 (이번 Phase에서 처음 나온 것)

| 개념 | 한 줄 설명 | Node/TS와 비교 |
|---|---|---|
| axum 핸들러와 추출기(`State`, `Path`, `Json`, `Bytes`, `HeaderMap`) | 인자 자리에 "요청에서 꺼낼 것"을 적으면 채워 준다 | `req.params`, `req.body` |
| `IntoResponse` | 반환값을 HTTP 응답으로. `(StatusCode, Json(..))` 튜플도 된다 | `res.status().json()` |
| `impl From<E> for ApiError` | `?`가 에러를 알아서 바꾼다 | 에러 미들웨어 |
| `Result<Json<T>, JsonRejection>` | 추출 실패도 직접 처리 | |
| 미들웨어(`from_fn_with_state`, `Next`), `route_layer` | 핸들러 앞에서 요청을 보고 통과·거절 | Express 미들웨어 |
| `Arc` | 여러 스레드가 같은 값을 함께 읽는 참조 개수 포인터 | 객체 참조 공유 |
| `spawn_blocking` + `move` 클로저 | CPU 일을 별도 스레드로. 값을 가져가야 한다 | worker_threads |
| `.await??` | 바깥: 스레드 실패, 안쪽: 작업 실패 | |
| `tokio::join!` | 여러 비동기 작업을 함께 기다린다 | `Promise.all` |
| sqlx `query_as` + 튜플, `query_scalar`, `fetch_optional` | SELECT 열 순서대로 담기, NULL은 `Option` | |
| `sqlx::types::Json<T>` | jsonb ↔ 타입 | |
| 트랜잭션(`begin`, `commit`, drop하면 롤백), `&mut *tx` | 반쯤 저장된 상태가 남지 않는다 | |
| `rows_affected()`, `RETURNING` | 바뀐 행 수, 바꾼 값 돌려받기 | |
| serde `rename_all`, `tag = "kind"`, `deny_unknown_fields` | JSON 이름·모양 규칙 | zod `.strict()`, 판별 유니온 |
| `#[cfg(test)] mod test_support` | 테스트 빌드에만 있는 도우미 | |
| `impl FnMut() -> String` 인자 | 테스트에서 동작 바꿔 넣기(id 생성) | 의존성 주입 |
| let-else, `bool::then`, `Option::ok_or` | 모양이 맞으면 꺼내고 아니면 빠져나가기, 조건 → Option | |
| `u16::try_from`, `wrapping_mul` | 범위를 넘으면 에러 / 넘침을 버리는 곱 | |
| 라이프타임으로 "빌린 목록 안의 항목 빌려 주기" | `fn f<'a>(&'a mut [T]) -> &'a mut T` | 없음(GC) |
| 트레이트를 `use`해야 메서드가 보인다(`rand::RngExt`) | 메서드가 타입이 아니라 트레이트에 붙어 있다 | 없음 |

### 테스트 방법

- **실제 시드 + 빈 DB**: `#[sqlx::test(migrations = "../db/migrations")]`로 테스트마다 새 DB에 실제 시드 CSV를 넣는다. 카탈로그 데이터를 따로 만들지 않았다.
- **서버 없이 HTTP**: `tower::ServiceExt::oneshot`으로 라우터에 요청을 바로 넣어 상태 코드·헤더·JSON을 본다(supertest와 같다).
- **CI에 없는 재료**: 카탈로그 색 hex로 칠한 16px PNG를 우리 `svg_to_png`로 만들어 `AssetLibrary::from_images`에 넣었다. 새 의존성 없이.
- **시간 흉내**: "10분 전에 가져간 것처럼" `claimed_at`을 SQL로 돌렸다. 이번 달 계산은 시각을 인자로 받는 함수(`month_in_korea(now)`)로 분리해 12/31 15:00 UTC 경계를 테스트.
- **동시성**: `tokio::join!`으로 같은 미리보기 요청 두 개, 워커 claim 두 개를 동시에 넣고 결과를 확인(3번 반복).
- **골든 테스트**: 자리표시 값으로 실패시켜 실제 값을 넣고, 레이아웃·render 상수를 잠깐 바꿔 정말 깨지는지 확인한 뒤 되돌렸다.

## 막혔던 것

### 1. jsonb 유니크 제약이 큰 입력에서 깨질까 (previews)
- btree 색인 한 칸은 2704바이트가 한도라, 입력 JSON 자체에 유니크를 걸면 큰 입력이 저장되지 않을 수 있다. 계획 때는 괜찮다고 했다가 구현하며 다시 의심했다.
- 재 보니 Postgres가 색인 값을 압축해서 이름이 긴 꽃 줄 50개는 괜찮고 약 400개에서 넘었다(에러가 "MD5 해시 색인을 쓰라"고 힌트까지 준다). 카탈로그는 59가지라 계획대로 두고, "꽃 줄 50개도 저장된다" 테스트를 남겼다.

### 2. axum의 기본 동작 두 가지
- 모양이 틀린 JSON에 422를 준다 → 우리 검사 에러(422)와 섞여서 `Result<Json<T>, JsonRejection>`으로 받아 400으로.
- 본문은 기본 2MB까지 → 사진 업로드 경로만 20MB(`DefaultBodyLimit`).

### 3. 골든 테스트가 CPU마다 다를까
- PNG 픽셀은 SIMD·부동소수점 차이로 마지막 자리가 다를 수 있어 SVG(소수 한 자리)를 해시했다. 잎 배치의 cos·sin은 시스템 수학 라이브러리를 써서 그래도 걱정했는데, CI(x86 리눅스)에서 맥(ARM)과 같은 해시로 통과했다.

### 4. 내 실수들
- `jsonb_array_length`(int4)를 i64로 받아 디코드 에러. sqlx는 Rust 타입과 SQL 타입이 정확히 맞아야 한다.
- 미리보기 조회 테스트 입력이 이미 정렬된 순서라 "정리된 채 저장" 확인이 하나 마나였다 → 일부러 섞인 순서로.
- 워커 API 커밋 전 `just check` 결과를 끝까지 보지 않고 "통과"라고 보고했다. clippy가 테스트의 복잡한 타입을 막고 있었다(`type Header<'a>`로 이름 붙여 해결). 종료 코드를 먼저 본다.
- 계획에서는 "화면용 카탈로그 + GET /api/catalog"가 한 단계였는데, DB 읽기와 HTTP는 다른 함수라 커밋을 둘로 나눴다.

## 회고

- 22커밋, 데스크톱 없이 끝났다. 워커가 쓸 API를 서버 쪽에서 먼저 만들고 가짜 요청으로 계약(200/204/400/409/401)을 고정해서, Phase 6은 워커 프로그램만 만들면 된다.
- "같은 꽃다발 다시 쓰기"를 유니크 제약 + 정렬 + `ON CONFLICT DO NOTHING`으로 DB가 지키게 해서, 동시 요청까지 코드 몇 줄로 해결됐다.
- 테스트 미리보기 승인은 scene_svg(Phase 4)부터 생략했지만, 모든 함수에서 Red → Green과 커밋 승인은 지켰다.
- 아쉬운 점: 디버그 빌드에서 새 미리보기가 2.4초. 레이아웃(후보 30개 점수)이 최적화 없이 돌아서다. 웹 개발 중 느리면 resvg처럼 개발 빌드 최적화를 검토한다. 로컬 개발 DB에 5-3 전에 만든 미리보기 2개는 작업이 없어 조회하면 500이 난다(쓸모없는 시험 데이터).

## 면접에서 이야기할 포인트

- **Postgres만으로 작업 대기열**: `FOR UPDATE SKIP LOCKED`로 워커 여럿이 같은 작업을 받지 않게, 시간 초과 되찾기와 재시도 한도까지. 미리보기와 한 트랜잭션이라 "작업 없는 미리보기"가 없다. Redis를 안 쓴 이유.
- **공유 링크가 몇 달 뒤에도 같은 그림**: 밑그림을 저장하고, 엔진 버전을 키에 넣고, 엔진이 바뀌면 골든 테스트가 버전을 올리라고 알린다.
- **같은 꽃다발 재사용**: 입력 정렬 + 유니크 제약 + `ON CONFLICT DO NOTHING`으로 동시 요청에도 한 행. GPU 1분을 아낀다.
- **에러를 400과 422로 나눈 이유**: 웹의 버그와 사용자가 고칠 일. 422에는 에러와 경고를 함께(한 번에 고치게), 문장은 웹이(`kind` 판별 유니온).
- **풀 방식 워커 + 토큰**: 데스크톱을 열지 않고, 토큰은 상수 시간 비교. 보안 코드는 직접 짜지 않는다.
- **테스트 설계**: 실제 시드 DB, 서버 없는 HTTP 테스트, 시간·동시성 흉내, 재료 없는 CI에서 도는 렌더링 테스트.

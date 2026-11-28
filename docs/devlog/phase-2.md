# Phase 2 — 꽃 카탈로그 DB와 시드 데이터

- 기간: 2026-11-28 ~ 2026-11-29
- 브랜치: `phase-2/data-model`
- 목표: 꽃·색·꽃말·크기·포장지를 담는 테이블을 마이그레이션으로 만들고, 잘못된 데이터를 DB가 막게 한다. 꽃 20종의 시드 데이터를 CSV로 만들어 검수하고, 명령 하나로 DB에 넣는다. 나중 Phase에서 쓸 테이블(꽃 재료, 미리보기, AI 작업 대기열)은 설계만 한다.

## 커밋 기록

| # | 커밋 | 한 줄 요약 |
|---|---|---|
| 1 | `chore: Docker Compose로 로컬 Postgres 17 추가` | 127.0.0.1:5433에만 연다 |
| 2 | `chore(db): db 크레이트와 sqlx 의존성 추가` | 필요한 feature만 켠다 |
| 3 | `chore: just check에서 로컬 DB 자동 실행` | CI도 같은 명령으로 DB를 띄운다 |
| 4 | `feat(db): flowers 테이블 …` | 첫 마이그레이션 + build.rs |
| 5 | `feat(db): flower_colors 테이블 …` | 영어 색 이름 UNIQUE, 공용 테스트 도우미 |
| 6 | `feat(db): flower_meanings 테이블 …` | 복합 외래 키, NULLS NOT DISTINCT |
| 7 | `feat(db): bouquet_sizes 테이블 …` | 송이 수 범위 순서를 CHECK 하나로 |
| 8 | `feat(db): wrappings 테이블 …` | 카탈로그 테이블 5개 완성 |
| 9 | `feat(db): … parse_months 추가` | 첫 Rust 라이브러리 함수 |
| 10 | `feat(db): … read_csv 추가` | 제네릭 CSV 읽기, 줄 번호가 담긴 에러 |
| 11 | `feat(db): … load_seed 추가` | 한 트랜잭션 + upsert |
| 12 | `feat(db): … seed 실행 파일과 just seed 추가` | `just seed` |
| 13 | `feat(db): 꽃 카탈로그 시드 CSV 초안 추가` | 꽃 20, 색 59, 꽃말 56, 크기 4, 포장지 3 |
| 14 | `test(db): 실제 시드 CSV 품질 테스트 추가` | DB가 못 보는 "데이터 전체" 검사 |
| 15 | `docs: README·CLAUDE.md에 Phase 2 결과 반영` | Docker 준비물, `just seed` |
| 16 | `docs(devlog): Phase 2 회고와 학습 노트` | 이 문서 |

테스트: 단위 15 + DB 제약 38 + 시드 적재 8 + 시드 품질 5 = **66개**.

## 데이터 모델

### 이번에 만든 테이블

```mermaid
erDiagram
  flowers ||--|{ flower_colors : "색"
  flowers ||--o{ flower_meanings : "꽃말"
  flower_colors |o--o{ flower_meanings : "색별 꽃말 (선택)"
  flowers {
    text slug PK "rose"
    text name_ko
    text name_en "AI 프롬프트용"
    text role "main / filler / greenery"
    smallint_arr available_months "{11,12,1,2}"
    smallint head_size_mm
  }
  flower_colors {
    text flower_slug PK,FK
    text color_slug PK "light_pink"
    text name_ko
    text name_en "light pink (꽃 안에서 UNIQUE)"
    text hex "#F4C2CF (대문자만)"
  }
  flower_meanings {
    bigint id PK
    text flower_slug FK
    text color_slug "NULL = 꽃 전체 꽃말"
    text culture "KR / WEST"
    text meaning
    bool is_caution
  }
  bouquet_sizes {
    text code PK "SINGLE / S / M / L"
    smallint stems_hard_min
    smallint stems_recommended_min
    smallint stems_recommended_max
    smallint stems_hard_max
  }
  wrappings {
    text slug PK
    text name_ko
    text name_en "UNIQUE"
    text hex
  }
```

### 설계만 한 테이블 (마이그레이션은 쓰는 Phase에서)

| 테이블 | Phase | 컬럼 초안 |
|---|---|---|
| `flower_assets` | 4 | 꽃+색(FK) → 재료 이미지 위치, 가로·세로, 줄기가 시작되는 점, 만든 모델·프롬프트 버전 |
| `previews` | 5 | 짧은 랜덤 id(공유 링크로도 씀), 입력 JSON, seed, 장면 JSON, 엔진 버전, 밑그림 파일 위치, 만든 시각 |
| `photo_jobs` | 5 | preview id, 상태(대기/진행/완료/실패), 워크플로 버전, 시도 횟수, 워커가 가져간 시각, 사진 파일 위치, 에러 |

안 쓰는 테이블을 미리 만들면 실제로 쓸 때 고칠 일만 생겨서, 컬럼은 그때 확정한다.

## 학습 노트

### Rust 개념 (이번 Phase에서 처음 나온 것)

| 개념 | 한 줄 설명 | Node/TS와 비교 |
|---|---|---|
| `Result<T, E>`와 `?` | 에러를 반환값으로 돌려주고, `?`는 "에러면 바로 반환" | throw 대신. 처리 안 하면 컴파일러가 알려 준다 |
| `Option<T>` | 값이 있거나(`Some`) 없거나(`None`) | `T \| null`. 다만 꺼내기 전에 반드시 처리해야 한다 |
| `enum` + `match` | 여러 경우 중 하나. `match`로 경우마다 처리 | 판별 유니온 + switch |
| `thiserror` | 에러 enum에 메시지를 붙이는 derive 매크로. `#[from]`으로 다른 에러를 감싼다 | 커스텀 Error 클래스 |
| `&str` vs `String` | 빌려서 보기만 vs 소유 | 없음. 에러처럼 오래 살아야 하면 `to_string()`으로 복사해 소유 |
| `&'static str` | 프로그램 끝까지 사는 문자열 참조(리터럴) | |
| 라이프타임 `'de` | 빌린 값이 살아 있는 범위의 이름 | 없음. serde의 `Deserializer<'de>`에서 처음 봤다 |
| 구조체 갱신 `..rose()` | 나머지 필드는 다른 값에서 가져온다 | `{ ...rose(), slug }` |
| 튜플과 구조 분해 | `let (a, b) = t;` | `const [a, b] = arr` |
| 클로저 `\|x\| ...` | 이름 없는 함수 | 화살표 함수 |
| 반복자와 `collect` | 지연 계산. `collect::<Result<Vec<_>, _>>()`는 "전부 성공하면 목록, 아니면 첫 에러" | 배열 메서드 체인 |
| 터보피시 `::<T>` | 함수에 타입을 직접 알려 준다 | `fn<T>()` 호출 |
| 제네릭 + trait 제약 | `fn read_csv<T: DeserializeOwned>` | `<T extends ...>` |
| `impl Read` | "읽을 수 있는 것이면 무엇이든" | 인터페이스 타입 매개변수 |
| drop | 변수가 범위를 벗어나면 정리 코드가 자동 실행 | finally가 저절로 |
| `&mut` | 변경 가능한 빌림. 동시에 하나만 | 없음 |
| `#[tokio::main]` | async main에 실행기를 붙인다 | Node는 이벤트 루프가 기본 내장 |
| `Box<dyn Error>` | 어떤 종류든 에러 하나 | `unknown` 에러 |
| `ExitCode` | 성공·실패를 셸에 알린다 | `process.exit(1)` |

### 테스트 종류

| 위치 | 이름 | 특징 |
|---|---|---|
| `src/seed.rs` 안 `#[cfg(test)] mod tests` | 단위 테스트 | 같은 파일이라 비공개 함수도 테스트. `cargo test` 때만 컴파일 |
| `tests/*.rs` | 통합 테스트 | 크레이트를 밖에서 쓰는 것처럼. 파일 하나가 독립 크레이트 |
| `tests/common/mod.rs` | 공용 도우미 | `tests/common.rs`로 두면 테스트 파일로 실행돼 버린다 |
| `#[sqlx::test]` | DB 테스트 | 테스트마다 빈 임시 DB를 만들고 마이그레이션 적용 |

- **데이터 테스트는 처음부터 통과한다.** 구현할 함수가 없으니 Red가 없다. 대신 CSV를 일부러 망가뜨려서 테스트가 정확한 이유로 실패하는지 확인하고 되돌렸다.

### PostgreSQL

- **CHECK 제약**: 컬럼 하나(`hex ~ '^#[0-9A-F]{6}$'`)뿐 아니라 여러 컬럼(`hard_min <= recommended_min <= ...`)도 비교할 수 있다.
- **`UNIQUE NULLS NOT DISTINCT`** (15+): 보통 UNIQUE는 NULL끼리 다르다고 봐서 "꽃 전체 꽃말"이 여러 개 들어가도 막지 못한다.
- **복합 외래 키**: `(flower_slug, color_slug) REFERENCES flower_colors`. 한쪽이 NULL이면 검사하지 않는다(MATCH SIMPLE 기본 동작). 그래서 꽃 전체 꽃말도 같은 테이블에 둘 수 있었다.
- **upsert**: `INSERT ... ON CONFLICT (키) DO UPDATE SET 컬럼 = EXCLUDED.컬럼`. `EXCLUDED`는 "넣으려다 충돌한 새 값"이다.
- **`GENERATED ALWAYS AS IDENTITY`**: 자동 번호. 다른 테이블이 참조하지 않는 꽃말에만 썼다. 나머지는 사람이 읽을 수 있는 slug를 키로 썼다.

## 막혔던 것

### 1. 마이그레이션을 추가했는데 테스트가 "테이블이 없다"
- 증상: `0001_create_flowers.sql`을 만든 뒤에도 9개 테스트가 모두 `relation "flowers" does not exist`.
- 원인: `#[sqlx::test]`는 마이그레이션 SQL을 **컴파일할 때** 테스트 바이너리에 넣는다. cargo는 `.rs`가 바뀌었는지만 보고 다시 컴파일할지 정해서, 예전 바이너리(마이그레이션 없음)로 테스트가 돌았다.
- 위험: 그대로 두면 SQL을 고쳐도 **옛 스키마로 테스트가 통과**할 수 있다.
- 해결: `build.rs`에 `println!("cargo:rerun-if-changed=migrations");`. 마이그레이션 파일에 한 줄을 넣었다 빼서 다시 컴파일되는 것까지 확인했다.

### 2. sqlx 0.9가 `format!`으로 만든 SQL을 거부
- 증상: `dynamic SQL strings should be audited for possible injections` 컴파일 에러.
- 원인: SQL 주입을 막으려고 실행 중에 만든 문자열을 기본으로 막는다.
- 해결: 테스트의 테이블 이름처럼 고정값만 넣는 곳은 `sqlx::AssertSqlSafe(...)`로 감싸고 이유를 주석으로 남겼다. 사용자 입력은 항상 `$1` 바인딩으로.

### 3. `warning: unused dependency sqlx`
- 크레이트를 만들고 sqlx를 추가만 한 커밋부터, 라이브러리 본체가 sqlx를 처음 쓴 `load_seed`까지 경고가 남았다. 테스트에서만 쓰는 의존성은 "라이브러리에서 안 쓴다"고 본다.

### 4. 실행 파일 에러가 디버그 형식으로 출력
- `main`이 `Err`를 그대로 돌려주면 `Csv { file: ..., source: Error(Deserialize { pos: ...` 처럼 나온다. 일은 `run()`에 맡기고, `main`은 `{e}`(사람이 읽는 메시지)만 출력하고 `ExitCode::FAILURE`로 끝냈다.

### 5. 계획과 다르게 바꾼 것
- CI에 Postgres 서비스 컨테이너를 따로 두려 했지만, GitHub Actions 러너에도 Docker Compose가 있어서 로컬과 같은 `just rust-check`가 DB를 띄우게 했다.
- 영어 색 이름 중복은 시드 품질 테스트에서 보려 했지만, `UNIQUE (flower_slug, name_en)` 한 줄로 DB가 막게 했다.
- 마트리카리아는 계획에서 main이었지만 작은 데이지라 filler로 두었다.

## 회고

- 테이블마다 "필드 하나만 틀린 행"을 만드는 기준 행 패턴(`rose()` + `..rose()`)이 테스트를 짧고 읽기 쉽게 했다. 에러 종류(CHECK, 외래 키, 중복)까지 확인해서 "테이블이 없어서 실패"한 테스트가 통과로 보이는 일을 막았다.
- 시드 데이터는 출처가 "일반 상식"이라 모든 행에 `needs_review`를 달았다. 확신이 없는 꽃말은 지어내지 않고 note에 남겼고, 사용자가 확인한 것만 해제했다.
- devlog를 커밋마다 덧붙이기로 했는데 Phase 끝에 한 번에 썼다. 다음 Phase에서는 커밋마다 초안에 덧붙인다.

## 그 밖에 (레포 밖)

- **Tailscale**(Personal 플랜, 무료)로 맥과 데스크톱을 연결했다. 이제 집 밖에서도 `ssh posy-desktop`으로 데스크톱 GPU에 접속한다. 데스크톱은 SSH로 winget 설치 후 `tailscale up --unattended`. 로그인은 브라우저에서 기기 승인(TV 로그인 방식). 새 주소로 받은 서버 열쇠 지문이 기존과 같은지 확인한 뒤 SSH 설정을 바꿨다.

## 면접에서 이야기할 포인트

- **"DB가 막을 수 있는 건 DB가 막는다"**: CHECK, 복합 외래 키, `NULLS NOT DISTINCT`로 잘못된 시드를 행 단위로 거부하고, DB가 볼 수 없는 "데이터 전체의 충분함"은 품질 테스트로 나눴다.
- **멱등 시드와 트랜잭션**: 전부 지우고 다시 넣는 방식은 나중에 카탈로그를 참조할 데이터(꽃 재료)까지 지운다. 그래서 upsert를 골랐고, 일부만 들어가지 않게 한 트랜잭션으로 묶었다. drop이 롤백을 대신해 주는 Rust의 RAII도 함께 설명할 수 있다.
- **빌드 캐시 함정**: 테스트가 옛 마이그레이션으로 통과할 수 있는 문제를 발견하고 build.rs로 막았다. "테스트가 통과한다"와 "테스트가 최신 코드를 검사한다"는 다르다.
- **AI 프롬프트를 고려한 스키마**: 지난 검증에서 색 이름이 애매하면 AI가 틀렸기 때문에, 영어 이름 컬럼을 두고 한 꽃 안에서 겹치지 않게 했다.

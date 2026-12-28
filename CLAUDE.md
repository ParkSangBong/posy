# CLAUDE.md — posy 작업 규칙

꽃집에 가기 전에, 내 꽃다발을 먼저 만나 보세요. 꽃 선물 초보를 위한 서비스로, 꽃·색·송이 수·모양·크기를 고르면
사진 같은 미리보기와 예상 가격 범위를 보여주고, 이미지 저장과 공유 링크를 제공한다.

상위 폴더의 CLAUDE.md(한국어 소통, 코딩 원칙)도 함께 적용된다. 이 파일은 posy에만 해당하는 규칙을 담는다.

## 레포 구조

```
crates/bouquet-core   순수 Rust 도메인 로직 (유효성 검사, 레이아웃, 예상 가격). I/O 없음
crates/db             마이그레이션(sqlx), 시드 CSV(seed/)와 적재. `just seed`로 로컬 DB에 넣는다
crates/comfy          ComfyUI HTTP 클라이언트 (재료 생성, Phase 6 워커가 재사용)
crates/recommend      한 문장 추천의 LLM 부분: Ollama 대화, 답 파싱, 고쳐 묻기 (API와 AI 워커가 함께 쓰도록 나눴다)
crates/assets         꽃 재료 일괄 생성 도구. `just assets`(데스크톱 ComfyUI 터널 필요)
crates/render         장면 → 밑그림 SVG → PNG (꽃 재료 합성), 장면 → 사진 AI에 줄 꽃 자리 표(areas). `just guide`로 눈으로 확인 (ADR-0003)
crates/api            Axum + sqlx + PostgreSQL. `just api`로 실행. 미리보기·사진은 DB에, 작업 대기열은 photo_jobs (ADR-0004)
crates/worker         AI 워커: 작업을 가져와 ComfyUI로 사진 만들기(정면은 FLUX 3, 각도는 Qwen, ADR-0025). `just worker`로 실행(Phase 8 전까지 맥에서, ComfyUI는 SSH 터널) (ADR-0005)
apps/web              Next.js (App Router) + TypeScript, 모바일 우선. `just web`으로 실행(/api는 rewrites로 API에). API 타입은 ts-rs 생성(src/api/types, 손으로 고치지 않는다) (ADR-0006)
docs/adr              기술 결정 기록
docs/devlog           Phase별 회고와 학습 노트
```

## 명령

- `just check`: 커밋 전 필수 검사 (Rust fmt·clippy·test + 웹 lint·test·build). CI도 같은 명령을 쓴다.
- `just fmt`: Rust 자동 포맷
- 웹만: `pnpm --filter web <스크립트>` / Rust 크레이트 하나만: `cargo test -p <크레이트>`
- 웹 테스트(Vitest)는 타입을 검사하지 않는다. 타입 오류는 `next build`(just check)에서만 잡히니 커밋 전에 꼭 `just check`까지 본다.

## 진행 방식

- 모든 Phase는 **계획 제시 → 승인 → 구현** 순서. 승인 없이 다음 단계로 넘어가지 않는다.
- 계획에는 목표, 파일 목록, 설계 결정과 대안, 테스트 목록, 질문을 포함한다.
- 애매하면 추측하지 말고 질문한다. 선택지는 장단점과 추천안을 함께 제시한다.
- **함수마다 테스트 코드를 먼저 보여주고 승인받은 뒤 구현한다.** 테스트가 먼저 실패하는 것(Red)을 확인하고 구현으로 통과(Green)시킨다.
- 로직이 있는 모든 함수는 테스트한다. 핵심 로직(레이아웃, 가격, 유효성 검사)은 경계값과 실패 케이스까지.

## 학습 지원

- 사용자는 Rust가 처음이다. Rust 개념(소유권, 라이프타임, 에러 처리, trait 등)이 처음 나올 때 코드에 2~3줄 주석을 달고, 답변에서도 짧게 설명한다.
- `docs/devlog/phase-N.md`는 커밋할 때마다 학습 노트를 덧붙이는 초안으로 유지하고, Phase의 마지막 커밋에서 한 번에 커밋한다.

## 커밋 규칙

- Conventional Commits 접두어 + scope + **한국어 메시지**: `feat(core):`, `fix(api):`, `test(web):`, `chore:`, `ci:`, `docs(adr):` 등
- 한 커밋에는 하나의 논리적 변경. 함수 하나(+그 테스트)가 한 커밋. 설정 작업은 설정 하나가 한 커밋.
- 구현과 테스트는 같은 커밋에 넣는다.
- 본문에는 **왜** 바꿨는지 쓴다.
- 커밋 전에 `just check`를 통과시킨다.
- **커밋마다 메시지 초안을 보여주고 승인받는다.**

## 브랜치와 PR

- main에 직접 커밋하지 않는다. Phase별 브랜치(`phase-1/scaffold` 형식)에서 작업하고 PR로 머지한다.
- PR은 **merge commit**으로 머지한다(squash 금지: 잘게 나눈 커밋 기록을 남기기 위해).

## 렌더링 원칙

- 백엔드가 장면 데이터(꽃별 위치·회전·크기·레이어 순서·포장지)를 계산하고, `render`가 꽃 재료 이미지를 합성해 밑그림 PNG를 만든다. 웹은 PNG를 보여주기만 한다. (ADR-0002)
- 같은 입력 + 같은 seed → 항상 같은 밑그림(결정적). seed를 바꾸면 자연스러운 변형.
- 레이아웃·render·시드 카탈로그를 바꿔 같은 입력·seed의 밑그림이 달라지면 `api`의 `ENGINE_VERSION`을 올리고 골든 테스트 값을 바꾼다(테스트가 깨져서 알려 준다). 저장된 미리보기는 그대로 둔다.
- 정면 사진은 FLUX 3이 글(`worker`의 `front_prompt`)과 꽃 자리 표(`render`의 `areas`)만으로 그린다. 낱말 하나로 송이 수가 달라지니,
  글이나 자리 규칙을 바꾸면 데스크톱에서 다시 시험하고 `WORKFLOW_VERSION`을 올린다. 새 꽃·포장지를 시드에 넣으면 글도 넣는다. (ADR-0025)
- AI 사진화는 꽃 종류·색·송이 수를 반드시 유지한다. 위치는 더 예뻐지면 바뀌어도 된다.
- AI 결과는 결정적이지 않으므로 입력 + seed + 모델·워크플로 버전과 함께 저장해서 다시 쓴다.

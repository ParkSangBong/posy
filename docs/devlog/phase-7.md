# Phase 7 — 웹 화면

- 기간: 2026-12-01 ~ 2026-12-02
- 브랜치: `phase-7/foundation`(PR #13), `phase-7/builder`(PR #14), `phase-7/result`(PR #15), `phase-7/wrapup`
- 목표: `apps/web`(Next.js 16, 모바일 우선)으로 꽃다발 만들기 화면(`/`)과 결과·공유 화면(`/p/{id}`)을 만든다. 시안(모바일 2장)을 먼저 정하고 구현했다.

## 커밋 기록

| # | 커밋 | 한 줄 요약 |
|---|---|---|
| 1 | `chore(web): /api 요청을 API 서버로 넘기는 rewrites와 just web 추가` | 같은 주소라 CORS 불필요 |
| 2 | `feat(api): ts-rs로 웹이 쓸 TypeScript 타입 생성` | 19개 타입, kind 판별 유니온 |
| 3 | `ci: 생성된 TypeScript 타입이 Rust 타입과 같은지 확인` | `git status --porcelain` |
| 4 | `feat(web): API 함수 fetchCatalog·createPreview·getPreview 추가` | 실패는 값으로(invalid·not_found·network·unexpected) |
| 5 | `feat(web): 검사 에러·경고를 한국어 문장으로 바꾸는 함수 추가` | 에러 10종·경고 4종, 은/는 |
| 6 | `feat(web): 레이아웃을 한국어로 바꾸고 Noto Sans KR과 사이트 소개 추가` | `lang="ko"`, next/font |
| 7 | `feat(web): 송이 수 합계 함수 stemTotal 추가` | 서버와 같은 규칙 |
| 8 | `feat(web): 크기별 송이 수 범위와 상태 함수 추가` | 최소·권장·최대 경계값 |
| 9 | `feat(web): 꽃 송이 수를 정하는 함수 setStems 추가` | 더하기·바꾸기·빼기, 원본 불변 |
| 10 | `feat(web): 고른 값 타입 Selection과 API 입력 변환 toInput 추가` | 한 송이면 size null |
| 11 | `test(web): 테스트마다 그린 화면을 지우는 setup 추가` | `afterEach(cleanup)` |
| 12 | `feat(web): 꽃다발 만들기 화면에 모양·크기·포장지 선택 추가` | 서버 컴포넌트 + `connection()` |
| 13 | `feat(web): 꽃말·제철 표시 함수 krMeaning·cautionMeanings·inSeason 추가` | |
| 14 | `feat(web): 꽃 목록과 아래에서 올라오는 꽃 고르기 창 추가` | `<dialog>` |
| 15 | `feat(web): 송이 수 아래 바와 미리보기 만들기 추가` | 범위 밖이면 버튼 막기, 422 문장 |
| 16 | `feat(web): /?from={id}로 예전 꽃다발을 다시 고르기` | `fromInput` |
| 17 | `feat(web): 받침에 따라 과/와를 붙이는 withAnd 추가` | |
| 18 | `feat(web): 결과 화면 제목·부제 함수 bouquetTitle·bouquetSubtitle 추가` | "튤립과 장미 7송이" |
| 19 | `feat(web): 결과 화면 /p/[id]의 틀과 한국어 404 추가` | `notFound()` |
| 20 | `feat(web): 사진화 상태를 3초마다 확인하는 usePhotoStatus 추가` | polling, 정리 함수 |
| 21 | `feat(web): 결과 화면에 사진·밑그림 전환과 사진화 상태 안내 추가` | "AI 사진" 배지 |
| 22 | `feat(web): 결과 화면에 고른 꽃 목록과 조심할 꽃말 경고 추가` | 제목은 주인공 꽃부터 |
| 23 | `feat(web): 결과 화면에 이미지 저장·링크 공유·다른 배치 보기 추가` | Web Share → 복사 |
| 24 | `feat(web): 결과 화면 공유 카드(Open Graph) 추가` | `generateMetadata`, `metadataBase` |
| 25 | `docs(adr): 웹 구조 기록(ADR-0006)` | |
| 26 | `docs: README·CLAUDE.md에 Phase 7 결과 반영` | 스크린샷 3장 |
| 27 | `docs(devlog): Phase 7 회고와 학습 노트 작성` | 이 문서 |

테스트: 웹 141개(12개 파일). Rust 쪽은 ts-rs 내보내기 테스트만 늘었다. `just check` 약 50초.

## 화면 흐름

```
/ 꽃다발 만들기 (서버가 카탈로그를 읽어 넘김, ?from={id}면 예전 고른 값)
  모양 → 크기(한 송이면 숨김) → 꽃(역할별, ± / 아래에서 올라오는 고르기 창) → 포장지
  아래 고정 바: N송이 · 권장 범위 막대 · 안내 · [미리보기 만들기]
     │ POST /api/previews  (422면 그 자리에서 한국어 문장)
     ▼
/p/{id} 결과 = 공유 링크 (서버가 미리보기·카탈로그를 읽음, 공유 카드도)
  밑그림 → 3초마다 확인 → 사진(AI 사진 배지, 사진·밑그림 전환)
  제목·부제, 고른 꽃·꽃말, 조심할 꽃말 경고
  [이미지 저장] [링크 공유] [다른 배치 보기] [다시 고르기(/?from={id})]
```

시안은 claude.ai 디자인 Artifact로 먼저 2장(만들기, 결과)을 만들어 고른 뒤 구현했다. 시안에 없던 "꽃 고르기 창"은 구현 중에 선택지를 보여 주고 정했다(아래에서 올라오는 창, 처음엔 한 송이씩).

## 설계 결정 (자세한 이유는 ADR-0006)

| 결정 | 이유 |
|---|---|
| Next.js `rewrites`로 `/api/*`를 API에 | 같은 주소라 CORS가 없고, API가 주는 이미지 주소를 그대로 쓴다 |
| ts-rs로 Rust → TS 타입, CI가 최신인지 확인 | Rust 타입을 바꾸면 웹이 컴파일되지 않거나 CI가 알린다 |
| API 함수는 throw 대신 결과 값 | 화면이 kind별로 나눠 처리(422는 문장, 나머지는 안내) |
| 문장은 웹이, kind별 switch로 | kind가 늘면 TS가 빠진 곳을 알려 준다 |
| 카탈로그·미리보기는 서버 컴포넌트가 요청마다 | 로딩 화면이 없고, 공유 카드도 같은 데이터. `connection()`으로 빌드 때 미리 그리지 않음 |
| 고른 값은 순수 함수 | React 없이 경계값까지 테스트, 서버 검사와 같은 규칙 |
| 사진화 상태는 3초 polling | API를 고치지 않는다. 1분 걸리는 일에 3초 지연은 괜찮다 |
| 다시 고르기 `/?from={id}`, 다른 배치는 seed 없이 POST | 링크라 다른 기기에서도 된다. seed는 서버가 뽑는다 |
| 저장 `<a download>` + 카카오톡 안내는 늘 | UA로 나누면 서버와 브라우저 화면이 달라진다 |
| 공유 카드 이미지는 사진 → 없으면 밑그림, 크기는 적지 않음 | 사진(944×1104)과 밑그림(800×1000) 크기가 다르다 |

## 학습 노트

### 처음 나온 개념 (Next.js 16 · React 19 · 테스트)

| 개념 | 한 줄 설명 | 비유 |
|---|---|---|
| 서버 컴포넌트(async 함수) | 서버에서 데이터를 읽고 HTML로 보낸다 | Express 템플릿 렌더 |
| `"use client"` | 상태·클릭이 있는 컴포넌트만 브라우저에서 돈다 | |
| `connection()` | "요청이 올 때까지 그리지 마라". 빌드 때 미리 그리기를 막는다 | |
| `PageProps<"/p/[id]">` | 경로에서 만든 타입. `params`·`searchParams`가 Promise | |
| `notFound()` | 던져서 멈추고 같은 폴더의 `not-found.tsx`를 404로 그린다 | `throw new HttpError(404)` |
| `generateMetadata` + `metadataBase` | 화면마다 title·og:*. 같은 fetch는 한 요청 안에서 한 번만(memoize) | |
| `title.template` | 하위 화면 title에 "\| posy"를 붙인다. openGraph에는 적용되지 않음 | |
| `next/font/google` | 빌드 때 글꼴을 받아 우리 서버에서 준다(Google 요청 없음) | |
| Tailwind 4 `@theme` | `--color-accent` → `bg-accent`·`text-accent` | CSS 변수 + 유틸리티 |
| `useEffect` 정리 함수 | 떠날 때·다시 실행 전에 불린다(타이머·늦은 응답 치우기) | Rust의 `Drop` |
| `useState(() => …)` | 처음 그릴 때 한 번만 시작 값을 계산 | |
| `<dialog>` + `showModal()` | Esc·뒤 화면 막기·포커스를 브라우저가 해 준다 | |
| ts-rs `#[derive(TS)]`, `#[ts(export)]` | serde 규칙을 읽어 TS 타입을 만들고, `cargo test` 때 파일로 쓴다 | |
| `#[ts(as = "Role")]`, `#[ts(type = "…")]`, `#[ts(optional)]` | String 필드의 TS 타입만 좁히기, `seed?: number` | |
| `.cargo/config.toml`의 `[env]` | cargo가 빌드·테스트 때 넣는 환경 변수(`relative = true`) | `.env` |

### 한국어 다루기

- 은/는·과/와: 한글 음절은 U+AC00부터 받침 28가지씩 놓여 있어서 `(code - 0xAC00) % 28 === 0`이면 받침이 없다. 한글이 아니면 "은(는)".
- 을/를·이/가가 필요한 자리는 문장을 바꿔 피했다("줄이 두 개예요", "‘헛된 사랑’도 있어서", "조심할 꽃말이 있어요: ‘…’").
- `word-break: keep-all`: 없으면 "드려/요."처럼 단어 중간에서 줄이 바뀐다(모바일 화면에서 발견).

### 테스트 방법

- **순수 함수 먼저**: 송이 수·범위·문장·제목을 React 없이 경계값까지(S 크기 2·3, 4·5, 10·11, 15·16송이).
- **fetch 가짜**: `vi.stubGlobal("fetch", …)` + `Response.json(body, { status })`. 주소별로 다른 응답을 주는 가짜로 서버 컴포넌트를 테스트했다.
- **서버 컴포넌트**: async 함수라 `render(await Home(props()))`로 그린다. `notFound`는 "던지기만 하는 가짜"로 바꿔 `rejects.toThrow`.
- **Next.js 모듈 가짜**: `vi.mock("next/navigation")`·`vi.mock("next/server")`. `vi.mock`은 파일 맨 위로 끌어올려지므로 그 안에서 쓸 `push` 가짜는 `vi.hoisted`로 함께 올린다.
- **시간**: `vi.useFakeTimers()` + `act(() => vi.advanceTimersByTimeAsync(3000))`로 polling 3초를 즉시 흘리고 fetch 응답까지 처리. `renderHook`으로 훅만.
- **브라우저 API**: jsdom에 없는 `showModal`은 setup에서 대역, `navigator.share`·`clipboard`는 `Object.defineProperty`로 붙였다가 뗀다. 응답을 끝내지 않는 fetch(`new Promise(() => {})`)로 "만드는 중…" 상태.
- **눈으로**: 기능마다 `just api` + `just web`을 띄워 모바일 크기(375×812) 브라우저에서 확인했다. README 스크린샷은 배포 빌드(`next start`)를 Chrome DevTools Protocol로 390×844(DPR 2)로 찍었다.

## 막혔던 것

### 1. 테스트는 통과하는데 `just check`가 실패 (두 번)
- Vitest는 타입을 지우고 실행만 한다. 타입 검사는 `next build`에서만 돈다.
- ① 서버 컴포넌트 테스트에 `{ searchParams }`만 넘겼는데, Next.js가 만든 `PageProps`에는 `params`도 있었다.
- ② `"share" in navigator`로 나눴더니, lib.dom 타입상 share는 늘 있어서 "없다" 쪽에서 `navigator`가 `never`가 됐다(`clipboard`가 없다는 에러). `typeof navigator.share === "function"`으로 바꿨다.
- 그래서 CLAUDE.md에 "웹 테스트는 타입을 검사하지 않으니 `just check`까지 본다"를 적었다.

### 2. 화면 테스트가 둘이 되자 "같은 이름의 group이 여럿"
- Testing Library는 전역 `afterEach`가 있을 때만 테스트마다 화면을 지운다. Vitest는 globals가 꺼져 있으면 전역 `afterEach`가 없다 → setup 파일에서 `cleanup`을 직접 등록.

### 3. 서버 컴포넌트 테스트에서 "invariant expected app router to be mounted"
- 페이지가 그리는 `Builder`가 `useRouter`를 써서, 페이지 테스트에도 `next/navigation` 가짜가 필요했다.

### 4. 제목이 필러부터 시작
- 실제 미리보기에서 "왁스플라워, 프리지아 외 3종"이 나왔다. 필러(왁스플라워)가 4송이로 가장 많아서였다. 주인공 꽃 → 필러, 같은 역할에서 송이 수 순으로 고쳤다(`Number(a.filler) - Number(b.filler) || b.stems - a.stems`).

### 5. 스크린샷이 잘리고, 꽃이 비어 나옴
- headless Chrome은 창 최소 너비(약 500px)가 있어 390px로 찍으면 오른쪽이 잘렸다 → DevTools Protocol의 `Emulation.setDeviceMetricsOverride`로 크기를 직접 지정.
- 내 스크립트가 `name=url`을 모든 `=`에서 나눠 `?from=` 뒤를 잘라 먹었다(만들기 화면이 0송이로 찍힘). 서버 HTML을 curl로 보니 꽃이 제대로 그려져 있어서 원인이 스크립트임을 알았다. 첫 `=`에서만 나눈다.

### 6. 사진 크기가 밑그림과 다름
- 공유 카드 이미지에 800×1000을 적으려다, DB의 PNG 머리를 확인하니 사진은 944×1104였다. 크기는 적지 않았다.

## 회고

- 시안을 먼저 정하고(코드 커밋 없이) 구현하니, 화면 구조를 다시 짜는 일이 없었다. 시안에 없던 부분(꽃 고르기 창)만 구현 중에 물었다.
- Phase 5에서 API 계약(422 + kind, 201/200, 사진 상태)을 테스트로 고정해 두고, 7-1에서 ts-rs로 타입을 이어 붙여서, 화면은 "값 → 화면"만 신경 쓰면 됐다.
- 순수 함수를 먼저 만들고 화면에 붙이는 순서가 테스트를 빠르게 했다(141개, 약 3초).
- 아쉬운 점: 워커가 꺼져 있으면 "보통 1분쯤" 안내가 맞지 않고 화면이 계속 묻는다. 공유 카드가 카카오톡에서 어떻게 보이는지는 공개 주소가 생기는 Phase 8에서야 안다. 꽃 썸네일이 없다.
- 다음: 받은 피드백(잎이 너무 크고 많아 보인다)으로 "초록 소재 개선"을 먼저 하고, 그다음 Phase 8(배포).

## 면접에서 이야기할 포인트

- **타입이 언어 경계를 넘는다**: Rust의 serde 규칙(`tag = "kind"`)이 ts-rs로 TS 판별 유니온이 되고, 웹의 kind별 switch가 빠진 경우를 컴파일 에러로 잡는다. CI가 생성 파일이 최신인지 확인한다.
- **서버·클라이언트 경계**: 데이터 읽기와 공유 카드는 서버 컴포넌트, 상태·클릭은 클라이언트 컴포넌트. API가 없는 빌드 환경에서 에러 화면이 정적으로 굳지 않게 `connection()`을 쓴 이유.
- **같은 규칙을 두 번 쓰지 않기**: 송이 수 합계(잎 제외)를 서버 검사와 같은 규칙으로 맞추고, 경고 문장은 만들기·결과 화면이 같은 함수로 만든다.
- **테스트의 사각지대를 안 것**: Vitest가 타입을 안 본다는 걸 실패 두 번으로 알고, 커밋 전 검사(`just check`)와 작업 규칙에 반영했다.
- **한국어 UI 디테일**: 받침에 따른 조사, `word-break: keep-all`, 카카오톡 인앱 브라우저의 저장 제약.

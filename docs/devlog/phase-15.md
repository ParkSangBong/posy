# Phase 15 — 보안 헤더

- 기간: 2026-12-10
- 브랜치: `phase-15/security-headers`

## 목표

posy.quitelog.com의 모든 응답에 보안 헤더를 걸어 이용자를 지킨다(클릭재킹, 외부 스크립트·전송, 형식 짐작, 주소 유출).
결정과 대안은 [ADR-0010](../adr/0010-security-headers.md). CSP는 인라인 스크립트를 `'unsafe-inline'`으로 허용하기로 했다(사용자 결정).

## 계획

| # | 커밋 | 내용 |
|---|---|---|
| 1 | `feat(web): 보안 헤더 목록 함수` | `securityHeaders(isDev)`와 테스트 |
| 2 | `feat(web): 모든 응답에 보안 헤더 걸고 X-Powered-By 숨기기` | `next.config.ts`의 `headers()`, `poweredByHeader: false` |
| 3 | `docs: Phase 15 보안 헤더 ADR-0010과 README·security.md 정리` | ADR-0010, security.md, README |
| 4 | `docs: /api 응답에도 운영에서 보안 헤더가 붙는 것 바로잡기` | 운영 확인 결과로 ADR-0010·security.md 수정 (PR #34 머지 뒤) |
| 5 | `docs(devlog): Phase 15 회고` | 이 문서 |
| 3 | `docs:` | ADR-0010, security.md 상태 표, README Phase 15 줄 |
| 4 | `docs(devlog): Phase 15 회고` | 이 문서 |

확인: `just check`, PR의 Vercel 미리보기 배포에서 `curl -I`로 헤더, 첫 화면 → 만들기 → 결과 → 저장·공유를 해 보고
콘솔 CSP 위반 0개, 머지 뒤 운영 사이트에서 한 번 더.

## 커밋 기록

| # | 커밋 | 한 줄 요약 |
|---|---|---|
| 1 | `feat(web): 보안 헤더 목록 함수` | `securityHeaders(isDev)`, 테스트 5개 |
| 2 | `feat(web): 모든 응답에 보안 헤더 걸고 X-Powered-By 숨기기` | `headers()`, `poweredByHeader: false`, 테스트 2개 |

## 학습 노트

### 15-1 보안 헤더 목록 함수

- 헤더를 `next.config.ts`에 바로 적지 않고 함수로 뺐다. 설정 파일은 Next가 읽는 곳이라 테스트하기 어렵고, 함수는 Vitest로 바로 확인할 수 있다.
- 테스트는 CSP 문자열을 통째로 비교하지 않고 `;`로 나눠 지시어마다 비교한다. 지시어 순서가 바뀌어도 깨지지 않고, 어느 지시어가 틀렸는지 바로 보인다.
- `...(isDev ? ["'unsafe-eval'"] : [])`: 조건에 따라 배열에 값을 넣거나 빼는 TypeScript 관용구. 빈 배열을 펼치면 아무것도 더해지지 않는다.

### 15-2 next.config에 걸기

- 경로는 Next 16 공식 CSP 문서("Without Nonces")처럼 `source: "/(.*)"`로 했다. 이 프로젝트의 Next는 학습 데이터와 다를 수 있어서
  `node_modules/next/dist/docs`를 먼저 읽었다(`apps/web/AGENTS.md`).
- `isDev`는 `process.env.NODE_ENV === "development"`. Vitest는 `test`라서 테스트는 운영 헤더를 본다.
- 로컬 운영 빌드(`next build` + `next start`)에서 확인: 페이지 응답에 헤더 다섯 개가 붙고 `x-powered-by`가 사라졌다.
  첫 화면 → 카네이션 5송이 만들기 → 결과 → 배치 보기까지 콘솔에 CSP 위반이 없었다.
- 예상과 달랐던 것: 웹을 거친 `/api` 응답(rewrites로 외부 API에 넘김)에는 `headers()`가 붙지 않았다. ADR-0010에 고쳐 적었다.

### 15-3 운영에서 확인 (PR #34 머지 뒤)

- PR의 Vercel 미리보기는 Vercel 로그인 보호가 걸려 있어 열지 못했다. 브라우저 패널에서는 로그인도 막혔다.
  보호를 끄거나 우회 토큰을 만드는 대신, 로컬 운영 빌드 결과를 믿고 머지한 뒤 운영에서 확인했다.
- 운영 첫 화면: 헤더 다섯 개가 붙고 `x-powered-by`가 사라졌다. 머지 직후 한 번은 이전 배포의 응답(헤더 없음)이 왔다. 배포가 바뀌는 사이였다.
- 첫 화면 → 꽃 고르기 창까지 콘솔 메시지 0개, 글꼴 정상. 새 꽃다발은 만들지 않았다(데스크톱 GPU 작업이 생긴다).
- 로컬과 달랐던 것: Vercel에서는 웹을 거친 `/api` 응답에도 헤더가 붙는다. ADR-0010과 security.md를 바로잡았다.

## 회고

- **잘 된 것**: 이 버전 Next의 공식 문서(`node_modules/next/dist/docs`)를 먼저 읽어 "nonce 없이" 예시와 같은 모양으로 걸었다.
  헤더 목록을 함수로 빼서 지시어 단위로 테스트했다.
- **아쉬운 것**: 로컬에서 본 것(`/api`에 헤더가 안 붙음)을 운영에서도 그럴 거라고 문서에 먼저 적었다가 고쳤다.
  배포 환경마다 다를 수 있는 동작은 "확인 필요"로 적고 확인한 뒤에 단정한다.
- **확인하지 않은 것**: 운영에서 결과 화면(사진, 저장, 공유)은 CSP 아래에서 직접 보지 않았다. 로컬 운영 빌드에서 결과·배치 보기까지만 봤다.
  다음에 꽃다발을 만들 때 콘솔을 한 번 본다.

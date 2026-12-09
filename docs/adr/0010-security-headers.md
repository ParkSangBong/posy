# ADR-0010: 웹의 모든 응답에 보안 헤더를 걸고, CSP는 인라인 스크립트를 허용(unsafe-inline)한다

- 상태: 채택
- 날짜: 2026-12-10
- 관련: ADR-0006(웹 구조, `/api`는 rewrites), ADR-0007(배포), [docs/security.md](../security.md)

## 배경

실서비스(비상업, 포트폴리오)로 운영하기 전에 이용자를 지키는 보안을 정리했다([security.md](../security.md)).
2026-12-09에 운영 사이트 응답을 보니 HTTPS 강제(HSTS 2년)는 Vercel이 보내지만 다른 보안 헤더가 없었다.

- 다른 사이트가 posy를 투명하게 덮어 클릭을 훔칠 수 있다(클릭재킹).
- 혹시 스크립트가 끼어들면 외부 주소의 스크립트·이미지를 불러오거나 외부로 데이터를 보낼 수 있다.
- 브라우저가 파일 형식을 짐작해 이미지를 스크립트처럼 다룰 여지가 있다.
- 다른 사이트로 나갈 때 꽃다발 주소 전체가 넘어간다.
- `x-powered-by: Next.js`로 프레임워크를 알려 준다.

코드와 운영 페이지에서 확인한 것:

- Next.js 16.4.6. 미들웨어(proxy)가 없고 페이지는 정적으로 캐시된다.
- 페이지에 Next가 넣는 인라인 스크립트(`self.__next_f.push(...)`)가 6개 있고, 꽃 색 견본 등에 인라인 style 속성을 쓴다.
- 외부 주소를 쓰는 곳이 없다. 글꼴은 `next/font`가 빌드 때 받아 우리 서버에서 주고, 이미지와 API는 같은 주소의 `/api`다. 분석 스크립트가 없다.
- 이용자가 글을 쓰는 칸이 없고 `dangerouslySetInnerHTML`도 없다.

## 결정

1. **`next.config.ts`의 `headers()`로 모든 경로(`/:path*`)에 아래 헤더를 건다.** 헤더 목록은 함수(`securityHeaders`)로 따로 빼서 테스트한다.

   | 헤더 | 값 |
   |---|---|
   | `Content-Security-Policy` | `default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'` |
   | `X-Frame-Options` | `DENY` (`frame-ancestors`를 모르는 오래된 브라우저용) |
   | `X-Content-Type-Options` | `nosniff` |
   | `Referrer-Policy` | `strict-origin-when-cross-origin` |
   | `Permissions-Policy` | `camera=(), microphone=(), geolocation=()` |

2. **CSP는 인라인 스크립트를 `'unsafe-inline'`으로 허용한다.** Next가 넣는 인라인 스크립트가 있어서 허용하지 않으면 페이지가 동작하지 않는다.
   posy에는 스크립트가 끼어들 길(이용자 글, `dangerouslySetInnerHTML`)이 거의 없고, nonce로 막는 대가(캐시 손실, 함수 호출 증가)가 크다.
3. **개발(`next dev`)에서만 `script-src`에 `'unsafe-eval'`을 더한다.** Next 개발 서버가 `eval`을 쓴다. 운영에는 넣지 않는다.
4. **`poweredByHeader: false`로 `X-Powered-By`를 없앤다.**
5. **HSTS는 Vercel이 보내는 값(2년)을 그대로 둔다.**
6. **Report-Only 기간 없이 바로 건다.** 위반 보고를 받을 주소가 없다. 대신 PR의 Vercel 미리보기 배포에서 첫 화면 → 만들기 → 결과 → 저장·공유를 해 보고 콘솔에 CSP 위반이 없는지 확인한다.

## 고려한 대안

| 대안 | 장점 | 채택하지 않은 이유 |
|---|---|---|
| CSP nonce(요청마다 다른 난수) | 끼어든 인라인 스크립트까지 막는 진짜 XSS 방어 | proxy를 새로 두고 모든 페이지가 요청마다 새로 그려져 캐시가 사라진다. Vercel 함수 호출이 늘어난다. posy에는 스크립트가 끼어들 길이 거의 없다 |
| 인라인 스크립트 해시 | 캐시를 지킨다 | Next가 넣는 인라인 스크립트 내용이 페이지와 빌드마다 달라 해시를 미리 알 수 없다 |
| `vercel.json`에 헤더 | Next 설정을 건드리지 않는다 | 로컬과 테스트에서 확인할 수 없다 |
| Report-Only로 먼저 걸기 | 깨지는 것 없이 위반을 모은다 | 보고 받을 주소가 없어 결국 콘솔로 본다. 미리보기 배포에서 보는 것과 같다 |
| API(Axum)에도 같은 헤더 | Cloud Run 주소로 직접 불러도 붙는다 | 웹을 거친 `/api` 응답에는 운영(Vercel)에서 이미 붙는다. 직접 호출은 [backlog](../backlog.md) 6번에서 함께 막는다 |

## 결과

좋은 점

- 외부 주소의 스크립트·이미지·글꼴 불러오기와 외부로 보내는 요청이 막힌다. 다른 사이트가 posy를 끼워 넣지 못한다.
- 페이지는 지금처럼 정적으로 캐시되고 비용이 늘지 않는다.

감수할 점

- **`'unsafe-inline'`이라 페이지 안에 끼어든 인라인 스크립트는 CSP가 막지 못한다.** 이용자 글 입력이나 HTML을 그대로 넣는 기능을
  더하게 되면 nonce를 다시 검토한다.
- 외부 서비스(분석, 지도, 외부 이미지 등)를 붙이려면 CSP에 그 주소를 더해야 한다. 잊으면 조용히 막힌다.
- Vercel 미리보기 배포에 뜨는 Vercel 툴바가 CSP에 막혀 보이지 않는다. 운영 사이트에는 영향이 없다.
- **`/api` 응답은 Vercel에서만 이 헤더가 붙는다.** 운영(Vercel)에서는 웹을 거친 `/api` 응답(JSON, 이미지)에도 다섯 헤더가
  모두 붙는다(2026-12-10 확인). 로컬 `next start`에서는 외부 API로 넘기는 rewrites 응답에 `headers()`가 적용되지 않았다.
  Cloud Run 주소로 직접 부를 때는 붙지 않으므로, API 쪽 헤더는 backlog 6번(직접 호출 막기)에서 함께 본다.

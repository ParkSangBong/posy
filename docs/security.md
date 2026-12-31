# posy 보안 정리

실서비스(비상업, 포트폴리오)로 운영하기 전에, **서비스와 사이트를 쓰는 사람을 지키는 보안**을 어디서부터 볼지 정리한다.
"확인 필요"라고 적은 것은 아직 직접 확인하지 않은 내용이다. 정하기 전에 먼저 확인한다.

## 1. 지키려는 것

- **사용자**: 사이트를 여는 사람이 가짜 페이지, 끼워 넣은 스크립트, 엿보기에 당하지 않게 한다.
- **서비스**: 누군가 한도를 다 써 버리거나, 공격으로 사이트가 멈추거나, 다른 사람의 꽃다발 사진이 바뀌지 않게 한다.

## 2. 지금 상태 (2026-12-09, 운영 사이트 응답과 코드로 확인)

| 항목 | 상태 | 뜻 |
|---|---|---|
| HTTPS와 HSTS | 됨 | Vercel이 `strict-transport-security: max-age=63072000`(2년)을 보낸다. 브라우저가 항상 암호화된 연결로만 연다 |
| 사용자 입력 | 안전한 편 | 자유롭게 글을 쓰는 칸이 없다. 꽃·색·송이 수를 고르기만 하고, API(`bouquet-core`)가 다시 검사한다 |
| 스크립트 끼워 넣기(XSS) | 안전한 편 | 웹 코드에 `dangerouslySetInnerHTML`이 없다. React가 글자를 자동으로 이스케이프한다 |
| 쿠키·추적 | 없음 | 쿠키, localStorage, 외부 분석 스크립트를 쓰지 않는다. 로그인도 없다 |
| 공유 링크 추측 | 막힘 | 미리보기 주소는 암호용 난수로 만든 10글자다. 남의 꽃다발 주소를 번호 매기듯 찾아낼 수 없다 |
| 오류 메시지 | 짧음 | 없는 주소는 `{"error":"not_found"}`만 준다. 내부 정보를 보여 주지 않는다 |
| 사진 바꿔치기 | 토큰으로 막음 | 사진은 `WORKER_TOKEN`이 있어야 올릴 수 있다. PNG·JPEG가 아니면 거절한다 |
| 남용(비용) | 막힘 | 새 미리보기 하루 200개, 모양 그림은 서버마다 하루 1,000번(Phase 41, [ADR-0024](adr/0024-pick-a-form.md)), 모양을 작은 AI 사진으로 바꾸기는 하루 100번(Phase 46, [ADR-0026](adr/0026-pick-from-photos.md)), Cloud Run 최대 2대, 예산 5,000원에서 자동 차단 |
| 남용(한 사람이 독차지) | 막힘 (Phase 17) | 새 미리보기를 IP당 최근 24시간 50개로 제한한다. 넘으면 429 `ip_limit`. 원래 IP를 24시간만 DB에 두고 지운다([ADR-0011](adr/0011-proxy-guard.md)). 작은 AI 사진은 서버마다 IP당 10번이고, 횟수는 서버 메모리에서만 세고 저장하지 않는다 |
| 아주 무거운 요청 하나 | 막힘 (2026-12-30) | 꽃은 크기마다 정한 송이 수까지, 잎 소재는 모두 합쳐 50줄기까지만 받고 넘으면 그리기 전에 거절한다. 그전에는 잎의 수를 막지 않아, 몇만 줄기를 그리게 해서 서버를 멈출 수 있었다 |
| Cloud Run 주소 | 거절함 (Phase 17) | 웹 서버가 붙인 비밀 헤더가 없으면 API가 403으로 거절한다. 주소 자체는 열려 있다. `/api/health`와 워커 경로는 따로 둔다 |
| 보안 헤더 | 됨 (Phase 15) | 페이지 응답에 CSP(`unsafe-inline`), `X-Frame-Options: DENY`, `nosniff`, Referrer-Policy, Permissions-Policy를 걸고 `x-powered-by`를 없앴다([ADR-0010](adr/0010-security-headers.md)). 운영에서는 웹을 거친 `/api` 응답에도 붙는다. Cloud Run 주소로 직접 부르면 붙지 않는다 |
| 봇·나라 차단 | 없음 | 누구나 몇 번이든 부를 수 있다 |

## 3. 할 일 (효과가 큰 순서)

### 3-1. 보안 헤더 넣기 (사용자 보호, 작은 작업) ✅ Phase 15

`next.config.ts`의 `headers()`에 넣는다. 코드 몇 줄이고 비용이 없다.

| 헤더 | 막는 것 |
|---|---|
| `Content-Security-Policy` | 혹시 스크립트가 끼어들어도 우리 주소가 아닌 곳의 스크립트·이미지를 실행하지 못하게 한다 |
| `frame-ancestors 'none'`(CSP 안) 또는 `X-Frame-Options: DENY` | 다른 사이트가 posy를 투명하게 덮어 클릭을 훔치는 것(클릭재킹) |
| `X-Content-Type-Options: nosniff` | 브라우저가 이미지를 스크립트로 착각해 실행하는 것 |
| `Referrer-Policy: strict-origin-when-cross-origin` | 다른 사이트로 나갈 때 꽃다발 주소 전체가 넘어가는 것 |
| `Permissions-Policy` | 쓰지 않는 카메라·마이크·위치 권한 요청 |
| `poweredByHeader: false` | 프레임워크 이름을 알려 주지 않는다(작은 효과) |

CSP는 Next.js가 넣는 인라인 스크립트 때문에 잘못 걸면 사이트가 깨진다. 처음에는 `Content-Security-Policy-Report-Only`로 걸어 무엇이 막히는지 본 뒤 바꾼다.

### 3-2. Cloud Run 직접 호출 막기 + IP당 제한 (서비스 보호, [backlog](backlog.md) 6번) ✅ Phase 17

추천안(비밀 헤더)으로 했다. 결정과 대안은 [ADR-0011](adr/0011-proxy-guard.md).

| 방법 | 장점 | 단점 |
|---|---|---|
| 웹 서버가 비밀 헤더를 붙이고, API는 그 헤더가 없으면 거절(추천) | 무료. IP당 제한을 믿을 수 있게 된다 | Cloud Run 주소 자체는 열려 있다(거절만 한다) |
| Cloud Run을 내부 전용으로 바꾸고 로드밸런서 + Cloud Armor를 앞에 둔다 | 주소가 닫히고 나라 차단도 GCP에서 한다 | 로드밸런서에 시간당 요금이 붙는다. 비상업 포트폴리오에는 과하다 |

이게 먼저 돼야 웹 앞단의 봇·나라 차단(3-3)이 의미가 있다. 아니면 공격자는 Cloud Run 주소로 돌아간다.

### 3-3. 봇·스캐너·나라 거르기 (서비스 보호)

- 인터넷에 열린 주소는 어느 나라든 봇이 하루 종일 두드린다(`/.env`, `/wp-admin` 같은 주소). posy에는 그런 주소가 없어 404로 끝난다.
- 나라 차단은 소음을 줄일 뿐이다. 공격자는 다른 나라 서버나 VPN을 쓰면 된다. 그래서 3-1, 3-2 뒤에 얹는 층이다.
- 먼저 Vercel 로그와 Cloud Run 로그를 1~2주 보고, 실제로 어떤 요청이 어디서 오는지 확인한 뒤 규칙을 정한다.

| 방법 | 장점 | 단점 |
|---|---|---|
| Vercel Firewall 규칙(추천) | 이미 쓰는 곳이라 새 서비스가 없다 | Hobby 플랜에서 쓸 수 있는 규칙 수와 기능은 확인 필요 |
| Cloudflare(무료)를 Vercel 앞에 둔다 | 나라 차단, 봇 거르기가 넉넉하다 | DNS를 Squarespace에서 옮겨야 한다. Vercel이 앞단 프록시를 권하지 않는다는 점 확인 필요 |

막는 범위도 정해야 한다. 해외에 사는 사람이 공유 링크를 열 수 있으니 결과·공유 페이지(`/p/...`)는 열어 두고,
새 미리보기를 만드는 요청(`POST /api/previews`)만 막거나 "확인(챌린지)"을 거는 방법이 있다.

### 3-4. 사진을 올리는 열쇠 지키기 (사용자 보호)

`WORKER_TOKEN`이 새면 누군가 남의 꽃다발 사진을 다른 이미지로 바꿔 공유 페이지에 보이게 할 수 있다.

- 토큰은 Secret Manager와 데스크톱 워커에만 있다. 교체 방법은 README에 있다.
- 새는 것이 의심되면 바로 교체한다. 주기적으로 바꾸는 것도 검토한다.

### 3-5. 의존성 취약점 (사용자·서비스 보호) ✅ Phase 25

- 우리가 쓰는 라이브러리(npm, Rust crate)에 취약점이 생기면 그대로 사이트의 취약점이 된다.
- GitHub Dependabot 알림을 켰다(2026-12-15). 의존성 그래프가 Cargo(350개)와 npm(539개) 패키지를 모두 본다.
  자동 PR(보안 업데이트)은 켜지 않았다. 알림을 보고 직접 올린다.
- 켜자마자 잡힌 4건(eslint가 쓰는 `cross-spawn` critical 1·high 2, `minimatch` low 1)은 모두 개발 도구 쪽이고
  Windows에서 명령을 실행할 때의 문제라 사이트에는 영향이 없었다. 범위 안에서 올려 `pnpm audit` 0건으로 만들었다.
- CI에 `pnpm audit`을 넣지 않았다. 우리가 바꾸지 않아도 새 취약점이 발표되면 CI가 깨져서, 알림으로 충분하다고 봤다.

### 3-6. 양자내성 암호 (우선순위 낮음)

- 걱정하는 것은 "지금 오가는 암호문을 저장해 뒀다가 양자컴퓨터로 나중에 푸는 것"이다.
- posy는 HTTPS를 직접 처리하지 않는다. Vercel, Google, Neon이 처리하므로 그 회사들이 바꾸는 것을 따라간다.
- posy가 주고받는 것은 꽃다발 선택과 이미지이고 로그인·개인정보가 없어서 잃을 것이 적다.
- 확인 방법: 크롬 개발자 도구 Security 탭에서 posy의 키 교환 방식이 `X25519MLKEM768`인지 본다(확인 필요).
- 운영자 쪽 맥 → 데스크톱 SSH는 양자내성이 아니다(2026-12-10 확인). 접속할 때 맥 OpenSSH 10.3이
  "store now, decrypt later 공격에 취약할 수 있으니 서버를 올리라"고 경고한다. 데스크톱의 Windows OpenSSH가
  양자내성 키 교환을 지원하지 않는다는 뜻이다. 이 연결은 Tailscale(WireGuard) 안에서 한 번 더 암호화되고,
  오가는 것은 재료 생성 명령과 이미지라 급하지 않다. 데스크톱 OpenSSH를 올릴지는 나중에 본다.

## 4. 운영자 계정 (참고)

서비스 보안은 결국 운영자 계정에 기대고 있다. GitHub, Google(GCP·Tailscale), Vercel, Neon, Squarespace 계정에
2단계 인증이 켜져 있는지, Squarespace 도메인 이전 잠금이 켜져 있는지 확인한다.

## 5. 추천 순서

1. ~~보안 헤더 (3-1)~~ ✅ Phase 15
2. 로그 1~2주 보기
3. ~~Cloud Run 직접 호출 막기 + IP당 제한 (3-2)~~ ✅ Phase 17
4. ~~Dependabot 또는 audit (3-5)~~ ✅ Phase 25
5. Vercel Firewall 봇·나라 규칙 (3-3)

## 6. 감사 기록 (무엇이 어디에 얼마나 남나, 2026-12-15 확인)

로그인이 없는 서비스라 "누가"는 이용자가 아니라 운영자 계정과 서비스 계정 단위로 남는다.
이용자 행동마다 감사 표를 두지는 않는다. IP를 오래 들고 있어야 해서 "IP는 24시간 뒤 지운다"는 약속과 부딪치기 때문이다.

| 기록 | 남는 것 | 보관 |
|---|---|---|
| GCP 관리 감사 로그(Admin Activity) | Cloud Run 배포, 권한, 비밀 값 같은 설정을 어느 계정이 언제 바꿨는지 | 400일. 끌 수 없고 무료(`_Required` 버킷) |
| Cloud Run 요청 로그 | API 요청 시각·주소·상태 | 30일(`_Default` 버킷) |
| Vercel 로그 | 웹 요청 | 1시간(Hobby) |
| GitHub | 커밋·PR·머지, Actions 실행 기록 | 커밋은 계속, 실행 로그는 90일 |
| Cloud Scheduler 실행 로그 | 매시간 운영 점검을 부른 시각과 응답 코드 | 30일(`_Default` 버킷) |
| DB `photo_jobs` | 사진 작업이 언제 만들어지고 끝났는지, 실패 이유 | 미리보기와 함께 |
| DB `recommend_jobs` | 한 문장 추천 작업이 언제 만들어지고 끝났는지, 답·모델·걸린 시간, 실패 이유 | 계속. 사용자가 쓴 문장만 7일 뒤 지운다(매시간 운영 점검과 새 추천 요청 때, [ADR-0020](adr/0020-recommend-queue.md), [ADR-0013](adr/0013-ops-alerts.md)) |
| DB `deletions` | 운영자가 지운 미리보기 id·이유·시각 | 계속([ADR-0015](adr/0015-deletion-log.md)) |

- IP 기록(`preview_requests`, `recommend_requests`)은 24시간, 추천 문장은 7일이 지나면 매시간 운영 점검(`/api/ops/status`)이 지운다.
  새 요청 때도 지운다(Phase 36). 정시 호출은 GCP Cloud Scheduler 작업 `posy-ops-status`가 매시 17분에 한다(Phase 37).
  GitHub 예약 실행은 몇 시간씩 늦어서 지우기를 맡기지 않는다. Scheduler 호출이 실패하면 메일 없이 로그에만 남고, 그만큼 더 남는다.
- 위 표들(`preview_requests`, `recommend_requests`, `recommend_jobs`)의 내용은 매일 받는 DB 백업에 넣지 않는다
  (`scripts/db-backup.filter`, [ADR-0014](adr/0014-db-backup.md), Phase 39).
- 모양 고르는 화면의 작은 사진(`drafts`)에는 누가 맡겼는지 남기지 않는다. 하루가 지나면 다음에 누가 맡길 때 지우고, 백업에도 넣지
  않는다(Phase 46).
- 운영자가 운영 DB에서 직접 하는 일 중 삭제는 `just delete-preview`로만 해서 `deletions`에 남긴다.
  시드 넣기는 GitHub의 시드 파일 변경과 Deploy API 실행 기록으로 따라갈 수 있다.
- 관리 감사 로그 보기: `gcloud logging read 'logName:"cloudaudit.googleapis.com%2Factivity"' --freshness=30d --limit=20`

# posy

꽃집에 가기 전에, 내 꽃다발을 먼저 만나 보세요

**써 보기: [posy.quitelog.com](https://posy.quitelog.com)** (휴대폰에서 보기 좋게 만들었어요)

> 꽃을 고르거나 한 문장으로 추천받으면 예상 가격과 여러 모양으로 그린 꽃다발이 바로 나와요. 데스크톱이 켜져 있으면 그 그림이 한 장씩 작은 AI 사진으로 바뀌고, 마음에 드는 모양을 고르면 집 데스크톱 GPU가 그 모습 그대로 큰 사진을 만들어요. 사진은 보통 1~3분 걸리고, 2분쯤 뒤 왼쪽·오른쪽에서 본 사진도 붙어요. 추천은 보통 20초쯤 걸려요. 데스크톱이 꺼져 있거나 GPU를 다른 일에 쓰고 있으면 사진은 더 늦고, 추천은 2분 뒤 직접 골라 달라고 안내해요. 결과 화면 링크로 저장·공유할 수 있어요. 어디까지 했는지는 아래 [로드맵](#로드맵), 기술 결정은 [docs/adr](docs/adr), 다음에 할 일은 [backlog](docs/backlog.md)에 있어요.

## 어떤 서비스인가요?

꽃 선물을 거의 해본 적 없는 사람은 어떤 꽃을 어떻게 조합하면 어떤 모습이 되는지, 얼마쯤 드는지 감을 잡기 어려워요. 글로 된 설명만으로는 상상이 잘 안 되고요.

posy에서는 이걸 고르면

- 꽃 종류와 색
- 꽃별 송이 수
- 꽃다발 모양 (라운드 / 원사이드 / 내추럴 / 한 송이)
- 크기 (S / M / L)

이걸 볼 수 있어요.

- 실제 사진 같은 꽃다발 미리보기
- 예상 가격 범위 (꽃 도매가로 어림한 참고값)
- 꽃말 (한국 꽃말 / 서양 꽃말)

무엇을 고를지 모르겠으면 "엄마 생신, 3만 원 안쪽, 따뜻한 느낌"처럼 한 문장을 쓰면 AI가 꽃다발을 골라 고르는 화면을 채워 줘요. 채워진 값은 고쳐서 쓰면 돼요.

결과는 이미지로 저장하거나 링크로 공유해서 꽃집에 보여줄 수 있어요. 로그인은 필요 없어요.

> 실제 꽃다발은 꽃집과 시즌에 따라 모양·색·가격이 달라질 수 있어요.

## 스크린샷

| 꽃 고르기 | 모양 고르기 | 결과 (사진화 중) | 결과 (AI 사진) |
|---|---|---|---|
| <img src="docs/images/web-builder.jpg" width="220" alt="꽃 고르기 화면: 종류·크기·꽃 목록과 아래 송이 수·예상 가격 바"> | <img src="docs/images/web-shapes.jpg" width="220" alt="모양 고르기 화면: 같은 꽃을 네 가지 모양으로 보여 주는 작은 AI 사진과 모양 더 보기 버튼"> | <img src="docs/images/web-pending.jpg" width="220" alt="결과 화면: 고른 작은 AI 사진과 큰 사진을 만들 차례를 기다린다는 안내"> | <img src="docs/images/web-result.jpg" width="220" alt="결과 화면: 큰 AI 사진, 사진·밑그림 전환, 왼쪽·정면·오른쪽 보기, 꽃다발 제목"> |

- 꽃을 고르면 아래 바에 송이 수와 크기별 권장 범위가 보이고, 서버가 거절할 송이 수면 버튼이 막혀요.
- 모양 고르기는 같은 꽃을 네 가지 모양으로 그려 보여 줘요. 데스크톱이 켜져 있으면 그림이 한 장씩 작은 AI 사진으로 바뀌고(시험에서 네 장에 40초쯤), 바뀌기 전에 골라도 돼요. "모양 더 보기"로 열 가지까지 볼 수 있고, 고른 하나만 큰 사진으로 만들어요.
- 결과 화면은 사진을 기다리는 동안 고른 작은 사진(없으면 밑그림)을 보여 주고, 사진화가 끝나면 자동으로 사진으로 바뀌어요. 이미지 저장은 사진이 나온 뒤에 할 수 있어요. 꽃 목록·꽃말·조심할 꽃말 경고, 이미지 저장, 링크 공유, 다른 모양 보기가 있어요.

## 아키텍처

```mermaid
flowchart LR
  user([사용자 브라우저]) --> web[apps/web<br/>Next.js]
  web -->|선택값| api[crates/api<br/>Axum]
  api --> core[crates/bouquet-core<br/>검증·레이아웃]
  api --> render[crates/render<br/>장면 → 밑그림 PNG]
  api --> db[(PostgreSQL<br/>결과·작업 대기열)]
  worker[crates/worker<br/>개인 데스크톱] -->|작업 가져가기·결과 올리기| api
  api -->|새 작업 신호| pubsub[(Pub/Sub)]
  worker -->|쉬는 동안 신호 기다리기| pubsub
  worker --> comfy[ComfyUI<br/>FLUX 3 · Qwen-Image-Edit]
  worker --> ollama[Ollama<br/>한 문장 추천]
  api -->|밑그림 → 사진| web
```

- 백엔드가 **장면 데이터**(꽃별 위치·회전·크기·레이어 순서·포장지)를 계산하고, 꽃 재료 이미지를 장면대로 붙여 **밑그림**을 바로 만들어요.
- 개인 데스크톱의 **AI 워커**가 꽃 한 송이마다의 자리와 꽃다발의 모양을 글로 적어 사진 AI(FLUX 3)에 주고, AI가 밑그림과 같은 배치로 사진을 그려요(시험에서 한 장에 약 30초). 새 작업은 Pub/Sub 신호로 몇 초 안에 알아채요.
- 모양을 고르는 동안에는 같은 글과 seed로 작은 사진(640x800, 시험에서 한 장에 8~9초)을 먼저 그려요. 크기와 단계만 다르니 고른 모습 그대로 큰 사진이 나와요([ADR-0026](docs/adr/0026-pick-from-photos.md)).
- 정면 사진이 나오면 워커가 다른 AI(Qwen-Image-Edit)로 그 사진을 왼쪽에서 다시 찍은 모습으로 그리고, API가 그 사진을 좌우로 뒤집어 오른쪽 사진을 만들어요(한 송이 꽃은 빼요). 결과 화면에서 넘겨 볼 수 있어요([ADR-0009](docs/adr/0009-angle-photos.md)).
- 같은 입력과 같은 seed면 밑그림은 항상 같아요. AI 결과는 한 번 만들면 저장해서 다시 써요.
- 이렇게 정한 이유는 [ADR-0002](docs/adr/0002-photo-composite-ai-photoize.md)와 [ADR-0025](docs/adr/0025-flux3-front-photo.md)에 있어요.

현재 구현된 부분은 `db`(꽃 카탈로그·꽃 재료·미리보기·사진화 작업·작은 사진 테이블, 시드 데이터), `bouquet-core`(입력 유효성 검사, 레이아웃 엔진), `comfy`·`assets`(데스크톱 ComfyUI로 꽃 재료 215장 만들기), `render`(장면 → 밑그림 PNG), `api`(아래 API), `worker`(작업을 가져와 데스크톱 ComfyUI로 사진화, 추천 작업은 Ollama로 답하기), `recommend`(한 문장 추천의 Ollama 대화·파싱·고쳐 묻기·예산 꺼내기), `apps/web`(꽃다발 만들기·결과·공유 화면)이에요. 웹의 API 타입은 Rust 타입에서 ts-rs로 만들어요.

AI 사진은 꽃 종류·색·송이 수를 지키도록 지시하지만 가끔 틀려요. Phase 43 시험에서는 처음 보는 주문 40개 중 35개가 모두 맞았고, 38개가 한 송이 차이 안이었어요. 21송이가 넘는 큰 꽃다발은 더 자주 틀려요. 송이 수를 자동으로 세는 모델은 맞는 사진도 자주 의심해서, 자동 검사는 미뤘어요([ADR-0025](docs/adr/0025-flux3-front-photo.md)).

### API

| 메서드·경로 | 쓰는 곳 | 하는 일 |
|---|---|---|
| `GET /api/catalog` | 웹 | 꽃·색(이름, hex)·꽃말·크기별 송이 수·포장지 |
| `POST /api/previews` | 웹 | 고른 값 + seed → 미리보기 만들기(같은 꽃다발이면 다시 쓰기). 만들 수 없으면 422 + 에러·경고 |
| `POST /api/sketches` | 웹(모양 고르기) | 고른 값 → 모양을 바꿔 그린 작은 그림 네 장(한 송이는 두 장)과 각각의 모양·seed. 저장하지 않아요. 서버마다 하루 1,000번이고 넘으면 429 |
| `POST /api/drafts`, `GET /api/drafts/{id}`, `{id}/{position}` | 웹(모양 고르기) | 그 그림들을 작은 AI 사진으로 맡기기, 끝난 장 알아보기(10초 동안 묻지 않으면 더 만들지 않아요), 사진 받기(JPEG). 하루 지난 것은 지워요. 하루 100번, 서버마다 한 IP에 10번이고 넘으면 429 |
| `GET /api/previews/{id}` | 웹(공유 링크) | 입력, seed, 사진화 상태(queued·running·done·failed), 각도 사진 상태(`views`) |
| `GET /api/previews/{id}/guide.png`, `photo` | 웹 | 밑그림(PNG), 사진(끝났을 때, JPEG 또는 PNG). 각도 사진은 `photo?view=left`, `right` |
| `POST /api/worker/jobs/claim`, `{id}/complete`, `{id}/fail` | 데스크톱 워커 | 작업 가져가기(`?angles=true`면 각도 작업도, `&drafts=true`면 작은 사진도), 사진 올리기, 실패 알리기(`?view=`, 없으면 정면) (`Authorization: Bearer` 토큰) |
| `POST /api/recommend`, `GET /api/recommend/{id}` | 웹(고르는 화면) | 한 문장(200자까지) → 추천 작업 id. 결과는 상태(queued·running·done·failed)와 꽃다발·고른 이유·예상 가격 |
| `POST /api/worker/recommend/claim`, `{id}/complete`, `{id}/fail` | 데스크톱 워커 | 추천 작업 가져가기(프롬프트·예산·이번 달·카탈로그를 함께 준다), 답 올리기(다시 검사해 걸리면 422), 실패 알리기 |
| `POST /api/worker/pubsub-token` | 데스크톱 워커 | 새 작업 신호를 받을 Pub/Sub 구독 토큰(1시간)을 대신 받아 주기. DB를 건드리지 않아요 |

## 로드맵

| Phase | 내용 |
|---|---|
| 0~1 | 계획, 레포 스캐폴딩 ✅ |
| 2 | 데이터 모델·DB: 꽃 카탈로그 테이블과 시드 ✅ (꽃 재료·미리보기·AI 작업 대기열은 설계만) |
| 3 | `bouquet-core`: 유효성 검사, 레이아웃(장면 계산) ✅ |
| 4 | `render`: 장면 → 밑그림 PNG, 꽃 재료 만들기 ✅ |
| 5 | `api`: 미리보기 생성, 작업 상태, 공유 링크 ✅ |
| 6 | AI 워커: 데스크톱 ComfyUI 연동 ✅ (송이 수 자동 검사는 보류) |
| 7 | 웹: 선택 화면, 미리보기, 저장·공유 ✅ |
| 7+ | 초록 소재 개선: 잎을 작게 꽃 가까이, 가벼운 잎 2종 추가 ✅ ([devlog](docs/devlog/greenery.md)) |
| 8 | 배포·운영: Vercel + Cloud Run(서울) + Neon, 비용 안전장치, 데스크톱 워커, 솔직한 대기 안내 ✅ ([ADR-0007](docs/adr/0007-deployment.md)) |
| 9 | 새 작업 바로 알아채기: Pub/Sub 신호로 쉬던 워커가 몇 초 안에 시작 ✅ ([ADR-0008](docs/adr/0008-instant-wake-pubsub.md)) |
| 10 | 꽃다발을 더 예쁘게: 초록 잎 대신 팜파스·라그라스 소재, 사진에 잎 넣지 않기, 포장지 8색 ✅ ([devlog](docs/devlog/phase-10.md)) |
| 11 | 여러 각도에서 보기: 정면 사진을 AI로 다시 그린 왼쪽 사진과 그것을 뒤집은 오른쪽 사진 ✅ ([ADR-0009](docs/adr/0009-angle-photos.md)) |
| 12 | 큰 꽃 크기 맞추기: 수국·백합 같은 큰 꽃을 그릴 때만 작게 그려 다른 꽃을 덮지 않게 ✅ ([devlog](docs/devlog/phase-12.md)) |
| 13 | 기다리는 화면 다시 설계: 밑그림을 흐리게 깔고 단계와 지난 시간 표시, 배치 보기, 사진 전 저장 막기 ✅ ([devlog](docs/devlog/phase-13.md)) |
| 14 | 꽃 재료 자연스럽게: 가장자리 꽃은 비스듬히 본 재료를 바깥쪽으로 기울이고, 세 송이마다 봉오리를 섞기 ✅ ([devlog](docs/devlog/phase-14.md)) |
| 15 | 보안 헤더: 페이지에 CSP·끼워 넣기 금지·nosniff 등을 걸고 X-Powered-By 숨기기 ✅ ([ADR-0010](docs/adr/0010-security-headers.md)) |
| 16 | 사진의 송이 수: 프롬프트·밑그림을 바꿔 시험했지만 목표(90%)에 닿는 방법을 찾지 못해, 결과 화면에 송이 수가 한두 송이 다를 수 있다고 안내 ✅ ([devlog](docs/devlog/phase-16.md)) |
| 17 | Cloud Run 직접 호출 막기와 IP당 생성 제한(24시간 50개) ✅ ([ADR-0011](docs/adr/0011-proxy-guard.md)) |
| 18 | 개인정보처리방침(`/privacy`) ✅ ([devlog](docs/devlog/phase-18.md)) |
| 19 | 이용 안내(`/terms`)와 AI 이미지 표시: 만들기 전 안내, 저장한 사진에 표시 ✅ ([ADR-0012](docs/adr/0012-ai-image-label.md)) |
| 20 | 워커 403 핫픽스: 워커는 토큰으로 밑그림·정면 사진을 받기 ✅ ([devlog](docs/devlog/phase-20.md)) |
| 21 | 운영 알림: 사진이 실패하거나 30분 넘게 멈추면 매시간 메일 ✅ ([ADR-0013](docs/adr/0013-ops-alerts.md)) |
| 22 | DB 백업과 되살리기 연습: 매일 비공개 버킷에 백업, 30일 보관 ✅ ([ADR-0014](docs/adr/0014-db-backup.md)) |
| 23 | 가장자리 꽃을 묶는 점에서 뻗어 나가게 기울여 거꾸로 선 송이 없애기 ✅ ([devlog](docs/devlog/phase-23.md)) |
| 24 | 사진 질감 실험: 프롬프트·단계 수·재료를 바꿔 봤지만 꽃 질감이 거의 그대로라 적용하지 않음 ✅ ([devlog](docs/devlog/phase-24.md)) |
| 25 | 의존성 취약점 알림(Dependabot)과 정책 확인(모델 라이선스, 인공지능 기본법 원문) ✅ ([devlog](docs/devlog/phase-25.md)) |
| 26 | 삭제 요청 처리: 운영자 삭제 명령과 삭제 기록, 개인정보처리방침에 백업 보관 안내 ✅ ([ADR-0015](docs/adr/0015-deletion-log.md)) |
| 27 | 예상 가격 범위: 꽃 도매가(aT 양재 2026년 평균)에 꽃집 몫과 포장비를 더해 결과 화면에 어림값 표시 ✅ ([ADR-0016](docs/adr/0016-price-range.md)) |
| 28 | 고르는 화면에서 바로 보이는 예상 가격: 고른 값이 바뀌면 0.3초 뒤 API에 물어 아래 바에 표시 ✅ ([ADR-0017](docs/adr/0017-live-price.md)) |
| 29 | 운영자용 사용 통계: `just stats`로 날짜별 미리보기 수, 사진 성공·실패, 대기 시간 ✅ ([ADR-0018](docs/adr/0018-usage-stats.md)) |
| 30 | 한 문장 추천 평가(오프라인): 오픈 LLM(Ollama)에 카탈로그를 주고 JSON 스키마로 받아 검사, 고정 질문 20개로 모델 비교 ✅ ([ADR-0019](docs/adr/0019-llm-recommend.md)) |
| 31 | 한 문장 추천에 꽃별 가격과 고쳐 묻기(검사·예산에 걸리면 최대 2번 다시 묻기), 처음 보는 질문 20개로 확인 ✅ ([devlog](docs/devlog/phase-31.md)) |
| 32 | 한 문장 추천 API와 워커: 추천 작업 대기열, 문장에서 예산 꺼내기, 데스크톱 워커가 사진보다 먼저 Ollama로 답하기 ✅ ([ADR-0020](docs/adr/0020-recommend-queue.md)) |
| 33 | 고르는 화면의 한 문장 추천 칸: 2초마다 물어 끝나면 화면을 채우고 되돌리기, 개인정보처리방침·이용 안내에 추천 문장 7일 보관 ✅ ([devlog](docs/devlog/phase-33.md)) |
| 34 | 주인공 꽃을 앞뒤 두 줄로: 뒷줄은 위에 조금 작게, 앞줄은 아래에 조금 크게, 카라·튤립과 꽃대 꽃은 뒷줄로 ✅ ([ADR-0021](docs/adr/0021-depth-layout.md)) |
| 35 | 사진 문장을 실제 꽃집 사진처럼: 포장지·꽃잎 질감·창가 빛·천 배경을 자세히, 시점은 밑그림 그대로. 각도 사진은 45도로 더 크게 돌리고, 한 송이는 예전 문장 그대로 ✅ ([ADR-0022](docs/adr/0022-photo-prompt-florist.md)) |
| 36 | 기한 지난 IP(24시간)와 추천 문장(7일)을 매시간 운영 점검 때 지우기 ✅ ([ADR-0013](docs/adr/0013-ops-alerts.md)) |
| 37 | 운영 점검을 정말 매시간: GitHub 예약 실행이 몇 시간씩 늦어 GCP Cloud Scheduler가 정시에 부르기 ✅ ([ADR-0013](docs/adr/0013-ops-alerts.md)) |
| 39 | DB 백업에서 추천 요청 IP와 문장도 빼기: 빼는 표를 파일 하나에 적고, 새 표를 만들면 백업할지 정해야 통과하는 테스트. 고장 나 있던 되살리기 연습도 고침 ✅ ([ADR-0014](docs/adr/0014-db-backup.md)) |
| 40 | 꽃다발 모양이 다양하게: 모양마다 포장 변형 12가지를 두고 seed가 고르기, 꽃을 실제 꽃다발처럼 가운데로 모으기, 옆에서 본 꽃 그림 쓰기 ✅ ([ADR-0023](docs/adr/0023-bouquet-forms.md)) |
| 41 | 모양을 먼저 보고 고르기: 꽃을 고르면 같은 꽃을 여러 모양으로 그려 보여 주고 고른 하나만 사진으로 만들기, 기다리는 화면의 흐림 없애기 ✅ ([ADR-0024](docs/adr/0024-pick-a-form.md)) |
| 42 | 첫 화면이 비어 있는 시간 없애기: API가 켜지는 몇 초 동안 제목과 안내를 먼저 보여 주고, 꽃 목록이 오면 고르는 화면으로 이어 가기 ✅ ([ADR-0006](docs/adr/0006-web-structure.md)) |
| 43 | 정면 사진을 새 AI로: 밑그림을 바꾸는 대신 꽃 한 송이마다의 자리와 모양 설명을 FLUX 3에 주어 처음부터 사진으로 그리기, 누운 꽃다발의 옆모습 문장 ✅ ([ADR-0025](docs/adr/0025-flux3-front-photo.md)) |
| 44 | 추천이 여러 꽃을 섞고 손님 말을 지키게: 분위기별 예시로 두 종류 이상 섞기, 예산만큼 송이 수 채우기, "장미 말고"와 "열 송이"를 코드가 지키기, 추모가 아니면 흰 카네이션 권하지 않기 ✅ ([ADR-0019](docs/adr/0019-llm-recommend.md)) |
| 45 | 사진을 더 꽃집답게: 색 포장지 안에 얇은 흰 속지를 한 겹 넣고, 사진의 절반은 창틀 그림자가 지는 창가 햇빛으로 만들기, 한두 송이짜리 작은 꽃다발의 송이 수 맞추기 ✅ ([ADR-0025](docs/adr/0025-flux3-front-photo.md)) |
| 46 | 모양을 진짜 같은 사진으로 보고 고르기: 모양 그림을 한 장씩 작은 AI 사진으로 바꾸기, 고른 모습 그대로 큰 사진 만들기, 거베라·카라 한 송이의 없는 잎과 옆모습의 방향 고치기 ✅ ([ADR-0026](docs/adr/0026-pick-from-photos.md)) |
| 47 | 그림 같던 사진을 진짜 사진처럼: 필름 카메라로 찍은 빛과 색, 같은 꽃도 활짝 핀 것과 봉오리를 섞고 크기를 다르게, 손으로 구긴 포장지 ✅ ([ADR-0027](docs/adr/0027-film-look.md)) |
| 다음 | 사진마다 다른 장소에 놓기, [backlog](docs/backlog.md) |

## 기술 스택

| 영역 | 기술 |
|---|---|
| 도메인 로직 | Rust (edition 2024) |
| API | Rust, Axum, sqlx, PostgreSQL |
| 웹 | Next.js (App Router), TypeScript, Tailwind CSS |
| AI 사진화 | FLUX 3 Image Klein(정면), Qwen-Image-Edit-2511(각도), ComfyUI (개인 데스크톱 GPU) |
| 테스트 | cargo test, Vitest, Testing Library |
| 배포 | Vercel(웹), Google Cloud Run 서울(API, Docker), Neon(PostgreSQL), Pub/Sub(새 작업 신호), GitHub Actions(배포·매일 확인) |
| 도구 | Cargo workspace, pnpm workspace, just, GitHub Actions |

기술을 고른 이유는 [docs/adr](docs/adr)에 기록해요.

## 실행 방법

### 준비물

| 도구 | 버전 | 비고 |
|---|---|---|
| Rust | 1.100.0 | [rustup](https://rustup.rs)만 설치하면 `rust-toolchain.toml`에 따라 자동으로 맞춰져요 |
| Node | 24 | `.nvmrc` 참고 (`nvm use`) |
| pnpm | 12.23.0 | `npm install -g pnpm@12.23.0` |
| just | 최신 | `cargo install just --locked` |
| Docker | 최신 | Docker Desktop. 로컬 PostgreSQL 17을 띄워요 (`just check`가 자동으로 실행) |

### 명령

```bash
pnpm install              # 웹 의존성 설치
just check                # 전체 검사 (Rust fmt·clippy·test + 웹 lint·test·build)
just seed                 # 로컬 DB에 마이그레이션 적용 + 꽃 카탈로그 시드·꽃 재료 목록 적재
just api                  # API 서버 (http://127.0.0.1:8080)
just worker               # AI 워커 (API가 켜져 있고, 데스크톱 ComfyUI SSH 터널 필요). 로컬은 justfile의 개발용 토큰을 함께 쓴다
just guide                # 실제 꽃 재료로 시험 꽃다발 밑그림 8장 (target/guide/, 재료 PNG 필요)
just assets --dry-run     # 꽃 재료 생성 계획 보기 (실제 생성은 데스크톱 ComfyUI 터널 필요)
cargo run -q --release -p bouquet-core --example layout_svg   # 레이아웃 디버그 그림 (target/layout-debug.svg)
just web                  # 웹 개발 서버 (http://localhost:3000). /api/*는 just api로 켠 API로 넘어간다
just stats                # 최근 14일의 날짜별 사용 통계 (just stats 30처럼 일수를 바꾼다)
just recommend-eval qwen3:8b   # 한 문장 추천 평가: 고정 질문 20개를 Ollama 모델에 묻고 채점 (데스크톱 Ollama SSH 터널 필요, 결과표는 target/recommend-eval/)
just recommend-eval --holdout qwen3:8b   # 처음 보는 질문 20개로 평가 (이 질문으로는 프롬프트를 고치지 않는다)
just eval-db              # 레포 시드만 넣은 평가용 DB(posy_eval)를 새로 만든다 (recommend-eval이 먼저 부른다)
```

## 운영

### 배포 구조

| 부분 | 어디에 | 어떻게 올라가나 |
|---|---|---|
| 웹 | Vercel (함수 지역 서울 icn1), `posy.quitelog.com` | main에 머지하면 Vercel이 빌드 |
| API | Google Cloud Run `posy-api` (서울) | main에 머지하면 [Deploy API](.github/workflows/deploy.yml)가 빌드·배포·smoke |
| DB | Neon (싱가포르, 무료) | API가 켜질 때 마이그레이션 적용 |
| AI 워커 | 개인 데스크톱 | 직접 실행 |

- 매일 오전 9시(KST) [Daily check](.github/workflows/daily-check.yml)가 공개 주소로 `just smoke`를 돌린다. 실패하면 GitHub 메일이 온다.
- 매시 17분 [Ops check](.github/workflows/ops-check.yml)가 `/api/ops/status`를 본다. 지난 60분 안에 실패한 사진이 있거나 30분 넘게 끝나지 않은 사진이 있으면
  실패하고 GitHub 메일이 온다([ADR-0013](docs/adr/0013-ops-alerts.md)). 데스크톱이 오래 꺼져 있어도 온다.
  GitHub 예약 실행은 실제로 몇 시간씩 늦게 돈다.
- 매시 17분(KST) GCP Cloud Scheduler 작업 `posy-ops-status`(서울)가 같은 주소를 정시에 불러 기한 지난 IP·추천 문장을 지운다(Phase 37).
  실패해도 메일은 없고 로그에만 남는다. 마지막 실행은 `gcloud scheduler jobs describe posy-ops-status --location asia-northeast3`로 본다.
- 비밀 값(`DATABASE_URL`, `WORKER_TOKEN`, `PROXY_SECRET`)은 Secret Manager `posy-database-url`, `posy-worker-token`, `posy-proxy-secret`에 있다. 레포에는 없다.
- API는 웹 서버가 붙인 비밀 헤더가 있는 요청만 받는다([ADR-0011](docs/adr/0011-proxy-guard.md)). 그래서 `posy-proxy-secret`과 같은 값을 Vercel 환경 변수 `POSY_PROXY_SECRET`(Production)에도 넣는다.
  Cloud Run 주소로 smoke를 돌릴 때는 `PROXY_SECRET="$(gcloud secrets versions access latest --secret=posy-proxy-secret)" scripts/smoke.sh <주소>`처럼 값을 넘긴다.

### DB 백업과 되살리기

- 매일 03:30(KST) [DB backup](.github/workflows/db-backup.yml)이 운영 DB를 비공개 GCS 버킷 `posy-prod-516520-db-backups`에 올린다.
  30일 지난 백업은 자동으로 지워지고, IP 기록과 추천 요청(문장 포함)은 백업하지 않는다([ADR-0014](docs/adr/0014-db-backup.md)). 실패하면 GitHub 메일이 온다.
- **되살리기 연습**: `just restore-drill`(최근 백업) 또는 `just restore-drill <파일>`. 새 컨테이너에 되살려 확인만 하고 운영은 건드리지 않는다.
  분기마다, 그리고 큰 마이그레이션 전에 한 번씩 돌린다.
- **사고가 6시간 안이면**: Neon 콘솔 → 프로젝트 → 브랜치 → Backup & Restore → Restore from history에서 사고 전 시각으로 되돌린다.
  지금 상태는 `<브랜치>_old_<시각>` 백업 브랜치로 남는다(무료 브랜치 10개에 포함되니 확인한 뒤 지운다).
- **6시간이 지났으면** 버킷의 백업으로 되살린다. 먼저 `just restore-drill <파일>`로 그 백업이 멀쩡한지 확인한 뒤:
  1. Neon에서 새 브랜치나 새 DB를 만들고 그 주소를 `NEW_URL`에 둔다(운영 DB에 바로 덮어쓰지 않는다)
  2. `docker run --rm -e NEW_URL -v "$PWD:/w" postgres:18 sh -c 'pg_restore --no-owner --exit-on-error -d "$NEW_URL" /w/<파일>'`
  3. Secret Manager `posy-database-url`에 새 주소를 새 버전으로 추가하고, Actions에서 [Deploy API](.github/workflows/deploy.yml)를 직접 돌려 새 리비전이 그 주소를 읽게 한다
  4. `just smoke https://posy.quitelog.com`으로 확인한다

### 삭제 요청 처리

개인정보처리방침대로 공유 링크를 보내 지워 달라는 요청이 오면 아래 순서로 지운다([ADR-0015](docs/adr/0015-deletion-log.md)).
링크의 `/p/` 뒤 10자가 미리보기 id다.

1. 운영 DB에서 지운다. 미리보기와 모든 각도 사진을 지우고, `deletions`에 id·이유·시각을 남긴다(한 트랜잭션).
   이유에는 연락처나 메일 주소를 적지 않는다. 실패하면 아무것도 지워지지 않으니, 메시지를 보고 다시 실행한다.

   ```bash
   DATABASE_URL="$(gcloud secrets versions access latest --secret=posy-database-url)" just delete-preview <id> "이용자 요청"
   ```

2. Vercel 대시보드 → posy 프로젝트 → CDN → Caches → Purge cache에서 **All content**, 그 아래 캐시 층은 **CDN, ISR, and Image Cache**를 고르고 Purge를 누른다.
   "CDN cache deleted"가 뜨면 된다. 옆에 나오는 Undo Purge는 누르지 않는다(지운 이미지의 사본이 되살아날 수 있다).
   밑그림과 사진은 CDN에 1년짜리로 남아 있어서, DB에서 지워도 이 단계 전에는 이미지 주소로 계속 열린다.
3. 운영 주소로 확인한다. 셋 다 404여야 한다.

   ```bash
   for p in "" /guide.png /photo; do curl -s -o /dev/null -w "%{http_code}\n" "https://posy.quitelog.com/api/previews/<id>$p"; done
   ```

4. 요청한 사람에게 지웠다고 답한다. 백업에는 최대 30일 남았다가 지워진다.

### 사용 통계 보기

최근 N일(기본 14일, 1~365일)의 한국 날짜별 새 미리보기 수, 정면 사진 완료·실패·미완료, 정면 사진 대기 시간(중앙값·최대, 분:초),
왼쪽 사진 완료·실패와 기간 합계를 표로 본다([ADR-0018](docs/adr/0018-usage-stats.md)). 숫자만 세고, 지운 미리보기는 빠진다.

```bash
DATABASE_URL="$(gcloud secrets versions access latest --secret=posy-database-url)" just stats
```

다른 기간은 끝에 일수를 붙인다(예: `just stats 30`). `DATABASE_URL`을 붙이지 않으면 로컬 DB를 센다.

### 공지 배너 켜고 끄기

Vercel 프로젝트 → Settings → Environment Variables에 `SITE_NOTICE`(보여 줄 문장)를 넣거나 지운 뒤, Deployments에서 최신 배포를 **Redeploy**한다. 값만 바꾸면 반영되지 않는다.

### 꽃 카탈로그 바꾸기 (운영 시드)

`crates/db/seed/`의 CSV를 바꿔 main에 머지했으면, 운영 DB에 시드를 넣고 **API를 다시 켠다**.
API는 켜질 때 카탈로그를 한 번만 읽어 기억하므로, 시드만 넣으면 사이트에 반영되지 않는다.

```bash
DATABASE_URL="$(gcloud secrets versions access latest --secret=posy-database-url)" just seed
gh run rerun <main의 최신 Deploy API 실행 번호>   # gh run list --workflow "Deploy API" --limit 1
```

마이그레이션이 함께 바뀌었다면 시드는 머지 뒤 배포가 끝난 다음에 넣는다(새 칸이 먼저 있어야 한다).

### 꽃값 새로 고치기 (한 해에 한 번)

예상 가격은 `crates/db/seed/flower_prices.csv`의 꽃값(한 단 평균 경매가, 한 단 송이 수)으로 계산한다([ADR-0016](docs/adr/0016-price-range.md)).

1. [aT 화훼유통정보](https://flower.at.or.kr/haa00_new/haa00_new.do)의 "기간별 경매통계 조회"에서 양재 공판장, 절화, 지난 한 해를 고른다.
   품목마다 합계 줄(이름에 "-계"가 붙은 줄)의 한 단 평균 경매가를 읽는다. aT 품목 이름이 우리와 다른 꽃은 CSV의 `note`에 적어 두었다.
2. CSV의 `won_per_bunch`와 `source`(기간과 조회 날짜)를 고친다. 장미 값이 바뀌면 `crates/api/tests/catalog.rs`의 장미 값도 고친다.
3. 머지한 뒤 위 "꽃 카탈로그 바꾸기"처럼 운영 시드를 넣고 API를 다시 켠다. 밑그림은 바뀌지 않으므로 `ENGINE_VERSION`은 그대로 둔다.

### 비용 안전장치

- **예산** `posy-budget` 5,000원(크레딧 제외): 1,000·2,500·5,000원에서 메일. 5,000원에 닿으면 [budget-guard](infra/budget-guard)가 프로젝트의 **결제 연결을 끊는다**(Cloud Run이 멈춘다).
  다시 켜려면 Google Cloud 콘솔 → 결제 → 내 프로젝트에서 `posy-prod-516520`에 결제 계정을 다시 연결하고, 원인을 확인한 뒤 Deploy API를 다시 실행한다.
- **Cloud Run**: 최대 2대, 쓰지 않으면 0대, 요청을 처리하는 동안에만 CPU 요금. 배포할 때마다 다시 적용된다.
- **새 미리보기 하루 200개**: 넘으면 429 `daily_limit`. 같은 꽃다발·seed를 다시 쓰는 것은 세지 않는다.
- **IP당 최근 24시간 50개**: 넘으면 429 `ip_limit`. IP는 24시간 뒤 지운다.
- **한 문장 추천은 IP당 최근 24시간 30번**(미리보기와 따로 센다): 넘으면 429 `ip_limit`. 요청 문장은 7일 뒤 지운다. 추천도 데스크톱 GPU에서 한다.
- **사진**은 집 데스크톱 GPU로 만들어 클라우드 비용이 없다.
- **무료 체험 크레딧은 2027-03-04에 끝난다.** 그 전에 결제 계정을 유료로 바꿔야 GCP 자원이 멈추지 않는다.
  예산은 posy 프로젝트만 본다. 2026-12-22 사용량 확인은 [backlog](docs/backlog.md) "비용".

### 워커 토큰 바꾸기

```bash
openssl rand -hex 32 | tr -d '\n' | gcloud secrets versions add posy-worker-token --data-file=-
```

그다음 Deploy API를 다시 실행해 API가 새 값을 읽게 하고, 워커도 새 값으로 다시 켠다.

### 웹 비밀값(PROXY_SECRET) 바꾸기

```bash
openssl rand -hex 32 | tr -d '\n' | gcloud secrets versions add posy-proxy-secret --data-file=-
```

같은 값을 Vercel `POSY_PROXY_SECRET`에 넣고 웹을 **Redeploy**한 뒤 Deploy API를 다시 실행한다. 둘이 다른 사이에는 사이트가 403을 받는다.

### API와 워커를 함께 바꿀 때

API를 먼저 배포하고(main 머지), 워커는 그다음 `just deploy-worker`로 바꾼다. API는 각도를 묻지 않는 예전 워커에게 정면 작업만 주므로, 그사이에도 정면 사진은 계속 나온다.
추천 작업은 예전 워커가 가져가지 않아 10분 뒤 실패로 끝난다(사진은 그대로 나온다).

## 레포 구조

```
crates/bouquet-core   순수 Rust 도메인 로직: 유효성 검사, 레이아웃 (I/O 없음)
crates/db             마이그레이션, 시드 CSV와 적재 (seed/에서 꽃 데이터를 검수)
crates/comfy          ComfyUI HTTP 클라이언트 (재료 생성과 AI 워커가 함께 쓴다)
crates/recommend      한 문장 추천의 LLM 부분: Ollama 대화, 답 파싱, 고쳐 묻기 (API와 AI 워커가 함께 쓰도록 나눴다)
crates/assets         꽃 재료 일괄 생성 도구 (프롬프트, 배경 제거, 색 검사, 목록 파일)
crates/render         장면 → 밑그림 SVG → PNG (꽃 재료 합성, 포장지·리본), 장면 → 사진 AI에 줄 꽃 자리 표
crates/api            Axum API 서버: 카탈로그, 미리보기, 사진화 작업 대기열과 워커 API, 새 작업 신호 발행
crates/worker         AI 워커: 신호를 기다리다 작업을 가져와 데스크톱 ComfyUI로 사진을 만들고(정면은 FLUX 3, 각도는 Qwen), 추천 작업은 먼저 Ollama로 답해 결과를 올린다
assets/               꽃 재료 목록(manifest.json)과 재료 PNG(flowers/, 배포 이미지에 들어간다)
apps/web              Next.js 웹 앱: 꽃다발 만들기(/, 한 문장 추천과 모양 고르기 포함), 결과·공유 화면(/p/{id}). API 타입은 src/api/types(ts-rs 생성)
docs/adr              기술 결정 기록 (ADR)
docs/backlog.md       배포 뒤 개선 목록
docs/devlog           Phase별 회고와 학습 노트
infra/budget-guard    예산을 넘으면 결제를 끊는 함수 (Node)
infra/desktop-worker  데스크톱 워커 실행·작업 등록 스크립트와 설치 문서
```

## 개발 기록과 트러블슈팅

Phase별로 무엇을 배웠고 어디서 막혔는지 [docs/devlog](docs/devlog)에 남기고 있어요.

## 라이선스

[MIT](LICENSE)

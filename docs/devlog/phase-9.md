# Phase 9 — 새 작업을 바로 알아채기

- 기간: 2026-12-05
- 브랜치: `phase-9/instant-wake`(9-1 ~ 9-4, PR #26), `phase-9/finish`(9-5)
- 결정: [ADR-0008](../adr/0008-instant-wake-pubsub.md)

## 커밋 기록

| # | 커밋 | 한 줄 요약 |
|---|---|---|
| 1 | `feat(api): 새 사진화 작업이 생기면 Pub/Sub으로 워커를 깨우기` | 메타데이터 토큰, 2초 한도, 재사용이면 보내지 않음 |
| 2 | `feat(api): 워커에게 Pub/Sub 구독 토큰을 대신 받아 주는 경로` | IAM generateAccessToken, DB를 건드리지 않음 |
| 3 | `feat(worker): 쉬는 동안 Pub/Sub 신호를 기다리다 바로 작업 가져가기` | pull 약 20초 대기, 토큰 50분 재사용, 안전망 유지 |
| 4 | `ci: API 배포에 Pub/Sub 토픽·구독 설정 넣기` | 일반 환경 변수 세 개 |
| 5 | `feat(web): 사진 대기 안내를 Pub/Sub 뒤 실제 시간으로` | "보통 1~2분", "1분쯤" |
| 6 | `docs(adr): ADR-0008 새 작업을 Pub/Sub 신호로 바로 알리기` | 대안 8개와 측정 |
| 7 | `docs: README와 backlog를 Phase 9 결과에 맞게` | 아키텍처 그림, API 표, 대기 화면 스크린샷 |
| 8 | `docs(devlog): Phase 9 회고` | 이 문서 |

## 목표

워커는 할 일이 없으면 묻는 간격을 15분까지 늘린다(Neon이 잠들게). 그래서 한동안 아무도 안 쓰다가
미리보기를 만들면 사진이 시작되기까지 최대 15분이 걸렸다. 새 작업이 생기면 API가 Pub/Sub에 알리고,
워커는 그 신호를 기다리다 바로 가져가게 한다.

## 정한 것

- Pub/Sub(GCP 관리형). MQTT도 검토했다: 브로커를 데스크톱에 두면 데스크톱을 인터넷에 열어야 하고(ADR-0002),
  VM에 두면 운영할 서버가 생기고, 관리형 MQTT는 새 외부 계정이 필요하다.
- 데스크톱 인증은 API가 구독 전용 서비스 계정의 짧은 토큰을 대신 받아 주는 방식(키 파일을 두지 않는다).
- 메시지는 내용 없는 신호. 어떤 작업을 할지는 지금처럼 claim이 DB에서 고른다.

## 9-1 학습 노트: 발행

- Cloud Run 안에서는 메타데이터 서버(`metadata.google.internal`)가 서비스 계정 토큰을 준다.
  `Metadata-Flavor: Google` 헤더가 있어야 답한다. 키 파일이 필요 없다.
- `tokio::time::timeout(d, future)`: 시간 안에 끝나지 않으면 기다리기를 그만두고 Err를 돌려준다.
  발행이 느려도 미리보기 응답은 최대 2초만 늦어진다.
- `if a && let Some(x) = … && let Err(e) = …`: 조건과 패턴 꺼내기를 한 줄로 잇는다(let chains, Rust 2024).
- 빈 구현이 늘 Err를 돌려주면 "실패해야 하는" 테스트는 Red 단계에서도 통과한다. 그런 테스트는 Green 뒤에도 통과하는지로 확인한다.

## 9-2 학습 노트: 구독 토큰을 대신 받아 주기

- IAM Credentials API의 `generateAccessToken`: 한 서비스 계정(posy-api)이 다른 계정(구독 전용)의 짧은 토큰을 만든다.
  만드는 쪽에 그 계정에 대한 Token Creator 권한이 있어야 한다. `scope`로 토큰이 할 수 있는 일을 Pub/Sub으로 좁힌다.
- `#[serde(rename_all = "camelCase")]`: Google 응답의 `accessToken`을 Rust 필드 `access_token`으로 받는다.
- "DB를 건드리지 않는다"는 테스트: `pool.close()`로 연결을 닫아 두고도 200이 나오는지 본다.
- 공통 부분(메타데이터 토큰 받기)은 두 번째로 쓰게 됐을 때 함수로 뺐다.

## 측정 (2026-12-05, 맥에서 사용자 토큰으로 REST pull)

- 메시지가 없을 때 pull은 약 20초 기다렸다 빈 응답(`{}`)을 준다: 20.1s, 19.4s, 19.5s.
- pull로 기다리는 중에 발행하면 0.3~0.9초 안에 받는다(발행 요청 시간 포함).
- 그래서 쉬는 동안 20초마다 한 번 묻는 셈이다. 한 달 약 13만 번 × 1KB ≈ 130MB, 무료 몫 10GiB의 1%대.

## 9-3 학습 노트: 워커가 신호 기다리기

- 쉬는 동안 `sleep(wait)` 대신 `Signal::wait(wait)`: 남은 시간 안에서 pull을 되풀이하고, 신호가 오면 바로 깨어난다.
  Pub/Sub을 쓸 수 없으면(설정 없음, 오류) 남은 시간만큼 그냥 쉰다. 원래 동작이 안전망이 된다.
- `tokio::time::timeout(left, pull(...))`: 남은 시간이 20초보다 짧으면 pull을 중간에 그만둔다.
  그때 받았던 신호는 확인(ack)되지 않아 10초 뒤 다시 온다. 메시지가 사라지지 않는다.
- `#[serde(default)]`: 빈 pull 응답은 `{}`라 receivedMessages 필드가 없다. 없으면 빈 Vec으로 채운다.
- 404(API에 Pub/Sub 없음)도 토큰처럼 받아 두고 50분 뒤 다시 묻는다. 배포 뒤 설정이 켜지면 워커를 다시 켜지 않아도 알아챈다.
- wiremock `up_to_n_times(1)`: 첫 응답만 이것으로, 다음부터는 다른 mock으로. "처음엔 t1, 다음엔 t2" 같은 순서를 만든다.

## GCP 설정 (2026-12-05, 맥의 gcloud로 한 번)

```bash
gcloud pubsub topics create posy-jobs
gcloud pubsub subscriptions create posy-worker --topic posy-jobs \
  --ack-deadline 10 --message-retention-duration 10m --expiration-period never
gcloud iam service-accounts create posy-worker-sub --display-name "posy 워커: 새 작업 신호 받기"
gcloud pubsub subscriptions add-iam-policy-binding posy-worker \
  --member serviceAccount:posy-worker-sub@posy-prod-516520.iam.gserviceaccount.com --role roles/pubsub.subscriber
gcloud pubsub topics add-iam-policy-binding posy-jobs \
  --member serviceAccount:posy-api@posy-prod-516520.iam.gserviceaccount.com --role roles/pubsub.publisher
gcloud iam service-accounts add-iam-policy-binding posy-worker-sub@posy-prod-516520.iam.gserviceaccount.com \
  --member serviceAccount:posy-api@posy-prod-516520.iam.gserviceaccount.com --role roles/iam.serviceAccountTokenCreator
```

- `--expiration-period never`: 기본값이면 31일 동안 아무도 pull하지 않을 때 구독이 지워진다.
- 키 파일은 만들지 않았다. 워커는 API(9-2)를 거쳐 1시간짜리 토큰만 받는다.

## 배포 뒤 측정 (2026-12-05, PR #26 머지 뒤)

- 배포된 API의 토큰 경로로 받은 토큰: 구독 pull은 200, 토픽 발행은 403(받기만 되는 권한 확인).
- 워커가 15분 동안 조용히 쉬던 중(마지막 확인 13:39)에 공개 사이트에서 미리보기를 만들었다(SOWUCyJQZr).

| 시각(UTC) | 일 |
|---|---|
| 13:54:51.1 | 미리보기 요청 보냄 (201, 응답 2.7초. 발행 포함) |
| 13:54:54.7 | 워커가 새 작업 신호를 받음 |
| 13:54:55.7 | 사진화 시작 (요청부터 4.6초) |
| 13:56:03.8 | 사진 완성 (사진화 68초, 요청부터 73초) |

- Phase 9 전이었다면 이 상황에서 워커는 다음 확인(최대 15분 뒤)까지 몰랐다.

## 막혔던 것

- **Red에서 이미 통과하는 테스트**: "실패해야 한다"는 테스트(거절, 시간 초과, 설정 없음)는 빈 구현이 늘 실패나 쉬기를 돌려줘서 처음부터 통과했다. 지우지 않고, Green 뒤에도 그대로 통과하는지로 확인했다.
- **기다리는 시간이 문서에 없다**: pull이 메시지 없이 얼마나 기다려 주는지 공식 문서에 숫자가 없었다. 워커를 만들기 전에 GCP 설정을 먼저 하고 직접 재서(약 20초) 요청 한도(60초)와 비용을 정했다.
- **신호를 놓친 줄 모르는 구조**: 신호가 안 와도 워커는 조용히 예전 방식(최대 15분)으로 돈다. 안전하지만 고장이 드러나지 않는다. 배포 뒤 받은 토큰으로 pull(200)과 발행(403)을 직접 확인하고, 워커 로그의 "새 작업 신호를 받았다"로 실제 동작을 봤다.

## 회고

- 처음 떠올린 방식(키 파일, MQTT)보다 "이미 있는 것으로 권한을 좁게"가 맞았다. 워커 토큰과 API 경로 하나로 데스크톱에 새 비밀 없이 끝났다.
- 신호에 내용을 담지 않은 것이 설계를 가볍게 했다. 순서, 중복, 유실을 신경 쓸 필요가 없고 DB가 계속 진실이다.
- 측정을 계획 안에 넣은 것이 좋았다. 20초라는 숫자 하나로 요청 한도, 비용, 안내 문구가 정해졌다.
- 남은 것: GPU를 다른 일에 쓰고 있거나 데스크톱이 꺼져 있으면 여전히 늦다. 이건 신호로 풀 문제가 아니라 화면 안내(backlog 3번)로 다룬다.

## 면접에서 이야기할 포인트

- **폴링을 이벤트로 바꾸되 무료 DB는 계속 재우기**: 묻는 간격을 줄이면 Neon이 잠들지 못한다. DB가 아닌 Pub/Sub에서 기다리게 해서 "빨리 알기"와 "DB 재우기"를 함께 얻었다. 최대 15분 → 4.6초.
- **대안을 비용과 운영으로 고르기**: MQTT(데스크톱, VM, 관리형), 롱폴링, LISTEN/NOTIFY, push를 각각 Cloud Run 요금 방식, Neon의 잠들기 조건, "데스크톱을 열지 않는다"는 원칙으로 걸렀다.
- **키 파일 없는 인증**: Cloud Run 메타데이터 토큰과 IAM generateAccessToken으로, 데스크톱은 기존 워커 토큰만으로 구독 전용 1시간 토큰을 받는다. 권한은 하나씩만 주고 403으로 확인했다.
- **신호는 힌트, 진실은 DB**: 메시지에 내용을 담지 않아 유실과 중복에 강하고, Pub/Sub이 고장 나도 예전 방식이 안전망으로 남는다.
- **모르는 값은 재고 나서 정하기**: 문서에 없는 pull 대기 시간을 먼저 재서 타임아웃과 비용 계산의 근거로 썼다.

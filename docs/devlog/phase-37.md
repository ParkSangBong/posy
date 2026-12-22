# Phase 37: 운영 점검을 정말 매시간 돌리기

- 기간: 2026-12-22
- 브랜치: `phase-37/hourly-scheduler`
- 결정 기록: [ADR-0013](../adr/0013-ops-alerts.md) 결정 4(추가)

## 목표

Phase 36에서 기한 지난 IP(24시간)와 추천 문장(7일)을 매시간 운영 점검(`GET /api/ops/status`) 때 지우게 했다.
그런데 그 점검을 부르는 GitHub Ops check가 "매시 17분"으로 적혀 있어도 실제로는 몇 시간에 한 번 돌았다.
개인정보처리방침의 보관 기간을 지키려면 점검이 정시에 불려야 한다.

GitHub 실행 기록(2026-12-19 11:57 ~ 12-21 22:36 UTC, 58시간 동안 12번)의 간격은 2.8~9.6시간이었다.

## 정한 것 (계획 승인 때)

| 질문 | 정한 것 |
|---|---|
| 무엇이 정시에 부르나 | GCP Cloud Scheduler 작업 하나. 코드는 바꾸지 않는다 |
| 메일 알림 | 지금처럼 GitHub Ops check가 맡는다(늦는 것은 감수) |
| 어느 주소를 부르나 | 사이트 주소(`https://posy.quitelog.com/api/ops/status`). API는 웹 서버가 붙인 비밀 헤더가 있는 요청만 받아서(ADR-0011) Cloud Run 주소로는 못 부른다 |
| Neon 사용량 확인 | 건너뛴다. 계산상 여유가 크고, 무료 요금제는 한도를 넘으면 돈을 받지 않고 멈춘다 |

대안: GCP 가동 점검(간격을 15분보다 길게 못 잡아 DB를 너무 자주 깨운다), API 서버 안 타이머(Cloud Run은 요청이 없으면 멈춘다),
그대로 두고 문서에만 적기(개인정보를 약속보다 오래 둔다).

## 비용 확인 (만들기 전, 읽기만 하는 gcloud 명령)

- Cloud Scheduler는 결제 계정당 작업 3개까지 무료이고, 넘으면 작업 하나에 한 달 $0.10이다(실행 횟수로는 받지 않는다).
  posy 프로젝트는 Scheduler 기능이 꺼져 있었고, 같은 결제 계정의 다른 프로젝트도 쓰지 않았다. 작업 1개라 0원이다.
- Neon 무료 요금제는 프로젝트당 한 달 100 CU-시간이다. 매시간 깨우면 한 번에 5~6분 켜져 하루 24번 × 31일 ≈ 74시간,
  가장 작은 크기(0.25 CU)로 약 19 CU-시간이다. 실제 사용자가 쓰는 시간은 더해지는데, 콘솔에서 보지는 않았다.
- `/api/ops/status` 응답은 Vercel에서 캐시되지 않는다(`cache-control: public, max-age=0, must-revalidate`, `x-vercel-cache: MISS`).
  캐시되면 API가 불리지 않아 지우기도 안 된다.

## 한 일 (운영 GCP, 사용자 승인 뒤)

```bash
gcloud services enable cloudscheduler.googleapis.com --project posy-prod-516520
gcloud scheduler jobs create http posy-ops-status \
  --project posy-prod-516520 --location asia-northeast3 \
  --schedule "17 * * * *" --time-zone "Asia/Seoul" \
  --uri "https://posy.quitelog.com/api/ops/status" --http-method GET \
  --attempt-deadline 60s \
  --description "매시간 운영 점검 호출(기한 지난 IP·추천 문장 지우기). Phase 37, ADR-0013"
```

- 다시 시도는 두지 않았다(기본값). 한 번 놓쳐도 다음 정시에 다시 부르고, 지우기는 몇 번 불러도 결과가 같다.
- 문서: ADR-0013 결정 4와 대안·감수할 점, `ops-check.yml` 주석(지우기는 Scheduler, 알림은 이 워크플로),
  security.md(지우는 주체와 Scheduler 실행 로그 30일), README 운영 절, backlog 운영 줄.
  Phase 36 devlog의 "(아직 안 봄)"에 운영 첫 호출 결과(`recommend_ips: 4`)를 적었다.

## 커밋

| 커밋 | 내용 |
|---|---|
| (이 커밋) | Phase 37 문서. 코드 변경은 없다 |

## 확인

- 수동 실행(`gcloud scheduler jobs run`, 2026-12-22 10:33 KST): Scheduler 로그 `AttemptFinished` 200,
  Cloud Run 로그에 `/api/ops/status` 200(사용자 에이전트 `Google-Cloud-Scheduler`). 사이트 주소를 거쳐 API까지 갔다.
  명령은 한 번 보냈는데 실행 기록은 두 번(10:33:13, 10:33:44) 남았다. 원인은 확인하지 않았다.
  지우기는 몇 번 불러도 결과가 같아 문제는 없다.
- 정시 실행: 11:17부터 15:17(KST)까지 다섯 번 모두 정시에 돌았다. API에는 매번 17분 5~6초에 닿았고,
  Scheduler·Cloud Run 모두 200이었다. 같은 다섯 시간 동안 GitHub Ops check는 12:53에 한 번 돌았다.

## 학습 노트

- GitHub Actions의 `schedule`은 "이 시각 이후 언젠가"에 가깝다. GitHub가 바쁘면 늦추거나 건너뛴다. 정시가 중요한 일은 맡기지 않는다.
- Cloud Scheduler 작업은 cron 식 + 시간대 + 대상(HTTP 주소)으로 이뤄진다. 결과는 Cloud Logging의 `cloud_scheduler_job` 로그
  (`AttemptStarted`, `AttemptFinished`와 응답 코드)로 본다. 작업 설명의 `lastAttemptTime`, `status`로도 마지막 실행을 볼 수 있다.
- 응답 코드가 200이면 Scheduler는 성공으로 본다. 점검 결과가 `ok: false`여도 200이라 Scheduler 쪽에서는 성공이다. 알림은 GitHub 몫이다.

## 회고

- Phase 36에서 "매시간 이미 도는 점검을 쓰자"고 정할 때, 실제로 매시간 도는지 실행 기록을 보지 않았다.
  기록을 한 번 봤다면 Phase 36에서 함께 정했을 일이다.
- 남은 것: 메일 알림은 여전히 GitHub 시간대로 늦다. 알림까지 정시로 하려면 Scheduler 실패나 `ok: false`를 GCP에서 메일로 보내는 설정이 필요하다(이번에는 하지 않음).

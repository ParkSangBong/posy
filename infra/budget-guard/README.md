# budget-guard

예산 `posy-budget`(5,000원, 크레딧 제외) 알림을 Pub/Sub 토픽 `posy-budget`으로 받아,
지출이 예산에 닿으면 프로젝트의 결제 연결을 끊는다. Google Cloud에는 지출 상한이 없기 때문이다.

결제가 끊기면 Cloud Run 등이 멈춘다. 다시 켜려면 Console의 결제 → 내 프로젝트에서 결제 계정을 다시 연결한다.

- 로직: `guard.js` (테스트: `just infra-check`)
- 진입점: `index.js` (`budgetGuard`)

## 배포 (처음 한 번, 코드를 바꿨을 때)

```bash
gcloud functions deploy budget-guard --gen2 --region=asia-northeast3 \
  --runtime=nodejs24 --source=infra/budget-guard --entry-point=budgetGuard \
  --trigger-topic=posy-budget --service-account=budget-guard@posy-prod-516520.iam.gserviceaccount.com \
  --set-env-vars=PROJECT_ID=posy-prod-516520 --max-instances=1
```

서비스 계정 `budget-guard`에는 이 프로젝트의 `roles/billing.projectManager`만 준다(결제 연결을 끊는 권한).

처음 배포한 뒤 한 번, 트리거(같은 서비스 계정)가 함수를 부를 수 있게 한다. 이것이 없으면 알림이 403으로 거절되어
예산을 넘어도 아무 일도 일어나지 않는다:

```bash
gcloud run services add-iam-policy-binding budget-guard --region=asia-northeast3 \
  --member=serviceAccount:budget-guard@posy-prod-516520.iam.gserviceaccount.com --role=roles/run.invoker
```

확인: 한도 미만 알림을 보내고 로그에 `budget-guard: under`가 찍히는지 본다(결제는 끊기지 않는다).

```bash
gcloud pubsub topics publish posy-budget --message='{"costAmount":10,"budgetAmount":5000}'
gcloud logging read 'resource.labels.service_name="budget-guard" AND textPayload:"budget-guard:"' --freshness=5m --limit=3
```

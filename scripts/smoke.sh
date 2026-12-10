#!/usr/bin/env bash
# 배포 확인(smoke test): 주소 하나로 API가 DB까지 제대로 닿는지 본다.
# 사용: scripts/smoke.sh https://posy.quitelog.com (웹 주소면 Vercel → API → DB를 모두 지난다)
#
# 정해 둔 꽃다발(빨간 장미 10송이, seed 1)을 만든다. 처음 한 번만 새로 만들고(201) 그 뒤로는
# 같은 미리보기를 다시 쓴다(200). 그래서 몇 번을 돌려도 미리보기가 늘지 않고 하루 한도도 쓰지 않는다.
#
# Cloud Run 주소로 바로 부를 때는 환경 변수 PROXY_SECRET을 주면 웹 서버처럼 비밀 헤더를 붙인다(ADR-0011).
# 웹 주소나 로컬 API(비밀 값 없음)는 그냥 부른다.
set -euo pipefail

base="${1:?사용: scripts/smoke.sh <주소>}"
base="${base%/}"
# 잠든 Cloud Run·Neon이 깨어나는 시간까지 기다린다
timeout=60
# curl이 모든 요청에 쓰는 옵션. 비밀 값이 있으면 헤더를 더한다
opts=(--max-time "$timeout")
if [ -n "${PROXY_SECRET:-}" ]; then
  opts+=(-H "x-posy-proxy-secret: $PROXY_SECRET")
fi

fail() {
  echo "실패: $*" >&2
  exit 1
}

echo "· 상태 확인"
health=$(curl -fsS "${opts[@]}" "$base/api/health") || fail "/api/health에 닿지 않는다"
[ "$health" = ok ] || fail "/api/health가 ok가 아니다: $health"

echo "· 카탈로그 (DB)"
catalog=$(curl -fsS "${opts[@]}" "$base/api/catalog") || fail "/api/catalog에 닿지 않는다"
flowers=$(jq '.flowers | length' <<<"$catalog") || fail "카탈로그가 JSON이 아니다"
[ "$flowers" -gt 0 ] || fail "카탈로그에 꽃이 없다(시드를 넣었나?)"

echo "· 미리보기 만들기"
body='{"input":{"shape":"round","size":"m","wrapping":"kraft","items":[{"flower":"rose","color":"red","stems":10}]},"seed":1}'
# -w: 본문 다음 줄에 상태 코드를 붙인다
response=$(curl -sS "${opts[@]}" -w '\n%{http_code}' \
  -H 'content-type: application/json' -d "$body" "$base/api/previews") ||
  fail "/api/previews에 닿지 않는다"
status=${response##*$'\n'}
json=${response%$'\n'*}
case "$status" in
  200 | 201) ;;
  *) fail "미리보기 만들기가 $status: $json" ;;
esac
guide=$(jq -r '.guide_url' <<<"$json")

echo "· 밑그림 PNG"
# 파일로 받은 뒤 앞부분을 본다(파이프로 앞 8바이트만 읽으면 curl이 쓰기 에러로 끝날 수 있다)
png=$(mktemp)
trap 'rm -f "$png"' EXIT
curl -fsS "${opts[@]}" -o "$png" "$base$guide" || fail "$guide에 닿지 않는다"
# PNG는 89 50 4E 47 0D 0A 1A 0A로 시작한다
signature=$(head -c 8 "$png" | od -An -tx1 | tr -d ' \n')
[ "$signature" = 89504e470d0a1a0a ] || fail "$guide가 PNG가 아니다"

echo "통과: 꽃 ${flowers}종, 미리보기 $status ($guide)"

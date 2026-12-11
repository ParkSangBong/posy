#!/usr/bin/env bash
# DB 백업(Phase 22, ADR-0014): 환경 변수 DATABASE_URL의 DB를 pg_dump custom 형식(압축됨) 파일 하나로 받는다.
# 사용: DATABASE_URL=... scripts/db-backup.sh <출력 파일>
#
# IP 표(preview_requests)는 구조만 넣고 내용은 넣지 않는다. 개인정보처리방침에 IP는 24시간 뒤 지운다고 적었는데,
# 백업에 들어가면 보관 기간 동안 남기 때문이다. 다 받은 뒤 백업 목록에 그 표의 내용이 없는지 한 번 더 확인한다.
# pg_dump는 서버보다 버전이 같거나 높아야 한다(운영 Neon은 PostgreSQL 18).
set -euo pipefail

out="${1:?사용: DATABASE_URL=... scripts/db-backup.sh <출력 파일>}"
: "${DATABASE_URL:?DATABASE_URL이 필요하다}"

pg_dump --format=custom --no-owner --no-privileges \
  --exclude-table-data=public.preview_requests \
  --dbname="$DATABASE_URL" --file="$out"

# pg_restore --list: 백업 안에 든 항목 목록(구조, 표 내용 등)만 본다
if pg_restore --list "$out" | grep -q "TABLE DATA public preview_requests"; then
  echo "백업에 IP 표의 내용이 들어갔다: $out" >&2
  rm -f "$out"
  exit 1
fi
echo "백업 완료: $out ($(wc -c < "$out" | tr -d ' ') bytes)"

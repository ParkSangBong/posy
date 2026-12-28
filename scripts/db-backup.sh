#!/usr/bin/env bash
# DB 백업(Phase 22, ADR-0014): 환경 변수 DATABASE_URL의 DB를 pg_dump custom 형식(압축됨) 파일 하나로 받는다.
# 사용: DATABASE_URL=... scripts/db-backup.sh <출력 파일>
#
# 개인정보가 있는 표(db-backup.filter)는 구조만 넣고 내용은 넣지 않는다. 개인정보처리방침에 IP는 24시간,
# 추천 문장은 7일 뒤 지운다고 적었는데, 백업에 들어가면 보관 기간 동안 남기 때문이다.
# 다 받은 뒤 백업 목록에 그 표들의 내용이 없는지 한 번 더 확인한다.
# pg_dump는 서버보다 버전이 같거나 높아야 한다(운영 Neon은 PostgreSQL 18). --filter는 17부터 있다.
set -euo pipefail

out="${1:?사용: DATABASE_URL=... scripts/db-backup.sh <출력 파일>}"
: "${DATABASE_URL:?DATABASE_URL이 필요하다}"
filter="$(dirname "$0")/db-backup.filter"

pg_dump --format=custom --no-owner --no-privileges \
  --filter="$filter" \
  --dbname="$DATABASE_URL" --file="$out"

# pg_restore --list: 백업 안에 든 항목 목록(구조, 표 내용 등)만 본다. 목록을 먼저 변수에 담는다.
# 파이프로 바로 grep -q에 넘기면, 찾자마자 끝난 grep 때문에 pg_restore가 끊기고 pipefail이 "없음"으로 만든다
list="$(pg_restore --list "$out")"
while read -r table; do
  if grep -q "TABLE DATA public $table " <<<"$list"; then
    echo "내용을 빼야 할 표가 백업에 들어갔다: $table ($out)" >&2
    rm -f "$out"
    exit 1
  fi
done < <(sed -n 's/^exclude table_data public\.//p' "$filter")
echo "백업 완료: $out ($(wc -c < "$out" | tr -d ' ') bytes)"

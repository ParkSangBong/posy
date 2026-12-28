#!/usr/bin/env bash
# 되살리기 연습(Phase 22, ADR-0014): 백업 파일 하나를 새 Postgres 18 컨테이너에 되살리고, 쓸 수 있는지 확인한다.
# 사용: scripts/restore-drill.sh            (버킷의 가장 최근 백업을 받는다. 운영자 gcloud 로그인 필요)
#       scripts/restore-drill.sh <백업 파일>  (가지고 있는 파일로)
#
# 확인하는 것: 표가 모두 되살아났는지(미리보기·꽃 카탈로그가 있는지), 마이그레이션 버전이 코드와 같은지,
# 되살린 DB에 API를 붙여 가장 최근 미리보기와 밑그림이 열리는지, 개인정보 표(db-backup.filter)가 비어 있는지.
# 컨테이너(5434 포트)와 API(8090 포트)는 끝나면 멈춘다. 운영 DB와 로컬 개발 DB(5433)는 건드리지 않는다.
set -euo pipefail

bucket="${BACKUP_BUCKET:-posy-prod-516520-db-backups}"
container=posy-restore-drill
db_port=5434
api_port=8090
db_url="postgres://postgres:drill@127.0.0.1:$db_port/postgres"
work="$(mktemp -d)"
api_pid=""

# 끝나면(실패해도) API와 컨테이너를 멈추고, 받은 백업 파일(사용자 데이터)이 든 임시 폴더를 지운다
cleanup() {
  if [ -n "$api_pid" ]; then
    kill "$api_pid" 2>/dev/null || true
    wait "$api_pid" 2>/dev/null || true
  fi
  docker stop "$container" >/dev/null 2>&1 || true
  rm -rf -- "$work"
}
trap cleanup EXIT

dump="${1:-}"
if [ -z "$dump" ]; then
  latest="$(gcloud storage ls "gs://$bucket/" | sort | tail -n 1)"
  [ -n "$latest" ] || { echo "버킷에 백업이 없다: gs://$bucket" >&2; exit 1; }
  echo "가장 최근 백업: $latest"
  gcloud storage cp -q "$latest" "$work/"
  dump="$work/$(basename "$latest")"
fi

# --rm: 멈추면 컨테이너가 스스로 사라진다(데이터도 함께)
echo "새 Postgres 18 컨테이너에 되살리는 중..."
docker run -d --rm --name "$container" -e POSTGRES_PASSWORD=drill -p "127.0.0.1:$db_port:5432" postgres:18 >/dev/null
until docker exec "$container" pg_isready -q -U postgres; do sleep 1; done
docker cp "$dump" "$container:/tmp/backup.dump"
docker exec "$container" pg_restore --no-owner --exit-on-error -U postgres -d postgres /tmp/backup.dump

q() { docker exec "$container" psql -U postgres -d postgres -Atc "$1"; }
fail() { echo "실패: $1" >&2; exit 1; }

previews="$(q 'SELECT count(*) FROM previews')"
jobs="$(q 'SELECT count(*) FROM photo_jobs')"
photos="$(q "SELECT count(*) FROM photo_jobs WHERE status = 'done'")"
flowers="$(q 'SELECT count(*) FROM flowers')"
db_version="$(q 'SELECT max(version) FROM _sqlx_migrations')"
# 마이그레이션 파일 이름 앞 숫자(0014_...)가 버전이다. 10#: 앞의 0 때문에 8진수로 읽지 않게 한다
code_version="$(ls crates/db/migrations | sed -n 's/^\([0-9]*\)_.*/\1/p' | sort | tail -n 1)"
code_version="$((10#$code_version))"

echo "미리보기 $previews개, 사진 작업 $jobs개(완성 $photos개), 꽃 $flowers종, 마이그레이션 $db_version(코드 $code_version)"
[ "$previews" -gt 0 ] || fail "미리보기가 없다"
[ "$flowers" -gt 0 ] || fail "꽃 카탈로그가 없다"
[ "$db_version" -eq "$code_version" ] || echo "참고: 백업의 마이그레이션 버전($db_version)이 코드($code_version)와 다르다. API가 켜질 때 나머지를 적용한다"

echo "되살린 DB에 API를 붙이는 중(127.0.0.1:$api_port)..."
DATABASE_URL="$db_url" API_ADDR="127.0.0.1:$api_port" PROXY_SECRET="" cargo run -q -p api --bin api >"$work/api.log" 2>&1 &
api_pid=$!
for _ in $(seq 1 120); do
  curl -fs "http://127.0.0.1:$api_port/api/health" >/dev/null 2>&1 && break
  kill -0 "$api_pid" 2>/dev/null || { cat "$work/api.log" >&2; fail "API가 켜지지 않았다"; }
  sleep 1
done
id="$(q 'SELECT id FROM previews ORDER BY created_at DESC LIMIT 1')"
base="http://127.0.0.1:$api_port/api/previews/$id"
curl -fs "$base" >/dev/null || fail "미리보기 $id를 열지 못했다"
type="$(curl -fs -o /dev/null -w '%{content_type}' "$base/guide.png")" || fail "미리보기 $id의 밑그림을 열지 못했다"
[ "$type" = "image/png" ] || fail "밑그림 형식이 이상하다: $type"
echo "가장 최근 미리보기 $id와 밑그림이 열린다"

# API가 켜지며 남은 마이그레이션을 적용한 뒤라, 예전 백업에도 이 표들이 모두 있다
while read -r table; do
  rows="$(q "SELECT count(*) FROM $table")"
  [ "$rows" -eq 0 ] || fail "백업에 개인정보가 들어 있다: $table $rows줄"
done < <(sed -n 's/^exclude table_data public\.//p' scripts/db-backup.filter)
echo "개인정보 표는 모두 비어 있다"
echo "되살리기 연습 통과"

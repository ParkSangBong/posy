#!/usr/bin/env bash
# 데스크톱 AI 워커 배포: main에서 빌드된 최신 worker.exe를 받아 데스크톱에 옮기고 다시 켠다.
# 사용: scripts/deploy-worker.sh (gh 로그인과 `ssh posy-desktop` 필요, 데스크톱이 켜져 있어야 한다)
#
# 데스크톱 SSH 셸은 PowerShell이다. 워커는 작업 스케줄러 작업 posy-worker로 돈다.
# 하던 사진화는 끊기지만, API가 시간 초과 뒤 그 작업을 다시 대기열에 넣는다.
set -euo pipefail

host=posy-desktop
task=posy-worker
dest='C:\posy-ai\worker.exe'

fail() {
  echo "실패: $*" >&2
  exit 1
}

echo "· main에서 성공한 최신 빌드 찾기"
run_id=$(gh run list --workflow worker-exe.yml --branch main --event push --status success \
  --limit 1 --json databaseId --jq '.[0].databaseId')
[ -n "$run_id" ] || fail "main에서 성공한 Worker exe 빌드가 없다"

tmp=$(mktemp -d)
# trap: 스크립트가 어떻게 끝나든 임시 폴더를 지운다
trap 'rm -rf "$tmp"' EXIT
gh run download "$run_id" --name worker-exe --dir "$tmp"
[ -f "$tmp/worker.exe" ] || fail "artifact에 worker.exe가 없다"
echo "  실행 $run_id의 worker.exe ($(du -h "$tmp/worker.exe" | cut -f1))"

echo "· 데스크톱 워커 멈추기"
# 작업이 아직 없으면(처음 설치 전) 건너뛴다. 프로세스가 끝날 때까지 기다려야 파일을 덮어쓸 수 있다
ssh "$host" "if (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue) { Stop-ScheduledTask -TaskName $task }; Stop-Process -Name worker -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 2"

echo "· worker.exe 옮기기"
scp -q "$tmp/worker.exe" "$host:$dest"

echo "· 데스크톱 워커 켜기"
ssh "$host" "if (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue) { Start-ScheduledTask -TaskName $task; 'started' } else { 'no task yet' }"

echo "완료"

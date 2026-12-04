# 데스크톱 AI 워커 실행 스크립트. 데스크톱의 C:\posy-ai\start-worker.ps1에 두고,
# 작업 스케줄러 작업 posy-worker가 로그인할 때 실행한다. (Windows PowerShell 5.1, UTF-8 BOM으로 저장)
#
# worker.env(API_URL, COMFY_URL)와 worker-token.txt(WORKER_TOKEN)를 읽어 worker.exe를 켠다.
# 워커가 어떤 이유로든 끝나면 1분 뒤 다시 켠다. 로그는 logs\worker-날짜.log, 14일이 지나면 지운다.
$ErrorActionPreference = 'Stop'
$root = 'C:\posy-ai'
$logs = Join-Path $root 'logs'
New-Item -ItemType Directory -Force $logs | Out-Null

# KEY=VALUE 줄을 환경 변수로 넣는다
Get-Content (Join-Path $root 'worker.env') | ForEach-Object {
    if ($_ -match '^\s*([A-Z_]+)\s*=\s*(.*?)\s*$') { Set-Item "env:$($Matches[1])" $Matches[2] }
}
$env:WORKER_TOKEN = (Get-Content (Join-Path $root 'worker-token.txt') -Raw).Trim()
# 로그 파일에 색 코드(ANSI)가 섞이지 않게 한다
$env:NO_COLOR = '1'

while ($true) {
    Get-ChildItem $logs -Filter 'worker-*.log' |
        Where-Object LastWriteTime -lt (Get-Date).AddDays(-14) |
        Remove-Item
    $log = Join-Path $logs ('worker-{0:yyyyMMdd}.log' -f (Get-Date))
    # cmd로 실행해 출력을 UTF-8 그대로 붙인다 (PowerShell 5.1의 >> 는 UTF-16으로 바꿔 쓴다)
    cmd /c "`"$root\worker.exe`" >> `"$log`" 2>&1"
    Add-Content $log "worker exited with code $LASTEXITCODE, restarting in 60s" -Encoding ascii
    Start-Sleep -Seconds 60
}

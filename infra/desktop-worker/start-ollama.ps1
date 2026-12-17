# 데스크톱 Ollama 실행 스크립트(Phase 32). 데스크톱의 C:\posy-ai\start-ollama.ps1에 두고,
# 작업 스케줄러 작업 posy-ollama가 로그인할 때 실행한다. (Windows PowerShell 5.1, UTF-8 BOM으로 저장)
#
# 워커가 한 문장 추천을 이 Ollama(127.0.0.1:11434, 바깥에는 열지 않는다)로 답한다.
# OLLAMA_KEEP_ALIVE=0: 답이 끝나자마자 모델을 내려 VRAM을 사진에 돌려준다(ADR-0020).
# Ollama가 어떤 이유로든 끝나면 1분 뒤 다시 켠다. 로그는 logs\ollama-날짜.log, 14일이 지나면 지운다.
$ErrorActionPreference = 'Stop'
$root = 'C:\posy-ai'
$logs = Join-Path $root 'logs'
$ollama = Join-Path $env:LOCALAPPDATA 'Programs\Ollama\ollama.exe'
New-Item -ItemType Directory -Force $logs | Out-Null

$env:OLLAMA_KEEP_ALIVE = '0'

while ($true) {
    Get-ChildItem $logs -Filter 'ollama-*.log' |
        Where-Object LastWriteTime -lt (Get-Date).AddDays(-14) |
        Remove-Item
    $log = Join-Path $logs ('ollama-{0:yyyyMMdd}.log' -f (Get-Date))
    # cmd로 실행해 출력을 그대로 붙인다 (PowerShell 5.1의 >> 는 UTF-16으로 바꿔 쓴다)
    cmd /c "`"$ollama`" serve >> `"$log`" 2>&1"
    Add-Content $log "ollama exited with code $LASTEXITCODE, restarting in 60s" -Encoding ascii
    Start-Sleep -Seconds 60
}

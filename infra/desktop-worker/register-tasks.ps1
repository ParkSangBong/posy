# 데스크톱에서 한 번 실행한다(ssh posy-desktop으로 실행해도 된다). 다시 실행해도 같은 결과가 된다.
# - posy-worker: 로그인할 때 start-worker.ps1을 켠다
# - posy-comfyui(이미 있는 작업): 로그인할 때 ComfyUI도 켜지게 한다. 모델은 작업할 때만 VRAM에 올라간다
# - posy-ollama: 로그인할 때 start-ollama.ps1을 켠다(한 문장 추천, Phase 32). 모델은 답하는 동안만 VRAM에 올라간다
# 모두 "로그인해 있을 때만" 돈다(비밀번호를 저장하지 않으려고). 재부팅하면 로그인해야 켜진다.
$ErrorActionPreference = 'Stop'
$user = $env:USERNAME
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $user
$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
# 시간 제한 없음, 같은 작업은 하나만
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) `
    -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew
$action = New-ScheduledTaskAction -Execute 'powershell.exe' `
    -Argument '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\posy-ai\start-worker.ps1'

Register-ScheduledTask -TaskName posy-worker -Action $action -Trigger $trigger `
    -Principal $principal -Settings $settings -Force | Out-Null
$ollamaAction = New-ScheduledTaskAction -Execute 'powershell.exe' `
    -Argument '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\posy-ai\start-ollama.ps1'
Register-ScheduledTask -TaskName posy-ollama -Action $ollamaAction -Trigger $trigger `
    -Principal $principal -Settings $settings -Force | Out-Null
Set-ScheduledTask -TaskName posy-comfyui -Trigger $trigger | Out-Null
'registered posy-worker, posy-ollama, posy-comfyui starts at logon'

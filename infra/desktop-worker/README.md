# desktop-worker

집 Windows 데스크톱(RTX 3060 Ti 8GB)에서 AI 워커를 상시 돌리는 설정이다. 데스크톱에는 Rust를 설치하지 않고,
GitHub Actions(Windows 러너)가 빌드한 `worker.exe`만 둔다. 맥에서 `ssh posy-desktop`(PowerShell)으로 설치·배포한다.

- `start-worker.ps1`: `worker.env`·`worker-token.txt`를 읽어 `worker.exe`를 켜고, 끝나면 1분 뒤 다시 켠다. 로그는 `C:\posy-ai\logs\worker-날짜.log`(14일 보관)
- `start-ollama.ps1`: `OLLAMA_KEEP_ALIVE=0`으로 `ollama serve`를 켜고(127.0.0.1:11434만), 끝나면 1분 뒤 다시 켠다. 워커가 한 문장 추천에 쓴다.
  로그는 `C:\posy-ai\logs\ollama-날짜.log`(14일 보관)
- `register-tasks.ps1`: 작업 스케줄러에 `posy-worker`, `posy-ollama`를 등록하고, 기존 `posy-comfyui`도 로그인할 때 켜지게 한다

세 작업 모두 **로그인해 있을 때만** 돈다(비밀번호를 저장하지 않으려고). 재부팅하면 로그인해야 켜진다.
작업 창(ComfyUI, 워커)이 화면에 뜨는데, 닫으면 그 프로그램이 꺼지므로 최소화만 한다.

## 데스크톱 폴더 (`C:\posy-ai`)

| 파일 | 내용 |
|---|---|
| `worker.exe` | `just deploy-worker`가 옮긴다 |
| `worker.env` | `API_URL=<Cloud Run 주소>`, `COMFY_URL=http://127.0.0.1:8188` (워커는 Vercel을 거치지 않는다). 추천용 `OLLAMA_URL`, `RECOMMEND_MODEL`은 기본값(`http://127.0.0.1:11434`, `qwen3-vl:8b-instruct`)이면 적지 않는다 |
| `worker-token.txt` | 워커 토큰. 아래 명령으로만 넣는다(값을 화면에 띄우지 않는다) |
| `start-worker.ps1`, `start-ollama.ps1`, `register-tasks.ps1` | 이 폴더의 파일을 복사한다 (UTF-8 BOM. Windows PowerShell 5.1이 한글을 읽으려면 필요하다) |

## 처음 설치

```bash
# Ollama(%LOCALAPPDATA%\Programs\Ollama)와 추천 모델(qwen3-vl:8b-instruct)이 먼저 설치되어 있어야 한다
scp infra/desktop-worker/start-worker.ps1 infra/desktop-worker/start-ollama.ps1 infra/desktop-worker/register-tasks.ps1 'posy-desktop:C:/posy-ai/'
# worker.env는 위 표대로 만들어 scp로 옮긴다
t=$(gcloud secrets versions access latest --secret=posy-worker-token) && printf %s "$t" | ssh posy-desktop '[Console]::In.ReadToEnd().Trim() | Set-Content -NoNewline -Encoding ascii C:\posy-ai\worker-token.txt; "bytes=" + (Get-Item C:\posy-ai\worker-token.txt).Length'; unset t
ssh posy-desktop 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\posy-ai\register-tasks.ps1'
just deploy-worker
```

토큰은 변수(`t`)에 먼저 받아서 보낸다. `gcloud ... | ssh ...`로 바로 이으면, gcloud가 몇 초 늦게 값을 내보낼 때
데스크톱 PowerShell이 입력을 기다리다 멈춘다. 토큰을 바꾸면(`posy-worker-token` 새 버전) 같은 명령으로 다시 넣고 `just deploy-worker`로 워커를 다시 켠다.

## 새 워커 배포

워커·comfy가 바뀐 커밋이 main에 머지되면 Worker exe 워크플로가 빌드한다. 성공한 뒤 맥에서:

```bash
just deploy-worker
```

## 확인

```bash
ssh posy-desktop 'Get-Content C:\posy-ai\logs\worker-*.log -Tail 20 -Encoding UTF8'
ssh posy-desktop 'nvidia-smi --query-gpu=memory.used,memory.free --format=csv'
```

남은 VRAM이 6GB(`MIN_FREE_MIB`) 미만이면 워커는 작업을 가져가지 않고 "남은 VRAM이 모자라거나…" 로그를 남긴다.
사진화가 끝나면 ComfyUI에서 모델을 내려(`/free`) VRAM이 약 1GB로 돌아온다.
SSH 화면에서는 한글 로그가 깨져 보일 수 있다(콘솔 인코딩 문제, 파일은 UTF-8이다).

Ollama는 다음으로 본다. 답하는 중이 아니면 `/api/ps`의 모델 목록이 비어 있어야 한다(`OLLAMA_KEEP_ALIVE=0`).

```bash
ssh posy-desktop '(Invoke-WebRequest -UseBasicParsing http://127.0.0.1:11434/api/ps).Content'
ssh posy-desktop 'Get-Content C:\posy-ai\logs\ollama-*.log -Tail 20 -Encoding UTF8'
```

추천 평가(`just recommend-eval`)는 이 Ollama를 SSH 터널(`ssh -N -L 11434:127.0.0.1:11434 posy-desktop`)로 쓴다. 데스크톱에서 `ollama serve`를 따로 켜면
같은 포트라 켜지지 않는다. 질문마다 모델을 다시 올리므로(약 4초) 평가가 그만큼 느리다.

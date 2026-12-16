-- 한 문장 추천 작업(Phase 32, ADR-0020). 사이트가 사용자 문장을 받아 쌓고, 데스크톱 워커가 가져가
-- Ollama로 답을 만들어 올린다(사진 작업과 같은 풀 방식). 웹은 id로 결과를 물어 간다.
-- 상태: queued(대기) → running(워커가 가져감) → done(답 있음) / failed(포기).
CREATE TABLE recommend_jobs (
    id text PRIMARY KEY,
    -- 사용자가 쓴 문장. 개인정보가 섞일 수 있어 받은 지 7일이 지나면 NULL로 지운다(끝나지 않은 작업도)
    request text CHECK (request IS NULL OR btrim(request) <> ''),
    status text NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'running', 'done', 'failed')),
    attempts smallint NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    claimed_at timestamptz,
    -- 추천 답(꽃다발 입력과 고른 이유). done일 때만
    answer jsonb,
    -- 몇 번째 답인가(고쳐 묻기), 답을 만든 모델, 걸린 시간
    answer_no smallint CHECK (answer_no > 0),
    model text CHECK (btrim(model) <> ''),
    duration_ms integer CHECK (duration_ms >= 0),
    -- 마지막 실패 이유
    error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz,
    CHECK (status <> 'running' OR claimed_at IS NOT NULL),
    CHECK ((status = 'done') = (answer IS NOT NULL))
);

-- 대기 중인 작업을 오래된 순으로 빨리 찾는다
CREATE INDEX recommend_jobs_queued ON recommend_jobs (created_at) WHERE status = 'queued';

-- 추천을 요청한 IP와 시각. IP당 최근 24시간 한도를 세는 데만 쓰고, 24시간이 지난 줄은 새 요청 때 지운다.
-- 작업(recommend_jobs)에 IP를 두지 않는다(preview_requests와 같은 이유)
CREATE TABLE recommend_requests (
    ip text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX recommend_requests_ip_created_at ON recommend_requests (ip, created_at);

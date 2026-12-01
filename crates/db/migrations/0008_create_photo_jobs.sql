-- 사진화 작업: 미리보기 하나에 하나. 데스크톱 AI 워커가 API에 접속해 대기 중인 작업을 가져가고(풀 방식),
-- 사진을 올리거나 실패를 알린다. 같은 꽃다발은 미리보기를 다시 쓰므로 사진화도 한 번만 한다.
-- 상태: queued(대기) → running(워커가 가져감) → done(사진 있음) / failed(여러 번 실패해서 포기).
-- 실패하거나 오래 끝나지 않으면 다시 queued가 되어 다른 시도를 기다린다.
CREATE TABLE photo_jobs (
    preview_id text PRIMARY KEY REFERENCES previews (id),
    status text NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'running', 'done', 'failed')),
    -- 워커가 가져간 횟수. 정해진 횟수를 넘게 실패하면 failed
    attempts smallint NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    -- 마지막으로 가져간 시각. 너무 오래 running이면 워커가 죽은 것으로 보고 되찾는다
    claimed_at timestamptz,
    -- 사진을 만든 모델·워크플로 버전 (AI 결과는 결정적이지 않아서 무엇으로 만들었는지 남긴다)
    workflow_version text CHECK (btrim(workflow_version) <> ''),
    photo_png bytea CHECK (octet_length(photo_png) > 0),
    -- 마지막 실패 이유
    error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz,
    CHECK (status <> 'running' OR claimed_at IS NOT NULL),
    -- 사진은 done일 때만, done이면 반드시
    CHECK ((status = 'done') = (photo_png IS NOT NULL)),
    CHECK (status <> 'done' OR workflow_version IS NOT NULL)
);

-- 대기 중인 작업을 오래된 순으로 빨리 찾는다
CREATE INDEX photo_jobs_queued ON photo_jobs (created_at) WHERE status = 'queued';

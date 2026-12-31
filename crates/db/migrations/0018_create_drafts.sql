-- 모양 고르는 화면의 작은 사진(Phase 46, ADR-0026). 그림 네 장(POST /api/sketches)과 같은 꽃다발을 데스크톱 AI 워커가
-- 작은 사진으로 만들고, 웹은 묶음 번호로 끝난 사진을 물어 간다. 고른 하나만 큰 사진으로 만들고, 이 표의 줄은 하루 뒤 지운다.
-- 상태: queued(대기) → running(워커가 가져감) → done(사진 있음) / failed. 없어도 그림이 보이므로 다시 시도하지 않는다.
CREATE TABLE drafts (
    -- 한 화면에 나온 그림들의 묶음 번호
    set_id text NOT NULL CHECK (set_id ~ '^[A-Za-z0-9]{10}$'),
    -- 묶음에서 몇 번째 그림인가 (0부터)
    position smallint NOT NULL CHECK (position >= 0),
    -- 정리된 꽃다발 입력(모양은 그림마다 다르다)과 배치 seed. 고른 뒤에 만드는 큰 사진과 같은 값이다
    input jsonb NOT NULL,
    seed bigint NOT NULL CHECK (seed BETWEEN 0 AND 4294967295),
    status text NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'running', 'done', 'failed')),
    photo bytea CHECK (octet_length(photo) > 0),
    -- 웹이 마지막으로 물어본 때. 한동안 묻지 않으면 화면을 떠난 것이라 남은 사진을 만들지 않는다
    seen_at timestamptz NOT NULL DEFAULT now(),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (set_id, position),
    -- 사진은 done일 때만, done이면 반드시
    CHECK ((status = 'done') = (photo IS NOT NULL))
);

-- 대기 중인 작업을 오래된 순으로 빨리 찾는다
CREATE INDEX drafts_queued ON drafts (created_at) WHERE status = 'queued';

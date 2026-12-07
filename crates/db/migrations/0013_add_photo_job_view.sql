-- 사진의 각도. 정면 사진이 끝나면 조금 위에서 왼쪽·오른쪽으로 돌린 사진을 이어서 만든다(Phase 11).
-- 기존 작업과 view를 모르는 예전 API가 넣는 작업은 모두 정면 사진이다.
-- 바로 위에서 본 모습은 예쁘지 않아 만들지 않는다
ALTER TABLE photo_jobs
    ADD COLUMN view text NOT NULL DEFAULT 'front' CHECK (view IN ('front', 'left', 'right'));

-- 미리보기 하나에 작업 하나 → 각도마다 작업 하나
ALTER TABLE photo_jobs
    DROP CONSTRAINT photo_jobs_pkey,
    ADD PRIMARY KEY (preview_id, view);

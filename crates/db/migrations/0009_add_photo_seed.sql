-- 사진을 만든 seed. AI 결과는 결정적이지 않아서, 같은 사진을 다시 만들거나 원인을 찾으려면
-- 입력 + seed + 모델·워크플로 버전이 모두 필요하다(CLAUDE.md 렌더링 원칙). 웹·워커가 다루기 쉽게 32비트
ALTER TABLE photo_jobs
    ADD COLUMN photo_seed bigint CHECK (photo_seed BETWEEN 0 AND 4294967295),
    ADD CHECK (status <> 'done' OR photo_seed IS NOT NULL);

-- 포장지를 보여 줄 순서. 첫 포장지가 빌더의 기본값이라 slug 알파벳순이면 블랙이 기본이 된다.
-- 시드가 CSV에 적힌 줄 순서(0부터)를 넣는다
ALTER TABLE wrappings ADD COLUMN position smallint NOT NULL DEFAULT 0;

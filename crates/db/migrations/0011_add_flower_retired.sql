-- 목록에서 내린 꽃. 시드는 행을 지우지 않고(upsert) 예전 미리보기가 이 꽃을 가리킬 수 있어서,
-- 지우는 대신 숨긴다. 숨긴 꽃은 카탈로그(고르기·새 미리보기 검사)에서 빠지고, 이미 만든 미리보기와 사진 작업은 그대로 쓴다
ALTER TABLE flowers ADD COLUMN retired boolean NOT NULL DEFAULT false;

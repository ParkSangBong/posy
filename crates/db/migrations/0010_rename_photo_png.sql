-- 사진은 이제 JPEG로도 저장한다(PNG보다 훨씬 작다). 형식은 파일 앞부분으로 알아내니 컬럼 이름에서 png를 뺀다.
-- 컬럼을 가리키는 CHECK 제약은 PostgreSQL이 이름을 따라 바꿔 준다
ALTER TABLE photo_jobs RENAME COLUMN photo_png TO photo;

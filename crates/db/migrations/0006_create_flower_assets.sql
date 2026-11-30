-- 꽃 재료 이미지(한 송이). render가 꽃·색마다 쓸 이미지를 고른다.
-- 이미지 파일은 git 밖(assets/)에 있고, 만든 seed·프롬프트는 목록 파일(assets/manifest.json)에만 둔다.
-- (seed는 u64라 부호 있는 bigint에 다 담기지 않고, 다시 만들 때만 필요하다)
CREATE TABLE flower_assets (
    flower_slug text NOT NULL,
    color_slug text NOT NULL,
    -- 같은 꽃·색의 몇 번째 재료인가 (같은 꽃이 반복돼 보이지 않게 번갈아 쓴다)
    variant smallint NOT NULL CHECK (variant > 0),
    -- assets 폴더 기준 경로 (예: flowers/rose/red/1.png)
    file text NOT NULL UNIQUE CHECK (btrim(file) <> ''),
    width integer NOT NULL CHECK (width > 0),
    height integer NOT NULL CHECK (height > 0),
    -- 만든 모델·설정 버전
    workflow text NOT NULL CHECK (btrim(workflow) <> ''),
    PRIMARY KEY (flower_slug, color_slug, variant),
    -- 그 꽃에 등록된 색의 재료만
    FOREIGN KEY (flower_slug, color_slug) REFERENCES flower_colors (flower_slug, color_slug)
);

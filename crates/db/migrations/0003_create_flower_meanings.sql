-- 꽃말. color_slug가 NULL이면 꽃 전체의 꽃말, 값이 있으면 그 색의 꽃말이다.
-- 한 행에 여러 뜻을 함께 적는다 (예: "사랑, 아름다움").
CREATE TABLE flower_meanings (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    flower_slug text NOT NULL REFERENCES flowers (slug),
    color_slug text,
    culture text NOT NULL CHECK (culture IN ('KR', 'WEST')),
    meaning text NOT NULL CHECK (btrim(meaning) <> ''),
    -- 이별·질투처럼 선물할 때 조심해야 하는 꽃말
    is_caution boolean NOT NULL DEFAULT false,
    -- 그 꽃에 등록된 색에만 꽃말을 붙일 수 있다.
    -- color_slug가 NULL이면 이 외래 키는 검사하지 않는다 (PostgreSQL 기본 동작)
    FOREIGN KEY (flower_slug, color_slug) REFERENCES flower_colors (flower_slug, color_slug),
    -- (꽃, 색, 문화권)마다 하나. NULLS NOT DISTINCT가 없으면 NULL끼리는 다른 값으로 봐서
    -- "꽃 전체 꽃말"이 여러 개 들어가도 막지 못한다 (PostgreSQL 15+)
    UNIQUE NULLS NOT DISTINCT (flower_slug, color_slug, culture)
);

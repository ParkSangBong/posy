-- 꽃마다 고를 수 있는 색. 같은 color_slug(예: light_pink)를 여러 꽃이 가질 수 있다.
CREATE TABLE flower_colors (
    -- 없는 꽃의 색은 넣을 수 없다
    flower_slug text NOT NULL REFERENCES flowers (slug),
    color_slug text NOT NULL CHECK (color_slug ~ '^[a-z][a-z0-9_]*$'),
    name_ko text NOT NULL CHECK (btrim(name_ko) <> ''),
    -- AI 사진화 프롬프트에 쓰는 색 이름 (예: "light pink")
    name_en text NOT NULL CHECK (btrim(name_en) <> ''),
    -- 화면의 색 견본. 같은 색이 두 가지로 저장되지 않게 대문자 형식만 허용한다
    hex text NOT NULL CHECK (hex ~ '^#[0-9A-F]{6}$'),
    PRIMARY KEY (flower_slug, color_slug),
    -- 프롬프트는 영어 이름으로 색을 구분하므로, 한 꽃 안에서 겹치면 안 된다
    UNIQUE (flower_slug, name_en)
);

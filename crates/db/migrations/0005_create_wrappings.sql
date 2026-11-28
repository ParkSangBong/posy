-- 포장지. 가격은 없고 모양과 색만 다르다 (가격 단계는 나중에).
CREATE TABLE wrappings (
    slug text PRIMARY KEY CHECK (slug ~ '^[a-z][a-z0-9_]*$'),
    name_ko text NOT NULL CHECK (btrim(name_ko) <> ''),
    -- AI 사진화 프롬프트에 쓰는 이름 (예: "brown kraft paper"). 겹치면 AI가 구분할 수 없다
    name_en text NOT NULL UNIQUE CHECK (btrim(name_en) <> ''),
    hex text NOT NULL CHECK (hex ~ '^#[0-9A-F]{6}$')
);

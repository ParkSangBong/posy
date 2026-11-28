-- 꽃 카탈로그의 기준 테이블. 색·꽃말·꽃 재료가 이 slug를 참조한다.
CREATE TABLE flowers (
    -- URL과 공유 입력 JSON에 그대로 들어가는 식별자: 영어 소문자로 시작, 소문자·숫자·밑줄만
    slug text PRIMARY KEY CHECK (slug ~ '^[a-z][a-z0-9_]*$'),
    name_ko text NOT NULL CHECK (btrim(name_ko) <> ''),
    -- AI 사진화 프롬프트에 쓰는 영어 이름 (ADR-0002)
    name_en text NOT NULL CHECK (btrim(name_en) <> ''),
    -- 레이아웃에서 배치 방식이 다르다: 주인공 꽃 / 빈틈을 채우는 꽃 / 잎
    role text NOT NULL CHECK (role IN ('main', 'filler', 'greenery')),
    -- 구입 가능한 달. 11~2월처럼 해를 넘는 시즌도 {11,12,1,2}로 표현한다
    available_months smallint[] NOT NULL CHECK (
        cardinality(available_months) > 0
        AND available_months <@ '{1,2,3,4,5,6,7,8,9,10,11,12}'::smallint[]
    ),
    -- 꽃송이 지름(mm). 레이아웃이 꽃마다 크기를 다르게 배치하는 기준
    head_size_mm smallint NOT NULL CHECK (head_size_mm > 0)
);

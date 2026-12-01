-- 미리보기: 정리된 입력 + seed + 엔진 버전으로 그린 밑그림 한 장.
-- id는 공유 링크에도 쓴다. 한 번 만든 미리보기는 바뀌지 않는다(엔진이 바뀌어도 저장된 밑그림을 보여 준다).
CREATE TABLE previews (
    -- 영문·숫자 10자 랜덤 (62^10 ≈ 8×10^17가지라 추측으로 남의 링크를 찾기 어렵다)
    id text PRIMARY KEY CHECK (id ~ '^[A-Za-z0-9]{10}$'),
    -- 꽃 줄을 (꽃, 색) 순으로 정리한 입력 (bouquet-core의 BouquetInput JSON)
    input jsonb NOT NULL,
    -- 레이아웃 seed. 웹(JS number)이 정확히 다룰 수 있게 0 ~ 2^32-1
    seed bigint NOT NULL CHECK (seed BETWEEN 0 AND 4294967295),
    -- 레이아웃·밑그림 엔진 버전. 엔진을 바꾸면 같은 입력과 seed라도 다른 밑그림이 나온다
    engine_version text NOT NULL CHECK (btrim(engine_version) <> ''),
    -- 계산한 장면 (밑그림이 왜 그렇게 나왔는지 나중에 다시 본다)
    scene jsonb NOT NULL,
    -- 밑그림 PNG (약 0.3~0.5MB). 파일 대신 DB에 두어 백업·배포를 한곳에서 (ADR-0004)
    guide_png bytea NOT NULL CHECK (octet_length(guide_png) > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    -- 같은 꽃다발은 한 행만. 다시 요청하면 이 행(과 사진)을 다시 쓴다.
    -- jsonb 비교는 키 순서를 따지지 않는다. 색인 한 칸 한도(2704바이트, 압축 후)는
    -- 긴 이름의 꽃 줄 약 400개에서 넘는다. 카탈로그는 꽃·색 59가지라 여유가 크다
    UNIQUE (input, seed, engine_version)
);

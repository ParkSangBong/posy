-- 꽃다발 크기별 송이 수 범위. 크기 선택을 숨기는 "한 송이" 모양은 내부용 SINGLE 행을 쓴다.
-- 절대 범위(hard) 밖은 고를 수 없고, 권장 범위(recommended) 밖은 경고만 한다.
CREATE TABLE bouquet_sizes (
    code text PRIMARY KEY CHECK (code IN ('SINGLE', 'S', 'M', 'L')),
    stems_hard_min smallint NOT NULL,
    stems_recommended_min smallint NOT NULL,
    stems_recommended_max smallint NOT NULL,
    stems_hard_max smallint NOT NULL,
    CHECK (
        1 <= stems_hard_min
        AND stems_hard_min <= stems_recommended_min
        AND stems_recommended_min <= stems_recommended_max
        AND stems_recommended_max <= stems_hard_max
    )
);

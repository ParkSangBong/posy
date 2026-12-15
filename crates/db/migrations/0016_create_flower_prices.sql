-- 예상 가격을 어림하는 데 쓰는 꽃 도매가. 한 단(속)의 평균 경매가와 한 단의 송이 수를 적는다.
-- 출처와 검수 여부는 다른 시드 표처럼 CSV(flower_prices.csv)에만 둔다.
CREATE TABLE flower_prices (
    flower_slug text PRIMARY KEY REFERENCES flowers (slug),
    won_per_bunch integer NOT NULL CHECK (won_per_bunch > 0),
    -- 한 송이 값은 이 수로 나눠 구한다
    stems_per_bunch smallint NOT NULL CHECK (stems_per_bunch > 0)
);

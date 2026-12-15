import { expect, test } from "vitest";
import { formatPriceRange } from "./price";

test("천 원 단위로 쉼표를 찍어 '약 최저~최고원'으로 쓴다", () => {
  expect(formatPriceRange({ min_won: 41_000, max_won: 69_000 })).toBe("약 41,000~69,000원");
});

test("한 송이(네 자리)와 가장 큰 꽃다발(여섯 자리)도 쉼표가 제자리에 찍힌다", () => {
  expect(formatPriceRange({ min_won: 4_000, max_won: 9_000 })).toBe("약 4,000~9,000원");
  expect(formatPriceRange({ min_won: 401_000, max_won: 606_000 })).toBe("약 401,000~606,000원");
});

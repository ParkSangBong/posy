import { describe, expect, test } from "vitest";
import type { CatalogView } from "@/api/types/CatalogView";
import { stemTotal } from "./selection";

// 역할만 필요한 작은 카탈로그
const catalog: CatalogView = {
  flowers: [
    { slug: "rose", name_ko: "장미", role: "main", available_months: [], colors: [], meanings: [] },
    { slug: "gypsophila", name_ko: "안개꽃", role: "filler", available_months: [], colors: [], meanings: [] },
    { slug: "eucalyptus", name_ko: "유칼립투스", role: "greenery", available_months: [], colors: [], meanings: [] },
  ],
  sizes: [],
  wrappings: [],
};

describe("stemTotal", () => {
  test("꽃이 없으면 0송이다", () => {
    expect(stemTotal([], catalog)).toBe(0);
  });

  test("주인공 꽃과 필러를 모두 더한다", () => {
    expect(
      stemTotal(
        [
          { flower: "rose", color: "red", stems: 5 },
          { flower: "rose", color: "white", stems: 2 },
          { flower: "gypsophila", color: "white", stems: 3 },
        ],
        catalog,
      ),
    ).toBe(10);
  });

  test("잎(greenery)은 세지 않는다", () => {
    expect(
      stemTotal(
        [
          { flower: "rose", color: "red", stems: 7 },
          { flower: "eucalyptus", color: "sage", stems: 5 },
        ],
        catalog,
      ),
    ).toBe(7);
  });

  test("카탈로그에 없는 꽃은 세지 않는다(서버 검사와 같은 규칙)", () => {
    expect(
      stemTotal(
        [
          { flower: "rose", color: "red", stems: 3 },
          { flower: "lotus", color: "pink", stems: 4 },
        ],
        catalog,
      ),
    ).toBe(3);
  });
});

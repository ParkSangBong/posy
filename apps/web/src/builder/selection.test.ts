import { describe, expect, test } from "vitest";
import type { CatalogView } from "@/api/types/CatalogView";
import { rangeStatus, sizeRange, stemTotal } from "./selection";
import type { SizeView } from "@/api/types/SizeView";

// 역할만 필요한 작은 카탈로그
const catalog: CatalogView = {
  flowers: [
    { slug: "rose", name_ko: "장미", role: "main", available_months: [], colors: [], meanings: [] },
    { slug: "gypsophila", name_ko: "안개꽃", role: "filler", available_months: [], colors: [], meanings: [] },
    { slug: "eucalyptus", name_ko: "유칼립투스", role: "greenery", available_months: [], colors: [], meanings: [] },
  ],
  sizes: [
    { code: "single", stems_hard_min: 1, stems_recommended_min: 1, stems_recommended_max: 1, stems_hard_max: 3 },
    { code: "s", stems_hard_min: 3, stems_recommended_min: 5, stems_recommended_max: 10, stems_hard_max: 15 },
    { code: "m", stems_hard_min: 8, stems_recommended_min: 11, stems_recommended_max: 20, stems_hard_max: 30 },
  ],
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

describe("sizeRange", () => {
  test("한 송이 모양이면 고른 크기와 상관없이 single 범위다", () => {
    expect(sizeRange("single", "m", catalog)?.code).toBe("single");
  });

  test("다른 모양이면 고른 크기의 범위다", () => {
    expect(sizeRange("round", "m", catalog)?.code).toBe("m");
    expect(sizeRange("one_side", "s", catalog)?.code).toBe("s");
  });

  test("카탈로그에 그 크기가 없으면 undefined다", () => {
    expect(sizeRange("natural", "l", catalog)).toBeUndefined();
  });
});

describe("rangeStatus", () => {
  // S: 최소 3, 권장 5~10, 최대 15
  const s = catalog.sizes[1] as SizeView;

  test.each([
    [0, "below_min"],
    [2, "below_min"],
    [3, "below_recommended"],
    [4, "below_recommended"],
    [5, "ok"],
    [10, "ok"],
    [11, "above_recommended"],
    [15, "above_recommended"],
    [16, "above_max"],
  ] as const)("%i송이 → %s", (total, expected) => {
    expect(rangeStatus(total, s)).toBe(expected);
  });
});

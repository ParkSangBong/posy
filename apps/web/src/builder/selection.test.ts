import { describe, expect, test } from "vitest";
import type { CatalogView } from "@/api/types/CatalogView";
import { fromInput, rangeStatus, setStems, sizeRange, stemTotal, toInput } from "./selection";
import type { ItemInput } from "@/api/types/ItemInput";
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

describe("setStems", () => {
  const items: ItemInput[] = [
    { flower: "rose", color: "red", stems: 3 },
    { flower: "eucalyptus", color: "sage", stems: 5 },
  ];

  test("이미 있는 꽃이면 그 자리에서 송이 수를 바꾼다", () => {
    expect(setStems(items, "rose", "red", 4)).toEqual([
      { flower: "rose", color: "red", stems: 4 },
      { flower: "eucalyptus", color: "sage", stems: 5 },
    ]);
  });

  test("새 꽃이면 맨 뒤에 더한다", () => {
    expect(setStems(items, "rose", "white", 2)).toEqual([
      ...items,
      { flower: "rose", color: "white", stems: 2 },
    ]);
  });

  test("0송이로 바꾸면 그 꽃을 뺀다", () => {
    expect(setStems(items, "rose", "red", 0)).toEqual([
      { flower: "eucalyptus", color: "sage", stems: 5 },
    ]);
  });

  test("없는 꽃을 0송이로 하면 그대로다", () => {
    expect(setStems(items, "rose", "white", 0)).toEqual(items);
  });

  test("원래 배열은 바꾸지 않는다(React 상태는 새 값으로 바꿔야 다시 그린다)", () => {
    const before = structuredClone(items);
    setStems(items, "rose", "red", 9);
    setStems(items, "rose", "white", 1);
    expect(items).toEqual(before);
  });
});

describe("toInput", () => {
  const items: ItemInput[] = [{ flower: "rose", color: "red", stems: 1 }];

  test("한 송이 모양이면 기억해 둔 크기 대신 size: null로 보낸다", () => {
    expect(toInput({ shape: "single", size: "m", wrapping: "kraft", items })).toEqual({
      shape: "single",
      size: null,
      wrapping: "kraft",
      items,
    });
  });

  test("다른 모양이면 고른 크기를 그대로 보낸다", () => {
    expect(toInput({ shape: "round", size: "s", wrapping: "pink", items })).toEqual({
      shape: "round",
      size: "s",
      wrapping: "pink",
      items,
    });
  });

  test("꽃 줄을 서버처럼 꽃, 색 순으로 놓는다. 어느 화면에서나 꽃다발 이름의 꽃 순서가 같다", () => {
    const items = [
      { flower: "rose", color: "white", stems: 5 },
      { flower: "lisianthus", color: "lavender", stems: 5 },
      { flower: "rose", color: "red", stems: 2 },
    ];
    const input = toInput({ shape: "round", size: "m", wrapping: "kraft", items });

    expect(input.items.map((i) => `${i.flower} ${i.color}`)).toEqual([
      "lisianthus lavender",
      "rose red",
      "rose white",
    ]);
    // 고른 순서로 보여 주는 꽃 목록은 건드리지 않는다
    expect(items[0].color).toBe("white");
  });
});

describe("fromInput", () => {
  const items: ItemInput[] = [{ flower: "rose", color: "red", stems: 7 }];

  test("예전 입력을 그대로 고른 값으로 되살린다", () => {
    expect(fromInput({ shape: "round", size: "m", wrapping: "pink", items }, catalog)).toEqual({
      shape: "round",
      size: "m",
      wrapping: "pink",
      items,
    });
  });

  test("한 송이 입력(size: null)이면 기억해 둘 크기를 S로 채운다", () => {
    expect(fromInput({ shape: "single", size: null, wrapping: "kraft", items }, catalog)).toEqual({
      shape: "single",
      size: "s",
      wrapping: "kraft",
      items,
    });
  });

  test("목록에서 내린 꽃(카탈로그에 없는 꽃)은 빼고 되살린다", () => {
    const old: ItemInput[] = [
      { flower: "rose", color: "red", stems: 7 },
      { flower: "ruscus", color: "deep_green", stems: 3 },
    ];
    const input = { shape: "round", size: "m", wrapping: "pink", items: old } as const;
    expect(fromInput(input, catalog).items).toEqual([{ flower: "rose", color: "red", stems: 7 }]);
  });
});

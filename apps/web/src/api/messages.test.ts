import { describe, expect, test } from "vitest";
import { errorMessage, topic, warningMessage, withAnd } from "./messages";
import type { CatalogView } from "./types/CatalogView";

// 실제 시드의 일부만 옮긴 작은 카탈로그
const catalog: CatalogView = {
  flowers: [
    {
      slug: "rose",
      name_ko: "장미",
      role: "main",
      available_months: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
      colors: [
        { slug: "red", name_ko: "빨강", hex: "#C8102E", meanings: [] },
        {
          slug: "yellow",
          name_ko: "노랑",
          hex: "#F6D13A",
          meanings: [
            { culture: "kr", meaning: "질투, 이별", caution: true },
            { culture: "west", meaning: "friendship, joy", caution: false },
          ],
        },
      ],
      meanings: [{ culture: "kr", meaning: "사랑, 아름다움", caution: false }],
    },
    {
      slug: "tulip",
      name_ko: "튤립",
      role: "main",
      available_months: [3, 4, 5],
      colors: [{ slug: "white", name_ko: "화이트", hex: "#F7F4EE", meanings: [] }],
      meanings: [],
    },
    {
      slug: "marigold",
      name_ko: "메리골드",
      role: "filler",
      available_months: [6, 7, 8, 9],
      colors: [{ slug: "orange", name_ko: "주황", hex: "#F08C1C", meanings: [] }],
      meanings: [{ culture: "west", meaning: "grief, despair", caution: true }],
    },
  ],
  sizes: [],
  wrappings: [{ slug: "kraft", name_ko: "크라프트", hex: "#C8A27A" }],
};

describe("topic(은/는 붙이기)", () => {
  test("받침이 있으면 '은'을 붙인다", () => {
    expect(topic("튤립")).toBe("튤립은");
  });

  test("받침이 없으면 '는'을 붙인다", () => {
    expect(topic("장미")).toBe("장미는");
  });

  test("한글로 끝나지 않으면 '은(는)'을 붙인다", () => {
    expect(topic("rose")).toBe("rose은(는)");
    expect(topic("")).toBe("은(는)");
  });
});

describe("withAnd(과/와 붙이기)", () => {
  test("받침이 있으면 '과', 없으면 '와'", () => {
    expect(withAnd("튤립")).toBe("튤립과");
    expect(withAnd("장미")).toBe("장미와");
  });

  test("한글로 끝나지 않으면 '과(와)'", () => {
    expect(withAnd("rose")).toBe("rose과(와)");
  });
});

describe("errorMessage", () => {
  test.each([
    [{ kind: "no_items" }, "꽃을 하나 이상 골라 주세요."],
    [
      { kind: "unknown_flower", flower: "lotus" },
      "목록에 없는 꽃이 있어요: lotus",
    ],
    [
      { kind: "unknown_color", flower: "rose", color: "blue" },
      "장미에 없는 색이 있어요: blue",
    ],
    [
      { kind: "unknown_wrapping", wrapping: "gold" },
      "목록에 없는 포장지예요: gold",
    ],
    [
      { kind: "zero_stems", flower: "rose", color: "red" },
      "빨강 장미의 송이 수를 1 이상으로 정해 주세요.",
    ],
    [
      { kind: "duplicate_item", flower: "tulip", color: "white" },
      "화이트 튤립 줄이 두 개예요. 하나로 합쳐 주세요.",
    ],
    [{ kind: "size_required" }, "크기를 골라 주세요."],
    [
      { kind: "size_not_allowed_for_single" },
      "한 송이 모양은 크기를 고르지 않아요.",
    ],
    [
      { kind: "stem_total_below_min", min: 3, got: 2 },
      "이 크기는 꽃이 3송이 이상 필요해요. 지금 2송이예요(잎 제외).",
    ],
    [
      { kind: "stem_total_above_max", max: 15, got: 16 },
      "이 크기에는 꽃을 15송이까지 넣을 수 있어요. 지금 16송이예요(잎 제외).",
    ],
    [
      { kind: "leaves_above_max", max: 50, got: 51 },
      "소재는 모두 합쳐 50줄기까지 넣을 수 있어요. 지금 51줄기예요.",
    ],
  ] as const)("%o → %s", (error, expected) => {
    expect(errorMessage(error, catalog)).toBe(expected);
  });
});

describe("warningMessage", () => {
  test.each([
    [
      { kind: "stem_total_below_recommended", min: 5, got: 4 },
      "권장 송이 수는 5송이 이상이에요. 지금 4송이라 조금 허전해 보일 수 있어요.",
    ],
    [
      { kind: "stem_total_above_recommended", max: 10, got: 12 },
      "권장 송이 수는 10송이까지예요. 지금 12송이라 빽빽해 보일 수 있어요.",
    ],
    [
      { kind: "off_season", flower: "tulip" },
      "튤립은 지금 제철이 아니라 꽃집에 따라 없거나 비쌀 수 있어요.",
    ],
    [
      { kind: "caution_meaning", flower: "rose", color: "yellow", culture: "kr" },
      "노랑 장미는 한국에서 조심할 꽃말이 있어요: ‘질투, 이별’",
    ],
    [
      { kind: "caution_meaning", flower: "marigold", color: null, culture: "west" },
      "메리골드는 서양에서 조심할 꽃말이 있어요: ‘grief, despair’",
    ],
  ] as const)("%o → %s", (warning, expected) => {
    expect(warningMessage(warning, catalog)).toBe(expected);
  });

  test("카탈로그에서 꽃말을 못 찾으면 꽃말 없이 알린다", () => {
    expect(
      warningMessage(
        { kind: "caution_meaning", flower: "tulip", color: "white", culture: "kr" },
        catalog,
      ),
    ).toBe("화이트 튤립은 한국에서 조심할 꽃말이 있어요.");
  });
});

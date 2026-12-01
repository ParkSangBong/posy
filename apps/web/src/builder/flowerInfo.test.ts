import { describe, expect, test } from "vitest";
import type { FlowerView } from "@/api/types/FlowerView";
import { cautionMeanings, inSeason, krMeaning } from "./flowerInfo";

const tulip: FlowerView = {
  slug: "tulip",
  name_ko: "튤립",
  role: "main",
  available_months: [3, 4, 5],
  colors: [
    {
      slug: "yellow",
      name_ko: "노랑",
      hex: "#F6D13A",
      meanings: [
        { culture: "kr", meaning: "헛된 사랑", caution: true },
        { culture: "west", meaning: "cheerful thoughts", caution: false },
      ],
    },
    {
      slug: "white",
      name_ko: "화이트",
      hex: "#F7F4EE",
      meanings: [{ culture: "kr", meaning: "사랑의 고백", caution: false }],
    },
    { slug: "pink", name_ko: "핑크", hex: "#F4A7B9", meanings: [] },
  ],
  meanings: [
    { culture: "kr", meaning: "사랑의 고백", caution: false },
    { culture: "west", meaning: "perfect love", caution: false },
  ],
};

const marigold: FlowerView = {
  slug: "marigold",
  name_ko: "메리골드",
  role: "filler",
  available_months: [6, 7, 8, 9],
  colors: [{ slug: "orange", name_ko: "주황", hex: "#F08C1C", meanings: [] }],
  meanings: [
    { culture: "kr", meaning: "반드시 오고야 말 행복", caution: false },
    { culture: "west", meaning: "grief, despair", caution: true },
  ],
};

describe("krMeaning", () => {
  test("색만의 한국 꽃말이 있으면 그것을 쓴다", () => {
    expect(krMeaning(tulip, "white")).toBe("사랑의 고백");
  });

  test("색만의 꽃말이 없으면 꽃 전체의 한국 꽃말을 쓴다", () => {
    expect(krMeaning(tulip, "pink")).toBe("사랑의 고백");
  });

  test("조심할 꽃말은 여기서 빼고(경고 상자로 따로 보여 준다) 꽃 전체의 꽃말을 쓴다", () => {
    expect(krMeaning(tulip, "yellow")).toBe("사랑의 고백");
  });

  test("한국 꽃말이 하나도 없으면 undefined다", () => {
    expect(krMeaning({ ...tulip, meanings: [] }, "pink")).toBeUndefined();
  });
});

describe("cautionMeanings", () => {
  test("그 색의 조심할 꽃말을 돌려준다", () => {
    expect(cautionMeanings(tulip, "yellow")).toEqual([
      { culture: "kr", meaning: "헛된 사랑", caution: true },
    ]);
  });

  test("꽃 전체의 조심할 꽃말도 함께 돌려준다", () => {
    expect(cautionMeanings(marigold, "orange")).toEqual([
      { culture: "west", meaning: "grief, despair", caution: true },
    ]);
  });

  test("조심할 꽃말이 없으면 빈 배열이다", () => {
    expect(cautionMeanings(tulip, "white")).toEqual([]);
  });
});

describe("inSeason", () => {
  test("구할 수 있는 달이면 true", () => {
    expect(inSeason(tulip, 3)).toBe(true);
    expect(inSeason(tulip, 5)).toBe(true);
  });

  test("아니면 false", () => {
    expect(inSeason(tulip, 2)).toBe(false);
    expect(inSeason(tulip, 12)).toBe(false);
  });
});

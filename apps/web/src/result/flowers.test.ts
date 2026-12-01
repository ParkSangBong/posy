import { describe, expect, test } from "vitest";
import type { BouquetInput } from "@/api/types/BouquetInput";
import type { CatalogView } from "@/api/types/CatalogView";
import { cautionWarnings, chosenFlowers } from "./flowers";

const catalog: CatalogView = {
  flowers: [
    {
      slug: "eucalyptus",
      name_ko: "유칼립투스",
      role: "greenery",
      available_months: [],
      colors: [{ slug: "sage_green", name_ko: "세이지 그린", hex: "#9DB4A0", meanings: [] }],
      meanings: [{ culture: "kr", meaning: "추억", caution: false }],
    },
    {
      slug: "marigold",
      name_ko: "메리골드",
      role: "filler",
      available_months: [],
      colors: [{ slug: "orange", name_ko: "주황", hex: "#F08C1C", meanings: [] }],
      meanings: [
        { culture: "kr", meaning: "반드시 오고야 말 행복", caution: false },
        { culture: "west", meaning: "grief, despair", caution: true },
      ],
    },
    {
      slug: "tulip",
      name_ko: "튤립",
      role: "main",
      available_months: [],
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
        { slug: "white", name_ko: "화이트", hex: "#F7F4EE", meanings: [] },
      ],
      meanings: [
        { culture: "kr", meaning: "사랑의 고백", caution: false },
        { culture: "west", meaning: "perfect love", caution: false },
      ],
    },
  ],
  sizes: [],
  wrappings: [],
};

// 서버가 정리한 입력은 (꽃, 색) slug 순이다
const input: BouquetInput = {
  shape: "round",
  size: "s",
  wrapping: "kraft",
  items: [
    { flower: "eucalyptus", color: "sage_green", stems: 5 },
    { flower: "marigold", color: "orange", stems: 2 },
    { flower: "tulip", color: "white", stems: 2 },
    { flower: "tulip", color: "yellow", stems: 3 },
  ],
};

describe("chosenFlowers", () => {
  test("주인공 꽃 → 필러 → 잎 순으로, 같은 역할 안에서는 원래 순서", () => {
    expect(chosenFlowers(input, catalog).map((r) => r.label)).toEqual([
      "튤립 · 화이트",
      "튤립 · 노랑",
      "메리골드 · 주황",
      "유칼립투스 · 세이지 그린",
    ]);
  });

  test("송이 수는 꽃이면 'N송이', 잎이면 '잎 N줄기'", () => {
    expect(chosenFlowers(input, catalog).map((r) => r.count)).toEqual([
      "2송이",
      "3송이",
      "2송이",
      "잎 5줄기",
    ]);
  });

  test("꽃말은 문화권마다 하나씩, 색만의 꽃말이 있으면 그것을 쓴다", () => {
    const [white, yellow] = chosenFlowers(input, catalog);
    expect(white.meanings).toEqual([
      { culture: "kr", meaning: "사랑의 고백", caution: false },
      { culture: "west", meaning: "perfect love", caution: false },
    ]);
    expect(yellow.meanings).toEqual([
      { culture: "kr", meaning: "헛된 사랑", caution: true },
      { culture: "west", meaning: "cheerful thoughts", caution: false },
    ]);
  });

  test("색 hex를 함께 준다", () => {
    expect(chosenFlowers(input, catalog)[1].hex).toBe("#F6D13A");
  });
});

describe("cautionWarnings", () => {
  test("색의 조심할 꽃말은 color를, 꽃 전체의 것은 color: null을 담는다", () => {
    expect(cautionWarnings(input, catalog)).toEqual([
      { kind: "caution_meaning", flower: "tulip", color: "yellow", culture: "kr" },
      { kind: "caution_meaning", flower: "marigold", color: null, culture: "west" },
    ]);
  });

  test("조심할 꽃말이 없으면 빈 배열", () => {
    expect(
      cautionWarnings({ ...input, items: [{ flower: "tulip", color: "white", stems: 3 }] }, catalog),
    ).toEqual([]);
  });
});

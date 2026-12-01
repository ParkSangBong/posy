import { describe, expect, test } from "vitest";
import type { BouquetInput } from "@/api/types/BouquetInput";
import type { CatalogView } from "@/api/types/CatalogView";
import { bouquetSubtitle, bouquetTitle } from "./title";

const flower = (slug: string, name_ko: string, role: "main" | "filler" | "greenery") => ({
  slug,
  name_ko,
  role,
  available_months: [],
  colors: [],
  meanings: [],
});

const catalog: CatalogView = {
  flowers: [
    flower("tulip", "튤립", "main"),
    flower("rose", "장미", "main"),
    flower("peony", "작약", "main"),
    flower("gypsophila", "안개꽃", "filler"),
    flower("eucalyptus", "유칼립투스", "greenery"),
  ],
  sizes: [],
  wrappings: [{ slug: "kraft", name_ko: "크라프트", hex: "#C8A27A" }],
};

const input = (items: [string, string, number][], over: Partial<BouquetInput> = {}): BouquetInput => ({
  shape: "natural",
  size: "s",
  wrapping: "kraft",
  items: items.map(([flower, color, stems]) => ({ flower, color, stems })),
  ...over,
});

describe("bouquetTitle", () => {
  test("꽃이 한 종류면 '장미 7송이'", () => {
    expect(bouquetTitle(input([["rose", "red", 7]]), catalog)).toBe("장미 7송이");
  });

  test("같은 꽃의 여러 색은 한 종류로 센다", () => {
    expect(
      bouquetTitle(input([["rose", "red", 4], ["rose", "white", 3]]), catalog),
    ).toBe("장미 7송이");
  });

  test("두 종류면 송이 수가 많은 꽃부터 '과/와'로 잇는다", () => {
    expect(
      bouquetTitle(input([["rose", "cream", 2], ["tulip", "yellow", 3], ["tulip", "white", 2]]), catalog),
    ).toBe("튤립과 장미 7송이");
    expect(
      bouquetTitle(input([["rose", "red", 5], ["tulip", "yellow", 2]]), catalog),
    ).toBe("장미와 튤립 7송이");
  });

  test("세 종류 이상이면 두 개만 쓰고 '외 N종'", () => {
    expect(
      bouquetTitle(
        input([["rose", "red", 5], ["tulip", "yellow", 3], ["peony", "pink", 2], ["gypsophila", "white", 2]]),
        catalog,
      ),
    ).toBe("장미, 튤립 외 2종 12송이");
  });

  test("잎은 제목과 송이 수에서 뺀다", () => {
    expect(
      bouquetTitle(input([["rose", "red", 7], ["eucalyptus", "sage_green", 5]]), catalog),
    ).toBe("장미 7송이");
  });

  test("주인공 꽃을 필러보다 먼저 쓴다(필러가 더 많아도)", () => {
    expect(
      bouquetTitle(input([["gypsophila", "white", 5], ["rose", "red", 2]]), catalog),
    ).toBe("장미와 안개꽃 7송이");
  });

  test("송이 수가 같으면 고른 순서를 따른다", () => {
    expect(
      bouquetTitle(input([["tulip", "white", 3], ["rose", "red", 3]]), catalog),
    ).toBe("튤립과 장미 6송이");
  });
});

describe("bouquetSubtitle", () => {
  test("모양 · 크기 · 포장지", () => {
    expect(bouquetSubtitle(input([]), catalog)).toBe("내추럴 · S · 크라프트 포장");
  });

  test("한 송이 모양은 크기를 쓰지 않는다", () => {
    expect(bouquetSubtitle(input([], { shape: "single", size: null }), catalog)).toBe(
      "한 송이 · 크라프트 포장",
    );
  });
});

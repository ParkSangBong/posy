import { describe, expect, test } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { CatalogView } from "@/api/types/CatalogView";
import { Builder } from "./Builder";

const catalog: CatalogView = {
  flowers: [],
  sizes: [
    { code: "single", stems_hard_min: 1, stems_recommended_min: 1, stems_recommended_max: 1, stems_hard_max: 3 },
    { code: "s", stems_hard_min: 3, stems_recommended_min: 5, stems_recommended_max: 10, stems_hard_max: 15 },
    { code: "m", stems_hard_min: 8, stems_recommended_min: 11, stems_recommended_max: 20, stems_hard_max: 30 },
    { code: "l", stems_hard_min: 15, stems_recommended_min: 21, stems_recommended_max: 35, stems_hard_max: 50 },
  ],
  wrappings: [
    { slug: "kraft", name_ko: "크라프트", hex: "#C8A27A" },
    { slug: "pink", name_ko: "파스텔 핑크", hex: "#F2C9D2" },
  ],
};

// aria-pressed="true"인 버튼 = 지금 고른 것
function pressed(group: string) {
  return within(screen.getByRole("group", { name: group }))
    .getAllByRole("button")
    .filter((b) => b.getAttribute("aria-pressed") === "true")
    .map((b) => b.textContent);
}

function choose(group: string, name: string) {
  fireEvent.click(
    within(screen.getByRole("group", { name: group })).getByRole("button", { name }),
  );
}

describe("Builder: 모양·크기·포장지", () => {
  test("처음에는 라운드, S, 첫 포장지가 골라져 있다", () => {
    render(<Builder catalog={catalog} />);

    expect(pressed("모양")).toEqual(["라운드"]);
    expect(pressed("크기")).toEqual(["S"]);
    expect(pressed("포장지")).toEqual(["크라프트"]);
    expect(screen.getByText("S · 권장 5~10송이, 최대 15")).toBeDefined();
  });

  test("모양 네 가지를 고를 수 있다", () => {
    render(<Builder catalog={catalog} />);

    for (const shape of ["원사이드", "내추럴", "한 송이", "라운드"]) {
      choose("모양", shape);
      expect(pressed("모양")).toEqual([shape]);
    }
  });

  test("크기를 바꾸면 그 크기의 송이 수 범위를 보여 준다", () => {
    render(<Builder catalog={catalog} />);

    choose("크기", "M");
    expect(pressed("크기")).toEqual(["M"]);
    expect(screen.getByText("M · 권장 11~20송이, 최대 30")).toBeDefined();
  });

  test("한 송이 모양이면 크기를 숨기고, 다른 모양으로 돌아오면 고른 크기가 그대로다", () => {
    render(<Builder catalog={catalog} />);
    choose("크기", "L");

    choose("모양", "한 송이");
    expect(screen.queryByRole("group", { name: "크기" })).toBeNull();

    choose("모양", "내추럴");
    expect(pressed("크기")).toEqual(["L"]);
  });

  test("포장지를 고를 수 있다", () => {
    render(<Builder catalog={catalog} />);

    choose("포장지", "파스텔 핑크");
    expect(pressed("포장지")).toEqual(["파스텔 핑크"]);
  });
});

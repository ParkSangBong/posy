import { afterEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { CatalogView } from "@/api/types/CatalogView";
import { Builder } from "./Builder";

const catalog: CatalogView = {
  flowers: [
    {
      slug: "tulip",
      name_ko: "튤립",
      role: "main",
      available_months: [3, 4, 5],
      colors: [
        {
          slug: "yellow",
          name_ko: "노랑",
          hex: "#F6D13A",
          meanings: [{ culture: "kr", meaning: "헛된 사랑", caution: true }],
        },
        { slug: "white", name_ko: "화이트", hex: "#F7F4EE", meanings: [] },
      ],
      meanings: [{ culture: "kr", meaning: "사랑의 고백", caution: false }],
    },
    {
      slug: "rose",
      name_ko: "장미",
      role: "main",
      available_months: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
      colors: [{ slug: "red", name_ko: "빨강", hex: "#C8102E", meanings: [] }],
      meanings: [{ culture: "kr", meaning: "사랑, 아름다움", caution: false }],
    },
    {
      slug: "gypsophila",
      name_ko: "안개꽃",
      role: "filler",
      available_months: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
      colors: [{ slug: "white", name_ko: "화이트", hex: "#FFFFFF", meanings: [] }],
      meanings: [],
    },
    {
      slug: "eucalyptus",
      name_ko: "유칼립투스",
      role: "greenery",
      available_months: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
      colors: [{ slug: "sage_green", name_ko: "세이지 그린", hex: "#9DB4A0", meanings: [] }],
      meanings: [{ culture: "kr", meaning: "추억", caution: false }],
    },
  ],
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

describe("Builder: 꽃 목록", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  function addFlower(button: string, chip: string) {
    fireEvent.click(screen.getByRole("button", { name: button }));
    fireEvent.click(screen.getByRole("button", { name: chip }));
  }

  const stems = (name: string) => screen.getByLabelText(`${name} 송이 수`).textContent;

  test("처음에는 꽃이 없고, 역할마다 더하기 버튼이 있다", () => {
    render(<Builder catalog={catalog} />);

    for (const name of ["+ 주인공 꽃 더하기", "+ 필러 더하기", "+ 잎 더하기"]) {
      expect(screen.getByRole("button", { name })).toBeDefined();
    }
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("더하기를 누르면 그 역할의 꽃만 고르는 창이 열린다", () => {
    render(<Builder catalog={catalog} />);
    fireEvent.click(screen.getByRole("button", { name: "+ 주인공 꽃 더하기" }));

    const dialog = screen.getByRole("dialog", { name: "주인공 꽃 고르기" });
    expect(within(dialog).getByText("튤립")).toBeDefined();
    expect(within(dialog).getByText("장미")).toBeDefined();
    expect(within(dialog).queryByText("안개꽃")).toBeNull();
  });

  test("고르기 창에서 제철이 아닌 꽃을 알려 준다", () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date(2026, 11, 1)); // 12월
    render(<Builder catalog={catalog} />);
    fireEvent.click(screen.getByRole("button", { name: "+ 주인공 꽃 더하기" }));

    const dialog = screen.getByRole("dialog", { name: "주인공 꽃 고르기" });
    expect(within(dialog).getAllByText("제철 아님")).toHaveLength(1); // 튤립(3~5월)만
  });

  test("색을 누르면 한 송이로 더해지고 창이 닫힌다", () => {
    render(<Builder catalog={catalog} />);
    addFlower("+ 주인공 꽃 더하기", "튤립 화이트 더하기");

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(stems("튤립 화이트")).toBe("1");
    expect(screen.getByText("화이트 · 사랑의 고백")).toBeDefined();
  });

  test("이미 있는 꽃을 다시 고르면 한 송이 늘린다", () => {
    render(<Builder catalog={catalog} />);
    addFlower("+ 주인공 꽃 더하기", "장미 빨강 더하기");
    addFlower("+ 주인공 꽃 더하기", "장미 빨강 더하기");

    expect(stems("장미 빨강")).toBe("2");
  });

  test("± 버튼으로 송이 수를 바꾸고, 0이 되면 목록에서 빠진다", () => {
    render(<Builder catalog={catalog} />);
    addFlower("+ 주인공 꽃 더하기", "장미 빨강 더하기");

    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 한 송이 더하기" }));
    expect(stems("장미 빨강")).toBe("2");

    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 한 송이 빼기" }));
    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 한 송이 빼기" }));
    expect(screen.queryByLabelText("장미 빨강 송이 수")).toBeNull();
  });

  test("잎은 줄기로 센다", () => {
    render(<Builder catalog={catalog} />);
    addFlower("+ 잎 더하기", "유칼립투스 세이지 그린 더하기");

    expect(
      screen.getByRole("button", { name: "유칼립투스 세이지 그린 한 줄기 더하기" }),
    ).toBeDefined();
  });

  test("조심할 꽃말이 있는 꽃은 경고를 함께 보여 준다", () => {
    render(<Builder catalog={catalog} />);
    addFlower("+ 주인공 꽃 더하기", "튤립 노랑 더하기");

    expect(screen.getByText("노랑 · 사랑의 고백")).toBeDefined();
    expect(
      screen.getByText("한국 꽃말에 ‘헛된 사랑’도 있어서 선물할 때 조심하는 경우가 있어요."),
    ).toBeDefined();
  });

  test("닫기 버튼으로 고르지 않고 창을 닫는다", () => {
    render(<Builder catalog={catalog} />);
    fireEvent.click(screen.getByRole("button", { name: "+ 필러 더하기" }));
    fireEvent.click(screen.getByRole("button", { name: "닫기" }));

    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

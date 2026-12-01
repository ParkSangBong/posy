import { afterEach, describe, expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PhotoView } from "@/api/types/PhotoView";
import type { PreviewView } from "@/api/types/PreviewView";
import { ResultView } from "./ResultView";

const catalog: CatalogView = {
  flowers: [
    {
      slug: "rose",
      name_ko: "장미",
      role: "main",
      available_months: [],
      colors: [{ slug: "red", name_ko: "빨강", hex: "#C8102E", meanings: [] }],
      meanings: [],
    },
  ],
  sizes: [],
  wrappings: [{ slug: "kraft", name_ko: "크라프트", hex: "#C8A27A" }],
};

const preview = (photo: PhotoView): PreviewView => ({
  id: "abc",
  seed: 7,
  input: { shape: "round", size: "s", wrapping: "kraft", items: [{ flower: "rose", color: "red", stems: 4 }] },
  created_at: "2026-12-01T00:00:00Z",
  guide_url: "/api/previews/abc/guide.png",
  photo,
});

const done: PhotoView = { status: "done", url: "/api/previews/abc/photo.png" };
const image = () => screen.getByRole("img", { name: /장미 4송이 꽃다발/ });

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("ResultView: 사진과 밑그림", () => {
  test("사진이 있으면 사진을 먼저 보여 주고, 실제와 다를 수 있다고 알린다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    expect(image().getAttribute("src")).toBe("/api/previews/abc/photo.png");
    expect(image().getAttribute("alt")).toBe("장미 4송이 꽃다발 AI 사진");
    expect(screen.getByText("AI 사진")).toBeDefined();
    expect(
      screen.getByText("AI 사진은 실제 꽃다발과 다를 수 있어요. 꽃 종류와 송이 수는 아래 목록이 기준이에요."),
    ).toBeDefined();
  });

  test("사진·밑그림을 바꿔 볼 수 있다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "밑그림" }));
    expect(image().getAttribute("src")).toBe("/api/previews/abc/guide.png");
    expect(screen.getByRole("button", { name: "밑그림" }).getAttribute("aria-pressed")).toBe("true");

    fireEvent.click(screen.getByRole("button", { name: "사진" }));
    expect(image().getAttribute("src")).toBe("/api/previews/abc/photo.png");
  });

  test("사진화 중이면 밑그림과 진행 안내를 보여 주고, 끝나면 사진으로 바꾼다", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("fetch", vi.fn(async () => Response.json({ photo: done }, { status: 200 })));
    render(<ResultView preview={preview({ status: "running", url: null })} catalog={catalog} />);

    expect(image().getAttribute("src")).toBe("/api/previews/abc/guide.png");
    expect(screen.getByRole("status").textContent).toContain("사진으로 바꾸는 중이에요");
    expect(screen.queryByRole("button", { name: "밑그림" })).toBeNull();

    await act(() => vi.advanceTimersByTimeAsync(3000));

    expect(image().getAttribute("src")).toBe("/api/previews/abc/photo.png");
    expect(screen.queryByRole("status")).toBeNull();
  });

  test("사진화가 실패했으면 밑그림만 보여 주고 알린다", () => {
    render(<ResultView preview={preview({ status: "failed", url: null })} catalog={catalog} />);

    expect(image().getAttribute("src")).toBe("/api/previews/abc/guide.png");
    expect(screen.getByText("사진을 만들지 못했어요. 밑그림으로 꽃 구성을 확인해 주세요.")).toBeDefined();
  });
});

describe("ResultView: 고른 꽃과 꽃말", () => {
  const withTulip: CatalogView = {
    ...catalog,
    flowers: [
      ...catalog.flowers,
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
        ],
        meanings: [],
      },
    ],
  };
  const mixed: PreviewView = {
    ...preview(done),
    input: {
      shape: "round",
      size: "s",
      wrapping: "kraft",
      items: [
        { flower: "rose", color: "red", stems: 4 },
        { flower: "tulip", color: "yellow", stems: 3 },
      ],
    },
  };

  test("고른 꽃마다 색·송이 수·꽃말을 보여 주고 조심할 꽃말을 표시한다", () => {
    render(<ResultView preview={mixed} catalog={withTulip} />);

    const list = screen.getByRole("list", { name: "고른 꽃" });
    const rows = within(list).getAllByRole("listitem");
    expect(rows.map((r) => r.textContent)).toEqual([
      "장미 · 빨강4송이",
      "튤립 · 노랑3송이한국 헛된 사랑 (주의) · 서양 cheerful thoughts",
    ]);
  });

  test("조심할 꽃말은 경고 상자에 문장으로 알린다", () => {
    render(<ResultView preview={mixed} catalog={withTulip} />);

    expect(screen.getByText("노랑 튤립은 한국에서 조심할 꽃말이 있어요: ‘헛된 사랑’")).toBeDefined();
  });

  test("조심할 꽃말이 없으면 경고 상자가 없다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    expect(screen.queryByText(/조심할 꽃말/)).toBeNull();
  });
});

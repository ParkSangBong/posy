import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { BouquetInput } from "@/api/types/BouquetInput";
import type { CatalogView } from "@/api/types/CatalogView";
import { Builder } from "./Builder";

// 화면 이동은 Next.js 라우터 대신 기록만 하는 가짜로 바꾼다.
// vi.hoisted: vi.mock은 파일 맨 위로 끌어올려지므로, 거기서 쓸 값도 함께 끌어올린다
const { push } = vi.hoisted(() => ({ push: vi.fn() }));
vi.mock("next/navigation", () => ({ useRouter: () => ({ push }) }));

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

    for (const name of ["+ 주인공 꽃 더하기", "+ 필러 더하기", "+ 소재 더하기"]) {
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

  test("소재는 줄기로 센다", () => {
    render(<Builder catalog={catalog} />);
    addFlower("+ 소재 더하기", "유칼립투스 세이지 그린 더하기");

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

describe("Builder: 아래 바와 미리보기 만들기", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    push.mockClear();
  });

  // 장미 빨강을 n송이로 만든다
  function roses(n: number) {
    fireEvent.click(screen.getByRole("button", { name: "+ 주인공 꽃 더하기" }));
    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 더하기" }));
    for (let i = 1; i < n; i++) {
      fireEvent.click(screen.getByRole("button", { name: "장미 빨강 한 송이 더하기" }));
    }
  }

  const bar = () => screen.getByRole("region", { name: "송이 수와 미리보기 만들기" });
  const makeButton = () => within(bar()).getByRole("button", { name: /미리보기 만들기|만드는 중/ });

  test("꽃이 없으면 0송이이고 버튼이 막혀 있다", () => {
    render(<Builder catalog={catalog} />);

    expect(within(bar()).getByText("0송이")).toBeDefined();
    expect(within(bar()).getByText("권장 5~10")).toBeDefined();
    expect(makeButton().hasAttribute("disabled")).toBe(true);
  });

  test.each([
    [2, "S 크기는 3송이 이상이어야 해요", true],
    [3, "조금 허전해 보일 수 있어요", false],
    [5, null, false],
    [11, "조금 빽빽해 보일 수 있어요", false],
    [16, "S 크기는 15송이까지예요", true],
  ] as const)("%i송이 → 안내 %s, 막힘 %s", (n, hint, disabled) => {
    render(<Builder catalog={catalog} />);
    roses(n);

    expect(within(bar()).getByText(`${n}송이`)).toBeDefined();
    if (hint) expect(within(bar()).getByText(hint)).toBeDefined();
    expect(makeButton().hasAttribute("disabled")).toBe(disabled);
  });

  test("소재는 송이 수에 세지 않는다", () => {
    render(<Builder catalog={catalog} />);
    fireEvent.click(screen.getByRole("button", { name: "+ 소재 더하기" }));
    fireEvent.click(screen.getByRole("button", { name: "유칼립투스 세이지 그린 더하기" }));

    expect(within(bar()).getByText("0송이")).toBeDefined();
  });

  test("한 송이 모양이면 한 송이 범위(권장 1)를 쓴다", () => {
    render(<Builder catalog={catalog} />);
    choose("모양", "한 송이");
    roses(1);

    expect(within(bar()).getByText("권장 1")).toBeDefined();
    expect(makeButton().hasAttribute("disabled")).toBe(false);
  });

  test("만들면 고른 값을 보내고 결과 화면으로 간다", async () => {
    const fetchMock = vi.fn(async () =>
      Response.json(
        { id: "abc123XYZ0", seed: 7, reused: false, warnings: [], guide_url: "/x" },
        { status: 201 },
      ),
    );
    vi.stubGlobal("fetch", fetchMock);
    render(<Builder catalog={catalog} />);
    choose("모양", "한 송이");
    roses(1);

    fireEvent.click(makeButton());

    await vi.waitFor(() => expect(push).toHaveBeenCalledWith("/p/abc123XYZ0"));
    expect(fetchMock).toHaveBeenCalledWith("/api/previews", expect.objectContaining({
      body: JSON.stringify({
        input: {
          shape: "single",
          size: null,
          wrapping: "kraft",
          items: [{ flower: "rose", color: "red", stems: 1 }],
        },
      }),
    }));
  });

  test("보내는 동안에는 버튼이 막히고 '만드는 중'으로 바뀐다", async () => {
    // 응답을 끝내지 않는 fetch
    vi.stubGlobal("fetch", vi.fn(() => new Promise(() => {})));
    render(<Builder catalog={catalog} />);
    roses(5);

    fireEvent.click(makeButton());

    await vi.waitFor(() => expect(makeButton().textContent).toBe("만드는 중…"));
    expect(makeButton().hasAttribute("disabled")).toBe(true);
  });

  test("422면 에러를 한국어 문장으로 보여 주고 머문다", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () =>
        Response.json(
          { errors: [{ kind: "duplicate_item", flower: "rose", color: "red" }], warnings: [] },
          { status: 422 },
        ),
      ),
    );
    render(<Builder catalog={catalog} />);
    roses(5);

    fireEvent.click(makeButton());

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("빨강 장미 줄이 두 개예요. 하나로 합쳐 주세요.");
    expect(push).not.toHaveBeenCalled();
    expect(makeButton().hasAttribute("disabled")).toBe(false);
  });

  test("하루 한도에 걸리면 내일 다시 와 달라고 안내한다", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Response.json({ error: "daily_limit" }, { status: 429 })),
    );
    render(<Builder catalog={catalog} />);
    roses(5);

    fireEvent.click(makeButton());

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(
      "오늘 만들 수 있는 꽃다발이 다 찼어요. 내일 다시 와 주세요.",
    );
    expect(makeButton().hasAttribute("disabled")).toBe(false);
  });

  test("IP당 한도에 걸리면 이 연결에서는 내일 다시 와 달라고 안내한다", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Response.json({ error: "ip_limit" }, { status: 429 })),
    );
    render(<Builder catalog={catalog} />);
    roses(5);

    fireEvent.click(makeButton());

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(
      "이 인터넷 연결에서 오늘 만들 수 있는 꽃다발이 다 찼어요. 내일 다시 와 주세요.",
    );
    expect(makeButton().hasAttribute("disabled")).toBe(false);
  });

  test("서버에 닿지 않으면 다시 시도해 달라고 안내한다", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => {
        throw new TypeError("fetch failed");
      }),
    );
    render(<Builder catalog={catalog} />);
    roses(5);

    fireEvent.click(makeButton());

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("미리보기를 만들지 못했어요. 잠시 뒤 다시 시도해 주세요.");
  });
});

describe("Builder: 예상 가격", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  // 장미 빨강을 n송이로 만든다 (S 크기: 최소 3, 최대 15)
  function roses(n: number) {
    fireEvent.click(screen.getByRole("button", { name: "+ 주인공 꽃 더하기" }));
    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 더하기" }));
    for (let i = 1; i < n; i++) {
      fireEvent.click(screen.getByRole("button", { name: "장미 빨강 한 송이 더하기" }));
    }
  }
  const bar = () => screen.getByRole("region", { name: "송이 수와 미리보기 만들기" });
  const price = (min_won: number, max_won: number) =>
    Response.json({ price: { min_won, max_won } });
  // ms만큼 시간을 흘려 보내고, 그 뒤 fetch 응답까지 화면에 반영되게 한다
  const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

  test("꽃을 고르면 0.3초 뒤 예상 가격을 아래 바에 보여 준다", async () => {
    const fetchMock = vi.fn(async () => price(34000, 55000));
    vi.stubGlobal("fetch", fetchMock);
    render(<Builder catalog={catalog} />);
    roses(5);

    await wait(299);
    expect(fetchMock).not.toHaveBeenCalled();
    await wait(1);
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/price",
      expect.objectContaining({
        body: JSON.stringify({
          input: {
            shape: "round",
            size: "s",
            wrapping: "kraft",
            items: [{ flower: "rose", color: "red", stems: 5 }],
          },
        }),
      }),
    );
    expect(within(bar()).getByText("예상 약 34,000~55,000원")).toBeDefined();
  });

  test("0.3초 안에 또 바꾸면 마지막 값으로 한 번만 묻는다", async () => {
    const fetchMock = vi.fn<typeof fetch>(async () => price(30000, 50000));
    vi.stubGlobal("fetch", fetchMock);
    render(<Builder catalog={catalog} />);
    roses(3);
    await wait(200);
    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 한 송이 더하기" }));
    await wait(300);

    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(String(fetchMock.mock.calls[0][1]?.body)).toContain('"stems":4');
  });

  test("늦게 온 예전 응답은 새 가격을 덮지 않는다", async () => {
    let answerFirst!: (response: Response) => void;
    const fetchMock = vi
      .fn()
      .mockImplementationOnce(
        () =>
          new Promise<Response>((resolve) => {
            answerFirst = resolve;
          }),
      )
      .mockImplementationOnce(async () => price(40000, 60000));
    vi.stubGlobal("fetch", fetchMock);
    render(<Builder catalog={catalog} />);
    roses(5);
    await wait(300); // 첫 요청(5송이)은 아직 답이 없다
    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 한 송이 더하기" }));
    await wait(300); // 둘째 요청(6송이)이 먼저 답한다
    await act(async () => answerFirst(price(34000, 55000)));

    expect(within(bar()).getByText("예상 약 40,000~60,000원")).toBeDefined();
    expect(within(bar()).queryByText("예상 약 34,000~55,000원")).toBeNull();
  });

  test("가격이 null이면 숨긴다", async () => {
    vi.stubGlobal("fetch", vi.fn(async () => Response.json({ price: null })));
    render(<Builder catalog={catalog} />);
    roses(5);
    await wait(300);

    expect(within(bar()).queryByText(/^예상/)).toBeNull();
  });

  test("만들 수 없는 송이 수면 묻지 않고, 보이던 가격도 숨긴다", async () => {
    const fetchMock = vi.fn(async () => price(34000, 55000));
    vi.stubGlobal("fetch", fetchMock);
    render(<Builder catalog={catalog} />);
    roses(3);
    await wait(300);
    expect(within(bar()).getByText("예상 약 34,000~55,000원")).toBeDefined();

    // 3 → 2송이: S 최소(3) 미만
    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 한 송이 빼기" }));
    await wait(300);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(within(bar()).queryByText(/^예상/)).toBeNull();
  });
});

describe("Builder: AI 사전 안내", () => {
  test("만들기 전에 사진은 AI가 만들고 실제와 다를 수 있다고 알린다", () => {
    render(<Builder catalog={catalog} />);

    expect(
      screen.getByText("사진은 AI가 만들어요. 실제 꽃다발과 다를 수 있어요."),
    ).toBeDefined();
  });
});

describe("Builder: 한 문장 추천", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });
  const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

  // 추천은 바로 done, 가격은 늘 같은 값으로 답하는 가짜 API
  function stubApi(input: BouquetInput) {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string) => {
        if (url === "/api/recommend") return Response.json({ id: "Rc3dE6gH9k" }, { status: 201 });
        if (url.startsWith("/api/recommend/"))
          return Response.json({
            id: "Rc3dE6gH9k",
            status: "done",
            recommendation: { input, reason: "따뜻한 튤립으로 골랐어요", price: null },
          });
        return Response.json({ price: { min_won: 30000, max_won: 50000 } });
      }),
    );
  }
  async function recommend() {
    fireEvent.change(screen.getByRole("textbox", { name: "한 문장으로 추천받기" }), {
      target: { value: "엄마 생신" },
    });
    fireEvent.click(screen.getByRole("button", { name: "추천받기" }));
    await wait(0);
    await wait(2000);
  }
  const tulips: BouquetInput = {
    shape: "natural",
    size: "m",
    wrapping: "pink",
    items: [{ flower: "tulip", color: "white", stems: 9 }],
  };

  test("추천 칸이 모양보다 먼저 나온다", () => {
    render(<Builder catalog={catalog} />);
    const box = screen.getByRole("textbox", { name: "한 문장으로 추천받기" });
    const shapes = screen.getByRole("group", { name: "모양" });
    // compareDocumentPosition: 뒤에 오면 FOLLOWING 비트가 켜진다
    expect(box.compareDocumentPosition(shapes) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  test("추천이 오면 모양·크기·꽃·포장지를 그 꽃다발로 채우고 고른 이유를 보여 준다", async () => {
    stubApi(tulips);
    render(<Builder catalog={catalog} />);
    await recommend();

    expect(pressed("모양")).toEqual(["내추럴"]);
    expect(pressed("크기")).toEqual([expect.stringContaining("M")]);
    expect(screen.getByLabelText("튤립 화이트 송이 수").textContent).toBe("9");
    expect(pressed("포장지")).toEqual([expect.stringContaining("파스텔 핑크")]);
    expect(screen.getByText("추천: 따뜻한 튤립으로 골랐어요")).toBeDefined();
  });

  test("되돌리기를 누르면 추천받기 전 고른 값으로 돌아가고 이유를 숨긴다", async () => {
    stubApi(tulips);
    render(<Builder catalog={catalog} />);
    fireEvent.click(screen.getByRole("button", { name: "+ 주인공 꽃 더하기" }));
    fireEvent.click(screen.getByRole("button", { name: "장미 빨강 더하기" }));
    await recommend();

    fireEvent.click(screen.getByRole("button", { name: "추천 전으로 되돌리기" }));
    expect(pressed("모양")).toEqual(["라운드"]);
    expect(screen.getByLabelText("장미 빨강 송이 수").textContent).toBe("1");
    expect(screen.queryByLabelText("튤립 화이트 송이 수")).toBeNull();
    expect(screen.queryByText(/추천: /)).toBeNull();
    expect(screen.queryByRole("button", { name: "추천 전으로 되돌리기" })).toBeNull();
  });

  test("목록에서 내린 꽃은 빼고 채운다", async () => {
    stubApi({ ...tulips, items: [...tulips.items, { flower: "peony", color: "pink", stems: 3 }] });
    render(<Builder catalog={catalog} />);
    await recommend();

    expect(screen.getByLabelText("튤립 화이트 송이 수").textContent).toBe("9");
    expect(screen.queryByLabelText(/작약/)).toBeNull();
  });
});

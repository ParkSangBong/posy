import { afterEach, describe, expect, onTestFinished, test, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { renderToString } from "react-dom/server";
import { hydrateRoot } from "react-dom/client";
import type { AnglePhotoView } from "@/api/types/AnglePhotoView";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PhotoView } from "@/api/types/PhotoView";
import type { PreviewView } from "@/api/types/PreviewView";
import { ResultView } from "./ResultView";

// 화면 이동은 기록만 하는 가짜 라우터로
const { push } = vi.hoisted(() => ({ push: vi.fn() }));
vi.mock("next/navigation", () => ({ useRouter: () => ({ push }) }));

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
  views: [],
  price: null,
});

const done: PhotoView = { status: "done", url: "/api/previews/abc/photo" };
const image = () => screen.getByRole("img", { name: /장미 4송이 꽃다발/ });

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("ResultView: 사진과 밑그림", () => {
  // Phase 16 실험: 큰 꽃과 섞이면 AI가 장미 등을 한두 송이 더 그리는 일이 남아 있다(16장 중 6장)
  const PHOTO_NOTE =
    "AI 사진은 실제 꽃다발과 다를 수 있고, 송이 수가 한두 송이 다르게 보일 수 있어요. 꽃 종류와 송이 수는 아래 목록이 기준이에요.";

  test("사진이 있으면 사진을 먼저 보여 주고, 실제와 송이 수가 다를 수 있다고 알린다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    expect(image().getAttribute("src")).toBe("/api/previews/abc/photo");
    expect(image().getAttribute("alt")).toBe("장미 4송이 꽃다발 AI 사진");
    expect(screen.getByText("AI 사진")).toBeDefined();
    expect(screen.getByText(PHOTO_NOTE)).toBeDefined();
  });

  test("사진을 기다리는 동안에는 송이 수 안내를 보여 주지 않는다", () => {
    render(<ResultView preview={preview({ status: "running", url: null })} catalog={catalog} />);

    expect(screen.queryByText(PHOTO_NOTE)).toBeNull();
  });

  test("사진·밑그림을 바꿔 볼 수 있다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "밑그림" }));
    expect(image().getAttribute("src")).toBe("/api/previews/abc/guide.png");
    expect(screen.getByRole("button", { name: "밑그림" }).getAttribute("aria-pressed")).toBe("true");

    fireEvent.click(screen.getByRole("button", { name: "사진" }));
    expect(image().getAttribute("src")).toBe("/api/previews/abc/photo");
  });

  test("사진화 중이면 밑그림과 진행 안내를 보여 주고, 끝나면 사진으로 바꾼다", async () => {
    vi.useFakeTimers();
    // 미리보기를 만든 지 1분 뒤
    vi.setSystemTime(new Date("2026-12-01T00:01:00Z"));
    vi.stubGlobal("fetch", vi.fn(async () => Response.json({ photo: done, views: [] }, { status: 200 })));
    render(<ResultView preview={preview({ status: "running", url: null })} catalog={catalog} />);

    expect(image().getAttribute("src")).toBe("/api/previews/abc/guide.png");
    // 기다리는 동안 밑그림은 흐리게
    expect(image().getAttribute("alt")).toBe("장미 4송이 꽃다발 밑그림 (사진을 만드는 동안 흐리게)");
    expect(screen.getByRole("status").textContent).toContain("사진을 만드는 중이에요");
    expect(screen.queryByRole("button", { name: "밑그림" })).toBeNull();

    await act(() => vi.advanceTimersByTimeAsync(3000));

    expect(image().getAttribute("src")).toBe("/api/previews/abc/photo");
    expect(screen.queryByRole("status")).toBeNull();
  });

  test("기다리는 동안 밑그림을 흐리게 깔고 진행 단계와 지난 시간을 보여 준다", () => {
    vi.useFakeTimers();
    // 미리보기를 만든 지 1분 12초 뒤, 워커가 만드는 중
    vi.setSystemTime(new Date("2026-12-01T00:01:12Z"));
    render(<ResultView preview={preview({ status: "running", url: null })} catalog={catalog} />);

    const steps = within(screen.getByRole("list", { name: "진행 단계" })).getAllByRole("listitem");
    expect(steps.map((s) => s.textContent)).toEqual(["차례 기다리기", "사진 만들기", "완성"]);
    // 지금 단계는 aria-current로 알린다
    expect(steps.map((s) => s.getAttribute("aria-current"))).toEqual([null, "step", null]);
    expect(screen.getByText("1분 12초 지남")).toBeDefined();
  });

  test("배치 보기를 누르면 또렷한 밑그림을 보고, 다시 누르면 흐리게 돌아간다", () => {
    render(<ResultView preview={preview({ status: "queued", url: null })} catalog={catalog} />);
    const toggle = () => screen.getByRole("button", { name: "배치 보기" });

    expect(toggle().getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(toggle());
    expect(toggle().getAttribute("aria-pressed")).toBe("true");
    expect(image().getAttribute("alt")).toBe("장미 4송이 꽃다발 밑그림");
    expect(screen.queryByRole("list", { name: "진행 단계" })).toBeNull();

    fireEvent.click(toggle());
    expect(image().getAttribute("alt")).toBe("장미 4송이 꽃다발 밑그림 (사진을 만드는 동안 흐리게)");
  });

  test("만든 지 오래된 미리보기는 사진이 아직이라고 솔직하게 말하고 나중에 다시 열어 보라고 한다", () => {
    vi.useFakeTimers();
    // 미리보기를 만든 지 25분 뒤
    vi.setSystemTime(new Date("2026-12-01T00:25:00Z"));
    render(<ResultView preview={preview({ status: "queued", url: null })} catalog={catalog} />);

    const status = screen.getByRole("status").textContent;
    expect(status).toContain("사진이 아직 준비되지 않았어요");
    expect(status).toContain("다시 열어");
  });

  test("서버에서 그린 뒤 1초 늦게 이어받아도 hydration 오류가 없다", async () => {
    vi.useFakeTimers();
    const waiting = preview({ status: "running", url: null });
    // 서버가 HTML을 만든 시각
    vi.setSystemTime(new Date("2026-12-01T00:01:12Z"));
    const container = document.createElement("div");
    container.innerHTML = renderToString(<ResultView preview={waiting} catalog={catalog} />);
    document.body.appendChild(container);

    // 브라우저가 1초 뒤에 이어받는다. 지난 시간 글자가 1초 어긋난다
    vi.setSystemTime(new Date("2026-12-01T00:01:13Z"));
    const errors: unknown[] = [];
    let root: ReturnType<typeof hydrateRoot> | undefined;
    // render()가 아니라 직접 붙였으니 테스트가 끝나면 직접 치운다. 안 치우면 다음 테스트 화면에 남는다
    onTestFinished(() => {
      act(() => root?.unmount());
      container.remove();
    });
    await act(async () => {
      root = hydrateRoot(container, <ResultView preview={waiting} catalog={catalog} />, {
        onRecoverableError: (e) => errors.push(e),
      });
    });
    expect(errors).toEqual([]);
  });

  test("사진화가 실패했으면 밑그림만 보여 주고 알린다", () => {
    render(<ResultView preview={preview({ status: "failed", url: null })} catalog={catalog} />);

    expect(image().getAttribute("src")).toBe("/api/previews/abc/guide.png");
    expect(screen.getByText("사진을 만들지 못했어요. 밑그림으로 꽃 구성을 확인해 주세요.")).toBeDefined();
    // 실패하면 흐리게 하지 않고, 진행 단계와 배치 보기도 없다
    expect(image().getAttribute("alt")).toBe("장미 4송이 꽃다발 밑그림");
    expect(screen.queryByRole("button", { name: "배치 보기" })).toBeNull();
  });
});

describe("ResultView: 여러 각도", () => {
  const angle = (view: "left" | "right", status: AnglePhotoView["status"]): AnglePhotoView => ({
    view,
    status,
    url: status === "done" ? `/api/previews/abc/photo?view=${view}` : null,
  });
  const withViews = (...views: AnglePhotoView[]): PreviewView => ({ ...preview(done), views });
  const angleGroup = () => screen.queryByRole("group", { name: "각도" });
  const ANGLE_NOTE = "다른 각도는 AI가 다시 그린 모습이라 조금 다를 수 있어요.";

  test("각도 사진이 없는 미리보기(예전 것, 한 송이)는 각도 줄이 없다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);
    expect(angleGroup()).toBeNull();
  });

  test("왼쪽·정면·오른쪽을 바꿔 보고, 저장도 보이는 각도의 사진으로 한다", () => {
    render(<ResultView preview={withViews(angle("left", "done"), angle("right", "done"))} catalog={catalog} />);
    const save = () => screen.getByRole("link", { name: "이미지 저장" });
    expect(screen.getByRole("button", { name: "정면" }).getAttribute("aria-pressed")).toBe("true");
    expect(screen.queryByText(ANGLE_NOTE)).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "왼쪽" }));
    expect(image().getAttribute("src")).toBe("/api/previews/abc/photo?view=left");
    expect(save().getAttribute("href")).toBe("/api/previews/abc/photo?view=left&download=1");
    expect(save().getAttribute("download")).toBe("posy-abc-left.png");
    expect(screen.getByText(ANGLE_NOTE)).toBeDefined();

    fireEvent.click(screen.getByRole("button", { name: "정면" }));
    expect(image().getAttribute("src")).toBe("/api/previews/abc/photo");
    expect(save().getAttribute("download")).toBe("posy-abc.png");
    expect(screen.queryByText(ANGLE_NOTE)).toBeNull();
  });

  test("만드는 중인 각도는 누를 수 없고 만드는 중이라고 보인다", () => {
    render(<ResultView preview={withViews(angle("left", "running"), angle("right", "queued"))} catalog={catalog} />);
    expect(screen.getByRole("button", { name: "왼쪽 만드는 중" }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByRole("button", { name: "오른쪽 만드는 중" }).hasAttribute("disabled")).toBe(true);
  });

  test("실패한 각도는 버튼이 없고, 모두 실패하면 각도 줄이 없다", () => {
    const { unmount } = render(
      <ResultView preview={withViews(angle("left", "failed"), angle("right", "done"))} catalog={catalog} />,
    );
    expect(screen.queryByRole("button", { name: /왼쪽/ })).toBeNull();
    expect(screen.getByRole("button", { name: "오른쪽" })).toBeDefined();
    unmount();

    render(<ResultView preview={withViews(angle("left", "failed"), angle("right", "failed"))} catalog={catalog} />);
    expect(angleGroup()).toBeNull();
  });

  test("밑그림을 보는 동안에는 각도 줄을 숨긴다", () => {
    render(<ResultView preview={withViews(angle("left", "done"), angle("right", "done"))} catalog={catalog} />);
    fireEvent.click(screen.getByRole("button", { name: "밑그림" }));
    expect(angleGroup()).toBeNull();
    expect(image().getAttribute("src")).toBe("/api/previews/abc/guide.png");
  });
});

describe("ResultView: 예상 가격", () => {
  const PRICE_NOTE =
    "꽃 도매가(aT 양재 화훼공판장, 2026년 평균)에 꽃집 몫을 더해 어림했어요. 꽃집·지역·시기에 따라 달라지고, 졸업·기념일 무렵엔 더 오를 수 있어요.";

  test("예상 가격과 어떻게 어림했는지를 보여 준다", () => {
    const priced: PreviewView = { ...preview(done), price: { min_won: 35_000, max_won: 55_000 } };
    render(<ResultView preview={priced} catalog={catalog} />);

    expect(screen.getByText("예상 가격 약 35,000~55,000원")).toBeDefined();
    expect(screen.getByText(PRICE_NOTE)).toBeDefined();
  });

  test("가격이 없으면(꽃값이 없는 꽃이 있을 때) 가격 줄과 안내를 숨긴다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    expect(screen.queryByText(/예상 가격/)).toBeNull();
    expect(screen.queryByText(PRICE_NOTE)).toBeNull();
  });

  test("price 칸이 없는 예전 API 응답에도 깨지지 않고 가격을 숨긴다", () => {
    // 웹이 API보다 먼저 배포되는 몇 분 동안은 Phase 27 전 API가 price 칸 없이 답한다
    const old = { ...preview(done), price: undefined } as unknown as PreviewView;
    render(<ResultView preview={old} catalog={catalog} />);

    expect(screen.getByRole("heading", { level: 1, name: "장미 4송이" })).toBeDefined();
    expect(screen.queryByText(/예상 가격/)).toBeNull();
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

describe("ResultView: 저장·공유·다른 배치", () => {
  afterEach(() => {
    push.mockClear();
    // 테스트에서 붙인 navigator.share / clipboard를 지운다
    Reflect.deleteProperty(navigator, "share");
    Reflect.deleteProperty(navigator, "clipboard");
  });

  test("이미지 저장은 지금 보이는 이미지를 내려받고, AI 사진은 AI 표시가 붙은 저장용 주소로 받는다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);
    const save = () => screen.getByRole("link", { name: "이미지 저장" });

    expect(save().getAttribute("href")).toBe("/api/previews/abc/photo?download=1");
    expect(save().getAttribute("download")).toBe("posy-abc.png");

    fireEvent.click(screen.getByRole("button", { name: "밑그림" }));
    expect(save().getAttribute("href")).toBe("/api/previews/abc/guide.png");
  });

  test("사진을 기다리는 동안에는 이미지 저장을 막고 이유를 알려 준다", () => {
    render(<ResultView preview={preview({ status: "running", url: null })} catalog={catalog} />);

    // 내려받기 링크 대신 눌리지 않는 버튼
    expect(screen.queryByRole("link", { name: "이미지 저장" })).toBeNull();
    const save = screen.getByRole("button", { name: "이미지 저장" }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    expect(screen.getByText("사진이 나오면 저장할 수 있어요")).toBeDefined();

    // 배치 보기로 또렷하게 봐도 여전히 막는다
    fireEvent.click(screen.getByRole("button", { name: "배치 보기" }));
    expect(screen.queryByRole("link", { name: "이미지 저장" })).toBeNull();
  });

  test("사진을 만들지 못했으면 밑그림을 저장할 수 있다", () => {
    render(<ResultView preview={preview({ status: "failed", url: null })} catalog={catalog} />);

    expect(screen.getByRole("link", { name: "이미지 저장" }).getAttribute("href")).toBe("/api/previews/abc/guide.png");
    expect(screen.queryByText("사진이 나오면 저장할 수 있어요")).toBeNull();
  });

  test("카카오톡처럼 내려받기가 안 되는 곳을 위해 길게 눌러 저장하는 법을 알려 준다", () => {
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    expect(screen.getByText("카카오톡에서 열었다면 사진을 길게 눌러 저장할 수 있어요.")).toBeDefined();
  });

  test("공유하기가 되는 브라우저면 제목과 이 화면 주소로 공유 창을 연다", async () => {
    const share = vi.fn(async () => {});
    Object.defineProperty(navigator, "share", { value: share, configurable: true });
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "링크 공유" }));

    await vi.waitFor(() =>
      expect(share).toHaveBeenCalledWith({ title: "장미 4송이 | posy", url: window.location.href }),
    );
  });

  test("공유하기가 없으면 주소를 복사하고 알려 준다", async () => {
    const writeText = vi.fn(async () => {});
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "링크 공유" }));

    expect(await screen.findByText("링크를 복사했어요")).toBeDefined();
    expect(writeText).toHaveBeenCalledWith(window.location.href);
  });

  test("머리의 공유 아이콘도 같은 일을 한다", async () => {
    const share = vi.fn(async () => {});
    Object.defineProperty(navigator, "share", { value: share, configurable: true });
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "링크 공유하기" }));

    await vi.waitFor(() => expect(share).toHaveBeenCalled());
  });

  test("다른 배치 보기는 같은 고른 값을 새 seed로 만들고(seed는 서버가 뽑는다) 그 화면으로 간다", async () => {
    const fetchMock = vi.fn(async () =>
      Response.json({ id: "new123", seed: 9, reused: false, warnings: [], guide_url: "/x" }, { status: 201 }),
    );
    vi.stubGlobal("fetch", fetchMock);
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "다른 배치 보기" }));

    await vi.waitFor(() => expect(push).toHaveBeenCalledWith("/p/new123"));
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/previews",
      expect.objectContaining({ body: JSON.stringify({ input: preview(done).input }) }),
    );
  });

  test("다른 배치가 하루 한도에 걸리면 내일 다시 와 달라고 안내한다", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Response.json({ error: "daily_limit" }, { status: 429 })),
    );
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "다른 배치 보기" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "오늘 만들 수 있는 꽃다발이 다 찼어요. 내일 다시 와 주세요.",
    );
    expect(push).not.toHaveBeenCalled();
  });

  test("다른 배치가 IP당 한도에 걸리면 이 연결에서는 내일 다시 와 달라고 안내한다", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Response.json({ error: "ip_limit" }, { status: 429 })),
    );
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "다른 배치 보기" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "이 인터넷 연결에서 오늘 만들 수 있는 꽃다발이 다 찼어요. 내일 다시 와 주세요.",
    );
    expect(push).not.toHaveBeenCalled();
  });

  test("다른 배치를 만들지 못하면 알려 준다", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => {
        throw new TypeError("fetch failed");
      }),
    );
    render(<ResultView preview={preview(done)} catalog={catalog} />);

    fireEvent.click(screen.getByRole("button", { name: "다른 배치 보기" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "다른 배치를 만들지 못했어요. 잠시 뒤 다시 시도해 주세요.",
    );
    expect(push).not.toHaveBeenCalled();
  });
});

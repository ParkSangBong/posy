import { afterEach, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import Home from "./page";

// connection(): 실제로는 "요청이 올 때까지 기다린다"는 Next.js 신호. 테스트에서는 바로 넘어간다
vi.mock("next/server", () => ({ connection: async () => {} }));
// 화면 안의 Builder가 쓰는 라우터. 이 테스트에서는 이동하지 않는다
vi.mock("next/navigation", () => ({ useRouter: () => ({ replace: vi.fn() }) }));

// 서버 컴포넌트에 넘길 props. Next.js가 만든 PageProps 모양(params, searchParams 모두 Promise)
function props(searchParams: Record<string, string> = {}) {
  return { params: Promise.resolve({}), searchParams: Promise.resolve(searchParams) };
}

afterEach(() => {
  vi.unstubAllGlobals();
});

test("카탈로그를 읽으면 꽃다발 만들기 화면을 보여 준다", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () =>
      Response.json({ flowers: [], sizes: [], wrappings: [] }, { status: 200 }),
    ),
  );

  // 서버 컴포넌트는 async 함수라 먼저 불러서 결과(JSX)를 그린다
  render(await Home(props()));

  expect(screen.getByRole("heading", { level: 1, name: "꽃다발 만들기" })).toBeDefined();
});

test("API에 닿지 않으면 잠시 뒤 다시 와 달라고 안내한다", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => {
      throw new TypeError("fetch failed");
    }),
  );

  render(await Home(props()));

  expect(screen.getByRole("alert").textContent).toContain(
    "꽃 목록을 불러오지 못했어요",
  );
});

// 주소에 따라 다른 응답을 주는 가짜 fetch
function stubApi(routes: Record<string, [number, unknown]>) {
  const fetchMock = vi.fn(async (url: string) => {
    const path = new URL(url).pathname;
    const [status, body] = routes[path] ?? [404, { error: "not_found" }];
    return Response.json(body, { status });
  });
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

const catalogWithRose = {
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
  wrappings: [
    { slug: "kraft", name_ko: "크라프트", hex: "#C8A27A" },
    { slug: "pink", name_ko: "파스텔 핑크", hex: "#F2C9D2" },
  ],
};

// 예전에 만든 미리보기 하나
const seven = {
  id: "abc123XYZ0",
  seed: 1,
  input: {
    shape: "one_side",
    size: "m",
    wrapping: "pink",
    items: [{ flower: "rose", color: "red", stems: 7 }],
  },
  created_at: "2026-12-01T00:00:00Z",
  guide_url: "/x",
  photo: { status: "queued", url: null },
  views: [],
};

test("?from={id}면 예전 미리보기의 고른 값으로 시작한다", async () => {
  const fetchMock = stubApi({
    "/api/catalog": [200, catalogWithRose],
    "/api/previews/abc123XYZ0": [200, seven],
  });

  render(await Home(props({ from: "abc123XYZ0" })));

  expect(fetchMock).toHaveBeenCalledWith("http://127.0.0.1:8080/api/previews/abc123XYZ0", undefined);
  expect(screen.getByLabelText("장미 빨강 송이 수").textContent).toBe("7");
  expect(screen.getByRole("button", { name: "M" }).getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByRole("button", { name: "파스텔 핑크" }).getAttribute("aria-pressed")).toBe("true");
});

test("?from={id}&step=pick이면 그 꽃 그대로 모양 고르기부터 연다", async () => {
  stubApi({ "/api/catalog": [200, catalogWithRose], "/api/previews/abc123XYZ0": [200, seven] });
  const page = await Home(props({ from: "abc123XYZ0", step: "pick" }));
  // 화면이 뜨면 브라우저가 모양 그림을 부른다. 여기서는 답을 기다리게만 한다
  vi.stubGlobal("fetch", vi.fn(() => new Promise(() => {})));

  render(page);

  expect(screen.getByRole("heading", { level: 1, name: "어떤 모양이 좋으세요?" })).toBeDefined();
  expect(screen.getByText("장미 7송이")).toBeDefined();
});

test("고른 꽃 없이 ?step=pick만 있으면 꽃 고르기를 보여 준다", async () => {
  stubApi({ "/api/catalog": [200, catalogWithRose] });

  render(await Home(props({ step: "pick" })));

  expect(screen.getByRole("heading", { level: 1, name: "꽃다발 만들기" })).toBeDefined();
});

test("?from의 미리보기가 없으면 처음부터 시작한다", async () => {
  stubApi({ "/api/catalog": [200, catalogWithRose] });

  render(await Home(props({ from: "nope" })));

  expect(screen.getByRole("heading", { level: 1, name: "꽃다발 만들기" })).toBeDefined();
  expect(screen.queryByLabelText("장미 빨강 송이 수")).toBeNull();
  expect(screen.getByRole("button", { name: "꽃다발" }).getAttribute("aria-pressed")).toBe("true");
});

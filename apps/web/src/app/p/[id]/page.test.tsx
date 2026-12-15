import { afterEach, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PreviewView } from "@/api/types/PreviewView";
import ResultPage, { generateMetadata } from "./page";

// notFound(): 실제로는 던져서 Next.js가 not-found 화면을 그린다. 테스트에서는 던지기만 한다
const { notFound } = vi.hoisted(() => ({
  notFound: vi.fn(() => {
    throw new Error("NEXT_NOT_FOUND");
  }),
}));
vi.mock("next/navigation", () => ({ notFound, useRouter: () => ({ push: vi.fn() }) }));

afterEach(() => {
  vi.unstubAllGlobals();
  notFound.mockClear();
});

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

const preview: PreviewView = {
  id: "abc123XYZ0",
  seed: 7,
  input: {
    shape: "round",
    size: "s",
    wrapping: "kraft",
    items: [{ flower: "rose", color: "red", stems: 4 }],
  },
  created_at: "2026-12-01T00:00:00Z",
  guide_url: "/api/previews/abc123XYZ0/guide.png",
  photo: { status: "queued", url: null },
  views: [],
  price: null,
};

// 주소에 따라 다른 응답을 주는 가짜 fetch
function stubApi(routes: Record<string, [number, unknown]>) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => {
      const [status, body] = routes[new URL(url).pathname] ?? [404, { error: "not_found" }];
      return Response.json(body, { status });
    }),
  );
}

const props = (id: string) => ({ params: Promise.resolve({ id }), searchParams: Promise.resolve({}) });

test("미리보기의 제목·부제와 밑그림을 보여 준다", async () => {
  stubApi({ "/api/catalog": [200, catalog], "/api/previews/abc123XYZ0": [200, preview] });

  render(await ResultPage(props("abc123XYZ0")));

  expect(screen.getByRole("heading", { level: 1, name: "장미 4송이" })).toBeDefined();
  expect(screen.getByText("라운드 · S · 크라프트 포장")).toBeDefined();
  const image = screen.getByRole("img", { name: "장미 4송이 꽃다발 밑그림 (사진을 만드는 동안 흐리게)" });
  expect(image.getAttribute("src")).toBe("/api/previews/abc123XYZ0/guide.png");
});

test("'다시 고르기'는 이 꽃다발의 고른 값으로 만들기 화면을 연다", async () => {
  stubApi({ "/api/catalog": [200, catalog], "/api/previews/abc123XYZ0": [200, preview] });

  render(await ResultPage(props("abc123XYZ0")));

  expect(screen.getByRole("link", { name: "다시 고르기" }).getAttribute("href")).toBe(
    "/?from=abc123XYZ0",
  );
});

test("없는 미리보기면 not-found 화면으로 보낸다", async () => {
  stubApi({ "/api/catalog": [200, catalog] });

  await expect(ResultPage(props("nope"))).rejects.toThrow("NEXT_NOT_FOUND");
  expect(notFound).toHaveBeenCalled();
});

test("API에 닿지 않으면 잠시 뒤 다시 열어 달라고 안내한다", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => {
      throw new TypeError("fetch failed");
    }),
  );

  render(await ResultPage(props("abc123XYZ0")));

  expect(screen.getByRole("alert").textContent).toContain("미리보기를 불러오지 못했어요");
});

test("공유 카드(OG)에 꽃다발 이름과 이미지를 넣는다", async () => {
  stubApi({ "/api/catalog": [200, catalog], "/api/previews/abc123XYZ0": [200, preview] });

  const meta = await generateMetadata(props("abc123XYZ0"));

  expect(meta.title).toBe("장미 4송이");
  expect(meta.openGraph?.images).toEqual([
    { url: "/api/previews/abc123XYZ0/guide.png", alt: "장미 4송이 꽃다발 밑그림" },
  ]);
});

test("없는 미리보기면 사이트 기본 메타데이터를 쓴다", async () => {
  stubApi({ "/api/catalog": [200, catalog] });

  expect(await generateMetadata(props("nope"))).toEqual({});
});

import { afterEach, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import Home from "./page";

// connection(): 실제로는 "요청이 올 때까지 기다린다"는 Next.js 신호. 테스트에서는 바로 넘어간다
vi.mock("next/server", () => ({ connection: async () => {} }));
// 화면 안의 Builder가 쓰는 라우터. 이 테스트에서는 이동하지 않는다
vi.mock("next/navigation", () => ({ useRouter: () => ({ push: vi.fn() }) }));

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
  render(await Home());

  expect(screen.getByRole("heading", { level: 1, name: "꽃다발 만들기" })).toBeDefined();
});

test("API에 닿지 않으면 잠시 뒤 다시 와 달라고 안내한다", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => {
      throw new TypeError("fetch failed");
    }),
  );

  render(await Home());

  expect(screen.getByRole("alert").textContent).toContain(
    "꽃 목록을 불러오지 못했어요",
  );
});

import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import type { RecommendationView } from "@/api/types/RecommendationView";
import { RecommendBox } from "./RecommendBox";

const recommendation: RecommendationView = {
  input: { shape: "round", size: "s", wrapping: "kraft", items: [{ flower: "rose", color: "red", stems: 5 }] },
  reason: "빨간 장미로 골랐어요",
  price: { min_won: 17000, max_won: 29000 },
};

// POST는 created로, GET은 views를 차례대로(마지막 것은 계속) 답하는 가짜 fetch
function stubApi(created: Response, views: unknown[] = []) {
  let i = 0;
  const fetchMock = vi.fn(async (url: string, init?: RequestInit) => {
    if (init?.method === "POST") return created;
    const view = views[Math.min(i++, views.length - 1)];
    return Response.json(view);
  });
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}
const view = (status: string, rec: RecommendationView | null = null) => ({ id: "Rc3dE6gH9k", status, recommendation: rec });
const gets = (fetchMock: ReturnType<typeof stubApi>) =>
  fetchMock.mock.calls.filter(([, init]) => init?.method !== "POST").length;

const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const box = () => screen.getByRole("textbox", { name: "한 문장으로 추천받기" });
const button = () => screen.getByRole("button", { name: /추천/ }) as HTMLButtonElement;

function ask(text: string) {
  fireEvent.change(box(), { target: { value: text } });
  fireEvent.click(button());
}

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("RecommendBox", () => {
  test("문장이 비어 있으면 버튼이 막혀 있고, 200자까지 쓸 수 있고, AI와 개인정보 안내가 보인다", () => {
    render(<RecommendBox onRecommended={vi.fn()} />);
    expect(button().disabled).toBe(true);
    fireEvent.change(box(), { target: { value: "   " } });
    expect(button().disabled).toBe(true);
    expect(box().getAttribute("maxlength")).toBe("200");
    expect(screen.getByText(/추천은 AI가 골라요/)).toBeDefined();
    expect(screen.getByText(/이름이나 연락처는 쓰지 말아 주세요/)).toBeDefined();
  });

  test("추천받기를 누르면 문장을 보내고, 2초마다 물어 끝나면 추천을 넘긴다", async () => {
    const onRecommended = vi.fn();
    const fetchMock = stubApi(Response.json({ id: "Rc3dE6gH9k" }, { status: 201 }), [
      view("queued"),
      view("done", recommendation),
    ]);
    render(<RecommendBox onRecommended={onRecommended} />);
    ask("엄마 생신, 3만 원 안쪽");
    await wait(0);

    expect(fetchMock).toHaveBeenCalledWith("/api/recommend", expect.objectContaining({
      body: JSON.stringify({ request: "엄마 생신, 3만 원 안쪽" }),
    }));
    expect(screen.getByText("추천을 고르는 중이에요. 보통 20초쯤 걸려요.")).toBeDefined();
    expect(button().disabled).toBe(true);

    await wait(2000); // queued
    expect(onRecommended).not.toHaveBeenCalled();
    await wait(2000); // done
    expect(onRecommended).toHaveBeenCalledExactlyOnceWith(recommendation);
    expect(screen.queryByText(/추천을 고르는 중이에요/)).toBeNull();
    expect(button().disabled).toBe(false);
  });

  test("서버에 닿지 않는 동안에도 2분 안에서는 계속 묻는다", async () => {
    const onRecommended = vi.fn();
    const fetchMock = vi.fn(async (_url: string, init?: RequestInit) => {
      if (init?.method === "POST") return Response.json({ id: "Rc3dE6gH9k" }, { status: 201 });
      if (fetchMock.mock.calls.length === 2) throw new TypeError("network");
      return Response.json(view("done", recommendation));
    });
    vi.stubGlobal("fetch", fetchMock);
    render(<RecommendBox onRecommended={onRecommended} />);
    ask("장미");
    await wait(0);
    await wait(2000); // 연결 실패
    await wait(2000); // done
    expect(onRecommended).toHaveBeenCalledOnce();
  });

  test("실패(failed)면 직접 고르라고 안내하고 다시 누를 수 있다", async () => {
    const onRecommended = vi.fn();
    stubApi(Response.json({ id: "Rc3dE6gH9k" }, { status: 201 }), [view("failed")]);
    render(<RecommendBox onRecommended={onRecommended} />);
    ask("장미");
    await wait(0);
    await wait(2000);
    expect(screen.getByText("추천을 만들지 못했어요. 직접 골라 주세요.")).toBeDefined();
    expect(onRecommended).not.toHaveBeenCalled();
    expect(button().disabled).toBe(false);
  });

  test("2분 동안 끝나지 않으면 더 묻지 않고 컴퓨터가 쉬는 중일 수 있다고 안내한다", async () => {
    const fetchMock = stubApi(Response.json({ id: "Rc3dE6gH9k" }, { status: 201 }), [view("queued")]);
    render(<RecommendBox onRecommended={vi.fn()} />);
    ask("장미");
    await wait(0);
    // 한 번에 2분을 흘리면 그 사이 화면이 다시 그려지지 않아 한 번만 묻는다. 2초씩 흘린다
    for (let i = 0; i < 60; i++) await wait(2000);
    const asked = gets(fetchMock);
    expect(asked).toBe(60);
    for (let i = 0; i < 30; i++) await wait(2000);
    expect(gets(fetchMock)).toBe(asked);
    expect(screen.getByText(/지금은 추천을 만들 수 없어요/)).toBeDefined();
    expect(screen.getByText(/직접 골라 주세요/)).toBeDefined();
  });

  test("하루 한도에 걸리면 내일 다시 와 달라고 안내하고 묻지 않는다", async () => {
    const fetchMock = stubApi(Response.json({ error: "ip_limit" }, { status: 429 }));
    render(<RecommendBox onRecommended={vi.fn()} />);
    ask("장미");
    await wait(4000);
    expect(
      screen.getByText("이 인터넷 연결에서 오늘 받을 수 있는 추천이 다 찼어요. 내일 다시 와 주세요."),
    ).toBeDefined();
    expect(gets(fetchMock)).toBe(0);
  });

  test("요청을 보내지 못하면 다시 시도해 달라고 안내한다", async () => {
    vi.stubGlobal("fetch", vi.fn(async () => { throw new TypeError("network"); }));
    render(<RecommendBox onRecommended={vi.fn()} />);
    ask("장미");
    await wait(0);
    expect(screen.getByText("추천을 요청하지 못했어요. 잠시 뒤 다시 시도해 주세요.")).toBeDefined();
  });

  test("화면을 떠나면 더 묻지 않는다", async () => {
    const fetchMock = stubApi(Response.json({ id: "Rc3dE6gH9k" }, { status: 201 }), [view("queued")]);
    const { unmount } = render(<RecommendBox onRecommended={vi.fn()} />);
    ask("장미");
    await wait(0);
    unmount();
    await wait(10_000);
    expect(gets(fetchMock)).toBe(0);
  });
});

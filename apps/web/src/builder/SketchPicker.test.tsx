import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { CatalogView } from "@/api/types/CatalogView";
import type { SketchView } from "@/api/types/SketchView";
import { recallDraft } from "@/result/chosenDraft";
import type { Selection } from "./selection";
import { SketchPicker } from "./SketchPicker";

const { replace } = vi.hoisted(() => ({ replace: vi.fn() }));
vi.mock("next/navigation", () => ({ useRouter: () => ({ replace }) }));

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

const roses: Selection = {
  shape: "round",
  size: "s",
  wrapping: "kraft",
  items: [{ flower: "rose", color: "red", stems: 7 }],
};

// 서버가 준 그림들. seed와 그림 주소에 번호를 넣어 어떤 그림인지 알아본다
const drawn = (from: number, shapes: SketchView["shape"][]): SketchView[] =>
  shapes.map((shape, i) => ({ shape, seed: from + i, image: `data:image/png;base64,${from + i}` }));
const FOUR: SketchView["shape"][] = ["natural", "round", "one_side", "natural"];

type Answer = () => Promise<Response>;
const ok = (body: unknown, status = 200): Answer => async () => Response.json(body, { status });
const down: Answer = async () => {
  throw new TypeError("fetch failed");
};
const never: Answer = () => new Promise(() => {});

// 경로마다 차례로 답하는 가짜 API. 보낸 본문을 경로별로 모아 돌려준다.
// drafts: 작은 사진 맡기기의 답(없으면 하루 몫이 찼다고 답한다), progress: 끝난 사진을 물을 때마다의 답(다 쓰면 마지막 것)
function stubApi(answers: { sketches: Answer[]; previews?: Answer; drafts?: Answer[]; progress?: Answer[] }) {
  const sent = {
    sketches: [] as Record<string, unknown>[],
    previews: [] as unknown[],
    drafts: [] as Record<string, unknown>[],
    asked: [] as string[],
  };
  vi.stubGlobal(
    "fetch",
    vi.fn((url: string, init: RequestInit) => {
      if (url.startsWith("/api/drafts/")) {
        sent.asked.push(url);
        const progress = answers.progress ?? [never];
        return progress[Math.min(sent.asked.length, progress.length) - 1]();
      }
      const body = JSON.parse(init.body as string);
      if (url === "/api/drafts") {
        sent.drafts.push(body);
        return (answers.drafts?.[sent.drafts.length - 1] ?? ok({ error: "draft_limit" }, 429))();
      }
      if (url === "/api/previews") {
        sent.previews.push(body);
        return (answers.previews ?? never)();
      }
      sent.sketches.push(body);
      return answers.sketches[sent.sketches.length - 1]();
    }),
  );
  return sent;
}

function show(selection = roses, onBack = () => {}) {
  return render(<SketchPicker selection={selection} catalog={catalog} onBack={onBack} />);
}

const cards = () => within(screen.getByRole("group", { name: "모양" })).queryAllByRole("button");
const card = (n: number) => screen.getByRole("button", { name: `모양 ${n}` });
const chosen = () =>
  cards()
    .filter((c) => c.getAttribute("aria-pressed") === "true")
    .map((c) => c.getAttribute("aria-label"));
const makeButton = () => screen.getByRole("button", { name: "이 꽃다발로 사진 만들기" }) as HTMLButtonElement;
const moreButton = () => screen.queryByRole("button", { name: "모양 더 보기" });

afterEach(() => {
  vi.unstubAllGlobals();
  replace.mockClear();
  sessionStorage.clear();
});

describe("SketchPicker: 그림 보여 주기", () => {
  test("그리는 동안에는 그리는 중이라고 알리고, 사진을 만들 수 없다", () => {
    stubApi({ sketches: [never] });
    show();

    expect(screen.getByRole("heading", { level: 1, name: "어떤 모양이 좋으세요?" })).toBeDefined();
    expect(screen.getByText("장미 7송이")).toBeDefined();
    expect(screen.getByRole("status").textContent).toBe("모양을 그리는 중이에요");
    expect(cards()).toHaveLength(0);
    expect(makeButton().disabled).toBe(true);
  });

  test("그림이 오면 네 장을 보여 주고 첫 그림을 골라 둔다", async () => {
    const sent = stubApi({ sketches: [ok({ sketches: drawn(1, FOUR) })] });
    show();

    await vi.waitFor(() => expect(cards()).toHaveLength(4));
    expect(within(card(3)).getByRole("presentation").getAttribute("src")).toBe("data:image/png;base64,3");
    expect(chosen()).toEqual(["모양 1"]);
    // 알릴 것이 없어도 안내 자리는 비워 둔다. 나중에 안내가 나타날 때 "모양 더 보기"가 밀리지 않는다
    expect(screen.getByRole("status").textContent).toBe("");
    // 고른 꽃과 0번째부터, 32비트 난수로 시작한다
    expect(sent.sketches).toHaveLength(1);
    expect(sent.sketches[0]).toMatchObject({ input: { shape: "round", size: "s", items: roses.items }, skip: 0 });
    const start = sent.sketches[0].start as number;
    expect(Number.isInteger(start) && start >= 0 && start < 2 ** 32).toBe(true);
  });

  test("모양 더 보기를 누르면 이미 본 그림 다음부터 받아 아래에 잇고, 고른 것은 그대로 둔다", async () => {
    const sent = stubApi({
      sketches: [ok({ sketches: drawn(1, FOUR) }), ok({ sketches: drawn(5, FOUR) })],
    });
    show();
    await vi.waitFor(() => expect(cards()).toHaveLength(4));
    fireEvent.click(card(2));

    fireEvent.click(moreButton()!);

    await vi.waitFor(() => expect(cards()).toHaveLength(8));
    expect(chosen()).toEqual(["모양 2"]);
    expect(sent.sketches[1]).toEqual({ ...sent.sketches[0], skip: 4 });
  });

  test("한 송이는 두 장뿐이라 더 보기가 없다", async () => {
    const sent = stubApi({ sketches: [ok({ sketches: drawn(1, ["single", "single"]) })] });
    show({ ...roses, shape: "single", items: [{ flower: "rose", color: "red", stems: 1 }] });

    await vi.waitFor(() => expect(cards()).toHaveLength(2));
    expect(moreButton()).toBeNull();
    // 한 송이는 크기를 보내지 않는다(서버 규칙)
    expect(sent.sketches[0].input).toMatchObject({ shape: "single", size: null });
  });

  test("더 보기가 실패하면 보던 그림은 남고, 다시 누를 수 있다", async () => {
    stubApi({ sketches: [ok({ sketches: drawn(1, FOUR) }), down, ok({ sketches: drawn(5, FOUR) })] });
    show();
    await vi.waitFor(() => expect(cards()).toHaveLength(4));

    fireEvent.click(moreButton()!);
    expect(await screen.findByText("그림을 더 그리지 못했어요. 잠시 뒤 다시 눌러 주세요.")).toBeDefined();
    expect(cards()).toHaveLength(4);

    fireEvent.click(moreButton()!);
    await vi.waitFor(() => expect(cards()).toHaveLength(8));
    expect(screen.queryByText("그림을 더 그리지 못했어요. 잠시 뒤 다시 눌러 주세요.")).toBeNull();
  });

  test("꽃 다시 고르기를 누르면 앞 화면으로 돌아간다", () => {
    stubApi({ sketches: [never] });
    const onBack = vi.fn();
    show(roses, onBack);

    fireEvent.click(screen.getByRole("button", { name: "꽃 다시 고르기" }));

    expect(onBack).toHaveBeenCalledTimes(1);
  });
});

describe("SketchPicker: 그림을 AI 사진으로 바꾸기", () => {
  const set = (id: string) => ok({ id }, 201);
  // 네 장 가운데 앞에서 n장이 끝난 상태. making이면 다음 장을 만드는 중이다
  const ready = (id: string, n: number, making = true) =>
    ok({
      drafts: [0, 1, 2, 3].map((i) =>
        i < n
          ? { status: "done", url: `/api/drafts/${id}/${i}` }
          : { status: making && i === n ? "running" : "queued", url: null },
      ),
    });
  const four = [ok({ sketches: drawn(1, FOUR) })];
  // 그림 카드에 겹쳐 놓인 작은 사진의 주소. 아직 없으면 null
  const photoIn = (n: number) => card(n).querySelector('img[src^="/api/drafts/"]')?.getAttribute("src") ?? null;
  const photos = () => cards().map((_, i) => photoIn(i + 1));
  const WORKING = "그림을 AI 사진으로 바꾸고 있어요";
  const MADE_BY_AI = "사진은 AI가 만들었어요. 실제 꽃다발과 다를 수 있어요.";

  // 가짜 시계를 1초씩 돌린다. act는 끝날 때 화면을 다시 그리므로, 1초마다 나눠야 새로 그린 화면의 일이 이어진다
  const pass = async (seconds: number) => {
    for (let i = 0; i <= seconds; i++) {
      await act(async () => {
        await vi.advanceTimersByTimeAsync(i === 0 ? 0 : 1000);
        // 응답의 json()은 여러 번에 나눠 끝난다
        for (let j = 0; j < 5; j++) await new Promise((resolve) => setImmediate(resolve));
      });
    }
  };

  beforeEach(() => {
    // setImmediate는 진짜로 남겨 두고 settle에서 쓴다
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  test("그림과 같은 요청으로 맡기고, 2초마다 물어 끝난 장부터 사진으로 바꾼다", async () => {
    const sent = stubApi({
      sketches: four,
      drafts: [set("Ab3dE6gH9k")],
      progress: [ready("Ab3dE6gH9k", 0), ready("Ab3dE6gH9k", 1), ready("Ab3dE6gH9k", 4)],
    });
    show();
    await pass(0);
    expect(cards()).toHaveLength(4);
    expect(sent.drafts).toEqual(sent.sketches);
    expect(photos()).toEqual([null, null, null, null]);

    await pass(2);
    expect(photos()).toEqual([null, null, null, null]);
    expect(screen.getByRole("status").textContent).toBe(WORKING);

    await pass(2);
    expect(photos()).toEqual(["/api/drafts/Ab3dE6gH9k/0", null, null, null]);
    // 그림은 뒤에 그대로 있다. 사진을 받지 못해도 빈칸이 되지 않는다
    expect(card(1).querySelector('img[src^="data:"]')).not.toBeNull();

    await pass(2);
    expect(photos().every((p) => p !== null)).toBe(true);
    expect(screen.getByRole("status").textContent).toBe(MADE_BY_AI);
  });

  test("네 장이 다 끝나면 더 묻지 않는다. 만들지 못한 장은 그림으로 남는다", async () => {
    const finished = ok({
      drafts: [
        { status: "done", url: "/api/drafts/Ab3dE6gH9k/0" },
        { status: "failed", url: null },
        { status: "done", url: "/api/drafts/Ab3dE6gH9k/2" },
        { status: "done", url: "/api/drafts/Ab3dE6gH9k/3" },
      ],
    });
    const sent = stubApi({ sketches: four, drafts: [set("Ab3dE6gH9k")], progress: [finished] });
    show();
    await pass(2);
    expect(photos()).toEqual(["/api/drafts/Ab3dE6gH9k/0", null, "/api/drafts/Ab3dE6gH9k/2", "/api/drafts/Ab3dE6gH9k/3"]);
    await pass(60);
    expect(sent.asked).toHaveLength(1);
  });

  test.each([
    ["하루 몫 429", ok({ error: "draft_limit" }, 429)],
    ["서버 에러 500", ok({ error: "internal" }, 500)],
    ["아직 없는 경로 404", ok({ error: "not_found" }, 404)],
    ["닿지 않음", down],
  ])("맡기지 못하면(%s) 그림을 그대로 두고 아무 말도 하지 않는다", async (_, answer) => {
    const sent = stubApi({ sketches: four, drafts: [answer] });
    show();
    await pass(10);
    expect(cards()).toHaveLength(4);
    expect(sent.asked).toHaveLength(0);
    expect(screen.getByRole("status").textContent).toBe("");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(makeButton().disabled).toBe(false);
  });

  test("데스크톱이 꺼져 있으면 바꾸는 중이라고 하지 않고, 90초 뒤에는 그만 묻는다", async () => {
    const sent = stubApi({
      sketches: four,
      drafts: [set("Ab3dE6gH9k")],
      progress: [ready("Ab3dE6gH9k", 0, false)],
    });
    show();
    await pass(30);
    expect(screen.getByRole("status").textContent).toBe("");
    await pass(70);
    const asked = sent.asked.length;
    await pass(60);
    expect(sent.asked).toHaveLength(asked);
  });

  test("잠깐 닿지 않아도 이어서 묻는다", async () => {
    stubApi({
      sketches: four,
      drafts: [set("Ab3dE6gH9k")],
      progress: [down, down, ready("Ab3dE6gH9k", 4)],
    });
    show();
    await pass(6);
    expect(photos().every((p) => p !== null)).toBe(true);
  });

  test("화면을 떠나면 그만 묻는다", async () => {
    const sent = stubApi({
      sketches: four,
      drafts: [set("Ab3dE6gH9k")],
      progress: [ready("Ab3dE6gH9k", 0)],
    });
    const { unmount } = show();
    await pass(4);
    unmount();
    const asked = sent.asked.length;
    await pass(20);
    expect(sent.asked).toHaveLength(asked);
  });

  test("더 보기로 나온 그림도 따로 맡겨 바꾼다", async () => {
    const sent = stubApi({
      sketches: [...four, ok({ sketches: drawn(5, FOUR) })],
      drafts: [set("Ab3dE6gH9k"), set("Zz3dE6gH9k")],
      progress: [ready("Ab3dE6gH9k", 4), ready("Zz3dE6gH9k", 4)],
    });
    show();
    await pass(2);
    fireEvent.click(moreButton()!);
    await pass(2);
    expect(cards()).toHaveLength(8);
    expect(sent.drafts[1]).toEqual({ ...sent.drafts[0], skip: 4 });
    expect(photoIn(1)).toBe("/api/drafts/Ab3dE6gH9k/0");
    expect(photoIn(5)).toBe("/api/drafts/Zz3dE6gH9k/0");
  });

  test("사진으로 바뀌어도 고른 표시는 그대로고, 고른 모습의 seed로 큰 사진을 만든다", async () => {
    const sent = stubApi({
      sketches: four,
      drafts: [set("Ab3dE6gH9k")],
      progress: [ready("Ab3dE6gH9k", 4)],
    });
    show();
    await pass(0);
    fireEvent.click(card(3));
    await pass(2);
    expect(chosen()).toEqual(["모양 3"]);
    fireEvent.click(makeButton());
    expect(sent.previews).toEqual([
      { input: { shape: "one_side", size: "s", wrapping: "kraft", items: roses.items }, seed: 3 },
    ]);
  });

  test.each([
    ["사진으로 바뀐 모양을 고르면 그 사진을", 2, "/api/drafts/Ab3dE6gH9k/1"],
    ["아직 그림인 모양을 고르면 아무것도", 3, null],
  ])("%s 결과 화면에 넘긴다", async (_, n, url) => {
    stubApi({
      sketches: four,
      previews: ok({ id: "new123XYZ0", seed: n, reused: false, warnings: [], guide_url: "/x" }, 201),
      drafts: [set("Ab3dE6gH9k")],
      progress: [ready("Ab3dE6gH9k", 2)],
    });
    show();
    await pass(2);
    fireEvent.click(card(n));
    fireEvent.click(makeButton());
    await pass(0);
    expect(replace).toHaveBeenCalledWith("/p/new123XYZ0");
    expect(recallDraft("new123XYZ0")).toBe(url);
  });
});

describe("SketchPicker: 사진 만들기", () => {
  const created = ok({ id: "new123XYZ0", seed: 3, reused: false, warnings: [], guide_url: "/x" }, 201);

  test("고른 그림의 모양과 seed로 만들고 결과 화면으로 간다", async () => {
    const sent = stubApi({ sketches: [ok({ sketches: drawn(1, FOUR) })], previews: created });
    show();
    await vi.waitFor(() => expect(cards()).toHaveLength(4));

    fireEvent.click(card(3));
    fireEvent.click(makeButton());

    // replace: 결과 화면에서 뒤로 가면 모양 고르기가 아니라 꽃 고르기로 간다
    await vi.waitFor(() => expect(replace).toHaveBeenCalledWith("/p/new123XYZ0"));
    expect(sent.previews).toEqual([
      { input: { shape: "one_side", size: "s", wrapping: "kraft", items: roses.items }, seed: 3 },
    ]);
  });

  test("만드는 동안에는 버튼이 막히고 '만드는 중'으로 바뀐다", async () => {
    stubApi({ sketches: [ok({ sketches: drawn(1, FOUR) })] });
    show();
    await vi.waitFor(() => expect(cards()).toHaveLength(4));

    fireEvent.click(makeButton());

    const button = (await screen.findByRole("button", { name: "만드는 중…" })) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
  });

  // 하루 몫을 다 썼거나(429), 서버가 잘못됐거나, 닿지 않거나, 웹이 API보다 먼저 배포된 몇 분(404)
  test.each([
    ["하루 몫 429", ok({ error: "sketch_limit" }, 429)],
    ["서버 에러 500", ok({ error: "internal" }, 500)],
    ["아직 없는 경로 404", ok({ error: "not_found" }, 404)],
    ["닿지 않음", down],
  ])("그림을 그리지 못하면(%s) 알리고, 바로 사진을 만들 수 있다", async (_, answer) => {
    const sent = stubApi({ sketches: [answer], previews: created });
    show();

    expect(
      await screen.findByText("지금은 모양을 미리 보여 드릴 수 없어요. 어울리는 모양으로 바로 사진을 만들어 드릴게요."),
    ).toBeDefined();
    expect(moreButton()).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "바로 사진 만들기" }));

    // seed 없이 보내면 서버가 모양을 고른다
    await vi.waitFor(() => expect(replace).toHaveBeenCalledWith("/p/new123XYZ0"));
    expect(sent.previews).toEqual([
      { input: { shape: "round", size: "s", wrapping: "kraft", items: roses.items } },
    ]);
  });

  test("만들 수 없는 꽃다발(422)이면 이유를 문장으로 보여 주고 사진을 만들지 못하게 한다", async () => {
    stubApi({
      sketches: [ok({ errors: [{ kind: "duplicate_item", flower: "rose", color: "red" }], warnings: [] }, 422)],
    });
    show();

    expect((await screen.findByRole("alert")).textContent).toBe(
      "빨강 장미 줄이 두 개예요. 하나로 합쳐 주세요.",
    );
    expect(makeButton().disabled).toBe(true);
    expect(moreButton()).toBeNull();
  });

  test.each([
    ["하루 한도", ok({ error: "daily_limit" }, 429), "오늘 만들 수 있는 꽃다발이 다 찼어요. 내일 다시 와 주세요."],
    [
      "IP당 한도",
      ok({ error: "ip_limit" }, 429),
      "이 인터넷 연결에서 오늘 만들 수 있는 꽃다발이 다 찼어요. 내일 다시 와 주세요.",
    ],
    ["닿지 않음", down, "미리보기를 만들지 못했어요. 잠시 뒤 다시 시도해 주세요."],
  ])("사진 만들기가 실패하면(%s) 이유를 알리고 머문다", async (_, answer, message) => {
    stubApi({ sketches: [ok({ sketches: drawn(1, FOUR) })], previews: answer });
    show();
    await vi.waitFor(() => expect(cards()).toHaveLength(4));

    fireEvent.click(makeButton());

    expect((await screen.findByRole("alert")).textContent).toBe(message);
    expect(replace).not.toHaveBeenCalled();
    // 다시 누를 수 있다
    expect(makeButton().disabled).toBe(false);
  });
});

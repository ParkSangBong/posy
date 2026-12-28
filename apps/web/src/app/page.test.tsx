import { afterEach, expect, test, vi } from "vitest";
import { PassThrough } from "node:stream";
import { renderToPipeableStream } from "react-dom/server";
import Home from "./page";

// connection(): 실제로는 "요청이 올 때까지 기다린다"는 Next.js 신호. 테스트에서는 바로 넘어간다
vi.mock("next/server", () => ({ connection: async () => {} }));
// 화면 안의 Builder가 쓰는 라우터. 이 테스트에서는 이동하지 않는다
vi.mock("next/navigation", () => ({ useRouter: () => ({ replace: vi.fn() }) }));

afterEach(() => {
  vi.unstubAllGlobals();
});

// 답을 붙잡아 두는 API. answer(응답)를 부르면 기다리던 fetch가 그때 끝난다
function slowApi() {
  let answer: (response: Response) => void = () => {};
  vi.stubGlobal(
    "fetch",
    vi.fn(() => new Promise<Response>((resolve) => (answer = resolve))),
  );
  return (response: Response) => answer(response);
}

// 웹 서버처럼 첫 화면을 조각조각 보낸다. first()는 바로 나간 부분, rest()는 그 뒤에 이어 보낸 나머지다
async function send(searchParams: Record<string, string> = {}) {
  // 서버 컴포넌트에 넘길 props. Next.js가 만든 PageProps 모양(params, searchParams 모두 Promise)
  const props = { params: Promise.resolve({}), searchParams: Promise.resolve(searchParams) };
  const page = await Home(props);

  let html = "";
  const body = new PassThrough().setEncoding("utf8");
  body.on("data", (part: string) => (html += part));
  const ended = new Promise((resolve) => body.on("end", resolve));
  // onShellReady: Suspense 바깥과 fallback까지 그려져 보낼 수 있게 된 때
  // 실제로는 layout의 <body> 안에 들어간다. 맨 바깥이 Suspense면 React가 fallback을 먼저 보내지 않는다
  const { pipe } = renderToPipeableStream(<div>{page}</div>, { onShellReady: () => void pipe(body) });

  const takeSent = () => {
    const sent = html;
    html = "";
    return sent;
  };
  return {
    first: async () => {
      await vi.waitFor(() => expect(html).not.toBe(""));
      return takeSent();
    },
    rest: async () => {
      await ended;
      return takeSent();
    },
  };
}

const catalog = {
  flowers: [],
  sizes: [],
  wrappings: [{ slug: "kraft", name_ko: "크라프트", hex: "#C8A27A" }],
};

test("꽃 목록이 오기 전에 제목과 안내를 먼저 보낸다", async () => {
  // API는 한동안 쓰지 않으면 깨어나는 데 몇 초가 걸린다. 그동안 화면이 비어 있었다
  const answer = slowApi();
  const page = await send();

  const first = await page.first();
  expect(first).toContain("꽃다발 만들기</h1>");
  expect(first).toContain("사진은 AI가 만들어요");
  expect(first).toContain("꽃 목록을 불러오는 중이에요");
  expect(first).not.toContain("크라프트");

  answer(Response.json(catalog));
  const rest = await page.rest();
  expect(rest).toContain("크라프트");
  expect(rest).not.toContain("꽃 목록을 불러오는 중이에요");
});

test("다른 모양 보기로 왔으면 기다리는 동안에도 모양 고르기 제목을 보여 준다", async () => {
  slowApi();
  const first = await (await send({ from: "abc123XYZ0", step: "pick" })).first();

  expect(first).toContain("어떤 모양이 좋으세요?</h1>");
  expect(first).toContain("고른 꽃을 불러오는 중이에요");
  expect(first).not.toContain("꽃다발 만들기</h1>");
});

test("고른 꽃 없이 ?step=pick만 있으면 기다리는 동안에도 꽃 고르기 제목이다", async () => {
  slowApi();
  const first = await (await send({ step: "pick" })).first();

  expect(first).toContain("꽃다발 만들기</h1>");
});

test("API가 고장 났으면 안내를 보낸 뒤에 실패를 알린다", async () => {
  const answer = slowApi();
  const page = await send();
  await page.first();

  answer(Response.json({ error: "internal" }, { status: 500 }));
  expect(await page.rest()).toContain("꽃 목록을 불러오지 못했어요");
});

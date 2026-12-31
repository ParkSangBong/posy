import { afterEach, describe, expect, test, vi } from "vitest";
import {
  createPreview,
  createRecommend,
  createDrafts,
  drawSketches,
  estimatePrice,
  fetchCatalog,
  getDrafts,
  getPreview,
  getRecommend,
} from "./client";
import type { BouquetInput } from "./types/BouquetInput";
import type { CatalogView } from "./types/CatalogView";
import type { PreviewCreated } from "./types/PreviewCreated";
import type { PreviewView } from "./types/PreviewView";
import type { RecommendView } from "./types/RecommendView";
import type { Report } from "./types/Report";

// fetch를 가짜로 바꿔 정해 둔 응답을 돌려주고, 어떻게 불렸는지 기록한다
function stubFetch(status: number, body: unknown) {
  const fetchMock = vi.fn(async () => Response.json(body, { status }));
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

const input: BouquetInput = {
  shape: "round",
  size: "s",
  wrapping: "kraft",
  items: [{ flower: "rose", color: "red", stems: 7 }],
};

const created: PreviewCreated = {
  id: "abc123XYZ0",
  seed: 42,
  reused: false,
  warnings: [],
  guide_url: "/api/previews/abc123XYZ0/guide.png",
};

const preview: PreviewView = {
  id: "abc123XYZ0",
  seed: 42,
  input,
  created_at: "2026-12-01T07:21:05Z",
  guide_url: "/api/previews/abc123XYZ0/guide.png",
  photo: { status: "queued", url: null },
  views: [],
  price: null,
};

describe("fetchCatalog", () => {
  test("200이면 카탈로그를 돌려준다", async () => {
    const catalog: CatalogView = { flowers: [], sizes: [], wrappings: [] };
    const fetchMock = stubFetch(200, catalog);

    await expect(fetchCatalog()).resolves.toEqual({ ok: true, data: catalog });
    expect(fetchMock).toHaveBeenCalledWith("/api/catalog", undefined);
  });

  test("서버 주소를 주면 그 주소 앞에 붙여 부른다(서버 컴포넌트용)", async () => {
    const fetchMock = stubFetch(200, { flowers: [], sizes: [], wrappings: [] });

    await fetchCatalog("http://127.0.0.1:8080");
    expect(fetchMock).toHaveBeenCalledWith(
      "http://127.0.0.1:8080/api/catalog",
      undefined,
    );
  });
});

describe("createPreview", () => {
  test("입력과 seed를 JSON으로 POST한다", async () => {
    const fetchMock = stubFetch(201, created);

    await createPreview({ input, seed: 42 });
    expect(fetchMock).toHaveBeenCalledWith("/api/previews", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ input, seed: 42 }),
    });
  });

  test("201(새로 만듦)이면 결과를 돌려준다", async () => {
    stubFetch(201, created);

    await expect(createPreview({ input })).resolves.toEqual({
      ok: true,
      data: created,
    });
  });

  test("200(같은 꽃다발 다시 씀)도 성공이다", async () => {
    const reused = { ...created, reused: true };
    stubFetch(200, reused);

    await expect(createPreview({ input })).resolves.toEqual({
      ok: true,
      data: reused,
    });
  });

  test("422면 검사 결과(에러·경고)를 invalid로 돌려준다", async () => {
    const report: Report = {
      errors: [{ kind: "no_items" }],
      warnings: [{ kind: "off_season", flower: "tulip" }],
    };
    stubFetch(422, report);

    await expect(createPreview({ input })).resolves.toEqual({
      ok: false,
      error: { kind: "invalid", report },
    });
  });

  test("429면 하루 한도에 걸렸다(daily_limit)", async () => {
    stubFetch(429, { error: "daily_limit" });

    await expect(createPreview({ input })).resolves.toEqual({
      ok: false,
      error: { kind: "daily_limit" },
    });
  });

  test("429 ip_limit이면 IP당 한도에 걸렸다(ip_limit)", async () => {
    stubFetch(429, { error: "ip_limit" });

    await expect(createPreview({ input })).resolves.toEqual({
      ok: false,
      error: { kind: "ip_limit" },
    });
  });

  test("400(요청 모양이 틀림)은 예상 밖 응답이다", async () => {
    stubFetch(400, { error: "bad_request", message: "unknown field" });

    await expect(createPreview({ input })).resolves.toEqual({
      ok: false,
      error: { kind: "unexpected", status: 400 },
    });
  });
});

describe("비밀 헤더 (서버 컴포넌트)", () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  test("서버 주소로 부르면 비밀 헤더를 붙인다", async () => {
    vi.stubEnv("POSY_PROXY_SECRET", "s3cret");
    const fetchMock = stubFetch(200, { flowers: [], sizes: [], wrappings: [] });

    await fetchCatalog("http://127.0.0.1:8080");
    expect(fetchMock).toHaveBeenCalledWith("http://127.0.0.1:8080/api/catalog", {
      headers: { "x-posy-proxy-secret": "s3cret" },
    });
  });

  test("브라우저 호출(같은 주소)에는 붙이지 않는다 (proxy가 붙인다)", async () => {
    vi.stubEnv("POSY_PROXY_SECRET", "s3cret");
    const fetchMock = stubFetch(200, { flowers: [], sizes: [], wrappings: [] });

    await fetchCatalog();
    expect(fetchMock).toHaveBeenCalledWith("/api/catalog", undefined);
  });

  test("서버 호출에서 원래 헤더(Content-Type 등)는 그대로 두고 더한다", async () => {
    vi.stubEnv("POSY_PROXY_SECRET", "s3cret");
    const fetchMock = stubFetch(201, created);

    await createPreview({ input }, "http://127.0.0.1:8080");
    expect(fetchMock).toHaveBeenCalledWith(
      "http://127.0.0.1:8080/api/previews",
      expect.objectContaining({
        method: "POST",
        headers: { "Content-Type": "application/json", "x-posy-proxy-secret": "s3cret" },
      }),
    );
  });
});

describe("estimatePrice", () => {
  test("고르는 중인 입력을 JSON으로 POST하고, 취소 신호를 넘긴다", async () => {
    const fetchMock = stubFetch(200, { price: { min_won: 34000, max_won: 55000 } });
    const signal = new AbortController().signal;

    await expect(estimatePrice(input, signal)).resolves.toEqual({
      ok: true,
      data: { price: { min_won: 34000, max_won: 55000 } },
    });
    expect(fetchMock).toHaveBeenCalledWith("/api/price", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ input }),
      signal,
    });
  });

  test("422면 invalid로 돌려준다(throw하지 않는다)", async () => {
    const report: Report = {
      errors: [{ kind: "unknown_color", flower: "rose", color: "blue" }],
      warnings: [],
    };
    stubFetch(422, report);

    await expect(estimatePrice(input)).resolves.toEqual({
      ok: false,
      error: { kind: "invalid", report },
    });
  });
});

describe("drawSketches", () => {
  test("고른 꽃, 난수의 시작 값, 이미 본 그림 수를 POST하고 그림을 돌려준다", async () => {
    const sketches = [{ shape: "natural", seed: 3, image: "data:image/png;base64,AA==" }];
    const fetchMock = stubFetch(200, { sketches });
    const signal = new AbortController().signal;

    await expect(drawSketches({ input, start: 9, skip: 4 }, signal)).resolves.toEqual({
      ok: true,
      data: { sketches },
    });
    expect(fetchMock).toHaveBeenCalledWith("/api/sketches", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ input, start: 9, skip: 4 }),
      signal,
    });
  });
});

describe("createDrafts, getDrafts", () => {
  test("그림을 받을 때와 같은 본문을 POST하고 묶음 번호를 돌려준다", async () => {
    const fetchMock = stubFetch(201, { id: "Ab3dE6gH9k" });
    const signal = new AbortController().signal;

    await expect(createDrafts({ input, start: 9, skip: 4 }, signal)).resolves.toEqual({
      ok: true,
      data: { id: "Ab3dE6gH9k" },
    });
    expect(fetchMock).toHaveBeenCalledWith("/api/drafts", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ input, start: 9, skip: 4 }),
      signal,
    });
  });

  test("묶음 번호로 끝난 사진을 묻는다", async () => {
    const drafts = [{ status: "done", url: "/api/drafts/Ab3dE6gH9k/0" }];
    const fetchMock = stubFetch(200, { drafts });
    const signal = new AbortController().signal;

    await expect(getDrafts("Ab3dE6gH9k", signal)).resolves.toEqual({ ok: true, data: { drafts } });
    expect(fetchMock).toHaveBeenCalledWith("/api/drafts/Ab3dE6gH9k", { signal });
  });
});

describe("getPreview", () => {
  test("200이면 미리보기를 돌려준다", async () => {
    const fetchMock = stubFetch(200, preview);

    await expect(getPreview("abc123XYZ0")).resolves.toEqual({
      ok: true,
      data: preview,
    });
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/previews/abc123XYZ0",
      undefined,
    );
  });

  test("404면 not_found를 돌려준다", async () => {
    stubFetch(404, { error: "not_found" });

    await expect(getPreview("nope")).resolves.toEqual({
      ok: false,
      error: { kind: "not_found" },
    });
  });

  test("id에 경로 문자(/ ? #)가 있어도 다른 경로로 새지 않게 인코딩한다", async () => {
    const fetchMock = stubFetch(404, { error: "not_found" });

    await getPreview("../catalog?x#y");
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/previews/..%2Fcatalog%3Fx%23y",
      undefined,
    );
  });

  test("500이면 예상 밖 응답과 상태 코드를 돌려준다", async () => {
    stubFetch(500, { error: "internal" });

    await expect(getPreview("abc123XYZ0")).resolves.toEqual({
      ok: false,
      error: { kind: "unexpected", status: 500 },
    });
  });
});

test("서버에 닿지 않으면(fetch 실패) network를 돌려준다", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => {
      throw new TypeError("fetch failed");
    }),
  );

  await expect(fetchCatalog()).resolves.toEqual({
    ok: false,
    error: { kind: "network" },
  });
});

const recommendView: RecommendView = {
  id: "Rc3dE6gH9k",
  status: "done",
  recommendation: { input, reason: "빨간 장미로 골랐어요", price: { min_won: 17000, max_won: 29000 } },
};

describe("createRecommend", () => {
  test("문장을 JSON으로 POST하고 작업 id를 돌려준다", async () => {
    const fetchMock = stubFetch(201, { id: "Rc3dE6gH9k" });

    await expect(createRecommend("엄마 생신, 3만 원 안쪽")).resolves.toEqual({
      ok: true,
      data: { id: "Rc3dE6gH9k" },
    });
    expect(fetchMock).toHaveBeenCalledWith("/api/recommend", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ request: "엄마 생신, 3만 원 안쪽" }),
    });
  });

  test("429 ip_limit이면 하루 한도에 걸렸다", async () => {
    stubFetch(429, { error: "ip_limit" });

    await expect(createRecommend("장미")).resolves.toEqual({
      ok: false,
      error: { kind: "ip_limit" },
    });
  });
});

describe("getRecommend", () => {
  test("200이면 상태와 추천을 돌려준다", async () => {
    const fetchMock = stubFetch(200, recommendView);

    await expect(getRecommend("Rc3dE6gH9k")).resolves.toEqual({ ok: true, data: recommendView });
    expect(fetchMock).toHaveBeenCalledWith("/api/recommend/Rc3dE6gH9k", undefined);
  });

  test("id에 경로 문자가 있어도 인코딩한다", async () => {
    const fetchMock = stubFetch(404, { error: "not_found" });

    await expect(getRecommend("a/b?c")).resolves.toEqual({ ok: false, error: { kind: "not_found" } });
    expect(fetchMock).toHaveBeenCalledWith("/api/recommend/a%2Fb%3Fc", undefined);
  });
});

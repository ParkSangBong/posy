// posy API를 부르는 함수. 응답 타입은 Rust에서 생성한 ./types를 쓴다.
// 실패도 throw하지 않고 값으로 돌려줘서, 화면이 kind별로 나눠 처리하게 한다.
import type { CatalogView } from "./types/CatalogView";
import type { CreatePreviewRequest } from "./types/CreatePreviewRequest";
import type { DraftsCreated } from "./types/DraftsCreated";
import type { DraftsView } from "./types/DraftsView";
import type { PreviewCreated } from "./types/PreviewCreated";
import type { PreviewView } from "./types/PreviewView";
import type { BouquetInput } from "./types/BouquetInput";
import type { PriceEstimate } from "./types/PriceEstimate";
import type { RecommendCreated } from "./types/RecommendCreated";
import type { RecommendView } from "./types/RecommendView";
import type { Report } from "./types/Report";
import type { SketchesRequest } from "./types/SketchesRequest";
import type { SketchesView } from "./types/SketchesView";
import { PROXY_SECRET_HEADER } from "./proxyHeaders";

export type ApiFailure =
  /** 422: 꽃다발을 만들 수 없다(사용자가 고칠 일). 에러와 경고를 함께 담는다 */
  | { kind: "invalid"; report: Report }
  | { kind: "not_found" }
  /** 429: 최근 24시간 새 미리보기 한도를 넘었다 */
  | { kind: "daily_limit" }
  /** 429: 이 IP(인터넷 연결)의 최근 24시간 새 미리보기 한도를 넘었다 */
  | { kind: "ip_limit" }
  /** 서버에 닿지 않았다(API 꺼짐, 인터넷 끊김) */
  | { kind: "network" }
  /** 그 밖의 상태 코드(400, 500 등). 웹이나 서버의 버그다 */
  | { kind: "unexpected"; status: number };

export type ApiResult<T> = { ok: true; data: T } | { ok: false; error: ApiFailure };

// base: 브라우저에서는 ""(같은 주소, rewrites가 API로 넘긴다).
// 서버 컴포넌트에서는 rewrites를 거치지 않으니 API 주소를 넘긴다
async function request<T>(
  base: string,
  path: string,
  init?: RequestInit,
): Promise<ApiResult<T>> {
  // 서버 컴포넌트는 proxy.ts를 거치지 않고 API를 바로 부르므로 비밀 헤더를 여기서 붙인다(ADR-0011).
  // POSY_PROXY_SECRET은 NEXT_PUBLIC_이 아니라 브라우저 번들에는 값이 들어가지 않는다
  const secret = process.env.POSY_PROXY_SECRET;
  if (base && secret) {
    init = { ...init, headers: { ...init?.headers, [PROXY_SECRET_HEADER]: secret } };
  }
  let response: Response;
  try {
    response = await fetch(`${base}${path}`, init);
  } catch {
    return { ok: false, error: { kind: "network" } };
  }
  if (response.ok) {
    return { ok: true, data: (await response.json()) as T };
  }
  if (response.status === 422) {
    return {
      ok: false,
      error: { kind: "invalid", report: (await response.json()) as Report },
    };
  }
  if (response.status === 429) {
    const body = (await response.json().catch(() => null)) as { error?: string } | null;
    return {
      ok: false,
      error: { kind: body?.error === "ip_limit" ? "ip_limit" : "daily_limit" },
    };
  }
  if (response.status === 404) {
    return { ok: false, error: { kind: "not_found" } };
  }
  return { ok: false, error: { kind: "unexpected", status: response.status } };
}

export function fetchCatalog(base = ""): Promise<ApiResult<CatalogView>> {
  return request(base, "/api/catalog");
}

/** 201(새로 만듦)과 200(같은 꽃다발 다시 씀) 모두 성공이다. 구분은 data.reused */
export function createPreview(
  body: CreatePreviewRequest,
  base = "",
): Promise<ApiResult<PreviewCreated>> {
  return request(base, "/api/previews", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
}

export function getPreview(
  id: string,
  base = "",
): Promise<ApiResult<PreviewView>> {
  return request(base, `/api/previews/${encodeURIComponent(id)}`);
}

/** 고르는 중인 꽃다발의 예상 가격. signal로 앞 요청을 취소할 수 있다(취소되면 network 실패가 된다) */
export function estimatePrice(
  input: BouquetInput,
  signal?: AbortSignal,
): Promise<ApiResult<PriceEstimate>> {
  return request("", "/api/price", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ input }),
    signal,
  });
}

/** 고른 꽃을 여러 모양으로 그린 작은 그림. 서버가 아무것도 저장하지 않고, 하루 몫이 다 차면 실패(429)한다 */
export function drawSketches(
  body: SketchesRequest,
  signal?: AbortSignal,
): Promise<ApiResult<SketchesView>> {
  return request("", "/api/sketches", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal,
  });
}

/** 같은 요청으로 그린 그림들을 작은 AI 사진으로 바꿔 달라고 맡긴다. 하루 몫이 다 차면 실패(429)한다 */
export function createDrafts(
  body: SketchesRequest,
  signal?: AbortSignal,
): Promise<ApiResult<DraftsCreated>> {
  return request("", "/api/drafts", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal,
  });
}

/** 끝난 작은 사진을 묻는다. 서버는 이렇게 묻는 동안만 남은 사진을 만든다(화면을 떠나면 멈춘다) */
export function getDrafts(id: string, signal?: AbortSignal): Promise<ApiResult<DraftsView>> {
  return request("", `/api/drafts/${encodeURIComponent(id)}`, { signal });
}

/** 한 문장 추천 요청. 201이면 작업 id. 하루 30번을 넘으면 ip_limit */
export function createRecommend(text: string): Promise<ApiResult<RecommendCreated>> {
  return request("", "/api/recommend", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ request: text }),
  });
}

/** 추천 작업 상태와 결과. queued·running이면 조금 뒤 다시 묻는다 */
export function getRecommend(id: string): Promise<ApiResult<RecommendView>> {
  return request("", `/api/recommend/${encodeURIComponent(id)}`);
}

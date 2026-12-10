// /api 요청을 API(Cloud Run)로 넘기기 전에 헤더를 붙인다(ADR-0011).
// - x-posy-proxy-secret: 웹 서버만 아는 비밀값. API는 이것이 맞는 요청만 받는다(Cloud Run 직접 호출 차단)
// - x-posy-client-ip: 사용자 IP. API는 이것으로 IP당 새 미리보기 한도를 센다
// 브라우저가 같은 이름의 헤더를 지어 보내도 여기서 지우고 다시 쓴다.
// 실제 주소 넘기기는 next.config.ts의 rewrites가 한다. proxy는 그보다 먼저 돌며 요청 헤더만 바꾼다.
import { NextResponse, type NextRequest } from "next/server";
import { CLIENT_IP_HEADER, PROXY_SECRET_HEADER } from "./api/proxyHeaders";

export { CLIENT_IP_HEADER, PROXY_SECRET_HEADER };

/** 사용자 IP. x-forwarded-for의 첫 값(뒤는 거쳐 온 프록시), 없으면 x-real-ip */
export function clientIp(headers: Headers): string | null {
  const forwarded = headers.get("x-forwarded-for")?.split(",")[0]?.trim();
  if (forwarded) return forwarded;
  return headers.get("x-real-ip")?.trim() || null;
}

/** API로 넘길 요청 헤더. 들어온 헤더는 바꾸지 않고 복사본을 돌려준다 */
export function apiRequestHeaders(incoming: Headers, secret: string | undefined): Headers {
  const headers = new Headers(incoming);
  headers.delete(PROXY_SECRET_HEADER);
  headers.delete(CLIENT_IP_HEADER);
  if (secret) headers.set(PROXY_SECRET_HEADER, secret);
  const ip = clientIp(incoming);
  if (ip) headers.set(CLIENT_IP_HEADER, ip);
  return headers;
}

export function proxy(request: NextRequest) {
  return NextResponse.next({
    // POSY_PROXY_SECRET: Vercel 환경 변수(서버 전용). 없으면(로컬 개발) 비밀 헤더를 붙이지 않는다
    request: { headers: apiRequestHeaders(request.headers, process.env.POSY_PROXY_SECRET) },
  });
}

export const config = { matcher: "/api/:path*" };

import { describe, expect, test } from "vitest";
import {
  CLIENT_IP_HEADER,
  PROXY_SECRET_HEADER,
  apiRequestHeaders,
  clientIp,
  config,
} from "./proxy";

describe("clientIp", () => {
  test("x-forwarded-for의 첫 IP를 쓴다 (뒤는 거쳐 온 프록시)", () => {
    const h = new Headers({ "x-forwarded-for": " 203.0.113.7 , 10.0.0.1" });
    expect(clientIp(h)).toBe("203.0.113.7");
  });

  test("x-forwarded-for가 없으면 x-real-ip를 쓴다", () => {
    expect(clientIp(new Headers({ "x-real-ip": "198.51.100.9" }))).toBe("198.51.100.9");
  });

  test("둘 다 없거나 비었으면 null", () => {
    expect(clientIp(new Headers())).toBeNull();
    expect(clientIp(new Headers({ "x-forwarded-for": " , " }))).toBeNull();
  });
});

describe("apiRequestHeaders", () => {
  test("비밀값과 사용자 IP를 붙이고 다른 헤더는 그대로 둔다", () => {
    const h = apiRequestHeaders(
      new Headers({ "x-forwarded-for": "203.0.113.7", "content-type": "application/json" }),
      "s3cret",
    );
    expect(h.get(PROXY_SECRET_HEADER)).toBe("s3cret");
    expect(h.get(CLIENT_IP_HEADER)).toBe("203.0.113.7");
    expect(h.get("content-type")).toBe("application/json");
  });

  test("브라우저가 지어 보낸 x-posy-* 헤더는 덮어쓴다", () => {
    const h = apiRequestHeaders(
      new Headers({
        "x-forwarded-for": "203.0.113.7",
        [PROXY_SECRET_HEADER]: "guess",
        [CLIENT_IP_HEADER]: "1.2.3.4",
      }),
      "s3cret",
    );
    expect(h.get(PROXY_SECRET_HEADER)).toBe("s3cret");
    expect(h.get(CLIENT_IP_HEADER)).toBe("203.0.113.7");
  });

  test("IP를 모르면 지어 보낸 IP 헤더를 지우기만 한다", () => {
    const h = apiRequestHeaders(new Headers({ [CLIENT_IP_HEADER]: "1.2.3.4" }), "s3cret");
    expect(h.has(CLIENT_IP_HEADER)).toBe(false);
  });

  test("비밀값이 없으면(로컬 개발) 비밀 헤더를 붙이지 않고, 지어 보낸 것도 지운다", () => {
    const h = apiRequestHeaders(new Headers({ [PROXY_SECRET_HEADER]: "guess" }), undefined);
    expect(h.has(PROXY_SECRET_HEADER)).toBe(false);
  });

  test("들어온 헤더 객체는 바꾸지 않는다", () => {
    const incoming = new Headers({ "x-forwarded-for": "203.0.113.7" });
    apiRequestHeaders(incoming, "s3cret");
    expect(incoming.has(PROXY_SECRET_HEADER)).toBe(false);
  });
});

test("proxy는 /api 요청에만 걸린다", () => {
  expect(config.matcher).toBe("/api/:path*");
});

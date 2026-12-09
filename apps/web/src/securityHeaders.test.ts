import { describe, expect, test } from "vitest";
import { securityHeaders } from "./securityHeaders";

// 헤더 목록에서 이름으로 값을 찾는다. 없으면 undefined
function header(isDev: boolean, key: string): string | undefined {
  return securityHeaders(isDev).find((h) => h.key === key)?.value;
}

// CSP를 지시어 이름 → 값 목록으로 나눈다. 예: "script-src 'self'" → { "script-src": ["'self'"] }
function csp(isDev: boolean): Record<string, string[]> {
  const value = header(isDev, "Content-Security-Policy") ?? "";
  return Object.fromEntries(
    value
      .split(";")
      .map((part) => part.trim().split(/\s+/))
      .filter(([name]) => name)
      .map(([name, ...sources]) => [name, sources]),
  );
}

describe("securityHeaders", () => {
  test("운영에서 다섯 가지 보안 헤더를 모두 건다", () => {
    expect(header(false, "Content-Security-Policy")).toBeDefined();
    expect(header(false, "X-Frame-Options")).toBe("DENY");
    expect(header(false, "X-Content-Type-Options")).toBe("nosniff");
    expect(header(false, "Referrer-Policy")).toBe("strict-origin-when-cross-origin");
    expect(header(false, "Permissions-Policy")).toBe("camera=(), microphone=(), geolocation=()");
  });

  test("CSP는 끼워 넣기, 플러그인, base 바꾸기, 외부로 폼 보내기를 막는다", () => {
    const policy = csp(false);
    expect(policy["frame-ancestors"]).toEqual(["'none'"]);
    expect(policy["object-src"]).toEqual(["'none'"]);
    expect(policy["base-uri"]).toEqual(["'self'"]);
    expect(policy["form-action"]).toEqual(["'self'"]);
    expect(policy["default-src"]).toEqual(["'self'"]);
  });

  test("운영 CSP의 script-src는 같은 주소와 인라인만 허용하고 eval은 허용하지 않는다", () => {
    expect(csp(false)["script-src"]).toEqual(["'self'", "'unsafe-inline'"]);
  });

  test("개발 CSP의 script-src는 next dev가 쓰는 eval도 허용한다", () => {
    expect(csp(true)["script-src"]).toEqual(["'self'", "'unsafe-inline'", "'unsafe-eval'"]);
  });

  test("CSP 어디에도 외부 주소나 와일드카드가 없다 (운영·개발 모두)", () => {
    for (const isDev of [false, true]) {
      const sources = Object.values(csp(isDev)).flat();
      for (const source of sources) {
        expect(source).not.toMatch(/^(https?:|\*)|:\/\//);
      }
    }
  });
});

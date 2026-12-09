import { describe, expect, test } from "vitest";
import nextConfig from "./next.config";
import { securityHeaders } from "./src/securityHeaders";

describe("next.config", () => {
  test("모든 경로에 운영 보안 헤더를 건다 (테스트 환경은 개발이 아니다)", async () => {
    const rules = await nextConfig.headers!();
    expect(rules).toEqual([{ source: "/(.*)", headers: securityHeaders(false) }]);
  });

  test("X-Powered-By 헤더로 프레임워크를 알려 주지 않는다", () => {
    expect(nextConfig.poweredByHeader).toBe(false);
  });
});

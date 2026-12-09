import type { NextConfig } from "next";
import { API_URL } from "./src/api/apiUrl";
import { securityHeaders } from "./src/securityHeaders";

const nextConfig: NextConfig = {
  // x-powered-by: Next.js 헤더로 프레임워크를 알려 주지 않는다
  poweredByHeader: false,
  // 모든 응답에 보안 헤더를 건다(ADR-0010). next dev에서만 'unsafe-eval'을 더한다
  headers() {
    const isDev = process.env.NODE_ENV === "development";
    return [{ source: "/(.*)", headers: securityHeaders(isDev) }];
  },
  // 브라우저는 웹과 같은 주소의 /api/*를 부르고, 웹 서버가 API로 넘긴다(CORS 불필요)
  rewrites() {
    return [{ source: "/api/:path*", destination: `${API_URL}/api/:path*` }];
  },
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
};

export default nextConfig;

import type { NextConfig } from "next";

// 웹 서버가 /api/* 요청을 넘겨줄 Rust API 주소. 배포 때는 환경 변수로 바꾼다
const apiUrl = process.env.API_URL ?? "http://127.0.0.1:8080";

const nextConfig: NextConfig = {
  // 브라우저는 웹과 같은 주소의 /api/*를 부르고, 웹 서버가 API로 넘긴다(CORS 불필요)
  rewrites() {
    return [{ source: "/api/:path*", destination: `${apiUrl}/api/:path*` }];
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

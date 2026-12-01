import type { NextConfig } from "next";
import { API_URL } from "./src/api/apiUrl";

const nextConfig: NextConfig = {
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

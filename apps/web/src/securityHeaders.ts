// 모든 응답에 거는 보안 헤더. 결정과 대안은 docs/adr/0010-security-headers.md
// Next.js headers()가 받는 { key, value } 모양으로 돌려준다.
export function securityHeaders(isDev: boolean): { key: string; value: string }[] {
  // Next가 페이지에 인라인 스크립트를 넣어 'unsafe-inline'이 필요하다(nonce 대신, ADR-0010).
  // 개발 서버(next dev)는 eval도 쓴다. 운영에는 넣지 않는다.
  const scriptSrc = ["'self'", "'unsafe-inline'", ...(isDev ? ["'unsafe-eval'"] : [])];
  const csp = [
    "default-src 'self'",
    `script-src ${scriptSrc.join(" ")}`,
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data: blob:",
    "font-src 'self'",
    "connect-src 'self'",
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'self'",
    "frame-ancestors 'none'",
  ].join("; ");

  return [
    { key: "Content-Security-Policy", value: csp },
    // frame-ancestors를 모르는 오래된 브라우저용
    { key: "X-Frame-Options", value: "DENY" },
    { key: "X-Content-Type-Options", value: "nosniff" },
    { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
    { key: "Permissions-Policy", value: "camera=(), microphone=(), geolocation=()" },
  ];
}

// 웹 서버가 API로 넘기는 헤더 이름(ADR-0011). proxy.ts(next/server)와 client.ts(브라우저에서도 쓴다)가 함께 쓰려고 따로 둔다
export const PROXY_SECRET_HEADER = "x-posy-proxy-secret";
export const CLIENT_IP_HEADER = "x-posy-client-ip";

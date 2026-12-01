// Rust API 주소. 웹 서버(rewrites, 서버 컴포넌트)만 쓴다. 배포 때는 환경 변수로 바꾼다
export const API_URL = process.env.API_URL ?? "http://127.0.0.1:8080";

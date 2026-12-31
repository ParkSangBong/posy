import { expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import PrivacyPage, { metadata } from "./page";

test("제목은 개인정보처리방침이다", () => {
  render(<PrivacyPage />);

  expect(screen.getByRole("heading", { level: 1, name: "개인정보처리방침" })).toBeDefined();
  expect(metadata.title).toBe("개인정보처리방침");
});

test("법에서 정한 항목을 모두 소제목으로 둔다", () => {
  render(<PrivacyPage />);

  const headings = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  expect(headings).toEqual([
    "1. 처리하는 정보와 목적",
    "2. 보유 기간과 파기",
    "3. 제3자 제공",
    "4. 처리 위탁과 국외 이전",
    "5. 쿠키",
    "6. AI 사진과 추천",
    "7. 이용자의 권리",
    "8. 안전성 확보 조치",
    "9. 개인정보 보호책임자",
    "10. 시행일과 변경",
  ]);
});

test("IP는 24시간, 접속 기록은 Vercel 1시간·Google Cloud 30일 보관한다고 적는다", () => {
  render(<PrivacyPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("24시간");
  expect(text).toContain("1시간");
  expect(text).toContain("30일");
});

test("위탁·국외 이전 표에 Vercel, Google, Neon과 나라가 있다", () => {
  render(<PrivacyPage />);

  const rows = screen.getAllByRole("row").map((r) => r.textContent ?? "");
  expect(rows.some((r) => r.includes("Vercel") && r.includes("미국"))).toBe(true);
  expect(rows.some((r) => r.includes("Google") && r.includes("서울"))).toBe(true);
  expect(rows.some((r) => r.includes("Neon") && r.includes("싱가포르"))).toBe(true);
});

test("모양을 AI 사진으로 볼 때도 IP로 횟수를 세지만 저장하지 않는다고 적는다", () => {
  render(<PrivacyPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("모양을 AI 사진으로 보거나");
  expect(text).toContain("모양을 AI 사진으로 볼 때 센 IP 주소: 데이터베이스에 저장하지 않고");
});

test("쿠키를 쓰지 않고, 브라우저 탭에 잠깐 두는 것은 고른 작은 사진의 주소뿐이라고 적는다", () => {
  render(<PrivacyPage />);

  expect(document.body.textContent).toContain("쿠키를 쓰지 않습니다");
  expect(document.body.textContent).toContain("작은 사진의 주소를 브라우저 탭에 잠깐");
});

test("보호책임자는 posy 운영자이고 메일 링크로 연락할 수 있다", () => {
  render(<PrivacyPage />);

  expect(document.body.textContent).toContain("posy 운영자");
  const mail = screen.getByRole("link", { name: /@/ });
  expect(mail.getAttribute("href")).toMatch(/^mailto:.+@.+/);
});

test("지워 달라고 하면 지우되, 백업에는 최대 30일 남고 지운 기록은 남긴다고 적는다", () => {
  render(<PrivacyPage />);

  const item = screen
    .getAllByRole("listitem")
    .map((li) => li.textContent ?? "")
    .find((t) => t.includes("공유 링크를 보내 요청하면 지웁니다"));
  expect(item).toBeDefined();
  expect(item).toContain("백업");
  expect(item).toContain("최대 30일");
  expect(item).toContain("지웠다는 기록");
  expect(item).toContain("사본");
});

test("한 문장 추천 문장은 7일 뒤 지우고, 이름이나 연락처는 쓰지 말라고 적는다", () => {
  render(<PrivacyPage />);
  const items = screen.getAllByRole("listitem").map((li) => li.textContent ?? "");

  expect(items.some((t) => t.includes("한 문장 추천에 쓴 문장") && t.includes("7일"))).toBe(true);
  expect(items.some((t) => t.includes("한 문장 추천에 쓴 문장") && t.includes("이름이나 연락처"))).toBe(true);
});

test("추천 문장도 개인 컴퓨터로 보내되 IP는 보내지 않는다고 적는다", () => {
  render(<PrivacyPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("고른 꽃다발 정보와 추천 문장만 보내고 IP 주소는 보내지 않습니다");
});

test("위탁 표의 Neon 줄에 추천 문장과 7일이 있다", () => {
  render(<PrivacyPage />);
  const neon = screen.getAllByRole("row").map((r) => r.textContent ?? "").find((r) => r.includes("Neon"));

  expect(neon).toContain("추천 문장");
  expect(neon).toContain("7일");
});

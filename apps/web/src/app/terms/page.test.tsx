import { expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import TermsPage, { metadata } from "./page";

test("제목은 이용 안내다", () => {
  render(<TermsPage />);

  expect(screen.getByRole("heading", { level: 1, name: "이용 안내" })).toBeDefined();
  expect(metadata.title).toBe("이용 안내");
});

test("필요한 항목을 소제목으로 둔다", () => {
  render(<TermsPage />);

  const headings = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  expect(headings).toEqual([
    "1. posy는 어떤 서비스인가요",
    "2. AI로 만든 사진",
    "3. 만든 이미지 쓰기",
    "4. 공유 링크",
    "5. 하지 말아 주세요",
    "6. 서비스가 멈출 수 있어요",
    "7. 책임의 범위",
    "8. 문의",
    "9. 시행일과 변경",
  ]);
});

test("AI 사진이 실제와 다를 수 있고 저장 파일에 AI 표시가 붙는다고 알린다", () => {
  render(<TermsPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("실제 꽃다발과 다를 수 있");
  expect(text).toContain("posy · AI 생성");
});

test("예상 가격은 어림값이라 실제 가격과 다를 수 있다고 알린다", () => {
  render(<TermsPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("어림한 값");
  expect(text).toContain("실제 가격과 다를 수 있");
  expect(text).toContain("고르는 화면과 결과 화면의 예상 가격");
});

test("개인정보처리방침과 문의 메일로 이어진다", () => {
  render(<TermsPage />);

  expect(screen.getByRole("link", { name: "개인정보처리방침" }).getAttribute("href")).toBe("/privacy");
  expect(screen.getByRole("link", { name: /@/ }).getAttribute("href")).toMatch(/^mailto:.+@.+/);
});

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
    "3. 한 문장 추천",
    "4. 만든 이미지 쓰기",
    "5. 공유 링크",
    "6. 하지 말아 주세요",
    "7. 서비스가 멈출 수 있어요",
    "8. 책임의 범위",
    "9. 문의",
    "10. 시행일과 변경",
  ]);
});

test("AI 사진이 실제와 다를 수 있고 저장 파일에 AI 표시가 붙는다고 알린다", () => {
  render(<TermsPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("실제 꽃다발과 다를 수 있");
  expect(text).toContain("posy · AI 생성");
});

test("정면과 옆에서 본 사진을 어느 AI가 만드는지 알린다", () => {
  // 정면은 FLUX 3, 각도는 Qwen이 만든다(ADR-0025). FLUX의 사용 조건은 AI가 만들었다는 표시를 요구한다
  render(<TermsPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("정면 사진은 AI(FLUX 3 Image Klein)가");
  expect(text).toContain("옆에서 본 사진은 AI(Qwen-Image-Edit)가");
});

test("모양 고르는 화면의 작은 사진도 AI가 만들고 하루 한도가 있다고 알린다", () => {
  render(<TermsPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("모양을 고르는 화면의 작은 사진도 같은 AI(FLUX 3 Image Klein)가");
  expect(text).toContain("하루에 사진으로 볼 수 있는 횟수에는 한도가 있");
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

test("한 문장 추천은 AI가 고르고 문장과 다르거나 예산을 넘을 수 있다고 알린다", () => {
  render(<TermsPage />);
  const text = document.body.textContent ?? "";

  expect(text).toContain("AI(Qwen3-VL)가 카탈로그에서 꽃다발을 골라");
  expect(text).toContain("문장과 다른 꽃다발이 나오거나 예산을 넘을 수 있으니");
});

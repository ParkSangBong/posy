import { expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import { BuilderSkeleton } from "./BuilderSkeleton";

test("꽃 목록을 기다리는 동안 고르는 화면과 같은 제목과 안내를 보여 준다", () => {
  render(<BuilderSkeleton picking={false} />);

  expect(screen.getByRole("heading", { level: 1, name: "꽃다발 만들기" })).toBeDefined();
  expect(screen.getByText(/사진은 AI가 만들어요/)).toBeDefined();
  expect(screen.getByRole("status").textContent).toContain("꽃 목록을 불러오는 중이에요");
});

test("모양 고르기부터 열릴 때는 그 화면의 제목을 보여 준다", () => {
  render(<BuilderSkeleton picking />);

  expect(screen.getByRole("heading", { level: 1, name: "어떤 모양이 좋으세요?" })).toBeDefined();
  expect(screen.queryByText("꽃다발 만들기")).toBeNull();
  expect(screen.getByRole("status").textContent).toContain("고른 꽃을 불러오는 중이에요");
});

import { expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import { Notice } from "./Notice";

test("공지 문장이 있으면 화면 맨 위 배너로 보여 준다", () => {
  render(<Notice text="이번 달 사용량이 다 차서 1월 1일까지 쉬어요." />);

  expect(screen.getByRole("complementary", { name: "공지" }).textContent).toBe(
    "이번 달 사용량이 다 차서 1월 1일까지 쉬어요.",
  );
});

test("공지가 없거나 빈칸이면 배너가 없다", () => {
  for (const text of [undefined, "", "   "]) {
    const { unmount } = render(<Notice text={text} />);
    expect(screen.queryByRole("complementary")).toBeNull();
    unmount();
  }
});

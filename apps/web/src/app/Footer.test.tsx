import { expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import { Footer } from "./Footer";

test("모든 화면 아래에 이용 안내와 개인정보처리방침 링크를 둔다", () => {
  render(<Footer />);

  expect(screen.getByRole("link", { name: "이용 안내" }).getAttribute("href")).toBe("/terms");
  expect(screen.getByRole("link", { name: "개인정보처리방침" }).getAttribute("href")).toBe("/privacy");
});

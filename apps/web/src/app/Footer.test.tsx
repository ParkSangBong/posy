import { expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import { Footer } from "./Footer";

test("모든 화면 아래에 개인정보처리방침 링크를 둔다", () => {
  render(<Footer />);

  const link = screen.getByRole("link", { name: "개인정보처리방침" });
  expect(link.getAttribute("href")).toBe("/privacy");
});

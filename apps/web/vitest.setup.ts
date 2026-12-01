// 테스트마다 그린 화면을 지운다. Testing Library는 전역 afterEach가 있을 때만 스스로 지우는데,
// Vitest는 globals를 켜지 않으면 전역 afterEach가 없어서 직접 등록한다
import { afterEach } from "vitest";
import { cleanup } from "@testing-library/react";

afterEach(() => {
  cleanup();
});

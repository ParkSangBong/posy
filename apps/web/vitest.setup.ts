// 테스트마다 그린 화면을 지운다. Testing Library는 전역 afterEach가 있을 때만 스스로 지우는데,
// Vitest는 globals를 켜지 않으면 전역 afterEach가 없어서 직접 등록한다
import { afterEach } from "vitest";
import { cleanup } from "@testing-library/react";

afterEach(() => {
  cleanup();
});

// jsdom에는 <dialog>의 showModal()/close()가 없다. 브라우저처럼 open 속성만 켜고 끈다
HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};

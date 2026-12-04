import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { PhotoView } from "@/api/types/PhotoView";
import { usePhotoStatus } from "./usePhotoStatus";

// 응답을 차례로 돌려주는 가짜 fetch. 다 쓰면 마지막 응답을 계속 준다
function stubPhotos(...photos: (PhotoView | "network")[]) {
  let call = 0;
  const fetchMock = vi.fn(async () => {
    const photo = photos[Math.min(call++, photos.length - 1)];
    if (photo === "network") throw new TypeError("fetch failed");
    return Response.json({ id: "abc", photo }, { status: 200 });
  });
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

const queued: PhotoView = { status: "queued", url: null };
const running: PhotoView = { status: "running", url: null };
const done: PhotoView = { status: "done", url: "/api/previews/abc/photo" };
const failed: PhotoView = { status: "failed", url: null };

// 가짜 시계를 3초 앞으로 돌리고, 그동안 끝난 fetch 응답 처리(Promise)까지 기다린다
const tick = () => act(() => vi.advanceTimersByTimeAsync(3000));

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("이미 끝난 사진(done)이면 묻지 않는다", async () => {
  const fetchMock = stubPhotos(done);
  const { result } = renderHook(() => usePhotoStatus("abc", done));

  await tick();
  expect(fetchMock).not.toHaveBeenCalled();
  expect(result.current.photo).toEqual(done);
});

test("실패로 끝난 사진(failed)도 묻지 않는다", async () => {
  const fetchMock = stubPhotos(failed);
  renderHook(() => usePhotoStatus("abc", failed));

  await tick();
  expect(fetchMock).not.toHaveBeenCalled();
});

test("기다리는 중이면 3초마다 묻고, done이 오면 바꾸고 멈춘다", async () => {
  const fetchMock = stubPhotos(running, done);
  const { result } = renderHook(() => usePhotoStatus("abc", queued));
  expect(fetchMock).not.toHaveBeenCalled();

  await tick();
  expect(fetchMock).toHaveBeenCalledWith("/api/previews/abc", undefined);
  expect(result.current.photo).toEqual(running);

  await tick();
  expect(result.current.photo).toEqual(done);

  await tick();
  await tick();
  expect(fetchMock).toHaveBeenCalledTimes(2);
});

test("failed가 오면 멈춘다", async () => {
  const fetchMock = stubPhotos(failed);
  const { result } = renderHook(() => usePhotoStatus("abc", running));

  await tick();
  expect(result.current.photo).toEqual(failed);
  await tick();
  expect(fetchMock).toHaveBeenCalledTimes(1);
});

test("서버에 닿지 않아도 상태를 그대로 두고 계속 묻는다", async () => {
  const fetchMock = stubPhotos("network", done);
  const { result } = renderHook(() => usePhotoStatus("abc", queued));

  await tick();
  expect(result.current.photo).toEqual(queued);
  await tick();
  expect(result.current.photo).toEqual(done);
  expect(fetchMock).toHaveBeenCalledTimes(2);
});

test("화면을 떠나면(unmount) 더 묻지 않는다", async () => {
  const fetchMock = stubPhotos(queued);
  const { unmount } = renderHook(() => usePhotoStatus("abc", queued));

  await tick();
  unmount();
  await tick();
  await tick();
  expect(fetchMock).toHaveBeenCalledTimes(1);
});

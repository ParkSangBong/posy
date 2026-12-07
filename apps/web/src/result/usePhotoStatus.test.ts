import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { AnglePhotoView } from "@/api/types/AnglePhotoView";
import type { PhotoView } from "@/api/types/PhotoView";
import { usePhotoStatus } from "./usePhotoStatus";

// 응답을 차례로 돌려주는 가짜 fetch. 다 쓰면 마지막 응답을 계속 준다
function stubPhotos(...photos: (PhotoView | "network")[]) {
  let call = 0;
  const fetchMock = vi.fn(async () => {
    const photo = photos[Math.min(call++, photos.length - 1)];
    if (photo === "network") throw new TypeError("fetch failed");
    return Response.json({ id: "abc", photo, views: [] }, { status: 200 });
  });
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

// 정면과 각도 상태를 차례로 돌려주는 가짜 fetch. 다 쓰면 마지막 응답을 계속 준다
function stubResponses(...responses: { photo: PhotoView; views: AnglePhotoView[] }[]) {
  let call = 0;
  const fetchMock = vi.fn(async () =>
    Response.json({ id: "abc", ...responses[Math.min(call++, responses.length - 1)] }, { status: 200 }),
  );
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

const queued: PhotoView = { status: "queued", url: null };
const running: PhotoView = { status: "running", url: null };
const done: PhotoView = { status: "done", url: "/api/previews/abc/photo" };
const failed: PhotoView = { status: "failed", url: null };

// 가짜 시계를 3초 앞으로 돌리고, 그동안 끝난 fetch 응답 처리(Promise)까지 기다린다
const tick = () => act(() => vi.advanceTimersByTimeAsync(3000));

// 미리보기를 만든 시각. 따로 정하지 않은 테스트는 막 만든 미리보기다
const CREATED = "2026-12-01T00:00:00Z";
const minutesAfterCreated = (min: number) => new Date(Date.parse(CREATED) + min * 60_000);

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(CREATED);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("이미 끝난 사진(done)이면 묻지 않는다", async () => {
  const fetchMock = stubPhotos(done);
  const { result } = renderHook(() => usePhotoStatus("abc", done, [], CREATED));

  await tick();
  expect(fetchMock).not.toHaveBeenCalled();
  expect(result.current.photo).toEqual(done);
});

test("실패로 끝난 사진(failed)도 묻지 않는다", async () => {
  const fetchMock = stubPhotos(failed);
  renderHook(() => usePhotoStatus("abc", failed, [], CREATED));

  await tick();
  expect(fetchMock).not.toHaveBeenCalled();
});

test("기다리는 중이면 3초마다 묻고, done이 오면 바꾸고 멈춘다", async () => {
  const fetchMock = stubPhotos(running, done);
  const { result } = renderHook(() => usePhotoStatus("abc", queued, [], CREATED));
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
  const { result } = renderHook(() => usePhotoStatus("abc", running, [], CREATED));

  await tick();
  expect(result.current.photo).toEqual(failed);
  await tick();
  expect(fetchMock).toHaveBeenCalledTimes(1);
});

test("서버에 닿지 않아도 상태를 그대로 두고 계속 묻는다", async () => {
  const fetchMock = stubPhotos("network", done);
  const { result } = renderHook(() => usePhotoStatus("abc", queued, [], CREATED));

  await tick();
  expect(result.current.photo).toEqual(queued);
  await tick();
  expect(result.current.photo).toEqual(done);
  expect(fetchMock).toHaveBeenCalledTimes(2);
});

test("화면을 떠나면(unmount) 더 묻지 않는다", async () => {
  const fetchMock = stubPhotos(queued);
  const { unmount } = renderHook(() => usePhotoStatus("abc", queued, [], CREATED));

  await tick();
  unmount();
  await tick();
  await tick();
  expect(fetchMock).toHaveBeenCalledTimes(1);
});

test("만든 지 5분이 지났으면 30초마다 묻는다(오래 열어 둔 화면이 DB를 덜 깨우게)", async () => {
  vi.setSystemTime(minutesAfterCreated(6));
  const fetchMock = stubPhotos(queued);
  renderHook(() => usePhotoStatus("abc", queued, [], CREATED));

  await tick();
  expect(fetchMock).not.toHaveBeenCalled();
  await act(() => vi.advanceTimersByTimeAsync(27_000));
  expect(fetchMock).toHaveBeenCalledTimes(1);
});

test("만든 지 20분이 넘었으면 처음부터 묻지 않는다", async () => {
  vi.setSystemTime(minutesAfterCreated(20));
  const fetchMock = stubPhotos(queued);
  renderHook(() => usePhotoStatus("abc", queued, [], CREATED));

  await act(() => vi.advanceTimersByTimeAsync(60_000));
  expect(fetchMock).not.toHaveBeenCalled();
});

test("기다리다 20분을 넘기면 그 뒤로는 묻지 않는다", async () => {
  vi.setSystemTime(new Date(minutesAfterCreated(19).getTime() + 50_000));
  const fetchMock = stubPhotos(queued);
  renderHook(() => usePhotoStatus("abc", queued, [], CREATED));

  // 19분 50초 + 30초 = 20분 20초에 한 번 묻고, 그 뒤로는 멈춘다
  await act(() => vi.advanceTimersByTimeAsync(30_000));
  expect(fetchMock).toHaveBeenCalledTimes(1);
  await act(() => vi.advanceTimersByTimeAsync(120_000));
  expect(fetchMock).toHaveBeenCalledTimes(1);
});

test("정면이 끝나도 각도 사진이 남았으면 계속 묻고, 모두 끝나면(실패 포함) 멈춘다", async () => {
  const left = (status: AnglePhotoView["status"]): AnglePhotoView => ({
    view: "left",
    status,
    url: status === "done" ? "/api/previews/abc/photo?view=left" : null,
  });
  const right = (status: AnglePhotoView["status"]): AnglePhotoView => ({
    view: "right",
    status,
    url: status === "done" ? "/api/previews/abc/photo?view=right" : null,
  });
  const fetchMock = stubResponses(
    { photo: done, views: [left("done"), right("running")] },
    { photo: done, views: [left("done"), right("failed")] },
  );
  const { result } = renderHook(() => usePhotoStatus("abc", done, [left("queued"), right("queued")], CREATED));

  await tick();
  expect(result.current.views).toEqual([left("done"), right("running")]);
  await tick();
  expect(result.current.views).toEqual([left("done"), right("failed")]);
  await tick();
  await tick();
  expect(fetchMock).toHaveBeenCalledTimes(2);
});

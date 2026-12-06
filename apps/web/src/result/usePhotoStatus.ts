"use client";
// 사진화 상태를 API에 물어 최신 값과 받은 시각을 돌려주는 훅. 정면과 각도 사진이 모두 done·failed가 되거나 오래 기다리면 멈춘다.
// 묻는 간격은 미리보기를 만든 뒤 지난 시간으로 정한다(nextPollMs)

import { useEffect, useState } from "react";
import { getPreview } from "@/api/client";
import type { AnglePhotoView } from "@/api/types/AnglePhotoView";
import type { PhotoView } from "@/api/types/PhotoView";
import { nextPollMs } from "./wait";

const finished = (photo: PhotoView | AnglePhotoView) => photo.status === "done" || photo.status === "failed";

export type PhotoStatus = {
  photo: PhotoView;
  /** 각도 사진(왼쪽·오른쪽). 예전 미리보기와 한 송이는 비어 있다 */
  views: AnglePhotoView[];
  /** 이 상태를 받은 시각(밀리초). 기다린 시간을 잴 때 쓴다. 렌더 중에는 Date.now()를 부를 수 없어서 여기서 잰다 */
  checkedAt: number;
};

export function usePhotoStatus(
  id: string,
  initial: PhotoView,
  initialViews: AnglePhotoView[],
  createdAt: string,
): PhotoStatus {
  // useState(() => …): 처음 한 번만 부르는 초기값 함수. 첫 상태를 받은 시각도 여기서 잰다
  const [status, setStatus] = useState<PhotoStatus>(() => ({
    photo: initial,
    views: initialViews,
    checkedAt: Date.now(),
  }));
  const { photo, views, checkedAt } = status;

  // useEffect: 화면에 그린 뒤 실행하고, 돌려준 함수(정리)는 화면을 떠날 때나 다시 실행되기 전에 부른다
  useEffect(() => {
    // 정면이 끝나도 각도 사진이 남았으면 계속 묻는다
    if (finished(photo) && views.every(finished)) return;
    const delay = nextPollMs((checkedAt - Date.parse(createdAt)) / 1000);
    if (delay === null) return;
    // 정리된 뒤에 늦게 온 응답은 버린다
    let cancelled = false;
    // setInterval 대신 응답을 받은 뒤 다음 타이머를 건다(setStatus → 다시 실행). 느린 응답이 겹치지 않는다
    const timer = setTimeout(async () => {
      const result = await getPreview(id);
      // 서버에 닿지 않으면 상태는 그대로 두고 받은 시각만 새로 넣어 다시 실행되게 한다(다음 간격 뒤 또 묻는다)
      if (cancelled) return;
      setStatus(
        result.ok
          ? { photo: result.data.photo, views: result.data.views, checkedAt: Date.now() }
          : { photo: { ...photo }, views, checkedAt: Date.now() },
      );
    }, delay);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [id, photo, views, checkedAt, createdAt]);

  return status;
}

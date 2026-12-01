"use client";
// 사진화 상태를 3초마다 API에 물어 최신 값을 돌려주는 훅. done·failed가 되면 멈춘다

import { useEffect, useState } from "react";
import { getPreview } from "@/api/client";
import type { PhotoView } from "@/api/types/PhotoView";

const INTERVAL_MS = 3000;

const finished = (photo: PhotoView) => photo.status === "done" || photo.status === "failed";

export function usePhotoStatus(id: string, initial: PhotoView): PhotoView {
  const [photo, setPhoto] = useState(initial);

  // useEffect: 화면에 그린 뒤 실행하고, 돌려준 함수(정리)는 화면을 떠날 때나 다시 실행되기 전에 부른다
  useEffect(() => {
    if (finished(photo)) return;
    // 정리된 뒤에 늦게 온 응답은 버린다
    let cancelled = false;
    // setInterval 대신 응답을 받은 뒤 다음 타이머를 건다(setPhoto → 다시 실행). 느린 응답이 겹치지 않는다
    const timer = setTimeout(async () => {
      const result = await getPreview(id);
      // 서버에 닿지 않으면 같은 값을 새 객체로 넣어 다시 실행되게 한다(다음 3초 뒤 또 묻는다)
      if (!cancelled) setPhoto(result.ok ? result.data.photo : { ...photo });
    }, INTERVAL_MS);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [id, photo]);

  return photo;
}

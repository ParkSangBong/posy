"use client";
// 모양 고르는 화면의 그림 한 묶음(처음 네 장, "더 보기" 네 장…)을 작은 AI 사진으로 바꾸는 일을 맡는다(ADR-0026).
// 화면에는 아무것도 그리지 않고, 새 소식이 있을 때마다 onNews로 알린다.
// 맡기지 못하거나 데스크톱이 꺼져 있으면 조용히 그만둔다. 화면은 그림만으로도 쓸 수 있다

import { useEffect } from "react";
import { createDrafts, getDrafts } from "@/api/client";
import type { SketchesRequest } from "@/api/types/SketchesRequest";

/** 묻는 간격. 서버는 10초 동안 묻지 않으면 화면을 떠난 것으로 보고 남은 사진을 만들지 않는다 */
const POLL_MS = 2000;
/** 이만큼 물어도 새로 끝난 사진이 없으면(90초) 그만 묻는다 */
const MAX_QUIET_POLLS = 45;

export type DraftNews = {
  /** 이 묶음의 그림마다 사진 주소. 아직 없으면 null */
  photos: (string | null)[];
  /** 데스크톱이 이 묶음을 만들고 있다 */
  working: boolean;
};

// ms 뒤에 깨어나는 약속. 화면을 떠나면(abort) 깨어나지 않는다
function wait(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(resolve, ms);
    signal.addEventListener("abort", () => clearTimeout(timer));
  });
}

export function DraftPage({
  request,
  onNews,
}: {
  /** 그림을 받을 때 보낸 요청. 같은 요청이어야 같은 꽃다발이 된다 */
  request: SketchesRequest;
  onNews: (skip: number, news: DraftNews) => void;
}) {
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    (async () => {
      const created = await createDrafts(request, signal);
      if (!created.ok) return;
      let photos: (string | null)[] = [];
      let finished = 0;
      for (let quiet = 0; quiet < MAX_QUIET_POLLS; quiet++) {
        await wait(POLL_MS, signal);
        const asked = await getDrafts(created.data.id, signal);
        if (signal.aborted) return;
        // 잠깐 끊긴 것이면 다음에 또 묻는다
        if (!asked.ok) continue;
        const { drafts } = asked.data;
        photos = drafts.map((d) => d.url);
        const now = drafts.filter((d) => d.status === "done" || d.status === "failed").length;
        const started = now > 0 || drafts.some((d) => d.status === "running");
        onNews(request.skip, { photos, working: started && now < drafts.length });
        if (now === drafts.length) return;
        if (now > finished) {
          finished = now;
          quiet = 0;
        }
      }
      // 만들다 만 채로 소식이 끊겼다. 받은 사진만 두고 "바꾸는 중"은 지운다
      onNews(request.skip, { photos, working: false });
    })();
    return () => controller.abort();
  }, [request, onNews]);
  return null;
}

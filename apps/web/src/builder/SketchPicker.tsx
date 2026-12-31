"use client";
// 모양 고르는 화면(ADR-0024): 고른 꽃을 여러 모양으로 그린 작은 그림을 보여 주고, 고른 하나만 사진으로 만든다.
// 그림은 서버(POST /api/sketches)가 그리고 저장하지 않는다. 사진을 만들 때 고른 그림의 모양과 seed를 보내면 같은 꽃다발이 된다.
// 데스크톱이 켜져 있으면 그림이 10초에 한 장씩 작은 AI 사진으로 바뀐다(ADR-0026). 기다리지 않고 골라도 된다

import { useRouter } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import { createPreview, drawSketches } from "@/api/client";
import { DAILY_LIMIT_MESSAGE, IP_LIMIT_MESSAGE, errorMessage } from "@/api/messages";
import type { CatalogView } from "@/api/types/CatalogView";
import type { SketchesRequest } from "@/api/types/SketchesRequest";
import type { SketchView } from "@/api/types/SketchView";
import { rememberDraft } from "@/result/chosenDraft";
import { bouquetTitle } from "@/result/title";
import { type DraftNews, DraftPage } from "./DraftPage";
import { type Selection, toInput } from "./selection";

// 그림 받기의 지금 상태. loading이면 skip번째 그림부터 받는 중이다
type Phase =
  | { kind: "loading"; skip: number }
  | { kind: "idle" }
  | { kind: "failed" }
  /** 서버가 만들 수 없는 꽃다발이라고 했다(422). 꽃을 다시 골라야 한다 */
  | { kind: "rejected" };

// 그림 위에 사진을 겹쳐 서서히 나타나게 한다. 다 받기 전에는 투명해서 뒤의 그림이 보인다
function FadeInPhoto({ src }: { src: string }) {
  const [loaded, setLoaded] = useState(false);
  return (
    // API가 이미 작은 사진으로 만들어 주어 next/image의 변환을 거치지 않는다
    // eslint-disable-next-line @next/next/no-img-element
    <img
      src={src}
      alt=""
      onLoad={() => setLoaded(true)}
      className={`absolute inset-0 size-full object-cover transition-opacity duration-700 motion-reduce:transition-none ${
        loaded ? "opacity-100" : "opacity-0"
      }`}
    />
  );
}

export function SketchPicker({
  selection,
  catalog,
  onBack,
}: {
  selection: Selection;
  catalog: CatalogView;
  /** 꽃 고르는 화면으로 돌아가기 */
  onBack: () => void;
}) {
  const single = selection.shape === "single";
  // 배치를 고르는 난수의 시작 값(32비트). 화면을 열 때 한 번 뽑아, 더 보기도 같은 흐름에서 잇는다
  const [start] = useState(() => Math.floor(Math.random() * 2 ** 32));
  const [sketches, setSketches] = useState<SketchView[]>([]);
  const [chosen, setChosen] = useState(0);
  const [phase, setPhase] = useState<Phase>({ kind: "loading", skip: 0 });
  const [errors, setErrors] = useState<string[]>([]);
  // 그림을 받은 요청들. 같은 요청으로 작은 AI 사진을 맡긴다
  const [drawn, setDrawn] = useState<SketchesRequest[]>([]);
  // 그림 번호(화면의 첫 그림 skip) → 그 묶음의 사진 소식
  const [news, setNews] = useState<Record<number, DraftNews>>({});
  // useCallback: 다시 그려도 같은 함수라, DraftPage의 useEffect가 다시 실행되지 않는다
  const onNews = useCallback(
    (skip: number, latest: DraftNews) => setNews((all) => ({ ...all, [skip]: latest })),
    [],
  );
  const photos: Record<number, string | null> = {};
  for (const { skip } of drawn) {
    news[skip]?.photos.forEach((url, i) => (photos[skip + i] = url));
  }
  const working = Object.values(news).some((n) => n.working);
  const hasPhoto = Object.values(photos).some((url) => url !== null);

  useEffect(() => {
    if (phase.kind !== "loading") return;
    const controller = new AbortController();
    const request = { input: toInput(selection), start, skip: phase.skip };
    drawSketches(request, controller.signal).then(
      (result) => {
        // 화면을 떠나 취소됐으면 늦게 온 답은 버린다
        if (controller.signal.aborted) return;
        if (result.ok) {
          setSketches((shown) => [...shown, ...result.data.sketches]);
          setDrawn((all) => [...all, request]);
          setPhase({ kind: "idle" });
        } else if (result.error.kind === "invalid") {
          setErrors(result.error.report.errors.map((e) => errorMessage(e, catalog)));
          setPhase({ kind: "rejected" });
        } else {
          setPhase({ kind: "failed" });
        }
      },
    );
    return () => controller.abort();
  }, [phase, selection, start, catalog]);

  // 한 장도 그리지 못했으면(하루 몫을 다 썼거나 서버 문제) 모양 고르기 없이 바로 만들게 한다
  const direct = phase.kind === "failed" && sketches.length === 0;
  const sketch: SketchView | undefined = sketches[chosen];

  let notice = "";
  if (phase.kind === "loading") notice = "모양을 그리는 중이에요";
  else if (working) notice = "그림을 AI 사진으로 바꾸고 있어요";
  else if (hasPhoto) notice = "사진은 AI가 만들었어요. 실제 꽃다발과 다를 수 있어요.";

  const router = useRouter();
  const [making, setMaking] = useState(false);
  async function make() {
    setMaking(true);
    setErrors([]);
    const input = toInput(selection);
    // 그림이 없으면 seed를 보내지 않는다. 서버가 모양과 배치를 고른다
    const result = await createPreview(
      sketch ? { input: { ...input, shape: sketch.shape }, seed: sketch.seed } : { input },
    );
    if (result.ok) {
      const photo = photos[chosen];
      if (photo) rememberDraft(result.data.id, photo);
      // push가 아니라 replace: 결과 화면에서 뒤로 가면 모양 고르기가 아니라 꽃 고르기로 간다.
      // 이동하는 동안 버튼은 계속 막아 둔다
      router.replace(`/p/${encodeURIComponent(result.data.id)}`);
      return;
    }
    setMaking(false);
    setErrors(
      result.error.kind === "invalid"
        ? result.error.report.errors.map((e) => errorMessage(e, catalog))
        : result.error.kind === "daily_limit"
          ? [DAILY_LIMIT_MESSAGE]
          : result.error.kind === "ip_limit"
            ? [IP_LIMIT_MESSAGE]
            : ["미리보기를 만들지 못했어요. 잠시 뒤 다시 시도해 주세요."],
    );
  }

  return (
    <div className="mx-auto flex min-h-dvh max-w-md flex-col">
      <header className="px-2 pt-3 pb-1">
        <button
          type="button"
          onClick={onBack}
          className="flex min-h-11 items-center gap-1 px-3 text-[15px] font-medium"
        >
          <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" aria-hidden="true">
            <path d="M12.5 4L6.5 10L12.5 16" />
          </svg>
          꽃 다시 고르기
        </button>
      </header>
      <main className="flex flex-col gap-4 px-4 pt-1 pb-4">
        <div className="flex flex-col gap-1.5 px-1">
          <h1 className="text-2xl font-bold tracking-tight">어떤 모양이 좋으세요?</h1>
          <p className="text-sm text-muted">{bouquetTitle(toInput(selection), catalog)}</p>
        </div>
        {direct ? (
          <p className="rounded-2xl border border-line bg-white p-4 text-sm leading-relaxed text-muted">
            지금은 모양을 미리 보여 드릴 수 없어요. 어울리는 모양으로 바로 사진을 만들어 드릴게요.
          </p>
        ) : (
          <div role="group" aria-label="모양" className="grid grid-cols-2 gap-2.5">
            {sketches.map((s, i) => {
              const selected = i === chosen;
              return (
                <button
                  key={s.seed}
                  type="button"
                  aria-label={`모양 ${i + 1}`}
                  aria-pressed={selected}
                  onClick={() => setChosen(i)}
                  className={`relative overflow-hidden rounded-2xl border-[3px] bg-[#efeae4] ${
                    selected ? "border-accent" : "border-transparent"
                  }`}
                >
                  {/* 서버가 본문에 넣어 보낸 작은 PNG(data: 주소)라 next/image로 바꿀 것이 없다 */}
                  {/* eslint-disable-next-line @next/next/no-img-element */}
                  <img src={s.image} alt="" className="block aspect-[4/5] w-full object-cover" />
                  {photos[i] && <FadeInPhoto src={photos[i]} />}
                  {selected && (
                    <span className="absolute top-2 right-2 flex size-6 items-center justify-center rounded-full bg-accent text-white">
                      <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
                        <path d="M3 7.5L6 10.5L11 4" />
                      </svg>
                    </span>
                  )}
                </button>
              );
            })}
            {phase.kind === "loading" &&
              Array.from({ length: single ? 2 : 4 }, (_, i) => (
                <div key={i} aria-hidden="true" className="aspect-[4/5] animate-pulse rounded-2xl bg-[#efeae4]" />
              ))}
          </div>
        )}
        {!direct && (
          // role="status": 화면 읽기 프로그램이 조용히 읽어 준다.
          // 알릴 것이 없어도 한 줄을 비워 둔다. 누르려던 "모양 더 보기"가 안내에 밀려 움직이지 않는다
          <p role="status" className="min-h-5 text-center text-[13px] text-muted">
            {notice}
          </p>
        )}
        {drawn.map((request) => (
          <DraftPage key={request.skip} request={request} onNews={onNews} />
        ))}
        {phase.kind === "failed" && !direct && (
          <p className="text-center text-[13px] text-muted">그림을 더 그리지 못했어요. 잠시 뒤 다시 눌러 주세요.</p>
        )}
        {!single && sketches.length > 0 && phase.kind !== "loading" && (
          <button
            type="button"
            onClick={() => setPhase({ kind: "loading", skip: sketches.length })}
            className="h-12 rounded-[14px] border border-[#dcd4ca] bg-white text-[15px] font-medium"
          >
            모양 더 보기
          </button>
        )}
      </main>
      <section
        aria-label="사진 만들기"
        data-bottom-bar
        className="fixed inset-x-0 bottom-0 mx-auto flex max-w-md flex-col gap-2 border-t border-line bg-white px-4 pt-3 pb-[max(20px,env(safe-area-inset-bottom))]"
      >
        {errors.length > 0 && (
          <div role="alert" className="flex flex-col gap-1 rounded-xl bg-[#fdecea] px-3 py-2 text-[13px] leading-normal text-[#8a1c1c]">
            {errors.map((error) => (
              <p key={error}>{error}</p>
            ))}
          </div>
        )}
        <button
          type="button"
          disabled={making || (!sketch && !direct)}
          onClick={make}
          className="h-13 rounded-[14px] bg-accent text-base font-bold text-white disabled:opacity-40"
        >
          {making ? "만드는 중…" : direct ? "바로 사진 만들기" : "이 꽃다발로 사진 만들기"}
        </button>
      </section>
    </div>
  );
}

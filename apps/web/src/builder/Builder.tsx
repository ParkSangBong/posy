"use client";
// "use client": 이 컴포넌트는 브라우저에서 돌며 상태(useState)와 클릭을 다룬다.
// 서버 컴포넌트(page.tsx)가 카탈로그를 읽어 props로 넘겨준다

import { useEffect, useRef, useState } from "react";
import { estimatePrice } from "@/api/client";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PriceRange } from "@/api/types/PriceRange";
import type { RecommendationView } from "@/api/types/RecommendationView";
import { BottomBar } from "./BottomBar";
import { FlowerList } from "./FlowerList";
import { KindPicker, SizePicker, WrappingPicker } from "./Pickers";
import { RecommendBox } from "./RecommendBox";
import { SketchPicker } from "./SketchPicker";
import {
  type RangeStatus,
  type Selection,
  rangeStatus,
  sizeRange,
  stemTotal,
  fromInput,
  toInput,
} from "./selection";

/** 범위 밖일 때 아래 바에 보여 줄 안내. subject는 "S 크기는" / "한 송이 모양은" */
function rangeHint(status: RangeStatus, subject: string, min: number, max: number) {
  switch (status) {
    case "below_min":
      return `${subject} ${min}송이 이상이어야 해요`;
    case "below_recommended":
      return "조금 허전해 보일 수 있어요";
    case "ok":
      return undefined;
    case "above_recommended":
      return "조금 빽빽해 보일 수 있어요";
    case "above_max":
      return `${subject} ${max}송이까지예요`;
  }
}

export function Builder({
  catalog,
  initial,
  startPicking = false,
}: {
  catalog: CatalogView;
  /** "다시 고르기"로 왔을 때 예전 미리보기의 고른 값 */
  initial?: Selection;
  /** "다른 모양 보기"로 왔을 때. 꽃은 그대로 두고 모양 고르기부터 연다 */
  startPicking?: boolean;
}) {
  // useState(() => ...): 처음 그릴 때 한 번만 시작 값을 정한다
  const [selection, setSelection] = useState<Selection>(
    () =>
      initial ?? {
        shape: "round",
        size: "s",
        wrapping: catalog.wrappings[0]?.slug ?? "",
        items: [],
      },
  );
  // 바꿀 필드만 넘기면 나머지는 그대로 둔 새 값으로 바꾼다
  const update = (patch: Partial<Selection>) =>
    setSelection((current) => ({ ...current, ...patch }));
  // 한 문장 추천: 받은 이유와, 되돌릴 때 쓸 추천받기 전 고른 값. 되돌리면 둘 다 비운다
  const [recommended, setRecommended] = useState<{ reason: string; before: Selection } | null>(
    null,
  );
  function applyRecommendation(rec: RecommendationView) {
    // 목록에서 내린 꽃은 fromInput이 걸러 낸다
    setRecommended({ reason: rec.reason, before: recommended?.before ?? selection });
    setSelection(fromInput(rec.input, catalog));
  }
  function undoRecommendation() {
    if (recommended) setSelection(recommended.before);
    setRecommended(null);
  }
  // 모양 고르는 화면을 보고 있는가. 주소를 옮기지 않고 이 안에서 바꿔 그려서, 돌아와도 고른 꽃이 남는다
  const [picking, setPicking] = useState(startPicking);
  const openedHere = useRef(false);
  useEffect(() => {
    // popstate: 뒤로 가기(휴대폰의 뒤로 버튼 포함)를 누르면 온다
    const close = () => {
      openedHere.current = false;
      setPicking(false);
    };
    window.addEventListener("popstate", close);
    return () => window.removeEventListener("popstate", close);
  }, []);
  function openPicker() {
    // 방문 기록을 하나 쌓아, 뒤로 가기가 사이트를 떠나지 않고 이 화면으로 돌아오게 한다
    window.history.pushState(null, "");
    openedHere.current = true;
    setPicking(true);
    window.scrollTo(0, 0);
  }
  function closePicker() {
    // 여기서 열었으면 쌓아 둔 기록을 되돌린다(popstate가 닫는다). "다른 모양 보기"로 바로 왔으면 쌓은 기록이 없다
    if (openedHere.current) window.history.back();
    else setPicking(false);
  }

  const range = sizeRange(selection.shape, selection.size, catalog);
  const total = stemTotal(selection.items, catalog);
  const status = range && rangeStatus(total, range);
  const subject =
    selection.shape === "single" ? "한 송이 모양은" : `${selection.size.toUpperCase()} 크기는`;
  const hint =
    range &&
    status &&
    rangeHint(status, subject, range.stems_hard_min, range.stems_hard_max);

  // 예상 가격: 고른 값이 바뀌면 0.3초 기다렸다가 API에 묻는다(계산은 API 한 곳에서, ADR-0016)
  const [price, setPrice] = useState<PriceRange | null>(null);
  // 꽃이 없거나 만들 수 없는 송이 수면 서버도 거절하므로 묻지 않는다
  const priceable =
    total > 0 && status !== undefined && status !== "below_min" && status !== "above_max";
  // 같은 꽃다발이면 같은 문자열이 되어, 다시 그려도 다시 묻지 않는다
  const priceKey = priceable ? JSON.stringify(toInput(selection)) : null;
  useEffect(() => {
    if (priceKey === null) return;
    const controller = new AbortController();
    const timer = setTimeout(async () => {
      const result = await estimatePrice(JSON.parse(priceKey), controller.signal);
      // 그 사이 값이 바뀌어 취소됐으면 예전 결과이므로 버린다
      if (controller.signal.aborted) return;
      setPrice(result.ok ? result.data.price : null);
    }, 300);
    // 정리 함수: 값이 바뀌거나 화면이 사라지면 기다리던 타이머와 보낸 요청을 멈춘다.
    // 새 값을 기다리는 동안에는 앞 가격을 그대로 둬서 줄이 깜빡이지 않게 한다
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [priceKey]);
  // 물을 수 없는 상태면 받아 둔 가격이 있어도 숨긴다(상태를 바꾸지 않고 그릴 때 정한다)
  const shownPrice = priceKey === null ? null : price;

  if (picking) {
    return <SketchPicker selection={selection} catalog={catalog} onBack={closePicker} />;
  }

  return (
    <div className="mx-auto flex min-h-dvh max-w-md flex-col">
      <header className="flex flex-col gap-3.5 px-5 pt-5 pb-1">
        <div className="text-xl font-bold tracking-tight text-accent">posy</div>
        <div className="flex flex-col gap-1.5">
          <h1 className="text-2xl font-bold tracking-tight">꽃다발 만들기</h1>
          <p className="text-sm leading-relaxed text-muted">
            꽃과 송이 수를 고르면 사진 같은 미리보기를 만들어 드려요.
          </p>
          {/* AI 기본법의 사전 고지: 만들기 전에 AI가 만든다는 것을 알린다 */}
          <p className="text-[13px] leading-relaxed text-muted">
            사진은 AI가 만들어요. 실제 꽃다발과 다를 수 있어요.
          </p>
        </div>
      </header>
      <main className="flex flex-col gap-3 px-4 pt-4 pb-4">
        <RecommendBox onRecommended={applyRecommendation} />
        {recommended && (
          <div className="flex flex-col gap-2 rounded-2xl bg-[#eef4f0] px-4 py-3">
            <p className="text-[13px] leading-relaxed">추천: {recommended.reason}</p>
            <button
              type="button"
              onClick={undoRecommendation}
              className="self-start text-[13px] font-bold text-accent"
            >
              추천 전으로 되돌리기
            </button>
          </div>
        )}
        {/* 꽃다발의 진짜 모양은 모양 고르는 화면이 정한다. 여기서는 한 송이가 아니라는 뜻으로만 round를 쓴다 */}
        <KindPicker
          single={selection.shape === "single"}
          onChange={(single) => update({ shape: single ? "single" : "round" })}
        />
        {/* 한 송이 모양은 크기를 고르지 않는다. 고른 크기는 selection에 남아 있다 */}
        {selection.shape !== "single" && (
          <SizePicker
            value={selection.size}
            range={range}
            onChange={(size) => update({ size })}
          />
        )}
        <FlowerList
          catalog={catalog}
          items={selection.items}
          onChange={(items) => update({ items })}
        />
        <WrappingPicker
          wrappings={catalog.wrappings}
          value={selection.wrapping}
          onChange={(wrapping) => update({ wrapping })}
        />
      </main>
      <BottomBar
        total={total}
        price={shownPrice}
        range={range}
        status={status}
        hint={hint}
        onNext={openPicker}
      />
    </div>
  );
}

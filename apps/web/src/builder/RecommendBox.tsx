"use client";
// 한 문장 추천 칸(Phase 33): 문장 쓰기 → 요청 → 2초마다 묻기(2분까지) → 끝나면 onRecommended로 추천을 넘긴다.
// 고르는 화면을 채우고 되돌리는 것은 Builder가 한다

import { useEffect, useRef, useState } from "react";
import { createRecommend, getRecommend } from "@/api/client";
import type { RecommendationView } from "@/api/types/RecommendationView";
import { nextRecommendPollMs } from "./recommend";

/** 서버의 한 문장 최대 길이(MAX_REQUEST_CHARS)와 같다 */
const MAX_CHARS = 200;

const FAILED = "추천을 만들지 못했어요. 직접 골라 주세요.";
const GAVE_UP =
  "지금은 추천을 만들 수 없어요. 추천을 만드는 컴퓨터가 쉬는 중일 수 있어요. 직접 골라 주세요.";
const IP_LIMIT = "이 인터넷 연결에서 오늘 받을 수 있는 추천이 다 찼어요. 내일 다시 와 주세요.";
const NOT_SENT = "추천을 요청하지 못했어요. 잠시 뒤 다시 시도해 주세요.";

// 지금 칸의 상태. 기다리는 동안에는 요청을 보낸 시각과 마지막으로 물은 시각을 든다(렌더 중에는 Date.now()를 부르지 않는다)
type Phase =
  | { kind: "idle" }
  | { kind: "waiting"; id: string; startedAt: number; checkedAt: number }
  | { kind: "message"; text: string };

export function RecommendBox({
  onRecommended,
}: {
  onRecommended: (rec: RecommendationView) => void;
}) {
  const [text, setText] = useState("");
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });
  const waiting = phase.kind === "waiting";

  // useRef: 다시 그려도 유지되는 상자. 부모가 그릴 때마다 새 함수를 넘겨도 기다리는 타이머를 다시 걸지 않으려고,
  // 최신 onRecommended를 여기에 넣어 두고 타이머 안에서 꺼내 쓴다
  const onRecommendedRef = useRef(onRecommended);
  useEffect(() => {
    onRecommendedRef.current = onRecommended;
  }, [onRecommended]);

  // 기다리는 동안 묻기. 응답을 받은 뒤 다음 타이머를 건다(checkedAt이 바뀌면 다시 실행된다)
  useEffect(() => {
    // id가 비어 있으면 아직 요청을 보내는 중이다(받은 뒤 묻기 시작한다)
    if (phase.kind !== "waiting" || phase.id === "") return;
    const { id, startedAt, checkedAt } = phase;
    const delay = nextRecommendPollMs((checkedAt - startedAt) / 1000);
    if (delay === null) return;
    // 화면을 떠난 뒤 늦게 온 응답은 버린다
    let cancelled = false;
    const timer = setTimeout(async () => {
      const result = await getRecommend(id);
      if (cancelled) return;
      if (result.ok && result.data.status === "done" && result.data.recommendation) {
        onRecommendedRef.current(result.data.recommendation);
        setPhase({ kind: "idle" });
        return;
      }
      if (result.ok && result.data.status === "failed") {
        setPhase({ kind: "message", text: FAILED });
        return;
      }
      // 아직 기다리는 중이거나 서버에 닿지 않았다. 2분이 지났으면 그만 묻는다
      const now = Date.now();
      setPhase(
        nextRecommendPollMs((now - startedAt) / 1000) === null
          ? { kind: "message", text: GAVE_UP }
          : { kind: "waiting", id, startedAt, checkedAt: now },
      );
    }, delay);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [phase]);

  async function ask() {
    const startedAt = Date.now();
    setPhase({ kind: "waiting", id: "", startedAt, checkedAt: startedAt });
    const result = await createRecommend(text.trim());
    if (result.ok) {
      setPhase({ kind: "waiting", id: result.data.id, startedAt, checkedAt: startedAt });
      return;
    }
    setPhase({
      kind: "message",
      text: result.error.kind === "ip_limit" ? IP_LIMIT : NOT_SENT,
    });
  }

  return (
    <section className="flex flex-col gap-3 rounded-2xl border border-line bg-white p-4">
      <label htmlFor="recommend-text" className="text-[15px] font-bold">
        한 문장으로 추천받기
      </label>
      <textarea
        id="recommend-text"
        value={text}
        maxLength={MAX_CHARS}
        rows={2}
        placeholder="예: 엄마 생신, 3만 원 안쪽, 따뜻한 느낌"
        onChange={(e) => setText(e.target.value)}
        className="resize-none rounded-xl border border-line px-3 py-2 text-[15px] leading-normal"
      />
      <div className="flex flex-col gap-0.5 text-[13px] leading-relaxed text-muted">
        <p>추천은 AI가 골라요. 마음에 들지 않으면 아래에서 고치면 돼요.</p>
        <p>이름이나 연락처는 쓰지 말아 주세요.</p>
      </div>
      {waiting && (
        <p role="status" className="text-[13px] font-bold">
          추천을 고르는 중이에요. 보통 20초쯤 걸려요.
        </p>
      )}
      {phase.kind === "message" && (
        <p role="alert" className="rounded-xl bg-[#fdecea] px-3 py-2 text-[13px] leading-normal text-[#8a1c1c]">
          {phase.text}
        </p>
      )}
      <button
        type="button"
        disabled={waiting || text.trim() === ""}
        onClick={ask}
        className="h-11 self-end rounded-[12px] bg-accent px-4 text-[15px] font-bold text-white disabled:opacity-40"
      >
        {waiting ? "추천 고르는 중…" : "추천받기"}
      </button>
    </section>
  );
}

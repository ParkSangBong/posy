"use client";
// 결과 화면 본문. 사진화 상태 확인(polling)과 버튼 동작이 있어 브라우저에서 돈다

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { createPreview } from "@/api/client";
import { DAILY_LIMIT_MESSAGE, IP_LIMIT_MESSAGE, warningMessage } from "@/api/messages";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PreviewView } from "@/api/types/PreviewView";
import { cautionWarnings, chosenFlowers } from "./flowers";
import { formatPriceRange } from "./price";
import { bouquetSubtitle, bouquetTitle } from "./title";
import { usePhotoStatus } from "./usePhotoStatus";
import { elapsedLabel, waitNotice, waitSteps } from "./wait";

/** 작은 안내 문장(정보 아이콘 + 글) */
const CULTURE_KO = { kr: "한국", west: "서양" } as const;

/** 각도 버튼. 공간 순서대로 왼쪽·정면·오른쪽 */
const ANGLES = [
  { view: "left", label: "왼쪽" },
  { view: "front", label: "정면" },
  { view: "right", label: "오른쪽" },
] as const;
type Angle = (typeof ANGLES)[number]["view"];

function Note({ children }: { children: React.ReactNode }) {
  return (
    <p className="flex items-start gap-2 text-[13px] leading-relaxed text-subtle">
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true" className="mt-0.5 flex-none">
        <circle cx="8" cy="8" r="6.5" />
        <path d="M8 7V11.5" />
        <path d="M8 4.5V5" />
      </svg>
      <span>{children}</span>
    </p>
  );
}

export function ResultView({
  preview,
  catalog,
}: {
  preview: PreviewView;
  catalog: CatalogView;
}) {
  const title = bouquetTitle(preview.input, catalog);
  const { photo, views, checkedAt } = usePhotoStatus(preview.id, preview.photo, preview.views, preview.created_at);
  // 사진이 있어도 밑그림을 다시 볼 수 있다
  const [showGuide, setShowGuide] = useState(false);
  const [angle, setAngle] = useState<Angle>("front");
  // 실패한 각도는 버튼을 숨긴다. 남은 각도가 없으면 각도 줄도 없다
  const angleViews = views.filter((v) => v.status !== "failed");
  const angleUrl = angle === "front" ? null : (views.find((v) => v.view === angle)?.url ?? null);
  const photoUrl = photo.status === "done" ? (angleUrl ?? photo.url) : null;
  const showingPhoto = photoUrl !== null && !showGuide;
  const showingAngle = showingPhoto && angleUrl !== null;
  const imageUrl = showingPhoto ? photoUrl : preview.guide_url;
  // AI 사진은 저장할 때 "posy · AI 생성" 글자와 AI 메타데이터가 붙은 저장용 주소로 받는다(밑그림은 그대로)
  const saveUrl = showingPhoto && photoUrl ? `${photoUrl}${photoUrl.includes("?") ? "&" : "?"}download=1` : imageUrl;
  // 기다리는 동안의 안내. 지난 시간은 상태를 새로 받을 때마다 다시 잰다
  const elapsedSec = (checkedAt - Date.parse(preview.created_at)) / 1000;
  const wait =
    photo.status === "queued" || photo.status === "running" ? waitNotice(photo.status, elapsedSec) : null;
  // 기다리는 동안은 밑그림을 흐리게 깔고 단계를 겹친다. 배치 보기를 누르면 또렷하게 본다
  const [showLayout, setShowLayout] = useState(false);
  const steps =
    (photo.status === "queued" || photo.status === "running") && !showLayout ? waitSteps(photo.status) : null;

  // 링크 공유: 휴대폰은 공유 창(Web Share), 없으면 주소 복사
  const [shareNotice, setShareNotice] = useState<string | null>(null);
  async function shareLink() {
    const url = window.location.href;
    // 타입상 share는 늘 있지만, 데스크톱 브라우저 등에는 실제로 없다
    if (typeof navigator.share === "function") {
      try {
        await navigator.share({ title: `${title} | posy`, url });
      } catch {
        // 사용자가 공유 창을 닫은 경우. 할 일이 없다
      }
      return;
    }
    try {
      await navigator.clipboard.writeText(url);
      setShareNotice("링크를 복사했어요");
    } catch {
      setShareNotice("링크를 복사하지 못했어요. 주소창의 주소를 복사해 주세요.");
    }
  }

  // 다른 배치 보기: 같은 고른 값으로 다시 만든다. seed를 보내지 않으면 서버가 새로 뽑는다
  const router = useRouter();
  const [remaking, setRemaking] = useState(false);
  // 다른 배치를 만들지 못했을 때 보여 줄 문장(없으면 null)
  const [remakeError, setRemakeError] = useState<string | null>(null);
  async function remake() {
    setRemaking(true);
    setRemakeError(null);
    const result = await createPreview({ input: preview.input });
    if (result.ok) {
      router.push(`/p/${encodeURIComponent(result.data.id)}`);
      return;
    }
    setRemaking(false);
    setRemakeError(
      result.error.kind === "daily_limit"
        ? DAILY_LIMIT_MESSAGE
        : result.error.kind === "ip_limit"
          ? IP_LIMIT_MESSAGE
          : "다른 배치를 만들지 못했어요. 잠시 뒤 다시 시도해 주세요.",
    );
  }

  return (
    <div className="mx-auto flex min-h-dvh max-w-md flex-col">
      <header className="flex items-center justify-between px-2 pt-3 pb-1">
        <Link
          href={`/?from=${encodeURIComponent(preview.id)}`}
          className="flex min-h-11 items-center gap-1 px-3 text-[15px] font-medium"
        >
          <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" aria-hidden="true">
            <path d="M12.5 4L6.5 10L12.5 16" />
          </svg>
          다시 고르기
        </Link>
        <button
          type="button"
          aria-label="링크 공유하기"
          onClick={shareLink}
          className="flex size-11 items-center justify-center"
        >
          <svg width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" strokeWidth="1.7" aria-hidden="true">
            <path d="M11 3V14" />
            <path d="M7 7L11 3L15 7" />
            <path d="M5 11V18H17V11" />
          </svg>
        </button>
      </header>
      <main className="flex flex-col gap-4 px-4 pt-1 pb-7">
        <div className="flex flex-col gap-2.5">
          <div className="relative overflow-hidden rounded-[20px] bg-[#efeae4]">
            {/* 이미지 PNG는 API가 이미 알맞은 크기(800×1000)로 만들고 오래 캐시하게 해서, next/image의 변환을 거치지 않는다 */}
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img
              src={imageUrl}
              alt={`${title} 꽃다발 ${showingPhoto ? "AI 사진" : "밑그림"}${steps !== null ? " (사진을 만드는 동안 흐리게)" : ""}`}
              className={`block aspect-[4/5] w-full object-cover transition-[filter] ${steps !== null ? "blur-md" : ""}`}
            />
            {steps !== null && (
              <div className="absolute inset-0 flex flex-col items-center justify-center gap-4 bg-white/45 p-6">
                <ol aria-label="진행 단계" className="flex flex-col gap-2.5">
                  {steps.map((step) => (
                    <li
                      key={step.label}
                      aria-current={step.state === "current" ? "step" : undefined}
                      className={`flex items-center gap-2.5 text-[15px] ${
                        step.state === "current" ? "font-bold text-ink" : step.state === "done" ? "text-muted" : "text-subtle"
                      }`}
                    >
                      <span
                        aria-hidden="true"
                        className={`size-2.5 flex-none rounded-full ${
                          step.state === "current"
                            ? "animate-pulse bg-accent"
                            : step.state === "done"
                              ? "bg-muted"
                              : "border border-subtle"
                        }`}
                      />
                      {step.label}
                    </li>
                  ))}
                </ol>
                {/* 서버와 브라우저가 그리는 시각이 달라 초가 어긋날 수 있다. 이 글자만 어긋남을 허용하고 다음 상태 확인에서 맞춘다 */}
                <p suppressHydrationWarning className="text-sm text-muted">
                  {`${elapsedLabel(elapsedSec)} 지남`}
                </p>
              </div>
            )}
            {showingPhoto && (
              <span className="absolute top-3 left-3 rounded-full bg-ink/70 px-2.5 py-1 text-xs font-medium text-white">
                AI 사진
              </span>
            )}
          </div>
          {photoUrl !== null && (
            <div role="group" aria-label="보기 전환" className="grid grid-cols-2 gap-1 rounded-xl bg-track p-1">
              {[
                { label: "사진", guide: false },
                { label: "밑그림", guide: true },
              ].map(({ label, guide }) => {
                const selected = showGuide === guide;
                return (
                  <button
                    key={label}
                    type="button"
                    aria-pressed={selected}
                    onClick={() => setShowGuide(guide)}
                    className={`h-10 rounded-[9px] text-sm ${
                      selected
                        ? "bg-white font-bold text-accent shadow-[0_1px_3px_rgba(36,32,29,0.12)]"
                        : "text-subtle"
                    }`}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          )}
          {showingPhoto && angleViews.length > 0 && (
            <div role="group" aria-label="각도" className="grid grid-cols-3 gap-1">
              {ANGLES.map(({ view, label }) => {
                const angleView = views.find((v) => v.view === view);
                if (view !== "front" && (angleView === undefined || angleView.status === "failed")) return null;
                const making = angleView !== undefined && angleView.status !== "done";
                const selected = angle === view;
                return (
                  <button
                    key={view}
                    type="button"
                    aria-pressed={selected}
                    disabled={making}
                    onClick={() => setAngle(view)}
                    className={`flex h-10 items-center justify-center gap-1 rounded-[9px] border text-sm disabled:opacity-50 ${
                      selected ? "border-accent font-bold text-accent" : "border-line text-subtle"
                    }`}
                  >
                    {label}
                    {making && (
                      // 공백을 span 밖에 두어야 버튼 이름이 "왼쪽 만드는 중"으로 띄어 읽힌다
                      <>
                        {" "}
                        <span className="text-xs">만드는 중</span>
                      </>
                    )}
                  </button>
                );
              })}
            </div>
          )}
          {wait !== null && (
            <button
              type="button"
              aria-pressed={showLayout}
              onClick={() => setShowLayout((v) => !v)}
              className={`h-10 rounded-xl border text-sm ${
                showLayout ? "border-accent font-bold text-accent" : "border-line text-subtle"
              }`}
            >
              배치 보기
            </button>
          )}
          {showingAngle && <Note>다른 각도는 AI가 다시 그린 모습이라 조금 다를 수 있어요.</Note>}
          {photoUrl !== null && (
            // Phase 16: 큰 꽃과 섞이면 AI가 한두 송이를 더 그리는 일이 남아 있어 송이 수도 분명히 알린다
            <Note>
              AI 사진은 실제 꽃다발과 다를 수 있고, 송이 수가 한두 송이 다르게 보일 수 있어요. 꽃 종류와 송이 수는 아래
              목록이 기준이에요.
            </Note>
          )}
          {wait !== null && (
            // role="status": 화면 읽기 프로그램이 바뀐 내용을 조용히 읽어 준다
            <div role="status" className="flex flex-col gap-1.5 rounded-2xl border border-line bg-white p-3">
              <div className="flex items-center gap-2 text-sm font-medium">
                <span aria-hidden="true" className="size-2 animate-pulse rounded-full bg-accent" />
                {wait.title}
              </div>
              <div className="text-[13px] leading-relaxed text-muted">{wait.body}</div>
            </div>
          )}
          {photo.status === "failed" && (
            <Note>사진을 만들지 못했어요. 밑그림으로 꽃 구성을 확인해 주세요.</Note>
          )}
        </div>
        <section className="flex flex-col gap-1">
          <h1 className="text-[22px] font-bold tracking-tight">{title}</h1>
          <p className="text-sm text-muted">{bouquetSubtitle(preview.input, catalog)}</p>
          {preview.price != null && (
            // 꽃값이 없는 꽃이 들어 있으면 API가 null을 준다. 그때는 어림하지 않고 숨긴다.
            // !== 가 아니라 != 로 undefined도 거른다: 웹이 API보다 먼저 배포되는 몇 분 동안 예전 API는 price 칸 없이 답한다
            <>
              <p className="mt-2 text-[15px] font-bold">예상 가격 {formatPriceRange(preview.price)}</p>
              <Note>
                꽃 도매가(aT 양재 화훼공판장, 2026년 평균)에 꽃집 몫을 더해 어림했어요. 꽃집·지역·시기에 따라
                달라지고, 졸업·기념일 무렵엔 더 오를 수 있어요.
              </Note>
            </>
          )}
        </section>
        <section className="flex flex-col rounded-2xl border border-line bg-white px-4 py-1">
          <h2 className="mt-3 mb-1 text-[15px] font-bold">고른 꽃</h2>
          <ul aria-label="고른 꽃" className="flex flex-col divide-y divide-track">
            {chosenFlowers(preview.input, catalog).map((row) => (
              <li key={row.key} className="flex gap-3 py-3">
                <span
                  aria-hidden="true"
                  className="mt-1 size-3.5 flex-none rounded-full border border-black/15"
                  style={{ background: row.hex }}
                />
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                  <div className="flex justify-between gap-2">
                    <span className="text-[15px] font-medium">{row.label}</span>
                    <span className="flex-none text-[15px] font-bold">{row.count}</span>
                  </div>
                  {row.meanings.length > 0 && (
                    <div className="text-[13px] leading-normal text-muted">
                      {row.meanings.map((m, i) => (
                        <span key={m.culture}>
                          {i > 0 && " · "}
                          {CULTURE_KO[m.culture]}{" "}
                          {m.caution ? (
                            <span className="font-medium text-[#7a3e00]">{m.meaning} (주의)</span>
                          ) : (
                            m.meaning
                          )}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              </li>
            ))}
          </ul>
        </section>
        {cautionWarnings(preview.input, catalog).map((warning) => (
          <p
            key={JSON.stringify(warning)}
            className="rounded-xl bg-[#fff4e5] p-3 text-[13px] leading-relaxed text-[#7a3e00]"
          >
            {warningMessage(warning, catalog)}
          </p>
        ))}
        <div className="flex flex-col gap-2">
          {wait !== null ? (
            // 기다리는 동안은 완성 사진이 없다. 밑그림을 사진으로 알고 저장하지 않게 막는다
            <>
              <button
                type="button"
                disabled
                className="flex h-13 items-center justify-center gap-2 rounded-[14px] bg-accent text-base font-bold text-white disabled:opacity-40"
              >
                <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" aria-hidden="true">
                  <path d="M10 3V13" />
                  <path d="M6 9L10 13L14 9" />
                  <path d="M4 16H16" />
                </svg>
                이미지 저장
              </button>
              <p className="text-center text-[13px] text-muted">사진이 나오면 저장할 수 있어요</p>
            </>
          ) : (
            // download: 같은 주소(/api, rewrites)의 파일이라 브라우저가 이 이름으로 내려받는다
            <a
              href={saveUrl}
              download={`posy-${preview.id}${showingAngle ? `-${angle}` : ""}.png`}
              className="flex h-13 items-center justify-center gap-2 rounded-[14px] bg-accent text-base font-bold text-white"
            >
              <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" aria-hidden="true">
                <path d="M10 3V13" />
                <path d="M6 9L10 13L14 9" />
                <path d="M4 16H16" />
              </svg>
              이미지 저장
            </a>
          )}
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={shareLink}
              className="h-12 rounded-[14px] border border-[#dcd4ca] bg-white text-[15px] font-medium"
            >
              링크 공유
            </button>
            <button
              type="button"
              disabled={remaking}
              onClick={remake}
              className="h-12 rounded-[14px] border border-[#dcd4ca] bg-white text-[15px] font-medium disabled:opacity-50"
            >
              {remaking ? "만드는 중…" : "다른 배치 보기"}
            </button>
          </div>
          {shareNotice && (
            <p aria-live="polite" className="text-center text-[13px] font-medium text-accent">
              {shareNotice}
            </p>
          )}
          {remakeError && (
            <p role="alert" className="text-center text-[13px] text-[#8a1c1c]">
              {remakeError}
            </p>
          )}
          <p className="mt-1 text-center text-xs leading-normal text-muted">
            카카오톡에서 열었다면 사진을 길게 눌러 저장할 수 있어요.
          </p>
        </div>
      </main>
    </div>
  );
}

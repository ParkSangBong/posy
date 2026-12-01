"use client";
// 결과 화면 본문. 사진화 상태 확인(polling)과 버튼 동작이 있어 브라우저에서 돈다

import Link from "next/link";
import { useState } from "react";
import { warningMessage } from "@/api/messages";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PreviewView } from "@/api/types/PreviewView";
import { cautionWarnings, chosenFlowers } from "./flowers";
import { bouquetSubtitle, bouquetTitle } from "./title";
import { usePhotoStatus } from "./usePhotoStatus";

/** 작은 안내 문장(정보 아이콘 + 글) */
const CULTURE_KO = { kr: "한국", west: "서양" } as const;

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
  const photo = usePhotoStatus(preview.id, preview.photo);
  // 사진이 있어도 밑그림을 다시 볼 수 있다
  const [showGuide, setShowGuide] = useState(false);
  const photoUrl = photo.status === "done" ? photo.url : null;
  const showingPhoto = photoUrl !== null && !showGuide;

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
      </header>
      <main className="flex flex-col gap-4 px-4 pt-1 pb-7">
        <div className="flex flex-col gap-2.5">
          <div className="relative overflow-hidden rounded-[20px] bg-[#efeae4]">
            {/* 이미지 PNG는 API가 이미 알맞은 크기(800×1000)로 만들고 오래 캐시하게 해서, next/image의 변환을 거치지 않는다 */}
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img
              src={showingPhoto ? photoUrl : preview.guide_url}
              alt={`${title} 꽃다발 ${showingPhoto ? "AI 사진" : "밑그림"}`}
              className="block aspect-[4/5] w-full object-cover"
            />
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
          {photoUrl !== null && (
            <Note>AI 사진은 실제 꽃다발과 다를 수 있어요. 꽃 종류와 송이 수는 아래 목록이 기준이에요.</Note>
          )}
          {(photo.status === "queued" || photo.status === "running") && (
            // role="status": 화면 읽기 프로그램이 바뀐 내용을 조용히 읽어 준다
            <div role="status" className="flex flex-col gap-1.5 rounded-2xl border border-line bg-white p-3">
              <div className="flex items-center gap-2 text-sm font-medium">
                <span aria-hidden="true" className="size-2 animate-pulse rounded-full bg-accent" />
                사진으로 바꾸는 중이에요
              </div>
              <div className="text-[13px] leading-relaxed text-muted">
                밑그림을 먼저 보여 드려요. 보통 1분쯤 걸리고, 끝나면 자동으로 바뀌어요.
              </div>
            </div>
          )}
          {photo.status === "failed" && (
            <Note>사진을 만들지 못했어요. 밑그림으로 꽃 구성을 확인해 주세요.</Note>
          )}
        </div>
        <section className="flex flex-col gap-1">
          <h1 className="text-[22px] font-bold tracking-tight">{title}</h1>
          <p className="text-sm text-muted">{bouquetSubtitle(preview.input, catalog)}</p>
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
      </main>
    </div>
  );
}

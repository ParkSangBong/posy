"use client";
// 결과 화면 본문. 사진화 상태 확인(polling)과 버튼 동작이 있어 브라우저에서 돈다

import Link from "next/link";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PreviewView } from "@/api/types/PreviewView";
import { bouquetSubtitle, bouquetTitle } from "./title";

export function ResultView({
  preview,
  catalog,
}: {
  preview: PreviewView;
  catalog: CatalogView;
}) {
  const title = bouquetTitle(preview.input, catalog);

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
        <div className="overflow-hidden rounded-[20px] bg-[#efeae4]">
          {/* 밑그림 PNG는 API가 이미 알맞은 크기(800×1000)로 만들고 오래 캐시하게 해서, next/image의 변환을 거치지 않는다 */}
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img
            src={preview.guide_url}
            alt={`${title} 꽃다발 밑그림`}
            className="block aspect-[4/5] w-full object-cover"
          />
        </div>
        <section className="flex flex-col gap-1">
          <h1 className="text-[22px] font-bold tracking-tight">{title}</h1>
          <p className="text-sm text-muted">{bouquetSubtitle(preview.input, catalog)}</p>
        </section>
      </main>
    </div>
  );
}

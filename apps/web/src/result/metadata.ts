// 결과 화면(공유 링크)의 제목·설명·공유 카드(Open Graph). 카카오톡·메신저가 링크를 카드로 보여 줄 때 쓴다
import type { Metadata } from "next";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PreviewView } from "@/api/types/PreviewView";
import { bouquetSubtitle, bouquetTitle } from "./title";

export function previewMetadata(preview: PreviewView, catalog: CatalogView): Metadata {
  const title = bouquetTitle(preview.input, catalog);
  const description = `${bouquetSubtitle(preview.input, catalog)} 꽃다발 미리보기`;
  const photo = preview.photo.status === "done" ? preview.photo.url : null;
  return {
    // 레이아웃의 title.template이 "장미 4송이 | posy"로 만든다. openGraph에는 template이 적용되지 않아 직접 붙인다
    title,
    description,
    openGraph: {
      title: `${title} | posy`,
      description,
      // 상대 주소는 레이아웃의 metadataBase(사이트 주소)와 합쳐져 절대 주소가 된다.
      // 크기는 적지 않는다(밑그림 800×1000, 사진은 모델에 따라 다르다)
      images: [{ url: photo ?? preview.guide_url, alt: `${title} 꽃다발 ${photo ? "AI 사진" : "밑그림"}` }],
    },
  };
}

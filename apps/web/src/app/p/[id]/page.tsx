import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { API_URL } from "@/api/apiUrl";
import { fetchCatalog, getPreview } from "@/api/client";
import { previewMetadata } from "@/result/metadata";
import { ResultView } from "@/result/ResultView";
import { LoadError } from "../../LoadError";

// 공유 카드(OG)와 브라우저 제목. 아래 page와 같은 fetch는 Next.js가 한 요청 안에서 한 번만 보낸다(memoize)
export async function generateMetadata({ params }: PageProps<"/p/[id]">): Promise<Metadata> {
  const { id } = await params;
  const [preview, catalog] = await Promise.all([getPreview(id, API_URL), fetchCatalog(API_URL)]);
  // 없거나 읽지 못하면 사이트 기본 제목·설명을 그대로 쓴다(화면은 page가 404·안내로 그린다)
  if (!preview.ok || !catalog.ok) return {};
  return previewMetadata(preview.data, catalog.data);
}

// 결과 화면 = 공유 링크. 서버에서 미리보기와 카탈로그(꽃 이름·꽃말)를 함께 읽어 보낸다.
// params를 읽으므로 요청마다 그린다(빌드 때 미리 그리지 않는다)
export default async function ResultPage({ params }: PageProps<"/p/[id]">) {
  const { id } = await params;
  // Promise.all: 두 요청을 동시에 보내고 둘 다 끝나길 기다린다
  const [preview, catalog] = await Promise.all([
    getPreview(id, API_URL),
    fetchCatalog(API_URL),
  ]);
  if (!preview.ok && preview.error.kind === "not_found") notFound();
  if (!preview.ok || !catalog.ok) {
    return <LoadError message="미리보기를 불러오지 못했어요. 잠시 뒤 다시 열어 주세요." />;
  }
  return <ResultView preview={preview.data} catalog={catalog.data} />;
}

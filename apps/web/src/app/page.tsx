import { connection } from "next/server";
import { API_URL } from "@/api/apiUrl";
import { fetchCatalog, getPreview } from "@/api/client";
import { Builder } from "@/builder/Builder";
import { fromInput } from "@/builder/selection";

// 서버 컴포넌트: 요청마다 서버에서 카탈로그를 읽어 화면과 함께 보낸다(브라우저는 로딩 없이 바로 본다)
// ?from={id}: 결과 화면의 "다시 고르기"로 왔을 때 그 미리보기의 고른 값으로 시작한다
export default async function Home({ searchParams }: PageProps<"/">) {
  // 빌드 때 미리 그리지 않고 요청이 올 때 그린다. 빌드 환경에는 API가 없고, 카탈로그는 시드로 바뀔 수 있다
  await connection();
  const catalog = await fetchCatalog(API_URL);
  if (!catalog.ok) {
    return (
      <main className="mx-auto flex min-h-dvh max-w-md items-center px-6">
        <p role="alert" className="text-[15px] leading-relaxed text-muted">
          꽃 목록을 불러오지 못했어요. 잠시 뒤 다시 열어 주세요.
        </p>
      </main>
    );
  }
  const { from } = await searchParams;
  // 없는 id거나 불러오지 못하면 조용히 처음부터 시작한다
  const previous = typeof from === "string" ? await getPreview(from, API_URL) : undefined;
  const initial = previous?.ok ? fromInput(previous.data.input) : undefined;
  return <Builder catalog={catalog.data} initial={initial} />;
}

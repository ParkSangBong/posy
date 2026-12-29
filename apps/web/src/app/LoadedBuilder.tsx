import { connection } from "next/server";
import { API_URL } from "@/api/apiUrl";
import { fetchCatalog, getPreview } from "@/api/client";
import { Builder } from "@/builder/Builder";
import { fromInput } from "@/builder/selection";
import { LoadError } from "./LoadError";

// 주소의 ?from=, &step= 값. 같은 이름을 두 번 쓰면 배열로 온다
type Param = string | string[] | undefined;

// 서버 컴포넌트: 요청마다 서버에서 카탈로그를 읽어 고르는 화면을 그린다. API가 깨어날 때까지 여기서 기다린다
export async function LoadedBuilder({ from, step }: { from?: Param; step?: Param }) {
  // 빌드 때 미리 그리지 않고 요청이 올 때 그린다. 빌드 환경에는 API가 없고, 카탈로그는 시드로 바뀔 수 있다
  await connection();
  const catalog = await fetchCatalog(API_URL);
  if (!catalog.ok) {
    return <LoadError message="꽃 목록을 불러오지 못했어요. 잠시 뒤 다시 열어 주세요." />;
  }
  // 없는 id거나 불러오지 못하면 조용히 처음부터 시작한다
  const previous = typeof from === "string" ? await getPreview(from, API_URL) : undefined;
  const initial = previous?.ok ? fromInput(previous.data.input, catalog.data) : undefined;
  // 고른 꽃이 없으면 그릴 것이 없으니 꽃 고르기부터 한다
  const startPicking = step === "pick" && initial !== undefined;
  return <Builder catalog={catalog.data} initial={initial} startPicking={startPicking} />;
}

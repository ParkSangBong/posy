import { Suspense } from "react";
import { BuilderSkeleton } from "@/builder/BuilderSkeleton";
import { LoadedBuilder } from "./LoadedBuilder";

// 서버 컴포넌트: 제목과 안내를 먼저 보내고, 꽃 목록이 오면 같은 응답에 고르는 화면을 이어 보낸다.
// API는 한동안 쓰지 않으면 깨어나는 데 몇 초가 걸리는데, 그동안 화면이 비어 있었다(ADR-0006)
// ?from={id}: 결과 화면의 "다시 고르기"로 왔을 때 그 미리보기의 고른 값으로 시작한다
// &step=pick: "다른 모양 보기"로 왔을 때. 꽃은 그대로 두고 모양 고르기부터 연다
export default async function Home({ searchParams }: PageProps<"/">) {
  const { from, step } = await searchParams;
  return (
    // Suspense: 안의 것이 준비될 때까지 fallback을 보여 준다
    <Suspense fallback={<BuilderSkeleton picking={step === "pick" && from !== undefined} />}>
      <LoadedBuilder from={from} step={step} />
    </Suspense>
  );
}

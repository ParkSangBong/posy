import { BuilderHeader } from "./BuilderHeader";

/**
 * 꽃 목록을 기다리는 동안 보여 주는 화면. 제목은 곧 나올 화면과 같은 자리에 같은 글자로 둔다.
 * picking: "다른 모양 보기"로 와서 모양 고르기부터 열릴 때
 */
export function BuilderSkeleton({ picking }: { picking: boolean }) {
  return (
    <div className="mx-auto flex min-h-dvh max-w-md flex-col">
      {picking ? (
        // SketchPicker의 "꽃 다시 고르기" 줄(60px)과 위 여백(4px)만큼 띄운다
        <h1 className="px-5 pt-16 text-2xl font-bold tracking-tight">어떤 모양이 좋으세요?</h1>
      ) : (
        <BuilderHeader />
      )}
      {/* 꽃 목록은 보통 금방 온다. 그때 안내가 번쩍이고 사라지지 않게 조금 뒤에 나타난다(globals.css의 appear) */}
      <main className="flex animate-[appear_0.2s_0.4s_both] flex-col gap-3 px-4 pt-4 pb-4">
        {/* role="status": 화면 읽기 프로그램이 조용히 읽어 준다 */}
        <p
          role="status"
          className="rounded-2xl border border-line bg-white p-4 text-sm leading-relaxed text-muted"
        >
          {`${picking ? "고른 꽃을" : "꽃 목록을"} 불러오는 중이에요. 몇 초 걸릴 수 있어요.`}
        </p>
        <div aria-hidden="true" className="h-24 animate-pulse rounded-2xl bg-[#efeae4]" />
        <div aria-hidden="true" className="h-40 animate-pulse rounded-2xl bg-[#efeae4]" />
      </main>
    </div>
  );
}

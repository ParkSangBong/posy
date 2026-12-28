/** 꽃 고르기 화면의 제목 부분. 고르는 화면(Builder)과 기다리는 화면(BuilderSkeleton)이 함께 써서, 바뀔 때 움직이지 않는다 */
export function BuilderHeader() {
  return (
    <header className="flex flex-col gap-3.5 px-5 pt-5 pb-1">
      <div className="text-xl font-bold tracking-tight text-accent">posy</div>
      <div className="flex flex-col gap-1.5">
        <h1 className="text-2xl font-bold tracking-tight">꽃다발 만들기</h1>
        <p className="text-sm leading-relaxed text-muted">
          꽃과 송이 수를 고르면 사진 같은 미리보기를 만들어 드려요.
        </p>
        {/* AI 기본법의 사전 고지: 만들기 전에 AI가 만든다는 것을 알린다 */}
        <p className="text-[13px] leading-relaxed text-muted">
          사진은 AI가 만들어요. 실제 꽃다발과 다를 수 있어요.
        </p>
      </div>
    </header>
  );
}

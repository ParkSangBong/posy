import Link from "next/link";

// 없는 공유 링크(/p/{id})를 열었을 때. 링크를 잘못 복사했거나 지워진 경우
export default function NotFound() {
  return (
    <main className="mx-auto flex min-h-dvh max-w-md flex-col items-start justify-center gap-4 px-6">
      <h1 className="text-xl font-bold">꽃다발을 찾지 못했어요</h1>
      <p className="text-[15px] leading-relaxed text-muted">
        링크가 잘못됐거나 더 이상 없는 미리보기예요.
      </p>
      <Link href="/" className="font-medium text-accent">
        새 꽃다발 만들기
      </Link>
    </main>
  );
}

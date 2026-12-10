import Link from "next/link";

// 모든 화면 맨 아래의 작은 링크 줄. layout.tsx가 그린다
export function Footer() {
  return (
    <footer className="flex justify-center gap-4 px-6 py-6 text-[12px] text-muted">
      <Link href="/terms">이용 안내</Link>
      <Link href="/privacy">개인정보처리방침</Link>
    </footer>
  );
}

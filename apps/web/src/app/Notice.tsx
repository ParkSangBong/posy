// 운영 공지 배너. 한 달 무료 한도가 끝나 쉬는 동안 등, 운영자가 직접 쓴 문장을 모든 화면 맨 위에 띄운다.
// 문장은 Vercel 환경 변수 SITE_NOTICE에 둔다: DB·API가 멈춰도 보여야 하기 때문이다
export function Notice({ text }: { text?: string }) {
  const notice = text?.trim();
  if (!notice) return null;
  return (
    <aside
      aria-label="공지"
      className="bg-accent-soft px-5 py-3 text-center text-[13px] leading-relaxed text-ink"
    >
      {notice}
    </aside>
  );
}

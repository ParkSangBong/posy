// API에서 화면에 필요한 값을 읽지 못했을 때의 안내(서버 컴포넌트 공용)
export function LoadError({ message }: { message: string }) {
  return (
    <main className="mx-auto flex min-h-dvh max-w-md items-center px-6">
      <p role="alert" className="text-[15px] leading-relaxed text-muted">
        {message}
      </p>
    </main>
  );
}

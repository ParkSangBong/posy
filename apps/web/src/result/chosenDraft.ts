// 모양 고르는 화면에서 고른 작은 AI 사진을 결과 화면에 넘긴다(ADR-0026). 사진을 보고 골랐는데 큰 사진을 기다리는
// 동안 다시 밑그림이 나오면 뒷걸음질 같아서, 그동안 고른 사진을 보여 준다.
// sessionStorage: 이 탭에서만 읽을 수 있고 탭을 닫으면 사라진다. 공유 링크로 들어온 사람에게는 없다

const key = (previewId: string) => `posy:draft:${previewId}`;

export function rememberDraft(previewId: string, url: string): void {
  try {
    sessionStorage.setItem(key(previewId), url);
  } catch {
    // 저장을 막아 둔 브라우저. 밑그림을 보여 주면 된다
  }
}

export function recallDraft(previewId: string): string | null {
  try {
    return sessionStorage.getItem(key(previewId));
  } catch {
    return null;
  }
}

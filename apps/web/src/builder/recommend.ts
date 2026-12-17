// 한 문장 추천을 기다리는 동안의 규칙(Phase 33). 화면(React)과 떼어 두어 따로 테스트한다.

/**
 * 이때부터 화면이 더 묻지 않고 직접 고르라고 안내한다. 보통 20초 안에 끝나고(Phase 32 운영 확인 18초),
 * 이보다 오래 걸리면 데스크톱이 꺼져 있거나 GPU를 다른 일에 쓰는 중일 가능성이 크다
 */
export const RECOMMEND_GIVE_UP_SEC = 2 * 60;

/**
 * 다음에 추천 상태를 물을 때까지 기다릴 밀리초. null이면 더 묻지 않는다.
 * elapsedSec은 이 화면이 요청을 보낸 뒤 지난 시간(브라우저 시계 하나로 재서 서버 시계와 어긋날 일이 없다)
 */
export function nextRecommendPollMs(elapsedSec: number): number | null {
  return elapsedSec < RECOMMEND_GIVE_UP_SEC ? 2000 : null;
}

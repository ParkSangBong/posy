// 사진을 기다리는 동안의 안내. 상태와 기다린 시간으로 정한다.
// 워커는 새 작업 신호(Pub/Sub)를 받으면 몇 초 안에 시작하고, 사진 한 장은 약 1분 걸린다(Phase 9 측정: 요청부터 73초).
// 집 컴퓨터가 꺼져 있거나 GPU를 다른 일에 쓰고 있으면 더 늦는다. 그래서 시간이 지날수록 솔직하게 말한다
import type { PhotoView } from "@/api/types/PhotoView";

// Extract: 유니온 타입에서 고른 것만 남긴다. 기다리는 동안의 상태는 이 둘뿐이다
export type WaitingStatus = Extract<PhotoView["status"], "queued" | "running">;

/** 이때부터 오래 걸린다고 말한다 */
export const SLOW_AFTER_SEC = 5 * 60;
/** 이때부터 화면이 더 묻지 않는다(usePhotoStatus). 안내도 다시 열어 보라고 바꾼다 */
export const GIVE_UP_AFTER_SEC = 20 * 60;

export function waitNotice(status: WaitingStatus, elapsedSec: number): { title: string; body: string } {
  if (elapsedSec >= GIVE_UP_AFTER_SEC) {
    return {
      title: "사진이 아직 준비되지 않았어요",
      body: "나중에 이 링크를 다시 열어 보세요. 사진이 만들어지면 여기에 붙어 있어요.",
    };
  }
  if (status === "running") {
    return { title: "사진을 만드는 중이에요", body: "1분쯤 걸려요. 끝나면 자동으로 바뀌어요." };
  }
  // 사용자 시계가 서버보다 느리면 음수가 나오는데, 이 비교에서는 막 만든 것과 같이 처리된다
  if (elapsedSec < SLOW_AFTER_SEC) {
    return {
      title: "사진 만들 차례를 기다리는 중이에요",
      body: "보통 1~2분이면 사진이 나와요. 끝나면 자동으로 바뀌어요.",
    };
  }
  return {
    title: "생각보다 오래 걸리고 있어요",
    body: "사진을 만드는 컴퓨터가 쉬는 중일 수 있어요. 이 링크를 저장해 두면 나중에 사진이 붙어 있어요.",
  };
}

/**
 * 다음에 사진 상태를 물을 때까지 기다릴 밀리초. null이면 더 묻지 않는다.
 * 물을 때마다 Cloud Run과 무료 DB(Neon)가 깨어난다. 오래 열어 둔 화면이 DB를 계속 깨우지 않게 점점 덜 묻다가 멈춘다
 */
export function nextPollMs(elapsedSec: number): number | null {
  if (elapsedSec >= GIVE_UP_AFTER_SEC) return null;
  return elapsedSec < SLOW_AFTER_SEC ? 3000 : 30_000;
}

export type WaitStep = { label: string; state: "done" | "current" | "todo" };

const STEP_LABELS = ["차례 기다리기", "사진 만들기", "완성"] as const;

/** 기다리는 화면의 단계. 지금 상태에 맞춰 보여 주고, 퍼센트 같은 가짜 진행도는 만들지 않는다 */
export function waitSteps(status: WaitingStatus): WaitStep[] {
  const current = status === "queued" ? 0 : 1;
  return STEP_LABELS.map((label, i) => ({
    label,
    state: i < current ? "done" : i === current ? "current" : "todo",
  }));
}

/** 지난 시간을 "1분 12초"처럼. 사용자 시계가 틀려 음수면 0초 */
export function elapsedLabel(elapsedSec: number): string {
  const total = Math.max(0, Math.floor(elapsedSec));
  const min = Math.floor(total / 60);
  const sec = total % 60;
  if (min === 0) return `${sec}초`;
  return sec === 0 ? `${min}분` : `${min}분 ${sec}초`;
}

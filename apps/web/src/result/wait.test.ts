import { describe, expect, test } from "vitest";
import { elapsedLabel, nextPollMs, waitNotice, waitSteps } from "./wait";

const MIN = 60;

describe("waitNotice", () => {
  test("워커가 가져간(running) 작업은 곧 끝난다고 안내한다", () => {
    expect(waitNotice("running", 0).title).toBe("사진을 만드는 중이에요");
    expect(waitNotice("running", 19 * MIN + 59).title).toBe("사진을 만드는 중이에요");
  });

  test("기다리는(queued) 작업은 5분 전까지 차례를 기다린다고 안내한다", () => {
    expect(waitNotice("queued", 0).title).toBe("사진 만들 차례를 기다리는 중이에요");
    expect(waitNotice("queued", 4 * MIN + 59).title).toBe("사진 만들 차례를 기다리는 중이에요");
  });

  test("기다린 지 5분부터는 오래 걸린다고 솔직하게 말하고 링크 저장을 권한다", () => {
    const notice = waitNotice("queued", 5 * MIN);
    expect(notice.title).toBe("생각보다 오래 걸리고 있어요");
    expect(notice.body).toContain("링크를 저장");
    expect(waitNotice("queued", 19 * MIN + 59).title).toBe("생각보다 오래 걸리고 있어요");
  });

  test("20분부터는 상태와 상관없이 나중에 다시 열어 보라고 한다(더 묻지 않으므로)", () => {
    for (const status of ["queued", "running"] as const) {
      const notice = waitNotice(status, 20 * MIN);
      expect(notice.title).toBe("사진이 아직 준비되지 않았어요");
      expect(notice.body).toContain("다시 열어");
    }
  });

  test("사용자 시계가 틀려 지난 시간이 음수면 막 만든 것으로 본다", () => {
    expect(waitNotice("queued", -30).title).toBe("사진 만들 차례를 기다리는 중이에요");
  });

  test("기다리는(queued) 작업은 보통 1~2분이라고 안내하고, 15분은 더 말하지 않는다", () => {
    const notice = waitNotice("queued", 0);
    expect(notice.body).toContain("1~2분");
    expect(notice.body).not.toContain("15분");
  });

  test("만드는 중(running)이면 1분쯤 걸린다고 안내한다", () => {
    expect(waitNotice("running", 0).body).toContain("1분쯤");
  });
});

describe("nextPollMs", () => {
  test("만든 지 5분 전까지는 3초마다 묻는다", () => {
    expect(nextPollMs(0)).toBe(3000);
    expect(nextPollMs(4 * MIN + 59)).toBe(3000);
  });

  test("5분부터 20분 전까지는 30초마다 묻는다", () => {
    expect(nextPollMs(5 * MIN)).toBe(30_000);
    expect(nextPollMs(19 * MIN + 59)).toBe(30_000);
  });

  test("20분부터는 묻지 않는다(null)", () => {
    expect(nextPollMs(20 * MIN)).toBeNull();
  });

  test("지난 시간이 음수면 막 만든 것으로 본다", () => {
    expect(nextPollMs(-30)).toBe(3000);
  });
});

describe("waitSteps", () => {
  test("단계는 차례 기다리기, 사진 만들기, 완성 세 개다", () => {
    expect(waitSteps("queued").map((s) => s.label)).toEqual(["차례 기다리기", "사진 만들기", "완성"]);
  });

  test("기다리는(queued) 작업은 첫 단계가 진행 중이다", () => {
    expect(waitSteps("queued").map((s) => s.state)).toEqual(["current", "todo", "todo"]);
  });

  test("워커가 가져간(running) 작업은 첫 단계가 끝나고 둘째 단계가 진행 중이다", () => {
    expect(waitSteps("running").map((s) => s.state)).toEqual(["done", "current", "todo"]);
  });
});

describe("elapsedLabel", () => {
  test("1분 전까지는 초로 말한다(소수점은 버린다)", () => {
    expect(elapsedLabel(0)).toBe("0초");
    expect(elapsedLabel(12.7)).toBe("12초");
    expect(elapsedLabel(59)).toBe("59초");
  });

  test("1분부터는 분과 초로, 초가 0이면 분만 말한다", () => {
    expect(elapsedLabel(60)).toBe("1분");
    expect(elapsedLabel(72)).toBe("1분 12초");
  });

  test("사용자 시계가 틀려 음수면 0초로 본다", () => {
    expect(elapsedLabel(-30)).toBe("0초");
  });
});

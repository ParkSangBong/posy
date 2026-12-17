import { describe, expect, test } from "vitest";
import { RECOMMEND_GIVE_UP_SEC, nextRecommendPollMs } from "./recommend";

describe("nextRecommendPollMs", () => {
  test("2분 전까지는 2초마다 묻는다", () => {
    expect(nextRecommendPollMs(0)).toBe(2000);
    expect(nextRecommendPollMs(18)).toBe(2000);
    expect(nextRecommendPollMs(119.9)).toBe(2000);
  });

  test("2분부터는 더 묻지 않는다", () => {
    expect(RECOMMEND_GIVE_UP_SEC).toBe(120);
    expect(nextRecommendPollMs(120)).toBeNull();
    expect(nextRecommendPollMs(600)).toBeNull();
  });
});

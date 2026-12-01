// 꽃 목록과 꽃 고르기 창이 보여 줄 꽃말·제철 정보. 카탈로그의 꽃 하나(FlowerView)만 본다
import type { FlowerView } from "@/api/types/FlowerView";
import type { MeaningView } from "@/api/types/MeaningView";

function colorMeanings(flower: FlowerView, color: string): MeaningView[] {
  return flower.colors.find((c) => c.slug === color)?.meanings ?? [];
}

/** 목록에 한 줄로 보여 줄 한국 꽃말. 색만의 꽃말 → 꽃 전체 꽃말 순. 조심할 꽃말은 경고로 따로 보여 주니 뺀다 */
export function krMeaning(flower: FlowerView, color: string): string | undefined {
  const isKr = (m: MeaningView) => m.culture === "kr" && !m.caution;
  return (
    colorMeanings(flower, color).find(isKr)?.meaning ?? flower.meanings.find(isKr)?.meaning
  );
}

/** 선물할 때 조심할 꽃말(문화권 상관없이). 색만의 것 → 꽃 전체의 것 순 */
export function cautionMeanings(flower: FlowerView, color: string): MeaningView[] {
  return [...colorMeanings(flower, color), ...flower.meanings].filter((m) => m.caution);
}

/** 그 달에 구하기 쉬운 꽃인가(1~12월) */
export function inSeason(flower: FlowerView, month: number): boolean {
  return flower.available_months.includes(month);
}

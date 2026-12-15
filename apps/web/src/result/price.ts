// 예상 가격 범위 표시("약 41,000~69,000원"). 값은 API가 꽃 도매가로 계산해 준다(ADR-0016)
import type { PriceRange } from "@/api/types/PriceRange";

export function formatPriceRange(price: PriceRange): string {
  // toLocaleString("ko-KR"): 41000 → "41,000"
  const won = (n: number) => n.toLocaleString("ko-KR");
  return `약 ${won(price.min_won)}~${won(price.max_won)}원`;
}

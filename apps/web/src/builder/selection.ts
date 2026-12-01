// 꽃다발 만들기 화면에서 고른 값을 다루는 순수 함수. 화면(React)과 떼어 두어 따로 테스트한다.
import type { CatalogView } from "@/api/types/CatalogView";
import type { ItemInput } from "@/api/types/ItemInput";
import type { Shape } from "@/api/types/Shape";
import type { Size } from "@/api/types/Size";
import type { SizeView } from "@/api/types/SizeView";

/** 송이 수 합계. 잎(greenery)과 카탈로그에 없는 꽃은 세지 않는다(core의 check_stem_total과 같은 규칙) */
export function stemTotal(items: ItemInput[], catalog: CatalogView): number {
  return items.reduce((total, item) => {
    const role = catalog.flowers.find((f) => f.slug === item.flower)?.role;
    return role === undefined || role === "greenery" ? total : total + item.stems;
  }, 0);
}

/** 지금 모양·크기의 송이 수 범위. 한 송이 모양은 고른 크기와 상관없이 single 범위다 */
export function sizeRange(
  shape: Shape,
  size: Size,
  catalog: CatalogView,
): SizeView | undefined {
  const code = shape === "single" ? "single" : size;
  return catalog.sizes.find((s) => s.code === code);
}

/** 최소 미만·최대 초과는 서버가 거절(에러)하고, 권장 범위 밖은 경고만 한다 */
export type RangeStatus =
  | "below_min"
  | "below_recommended"
  | "ok"
  | "above_recommended"
  | "above_max";

export function rangeStatus(total: number, range: SizeView): RangeStatus {
  if (total < range.stems_hard_min) return "below_min";
  if (total > range.stems_hard_max) return "above_max";
  if (total < range.stems_recommended_min) return "below_recommended";
  if (total > range.stems_recommended_max) return "above_recommended";
  return "ok";
}

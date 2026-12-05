// 꽃다발 만들기 화면에서 고른 값을 다루는 순수 함수. 화면(React)과 떼어 두어 따로 테스트한다.
import type { BouquetInput } from "@/api/types/BouquetInput";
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

/**
 * (꽃, 색)의 송이 수를 정한 새 목록을 돌려준다. 있으면 그 자리에서 바꾸고, 없으면 맨 뒤에 더하고,
 * 0 이하면 뺀다. 원래 배열은 바꾸지 않는다(React는 새 값이 와야 다시 그린다)
 */
export function setStems(
  items: ItemInput[],
  flower: string,
  color: string,
  stems: number,
): ItemInput[] {
  const same = (item: ItemInput) => item.flower === flower && item.color === color;
  if (stems <= 0) return items.filter((item) => !same(item));
  if (items.some(same)) {
    return items.map((item) => (same(item) ? { ...item, stems } : item));
  }
  return [...items, { flower, color, stems }];
}

/** 화면이 들고 있는 고른 값. API 입력과 달리 크기는 늘 있다(한 송이 모양에서도 기억해 둔다) */
export type Selection = {
  shape: Shape;
  size: Size;
  wrapping: string;
  items: ItemInput[];
};

/** 고른 값 → POST /api/previews의 입력. 한 송이 모양이면 size는 null이다(서버 규칙) */
export function toInput(selection: Selection): BouquetInput {
  return {
    ...selection,
    size: selection.shape === "single" ? null : selection.size,
  };
}

/** API 입력 → 고른 값("다시 고르기"). 한 송이 입력은 크기가 없으니 기억해 둘 크기를 S로 채운다 */
export function fromInput(input: BouquetInput, catalog: CatalogView): Selection {
  // 목록에서 내린 꽃은 카탈로그에 없다. 남겨 두면 만들기를 눌렀을 때 서버가 모르는 꽃이라고 거절한다
  const items = input.items.filter((item) => catalog.flowers.some((f) => f.slug === item.flower));
  return { ...input, size: input.size ?? "s", items };
}

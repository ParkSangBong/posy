// 결과 화면의 제목("튤립과 장미 7송이")과 부제("내추럴 · S · 크라프트 포장"). 공유 카드(OG)에도 쓴다
import { withAnd } from "@/api/messages";
import type { BouquetInput } from "@/api/types/BouquetInput";
import type { CatalogView } from "@/api/types/CatalogView";
import { SHAPES } from "@/builder/Pickers";
import { stemTotal } from "@/builder/selection";

/** 송이 수가 많은 꽃 종류부터(같으면 고른 순서) 두 개까지 이름을 쓰고, 잎은 뺀다 */
export function bouquetTitle(input: BouquetInput, catalog: CatalogView): string {
  // 꽃 종류별 송이 수. Map은 넣은 순서를 기억해서 "같으면 고른 순서"가 된다
  const stems = new Map<string, number>();
  for (const item of input.items) {
    const flower = catalog.flowers.find((f) => f.slug === item.flower);
    if (!flower || flower.role === "greenery") continue;
    stems.set(flower.name_ko, (stems.get(flower.name_ko) ?? 0) + item.stems);
  }
  // sort는 같은 값의 순서를 지킨다(stable)
  const names = [...stems.entries()].sort((a, b) => b[1] - a[1]).map(([name]) => name);
  const total = `${stemTotal(input.items, catalog)}송이`;
  if (names.length <= 1) return `${names[0] ?? "꽃다발"} ${total}`;
  if (names.length === 2) return `${withAnd(names[0])} ${names[1]} ${total}`;
  return `${names[0]}, ${names[1]} 외 ${names.length - 2}종 ${total}`;
}

export function bouquetSubtitle(input: BouquetInput, catalog: CatalogView): string {
  const shape = SHAPES.find((s) => s.value === input.shape)?.label ?? input.shape;
  const wrapping =
    catalog.wrappings.find((w) => w.slug === input.wrapping)?.name_ko ?? input.wrapping;
  const parts = [shape, input.size?.toUpperCase(), `${wrapping} 포장`];
  return parts.filter(Boolean).join(" · ");
}

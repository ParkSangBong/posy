// 결과 화면의 제목("튤립과 장미 7송이")과 부제("내추럴 · S · 크라프트 포장"). 공유 카드(OG)에도 쓴다
import { withAnd } from "@/api/messages";
import type { BouquetInput } from "@/api/types/BouquetInput";
import type { CatalogView } from "@/api/types/CatalogView";
import { SHAPES } from "@/builder/Pickers";
import { stemTotal } from "@/builder/selection";

/** 주인공 꽃 → 필러 순, 같은 역할에서는 송이 수가 많은 순(같으면 고른 순서)으로 두 개까지 쓰고, 잎은 뺀다 */
export function bouquetTitle(input: BouquetInput, catalog: CatalogView): string {
  // 꽃 종류별 [필러인가, 송이 수]. Map은 넣은 순서를 기억해서 "같으면 고른 순서"가 된다
  const kinds = new Map<string, { filler: boolean; stems: number }>();
  for (const item of input.items) {
    const flower = catalog.flowers.find((f) => f.slug === item.flower);
    if (!flower || flower.role === "greenery") continue;
    const stems = (kinds.get(flower.name_ko)?.stems ?? 0) + item.stems;
    kinds.set(flower.name_ko, { filler: flower.role === "filler", stems });
  }
  // sort는 같은 값의 순서를 지킨다(stable). 주인공(false)이 필러(true)보다 앞
  const names = [...kinds.entries()]
    .sort(([, a], [, b]) => Number(a.filler) - Number(b.filler) || b.stems - a.stems)
    .map(([name]) => name);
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

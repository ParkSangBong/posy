// 결과 화면의 "고른 꽃" 목록과 조심할 꽃말 경고. 입력(slug)을 카탈로그의 이름·색·꽃말로 바꾼다
import type { BouquetInput } from "@/api/types/BouquetInput";
import type { CatalogView } from "@/api/types/CatalogView";
import type { Culture } from "@/api/types/Culture";
import type { MeaningView } from "@/api/types/MeaningView";
import type { Role } from "@/api/types/Role";
import type { Warning } from "@/api/types/Warning";

export type FlowerRow = {
  key: string;
  /** "튤립 · 노랑" */
  label: string;
  hex: string;
  /** "3송이" 또는 "잎 5줄기" */
  count: string;
  /** 문화권마다 하나(한국 → 서양). 색만의 꽃말이 있으면 그것 */
  meanings: MeaningView[];
};

const ROLE_ORDER: Role[] = ["main", "filler", "greenery"];
const CULTURES: Culture[] = ["kr", "west"];

/** 카탈로그에서 찾은 줄만, 주인공 꽃 → 필러 → 잎 순으로(같은 역할 안에서는 원래 순서) */
function resolved(input: BouquetInput, catalog: CatalogView) {
  return input.items
    .flatMap((item) => {
      const flower = catalog.flowers.find((f) => f.slug === item.flower);
      const color = flower?.colors.find((c) => c.slug === item.color);
      // flatMap: 빈 배열을 돌려주면 그 줄은 빠진다(Rust의 filter_map과 비슷)
      return flower && color ? [{ item, flower, color }] : [];
    })
    .sort((a, b) => ROLE_ORDER.indexOf(a.flower.role) - ROLE_ORDER.indexOf(b.flower.role));
}

export function chosenFlowers(input: BouquetInput, catalog: CatalogView): FlowerRow[] {
  return resolved(input, catalog).map(({ item, flower, color }) => ({
    key: `${item.flower}/${item.color}`,
    label: `${flower.name_ko} · ${color.name_ko}`,
    hex: color.hex,
    count: flower.role === "greenery" ? `잎 ${item.stems}줄기` : `${item.stems}송이`,
    meanings: CULTURES.flatMap((culture) => {
      const meaning =
        color.meanings.find((m) => m.culture === culture) ??
        flower.meanings.find((m) => m.culture === culture);
      return meaning ? [meaning] : [];
    }),
  }));
}

/** 조심할 꽃말을 검사 경고(caution_meaning) 모양으로. 문장은 warningMessage가 만든다 */
export function cautionWarnings(input: BouquetInput, catalog: CatalogView): Warning[] {
  const warnings: Warning[] = [];
  const seen = new Set<string>();
  const add = (flower: string, color: string | null, culture: Culture) => {
    // 같은 꽃의 여러 색이 꽃 전체 꽃말을 함께 가지면 한 번만 알린다
    const key = `${flower}/${color}/${culture}`;
    if (seen.has(key)) return;
    seen.add(key);
    warnings.push({ kind: "caution_meaning", flower, color, culture });
  };
  for (const { item, flower, color } of resolved(input, catalog)) {
    for (const m of color.meanings) if (m.caution) add(item.flower, item.color, m.culture);
    for (const m of flower.meanings) if (m.caution) add(item.flower, null, m.culture);
  }
  return warnings;
}

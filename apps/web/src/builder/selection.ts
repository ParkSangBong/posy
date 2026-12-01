// 꽃다발 만들기 화면에서 고른 값을 다루는 순수 함수. 화면(React)과 떼어 두어 따로 테스트한다.
import type { CatalogView } from "@/api/types/CatalogView";
import type { ItemInput } from "@/api/types/ItemInput";

/** 송이 수 합계. 잎(greenery)과 카탈로그에 없는 꽃은 세지 않는다(core의 check_stem_total과 같은 규칙) */
export function stemTotal(items: ItemInput[], catalog: CatalogView): number {
  return items.reduce((total, item) => {
    const role = catalog.flowers.find((f) => f.slug === item.flower)?.role;
    return role === undefined || role === "greenery" ? total : total + item.stems;
  }, 0);
}

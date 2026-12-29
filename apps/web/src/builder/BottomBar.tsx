// 화면 아래 고정 바: 송이 수 합계, 예상 가격, 권장 범위 막대, 모양 고르기 버튼
import type { PriceRange } from "@/api/types/PriceRange";
import type { SizeView } from "@/api/types/SizeView";
import { formatPriceRange } from "@/result/price";
import type { RangeStatus } from "./selection";

export function BottomBar({
  total,
  price,
  range,
  status,
  hint,
  onNext,
}: {
  total: number;
  /** 예상 가격. 없거나(null) 아직 모르면 줄을 숨긴다 */
  price: PriceRange | null;
  range: SizeView | undefined;
  status: RangeStatus | undefined;
  /** 범위 밖일 때의 안내 한 줄 */
  hint: string | undefined;
  onNext: () => void;
}) {
  // 최소 미만·최대 초과는 서버가 거절하므로 넘어가지 않는다
  const blocked = status === undefined || status === "below_min" || status === "above_max";
  const recommended =
    range &&
    (range.stems_recommended_min === range.stems_recommended_max
      ? `권장 ${range.stems_recommended_min}`
      : `권장 ${range.stems_recommended_min}~${range.stems_recommended_max}`);
  // 막대 위 위치(%): 0송이 = 왼쪽 끝, 최대 = 오른쪽 끝
  const at = (stems: number) => (range ? Math.min(stems / range.stems_hard_max, 1) * 100 : 0);

  return (
    <section
      aria-label="송이 수와 모양 고르기"
      data-bottom-bar
      className="fixed inset-x-0 bottom-0 mx-auto flex max-w-md flex-col gap-2 border-t border-line bg-white px-4 pt-3 pb-[max(20px,env(safe-area-inset-bottom))]"
    >
      <div className="flex items-center gap-3">
        <div className="flex min-w-0 flex-1 flex-col gap-1.5">
          <div className="flex items-baseline gap-1.5">
            <span className="text-xl font-bold">{total}송이</span>
            {recommended && <span className="text-[13px] text-muted">{recommended}</span>}
          </div>
          {price && <p className="text-[13px] font-bold">예상 {formatPriceRange(price)}</p>}
          {range && (
            <div aria-hidden="true" className="relative h-1.5 rounded-full bg-track">
              <div
                className="absolute inset-y-0 rounded-full bg-[#d7e5de]"
                style={{
                  left: `${at(range.stems_recommended_min)}%`,
                  width: `${at(range.stems_recommended_max) - at(range.stems_recommended_min)}%`,
                }}
              />
              <div
                className="absolute -top-[3px] h-3 w-1 rounded-sm bg-accent"
                style={{ left: `calc(${at(total)}% - 2px)` }}
              />
            </div>
          )}
          {hint && <p className="text-xs text-muted">{hint}</p>}
        </div>
        <button
          type="button"
          disabled={blocked}
          onClick={onNext}
          className="h-13 flex-none rounded-[14px] bg-accent px-5 text-base font-bold text-white disabled:opacity-40"
        >
          모양 고르기
        </button>
      </div>
    </section>
  );
}

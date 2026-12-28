// 종류(꽃다발·한 송이)·크기·포장지 고르기. 값과 바꾸는 함수만 받는 표시용 컴포넌트다(상태는 Builder가 든다)
import type { Shape } from "@/api/types/Shape";
import type { Size } from "@/api/types/Size";
import type { SizeView } from "@/api/types/SizeView";
import type { WrappingView } from "@/api/types/WrappingView";

/** 결과 화면 부제에 쓰는 모양 이름. 고르는 화면에서는 이름 대신 그림으로 고른다(ADR-0024) */
export const SHAPE_LABELS: Record<Shape, string> = {
  round: "라운드",
  one_side: "원사이드",
  natural: "내추럴",
  single: "한 송이",
};

const SIZES: Size[] = ["s", "m", "l"];

/** 카드 모양의 구역. 제목(h2) 오른쪽에 보조 문구를 둘 수 있다 */
export function Section({
  title,
  aside,
  children,
}: {
  title: string;
  aside?: string;
  children: React.ReactNode;
}) {
  return (
    <section className="flex flex-col gap-3 rounded-2xl border border-line bg-white p-4">
      <div className="flex items-baseline justify-between">
        <h2 className="text-[15px] font-bold">{title}</h2>
        {aside && <span className="text-[13px] text-muted">{aside}</span>}
      </div>
      {children}
    </section>
  );
}

/** 꽃다발인가 한 송이인가. 꽃다발의 모양은 다음 화면에서 그림으로 고른다 */
export function KindPicker({
  single,
  onChange,
}: {
  single: boolean;
  onChange: (single: boolean) => void;
}) {
  return (
    <Section title="종류">
      <div role="group" aria-label="종류" className="grid grid-cols-2 gap-2">
        {[
          { label: "꽃다발", value: false },
          { label: "한 송이", value: true },
        ].map(({ label, value }) => {
          const selected = value === single;
          return (
            <button
              key={label}
              type="button"
              aria-pressed={selected}
              onClick={() => onChange(value)}
              className={`h-14 rounded-xl text-sm ${
                selected
                  ? "border-2 border-accent bg-accent-soft font-bold text-accent"
                  : "border border-field bg-white"
              }`}
            >
              {label}
            </button>
          );
        })}
      </div>
    </Section>
  );
}

export function SizePicker({
  value,
  range,
  onChange,
}: {
  value: Size;
  range: SizeView | undefined;
  onChange: (size: Size) => void;
}) {
  const aside =
    range &&
    `${value.toUpperCase()} · 권장 ${range.stems_recommended_min}~${range.stems_recommended_max}송이, 최대 ${range.stems_hard_max}`;
  return (
    <Section title="크기" aside={aside}>
      <div role="group" aria-label="크기" className="grid grid-cols-3 gap-1 rounded-xl bg-track p-1">
        {SIZES.map((size) => {
          const selected = size === value;
          return (
            <button
              key={size}
              type="button"
              aria-pressed={selected}
              onClick={() => onChange(size)}
              className={`h-11 rounded-[9px] text-[15px] ${
                selected
                  ? "bg-white font-bold text-accent shadow-[0_1px_3px_rgba(36,32,29,0.12)]"
                  : "text-subtle"
              }`}
            >
              {size.toUpperCase()}
            </button>
          );
        })}
      </div>
    </Section>
  );
}

export function WrappingPicker({
  wrappings,
  value,
  onChange,
}: {
  wrappings: WrappingView[];
  value: string;
  onChange: (slug: string) => void;
}) {
  return (
    <Section title="포장지">
      <div role="group" aria-label="포장지" className="grid grid-cols-3 gap-2">
        {wrappings.map((wrapping) => {
          const selected = wrapping.slug === value;
          return (
            <button
              key={wrapping.slug}
              type="button"
              aria-pressed={selected}
              onClick={() => onChange(wrapping.slug)}
              className={`flex flex-col items-center gap-2 rounded-xl bg-white px-1.5 text-[13px] ${
                selected ? "border-2 border-accent py-2.5 font-bold" : "border border-field py-[11px]"
              }`}
            >
              <span
                aria-hidden="true"
                className="size-10 rounded-[10px] border border-black/10"
                style={{ background: wrapping.hex }}
              />
              {wrapping.name_ko}
            </button>
          );
        })}
      </div>
    </Section>
  );
}

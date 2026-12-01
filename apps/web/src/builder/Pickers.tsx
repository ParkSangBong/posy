// 모양·크기·포장지 고르기. 값과 바꾸는 함수만 받는 표시용 컴포넌트다(상태는 Builder가 든다)
import type { Shape } from "@/api/types/Shape";
import type { Size } from "@/api/types/Size";
import type { SizeView } from "@/api/types/SizeView";
import type { WrappingView } from "@/api/types/WrappingView";

// 모양 이름은 결과 화면 제목에서도 쓴다
export const SHAPES: { value: Shape; label: string; icon: React.ReactNode }[] = [
  {
    value: "round",
    label: "라운드",
    icon: (
      <>
        <ellipse cx="10" cy="9" rx="7" ry="5.5" />
        <path d="M10 14.5V18" />
      </>
    ),
  },
  {
    value: "one_side",
    label: "원사이드",
    icon: (
      <>
        <path d="M10 2L16 14H4L10 2Z" />
        <path d="M10 14V18" />
      </>
    ),
  },
  {
    value: "natural",
    label: "내추럴",
    icon: (
      <>
        <path d="M3 10C4 5 8 3 11 4C15 5 17 8 16 11C15 13 12 13 10 14" />
        <path d="M10 14V18" />
      </>
    ),
  },
  {
    value: "single",
    label: "한 송이",
    icon: (
      <>
        <circle cx="10" cy="6" r="3.5" />
        <path d="M10 9.5V18" />
      </>
    ),
  },
];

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

export function ShapePicker({
  value,
  onChange,
}: {
  value: Shape;
  onChange: (shape: Shape) => void;
}) {
  return (
    <Section title="모양">
      <div role="group" aria-label="모양" className="grid grid-cols-2 gap-2">
        {SHAPES.map((shape) => {
          const selected = shape.value === value;
          return (
            <button
              key={shape.value}
              type="button"
              aria-pressed={selected}
              onClick={() => onChange(shape.value)}
              className={`flex h-14 items-center justify-center gap-2 rounded-xl text-sm ${
                selected
                  ? "border-2 border-accent bg-accent-soft font-bold text-accent"
                  : "border border-field bg-white"
              }`}
            >
              <svg
                width="20"
                height="20"
                viewBox="0 0 20 20"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.6"
                aria-hidden="true"
                className={selected ? "" : "text-muted"}
              >
                {shape.icon}
              </svg>
              {shape.label}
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

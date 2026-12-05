"use client";
// 고른 꽃 목록(역할별)과 꽃을 더하는 아래쪽 창

import { useEffect, useRef, useState } from "react";
import type { CatalogView } from "@/api/types/CatalogView";
import type { Culture } from "@/api/types/Culture";
import type { FlowerView } from "@/api/types/FlowerView";
import type { ItemInput } from "@/api/types/ItemInput";
import type { Role } from "@/api/types/Role";
import { cautionMeanings, inSeason, krMeaning } from "./flowerInfo";
import { Section } from "./Pickers";
import { setStems } from "./selection";

const ROLES: { role: Role; title: string; hint?: string; add: string }[] = [
  { role: "main", title: "주인공 꽃", add: "주인공 꽃" },
  { role: "filler", title: "필러", hint: "사이사이 채우는 작은 꽃", add: "필러" },
  { role: "greenery", title: "소재", hint: "송이 수에 세지 않아요", add: "소재" },
];

const CULTURE_KO: Record<Culture, string> = { kr: "한국", west: "서양" };

/** 색 견본 동그라미 */
function Swatch({ hex, size }: { hex: string; size: string }) {
  return (
    <span
      aria-hidden="true"
      className={`${size} flex-none rounded-full border border-black/15`}
      style={{ background: hex }}
    />
  );
}

export function FlowerList({
  catalog,
  items,
  onChange,
}: {
  catalog: CatalogView;
  items: ItemInput[];
  onChange: (items: ItemInput[]) => void;
}) {
  // 지금 열려 있는 고르기 창의 역할. null이면 닫혀 있다
  const [adding, setAdding] = useState<Role | null>(null);
  const flowerOf = (slug: string) => catalog.flowers.find((f) => f.slug === slug);

  return (
    <Section title="꽃">
      {ROLES.map(({ role, title, hint, add }) => (
        <div key={role} className="flex flex-col gap-2.5">
          <h3 className="text-[13px] font-medium text-muted">
            {title}
            {hint && <span className="font-normal"> · {hint}</span>}
          </h3>
          {items.map((item) => {
            const flower = flowerOf(item.flower);
            if (flower?.role !== role) return null;
            return (
              <FlowerRow
                key={`${item.flower}/${item.color}`}
                flower={flower}
                item={item}
                onStems={(stems) => onChange(setStems(items, item.flower, item.color, stems))}
              />
            );
          })}
          <button
            type="button"
            onClick={() => setAdding(role)}
            className="h-12 rounded-xl border border-dashed border-[#cfc6bb] bg-white text-sm font-medium text-accent"
          >
            + {add} 더하기
          </button>
        </div>
      ))}
      {adding && (
        <AddFlowerSheet
          title={`${ROLES.find((r) => r.role === adding)?.add} 고르기`}
          flowers={catalog.flowers.filter((f) => f.role === adding)}
          onPick={(flower, color) => {
            const current = items.find((i) => i.flower === flower && i.color === color);
            onChange(setStems(items, flower, color, (current?.stems ?? 0) + 1));
            setAdding(null);
          }}
          onClose={() => setAdding(null)}
        />
      )}
    </Section>
  );
}

function FlowerRow({
  flower,
  item,
  onStems,
}: {
  flower: FlowerView;
  item: ItemInput;
  onStems: (stems: number) => void;
}) {
  const color = flower.colors.find((c) => c.slug === item.color);
  const name = `${flower.name_ko} ${color?.name_ko ?? item.color}`;
  const unit = flower.role === "greenery" ? "한 줄기" : "한 송이";
  const meaning = krMeaning(flower, item.color);
  const stepper =
    "size-11 rounded-full border border-field bg-white text-xl leading-none";

  return (
    <div className="flex flex-col gap-2 rounded-xl border border-[#f0eae2] p-3">
      <div className="flex items-center gap-3">
        <Swatch hex={color?.hex ?? "#ccc"} size="size-5" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <div className="text-[15px] font-medium">{flower.name_ko}</div>
          <div className="text-[13px] text-subtle">
            {meaning ? `${color?.name_ko} · ${meaning}` : color?.name_ko}
          </div>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            aria-label={`${name} ${unit} 빼기`}
            onClick={() => onStems(item.stems - 1)}
            className={stepper}
          >
            −
          </button>
          <output aria-label={`${name} 송이 수`} className="w-7 text-center font-bold">
            {item.stems}
          </output>
          <button
            type="button"
            aria-label={`${name} ${unit} 더하기`}
            onClick={() => onStems(item.stems + 1)}
            className={stepper}
          >
            +
          </button>
        </div>
      </div>
      {cautionMeanings(flower, item.color).map((m) => (
        <p
          key={`${m.culture}/${m.meaning}`}
          className="rounded-[10px] bg-[#fff4e5] px-2.5 py-2 text-[13px] leading-normal text-[#7a3e00]"
        >
          {CULTURE_KO[m.culture]} 꽃말에 ‘{m.meaning}’도 있어서 선물할 때 조심하는 경우가 있어요.
        </p>
      ))}
    </div>
  );
}

/** 아래에서 올라오는 꽃 고르기 창. <dialog>의 showModal로 열어 Esc·뒤 화면 막기를 브라우저에 맡긴다 */
function AddFlowerSheet({
  title,
  flowers,
  onPick,
  onClose,
}: {
  title: string;
  flowers: FlowerView[];
  onPick: (flower: string, color: string) => void;
  onClose: () => void;
}) {
  // useRef: 그린 뒤의 실제 DOM 요소(<dialog>)를 가리킨다. showModal()은 DOM에서만 부를 수 있다
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  // 창이 열릴 때 한 번만 이번 달을 본다(브라우저 시계 기준)
  const [month] = useState(() => new Date().getMonth() + 1);

  return (
    <dialog
      ref={dialog}
      aria-labelledby="add-flower-title"
      // Esc로 닫혀도(close 이벤트) 상태를 맞춘다
      onClose={onClose}
      className="mx-auto mt-auto mb-0 max-h-[80dvh] w-full max-w-md rounded-t-2xl bg-white p-0 text-ink backdrop:bg-black/40"
    >
      <div className="sticky top-0 flex items-center justify-between border-b border-line bg-white px-4 py-3">
        <h2 id="add-flower-title" className="text-base font-bold">
          {title}
        </h2>
        <button
          type="button"
          aria-label="닫기"
          onClick={() => dialog.current?.close()}
          className="size-11 text-xl text-muted"
        >
          ✕
        </button>
      </div>
      <ul className="flex flex-col divide-y divide-line px-4 pb-6">
        {flowers.map((flower) => {
          const meaning = flower.meanings.find((m) => m.culture === "kr" && !m.caution);
          return (
            <li key={flower.slug} className="flex flex-col gap-2.5 py-3.5">
              <div className="flex items-baseline gap-2">
                <span className="text-[15px] font-medium">{flower.name_ko}</span>
                {meaning && <span className="text-[13px] text-muted">{meaning.meaning}</span>}
                {!inSeason(flower, month) && (
                  <span className="ml-auto flex-none rounded-full bg-track px-2 py-0.5 text-xs text-subtle">
                    제철 아님
                  </span>
                )}
              </div>
              <div className="flex flex-wrap gap-2">
                {flower.colors.map((color) => (
                  <button
                    key={color.slug}
                    type="button"
                    aria-label={`${flower.name_ko} ${color.name_ko} 더하기`}
                    onClick={() => onPick(flower.slug, color.slug)}
                    className="flex h-10 items-center gap-1.5 rounded-full border border-field px-3 text-[13px]"
                  >
                    <Swatch hex={color.hex} size="size-4" />
                    {color.name_ko}
                  </button>
                ))}
              </div>
            </li>
          );
        })}
      </ul>
    </dialog>
  );
}

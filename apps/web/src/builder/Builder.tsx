"use client";
// "use client": 이 컴포넌트는 브라우저에서 돌며 상태(useState)와 클릭을 다룬다.
// 서버 컴포넌트(page.tsx)가 카탈로그를 읽어 props로 넘겨준다

import { useState } from "react";
import type { CatalogView } from "@/api/types/CatalogView";
import { FlowerList } from "./FlowerList";
import { ShapePicker, SizePicker, WrappingPicker } from "./Pickers";
import { type Selection, sizeRange } from "./selection";

export function Builder({ catalog }: { catalog: CatalogView }) {
  const [selection, setSelection] = useState<Selection>({
    shape: "round",
    size: "s",
    wrapping: catalog.wrappings[0]?.slug ?? "",
    items: [],
  });
  // 바꿀 필드만 넘기면 나머지는 그대로 둔 새 값으로 바꾼다
  const update = (patch: Partial<Selection>) =>
    setSelection((current) => ({ ...current, ...patch }));

  return (
    <div className="mx-auto flex min-h-dvh max-w-md flex-col">
      <header className="flex flex-col gap-3.5 px-5 pt-5 pb-1">
        <div className="text-xl font-bold tracking-tight text-accent">posy</div>
        <div className="flex flex-col gap-1.5">
          <h1 className="text-2xl font-bold tracking-tight">꽃다발 만들기</h1>
          <p className="text-sm leading-relaxed text-muted">
            꽃과 송이 수를 고르면 사진 같은 미리보기를 만들어 드려요.
          </p>
        </div>
      </header>
      <main className="flex flex-col gap-3 px-4 pt-4 pb-32">
        <ShapePicker value={selection.shape} onChange={(shape) => update({ shape })} />
        {/* 한 송이 모양은 크기를 고르지 않는다. 고른 크기는 selection에 남아 있다 */}
        {selection.shape !== "single" && (
          <SizePicker
            value={selection.size}
            range={sizeRange(selection.shape, selection.size, catalog)}
            onChange={(size) => update({ size })}
          />
        )}
        <FlowerList
          catalog={catalog}
          items={selection.items}
          onChange={(items) => update({ items })}
        />
        <WrappingPicker
          wrappings={catalog.wrappings}
          value={selection.wrapping}
          onChange={(wrapping) => update({ wrapping })}
        />
      </main>
    </div>
  );
}

import { describe, expect, test } from "vitest";
import type { CatalogView } from "@/api/types/CatalogView";
import type { PhotoView } from "@/api/types/PhotoView";
import type { PreviewView } from "@/api/types/PreviewView";
import { previewMetadata } from "./metadata";

const catalog: CatalogView = {
  flowers: [
    {
      slug: "rose",
      name_ko: "장미",
      role: "main",
      available_months: [],
      colors: [{ slug: "red", name_ko: "빨강", hex: "#C8102E", meanings: [] }],
      meanings: [],
    },
  ],
  sizes: [],
  wrappings: [{ slug: "kraft", name_ko: "크라프트", hex: "#C8A27A" }],
};

const preview = (photo: PhotoView): PreviewView => ({
  id: "abc",
  seed: 7,
  input: { shape: "round", size: "s", wrapping: "kraft", items: [{ flower: "rose", color: "red", stems: 4 }] },
  created_at: "2026-12-01T00:00:00Z",
  guide_url: "/api/previews/abc/guide.png",
  photo,
  views: [],
  price: null,
});

describe("previewMetadata", () => {
  test("제목·설명은 꽃다발 이름과 구성으로 만든다", () => {
    const meta = previewMetadata(preview({ status: "queued", url: null }), catalog);

    expect(meta.title).toBe("장미 4송이");
    expect(meta.description).toBe("라운드 · S · 크라프트 포장 꽃다발 미리보기");
    expect(meta.openGraph?.title).toBe("장미 4송이 | posy");
    expect(meta.openGraph?.description).toBe("라운드 · S · 크라프트 포장 꽃다발 미리보기");
  });

  test("사진이 있으면 공유 카드 이미지는 사진", () => {
    const meta = previewMetadata(
      preview({ status: "done", url: "/api/previews/abc/photo" }),
      catalog,
    );

    expect(meta.openGraph?.images).toEqual([
      { url: "/api/previews/abc/photo", alt: "장미 4송이 꽃다발 AI 사진" },
    ]);
  });

  test("사진이 아직 없으면 밑그림", () => {
    const meta = previewMetadata(preview({ status: "running", url: null }), catalog);

    expect(meta.openGraph?.images).toEqual([
      { url: "/api/previews/abc/guide.png", alt: "장미 4송이 꽃다발 밑그림" },
    ]);
  });
});

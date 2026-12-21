import type { Metadata } from "next";
import { Noto_Sans_KR } from "next/font/google";
import { Footer } from "./Footer";
import { Notice } from "./Notice";
import "./globals.css";

// next/font: 빌드 때 글꼴 파일을 받아 우리 서버에서 직접 준다(브라우저가 Google에 요청하지 않는다).
// 한글은 글자 범위별로 나뉜 파일을 화면에 나온 글자만큼 받는다. preload는 latin만
const notoSansKr = Noto_Sans_KR({ subsets: ["latin"] });

export const metadata: Metadata = {
  // 공유 카드 이미지처럼 절대 주소가 필요한 값의 기준 주소. 배포 때는 SITE_URL로 바꾼다
  metadataBase: new URL(process.env.SITE_URL ?? "http://localhost:3000"),
  // 하위 화면이 title을 정하면 "제목 | posy"가 된다
  title: { default: "posy · 주기 전에 먼저 보는 꽃다발", template: "%s | posy" },
  description:
    "꽃, 색, 송이 수를 고르면 어떤 꽃다발이 될지 사진처럼 미리 보여 드려요. 꽃 선물이 처음이어도 괜찮아요.",
  // 첫 화면 링크의 공유 카드. 실제 AI 사진을 가로 판(1200×630)에 놓았다(카카오는 카드를 가로로 자른다).
  // 결과 화면은 previewMetadata가 openGraph를 통째로 정해서 이 값을 덮어쓴다
  openGraph: {
    title: "posy · 주기 전에 먼저 보는 꽃다발",
    description: "꽃, 색, 송이 수를 고르면 어떤 꽃다발이 될지 사진처럼 미리 보여 드려요.",
    images: [{ url: "/og.jpg", width: 1200, height: 630, alt: "크림 장미와 튤립 꽃다발 AI 사진" }],
  },
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html lang="ko" className={notoSansKr.className}>
      {/* 화면 아래에 고정 바(꽃다발 만들기)가 있으면, 맨 아래 footer가 그 뒤에 가리지 않게 바 높이만큼 띄운다 */}
      <body className="has-[[data-bottom-bar]]:pb-28">
        {/* Vercel은 환경 변수를 배포할 때 넣는다. SITE_NOTICE를 바꾼 뒤에는 다시 배포(Redeploy)해야 보인다 */}
        <Notice text={process.env.SITE_NOTICE} />
        {children}
        <Footer />
      </body>
    </html>
  );
}

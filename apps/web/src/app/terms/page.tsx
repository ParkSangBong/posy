import type { Metadata } from "next";
import Link from "next/link";

// 이용 안내. 이미지 사용 범위는 모델 라이선스(FLUX Kommunity License, Apache-2.0)를 확인한 만큼만 적는다
export const metadata: Metadata = { title: "이용 안내" };

const CONTACT_EMAIL = "privacy@quitelog.com";
const EFFECTIVE_DATE = "2026년 12월 31일";

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="text-[16px] font-bold">{title}</h2>
      {children}
    </section>
  );
}

export default function TermsPage() {
  return (
    <main className="mx-auto flex max-w-md flex-col gap-6 px-6 py-10 text-[14px] leading-relaxed text-ink">
      <h1 className="text-xl font-bold">이용 안내</h1>
      <p>posy(posy.quitelog.com)를 쓰기 전에 알아 두면 좋은 내용입니다.</p>

      <Section title="1. posy는 어떤 서비스인가요">
        <p>
          꽃·색·송이 수·모양·크기를 고르면 꽃다발 미리보기를 만들어 주는 비상업 개인 서비스입니다. 꽃을 팔거나
          주문받지 않고, 이용료와 광고도 없습니다.
        </p>
      </Section>

      <Section title="2. AI로 만든 사진">
        <p>
          정면 사진은 AI(FLUX 3 Image Klein)가 고른 모양과 꽃 배치대로 그리고, 옆에서 본 사진은 AI(Qwen-Image-Edit)가
          정면 사진을 보고 다시 그립니다. 모양을 고르는 화면의 작은 사진도 같은 AI(FLUX 3 Image Klein)가 그리며,
          하루에 사진으로 볼 수 있는 횟수에는 한도가 있습니다. 실제 꽃다발과 다를 수 있고, 송이 수가 조금 다르게 보일 수도 있습니다. 꽃
          종류와 송이 수는 결과 화면의 &ldquo;고른 꽃&rdquo; 목록이 기준입니다. 저장한 사진 오른쪽 아래에는
          &ldquo;posy · AI 생성&rdquo; 표시가 붙습니다.
        </p>
      </Section>

      <Section title="3. 한 문장 추천">
        <p>
          한 문장을 쓰면 AI(Qwen3-VL)가 카탈로그에서 꽃다발을 골라 고르는 화면을 채웁니다. 문장과 다른 꽃다발이
          나오거나 예산을 넘을 수 있으니, 채워진 값을 보고 고쳐서 쓰세요. 하루에 받을 수 있는 추천 수에는 한도가
          있습니다.
        </p>
      </Section>

      <Section title="4. 만든 이미지 쓰기">
        <p>
          꽃집에 보여 주기, 선물 상의하기처럼 개인적으로 자유롭게 쓰셔도 됩니다. AI 생성 표시는 지우지 말아 주세요.
        </p>
      </Section>

      <Section title="5. 공유 링크">
        <p>
          만든 꽃다발은 공유 링크를 아는 사람이면 누구나 볼 수 있습니다. 지우고 싶으면 문의 메일로 링크를 보내
          주세요.
        </p>
      </Section>

      <Section title="6. 하지 말아 주세요">
        <p>
          프로그램으로 미리보기를 대량으로 만들기, 서비스를 방해하거나 우회하는 행동은 하지 말아 주세요. 하루에
          만들 수 있는 개수에는 한도가 있습니다.
        </p>
      </Section>

      <Section title="7. 서비스가 멈출 수 있어요">
        <p>
          사진과 추천은 운영자의 개인 컴퓨터에서 만들기 때문에 시간이 걸리거나 나오지 않을 수 있습니다. 운영 사정으로
          서비스가 예고 없이 바뀌거나 멈출 수 있습니다.
        </p>
      </Section>

      <Section title="8. 책임의 범위">
        <p>
          미리보기는 참고용입니다. 고르는 화면과 결과 화면의 예상 가격도 꽃 도매가 평균에 꽃집 몫을 더해 어림한 값이라 실제 가격과
          다를 수 있습니다. 실제 꽃다발의 모양, 가격, 구할 수 있는 꽃은 꽃집과 상의해 주세요.
        </p>
      </Section>

      <Section title="9. 문의">
        <p>
          <a href={`mailto:${CONTACT_EMAIL}`} className="font-medium text-accent">
            {CONTACT_EMAIL}
          </a>{" "}
          · 개인정보에 관한 내용은{" "}
          <Link href="/privacy" className="font-medium text-accent">
            개인정보처리방침
          </Link>
          을 봐 주세요.
        </p>
      </Section>

      <Section title="10. 시행일과 변경">
        <p>이 안내는 {EFFECTIVE_DATE}부터 적용합니다. 바뀌면 이 페이지에 변경 내용을 적습니다.</p>
        <ul className="list-disc pl-5">
          <li>2026년 12월 31일: AI로 만든 사진에 모양을 고르는 화면의 작은 사진을 더했습니다.</li>
          <li>2026년 12월 30일: 정면 사진을 만드는 AI의 이름을 바꾸었습니다.</li>
          <li>2026년 12월 17일: 3. 한 문장 추천을 더했습니다.</li>
          <li>2026년 12월 16일: 책임의 범위의 예상 가격 안내를 고르는 화면까지 넓혔습니다.</li>
          <li>2026년 12월 15일: 책임의 범위에 예상 가격 안내를 더했습니다.</li>
          <li>2026년 12월 11일: 처음 시행했습니다.</li>
        </ul>
      </Section>

      <Link href="/" className="font-medium text-accent">
        꽃다발 만들기로 돌아가기
      </Link>
    </main>
  );
}

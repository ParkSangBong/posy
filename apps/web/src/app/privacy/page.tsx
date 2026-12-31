import type { Metadata } from "next";
import Link from "next/link";

// 개인정보처리방침. 보관 기간·위탁 업체가 바뀌면(로그 설정, 호스팅 이전 등) 이 글과 시행일을 함께 고친다
export const metadata: Metadata = { title: "개인정보처리방침" };

// 보호책임자 연락처. 개인 메일이 공개되지 않도록 posy 전용 주소를 쓴다
const CONTACT_EMAIL = "privacy@quitelog.com";
const EFFECTIVE_DATE = "2026년 12월 31일";

// 처리 위탁과 국외 이전 표의 한 줄
const processors = [
  { name: "Vercel Inc.", where: "미국 회사, 처리 지역 서울", work: "웹 호스팅", items: "IP 주소, 접속 기록", keep: "1시간" },
  { name: "Google LLC (Google Cloud)", where: "서울", work: "API 서버", items: "접속 기록", keep: "30일" },
  { name: "Neon", where: "싱가포르", work: "데이터베이스", items: "IP 주소, 추천 문장", keep: "IP 24시간, 문장 7일" },
];

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="text-[16px] font-bold">{title}</h2>
      {children}
    </section>
  );
}

export default function PrivacyPage() {
  return (
    <main className="mx-auto flex max-w-md flex-col gap-6 px-6 py-10 text-[14px] leading-relaxed text-ink">
      <h1 className="text-xl font-bold">개인정보처리방침</h1>
      <p>
        posy(posy.quitelog.com)는 꽃다발 미리보기를 만드는 비상업 서비스입니다. 회원가입과 로그인이 없고,
        이름·연락처 같은 정보를 받지 않습니다. 한 문장 추천 칸에도 이름이나 연락처를 쓰지 말아 달라고 안내합니다.
      </p>

      <Section title="1. 처리하는 정보와 목적">
        <ul className="list-disc pl-5">
          <li>
            IP 주소: 한 사람이 하루 생성 한도를 다 써 버리지 않도록, 새 미리보기를 만들거나, 모양을 AI 사진으로 보거나,
            한 문장 추천을 요청할 때 IP당 개수를 세는 데 씁니다.
          </li>
          <li>한 문장 추천에 쓴 문장: 꽃다발을 추천하는 데 씁니다. 이름이나 연락처는 쓰지 말아 주세요.</li>
          <li>접속 기록(접속 시각, 요청 주소, 브라우저 정보, IP 주소가 포함될 수 있음): 서비스 운영과 오류·공격 확인에 씁니다.</li>
          <li>
            고른 꽃다발과 만든 이미지: 개인을 알아볼 수 있는 정보가 아닙니다. 공유 링크를 아는 사람은 누구나 볼 수
            있습니다.
          </li>
        </ul>
      </Section>

      <Section title="2. 보유 기간과 파기">
        <ul className="list-disc pl-5">
          <li>IP 주소(데이터베이스): 24시간이 지나면 지웁니다.</li>
          <li>
            모양을 AI 사진으로 볼 때 센 IP 주소: 데이터베이스에 저장하지 않고 서버의 메모리에서만 셉니다. 쓰는 사람이
            없으면 서버가 곧 꺼지고, 그때 함께 사라집니다.
          </li>
          <li>한 문장 추천에 쓴 문장: 7일이 지나면 지웁니다. 추천한 꽃다발과 고른 이유는 남깁니다.</li>
          <li>접속 기록: Vercel 1시간, Google Cloud 30일이 지나면 자동으로 지워집니다.</li>
          <li>
            꽃다발과 이미지: 서비스를 운영하는 동안 보관합니다. 공유 링크를 보내 요청하면 지웁니다. 지운 뒤에도 장애에
            대비한 백업에는 최대 30일 남았다가 자동으로 지워지고, 지웠다는 기록(공유 링크의 id, 시각, 이유)은 남깁니다.
            이미 받은 사람의 기기나 메신저에 저장된 사본은 지울 수 없습니다.
          </li>
        </ul>
      </Section>

      <Section title="3. 제3자 제공">
        <p>개인정보를 제3자에게 제공하지 않습니다.</p>
      </Section>

      <Section title="4. 처리 위탁과 국외 이전">
        <p>서비스를 운영하기 위해 아래 업체에 처리를 맡깁니다. 사이트를 이용할 때 네트워크로 전송됩니다.</p>
        <div className="overflow-x-auto">
          <table className="w-full border-collapse text-[13px]">
            <thead>
              <tr className="border-b border-line text-left">
                <th className="py-1 pr-2">받는 곳</th>
                <th className="py-1 pr-2">나라(지역)</th>
                <th className="py-1 pr-2">하는 일</th>
                <th className="py-1 pr-2">항목</th>
                <th className="py-1">기간</th>
              </tr>
            </thead>
            <tbody>
              {processors.map((p) => (
                <tr key={p.name} className="border-b border-line align-top">
                  <td className="py-1 pr-2">{p.name}</td>
                  <td className="py-1 pr-2">{p.where}</td>
                  <td className="py-1 pr-2">{p.work}</td>
                  <td className="py-1 pr-2">{p.items}</td>
                  <td className="py-1">{p.keep}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Section>

      <Section title="5. 쿠키">
        <p>
          쿠키를 쓰지 않습니다. 분석 도구와 광고도 없습니다. 모양을 고른 뒤 큰 사진을 기다리는 동안 보여 주려고, 고른
          작은 사진의 주소를 브라우저 탭에 잠깐 둡니다. 서버로 보내지 않고 탭을 닫으면 사라집니다.
        </p>
      </Section>

      <Section title="6. AI 사진과 추천">
        <p>
          AI 사진과 한 문장 추천은 운영자의 개인 컴퓨터(국내)에서 만듭니다. 고른 꽃다발 정보와 추천 문장만 보내고 IP
          주소는 보내지 않습니다.
        </p>
      </Section>

      <Section title="7. 이용자의 권리">
        <p>
          자기 정보의 열람·삭제를 요청할 수 있습니다. posy는 IP 주소와 사람을 연결하지 못하므로, 요청할 때 IP
          주소나 공유 링크를 알려 주셔야 찾을 수 있습니다.
        </p>
      </Section>

      <Section title="8. 안전성 확보 조치">
        <p>HTTPS 암호화, 비밀값 분리 보관, 웹 서버를 거친 요청만 받기, 보안 헤더를 적용합니다.</p>
      </Section>

      <Section title="9. 개인정보 보호책임자">
        <p>
          posy 운영자 ·{" "}
          <a href={`mailto:${CONTACT_EMAIL}`} className="font-medium text-accent">
            {CONTACT_EMAIL}
          </a>
        </p>
      </Section>

      <Section title="10. 시행일과 변경">
        <p>이 방침은 {EFFECTIVE_DATE}부터 적용합니다. 바뀌면 이 페이지에 변경 내용을 적습니다.</p>
        <ul className="list-disc pl-5">
          <li>
            2026년 12월 31일: 모양을 AI 사진으로 볼 때 IP로 횟수를 세는 것과, 고른 작은 사진의 주소를 브라우저 탭에 잠깐
            두는 것을 더했습니다.
          </li>
          <li>2026년 12월 17일: 한 문장 추천에 쓴 문장(7일 보관)과 추천을 만드는 곳을 더했습니다.</li>
          <li>
            2026년 12월 15일: 삭제를 요청한 뒤 백업에 남는 기간(최대 30일), 지웠다는 기록, 지울 수 없는 사본에 대한
            안내를 더했습니다.
          </li>
          <li>2026년 12월 11일: 처음 시행했습니다.</li>
        </ul>
      </Section>

      <Link href="/" className="font-medium text-accent">
        꽃다발 만들기로 돌아가기
      </Link>
    </main>
  );
}

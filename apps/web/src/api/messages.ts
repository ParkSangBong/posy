// 검사 에러·경고(kind + slug 값)를 화면에 보여 줄 한국어 문장으로 바꾼다.
// API는 문장을 만들지 않고 종류와 값만 준다(core/validate.rs). 이름은 카탈로그의 한국어 이름을 쓴다.
import type { CatalogView } from "./types/CatalogView";
import type { Culture } from "./types/Culture";
import type { ValidationError } from "./types/ValidationError";
import type { Warning } from "./types/Warning";

/** 마지막 글자에 받침이 있는가. 한글로 끝나지 않으면 undefined */
function hasFinal(word: string): boolean | undefined {
  const last = word.charCodeAt(word.length - 1);
  // 한글 음절(가~힣)은 받침 28가지씩 차례로 놓여 있어서, 28로 나눈 나머지가 0이면 받침이 없다
  if (last >= 0xac00 && last <= 0xd7a3) return (last - 0xac00) % 28 !== 0;
  return undefined;
}

/** 받침에 따라 조사를 붙인다. 한글로 끝나지 않으면 "은(는)"처럼 둘 다 쓴다 */
function josa(word: string, withFinal: string, withoutFinal: string): string {
  const final = hasFinal(word);
  if (final === undefined) return `${word}${withFinal}(${withoutFinal})`;
  return word + (final ? withFinal : withoutFinal);
}

/** 단어 뒤에 은/는을 붙인다. 마지막 글자에 받침이 있으면 '은', 없으면 '는' */
export function topic(word: string): string {
  return josa(word, "은", "는");
}

/** 단어 뒤에 과/와를 붙인다("튤립과", "장미와") */
export function withAnd(word: string): string {
  return josa(word, "과", "와");
}

const CULTURE_KO: Record<Culture, string> = { kr: "한국", west: "서양" };

function findFlower(catalog: CatalogView, slug: string) {
  return catalog.flowers.find((f) => f.slug === slug);
}

function flowerName(catalog: CatalogView, slug: string): string {
  return findFlower(catalog, slug)?.name_ko ?? slug;
}

/** "빨강 장미"처럼 색 + 꽃 이름. 카탈로그에 없으면 slug를 그대로 쓴다 */
function itemName(catalog: CatalogView, flower: string, color: string): string {
  const colorKo =
    findFlower(catalog, flower)?.colors.find((c) => c.slug === color)?.name_ko ??
    color;
  return `${colorKo} ${flowerName(catalog, flower)}`;
}

/** 새 미리보기 하루 한도(API 429)에 걸렸을 때 */
export const DAILY_LIMIT_MESSAGE =
  "오늘 만들 수 있는 꽃다발이 다 찼어요. 내일 다시 와 주세요.";

/** 한 IP(인터넷 연결)의 하루 한도(API 429 ip_limit)에 걸렸을 때. 같은 와이파이를 쓰는 사람은 함께 센다 */
export const IP_LIMIT_MESSAGE =
  "이 인터넷 연결에서 오늘 만들 수 있는 꽃다발이 다 찼어요. 내일 다시 와 주세요.";

export function errorMessage(error: ValidationError, catalog: CatalogView): string {
  switch (error.kind) {
    case "no_items":
      return "꽃을 하나 이상 골라 주세요.";
    case "unknown_flower":
      return `목록에 없는 꽃이 있어요: ${error.flower}`;
    case "unknown_color":
      return `${flowerName(catalog, error.flower)}에 없는 색이 있어요: ${error.color}`;
    case "unknown_wrapping":
      return `목록에 없는 포장지예요: ${error.wrapping}`;
    case "zero_stems":
      return `${itemName(catalog, error.flower, error.color)}의 송이 수를 1 이상으로 정해 주세요.`;
    case "duplicate_item":
      return `${itemName(catalog, error.flower, error.color)} 줄이 두 개예요. 하나로 합쳐 주세요.`;
    case "size_required":
      return "크기를 골라 주세요.";
    case "size_not_allowed_for_single":
      return "한 송이 모양은 크기를 고르지 않아요.";
    case "stem_total_below_min":
      return `이 크기는 꽃이 ${error.min}송이 이상 필요해요. 지금 ${error.got}송이예요(잎 제외).`;
    case "stem_total_above_max":
      return `이 크기에는 꽃을 ${error.max}송이까지 넣을 수 있어요. 지금 ${error.got}송이예요(잎 제외).`;
    case "leaves_above_max":
      return `소재는 모두 합쳐 ${error.max}줄기까지 넣을 수 있어요. 지금 ${error.got}줄기예요.`;
  }
}

export function warningMessage(warning: Warning, catalog: CatalogView): string {
  switch (warning.kind) {
    case "stem_total_below_recommended":
      return `권장 송이 수는 ${warning.min}송이 이상이에요. 지금 ${warning.got}송이라 조금 허전해 보일 수 있어요.`;
    case "stem_total_above_recommended":
      return `권장 송이 수는 ${warning.max}송이까지예요. 지금 ${warning.got}송이라 빽빽해 보일 수 있어요.`;
    case "off_season":
      return `${topic(flowerName(catalog, warning.flower))} 지금 제철이 아니라 꽃집에 따라 없거나 비쌀 수 있어요.`;
    case "caution_meaning": {
      const flower = findFlower(catalog, warning.flower);
      // color가 있으면 그 색의 꽃말, 없으면 꽃 전체의 꽃말에서 찾는다
      const meanings =
        warning.color === null
          ? flower?.meanings
          : flower?.colors.find((c) => c.slug === warning.color)?.meanings;
      const meaning = meanings?.find(
        (m) => m.caution && m.culture === warning.culture,
      )?.meaning;
      const name =
        warning.color === null
          ? flowerName(catalog, warning.flower)
          : itemName(catalog, warning.flower, warning.color);
      const sentence = `${topic(name)} ${CULTURE_KO[warning.culture]}에서 조심할 꽃말이 있어요`;
      return meaning ? `${sentence}: ‘${meaning}’` : `${sentence}.`;
    }
  }
}

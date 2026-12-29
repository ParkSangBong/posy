//! LLM에게 주는 시스템 지시문. 카탈로그(꽃·색·꽃말·크기·포장지)를 짧은 줄로 적어 넣는다.
//! 꽃이 24종뿐이라 검색(RAG) 없이 전부 넣는다(ADR-0019). 사용자가 쓴 문장은 따로 보낸다.

use bouquet_core::input::{ItemInput, Shape, Size};
use bouquet_core::price::{FlowerPrice, price_range, stem_price, wrapping_fee};
use serde_json::json;

use crate::catalog::{CatalogView, ColorView, FlowerView, MeaningView, SizeView};
use ::recommend::won;

use super::mixes::mixes;

/// 시스템 지시문. 지시는 영어(작은 모델이 영어 지시를 더 잘 따른다고 가정, 평가로 비교할 수 있다),
/// 꽃 이름과 꽃말은 사용자가 쓰는 한국어로 둔다. 분위기별 예시(mixes)를 보여 주고, 끝에 꽃별 가격(price_section)을 붙인다.
/// `month`: 한국 시간 이번 달. 지금 꽃집에 있는 꽃을 먼저 고르게 한다
pub fn system_prompt(view: &CatalogView, prices: &[FlowerPrice], month: u8) -> String {
    let flowers: Vec<String> = view.flowers.iter().map(flower_line).collect();
    let sizes: Vec<String> = view.sizes.iter().map(size_line).collect();
    let wrappings: Vec<String> = view
        .wrappings
        .iter()
        .map(|w| format!("{}={}", w.slug, w.name_ko))
        .collect();

    format!(
        "You help a beginner choose a flower bouquet. Read the user's Korean request and pick a bouquet \
         using ONLY the slugs listed below.

Rules:
- Use only flower and color slugs from the list. Each item is one flower in one color.
- Mix 2 to 4 kinds of flowers like a florist: a main flower as the star (first item, most stems), one or two other main flowers in matching colors, and a filler.
- Use a single kind only for shape single, or when the user wants nothing but that flower (for example \"장미만\").
- If the user names a flower, make it the star. If the user names a color or a mood, follow it.
- This month is {month}. Choose flowers whose months include it, unless the user names another flower.
- greenery is leaves: it does not count toward the stem total. The stem total of main and filler flowers must fit the size.
- For celebrations (birthday, congratulations, thanks), avoid flowers and colors marked 주의.
- Write \"reason\" in Korean, one or two sentences about the flowers you picked.
- Answer with one JSON object and nothing else.

Flowers (slug | 이름 | role | months | colors | 꽃말):
{flowers}

Sizes (stems of main + filler):
{sizes}

Shapes: round, one_side, natural, single (single has no size, \"size\": null).

Wrappings: {wrappings}

Examples. Borrow the idea, then change the flowers, colors, stems, size and wrapping to fit the request and the budget:
{examples}

{prices}",
        flowers = flowers.join("\n"),
        sizes = sizes.join("\n"),
        wrappings = wrappings.join(", "),
        examples = example_lines(view, prices),
        prices = price_section(prices),
    )
}

// 분위기별 예시. 하나에 두 줄: "느낌, 예상 가격"과 그대로 답이 되는 JSON.
// 목록에서 뺀 꽃이나 색이 든 예시는 보여 주지 않는다(모델이 베낀다)
fn example_lines(view: &CatalogView, prices: &[FlowerPrice]) -> String {
    let listed = |item: &ItemInput| {
        let mut flowers = view.flowers.iter();
        flowers.any(|f| f.slug == item.flower && f.colors.iter().any(|c| c.slug == item.color))
    };
    let lines: Vec<String> = mixes()
        .iter()
        .filter(|mix| mix.input.items.iter().all(listed))
        .map(|mix| {
            // 값을 모르는 꽃이 있으면 가격 없이 보여 준다
            let price = price_range(&mix.input, prices)
                .map(|p| format!(", 예상 {}~{}원", won(p.min_won), won(p.max_won)))
                .unwrap_or_default();
            // 답 형식(answer_schema)과 같은 순서로 적는다
            let answer = json!({
                "items": mix.input.items,
                "reason": mix.reason,
                "shape": mix.input.shape,
                "size": mix.input.size,
                "wrapping": mix.input.wrapping,
            });
            format!("{}{price}\n{answer}", mix.mood)
        })
        .collect();
    lines.join("\n")
}

/// 꽃별 한 송이 값과 포장비, 예산 규칙. 값은 예상 가격(price_range)과 같은 공식에서 나온다.
/// 가격이 없는 꽃은 줄이 없다(그 꽃을 고르면 고쳐 묻기에서 걸린다)
pub fn price_section(prices: &[FlowerPrice]) -> String {
    let mut sorted: Vec<&FlowerPrice> = prices.iter().collect();
    sorted.sort_by(|a, b| a.flower.cmp(&b.flower));
    let mut lines =
        vec!["Approximate florist prices (use them to stay within the user's budget):".to_string()];
    for p in sorted {
        let (low, high) = stem_price(p);
        lines.push(format!(
            "- {}: 한 송이 {}~{}원",
            p.flower,
            won(low),
            won(high)
        ));
    }
    // 포장비는 모양·크기 조합으로 정해진다. single은 크기가 없다
    let fees: Vec<String> = [
        ("single", Shape::Single, None),
        ("s", Shape::Round, Some(Size::S)),
        ("m", Shape::Round, Some(Size::M)),
        ("l", Shape::Round, Some(Size::L)),
    ]
    .into_iter()
    // filter_map: None(포장비를 모름)은 건너뛰고 Some 값만 모은다
    .filter_map(|(name, shape, size)| {
        wrapping_fee(shape, size).map(|(low, high)| format!("{name} {}~{}원", won(low), won(high)))
    })
    .collect();
    lines.push(format!("Wrapping and work fee: {}.", fees.join(", ")));
    lines.push(
        "If the user gives a budget, (sum of stems x the higher price) + the higher wrapping fee must not exceed it. \
         Use fewer stems or a smaller size if needed."
            .into(),
    );
    lines.push(
        "Use most of the budget: with a bigger budget, choose more stems or a bigger size.".into(),
    );
    lines.push(
        "If the budget cannot cover 3 stems of size s plus its wrapping fee, choose shape single (1~3 stems, size null)."
            .into(),
    );
    lines.join("\n")
}

// "- rose | 장미 | main | months 1-12 | colors: red=빨강, yellow=노랑(주의: 질투, 이별) | 꽃말: 사랑, 아름다움"
fn flower_line(f: &FlowerView) -> String {
    let colors: Vec<String> = f.colors.iter().map(color_text).collect();
    let mut line = format!(
        "- {} | {} | {} | months {} | colors: {}",
        f.slug,
        f.name_ko,
        f.role,
        months(&f.available_months),
        colors.join(", ")
    );
    // 서양 꽃말은 넣지 않는다(프롬프트를 짧게). 주의 꽃말은 "(주의)"를 붙인다
    let meanings: Vec<String> = korean(&f.meanings)
        .map(|m| {
            if m.caution {
                format!("{}(주의)", m.meaning)
            } else {
                m.meaning.clone()
            }
        })
        .collect();
    if !meanings.is_empty() {
        line.push_str(&format!(" | 꽃말: {}", meanings.join(", ")));
    }
    line
}

// "yellow=노랑(주의: 질투, 이별)". 이 색만의 한국 꽃말이 있을 때만 괄호를 붙인다
fn color_text(c: &ColorView) -> String {
    let meanings: Vec<String> = korean(&c.meanings)
        .map(|m| {
            if m.caution {
                format!("주의: {}", m.meaning)
            } else {
                m.meaning.clone()
            }
        })
        .collect();
    if meanings.is_empty() {
        format!("{}={}", c.slug, c.name_ko)
    } else {
        format!("{}={}({})", c.slug, c.name_ko, meanings.join(", "))
    }
}

// impl Iterator<Item = &MeaningView>: "MeaningView를 하나씩 내주는 무언가"를 돌려준다. 실제 타입(filter 반복자)은
// 길고 복잡해서 이름을 쓰지 않고 할 수 있는 일(trait)만 적는다
fn korean(meanings: &[MeaningView]) -> impl Iterator<Item = &MeaningView> {
    meanings.iter().filter(|m| m.culture == "kr")
}

// 열두 달 모두면 "1-12", 아니면 "12,1,2"처럼 그대로
fn months(months: &[u8]) -> String {
    if months.len() == 12 {
        "1-12".to_string()
    } else {
        months
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }
}

// "s: 권장 5~10송이(가능 3~15)", 한 송이 모양은 "single: 크기 없이 1~3송이"
fn size_line(s: &SizeView) -> String {
    if s.code == "single" {
        format!(
            "single: 크기 없이 {}~{}송이",
            s.stems_hard_min, s.stems_hard_max
        )
    } else {
        format!(
            "{}: 권장 {}~{}송이(가능 {}~{})",
            s.code,
            s.stems_recommended_min,
            s.stems_recommended_max,
            s.stems_hard_min,
            s.stems_hard_max
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::WrappingView;
    use crate::recommend::parse::{answer_schema, parse_answer};
    use crate::test_support::test_state;
    use bouquet_core::price::FlowerPrice;
    use sqlx::PgPool;

    fn meaning(culture: &str, meaning: &str, caution: bool) -> MeaningView {
        MeaningView {
            culture: culture.into(),
            meaning: meaning.into(),
            caution,
        }
    }

    fn color(slug: &str, name_ko: &str, meanings: Vec<MeaningView>) -> ColorView {
        ColorView {
            slug: slug.into(),
            name_ko: name_ko.into(),
            hex: "#000000".into(),
            meanings,
        }
    }

    fn size(code: &str, hard: (u16, u16), recommended: (u16, u16)) -> SizeView {
        SizeView {
            code: code.into(),
            stems_hard_min: hard.0,
            stems_recommended_min: recommended.0,
            stems_recommended_max: recommended.1,
            stems_hard_max: hard.1,
        }
    }

    fn wrapping(slug: &str, name_ko: &str) -> WrappingView {
        WrappingView {
            slug: slug.into(),
            name_ko: name_ko.into(),
            hex: "#ffffff".into(),
        }
    }

    // 꽃 2종(장미, 수국), 크기 2개, 포장지 2개짜리 작은 카탈로그
    fn view() -> CatalogView {
        CatalogView {
            flowers: vec![
                FlowerView {
                    slug: "rose".into(),
                    name_ko: "장미".into(),
                    role: "main".into(),
                    available_months: (1..=12).collect(),
                    colors: vec![
                        color("red", "빨강", vec![]),
                        color(
                            "yellow",
                            "노랑",
                            vec![
                                meaning("kr", "질투, 이별", true),
                                meaning("west", "jealousy", true),
                            ],
                        ),
                    ],
                    meanings: vec![
                        meaning("kr", "사랑, 아름다움", false),
                        meaning("west", "love, beauty", false),
                    ],
                },
                FlowerView {
                    slug: "hydrangea".into(),
                    name_ko: "수국".into(),
                    role: "main".into(),
                    available_months: vec![5, 6, 7],
                    colors: vec![color("blue", "파랑", vec![])],
                    meanings: vec![meaning("kr", "진심", true), meaning("kr", "변덕", true)],
                },
            ],
            sizes: vec![size("single", (1, 3), (1, 1)), size("s", (3, 15), (5, 10))],
            wrappings: vec![wrapping("kraft", "크라프트"), wrapping("white", "화이트")],
        }
    }

    // 장미 한 송이 973원 → 2,946~4,419원, 수국 3,438원 → 7,876~11,814원
    fn prices() -> Vec<FlowerPrice> {
        vec![
            FlowerPrice {
                flower: "rose".into(),
                won_per_bunch: 9_734,
                stems_per_bunch: 10,
            },
            FlowerPrice {
                flower: "hydrangea".into(),
                won_per_bunch: 3_438,
                stems_per_bunch: 1,
            },
        ]
    }

    #[test]
    fn price_lines_are_sorted_and_use_stem_price() {
        let section = price_section(&prices());
        let hydrangea = section
            .find("- hydrangea: 한 송이 7,876~11,814원")
            .expect(&section);
        let rose = section
            .find("- rose: 한 송이 2,946~4,419원")
            .expect(&section);
        assert!(hydrangea < rose, "slug 순서: {section}");
    }

    #[test]
    fn wrapping_fees_come_from_the_price_model() {
        let section = price_section(&prices());
        assert!(
            section.contains(
                "single 2,000~4,000원, s 3,000~6,000원, m 5,000~10,000원, l 8,000~15,000원"
            ),
            "{section}"
        );
    }

    #[test]
    fn budget_rules_are_stated() {
        let section = price_section(&prices());
        // 예산 계산 방법과, 아주 작은 예산이면 한 송이 모양으로 바꾸라는 규칙
        assert!(section.contains("must not exceed"), "{section}");
        assert!(section.contains("shape single"), "{section}");
        // 7만 원이라고 해도 2만 9천 원짜리를 골랐다. 예산에 맞게 키우라는 규칙
        assert!(section.contains("Use most of the budget"), "{section}");
    }

    #[test]
    fn this_month_is_stated() {
        for month in [7, 12] {
            let prompt = system_prompt(&view(), &prices(), month);
            assert!(
                prompt.contains(&format!("This month is {month}.")),
                "{prompt}"
            );
        }
    }

    #[test]
    fn mixing_is_asked_for_except_when_one_flower_is_wanted() {
        let prompt = system_prompt(&view(), &prices(), 12);
        assert!(prompt.contains("Mix 2 to 4 kinds"), "{prompt}");
        assert!(prompt.contains("장미만"), "{prompt}");
    }

    // 예시 한 개는 두 줄이다: "느낌, 예상 가격"과 답 JSON
    #[sqlx::test(migrations = "../db/migrations")]
    async fn every_mix_is_shown_with_its_price_as_a_readable_answer(pool: PgPool) {
        let state = test_state(pool).await;
        let prices = &state.catalog.prices;
        let prompt = system_prompt(&state.catalog_view, prices, 12);
        for mix in mixes() {
            let price = price_range(&mix.input, prices).expect("시드에 값이 있다");
            let title = format!(
                "{}, 예상 {}~{}원",
                mix.mood,
                won(price.min_won),
                won(price.max_won)
            );
            let line = prompt.lines().skip_while(|l| *l != title).nth(1);
            let line = line.unwrap_or_else(|| panic!("{title} 없음: {prompt}"));

            // 예시는 그대로 답으로 읽힌다
            let answer = parse_answer(line).unwrap();
            assert_eq!(answer.input, mix.input);
            assert_eq!(answer.reason, mix.reason);

            // 칸 순서가 모델에게 강제하는 답 형식과 같다. 답 전체의 칸과, 꽃 한 줄의 칸을 따로 본다
            let schema = answer_schema();
            for part in [&schema, &schema["properties"]["items"]["items"]] {
                let places: Vec<Option<usize>> = part["properties"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(|key| line.find(&format!("\"{key}\":")))
                    .collect();
                assert!(
                    places.iter().all(Option::is_some) && places.is_sorted(),
                    "{places:?}: {line}"
                );
            }
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_mix_with_an_unpriced_flower_is_shown_without_a_price(pool: PgPool) {
        let state = test_state(pool).await;
        // 이 작은 가격표에는 장미와 수국뿐이다
        let prompt = system_prompt(&state.catalog_view, &prices(), 12);
        assert!(prompt.contains(mixes()[0].mood), "{prompt}");
        assert!(!prompt.contains("예상 "), "{prompt}");
    }

    #[test]
    fn a_mix_with_an_unlisted_flower_is_not_shown() {
        // 이 작은 목록에는 장미와 수국뿐이라 어느 예시도 맞지 않는다
        let prompt = system_prompt(&view(), &prices(), 12);
        assert!(!prompt.contains("느낌 ("), "{prompt}");
    }

    #[test]
    fn system_prompt_ends_with_the_price_section() {
        assert!(system_prompt(&view(), &prices(), 12).ends_with(&price_section(&prices())));
    }

    #[test]
    fn every_flower_is_one_line_with_its_slug_name_role_and_colors() {
        let prompt = system_prompt(&view(), &prices(), 12);
        assert!(
            prompt.contains(
                "- rose | 장미 | main | months 1-12 | colors: red=빨강, yellow=노랑(주의: 질투, 이별)"
            ),
            "{prompt}"
        );
        assert!(prompt.contains("- hydrangea | 수국 | main |"), "{prompt}");
    }

    #[test]
    fn only_korean_meanings_are_listed_and_cautions_are_marked() {
        let prompt = system_prompt(&view(), &prices(), 12);
        assert!(prompt.contains("꽃말: 사랑, 아름다움"), "{prompt}");
        assert!(prompt.contains("꽃말: 진심(주의), 변덕(주의)"), "{prompt}");
        assert!(!prompt.contains("love"), "{prompt}");
        assert!(!prompt.contains("jealousy"), "{prompt}");
    }

    #[test]
    fn sizes_show_recommended_and_allowed_stems() {
        let prompt = system_prompt(&view(), &prices(), 12);
        assert!(prompt.contains("s: 권장 5~10송이(가능 3~15)"), "{prompt}");
        assert!(prompt.contains("single: 크기 없이 1~3송이"), "{prompt}");
    }

    #[test]
    fn wrappings_are_listed_by_slug_and_name() {
        assert!(system_prompt(&view(), &prices(), 12).contains("kraft=크라프트, white=화이트"));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_answer_format_names_every_field_and_shape(pool: PgPool) {
        let state = test_state(pool).await;
        let prompt = system_prompt(&state.catalog_view, &state.catalog.prices, 12);
        for word in [
            "\"shape\"",
            "\"size\"",
            "\"wrapping\"",
            "\"items\"",
            "\"flower\"",
            "\"color\"",
            "\"stems\"",
            "\"reason\"",
            "round",
            "one_side",
            "natural",
            "single",
        ] {
            assert!(prompt.contains(word), "{word} 없음: {prompt}");
        }
    }
}

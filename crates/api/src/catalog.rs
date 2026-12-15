//! 카탈로그: DB의 꽃·색·꽃말·크기·포장지를 읽는다. 둘로 읽는다.
//! - `Catalog`: 검사·레이아웃이 쓰는 값(역할, 크기, 조심 꽃말 여부)
//! - `CatalogView`: 웹 선택 화면이 쓰는 값(이름, 색 hex, 꽃말 문장)
//!
//! 서버가 켜질 때 한 번 읽어 메모리에 둔다(시드를 다시 넣을 때만 바뀐다).

use bouquet_core::catalog::{Catalog, ColorSpec, Culture, FlowerSpec, Role, SizeCode, SizeSpec};
use bouquet_core::price::FlowerPrice;
use serde::Serialize;
use sqlx::PgPool;
use ts_rs::TS;

/// 웹 선택 화면용 카탈로그. `GET /api/catalog`가 이대로 JSON으로 보낸다.
/// 값 문자열(역할, 문화권, 크기)은 소문자 snake_case로 통일한다
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CatalogView {
    pub flowers: Vec<FlowerView>,
    pub sizes: Vec<SizeView>,
    pub wrappings: Vec<WrappingView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct FlowerView {
    pub slug: String,
    pub name_ko: String,
    /// "main" | "filler" | "greenery"
    // ts(as): TS 타입은 core의 Role(같은 세 문자열)로 적는다. Rust 쪽은 DB 값 그대로 String
    #[ts(as = "Role")]
    pub role: String,
    pub available_months: Vec<u8>,
    pub colors: Vec<ColorView>,
    /// 꽃 전체의 꽃말
    pub meanings: Vec<MeaningView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ColorView {
    pub slug: String,
    pub name_ko: String,
    pub hex: String,
    /// 이 색만의 꽃말
    pub meanings: Vec<MeaningView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct MeaningView {
    /// "kr" | "west"
    #[ts(as = "Culture")]
    pub culture: String,
    pub meaning: String,
    /// 선물할 때 조심해야 하는 꽃말
    pub caution: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct SizeView {
    /// "single" | "s" | "m" | "l"
    #[ts(type = r#""single" | "s" | "m" | "l""#)]
    pub code: String,
    pub stems_hard_min: u16,
    pub stems_recommended_min: u16,
    pub stems_recommended_max: u16,
    pub stems_hard_max: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct WrappingView {
    pub slug: String,
    pub name_ko: String,
    pub hex: String,
}

/// DB에서 화면용 카탈로그를 읽는다. 순서는 `load_catalog`와 같다(꽃·색은 slug 순, 포장지는 CSV 순, 크기는 작은 것부터, KR·WEST 순)
pub async fn load_catalog_view(pool: &PgPool) -> Result<CatalogView, sqlx::Error> {
    let flower_rows: Vec<(String, String, String, Vec<i16>)> = sqlx::query_as(
        "SELECT slug, name_ko, role, available_months FROM flowers
             WHERE NOT retired ORDER BY slug",
    )
    .fetch_all(pool)
    .await?;
    let color_rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT flower_slug, color_slug, name_ko, hex FROM flower_colors
         WHERE flower_slug IN (SELECT slug FROM flowers WHERE NOT retired)
         ORDER BY flower_slug, color_slug",
    )
    .fetch_all(pool)
    .await?;
    // 문화권은 DB에 대문자(KR, WEST)라 lower()로 소문자로 바꿔 읽는다
    let meaning_rows: Vec<(String, Option<String>, String, String, bool)> = sqlx::query_as(
        "SELECT flower_slug, color_slug, lower(culture), meaning, is_caution FROM flower_meanings
         WHERE flower_slug IN (SELECT slug FROM flowers WHERE NOT retired)
         ORDER BY flower_slug, color_slug, culture",
    )
    .fetch_all(pool)
    .await?;
    let size_rows: Vec<(String, i16, i16, i16, i16)> = sqlx::query_as(
        "SELECT lower(code), stems_hard_min, stems_recommended_min, stems_recommended_max,
                stems_hard_max
         FROM bouquet_sizes ORDER BY array_position(ARRAY['SINGLE', 'S', 'M', 'L'], code)",
    )
    .fetch_all(pool)
    .await?;
    let wrapping_rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT slug, name_ko, hex FROM wrappings ORDER BY position")
            .fetch_all(pool)
            .await?;

    let mut flowers: Vec<FlowerView> = flower_rows
        .into_iter()
        .map(|(slug, name_ko, role, months)| FlowerView {
            slug,
            name_ko,
            role,
            available_months: months
                .into_iter()
                .map(|m| u8::try_from(m).expect("1~12월 (CHECK)"))
                .collect(),
            colors: Vec::new(),
            meanings: Vec::new(),
        })
        .collect();

    for (flower, slug, name_ko, hex) in color_rows {
        find_mut(&mut flowers, |f| f.slug == flower)
            .colors
            .push(ColorView {
                slug,
                name_ko,
                hex,
                meanings: Vec::new(),
            });
    }
    for (flower, color, culture, meaning, caution) in meaning_rows {
        let spec = find_mut(&mut flowers, |f| f.slug == flower);
        let view = MeaningView {
            culture,
            meaning,
            caution,
        };
        match color {
            None => spec.meanings.push(view),
            Some(color) => find_mut(&mut spec.colors, |c| c.slug == color)
                .meanings
                .push(view),
        }
    }

    let sizes = size_rows
        .into_iter()
        .map(|(code, hard_min, rec_min, rec_max, hard_max)| {
            let stems = |n: i16| u16::try_from(n).expect("송이 수 >= 1 (CHECK)");
            SizeView {
                code,
                stems_hard_min: stems(hard_min),
                stems_recommended_min: stems(rec_min),
                stems_recommended_max: stems(rec_max),
                stems_hard_max: stems(hard_max),
            }
        })
        .collect();
    let wrappings = wrapping_rows
        .into_iter()
        .map(|(slug, name_ko, hex)| WrappingView { slug, name_ko, hex })
        .collect();

    Ok(CatalogView {
        flowers,
        sizes,
        wrappings,
    })
}

// 목록에서 조건에 맞는 항목을 고칠 수 있게 빌려 준다. 색·꽃말 행은 외래 키 때문에 항상 있다.
// 제네릭 T: 꽃 목록에도 색 목록에도 쓴다
fn find_mut<T>(items: &mut [T], matches: impl Fn(&T) -> bool) -> &mut T {
    items
        .iter_mut()
        .find(|item| matches(item))
        .expect("색·꽃말이 가리키는 꽃·색은 있다 (외래 키)")
}

/// DB에서 카탈로그를 읽는다. 꽃·색은 slug 순서, 포장지는 CSV에 적은 순서(position)라 같은 DB면 항상 같은 순서다
pub async fn load_catalog(pool: &PgPool) -> Result<Catalog, sqlx::Error> {
    // query_as + 튜플: SELECT한 열 순서대로 튜플 칸에 담는다(구조체를 따로 만들지 않아도 된다).
    // 타입이 DB 열과 맞지 않으면 실행할 때 에러가 난다
    let flower_rows: Vec<(String, String, i16, Vec<i16>)> = sqlx::query_as(
        "SELECT slug, role, head_size_mm, available_months FROM flowers
         WHERE NOT retired ORDER BY slug",
    )
    .fetch_all(pool)
    .await?;
    let color_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT flower_slug, color_slug FROM flower_colors
         WHERE flower_slug IN (SELECT slug FROM flowers WHERE NOT retired)
         ORDER BY flower_slug, color_slug",
    )
    .fetch_all(pool)
    .await?;
    // 조심할 꽃말만. color_slug가 NULL이면 꽃 전체의 꽃말 → Option<String>. 문화권은 KR, WEST 순
    let caution_rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT flower_slug, color_slug, culture FROM flower_meanings
         WHERE is_caution AND flower_slug IN (SELECT slug FROM flowers WHERE NOT retired)
         ORDER BY flower_slug, color_slug, culture",
    )
    .fetch_all(pool)
    .await?;
    let size_rows: Vec<(String, i16, i16, i16, i16)> = sqlx::query_as(
        "SELECT code, stems_hard_min, stems_recommended_min, stems_recommended_max, stems_hard_max
         FROM bouquet_sizes ORDER BY array_position(ARRAY['SINGLE', 'S', 'M', 'L'], code)",
    )
    .fetch_all(pool)
    .await?;
    let wrappings: Vec<String> = sqlx::query_scalar("SELECT slug FROM wrappings ORDER BY position")
        .fetch_all(pool)
        .await?;
    // 꽃값은 숨긴 꽃도 거르지 않는다: 숨기기 전에 만든 미리보기도 꽃값이 있으면 가격을 계산한다
    let price_rows: Vec<(String, i32, i16)> = sqlx::query_as(
        "SELECT flower_slug, won_per_bunch, stems_per_bunch FROM flower_prices ORDER BY flower_slug",
    )
    .fetch_all(pool)
    .await?;

    // 아래의 expect는 DB의 CHECK 제약이 막는 값이라 일어날 수 없다(일어나면 마이그레이션과 코드가 어긋난 것)
    let mut flowers: Vec<FlowerSpec> = flower_rows
        .into_iter()
        .map(|(slug, role, head_size_mm, months)| FlowerSpec {
            slug,
            role: parse_role(&role),
            head_size_mm: u16::try_from(head_size_mm).expect("head_size_mm > 0 (CHECK)"),
            available_months: months
                .into_iter()
                .map(|m| u8::try_from(m).expect("1~12월 (CHECK)"))
                .collect(),
            colors: Vec::new(),
            caution_in: Vec::new(),
        })
        .collect();

    for (flower, color) in color_rows {
        flower_mut(&mut flowers, &flower).colors.push(ColorSpec {
            slug: color,
            caution_in: Vec::new(),
        });
    }
    for (flower, color, culture) in caution_rows {
        let spec = flower_mut(&mut flowers, &flower);
        let culture = parse_culture(&culture);
        match color {
            None => spec.caution_in.push(culture),
            Some(color) => spec
                .colors
                .iter_mut()
                .find(|c| c.slug == color)
                .expect("꽃말의 색은 그 꽃의 색이다 (외래 키)")
                .caution_in
                .push(culture),
        }
    }

    let sizes = size_rows
        .into_iter()
        .map(|(code, hard_min, rec_min, rec_max, hard_max)| {
            let stems = |n: i16| u16::try_from(n).expect("송이 수 >= 1 (CHECK)");
            SizeSpec {
                code: parse_size_code(&code),
                stems_hard_min: stems(hard_min),
                stems_recommended_min: stems(rec_min),
                stems_recommended_max: stems(rec_max),
                stems_hard_max: stems(hard_max),
            }
        })
        .collect();

    // try_from: i32 → u32처럼 값이 맞지 않을 수 있는(음수) 변환은 Result를 돌려준다
    let prices = price_rows
        .into_iter()
        .map(|(flower, won_per_bunch, stems_per_bunch)| FlowerPrice {
            flower,
            won_per_bunch: u32::try_from(won_per_bunch).expect("won_per_bunch > 0 (CHECK)"),
            stems_per_bunch: u16::try_from(stems_per_bunch).expect("stems_per_bunch > 0 (CHECK)"),
        })
        .collect();

    Ok(Catalog {
        flowers,
        wrappings,
        sizes,
        prices,
    })
}

// 이미 읽은 꽃 중 slug가 같은 것을 바꿀 수 있게 빌려 준다(&mut).
// 색·꽃말 행은 외래 키 때문에 항상 있는 꽃을 가리킨다
fn flower_mut<'a>(flowers: &'a mut [FlowerSpec], slug: &str) -> &'a mut FlowerSpec {
    flowers
        .iter_mut()
        .find(|f| f.slug == slug)
        .expect("색·꽃말의 꽃은 flowers에 있다 (외래 키)")
}

fn parse_role(role: &str) -> Role {
    match role {
        "main" => Role::Main,
        "filler" => Role::Filler,
        "greenery" => Role::Greenery,
        other => panic!("DB CHECK가 막는 역할 값: {other}"),
    }
}

fn parse_culture(culture: &str) -> Culture {
    match culture {
        "KR" => Culture::Kr,
        "WEST" => Culture::West,
        other => panic!("DB CHECK가 막는 문화권 값: {other}"),
    }
}

fn parse_size_code(code: &str) -> SizeCode {
    match code {
        "SINGLE" => SizeCode::Single,
        "S" => SizeCode::S,
        "M" => SizeCode::M,
        "L" => SizeCode::L,
        other => panic!("DB CHECK가 막는 크기 값: {other}"),
    }
}

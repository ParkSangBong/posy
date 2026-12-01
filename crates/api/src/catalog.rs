//! 카탈로그: DB의 꽃·색·꽃말·크기·포장지를 검사·레이아웃이 쓰는 `Catalog`로 읽는다.
//! 서버가 켜질 때 한 번 읽어 메모리에 둔다(시드를 다시 넣을 때만 바뀐다).

use bouquet_core::catalog::{Catalog, ColorSpec, Culture, FlowerSpec, Role, SizeCode, SizeSpec};
use sqlx::PgPool;

/// DB에서 카탈로그를 읽는다. 꽃·색·포장지는 slug 순서라 같은 DB면 항상 같은 순서다
pub async fn load_catalog(pool: &PgPool) -> Result<Catalog, sqlx::Error> {
    // query_as + 튜플: SELECT한 열 순서대로 튜플 칸에 담는다(구조체를 따로 만들지 않아도 된다).
    // 타입이 DB 열과 맞지 않으면 실행할 때 에러가 난다
    let flower_rows: Vec<(String, String, i16, Vec<i16>)> = sqlx::query_as(
        "SELECT slug, role, head_size_mm, available_months FROM flowers ORDER BY slug",
    )
    .fetch_all(pool)
    .await?;
    let color_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT flower_slug, color_slug FROM flower_colors ORDER BY flower_slug, color_slug",
    )
    .fetch_all(pool)
    .await?;
    // 조심할 꽃말만. color_slug가 NULL이면 꽃 전체의 꽃말 → Option<String>. 문화권은 KR, WEST 순
    let caution_rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT flower_slug, color_slug, culture FROM flower_meanings
         WHERE is_caution ORDER BY flower_slug, color_slug, culture",
    )
    .fetch_all(pool)
    .await?;
    let size_rows: Vec<(String, i16, i16, i16, i16)> = sqlx::query_as(
        "SELECT code, stems_hard_min, stems_recommended_min, stems_recommended_max, stems_hard_max
         FROM bouquet_sizes ORDER BY array_position(ARRAY['SINGLE', 'S', 'M', 'L'], code)",
    )
    .fetch_all(pool)
    .await?;
    let wrappings: Vec<String> = sqlx::query_scalar("SELECT slug FROM wrappings ORDER BY slug")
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

    Ok(Catalog {
        flowers,
        wrappings,
        sizes,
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

//! 실제 시드 CSV(`crates/db/seed/`)의 품질 테스트.
//!
//! DB 제약조건은 "한 행이 올바른가"를 본다. 여기서는 DB가 볼 수 없는
//! "데이터 전체가 서비스에 충분한가"(꽃마다 색이 있는가, 꽃말이 빠지지 않았는가 등)를 본다.

use std::collections::HashSet;
use std::fs::File;
use std::path::PathBuf;

use db::seed::{load_seed, read_csv};
use serde::Deserialize;
use sqlx::PgPool;

fn seed_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("seed")
}

// 실제 시드 CSV를 읽는다. 행 타입은 이 테스트에 필요한 열만 가진다
fn read<T: serde::de::DeserializeOwned>(file: &str) -> Vec<T> {
    let reader = File::open(seed_dir().join(file)).unwrap();
    read_csv(file, reader).unwrap()
}

#[derive(Deserialize)]
struct Flower {
    slug: String,
    role: String,
    retired: bool,
}

#[derive(Deserialize)]
struct Color {
    flower_slug: String,
}

#[derive(Deserialize)]
struct Meaning {
    flower_slug: String,
    color_slug: Option<String>,
    culture: String,
    is_caution: bool,
}

#[derive(Deserialize)]
struct Size {
    code: String,
}

#[derive(Deserialize)]
struct Price {
    flower_slug: String,
}

// 모든 파일에 있는 검수용 열
#[derive(Deserialize)]
struct Review {
    source: String,
}

#[sqlx::test]
async fn real_seed_loads_into_empty_db(pool: PgPool) {
    // 외래 키·CHECK 등 DB 제약을 실제 데이터가 모두 통과하는지 확인한다
    load_seed(&pool, &seed_dir())
        .await
        .expect("실제 시드는 빈 DB에 들어가야 한다");
}

#[test]
fn every_flower_has_a_color() {
    let colored: HashSet<String> = read::<Color>("flower_colors.csv")
        .into_iter()
        .map(|c| c.flower_slug)
        .collect();
    for f in read::<Flower>("flowers.csv") {
        assert!(colored.contains(&f.slug), "{}: 색이 하나도 없다", f.slug);
    }
}

#[test]
fn main_and_filler_flowers_have_whole_flower_meanings_in_both_cultures() {
    // 꽃 전체 꽃말(색 칸이 빈 행)만 센다. 잎(greenery)은 꽃말이 없어도 된다
    let whole: HashSet<(String, String)> = read::<Meaning>("flower_meanings.csv")
        .into_iter()
        .filter(|m| m.color_slug.is_none())
        .map(|m| (m.flower_slug, m.culture))
        .collect();
    for f in read::<Flower>("flowers.csv") {
        if f.role == "greenery" {
            continue;
        }
        for culture in ["KR", "WEST"] {
            assert!(
                whole.contains(&(f.slug.clone(), culture.to_string())),
                "{}: {culture} 꽃말이 없다",
                f.slug
            );
        }
    }
}

#[test]
fn white_carnations_carry_a_korean_caution() {
    // 한국에서는 돌아가신 부모님을 기리는 꽃이라, 직접 고를 때도 알려 준다(추천에서는 뺀다, ADR-0019)
    let white = read::<Meaning>("flower_meanings.csv")
        .into_iter()
        .find(|m| {
            // as_deref(): Option<String>을 Option<&str>로 빌려 봐서 글자와 바로 비교한다
            m.flower_slug == "carnation"
                && m.color_slug.as_deref() == Some("white")
                && m.culture == "KR"
        })
        .expect("흰 카네이션의 한국 꽃말이 있어야 한다");
    assert!(white.is_caution);
}

#[test]
fn every_size_code_exists() {
    // 앱이 네 가지 크기를 모두 쓰므로 하나라도 빠지면 안 된다
    let codes: HashSet<String> = read::<Size>("bouquet_sizes.csv")
        .into_iter()
        .map(|s| s.code)
        .collect();
    for code in ["SINGLE", "S", "M", "L"] {
        assert!(codes.contains(code), "{code} 크기가 없다");
    }
}

#[test]
fn every_row_has_a_source() {
    for file in [
        "flowers.csv",
        "flower_colors.csv",
        "flower_meanings.csv",
        "bouquet_sizes.csv",
        "wrappings.csv",
        "flower_prices.csv",
    ] {
        // enumerate(): (순번, 값)을 함께 준다. CSV 줄 번호 = 순번 + 2 (첫 줄은 열 이름)
        for (i, row) in read::<Review>(file).into_iter().enumerate() {
            assert!(
                !row.source.trim().is_empty(),
                "{file} {}번째 줄: source가 비어 있다",
                i + 2
            );
        }
    }
}

#[test]
fn every_active_flower_has_a_price() {
    // 고를 수 있는 꽃의 값이 하나라도 없으면 그 꽃이 든 꽃다발은 가격을 못 보여 준다
    let priced: HashSet<String> = read::<Price>("flower_prices.csv")
        .into_iter()
        .map(|p| p.flower_slug)
        .collect();
    for f in read::<Flower>("flowers.csv")
        .into_iter()
        .filter(|f| !f.retired)
    {
        assert!(priced.contains(&f.slug), "{}: 꽃값이 없다", f.slug);
    }
}

#[test]
fn no_flower_has_two_prices() {
    // 같은 꽃이 두 줄이면 시드가 뒤 줄 값으로 조용히 덮어쓴다(upsert). DB는 이것을 못 막는다
    let mut seen = HashSet::new();
    for p in read::<Price>("flower_prices.csv") {
        // HashSet::insert는 이미 있던 값이면 false를 돌려준다
        assert!(
            seen.insert(p.flower_slug.clone()),
            "{}: 꽃값이 두 줄이다",
            p.flower_slug
        );
    }
}

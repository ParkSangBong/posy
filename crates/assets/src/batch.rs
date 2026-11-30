//! 재료 일괄 생성: 시드 CSV에서 만들 재료 목록을 읽고, 이미 만든 것은 건너뛰며,
//! 만든 재료를 assets/flowers/<꽃>/<색>/<번호>.png와 목록 파일(manifest.json)에 남긴다.

use std::fs::File;
use std::path::Path;

use bouquet_core::catalog::Role;
use db::seed::{SeedError, read_csv};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::prompt::AssetSpec;

/// 시드 CSV(flowers.csv + flower_colors.csv)에서 꽃·색마다 재료 정보를 만든다. 시드 순서를 지킨다
pub fn load_specs(seed_dir: &Path) -> Result<Vec<AssetSpec>, SeedError> {
    let flowers: Vec<FlowerRow> = read_seed(seed_dir, "flowers.csv")?;
    let colors: Vec<ColorRow> = read_seed(seed_dir, "flower_colors.csv")?;
    Ok(colors
        .into_iter()
        .map(|color| {
            let flower = flowers
                .iter()
                .find(|f| f.slug == color.flower_slug)
                .expect("색의 꽃은 DB 외래 키와 시드 품질 테스트가 보장한다");
            AssetSpec {
                flower_slug: flower.slug.clone(),
                flower_en: flower.name_en.clone(),
                role: parse_role(&flower.role),
                color_slug: color.color_slug,
                color_en: color.name_en,
                hex: color.hex,
            }
        })
        .collect())
}

/// 재료(꽃, 색, 번호)마다 고정된 seed. 언제 다시 만들어도 같은 seed로 시작해서 같은 재료가 나온다.
/// std의 해시는 Rust 버전마다 결과가 바뀔 수 있어서, 알고리즘이 고정된 FNV-1a(64비트)를 쓴다.
/// slug에는 '/'가 들어갈 수 없어서(DB CHECK) "꽃/색/번호"를 이어 붙여도 겹치지 않는다.
pub fn asset_seed(flower: &str, color: &str, variant: u32) -> u64 {
    // FNV-1a: 바이트마다 XOR한 뒤 정해진 소수를 곱한다 (넘치면 앞자리를 버린다)
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in format!("{flower}/{color}/{variant}").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

// 시드 CSV에서 필요한 열만 읽는다 (나머지 열은 read_csv가 무시한다)
#[derive(Deserialize)]
struct FlowerRow {
    slug: String,
    name_en: String,
    role: String,
}

#[derive(Deserialize)]
struct ColorRow {
    flower_slug: String,
    color_slug: String,
    name_en: String,
    hex: String,
}

fn read_seed<T: DeserializeOwned>(dir: &Path, file: &str) -> Result<Vec<T>, SeedError> {
    let reader = File::open(dir.join(file)).map_err(|source| SeedError::Io {
        file: file.to_string(),
        source,
    })?;
    read_csv(file, reader)
}

fn parse_role(role: &str) -> Role {
    match role {
        "main" => Role::Main,
        "filler" => Role::Filler,
        "greenery" => Role::Greenery,
        other => panic!("알 수 없는 역할 {other:?} (DB CHECK가 막는 값)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn db_dir(rel: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../db")
            .join(rel)
    }

    #[test]
    fn joins_each_color_with_its_flower() {
        // db 테스트용 시드: 장미(빨강, 연핑크) + 튤립(노랑)
        let specs = load_specs(&db_dir("tests/fixtures/seed_ok")).unwrap();
        assert_eq!(
            specs,
            vec![
                AssetSpec {
                    flower_slug: "rose".into(),
                    flower_en: "rose".into(),
                    role: Role::Main,
                    color_slug: "red".into(),
                    color_en: "red".into(),
                    hex: "#C8102E".into(),
                },
                AssetSpec {
                    flower_slug: "rose".into(),
                    flower_en: "rose".into(),
                    role: Role::Main,
                    color_slug: "light_pink".into(),
                    color_en: "light pink".into(),
                    hex: "#F4C2CF".into(),
                },
                AssetSpec {
                    flower_slug: "tulip".into(),
                    flower_en: "tulip".into(),
                    role: Role::Main,
                    color_slug: "yellow".into(),
                    color_en: "yellow".into(),
                    hex: "#FFD200".into(),
                },
            ]
        );
    }

    #[test]
    fn reads_every_color_of_the_real_seed_with_roles() {
        let specs = load_specs(&db_dir("seed")).unwrap();
        assert_eq!(specs.len(), 59);
        let role_of = |flower: &str| specs.iter().find(|s| s.flower_slug == flower).unwrap().role;
        assert_eq!(role_of("gypsophila"), Role::Filler);
        assert_eq!(role_of("eucalyptus"), Role::Greenery);
        // 안개꽃은 AI가 알아보는 영어 이름으로
        assert_eq!(
            specs
                .iter()
                .find(|s| s.flower_slug == "gypsophila")
                .unwrap()
                .flower_en,
            "baby's breath"
        );
    }

    #[test]
    fn missing_seed_folder_is_an_error() {
        assert!(load_specs(&db_dir("tests/fixtures/no_such_dir")).is_err());
    }

    // ---- asset_seed ----

    #[test]
    fn matches_the_fnv1a_reference_value() {
        // "rose/light_pink/1"의 FNV-1a 64비트 값 (별도 Python 구현으로 계산).
        // 이 값이 바뀌면 같은 재료를 다시 만들 수 없게 되므로 고정해 둔다
        assert_eq!(asset_seed("rose", "light_pink", 1), 0x42d6_bc11_5154_a9da);
    }

    #[test]
    fn same_asset_always_gets_the_same_seed() {
        assert_eq!(
            asset_seed("tulip", "yellow", 2),
            asset_seed("tulip", "yellow", 2)
        );
    }

    #[test]
    fn flower_color_and_variant_each_change_the_seed() {
        let base = asset_seed("rose", "red", 1);
        assert_ne!(base, asset_seed("rose", "red", 2));
        assert_ne!(base, asset_seed("rose", "white", 1));
        assert_ne!(base, asset_seed("tulip", "red", 1));
    }
}

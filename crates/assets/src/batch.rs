//! 재료 일괄 생성: 시드 CSV에서 만들 재료 목록을 읽고, 이미 만든 것은 건너뛰며,
//! 만든 재료를 assets/flowers/<꽃>/<색>/<번호>.png와 목록 파일(manifest.json)에 남긴다.

use std::fs::File;
use std::path::Path;

use bouquet_core::catalog::Role;
use db::seed::{SeedError, read_csv};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::manifest::Manifest;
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

/// 만들어야 할 재료 한 장
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub spec: AssetSpec,
    pub variant: u32,
    /// 첫 시도 seed (asset_seed)
    pub seed: u64,
    /// assets 폴더 기준 저장 경로
    pub file: String,
}

/// 재료 이미지의 저장 경로 (assets 폴더 기준)
pub fn asset_file(flower: &str, color: &str, variant: u32) -> String {
    format!("flowers/{flower}/{color}/{variant}.png")
}

/// 꽃·색마다 `variants`장씩, 아직 없는 재료만 순서대로 고른다.
/// 목록 파일에 있고 이미지 파일도 실제로 있어야 "이미 만든 것"이다(둘 중 하나만 있으면 다시 만든다).
pub fn plan_jobs(
    specs: &[AssetSpec],
    variants: u32,
    manifest: &Manifest,
    assets_dir: &Path,
) -> Vec<Job> {
    let mut jobs = Vec::new();
    for spec in specs {
        for variant in 1..=variants {
            let file = asset_file(&spec.flower_slug, &spec.color_slug, variant);
            let done = manifest.contains(&spec.flower_slug, &spec.color_slug, variant)
                && assets_dir.join(&file).exists();
            if !done {
                jobs.push(Job {
                    spec: spec.clone(),
                    variant,
                    seed: asset_seed(&spec.flower_slug, &spec.color_slug, variant),
                    file,
                });
            }
        }
    }
    jobs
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

    // ---- plan_jobs ----

    use crate::manifest::ManifestEntry;

    fn spec(flower: &str, color: &str) -> AssetSpec {
        AssetSpec {
            flower_slug: flower.into(),
            flower_en: flower.into(),
            role: Role::Main,
            color_slug: color.into(),
            color_en: color.into(),
            hex: "#C8102E".into(),
        }
    }

    fn recorded(flower: &str, color: &str, variant: u32) -> ManifestEntry {
        ManifestEntry {
            flower: flower.into(),
            color: color.into(),
            variant,
            file: asset_file(flower, color, variant),
            width: 10,
            height: 10,
            seed: 1,
            attempts: 1,
            prompt: String::new(),
            workflow: String::new(),
        }
    }

    // 임시 assets 폴더에 재료 파일을 만든다
    fn assets_with(name: &str, files: &[String]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("posy-plan-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for file in files {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"png").unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn keys(jobs: &[Job]) -> Vec<(String, String, u32)> {
        jobs.iter()
            .map(|j| {
                (
                    j.spec.flower_slug.clone(),
                    j.spec.color_slug.clone(),
                    j.variant,
                )
            })
            .collect()
    }

    #[test]
    fn plans_every_variant_of_every_spec_in_order_with_fixed_seeds() {
        let specs = [spec("rose", "red"), spec("tulip", "yellow")];
        let jobs = plan_jobs(&specs, 2, &Manifest::default(), &assets_with("all", &[]));
        assert_eq!(
            keys(&jobs),
            vec![
                ("rose".into(), "red".into(), 1),
                ("rose".into(), "red".into(), 2),
                ("tulip".into(), "yellow".into(), 1),
                ("tulip".into(), "yellow".into(), 2),
            ]
        );
        assert_eq!(jobs[1].seed, asset_seed("rose", "red", 2));
        assert_eq!(jobs[1].file, "flowers/rose/red/2.png");
    }

    #[test]
    fn skips_assets_that_are_recorded_and_on_disk() {
        let specs = [spec("rose", "red")];
        let mut manifest = Manifest::default();
        manifest.upsert(recorded("rose", "red", 1));
        let dir = assets_with("skip", &[asset_file("rose", "red", 1)]);
        assert_eq!(
            keys(&plan_jobs(&specs, 2, &manifest, &dir)),
            vec![("rose".into(), "red".into(), 2)]
        );
    }

    #[test]
    fn remakes_assets_whose_file_is_missing() {
        // 목록에는 있지만 파일이 지워졌다
        let specs = [spec("rose", "red")];
        let mut manifest = Manifest::default();
        manifest.upsert(recorded("rose", "red", 1));
        let jobs = plan_jobs(&specs, 1, &manifest, &assets_with("missing", &[]));
        assert_eq!(keys(&jobs), vec![("rose".into(), "red".into(), 1)]);
    }

    #[test]
    fn remakes_files_that_were_never_recorded() {
        // 파일은 있지만 목록에 없다 (기록 전에 끊겼을 수 있어 믿지 않는다)
        let specs = [spec("rose", "red")];
        let dir = assets_with("unrecorded", &[asset_file("rose", "red", 1)]);
        let jobs = plan_jobs(&specs, 1, &Manifest::default(), &dir);
        assert_eq!(keys(&jobs), vec![("rose".into(), "red".into(), 1)]);
    }
}

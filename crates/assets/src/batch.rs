//! 재료 일괄 생성: 시드 CSV에서 만들 재료 목록을 읽고, 이미 만든 것은 건너뛰며,
//! 만든 재료를 assets/flowers/<꽃>/<색>/<번호>.png와 목록 파일(manifest.json)에 남긴다.

use std::fs::File;
use std::path::Path;

use bouquet_core::catalog::Role;
use db::seed::{SeedError, read_csv};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use comfy::{Client, ComfyError};

use crate::generate::{AssetError, GenerateOptions, generate_asset};
use crate::manifest::{Manifest, ManifestEntry, ManifestError};
use crate::prompt::AssetSpec;
use crate::workflow::WORKFLOW_VERSION;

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

/// 재료가 꽃을 어느 방향에서 본 모습인가
// derive(Copy): 작은 값이라 넘길 때 소유권을 옮기지 않고 복사한다(숫자처럼).
// 목록 파일에는 소문자("front", "angled", "bud")로 쓴다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetView {
    /// 조금 위에서 본 활짝 핀 꽃 (지금까지의 재료). 목록 파일에 view가 없는 예전 재료도 이것이다
    #[default]
    Front,
    /// 45도 옆에서 본 꽃. 꽃다발 가장자리에 바깥을 보게 놓는다
    Angled,
    /// 덜 핀 봉오리
    Bud,
}

/// 비스듬한 재료(3·4번)를 갖는 꽃. 위에서 본 둥근 꽃만 넣는다.
/// 튤립·카라는 이미 옆모습이고, 꽃대가 긴 꽃·필러·소재는 기울여도 달라 보이지 않는다
pub const ANGLED_FLOWERS: &[&str] = &[
    "rose",
    "ranunculus",
    "lisianthus",
    "peony",
    "carnation",
    "lily",
    "hydrangea",
    "gerbera",
    "sunflower",
];
/// 그중 봉오리 재료(5번)도 갖는 꽃. 수국·거베라·해바라기는 봉오리를 꽃다발에 넣지 않아서 뺐다
pub const BUD_FLOWERS: &[&str] = &[
    "rose",
    "ranunculus",
    "lisianthus",
    "peony",
    "carnation",
    "lily",
];

/// 꽃 하나의 재료 번호(1부터)별 보는 방향. 번호는 정면 1·2, 비스듬 3·4, 봉오리 5 순서로 고정이라
/// 재료를 더 만들어도 이미 만든 재료의 번호와 seed가 바뀌지 않는다
pub fn views_for(flower: &str) -> Vec<AssetView> {
    let mut views = vec![AssetView::Front, AssetView::Front];
    if ANGLED_FLOWERS.contains(&flower) {
        views.extend([AssetView::Angled, AssetView::Angled]);
    }
    if BUD_FLOWERS.contains(&flower) {
        views.push(AssetView::Bud);
    }
    views
}

/// `--only` 옵션으로 일부 재료만 고른다. "tulip"이면 튤립의 모든 색, "tulip/yellow"면 노란 튤립만.
/// None이면 전부
pub fn select_specs(specs: Vec<AssetSpec>, only: Option<&str>) -> Vec<AssetSpec> {
    let Some(only) = only else {
        return specs;
    };
    // split_once: 처음 나오는 '/'에서 둘로 나눈다. 없으면 None
    let (flower, color) = match only.split_once('/') {
        Some((flower, color)) => (flower, Some(color)),
        None => (only, None),
    };
    specs
        .into_iter()
        .filter(|s| s.flower_slug == flower && color.is_none_or(|c| s.color_slug == c))
        .collect()
}

/// 만들어야 할 재료 한 장
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub spec: AssetSpec,
    pub variant: u32,
    /// 이 번호의 재료가 꽃을 보는 방향 (views_for)
    pub view: AssetView,
    /// 첫 시도 seed (asset_seed)
    pub seed: u64,
    /// assets 폴더 기준 저장 경로
    pub file: String,
}

/// 재료 이미지의 저장 경로 (assets 폴더 기준)
pub fn asset_file(flower: &str, color: &str, variant: u32) -> String {
    format!("flowers/{flower}/{color}/{variant}.png")
}

/// 꽃·색마다 재료 번호 `variants`번까지(꽃에 그만큼 방향이 있으면), 아직 없는 재료만 순서대로 고른다.
/// 목록 파일에 있고 이미지 파일도 실제로 있어야 "이미 만든 것"이다(둘 중 하나만 있으면 다시 만든다).
pub fn plan_jobs(
    specs: &[AssetSpec],
    variants: u32,
    manifest: &Manifest,
    assets_dir: &Path,
) -> Vec<Job> {
    let mut jobs = Vec::new();
    for spec in specs {
        // zip(1..): 방향 목록에 1부터 번호를 붙인다. take로 `variants`번까지만
        let numbered = views_for(&spec.flower_slug).into_iter().zip(1..);
        for (view, variant) in numbered.take(variants as usize) {
            let file = asset_file(&spec.flower_slug, &spec.color_slug, variant);
            let done = manifest.contains(&spec.flower_slug, &spec.color_slug, variant)
                && assets_dir.join(&file).exists();
            if !done {
                jobs.push(Job {
                    spec: spec.clone(),
                    variant,
                    view,
                    seed: asset_seed(&spec.flower_slug, &spec.color_slug, variant),
                    file,
                });
            }
        }
    }
    jobs
}

/// 일괄 생성 결과
#[derive(Debug, Default, PartialEq)]
pub struct BatchReport {
    /// 만든 재료의 저장 경로
    pub made: Vec<String>,
    /// 만들지 못한 재료의 저장 경로와 이유 (나머지는 계속 만든다)
    pub failed: Vec<(String, String)>,
    /// 데스크톱 ComfyUI에 연결할 수 없어 멈췄다면 그 이유 (남은 재료는 다음 실행에서)
    pub stopped: Option<String>,
}

/// 할 일을 하나씩 만들어 assets 폴더에 저장하고, **한 장마다** 목록 파일을 갱신한다.
/// 그래서 언제 끊겨도 다음 실행(plan_jobs)이 남은 것부터 이어 간다.
/// `log`에는 진행 상황 한 줄씩이 들어온다 (실행 명령이 화면에 출력한다).
pub async fn run_batch(
    client: &Client,
    jobs: &[Job],
    assets_dir: &Path,
    options: &GenerateOptions,
    mut log: impl FnMut(&str),
) -> Result<BatchReport, ManifestError> {
    let manifest_path = assets_dir.join("manifest.json");
    let mut manifest = Manifest::load(&manifest_path)?;
    let mut report = BatchReport::default();

    for (i, job) in jobs.iter().enumerate() {
        log(&format!(
            "[{}/{}] {} (seed {})",
            i + 1,
            jobs.len(),
            job.file,
            job.seed
        ));
        match generate_asset(client, &job.spec, job.view, job.seed, options).await {
            Ok(asset) => {
                if let Err(e) = save_png(&asset.image, &assets_dir.join(&job.file)) {
                    log(&format!("  저장 실패: {e}"));
                    report
                        .failed
                        .push((job.file.clone(), format!("저장 실패: {e}")));
                    continue;
                }
                manifest.upsert(ManifestEntry {
                    flower: job.spec.flower_slug.clone(),
                    color: job.spec.color_slug.clone(),
                    variant: job.variant,
                    file: job.file.clone(),
                    width: asset.image.width(),
                    height: asset.image.height(),
                    seed: asset.seed,
                    attempts: asset.attempts,
                    prompt: asset.prompt,
                    workflow: WORKFLOW_VERSION.to_string(),
                    view: job.view,
                    lean_deg: None,
                });
                // 한 장마다 저장해서 언제 끊겨도 여기까지는 남는다
                manifest.save(&manifest_path)?;
                log(&format!(
                    "  완료: {}×{}, {}번째 시도",
                    asset.image.width(),
                    asset.image.height(),
                    asset.attempts
                ));
                report.made.push(job.file.clone());
            }
            // 연결 자체가 안 되면 남은 재료도 모두 실패하므로 멈춘다
            Err(AssetError::Comfy(ComfyError::Http(e))) => {
                let reason = format!("ComfyUI에 연결할 수 없다: {e}");
                log(&reason);
                report.stopped = Some(reason);
                break;
            }
            Err(e) => {
                log(&format!("  실패: {e}"));
                report.failed.push((job.file.clone(), e.to_string()));
            }
        }
    }
    Ok(report)
}

// 폴더가 없으면 만들고 PNG로 저장한다
fn save_png(image: &image::RgbaImage, path: &Path) -> Result<(), image::ImageError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    image.save(path)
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
        assert_eq!(specs.len(), 63);
        let role_of = |flower: &str| specs.iter().find(|s| s.flower_slug == flower).unwrap().role;
        assert_eq!(role_of("gypsophila"), Role::Filler);
        assert_eq!(role_of("pampas"), Role::Greenery);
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

    // ---- views_for ----

    #[test]
    fn round_flowers_get_two_front_two_angled_and_a_bud() {
        use AssetView::*;
        for flower in [
            "rose",
            "ranunculus",
            "lisianthus",
            "peony",
            "carnation",
            "lily",
        ] {
            assert_eq!(
                views_for(flower),
                vec![Front, Front, Angled, Angled, Bud],
                "{flower}"
            );
        }
    }

    #[test]
    fn flowers_whose_bud_looks_odd_get_angled_only() {
        use AssetView::*;
        for flower in ["hydrangea", "gerbera", "sunflower"] {
            assert_eq!(
                views_for(flower),
                vec![Front, Front, Angled, Angled],
                "{flower}"
            );
        }
    }

    #[test]
    fn side_view_spikes_fillers_and_greenery_stay_front_only() {
        use AssetView::*;
        for flower in [
            "tulip",
            "calla",
            "stock",
            "delphinium",
            "freesia",
            "gypsophila",
            "pampas",
        ] {
            assert_eq!(views_for(flower), vec![Front, Front], "{flower}");
        }
    }

    #[test]
    fn every_flower_with_extra_views_is_in_the_seed() {
        // 표에 오타가 있으면 그 꽃은 조용히 정면만 갖게 되므로 시드에 있는 꽃인지 확인한다
        let specs = load_specs(&db_dir("seed")).unwrap();
        for flower in ANGLED_FLOWERS.iter().chain(BUD_FLOWERS) {
            assert!(specs.iter().any(|s| s.flower_slug == *flower), "{flower}");
        }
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
            view: AssetView::Front,
            lean_deg: None,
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
    fn plans_angled_and_bud_numbers_after_front_up_to_the_limit() {
        use AssetView::*;
        let specs = [spec("rose", "red"), spec("tulip", "yellow")];
        let jobs = plan_jobs(&specs, 5, &Manifest::default(), &assets_with("views", &[]));
        assert_eq!(
            keys(&jobs),
            vec![
                ("rose".into(), "red".into(), 1),
                ("rose".into(), "red".into(), 2),
                ("rose".into(), "red".into(), 3),
                ("rose".into(), "red".into(), 4),
                ("rose".into(), "red".into(), 5),
                // 튤립은 정면 재료만 있어서 5까지 불러도 2번에서 끝난다
                ("tulip".into(), "yellow".into(), 1),
                ("tulip".into(), "yellow".into(), 2),
            ]
        );
        let views: Vec<AssetView> = jobs.iter().map(|j| j.view).collect();
        assert_eq!(views, vec![Front, Front, Angled, Angled, Bud, Front, Front]);
        // 번호와 seed 규칙은 그대로라 실험에서 만든 3·4·5번 재료를 다시 쓸 수 있다
        assert_eq!(jobs[2].seed, asset_seed("rose", "red", 3));
        assert_eq!(jobs[2].file, "flowers/rose/red/3.png");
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

    // ---- run_batch ----

    use crate::test_support::{ORANGE, YELLOW, fake_comfyui, fast, png};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, ResponseTemplate};

    fn yellow(flower: &str) -> AssetSpec {
        AssetSpec {
            hex: "#F6D13A".into(),
            ..spec(flower, "yellow")
        }
    }

    fn job(flower: &str, variant: u32) -> Job {
        Job {
            spec: yellow(flower),
            variant,
            view: AssetView::Front,
            seed: asset_seed(flower, "yellow", variant),
            file: asset_file(flower, "yellow", variant),
        }
    }

    #[tokio::test]
    async fn saves_each_image_and_records_it_in_the_manifest() {
        let server = fake_comfyui().await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(YELLOW)))
            .mount(&server)
            .await;
        let dir = assets_with("batch-ok", &[]);
        let jobs = [job("tulip", 1), job("tulip", 2)];

        let mut lines = Vec::new();
        let report = run_batch(&Client::new(server.uri()), &jobs, &dir, &fast(), |l| {
            lines.push(l.to_string())
        })
        .await
        .unwrap();

        assert_eq!(
            report.made,
            vec!["flowers/tulip/yellow/1.png", "flowers/tulip/yellow/2.png"]
        );
        assert!(report.failed.is_empty() && report.stopped.is_none());
        // 이미지 파일이 실제로 저장되고 잘라낸 크기(40×40)다
        let saved = image::open(dir.join("flowers/tulip/yellow/2.png")).unwrap();
        assert_eq!((saved.width(), saved.height()), (40, 40));
        // 목록 파일에 seed·크기·워크플로 버전까지 기록된다
        let manifest = Manifest::load(&dir.join("manifest.json")).unwrap();
        let second = manifest.entries.iter().find(|e| e.variant == 2).unwrap();
        assert_eq!(
            (second.seed, second.width, second.workflow.as_str()),
            (asset_seed("tulip", "yellow", 2), 40, WORKFLOW_VERSION)
        );
        // 진행 상황이 한 장마다 한 줄 이상 나온다
        assert!(lines.len() >= 2, "{lines:?}");
    }

    #[tokio::test]
    async fn records_the_view_of_each_job_and_uses_its_prompt() {
        let server = fake_comfyui().await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(YELLOW)))
            .mount(&server)
            .await;
        let dir = assets_with("batch-view", &[]);
        let jobs = [Job {
            view: AssetView::Bud,
            ..job("tulip", 5)
        }];

        run_batch(&Client::new(server.uri()), &jobs, &dir, &fast(), |_| {})
            .await
            .unwrap();

        let manifest = Manifest::load(&dir.join("manifest.json")).unwrap();
        let bud = &manifest.entries[0];
        assert_eq!(bud.view, AssetView::Bud);
        assert!(bud.prompt.contains("half-open"), "{}", bud.prompt);
    }

    #[tokio::test]
    async fn keeps_going_after_a_failed_asset_and_keeps_earlier_records() {
        let server = fake_comfyui().await;
        // 첫 재료는 노랑(성공), 그 뒤로는 계속 주황(색 검사 실패)
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(YELLOW)))
            .up_to_n_times(1)
            .with_priority(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/view"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(png(ORANGE)))
            .mount(&server)
            .await;
        let dir = assets_with("batch-fail", &[]);

        let report = run_batch(
            &Client::new(server.uri()),
            &[job("tulip", 1), job("tulip", 2)],
            &dir,
            &fast(),
            |_| {},
        )
        .await
        .unwrap();

        assert_eq!(report.made, vec!["flowers/tulip/yellow/1.png"]);
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].0, "flowers/tulip/yellow/2.png");
        assert!(
            report.failed[0].1.contains("색 검사"),
            "{:?}",
            report.failed
        );
        // 실패한 것은 기록하지 않고, 앞서 만든 것은 남아 있다
        let manifest = Manifest::load(&dir.join("manifest.json")).unwrap();
        assert!(
            manifest.contains("tulip", "yellow", 1) && !manifest.contains("tulip", "yellow", 2)
        );
    }

    #[tokio::test]
    async fn stops_when_comfyui_is_unreachable() {
        // 데스크톱이 꺼졌거나 터널이 끊겼다: 130장을 하나씩 실패시키지 않고 바로 멈춘다
        let dir = assets_with("batch-down", &[]);
        let report = run_batch(
            &Client::new("http://127.0.0.1:9"),
            &[job("tulip", 1), job("tulip", 2)],
            &dir,
            &fast(),
            |_| {},
        )
        .await
        .unwrap();
        assert!(report.made.is_empty() && report.failed.is_empty());
        assert!(report.stopped.is_some());
    }

    // ---- select_specs ----

    fn slugs(specs: &[AssetSpec]) -> Vec<String> {
        specs
            .iter()
            .map(|s| format!("{}/{}", s.flower_slug, s.color_slug))
            .collect()
    }

    fn three() -> Vec<AssetSpec> {
        vec![
            spec("rose", "red"),
            spec("rose", "white"),
            spec("tulip", "yellow"),
        ]
    }

    #[test]
    fn no_filter_keeps_everything() {
        assert_eq!(
            slugs(&select_specs(three(), None)),
            vec!["rose/red", "rose/white", "tulip/yellow"]
        );
    }

    #[test]
    fn flower_filter_keeps_every_color_of_that_flower() {
        assert_eq!(
            slugs(&select_specs(three(), Some("rose"))),
            vec!["rose/red", "rose/white"]
        );
    }

    #[test]
    fn flower_and_color_filter_keeps_exactly_one() {
        assert_eq!(
            slugs(&select_specs(three(), Some("rose/white"))),
            vec!["rose/white"]
        );
    }

    #[test]
    fn unknown_filter_keeps_nothing() {
        assert!(select_specs(three(), Some("cactus")).is_empty());
        assert!(select_specs(three(), Some("rose/blue")).is_empty());
    }
}

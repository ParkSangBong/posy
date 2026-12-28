//! 목록 파일(assets/manifest.json): 어떤 재료가 어떤 파일·seed·프롬프트·워크플로로 만들어졌는지.
//! 재료 이미지(assets/flowers)와 함께 커밋해서, 같은 재료를 다시 만들 수 있게 한다.

use std::path::Path;

use crate::batch::AssetView;

/// 재료 한 장의 기록
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ManifestEntry {
    pub flower: String,
    pub color: String,
    /// 같은 꽃·색의 몇 번째 재료인가 (1부터)
    pub variant: u32,
    /// assets 폴더 기준 경로 (예: "flowers/rose/light_pink/1.png")
    pub file: String,
    pub width: u32,
    pub height: u32,
    pub seed: u64,
    /// 색 검사를 몇 번째 시도에 통과했나
    pub attempts: u32,
    pub prompt: String,
    /// 워크플로(모델·설정) 버전. 모델을 바꾸면 이 값도 바꾼다
    pub workflow: String,
    /// 꽃을 보는 방향. 이 칸이 생기기 전 재료(정면)는 JSON에 없어서 기본값 Front로 읽는다
    #[serde(default)]
    pub view: AssetView,
    /// 그림 속 꽃이 기운 각도(도). 똑바로 서면 0, 오른쪽을 향하면 +. 비스듬한 재료(Angled)만 재서 적는다.
    /// 재지 않은 재료는 JSON에도 쓰지 않는다
    // skip_serializing_if: 값이 None이면 JSON에 칸 자체를 쓰지 않는다
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lean_deg: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Manifest {
    pub entries: Vec<ManifestEntry>,
}

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("목록 파일을 읽거나 쓸 수 없다: {0}")]
    Io(#[from] std::io::Error),
    #[error("목록 파일 형식이 잘못됐다: {0}")]
    Json(#[from] serde_json::Error),
}

impl Manifest {
    /// 파일을 읽는다. 아직 없으면(첫 실행) 빈 목록
    pub fn load(path: &Path) -> Result<Manifest, ManifestError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(serde_json::from_str(&text)?),
            // 파일이 없을 때만 빈 목록. 권한 문제 같은 다른 에러는 그대로 알린다
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Manifest::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// (꽃, 색, 번호) 순으로 정렬해 보기 좋은 JSON으로 쓴다(커밋 diff가 안정적이게).
    /// 임시 파일에 먼저 쓰고 이름을 바꿔서, 쓰다가 끊겨도 기존 파일이 깨지지 않는다
    pub fn save(&self, path: &Path) -> Result<(), ManifestError> {
        let mut sorted = self.clone();
        // sort_by_key: 키(꽃, 색, 번호) 순으로 정렬. 튜플은 앞 칸부터 비교한다
        sorted
            .entries
            .sort_by_key(|e| (e.flower.clone(), e.color.clone(), e.variant));
        let text = serde_json::to_string_pretty(&sorted)? + "\n";

        // 같은 폴더의 임시 파일에 다 쓴 뒤 이름을 바꾼다. 이름 바꾸기는 한 번에 일어나서
        // 중간에 끊겨도 manifest.json이 반쯤 쓰인 상태가 되지 않는다
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, text)?;
        std::fs::rename(&temporary, path)?;
        Ok(())
    }

    /// 같은 (꽃, 색, 번호)가 있으면 바꾸고, 없으면 더한다
    pub fn upsert(&mut self, entry: ManifestEntry) {
        let same = |e: &ManifestEntry| {
            e.flower == entry.flower && e.color == entry.color && e.variant == entry.variant
        };
        // position: 조건에 맞는 첫 항목의 순번 (없으면 None)
        match self.entries.iter().position(same) {
            Some(i) => self.entries[i] = entry,
            None => self.entries.push(entry),
        }
    }

    pub fn contains(&self, flower: &str, color: &str, variant: u32) -> bool {
        self.entries
            .iter()
            .any(|e| e.flower == flower && e.color == color && e.variant == variant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    // 테스트마다 따로 쓰는 빈 임시 폴더
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("posy-manifest-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn entry(flower: &str, color: &str, variant: u32, seed: u64) -> ManifestEntry {
        ManifestEntry {
            flower: flower.into(),
            color: color.into(),
            variant,
            file: format!("flowers/{flower}/{color}/{variant}.png"),
            width: 400,
            height: 380,
            seed,
            attempts: 1,
            prompt: "a single rose".into(),
            workflow: "test".into(),
            view: AssetView::Front,
            lean_deg: None,
        }
    }

    #[test]
    fn old_entries_without_a_view_are_front() {
        // 지금 manifest.json의 126장에는 view가 없다. 다시 쓰지 않아도 정면으로 읽혀야 한다
        let json = r#"{"entries":[{"flower":"rose","color":"red","variant":1,"file":"flowers/rose/red/1.png","width":10,"height":10,"seed":1,"attempts":1,"prompt":"","workflow":""}]}"#;
        let m: Manifest = serde_json::from_str(json).unwrap();
        assert_eq!(m.entries[0].view, AssetView::Front);
    }

    #[test]
    fn view_is_written_in_lowercase() {
        let e = ManifestEntry {
            view: AssetView::Angled,
            ..entry("rose", "red", 3, 1)
        };
        assert!(
            serde_json::to_string(&e)
                .unwrap()
                .contains(r#""view":"angled""#)
        );
    }

    #[test]
    fn a_measured_lean_survives_saving_again() {
        // 재료를 더 만들 때 목록을 통째로 다시 쓴다. 손으로 잰 각도가 지워지면 안 된다
        let path = temp_dir("lean").join("manifest.json");
        let measured = ManifestEntry {
            view: AssetView::Angled,
            lean_deg: Some(-40.0),
            ..entry("gerbera", "red", 3, 1)
        };
        let manifest = Manifest {
            entries: vec![measured, entry("rose", "red", 1, 1)],
        };
        manifest.save(&path).unwrap();
        assert_eq!(Manifest::load(&path).unwrap(), manifest);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text.matches("lean_deg").count(),
            1,
            "재지 않은 재료에는 쓰지 않는다"
        );
    }

    #[test]
    fn missing_file_is_an_empty_manifest() {
        let dir = temp_dir("missing");
        assert_eq!(
            Manifest::load(&dir.join("manifest.json")).unwrap(),
            Manifest::default()
        );
    }

    #[test]
    fn saved_manifest_loads_back_the_same() {
        let path = temp_dir("roundtrip").join("manifest.json");
        let manifest = Manifest {
            entries: vec![entry("rose", "red", 1, 11), entry("tulip", "yellow", 2, 22)],
        };
        manifest.save(&path).unwrap();
        assert_eq!(Manifest::load(&path).unwrap(), manifest);
    }

    #[test]
    fn save_sorts_entries_and_writes_readable_json() {
        let path = temp_dir("sorted").join("manifest.json");
        let manifest = Manifest {
            entries: vec![
                entry("tulip", "yellow", 1, 1),
                entry("rose", "white", 2, 2),
                entry("rose", "white", 1, 3),
                entry("rose", "red", 1, 4),
            ],
        };
        manifest.save(&path).unwrap();
        let keys: Vec<(String, String, u32)> = Manifest::load(&path)
            .unwrap()
            .entries
            .into_iter()
            .map(|e| (e.flower, e.color, e.variant))
            .collect();
        assert_eq!(
            keys,
            vec![
                ("rose".into(), "red".into(), 1),
                ("rose".into(), "white".into(), 1),
                ("rose".into(), "white".into(), 2),
                ("tulip".into(), "yellow".into(), 1),
            ]
        );
        let text = std::fs::read_to_string(&path).unwrap();
        // 줄바꿈과 들여쓰기가 있고 파일 끝에 줄바꿈 하나
        assert!(text.contains("\n  ") && text.ends_with("}\n"), "{text}");
    }

    #[test]
    fn save_leaves_no_temporary_file() {
        let dir = temp_dir("atomic");
        Manifest::default()
            .save(&dir.join("manifest.json"))
            .unwrap();
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["manifest.json"]);
    }

    #[test]
    fn upsert_replaces_the_same_asset_instead_of_duplicating() {
        let mut manifest = Manifest::default();
        manifest.upsert(entry("rose", "red", 1, 11));
        manifest.upsert(entry("rose", "red", 2, 12));
        manifest.upsert(entry("rose", "red", 1, 99));
        assert_eq!(manifest.entries.len(), 2);
        let first = manifest.entries.iter().find(|e| e.variant == 1).unwrap();
        assert_eq!(first.seed, 99);
    }

    #[test]
    fn contains_checks_flower_color_and_variant() {
        let mut manifest = Manifest::default();
        manifest.upsert(entry("rose", "red", 1, 11));
        assert!(manifest.contains("rose", "red", 1));
        assert!(!manifest.contains("rose", "red", 2));
        assert!(!manifest.contains("rose", "white", 1));
    }

    #[test]
    fn broken_json_is_an_error() {
        let path = temp_dir("broken").join("manifest.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert!(matches!(Manifest::load(&path), Err(ManifestError::Json(_))));
    }
}

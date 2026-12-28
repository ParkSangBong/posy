//! 꽃 재료 이미지 모음. 목록 파일(assets/manifest.json)과 이미지를 한 번에 읽어 두고,
//! 장면의 꽃 한 송이마다 어떤 재료 이미지를 쓸지 고른다.

use std::collections::BTreeMap;
use std::path::Path;

/// 재료 이미지 한 장
#[derive(Debug, Clone, PartialEq)]
pub struct AssetImage {
    /// PNG 파일 내용 그대로 (SVG 안에 base64로 넣는다)
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// 그림 속 꽃이 기운 각도(도). 똑바로 서면 0, 오른쪽을 향하면 +
    pub lean_deg: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("{file} 파일을 읽을 수 없다: {source}")]
    Io {
        file: String,
        source: std::io::Error,
    },
    #[error("{file} 형식이 잘못됐다: {source}")]
    Json {
        file: String,
        source: serde_json::Error,
    },
    #[error("{flower}/{color} 재료 이미지가 없다")]
    MissingAsset { flower: String, color: String },
    #[error("{hex}는 #RRGGBB 형식의 색이 아니다")]
    BadColor { hex: String },
    #[error("SVG를 그릴 수 없다: {reason}")]
    Svg { reason: String },
}

/// 재료가 꽃을 어느 방향에서 본 모습인가 (assets 크레이트의 AssetView와 같은 값).
/// 목록 파일에 view 칸이 없는 예전 재료는 정면이다
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Front,
    Angled,
    Bud,
}

/// 꽃·색·방향별 재료 이미지들 (번호 순)
// BTreeMap: 키 순서대로 정렬된 Map(JS Map은 넣은 순서). 반복 순서가 항상 같아서
// "같은 입력 → 같은 결과"를 지켜야 하는 render에 맞는다
#[derive(Debug, Clone, Default)]
pub struct AssetLibrary {
    by_kind: BTreeMap<(String, String, View), Vec<AssetImage>>,
}

// 목록 파일에서 render에 필요한 필드만 읽는다. seed·prompt 같은 나머지 필드는 serde가 무시한다.
// assets 크레이트의 Manifest를 쓰면 ComfyUI 클라이언트·sqlx까지 딸려 와서 따로 둔다
#[derive(serde::Deserialize)]
struct ManifestFile {
    entries: Vec<Entry>,
}

#[derive(serde::Deserialize)]
struct Entry {
    flower: String,
    color: String,
    variant: u32,
    file: String,
    width: u32,
    height: u32,
    #[serde(default)]
    view: View,
    #[serde(default)]
    lean_deg: f64,
}

impl AssetLibrary {
    /// assets 폴더의 manifest.json과 거기 적힌 이미지를 모두 읽는다
    pub fn load(assets_dir: &Path) -> Result<AssetLibrary, RenderError> {
        let manifest_path = assets_dir.join("manifest.json");
        let text = std::fs::read_to_string(&manifest_path).map_err(io_error(&manifest_path))?;
        let manifest: ManifestFile =
            serde_json::from_str(&text).map_err(|source| RenderError::Json {
                file: manifest_path.display().to_string(),
                source,
            })?;

        // 꽃·색·방향별로 (번호, 이미지)를 모은 뒤 번호 순으로 정렬한다
        let mut numbered: BTreeMap<(String, String, View), Vec<(u32, AssetImage)>> =
            BTreeMap::new();
        for e in manifest.entries {
            let path = assets_dir.join(&e.file);
            let png = std::fs::read(&path).map_err(io_error(&path))?;
            let image = AssetImage {
                png,
                width: e.width,
                height: e.height,
                lean_deg: e.lean_deg,
            };
            // entry(키).or_default(): 키가 없으면 빈 Vec을 넣고, 그 Vec을 빌려 준다
            numbered
                .entry((e.flower, e.color, e.view))
                .or_default()
                .push((e.variant, image));
        }
        let by_kind = numbered
            .into_iter()
            .map(|(kind, mut images)| {
                images.sort_by_key(|(variant, _)| *variant);
                (kind, images.into_iter().map(|(_, image)| image).collect())
            })
            .collect();
        Ok(AssetLibrary { by_kind })
    }

    /// 같은 꽃·색의 `occurrence`번째 송이(0부터)에 쓸 정면 이미지. 재료를 번호 순으로 번갈아 쓴다
    /// (재료가 2장이면 0 → 1번, 1 → 2번, 2 → 1번 …). 같은 그림이 나란히 반복되지 않게 하려는 것
    pub fn pick(
        &self,
        flower: &str,
        color: &str,
        occurrence: usize,
    ) -> Result<&AssetImage, RenderError> {
        self.pick_view(flower, color, View::Front, occurrence)
            .ok_or_else(|| RenderError::MissingAsset {
                flower: flower.to_string(),
                color: color.to_string(),
            })
    }

    /// `pick`과 같지만 방향을 고른다. 그 꽃·색에 이 방향의 재료가 없으면 None
    /// (비스듬한 재료가 없는 꽃은 그리는 쪽이 정면으로 그린다)
    pub fn pick_view(
        &self,
        flower: &str,
        color: &str,
        view: View,
        occurrence: usize,
    ) -> Option<&AssetImage> {
        let images = self
            .by_kind
            .get(&(flower.to_string(), color.to_string(), view))
            .filter(|images| !images.is_empty())?;
        Some(&images[occurrence % images.len()])
    }
}

/// 테스트용: 파일 없이 메모리의 이미지로 만든다 (다른 모듈 테스트에서 쓴다)
impl AssetLibrary {
    /// 파일 없이 메모리의 이미지로 만든다. 재료 PNG가 없는 곳(CI의 API 테스트 등)에서 쓴다.
    /// 이미지는 꽃·색마다 번호 순으로 넣는다
    pub fn from_images(kinds: Vec<(&str, &str, Vec<AssetImage>)>) -> AssetLibrary {
        AssetLibrary::from_views(
            kinds
                .into_iter()
                .map(|(flower, color, images)| (flower, color, View::Front, images))
                .collect(),
        )
    }

    /// `from_images`와 같지만 방향도 정한다 (비스듬·봉오리 재료가 있는 테스트용)
    pub fn from_views(kinds: Vec<(&str, &str, View, Vec<AssetImage>)>) -> AssetLibrary {
        let by_kind = kinds
            .into_iter()
            .map(|(flower, color, view, images)| {
                ((flower.to_string(), color.to_string(), view), images)
            })
            .collect();
        AssetLibrary { by_kind }
    }
}

// 파일 읽기 에러에 어느 파일인지 담는다. `.map_err(io_error(&path))`처럼 쓴다
fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> RenderError {
    let file = path.display().to_string();
    // move: 클로저가 file을 빌리지 않고 가져간다(함수가 끝나도 클로저가 file을 쓸 수 있게)
    move |source| RenderError::Io { file, source }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    // 테스트마다 따로 쓰는 빈 임시 폴더
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("posy-render-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // width×height 단색 PNG 바이트 (resvg에 들어 있는 tiny-skia로 만든다)
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height).unwrap();
        pixmap.fill(resvg::tiny_skia::Color::from_rgba8(200, 30, 60, 255));
        pixmap.encode_png().unwrap()
    }

    // 목록 파일 한 항목 (render가 쓰지 않는 seed 등도 실제 형식대로 넣는다)
    fn entry(flower: &str, color: &str, variant: u32, width: u32, height: u32) -> String {
        format!(
            r#"{{"flower":"{flower}","color":"{color}","variant":{variant},
                "file":"flowers/{flower}/{color}/{variant}.png","width":{width},"height":{height},
                "seed":17990420010751135706,"attempts":1,"prompt":"p","workflow":"w"}}"#
        )
    }

    // 목록 파일과, 거기 적힌 이미지 중 `with_files`가 true인 것들을 폴더에 쓴다
    fn write_assets(dir: &Path, entries: &[(&str, &str, u32, u32, u32)], with_files: bool) {
        let json: Vec<String> = entries
            .iter()
            .map(|&(f, c, v, w, h)| entry(f, c, v, w, h))
            .collect();
        std::fs::write(
            dir.join("manifest.json"),
            format!(r#"{{"entries":[{}]}}"#, json.join(",")),
        )
        .unwrap();
        if with_files {
            for &(f, c, v, w, h) in entries {
                let file = dir.join(format!("flowers/{f}/{c}/{v}.png"));
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, png(w, h)).unwrap();
            }
        }
    }

    // 장미 빨강의 목록 파일과 PNG: (번호, view 칸, 너비). view가 None이면 그 칸을 쓰지 않는다(예전 재료)
    fn write_rose_views(dir: &Path, entries: &[(u32, Option<&str>, u32)]) {
        let json: Vec<String> = entries
            .iter()
            .map(|&(v, view, w)| {
                let base = entry("rose", "red", v, w, 10);
                match view {
                    // 마지막 }를 떼고 view 칸을 붙인다
                    Some(view) => format!(r#"{},"view":"{view}"}}"#, &base[..base.len() - 1]),
                    None => base,
                }
            })
            .collect();
        std::fs::write(
            dir.join("manifest.json"),
            format!(r#"{{"entries":[{}]}}"#, json.join(",")),
        )
        .unwrap();
        for &(v, _, w) in entries {
            let file = dir.join(format!("flowers/rose/red/{v}.png"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, png(w, 10)).unwrap();
        }
    }

    #[test]
    fn front_turns_skip_angled_and_bud_assets() {
        let dir = temp_dir("front-only");
        write_rose_views(
            &dir,
            &[
                (1, None, 10),
                (2, Some("front"), 20),
                (3, Some("angled"), 30),
                (5, Some("bud"), 50),
            ],
        );
        let library = AssetLibrary::load(&dir).unwrap();
        let widths: Vec<u32> = (0..3)
            .map(|k| library.pick("rose", "red", k).unwrap().width)
            .collect();
        // 비스듬·봉오리 재료가 생겨도 지금 밑그림(정면 번갈아 쓰기)은 그대로다
        assert_eq!(widths, vec![10, 20, 10]);
    }

    #[test]
    fn picks_angled_and_bud_assets_by_view_in_turn() {
        let dir = temp_dir("views");
        write_rose_views(
            &dir,
            &[
                (1, None, 10),
                (3, Some("angled"), 30),
                (4, Some("angled"), 40),
                (5, Some("bud"), 50),
            ],
        );
        let library = AssetLibrary::load(&dir).unwrap();
        let angled: Vec<u32> = (0..3)
            .map(|k| {
                library
                    .pick_view("rose", "red", View::Angled, k)
                    .unwrap()
                    .width
            })
            .collect();
        assert_eq!(angled, vec![30, 40, 30]);
        assert_eq!(
            library
                .pick_view("rose", "red", View::Bud, 0)
                .unwrap()
                .width,
            50
        );
    }

    #[test]
    fn reads_how_far_the_flower_leans_in_the_picture() {
        let dir = temp_dir("lean");
        write_rose_views(&dir, &[(1, None, 10), (3, Some("angled"), 30)]);
        // 3번에만 각도를 적는다
        let path = dir.join("manifest.json");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(
            &path,
            text.replace(r#""view":"angled""#, r#""view":"angled","lean_deg":-40.0"#),
        )
        .unwrap();
        let library = AssetLibrary::load(&dir).unwrap();
        let lean = |view| library.pick_view("rose", "red", view, 0).unwrap().lean_deg;
        assert_eq!((lean(View::Front), lean(View::Angled)), (0.0, -40.0));
    }

    #[test]
    fn a_view_the_flower_does_not_have_is_none() {
        let dir = temp_dir("no-view");
        write_assets(&dir, &[("tulip", "yellow", 1, 8, 16)], true);
        let library = AssetLibrary::load(&dir).unwrap();
        assert!(
            library
                .pick_view("tulip", "yellow", View::Angled, 0)
                .is_none()
        );
        assert!(
            library
                .pick_view("tulip", "white", View::Front, 0)
                .is_none()
        );
    }

    #[test]
    fn from_views_builds_the_library_in_memory() {
        let img = |w| AssetImage {
            png: vec![],
            width: w,
            height: 10,
            lean_deg: 0.0,
        };
        let library = AssetLibrary::from_views(vec![
            ("rose", "red", View::Front, vec![img(10)]),
            ("rose", "red", View::Angled, vec![img(30)]),
        ]);
        assert_eq!(library.pick("rose", "red", 0).unwrap().width, 10);
        assert_eq!(
            library
                .pick_view("rose", "red", View::Angled, 0)
                .unwrap()
                .width,
            30
        );
    }

    #[test]
    fn picks_the_variants_of_a_kind_in_turn() {
        let dir = temp_dir("turn");
        write_assets(
            &dir,
            &[
                ("rose", "red", 1, 10, 10),
                ("rose", "red", 2, 20, 10),
                ("tulip", "yellow", 1, 8, 16),
            ],
            true,
        );
        let library = AssetLibrary::load(&dir).unwrap();

        let widths: Vec<u32> = (0..4)
            .map(|k| library.pick("rose", "red", k).unwrap().width)
            .collect();
        assert_eq!(widths, vec![10, 20, 10, 20]);
        // 한 장뿐이면 계속 그 한 장
        for k in 0..3 {
            let tulip = library.pick("tulip", "yellow", k).unwrap();
            assert_eq!((tulip.width, tulip.height), (8, 16));
        }
    }

    #[test]
    fn variants_follow_their_number_not_the_manifest_order() {
        let dir = temp_dir("order");
        write_assets(
            &dir,
            &[("rose", "red", 2, 20, 10), ("rose", "red", 1, 10, 10)],
            true,
        );
        let library = AssetLibrary::load(&dir).unwrap();
        assert_eq!(library.pick("rose", "red", 0).unwrap().width, 10);
        assert_eq!(library.pick("rose", "red", 1).unwrap().width, 20);
    }

    #[test]
    fn keeps_the_png_bytes_as_they_are() {
        let dir = temp_dir("bytes");
        write_assets(&dir, &[("rose", "red", 1, 10, 10)], true);
        let library = AssetLibrary::load(&dir).unwrap();
        assert_eq!(library.pick("rose", "red", 0).unwrap().png, png(10, 10));
    }

    #[test]
    fn a_kind_without_assets_is_an_error() {
        let dir = temp_dir("kind");
        write_assets(&dir, &[("rose", "red", 1, 10, 10)], true);
        let library = AssetLibrary::load(&dir).unwrap();
        let err = library.pick("rose", "blue", 0).unwrap_err();
        assert!(
            matches!(&err, RenderError::MissingAsset { flower, color } if flower == "rose" && color == "blue"),
            "{err:?}"
        );
    }

    #[test]
    fn missing_manifest_is_an_error() {
        // 밑그림은 재료 없이 그릴 수 없으므로, 목록 파일이 없으면 0개가 아니라 에러다
        let err = AssetLibrary::load(&temp_dir("no-manifest")).unwrap_err();
        assert!(
            matches!(&err, RenderError::Io { file, .. } if file.ends_with("manifest.json")),
            "{err:?}"
        );
    }

    #[test]
    fn missing_image_file_is_reported_with_its_path() {
        // 목록에는 있는데 이미지가 없다 (재료를 아직 안 받은 컴퓨터 등)
        let dir = temp_dir("no-image");
        write_assets(&dir, &[("rose", "red", 1, 10, 10)], false);
        let err = AssetLibrary::load(&dir).unwrap_err();
        assert!(
            matches!(&err, RenderError::Io { file, .. } if file.ends_with("flowers/rose/red/1.png")),
            "{err:?}"
        );
    }

    #[test]
    fn broken_manifest_is_a_json_error() {
        let dir = temp_dir("broken");
        std::fs::write(dir.join("manifest.json"), r#"{ "entries": [ "#).unwrap();
        let err = AssetLibrary::load(&dir).unwrap_err();
        assert!(matches!(err, RenderError::Json { .. }), "{err:?}");
    }
}

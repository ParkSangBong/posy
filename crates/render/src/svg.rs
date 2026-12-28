//! 밑그림 SVG 만들기. 꽃 한 송이를 어떤 크기·위치로 그릴지 계산하고 SVG 조각으로 쓴 뒤,
//! 포장지와 함께 장면 하나의 SVG 전체로 묶는다.

use bouquet_core::catalog::Role;
use bouquet_core::layout::{PlacedFlower, SPIKE_FLOWERS, Scene};

use std::collections::BTreeMap;

use crate::assets::{AssetImage, AssetLibrary, RenderError, View};
use crate::frame::{CANVAS_HEIGHT, CANVAS_WIDTH, Frame};
use crate::wrap::{paper_shape, wrap_svg};

/// 송이 하나를 그릴 픽셀 값
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowerBox {
    /// 기준점 위치(px)
    pub x: f64,
    pub y: f64,
    /// 이미지 크기(px)
    pub width: f64,
    pub height: f64,
    /// 이미지 안에서 기준점의 비율 (0~1, 왼쪽 위가 0)
    pub anchor: (f64, f64),
    /// 이미지 위에서부터 남길 비율 (나머지는 잘라낸다)
    pub keep: f64,
    pub rotation_deg: f64,
}

/// 재료 이미지의 어느 변을 "지름 × 배율"에 맞출지
// enum: 정해진 몇 가지 중 하나인 값. TS의 문자열 유니온('long' | 'width' | 'height')과 비슷하다
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fit {
    /// 긴 변 (위에서 본 꽃송이: 가로·세로 어느 쪽이 길든 지름 안에 들어오게)
    LongSide,
    Width,
    Height,
}

/// 꽃 종류별 그리기 규칙. 시험 렌더(Phase 4-2)에서 눈으로 맞춘 값이다
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    fit: Fit,
    /// 맞출 변의 길이 = 지름 × size_k. 재료에는 꽃 둘레에 여백과 꽃잎 끝이 있어서 1보다 크다
    pub(crate) size_k: f64,
    anchor: (f64, f64),
    keep: f64,
    /// 장면 회전에 곱하는 값
    rotation_k: f64,
}

/// 옆모습 재료(짧은 줄기 포함). 줄기가 포장지 밖으로 나오지 않게 위쪽만 그린다
const SIDE_VIEW: &[&str] = &["tulip", "calla"];
/// 긴 꽃대 재료. 지름은 꽃대 폭이라 폭을 맞추고, 꽃대는 자르지 않는다.
/// 레이아웃도 이 꽃들을 맨 뒤에 그리도록 순서를 정해서, 목록을 bouquet-core 한곳에 둔다
const SPIKES: &[&str] = SPIKE_FLOWERS;
/// 실제로 큰 꽃은 그릴 때만 이 배율로 줄인다. 실제 크기로 그리면 장미 같은 꽃을 덮어서
/// 사진에서 큰 꽃만 눈에 띄었다. 자리와 포장지는 실제 크기 그대로라 꽃 사이가 조금 벌어지고,
/// 그 틈은 AI 사진화가 잎과 필러로 채운다 (Phase 12, 사진 비교로 고른 값)
const DRAW_SHRINK: &[(&str, f64)] = &[
    ("hydrangea", 0.47),
    ("lily", 0.53),
    ("sunflower", 0.53),
    ("peony", 0.67),
    ("gerbera", 0.7),
];

pub(crate) fn look(flower: &str, role: Role) -> Look {
    // 꽃 재료는 이미 조금씩 비스듬해서 장면 회전의 절반만 준다. 잎은 그대로 돈다
    let flower_look = |fit, size_k, anchor, keep| Look {
        fit,
        size_k,
        anchor,
        keep,
        rotation_k: 0.5,
    };
    match role {
        // 잎은 꽃보다 작게(길이 × 0.85). 1.15일 때는 장미보다 커서 꽃보다 잎이 먼저 보였다
        Role::Greenery => Look {
            fit: Fit::Height,
            size_k: 0.85,
            anchor: (0.5, 1.0),
            keep: 1.0,
            rotation_k: 1.0,
        },
        Role::Filler => flower_look(Fit::Width, 1.7, (0.5, 0.38), 1.0),
        Role::Main if SIDE_VIEW.contains(&flower) => {
            flower_look(Fit::Width, 1.45, (0.5, 0.3), 0.62)
        }
        Role::Main if SPIKES.contains(&flower) => flower_look(Fit::Width, 1.4, (0.5, 0.5), 1.0),
        Role::Main => flower_look(Fit::LongSide, 1.4, (0.5, 0.5), 1.0),
    }
}

/// 장면의 꽃 한 송이를 재료 이미지로 그릴 위치·크기·회전
pub fn place_flower(p: &PlacedFlower, image: &AssetImage, frame: &Frame) -> FlowerBox {
    let l = look(&p.flower, p.role);
    // 표에 없는 꽃은 1배. find는 Option을 돌려줘서 map_or로 "없으면 1.0"을 정한다
    let shrink = DRAW_SHRINK
        .iter()
        .find(|(slug, _)| *slug == p.flower)
        .map_or(1.0, |(_, k)| *k);
    let size = p.diameter_mm * frame.scale * l.size_k * shrink;
    let (w, h) = (f64::from(image.width), f64::from(image.height));
    let fit_width = match l.fit {
        Fit::Width => true,
        Fit::Height => false,
        Fit::LongSide => w >= h,
    };
    // 비율을 지키며 한 변을 size에 맞춘다
    let (width, height) = if fit_width {
        (size, size * h / w)
    } else {
        (size * w / h, size)
    };
    let (x, y) = frame.to_px(p.x_mm, p.y_mm);
    FlowerBox {
        x,
        y,
        width,
        height,
        anchor: l.anchor,
        keep: l.keep,
        rotation_deg: p.rotation_deg * l.rotation_k,
    }
}

/// 가운데에서 이만큼(가장 먼 꽃까지 거리의 비율)보다 먼 꽃이 가장자리다 (Phase 14 실험 값)
const RIM_RATIO: f64 = 0.55;

/// 가운데에서 (dx, dy) 쪽에 있는 꽃의 재료를 돌릴 각도(도, 시계 방향). 재료의 위쪽(꽃의 얼굴)이
/// 바깥을 보게 한다. 장면 y도 이미지처럼 아래로 커져서 위쪽 (0, -1)이 0도, 오른쪽이 90도다
pub(crate) fn outward_deg(dx: f64, dy: f64) -> f64 {
    dx.atan2(-dy).to_degrees()
}

/// 꽃마다 가장자리면 바깥으로 돌릴 각도, 아니면 None. 위에서 본 주인공 꽃만 본다
/// (옆모습·꽃대 재료는 기울여도 달라 보이지 않고, 필러·소재는 꽃다발의 모양을 정하지 않는다).
/// 가장자리인지는 그 꽃들의 평균 위치(가운데)에서 재고, 기울일 방향은 `from`(묶는 점, mm)에서
/// 꽃 쪽으로 잰다. 줄기는 묶는 점에서 뻗어 나가므로, 가운데에서 재면 아래쪽 꽃이 거꾸로 섰다(Phase 23)
pub(crate) fn rim_turns(flowers: &[PlacedFlower], from: (f64, f64)) -> Vec<Option<f64>> {
    let turns = |p: &PlacedFlower| {
        p.role == Role::Main
            && !SIDE_VIEW.contains(&p.flower.as_str())
            && !SPIKES.contains(&p.flower.as_str())
    };
    let tops: Vec<&PlacedFlower> = flowers.iter().filter(|p| turns(p)).collect();
    if tops.is_empty() {
        return vec![None; flowers.len()];
    }
    let n = tops.len() as f64;
    let cx = tops.iter().map(|p| p.x_mm).sum::<f64>() / n;
    let cy = tops.iter().map(|p| p.y_mm).sum::<f64>() / n;
    let dist = |p: &PlacedFlower| (p.x_mm - cx).hypot(p.y_mm - cy);
    // fold: 처음 값(0)에서 시작해 하나씩 큰 값을 남긴다 (f64에는 max()가 없어서 이렇게 쓴다)
    let farthest = tops.iter().map(|p| dist(p)).fold(0.0, f64::max);
    flowers
        .iter()
        .map(|p| {
            let rim = turns(p) && farthest > 0.0 && dist(p) > RIM_RATIO * farthest;
            rim.then(|| outward_deg(p.x_mm - from.0, p.y_mm - from.1))
        })
        .collect()
}

/// 송이 하나의 SVG 조각. `id`는 SVG 안에서 겹치지 않는 번호(잘라내기 영역 이름에 쓴다)
pub fn flower_svg(b: &FlowerBox, png: &[u8], id: usize) -> String {
    use base64::Engine;
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    // 기준점이 (0, 0)에 오게 이미지를 옮긴 뒤, 그룹째 기준점 위치로 옮기고 돌린다
    let (ix, iy) = (-b.anchor.0 * b.width, -b.anchor.1 * b.height);
    let (x, y, rot) = (b.x, b.y, b.rotation_deg);
    let (w, h) = (b.width, b.height);
    let kept = h * b.keep;
    format!(
        r#"<g transform="translate({x:.1} {y:.1}) rotate({rot:.1})"><clipPath id="clip{id}"><rect x="{ix:.1}" y="{iy:.1}" width="{w:.1}" height="{kept:.1}"/></clipPath><image clip-path="url(#clip{id})" x="{ix:.1}" y="{iy:.1}" width="{w:.1}" height="{h:.1}" xlink:href="data:image/png;base64,{data}"/></g>"#
    )
}

/// 장면 하나의 밑그림 SVG 전체
/// 순서: 배경 → 뒤 포장지·줄기 → 꽃(장면 목록 순서, 뒤에서 앞으로) → 앞 포장지·리본.
/// `hex`는 포장지 색 "#RRGGBB"
pub fn scene_svg(scene: &Scene, library: &AssetLibrary, hex: &str) -> Result<String, RenderError> {
    let frame = Frame::fit(scene);
    let paper = paper_shape(scene, &frame);
    let flower_count = scene
        .flowers
        .iter()
        .filter(|p| p.role != Role::Greenery)
        .count();
    let wrap = wrap_svg(&paper, &frame, hex, flower_count)?;

    let (w, h) = (CANVAS_WIDTH, CANVAS_HEIGHT);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><filter id="shadow" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0" dy="3" stdDeviation="5" flood-color="#3A2A20" flood-opacity="0.22"/></filter></defs><rect width="100%" height="100%" fill="#F3F0EB"/>"##
    );
    svg += &wrap.behind;

    // 가장자리 꽃은 비스듬한 재료를 바깥쪽으로 기울여, 꽃마다 방향이 달라 보이게 한다(Phase 14).
    // 바깥쪽 = 묶는 점에서 꽃 쪽 (Phase 23)
    // 같은 꽃·색의 가장자리 송이는 비스듬 → 비스듬 → 봉오리 순서로 쓴다(봉오리 재료가 없으면 비스듬만)
    let turns = rim_turns(&scene.flowers, frame.to_mm(frame.tie.0, frame.tie.1));
    // 같은 꽃·색이 몇 번째 나왔는지 방향별로 세서 재료를 번갈아 쓴다
    let mut seen: BTreeMap<(&str, &str, View), usize> = BTreeMap::new();
    let mut rim_seen: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for (id, (p, turn)) in scene.flowers.iter().zip(&turns).enumerate() {
        let kind = (p.flower.as_str(), p.color.as_str());
        let has = |view| library.pick_view(kind.0, kind.1, view, 0).is_some();
        // 비스듬한 재료가 없는 꽃은 가장자리여도 지금처럼 정면으로 그린다
        let outward = turn.filter(|_| has(View::Angled));
        let view = match outward {
            Some(_) => {
                let k = rim_seen.entry(kind).or_default();
                let view = if *k % 3 == 2 && has(View::Bud) {
                    View::Bud
                } else {
                    View::Angled
                };
                // *k: 빌린 값(&mut usize)이 가리키는 숫자 자체를 바꾼다
                *k += 1;
                view
            }
            None => View::Front,
        };
        let occurrence = seen.entry((kind.0, kind.1, view)).or_default();
        let image = library
            .pick_view(kind.0, kind.1, view, *occurrence)
            .ok_or_else(|| RenderError::MissingAsset {
                flower: p.flower.clone(),
                color: p.color.clone(),
            })?;
        *occurrence += 1;
        let mut b = place_flower(p, image, &frame);
        b.rotation_deg += outward.unwrap_or(0.0);
        svg += &format!(
            r#"<g filter="url(#shadow)">{}</g>"#,
            flower_svg(&b, &image.png, id)
        );
    }

    svg += &wrap.front;
    svg += "</svg>\n";
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Rect;
    use base64::Engine;

    const EPS: f64 = 1e-6;

    // 배율 2px/mm, 원점 (400, 300)인 프레임
    fn frame() -> Frame {
        let r = Rect {
            left: 0.0,
            top: 0.0,
            right: 800.0,
            bottom: 600.0,
        };
        Frame {
            scale: 2.0,
            origin: (400.0, 300.0),
            heads: r,
            tie: (400.0, 900.0),
        }
    }

    fn placed(flower: &str, role: Role, diameter_mm: f64, rotation_deg: f64) -> PlacedFlower {
        PlacedFlower {
            flower: flower.into(),
            color: "red".into(),
            role,
            x_mm: 10.0,
            y_mm: -20.0,
            diameter_mm,
            rotation_deg,
        }
    }

    fn image(width: u32, height: u32) -> AssetImage {
        AssetImage {
            png: vec![1, 2, 3],
            width,
            height,
            lean_deg: 0.0,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < EPS
    }

    #[test]
    fn top_view_flower_fits_its_long_side_to_the_diameter_and_is_centered() {
        // 장미 70mm × 2px × 1.4 = 196px
        let f = frame();
        let wide = place_flower(&placed("rose", Role::Main, 70.0, 0.0), &image(500, 400), &f);
        assert!(
            close(wide.width, 196.0) && close(wide.height, 156.8),
            "{wide:?}"
        );
        let tall = place_flower(&placed("rose", Role::Main, 70.0, 0.0), &image(400, 500), &f);
        assert!(
            close(tall.width, 156.8) && close(tall.height, 196.0),
            "{tall:?}"
        );
        assert_eq!((wide.x, wide.y), f.to_px(10.0, -20.0));
        assert_eq!((wide.anchor, wide.keep), ((0.5, 0.5), 1.0));
    }

    #[test]
    fn big_flowers_are_drawn_smaller_in_the_same_place() {
        // 같은 180mm라도 수국은 그릴 때만 0.47배: 180 × 2px × 1.4 × 0.47 = 236.88px (장미는 504px)
        let f = frame();
        let rose = place_flower(
            &placed("rose", Role::Main, 180.0, 0.0),
            &image(500, 500),
            &f,
        );
        let hydrangea = place_flower(
            &placed("hydrangea", Role::Main, 180.0, 0.0),
            &image(500, 500),
            &f,
        );
        assert!(close(rose.width, 504.0), "{rose:?}");
        assert!(
            close(hydrangea.width, 236.88) && close(hydrangea.height, 236.88),
            "{hydrangea:?}"
        );
        // 자리는 그대로
        assert_eq!((hydrangea.x, hydrangea.y), (rose.x, rose.y));
    }

    #[test]
    fn side_view_flowers_are_anchored_high_and_cut_above_the_stem() {
        // 튤립 50mm × 2 × 1.45 = 145px 폭, 세로 2배 이미지 → 290px
        let b = place_flower(
            &placed("tulip", Role::Main, 50.0, 0.0),
            &image(300, 600),
            &frame(),
        );
        assert!(close(b.width, 145.0) && close(b.height, 290.0), "{b:?}");
        assert_eq!((b.anchor, b.keep), ((0.5, 0.3), 0.62));
        let calla = place_flower(
            &placed("calla", Role::Main, 60.0, 0.0),
            &image(300, 600),
            &frame(),
        );
        assert_eq!(calla.keep, 0.62);
    }

    #[test]
    fn spikes_keep_their_width_so_the_whole_spike_shows() {
        // 스토크 40mm(꽃대 폭) × 2 × 1.4 = 112px 폭, 꽃대는 길게 280px, 자르지 않는다
        let b = place_flower(
            &placed("stock", Role::Main, 40.0, 0.0),
            &image(200, 500),
            &frame(),
        );
        assert!(close(b.width, 112.0) && close(b.height, 280.0), "{b:?}");
        assert_eq!(b.keep, 1.0);
        let d = place_flower(
            &placed("delphinium", Role::Main, 40.0, 0.0),
            &image(200, 500),
            &frame(),
        );
        assert!(close(d.width, 112.0), "{d:?}");
    }

    #[test]
    fn filler_is_drawn_larger_than_its_diameter() {
        // 안개꽃 45mm × 2 × 1.7 = 153px
        let b = place_flower(
            &placed("gypsophila", Role::Filler, 45.0, 0.0),
            &image(300, 300),
            &frame(),
        );
        assert!(close(b.width, 153.0) && close(b.height, 153.0), "{b:?}");
        assert_eq!(b.anchor, (0.5, 0.38));
    }

    #[test]
    fn greenery_grows_from_its_base_by_its_length() {
        // 유칼립투스 길이 90mm × 2 × 0.85 = 153px 높이, 밑동(아래 가운데)이 기준점
        let b = place_flower(
            &placed("eucalyptus", Role::Greenery, 90.0, 0.0),
            &image(200, 400),
            &frame(),
        );
        assert!(close(b.height, 153.0) && close(b.width, 76.5), "{b:?}");
        assert_eq!(b.anchor, (0.5, 1.0));
    }

    #[test]
    fn flowers_turn_half_as_much_as_greenery() {
        // 꽃 재료는 이미 조금씩 비스듬해서 장면 회전의 절반만 준다
        let f = frame();
        let rose = place_flower(
            &placed("rose", Role::Main, 70.0, 30.0),
            &image(500, 500),
            &f,
        );
        let leaf = place_flower(
            &placed("eucalyptus", Role::Greenery, 90.0, 30.0),
            &image(200, 400),
            &f,
        );
        assert!(close(rose.rotation_deg, 15.0) && close(leaf.rotation_deg, 30.0));
    }

    #[test]
    fn look_table_only_names_flowers_in_the_seed() {
        // 오타로 없는 꽃을 적으면 기본 규칙으로 조용히 넘어가므로 시드 CSV와 대조한다
        let csv = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../db/seed/flowers.csv"
        ))
        .unwrap();
        let slugs: Vec<&str> = csv
            .lines()
            .skip(1)
            .filter_map(|l| l.split(',').next())
            .collect();
        for slug in SIDE_VIEW
            .iter()
            .chain(SPIKES)
            .chain(DRAW_SHRINK.iter().map(|(slug, _)| slug))
        {
            assert!(slugs.contains(slug), "시드에 없는 꽃: {slug}");
        }
        assert!(!SIDE_VIEW.is_empty() && !SPIKES.is_empty());
    }

    fn sample_box() -> FlowerBox {
        FlowerBox {
            x: 420.0,
            y: 260.0,
            width: 100.0,
            height: 200.0,
            anchor: (0.5, 0.3),
            keep: 0.62,
            rotation_deg: 15.0,
        }
    }

    #[test]
    fn flower_svg_moves_and_turns_around_the_anchor() {
        let svg = flower_svg(&sample_box(), &[1, 2, 3], 7);
        assert!(
            svg.contains(r#"transform="translate(420.0 260.0) rotate(15.0)""#),
            "{svg}"
        );
        // 기준점이 (0, 0)에 오도록 이미지를 옮긴다: x = -0.5×100, y = -0.3×200
        assert!(
            svg.contains(r#"x="-50.0" y="-60.0" width="100.0" height="200.0""#),
            "{svg}"
        );
    }

    #[test]
    fn flower_svg_clips_to_the_kept_top_with_its_own_id() {
        let svg = flower_svg(&sample_box(), &[1, 2, 3], 7);
        // 남길 높이 = 200 × 0.62 = 124
        assert!(
            svg.contains(
                r#"<clipPath id="clip7"><rect x="-50.0" y="-60.0" width="100.0" height="124.0"/>"#
            ),
            "{svg}"
        );
        assert!(svg.contains(r#"clip-path="url(#clip7)""#), "{svg}");
    }

    #[test]
    fn flower_svg_embeds_the_png_as_base64() {
        let png = vec![137, 80, 78, 71, 0, 255];
        let svg = flower_svg(&sample_box(), &png, 0);
        let marker = "data:image/png;base64,";
        let start = svg.find(marker).unwrap() + marker.len();
        let end = start + svg[start..].find('"').unwrap();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&svg[start..end])
            .unwrap();
        assert_eq!(decoded, png);
    }

    // ---- scene_svg ----

    // 꽃·색·번호마다 다른 가짜 PNG 바이트. SVG에서 base64 글자로 찾는다
    fn fake_png(tag: u8, variant: u8) -> AssetImage {
        AssetImage {
            png: vec![tag, variant, 0xAB, 0xCD],
            width: 100,
            height: 100,
            lean_deg: 0.0,
        }
    }

    fn encoded(image: &AssetImage) -> String {
        base64::engine::general_purpose::STANDARD.encode(&image.png)
    }

    fn library() -> AssetLibrary {
        AssetLibrary::from_images(vec![
            ("rose", "red", vec![fake_png(1, 1), fake_png(1, 2)]),
            ("gypsophila", "white", vec![fake_png(2, 1)]),
            ("eucalyptus", "green", vec![fake_png(3, 1)]),
        ])
    }

    fn at(flower: &str, color: &str, role: Role, x_mm: f64, y_mm: f64) -> PlacedFlower {
        PlacedFlower {
            flower: flower.into(),
            color: color.into(),
            role,
            x_mm,
            y_mm,
            diameter_mm: 60.0,
            rotation_deg: 10.0,
        }
    }

    // 잎 → 필러 → 장미 2송이 (장면 목록 순서 = 그리는 순서)
    fn sample_scene() -> Scene {
        use bouquet_core::input::Shape;
        use bouquet_core::layout::Region;
        Scene {
            shape: Shape::Round,
            region: Region::Ellipse { rx: 80.0, ry: 80.0 },
            wrapping: "kraft".into(),
            flowers: vec![
                at("eucalyptus", "green", Role::Greenery, -40.0, 0.0),
                at("gypsophila", "white", Role::Filler, 30.0, -30.0),
                at("rose", "red", Role::Main, -20.0, 10.0),
                at("rose", "red", Role::Main, 25.0, 20.0),
            ],
        }
    }

    #[test]
    fn draws_back_paper_then_flowers_in_scene_order_then_front_paper() {
        let svg = scene_svg(&sample_scene(), &library(), "#C8A27A").unwrap();
        let positions: Vec<usize> = [
            r#"fill="url(#back)""#.to_string(),
            encoded(&fake_png(3, 1)),
            encoded(&fake_png(2, 1)),
            encoded(&fake_png(1, 1)),
            encoded(&fake_png(1, 2)),
            r#"fill="url(#front)""#.to_string(),
        ]
        .iter()
        .map(|needle| {
            svg.find(needle.as_str())
                .unwrap_or_else(|| panic!("{needle} 없음"))
        })
        .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{positions:?}");
    }

    #[test]
    fn one_image_per_flower() {
        let svg = scene_svg(&sample_scene(), &library(), "#C8A27A").unwrap();
        assert_eq!(svg.matches("<image ").count(), 4);
    }

    #[test]
    fn same_kind_flowers_take_variants_in_turn() {
        // 빨간 장미 3송이 → 재료 1, 2, 1번
        let mut scene = sample_scene();
        scene.flowers.push(at("rose", "red", Role::Main, 0.0, 30.0));
        let svg = scene_svg(&scene, &library(), "#C8A27A").unwrap();
        assert_eq!(svg.matches(encoded(&fake_png(1, 1)).as_str()).count(), 2);
        assert_eq!(svg.matches(encoded(&fake_png(1, 2)).as_str()).count(), 1);
    }

    #[test]
    fn every_flower_gets_its_own_clip_id() {
        let svg = scene_svg(&sample_scene(), &library(), "#C8A27A").unwrap();
        for id in 0..4 {
            assert_eq!(
                svg.matches(&format!(r#"<clipPath id="clip{id}">"#)).count(),
                1,
                "{id}"
            );
        }
    }

    #[test]
    fn is_a_canvas_sized_svg_with_one_shadow_for_everything() {
        let svg = scene_svg(&sample_scene(), &library(), "#C8A27A").unwrap();
        assert!(svg.starts_with("<svg "), "{svg}");
        assert!(svg.contains(r#"width="800" height="1000" viewBox="0 0 800 1000""#));
        assert_eq!(svg.matches(r#"<filter id="shadow""#).count(), 1);
        // 꽃 4송이 + 앞 포장지 + 리본이 그림자를 쓴다
        assert_eq!(svg.matches(r#"filter="url(#shadow)""#).count(), 6);
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn missing_asset_is_an_error() {
        let mut scene = sample_scene();
        scene
            .flowers
            .push(at("tulip", "yellow", Role::Main, 0.0, 0.0));
        let err = scene_svg(&scene, &library(), "#C8A27A").unwrap_err();
        assert!(
            matches!(&err, RenderError::MissingAsset { flower, color } if flower == "tulip" && color == "yellow"),
            "{err:?}"
        );
    }

    #[test]
    fn bad_wrapping_color_is_an_error() {
        let err = scene_svg(&sample_scene(), &library(), "kraft").unwrap_err();
        assert!(matches!(err, RenderError::BadColor { .. }), "{err:?}");
    }

    #[test]
    fn same_scene_gives_the_same_svg() {
        let a = scene_svg(&sample_scene(), &library(), "#C8A27A").unwrap();
        let b = scene_svg(&sample_scene(), &library(), "#C8A27A").unwrap();
        assert_eq!(a, b);
    }

    // ---- 가장자리 꽃 (rim_turns, outward_deg) ----

    #[test]
    fn outward_turn_points_the_image_top_away_from_the_middle() {
        assert!(close(outward_deg(0.0, -1.0), 0.0)); // 위쪽 꽃: 그대로
        assert!(close(outward_deg(1.0, 0.0), 90.0)); // 오른쪽
        assert!(close(outward_deg(0.0, 1.0), 180.0)); // 아래쪽
        assert!(close(outward_deg(-1.0, 0.0), -90.0)); // 왼쪽
    }

    #[test]
    fn only_top_view_main_flowers_far_from_the_middle_turn() {
        let flowers = [
            at("rose", "red", Role::Main, 0.0, 0.0),
            at("rose", "red", Role::Main, 50.0, 0.0),
            at("rose", "red", Role::Main, -50.0, 0.0),
            at("rose", "red", Role::Main, 0.0, -50.0),
            at("rose", "red", Role::Main, 0.0, 50.0),
            // 바깥에 있어도 돌지 않는다: 필러, 소재, 옆모습, 꽃대
            at("gypsophila", "white", Role::Filler, 70.0, 0.0),
            at("eucalyptus", "green", Role::Greenery, -70.0, 0.0),
            at("tulip", "yellow", Role::Main, 0.0, -70.0),
            at("stock", "white", Role::Main, 0.0, 70.0),
        ];
        // 묶는 점은 모든 꽃보다 아래인 (0, 150). 옆 꽃은 atan(50/150) ≈ 18.43도만 기울고,
        // 아래 꽃(0, 50)도 묶는 점에서 보면 위쪽이라 뒤집히지 않는다(예전엔 180도)
        let turns = rim_turns(&flowers, (0.0, 150.0));
        assert_eq!(turns[0], None);
        let side = 18.434_948_822_922;
        assert!(close(turns[1].unwrap(), side) && close(turns[2].unwrap(), -side));
        assert!(close(turns[3].unwrap(), 0.0) && close(turns[4].unwrap(), 0.0));
        assert!(turns[5..].iter().all(Option::is_none), "{turns:?}");
    }

    #[test]
    fn the_rim_starts_past_55_percent_of_the_farthest_flower() {
        // 가운데가 (0, 0)이 되게 짝으로 놓는다. 가장 먼 꽃 100, 56%는 가장자리, 54%는 아니다
        let d = 54.0 / 2f64.sqrt();
        let flowers = [
            at("rose", "red", Role::Main, 100.0, 0.0),
            at("rose", "red", Role::Main, -100.0, 0.0),
            at("rose", "red", Role::Main, 0.0, 56.0),
            at("rose", "red", Role::Main, 0.0, -56.0),
            at("rose", "red", Role::Main, d, d),
            at("rose", "red", Role::Main, -d, -d),
        ];
        let rim: Vec<bool> = rim_turns(&flowers, (0.0, 150.0))
            .iter()
            .map(Option::is_some)
            .collect();
        assert_eq!(rim, vec![true, true, true, true, false, false]);
    }

    #[test]
    fn a_single_flower_never_turns() {
        assert_eq!(
            rim_turns(&[at("rose", "red", Role::Main, 0.0, 0.0)], (0.0, 150.0)),
            vec![None]
        );
    }

    #[test]
    fn rim_flowers_lean_away_from_the_tie_so_none_points_down() {
        // 가운데 1송이 + 반지름 50 원 위 8송이(45도씩). 묶는 점은 모든 꽃보다 아래인 (0, 150)
        let flowers: Vec<PlacedFlower> = std::iter::once(at("rose", "red", Role::Main, 0.0, 0.0))
            .chain((0..8).map(|i| {
                let a = f64::from(i) * 45f64.to_radians();
                at("rose", "red", Role::Main, 50.0 * a.cos(), 50.0 * a.sin())
            }))
            .collect();
        let turns = rim_turns(&flowers, (0.0, 150.0));
        for (p, turn) in flowers.iter().zip(&turns).skip(1) {
            let t = turn.expect("원 위의 꽃은 모두 가장자리");
            // 아래쪽 꽃도 머리가 포장지 쪽(아래)으로 뒤집히지 않는다
            assert!(t.abs() < 90.0, "{p:?} → {t}");
            // 왼쪽 꽃은 왼쪽(음수)으로, 오른쪽 꽃은 오른쪽(양수)으로 기운다
            if p.x_mm > EPS {
                assert!(t > 0.0, "{p:?} → {t}");
            } else if p.x_mm < -EPS {
                assert!(t < 0.0, "{p:?} → {t}");
            }
        }
    }

    // 장미 빨강: 정면 1번, 비스듬 3·4번, 봉오리 5번(with_bud일 때) (fake_png(1, 번호))
    fn library_with_views(with_bud: bool) -> AssetLibrary {
        let mut kinds = vec![
            ("rose", "red", View::Front, vec![fake_png(1, 1)]),
            (
                "rose",
                "red",
                View::Angled,
                vec![fake_png(1, 3), fake_png(1, 4)],
            ),
        ];
        if with_bud {
            kinds.push(("rose", "red", View::Bud, vec![fake_png(1, 5)]));
        }
        AssetLibrary::from_views(kinds)
    }

    // 가운데 장미 1송이 + 반지름 50 원 위의 장미 6송이(오른쪽 (50, 0)부터 60도씩)
    fn ring_scene() -> Scene {
        let mut scene = sample_scene();
        scene.flowers = std::iter::once(at("rose", "red", Role::Main, 0.0, 0.0))
            .chain((0..6).map(|i| {
                let a = f64::from(i) * 60f64.to_radians();
                at("rose", "red", Role::Main, 50.0 * a.cos(), 50.0 * a.sin())
            }))
            .collect();
        scene
    }

    #[test]
    fn rim_flowers_take_angled_angled_bud_in_turn_and_turn_outward() {
        let svg = scene_svg(&ring_scene(), &library_with_views(true), "#C8A27A").unwrap();
        // 가운데만 정면
        assert_eq!(svg.matches(encoded(&fake_png(1, 1)).as_str()).count(), 1);
        assert_eq!(svg.matches(encoded(&fake_png(1, 3)).as_str()).count(), 2);
        assert_eq!(svg.matches(encoded(&fake_png(1, 4)).as_str()).count(), 2);
        assert_eq!(svg.matches(encoded(&fake_png(1, 5)).as_str()).count(), 2);
        // 오른쪽 (50, 0)의 장미: 장면 회전 10 × 0.5 + 묶는 점에서 잰 바깥 각도 16.45.
        // 묶는 점 y = 꽃 아래 끝 73.3mm + 꽃송이 폭 160mm × TAIL_RATIO 0.6 = 169.3mm → atan(50/169.3)
        assert!(svg.contains("rotate(21.5)"), "{svg}");
        // 가운데 장미는 장면 회전만
        assert_eq!(svg.matches("rotate(5.0)").count(), 1);
    }

    #[test]
    fn without_bud_assets_the_rim_uses_angled_only() {
        // 수국·거베라처럼 봉오리 재료가 없는 꽃
        let svg = scene_svg(&ring_scene(), &library_with_views(false), "#C8A27A").unwrap();
        assert_eq!(svg.matches(encoded(&fake_png(1, 3)).as_str()).count(), 3);
        assert_eq!(svg.matches(encoded(&fake_png(1, 4)).as_str()).count(), 3);
    }

    #[test]
    fn flowers_without_angled_assets_stay_front_and_unturned() {
        // 정면 재료만 있으면 지금과 같다: 정면 1·2번을 번갈아, 모든 회전은 장면 회전 × 0.5
        let svg = scene_svg(&ring_scene(), &library(), "#C8A27A").unwrap();
        assert_eq!(svg.matches(encoded(&fake_png(1, 1)).as_str()).count(), 4);
        assert_eq!(svg.matches(encoded(&fake_png(1, 2)).as_str()).count(), 3);
        assert_eq!(svg.matches("rotate(5.0)").count(), 7);
    }
}

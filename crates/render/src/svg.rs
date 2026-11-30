//! 밑그림 SVG 만들기. 꽃 한 송이를 어떤 크기·위치로 그릴지 계산하고 SVG 조각으로 쓴다.

use bouquet_core::catalog::Role;
use bouquet_core::layout::PlacedFlower;

use crate::assets::AssetImage;
use crate::frame::Frame;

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
/// 긴 꽃대 재료. 지름은 꽃대 폭이라 폭을 맞추고, 꽃대는 자르지 않는다
const SPIKES: &[&str] = &["stock", "delphinium"];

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
        Role::Greenery => Look {
            fit: Fit::Height,
            size_k: 1.15,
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
    let size = p.diameter_mm * frame.scale * l.size_k;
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
        // 유칼립투스 길이 90mm × 2 × 1.15 = 207px 높이, 밑동(아래 가운데)이 기준점
        let b = place_flower(
            &placed("eucalyptus", Role::Greenery, 90.0, 0.0),
            &image(200, 400),
            &frame(),
        );
        assert!(close(b.height, 207.0) && close(b.width, 103.5), "{b:?}");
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
        for slug in SIDE_VIEW.iter().chain(SPIKES) {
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
}

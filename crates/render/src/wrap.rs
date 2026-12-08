//! 포장지. 앞 포장지 모양을 꽃 위치로 정하고(꽃을 뚫고 나오지 않게), 포장지·리본·줄기를 그린다.

use bouquet_core::catalog::Role;
use bouquet_core::layout::Scene;

use crate::assets::RenderError;
use crate::frame::{Frame, STEM_RATIO};
use crate::svg::look;

/// 앞 포장지 모양. 묶는 점(tie)에서 위로 벌어지는 원뿔이라 숫자 두 개로 정해진다
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paper {
    /// 앞 포장지 윗변의 y(px)
    pub front_top: f64,
    /// 묶는 점에서 위로 1px 올라갈 때마다 한쪽으로 벌어지는 폭(px)
    pub spread: f64,
}

// 시험 렌더(Phase 4-2)에서 눈으로 맞춘 값
/// 윗변 = 가장 아래 꽃 중심 + 지름 × 이 값 (꽃이 반 넘게 보여야 AI가 빠뜨리지 않는다)
const FRONT_BELOW_CENTER: f64 = 0.2;
/// 윗변은 꽃송이 부분 위에서 높이 × 이 값보다 위로 올라가지 않는다
const FRONT_HIGHEST: f64 = 0.6;
/// 윗변에서 앞 포장지 폭 ≥ 꽃송이 폭 × 이 값
const MIN_WIDTH: f64 = 0.92;
/// 가려지는 꽃은 그린 반지름 × 이 값까지 포장지 안에 든다 (가장자리가 살짝 겹쳐 보이게)
const COVER: f64 = 0.8;

/// 앞 포장지 모양. 윗변 아래로 내려온 꽃은 모두 덮도록 벌어짐을 정한다. 잎은 계산에서 뺀다
pub fn paper_shape(scene: &Scene, frame: &Frame) -> Paper {
    let (tie_x, tie_y) = frame.tie;
    // 잎을 뺀 꽃마다 (중심 px, 그린 반지름 px, 지름 px)
    let flowers: Vec<((f64, f64), f64, f64)> = scene
        .flowers
        .iter()
        .filter(|p| p.role != Role::Greenery)
        .map(|p| {
            let diameter = p.diameter_mm * frame.scale;
            let radius = diameter * look(&p.flower, p.role).size_k / 2.0;
            (frame.to_px(p.x_mm, p.y_mm), radius, diameter)
        })
        .collect();

    let heads = frame.heads;
    let lowest = flowers
        .iter()
        .map(|&((_, y), _, diameter)| y + diameter * FRONT_BELOW_CENTER)
        .fold(f64::NEG_INFINITY, f64::max);
    let front_top = lowest.max(heads.top + (heads.bottom - heads.top) * FRONT_HIGHEST);

    let min_spread = (heads.right - heads.left) * MIN_WIDTH / 2.0 / (tie_y - front_top);
    let spread = flowers
        .iter()
        .filter(|&&((_, y), radius, _)| y + radius > front_top)
        .map(|&((x, y), radius, _)| ((x - tie_x).abs() + radius * COVER) / (tie_y - y))
        .fold(min_spread, f64::max);
    Paper { front_top, spread }
}

/// 포장지 SVG 조각 두 개. 꽃을 사이에 두고 그린다
#[derive(Debug, Clone, PartialEq)]
pub struct WrapSvg {
    /// 꽃보다 먼저 그린다: 그러데이션 정의, 뒤 포장지, 줄기
    pub behind: String,
    /// 꽃 다음에 그린다: 앞 포장지, 접힌 선, 리본
    pub front: String,
}

/// 리본 = 묶는 점에서 꼬리(앞 포장지 윗변 ~ 묶는 점) 길이 × 이 값만큼 위
const RIBBON_UP: f64 = 0.25;
/// 줄기 개수 범위. 실제 송이 수가 아니라 "꽃다발 줄기" 느낌만 낸다
const MIN_STEMS: usize = 3;
const MAX_STEMS: usize = 9;

/// 포장지·줄기·리본을 그린다. 모양은 시험 렌더(Phase 4-2)의 것을 옮겼다.
/// `flower_count`는 잎을 뺀 송이 수(줄기 개수에 쓴다)
pub fn wrap_svg(
    paper: &Paper,
    frame: &Frame,
    hex: &str,
    flower_count: usize,
) -> Result<WrapSvg, RenderError> {
    // 포장지 색을 밝게·어둡게 한 색. 형식이 잘못되면 첫 번째에서 `?`로 에러를 돌려준다
    let color = |k: f64| {
        shade(hex, k).ok_or_else(|| RenderError::BadColor {
            hex: hex.to_string(),
        })
    };
    let (back_edge, back_middle) = (color(-0.18)?, color(-0.05)?);
    let (front_edge, front_middle) = (color(-0.06)?, color(0.08)?);
    let (outline, fold) = (color(-0.3)?, color(0.25)?);

    let heads = frame.heads;
    let (hw, hh) = (heads.right - heads.left, heads.bottom - heads.top);
    let (cx, ty) = frame.tie;
    let fy = paper.front_top;
    // 앞 포장지 윗변 양 끝
    let (fl, fr) = (cx - paper.spread * (ty - fy), cx + paper.spread * (ty - fy));

    // 뒤: 그러데이션, 뒤 포장지, 줄기
    let mut behind = format!(
        r#"<defs><linearGradient id="back" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{back_edge}"/><stop offset="0.5" stop-color="{back_middle}"/><stop offset="1" stop-color="{back_edge}"/></linearGradient><linearGradient id="front" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{front_edge}"/><stop offset="0.5" stop-color="{front_middle}"/><stop offset="1" stop-color="{front_edge}"/></linearGradient></defs>"#
    );
    // 뒤 포장지: 앞 포장지 모서리에서 조금 바깥으로 나와 꽃송이 뒤로 뾰족하게 올라간다
    let pad = 0.05 * hw;
    let (bl, br) = ((fl - pad).max(heads.left), (fr + pad).min(heads.right));
    let side = fy - 0.04 * hh;
    behind += &format!(
        r#"<path d="M{cx:.1} {ty:.1} L{bl:.1} {side:.1} L{:.1} {:.1} L{:.1} {:.1} L{cx:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1} L{br:.1} {side:.1} Z" fill="url(#back)" stroke="{outline}" stroke-width="1"/>"#,
        heads.left + 0.04 * hw,
        heads.top + 0.38 * hh,
        heads.left + 0.24 * hw,
        heads.top + 0.08 * hh,
        heads.top + 0.24 * hh,
        heads.right - 0.24 * hw,
        heads.top + 0.08 * hh,
        heads.right - 0.04 * hw,
        heads.top + 0.38 * hh,
    );
    // 줄기: 묶는 점 조금 위에서 아래로 부채꼴로 벌어진다
    let stems = flower_count.clamp(MIN_STEMS, MAX_STEMS);
    let stem_bottom = ty + hw * STEM_RATIO;
    let stem_width = (hw * 0.006).max(2.0);
    for i in 0..stems {
        let t = i as f64 / (stems - 1) as f64 - 0.5; // -0.5 ~ 0.5
        behind += &format!(
            r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{stem_bottom:.1}" stroke="#5E7E4A" stroke-width="{stem_width:.1}" stroke-linecap="round"/>"##,
            cx + t * hw * 0.02,
            ty - 10.0,
            cx + t * hw * 0.12,
        );
    }

    // 앞: 앞 포장지(윗변은 물결), 접힌 선, 리본
    let mut d = format!("M{cx:.1} {ty:.1} L{fl:.1} {fy:.1}");
    let waves = 4;
    for i in 0..waves {
        let x0 = fl + (fr - fl) * f64::from(i) / f64::from(waves);
        let x1 = fl + (fr - fl) * f64::from(i + 1) / f64::from(waves);
        d += &format!(
            " Q{:.1} {:.1} {x1:.1} {fy:.1}",
            (x0 + x1) / 2.0,
            fy + 0.05 * hh
        );
    }
    d += " Z";
    let mut front = format!(
        r#"<path d="{d}" fill="url(#front)" stroke="{outline}" stroke-width="1" filter="url(#shadow)"/>"#
    );
    for t in [-0.25, 0.0, 0.25] {
        front += &format!(
            r#"<line x1="{cx:.1}" y1="{ty:.1}" x2="{:.1}" y2="{:.1}" stroke="{fold}" stroke-width="1.2" stroke-opacity="0.6"/>"#,
            cx + (fr - fl) * t,
            fy + 0.04 * hh,
        );
    }
    // 리본: 양쪽 고리(타원) + 늘어진 끈(삼각형) + 매듭(원)
    let by = ty - (ty - fy) * RIBBON_UP;
    let r = hw * 0.07;
    front += &format!(
        r##"<g fill="#F6F1E8" stroke="#CDBFAA" stroke-width="1.5" filter="url(#shadow)"><path d="M{cx:.1} {by:.1} L{:.1} {:.1} L{:.1} {:.1} Z"/><path d="M{cx:.1} {by:.1} L{:.1} {:.1} L{:.1} {:.1} Z"/><ellipse cx="{:.1}" cy="{by:.1}" rx="{:.1}" ry="{:.1}"/><ellipse cx="{:.1}" cy="{by:.1}" rx="{:.1}" ry="{:.1}"/><circle cx="{cx:.1}" cy="{by:.1}" r="{:.1}"/></g>"##,
        cx - r * 0.5,
        by + r * 1.8,
        cx - r * 0.15,
        by + r * 1.6,
        cx + r * 0.5,
        by + r * 1.8,
        cx + r * 0.15,
        by + r * 1.6,
        cx - r * 0.75,
        r * 0.75,
        r * 0.38,
        cx + r * 0.75,
        r * 0.75,
        r * 0.38,
        r * 0.22,
    );
    Ok(WrapSvg { behind, front })
}

/// 색을 밝게(k > 0, 흰색 쪽) 또는 어둡게(k < 0, 검은색 쪽). "#RRGGBB" 형식이 아니면 None
fn shade(hex: &str, k: f64) -> Option<String> {
    // strip_prefix: 앞이 "#"이면 나머지를 Some으로, 아니면 None. `?`는 None이면 바로 None을 돌려준다
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let channel = |shift: u32| {
        let x = f64::from((value >> shift) & 0xFF);
        let y = if k >= 0.0 {
            x + (255.0 - x) * k
        } else {
            x * (1.0 + k)
        };
        // as u8: 0~255로 자른 뒤 정수로 바꾼다
        y.round().clamp(0.0, 255.0) as u8
    };
    Some(format!(
        "#{:02X}{:02X}{:02X}",
        channel(16),
        channel(8),
        channel(0)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Rect;
    use bouquet_core::input::Shape;
    use bouquet_core::layout::{PlacedFlower, Region};

    const EPS: f64 = 1e-6;

    // 배율 2px/mm, 원점 (400, 300). 꽃송이 부분 400×400px(위 100 ~ 아래 500), 묶는 점 (400, 740)
    fn frame() -> Frame {
        Frame {
            scale: 2.0,
            origin: (400.0, 300.0),
            heads: Rect {
                left: 200.0,
                top: 100.0,
                right: 600.0,
                bottom: 500.0,
            },
            tie: (400.0, 740.0),
        }
    }

    fn placed(flower: &str, role: Role, x_mm: f64, y_mm: f64, diameter_mm: f64) -> PlacedFlower {
        PlacedFlower {
            flower: flower.into(),
            color: "red".into(),
            role,
            x_mm,
            y_mm,
            diameter_mm,
            rotation_deg: 0.0,
        }
    }

    fn rose(x_mm: f64, y_mm: f64) -> PlacedFlower {
        placed("rose", Role::Main, x_mm, y_mm, 50.0)
    }

    fn scene(flowers: Vec<PlacedFlower>) -> Scene {
        Scene {
            shape: Shape::OneSide,
            region: Region::Ellipse {
                rx: 100.0,
                ry: 100.0,
            },
            wrapping: "kraft".into(),
            flowers,
        }
    }

    // 높이 y(px)에서 앞 포장지의 반쪽 폭
    fn half_width_at(paper: &Paper, frame: &Frame, y: f64) -> f64 {
        paper.spread * (frame.tie.1 - y)
    }

    #[test]
    fn front_paper_starts_just_below_the_lowest_flower_center() {
        // 가장 아래 장미 중심 y = 300 + 60×2 = 420px, + 지름 50mm×2×0.2 = 20 → 440
        let p = paper_shape(&scene(vec![rose(0.0, 0.0), rose(0.0, 60.0)]), &frame());
        assert!((p.front_top - 440.0).abs() < EPS, "{p:?}");
    }

    #[test]
    fn front_paper_never_rises_above_60_percent_of_the_heads() {
        // 꽃이 모두 위쪽에 있어도 윗변은 100 + 400×0.6 = 340보다 올라가지 않는다
        let p = paper_shape(&scene(vec![rose(0.0, -50.0)]), &frame());
        assert!((p.front_top - 340.0).abs() < EPS, "{p:?}");
    }

    #[test]
    fn paper_is_at_least_92_percent_as_wide_as_the_heads() {
        // 꽃이 가운데에만 있으면 기본 폭: 윗변에서 400×0.92 = 368px
        let f = frame();
        let p = paper_shape(&scene(vec![rose(0.0, 60.0)]), &f);
        assert!(
            (2.0 * half_width_at(&p, &f, p.front_top) - 368.0).abs() < EPS,
            "{p:?}"
        );
    }

    #[test]
    fn a_low_flower_at_the_edge_widens_the_paper_to_cover_it() {
        // 원사이드 아래 모서리 장미: 중심 (580, 420)px, 그린 반지름 50×2×1.4/2 = 70px
        // 그 높이에서 반쪽 폭 ≥ 180 + 70×0.8 = 236 → spread = 236 / (740 - 420) = 0.7375
        let f = frame();
        let p = paper_shape(&scene(vec![rose(0.0, 0.0), rose(90.0, 60.0)]), &f);
        assert!((p.spread - 0.7375).abs() < EPS, "{p:?}");
    }

    #[test]
    fn every_flower_reaching_below_the_front_top_is_covered() {
        // 여러 모양의 배치에서 윗변 아래로 내려온 꽃은 모두 포장지 안에 든다
        let f = frame();
        let layouts = vec![
            vec![rose(-90.0, 60.0), rose(90.0, 60.0), rose(0.0, -40.0)],
            vec![rose(-40.0, 30.0), rose(70.0, 80.0), rose(20.0, 50.0)],
            vec![
                placed("gypsophila", Role::Filler, 100.0, 70.0, 45.0),
                rose(0.0, 0.0),
            ],
        ];
        for flowers in layouts {
            let s = scene(flowers);
            let p = paper_shape(&s, &f);
            for fl in &s.flowers {
                let (px, py) = f.to_px(fl.x_mm, fl.y_mm);
                let r = fl.diameter_mm * f.scale * look(&fl.flower, fl.role).size_k / 2.0;
                if py + r > p.front_top {
                    let need = (px - f.tie.0).abs() + r * 0.8;
                    assert!(half_width_at(&p, &f, py) >= need - EPS, "{fl:?} {p:?}");
                }
            }
        }
    }

    #[test]
    fn flowers_above_the_front_paper_do_not_widen_it() {
        // 오른쪽 위 장미(140 + 70 = 210 < 440)는 포장지에 가려지지 않으니 폭을 넓히지 않는다
        let f = frame();
        let base = paper_shape(&scene(vec![rose(0.0, 60.0)]), &f);
        let with_high = paper_shape(&scene(vec![rose(0.0, 60.0), rose(100.0, -80.0)]), &f);
        assert_eq!(base, with_high);
    }

    #[test]
    fn greenery_neither_lowers_nor_widens_the_paper() {
        // 잎은 포장지 밖으로 나와도 괜찮다(송이 수에 안 들어가고, 뒤 배경 역할)
        let f = frame();
        let base = paper_shape(&scene(vec![rose(0.0, 60.0)]), &f);
        let with_leaf = paper_shape(
            &scene(vec![
                placed("eucalyptus", Role::Greenery, 180.0, 100.0, 90.0),
                rose(0.0, 60.0),
            ]),
            &f,
        );
        assert_eq!(base, with_leaf);
    }

    #[test]
    fn big_flowers_take_as_much_paper_as_their_real_size() {
        // 큰 꽃을 작게 그리는 건 svg.rs에서만 한다. 포장지는 실제 지름대로 덮어서 지금 크기를 지킨다
        let f = frame();
        let low_edge = |flower| placed(flower, Role::Main, 90.0, 60.0, 80.0);
        assert_eq!(
            paper_shape(&scene(vec![low_edge("rose")]), &f),
            paper_shape(&scene(vec![low_edge("hydrangea")]), &f)
        );
    }

    // 태그 `<tag ...>`마다 속성 `name`의 숫자 값
    fn attrs(svg: &str, tag: &str, name: &str) -> Vec<f64> {
        svg.split(&format!("<{tag} "))
            .skip(1)
            .filter_map(|rest| {
                // 첫 속성 앞에도 공백이 있게 붙인다 (`<circle cx=...`의 cx)
                let tag_text = format!(" {}", &rest[..rest.find('>').unwrap()]);
                let start = tag_text.find(&format!(" {name}=\""))? + name.len() + 3;
                let end = start + tag_text[start..].find('"').unwrap();
                Some(tag_text[start..end].parse().unwrap())
            })
            .collect()
    }

    // 윗변 440px, 벌어짐 0.7 → 앞 포장지 윗변 양 끝 x = 400 ∓ 0.7×300 = 190, 610
    fn paper() -> Paper {
        Paper {
            front_top: 440.0,
            spread: 0.7,
        }
    }

    #[test]
    fn shade_moves_each_channel_toward_white_or_black() {
        assert_eq!(shade("#C8A27A", 0.0).unwrap(), "#C8A27A");
        // 0x80 = 128 → 128 + (255 - 128)×0.5 = 191.5 → 192 = C0
        assert_eq!(shade("#808080", 0.5).unwrap(), "#C0C0C0");
        assert_eq!(shade("#808080", -0.5).unwrap(), "#404040");
        assert_eq!(shade("#123456", 1.0).unwrap(), "#FFFFFF");
        assert_eq!(shade("#123456", -1.0).unwrap(), "#000000");
    }

    #[test]
    fn shade_rejects_anything_but_six_hex_digits() {
        for bad in ["C8A27A", "#C8A27", "#C8A27AA", "#G8A27A", ""] {
            assert_eq!(shade(bad, 0.1), None, "{bad}");
        }
    }

    #[test]
    fn behind_has_back_paper_and_stems_front_has_paper_and_ribbon() {
        let w = wrap_svg(&paper(), &frame(), "#C8A27A", 5).unwrap();
        assert!(w.behind.contains(r#"fill="url(#back)""#), "{}", w.behind);
        assert_eq!(attrs(&w.behind, "line", "y2").len(), 5); // 줄기
        assert!(!w.behind.contains("<circle"));
        assert!(w.front.contains(r#"fill="url(#front)""#), "{}", w.front);
        assert!(w.front.contains("<circle"), "{}", w.front); // 리본 매듭
    }

    #[test]
    fn paper_colors_come_from_the_wrapping_hex() {
        // 그러데이션은 포장지 색을 조금 어둡게(가장자리) / 밝게(가운데) 한 것
        for hex in ["#C8A27A", "#F2C9D2"] {
            let w = wrap_svg(&paper(), &frame(), hex, 5).unwrap();
            let edge = format!(r#"stop-color="{}""#, shade(hex, -0.06).unwrap());
            let middle = format!(r#"stop-color="{}""#, shade(hex, 0.08).unwrap());
            assert!(
                w.behind.contains(&edge) && w.behind.contains(&middle),
                "{hex}"
            );
        }
    }

    #[test]
    fn a_bad_color_is_an_error() {
        let err = wrap_svg(&paper(), &frame(), "kraft", 5).unwrap_err();
        assert!(
            matches!(&err, RenderError::BadColor { hex } if hex == "kraft"),
            "{err:?}"
        );
    }

    #[test]
    fn front_paper_opens_from_the_tie_to_its_top_corners() {
        let w = wrap_svg(&paper(), &frame(), "#C8A27A", 5).unwrap();
        assert!(w.front.contains("M400.0 740.0 L190.0 440.0"), "{}", w.front);
        assert!(w.front.contains(" 610.0 440.0 Z"), "{}", w.front);
    }

    #[test]
    fn stems_hang_below_the_tie_and_are_three_to_nine() {
        // 줄기 끝 y = 묶는 점 740 + 꽃송이 폭 400 × 0.12 = 788
        for (flowers, stems) in [(1, 3), (5, 5), (20, 9)] {
            let w = wrap_svg(&paper(), &frame(), "#C8A27A", flowers).unwrap();
            let ends = attrs(&w.behind, "line", "y2");
            assert_eq!(ends.len(), stems, "{flowers}송이");
            assert!(ends.iter().all(|&y| (y - 788.0).abs() < 0.05), "{ends:?}");
        }
    }

    #[test]
    fn ribbon_sits_on_the_tail_a_quarter_up_from_the_tie() {
        // 리본 y = 740 - (740 - 440) × 0.25 = 665
        let w = wrap_svg(&paper(), &frame(), "#C8A27A", 5).unwrap();
        assert_eq!(attrs(&w.front, "circle", "cy"), vec![665.0]);
        assert_eq!(attrs(&w.front, "circle", "cx"), vec![400.0]);
    }
}

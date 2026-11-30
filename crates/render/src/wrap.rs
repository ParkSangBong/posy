//! 포장지. 앞 포장지 모양을 꽃 위치로 정하고(꽃을 뚫고 나오지 않게), 포장지·리본·줄기를 그린다.

use bouquet_core::catalog::Role;
use bouquet_core::layout::Scene;

use crate::frame::Frame;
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
}

//! 캔버스 배치: 장면의 mm 좌표를 밑그림 픽셀 좌표로 바꾼다.
//! 꽃송이 부분과 그 아래 포장지 꼬리(묶는 지점까지) + 줄기가 캔버스에 꽉 차도록 배율을 정한다.
//! 한 송이든 서른 송이든 프레임을 채워서 AI가 잘 알아보게 한다(크기 차이는 화면 글자로 알린다).

use bouquet_core::catalog::Role;
use bouquet_core::layout::Scene;

/// 밑그림 크기(px). 데스크톱 Qwen 사진화에서 약 1분으로 검증한 시안(800×1010)과 같은 크기
pub const CANVAS_WIDTH: u32 = 800;
pub const CANVAS_HEIGHT: u32 = 1000;
/// 캔버스 가장자리 여백(px)
pub const MARGIN_PX: f64 = 40.0;
/// 꽃송이 부분 아래 끝에서 묶는 지점까지의 길이 = 꽃송이 폭 × 이 값 (시안 t1에서 약 0.55)
pub const TAIL_RATIO: f64 = 0.6;
/// 묶는 지점 아래로 보이는 줄기 길이 = 꽃송이 폭 × 이 값
pub const STEM_RATIO: f64 = 0.12;

/// 픽셀 사각형
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// 장면 하나의 캔버스 배치
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// mm당 픽셀
    pub scale: f64,
    /// 장면 원점(0, 0)의 픽셀 위치
    pub origin: (f64, f64),
    /// 꽃·잎이 차지하는 부분(px)
    pub heads: Rect,
    /// 포장지를 묶는 지점(px). 꽃송이 부분 가운데 아래
    pub tie: (f64, f64),
}

impl Frame {
    /// 장면이 캔버스에 꽉 차도록 배치한다. 꽃송이 부분은 가운데 정렬
    pub fn fit(scene: &Scene) -> Frame {
        // 꽃송이 부분의 범위(mm). 꽃은 중심에서 반지름만큼, 잎은 밑동에서 길이 전체만큼
        // (회전해서 어느 쪽으로든 뻗을 수 있다)
        let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
        let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for f in &scene.flowers {
            let reach = match f.role {
                Role::Greenery => f.diameter_mm,
                Role::Main | Role::Filler => f.diameter_mm / 2.0,
            };
            min_x = min_x.min(f.x_mm - reach);
            max_x = max_x.max(f.x_mm + reach);
            min_y = min_y.min(f.y_mm - reach);
            max_y = max_y.max(f.y_mm + reach);
        }
        let (width_mm, height_mm) = (max_x - min_x, max_y - min_y);

        // 꽃송이 + 꼬리 + 줄기 전체가 여백 안에 들어가는 가장 큰 배율
        let total_height_mm = height_mm + width_mm * (TAIL_RATIO + STEM_RATIO);
        let canvas_w = f64::from(CANVAS_WIDTH);
        let canvas_h = f64::from(CANVAS_HEIGHT);
        let scale = ((canvas_w - 2.0 * MARGIN_PX) / width_mm)
            .min((canvas_h - 2.0 * MARGIN_PX) / total_height_mm);

        // 가로는 가운데, 세로는 전체 묶음을 가운데에 둔다
        let left = (canvas_w - width_mm * scale) / 2.0;
        let top = (canvas_h - total_height_mm * scale) / 2.0;
        let heads = Rect {
            left,
            top,
            right: left + width_mm * scale,
            bottom: top + height_mm * scale,
        };
        Frame {
            scale,
            origin: (left - min_x * scale, top - min_y * scale),
            heads,
            tie: (canvas_w / 2.0, heads.bottom + width_mm * scale * TAIL_RATIO),
        }
    }

    /// mm 좌표 → 픽셀 좌표
    pub fn to_px(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        (
            self.origin.0 + x_mm * self.scale,
            self.origin.1 + y_mm * self.scale,
        )
    }

    /// 픽셀 좌표 → mm 좌표 (to_px의 반대)
    pub fn to_mm(&self, x_px: f64, y_px: f64) -> (f64, f64) {
        (
            (x_px - self.origin.0) / self.scale,
            (y_px - self.origin.1) / self.scale,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::input::Shape;
    use bouquet_core::layout::{PlacedFlower, Region};

    const EPS: f64 = 1e-6;

    fn flower(role: Role, x_mm: f64, y_mm: f64, diameter_mm: f64) -> PlacedFlower {
        PlacedFlower {
            flower: "rose".into(),
            color: "red".into(),
            role,
            x_mm,
            y_mm,
            diameter_mm,
            rotation_deg: 0.0,
        }
    }

    fn scene(shape: Shape, flowers: Vec<PlacedFlower>) -> Scene {
        Scene {
            shape,
            region: Region::Ellipse {
                rx: 100.0,
                ry: 80.0,
            },
            wrapping: "kraft".into(),
            flowers,
        }
    }

    // 넓은 꽃다발, 키 큰 꽃다발(원사이드처럼), 한 송이
    fn scenes() -> Vec<Scene> {
        vec![
            scene(
                Shape::Round,
                vec![
                    flower(Role::Main, -120.0, 0.0, 70.0),
                    flower(Role::Main, 120.0, 10.0, 70.0),
                    flower(Role::Filler, 0.0, -60.0, 45.0),
                ],
            ),
            scene(
                Shape::OneSide,
                vec![
                    flower(Role::Main, 0.0, -150.0, 70.0),
                    flower(Role::Main, 0.0, 120.0, 70.0),
                ],
            ),
            scene(Shape::Single, vec![flower(Role::Main, 0.0, 0.0, 70.0)]),
        ]
    }

    #[test]
    fn heads_tail_and_stems_fit_inside_the_margins() {
        for s in scenes() {
            let f = Frame::fit(&s);
            let width = f.heads.right - f.heads.left;
            let stems_bottom = f.tie.1 + width * STEM_RATIO;
            assert!(f.heads.left >= MARGIN_PX - EPS, "{f:?}");
            assert!(
                f.heads.right <= f64::from(CANVAS_WIDTH) - MARGIN_PX + EPS,
                "{f:?}"
            );
            assert!(f.heads.top >= MARGIN_PX - EPS, "{f:?}");
            assert!(
                stems_bottom <= f64::from(CANVAS_HEIGHT) - MARGIN_PX + EPS,
                "{f:?}"
            );
        }
    }

    #[test]
    fn fills_the_canvas_in_at_least_one_direction() {
        // 꽉 맞추기: 가로나 세로 중 하나는 여백까지 닿는다
        for s in scenes() {
            let f = Frame::fit(&s);
            let width = f.heads.right - f.heads.left;
            let height = (f.tie.1 + width * STEM_RATIO) - f.heads.top;
            let full_w = (width - (f64::from(CANVAS_WIDTH) - 2.0 * MARGIN_PX)).abs() < EPS;
            let full_h = (height - (f64::from(CANVAS_HEIGHT) - 2.0 * MARGIN_PX)).abs() < EPS;
            assert!(full_w || full_h, "{f:?}");
        }
    }

    #[test]
    fn a_single_rose_is_enlarged_to_fill_the_frame_too() {
        let all = scenes();
        let (big, single) = (Frame::fit(&all[0]), Frame::fit(&all[2]));
        assert!(single.scale > big.scale, "{single:?} vs {big:?}");
    }

    #[test]
    fn heads_are_centered_and_the_tie_is_below_their_middle() {
        for s in scenes() {
            let f = Frame::fit(&s);
            let middle = (f.heads.left + f.heads.right) / 2.0;
            assert!(
                (middle - f64::from(CANVAS_WIDTH) / 2.0).abs() < EPS,
                "{f:?}"
            );
            assert!((f.tie.0 - middle).abs() < EPS, "{f:?}");
            let tail = f.tie.1 - f.heads.bottom;
            assert!(
                (tail - (f.heads.right - f.heads.left) * TAIL_RATIO).abs() < EPS,
                "{f:?}"
            );
        }
    }

    #[test]
    fn heads_cover_every_flower_by_its_radius() {
        let s = &scenes()[0];
        let f = Frame::fit(s);
        // 왼쪽 장미: 중심 -120mm, 반지름 35mm → 왼쪽 끝 -155mm
        assert!((f.heads.left - f.to_px(-155.0, 0.0).0).abs() < EPS, "{f:?}");
        // 안개꽃: 중심 y -60mm, 반지름 22.5mm → 위 끝 -82.5mm
        assert!((f.heads.top - f.to_px(0.0, -82.5).1).abs() < EPS, "{f:?}");
    }

    #[test]
    fn greenery_reaches_its_full_length_from_its_base() {
        // 잎은 밑동(x, y)에서 길이(diameter)만큼 어느 방향으로든 뻗을 수 있다(회전)
        let s = scene(
            Shape::Round,
            vec![
                flower(Role::Main, 0.0, 0.0, 70.0),
                flower(Role::Greenery, 50.0, 0.0, 90.0),
            ],
        );
        let f = Frame::fit(&s);
        assert!((f.heads.right - f.to_px(140.0, 0.0).0).abs() < EPS, "{f:?}");
        assert!((f.heads.top - f.to_px(0.0, -90.0).1).abs() < EPS, "{f:?}");
    }

    #[test]
    fn to_px_is_a_uniform_scale_from_the_origin() {
        let f = Frame::fit(&scenes()[0]);
        assert_eq!(f.to_px(0.0, 0.0), f.origin);
        let (x, y) = f.to_px(10.0, -20.0);
        assert!((x - (f.origin.0 + 10.0 * f.scale)).abs() < EPS);
        // y는 장면과 이미지 모두 아래로 갈수록 커진다
        assert!((y - (f.origin.1 - 20.0 * f.scale)).abs() < EPS);
    }

    #[test]
    fn to_mm_undoes_to_px() {
        // 픽셀 → mm는 to_px의 반대다. 묶는 점(px)을 장면 좌표(mm)로 바꿀 때 쓴다
        for s in scenes() {
            let f = Frame::fit(&s);
            assert_eq!(f.to_mm(f.origin.0, f.origin.1), (0.0, 0.0));
            let (px, py) = f.to_px(12.5, -40.0);
            let (x, y) = f.to_mm(px, py);
            assert!((x - 12.5).abs() < EPS && (y + 40.0).abs() < EPS, "{f:?}");
        }
    }
}

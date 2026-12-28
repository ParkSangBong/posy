//! 캔버스 배치: 장면의 mm 좌표를 밑그림 픽셀로 옮기는 배율·위치·기울기를 정한다.
//! 종이와 꽃이 모두 여백 안에 들어가는 가장 큰 배율을 쓴다. 한 송이든 쉰 송이든 화면을 채워서
//! AI가 잘 알아보게 한다(크기 차이는 화면 글자로 알린다).

use bouquet_core::catalog::Role;
use bouquet_core::gather::SPIKE_FLOWERS;
use bouquet_core::layout::Scene;

use crate::wrap::outline;

/// 밑그림 크기(px). 데스크톱 Qwen 사진화에서 약 1분으로 검증한 시안(800×1010)과 같은 크기
pub const CANVAS_WIDTH: u32 = 800;
pub const CANVAS_HEIGHT: u32 = 1000;
/// 캔버스 가장자리 여백(px)
pub const MARGIN_PX: f64 = 50.0;

/// 장면 하나의 캔버스 배치
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// mm당 픽셀
    pub scale: f64,
    /// 꽃 무리 가운데(장면의 원점)의 픽셀 위치
    pub origin: (f64, f64),
    /// 꽃다발 전체를 돌린 각도(도, 시계 방향)
    pub tilt_deg: f64,
}

impl Frame {
    /// 종이와 꽃이 캔버스 여백 안에 꽉 차도록 배치한다
    pub fn fit(scene: &Scene) -> Frame {
        let tilt_deg = scene.form.spec().tilt_deg;
        // 기울인 뒤에 차지하는 범위(mm)
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for (x, y, r) in edges(scene) {
            let (x, y) = turn((x, y), tilt_deg);
            lo = (lo.0.min(x - r), lo.1.min(y - r));
            hi = (hi.0.max(x + r), hi.1.max(y + r));
        }
        let (w, h) = (f64::from(CANVAS_WIDTH), f64::from(CANVAS_HEIGHT));
        let scale =
            ((w - 2.0 * MARGIN_PX) / (hi.0 - lo.0)).min((h - 2.0 * MARGIN_PX) / (hi.1 - lo.1));
        // 차지하는 범위의 가운데가 캔버스 가운데에 오게 한다
        let middle = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
        Frame {
            scale,
            origin: (w / 2.0 - middle.0 * scale, h / 2.0 - middle.1 * scale),
            tilt_deg,
        }
    }

    /// mm 좌표 → 픽셀 좌표
    pub fn to_px(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        let (x, y) = turn((x_mm, y_mm), self.tilt_deg);
        (
            self.origin.0 + x * self.scale,
            self.origin.1 + y * self.scale,
        )
    }
}

// 점을 원점 둘레로 시계 방향으로 돌린다 (y가 아래로 커지는 좌표)
fn turn((x, y): (f64, f64), deg: f64) -> (f64, f64) {
    let (sin, cos) = deg.to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

// 장면에서 가장자리를 정하는 원들: (x, y, 반지름) mm. 종이 모서리는 반지름 0이다
fn edges(scene: &Scene) -> Vec<(f64, f64, f64)> {
    let mut edges: Vec<(f64, f64, f64)> = outline(scene.form, &scene.paper())
        .into_iter()
        .map(|(x, y)| (x, y, 0.0))
        .collect();
    for f in &scene.flowers {
        edges.push(match f.role {
            // 잎은 밑동(x, y)에서 기운 쪽으로 길이만큼 뻗는다. 끝점만 보면 된다
            Role::Greenery => {
                let (sin, cos) = f.rotation_deg.to_radians().sin_cos();
                (
                    f.x_mm + f.diameter_mm * sin,
                    f.y_mm - f.diameter_mm * cos,
                    5.0,
                )
            }
            Role::Main | Role::Filler => (f.x_mm, f.y_mm, f.diameter_mm / 2.0),
        });
        // 꽃대는 지름(폭)의 네 배쯤 길게 그려진다. 위쪽 끝까지 화면에 들어오게 한다
        if SPIKE_FLOWERS.contains(&f.flower.as_str()) {
            let (sin, cos) = f.rotation_deg.to_radians().sin_cos();
            let reach = f.diameter_mm * 2.0;
            edges.push((
                f.x_mm + reach * sin,
                f.y_mm - reach * cos,
                f.diameter_mm / 2.0,
            ));
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::form::{Form, forms_of};
    use bouquet_core::input::Shape;
    use bouquet_core::layout::PlacedFlower;

    const EPS: f64 = 1e-6;
    const SHAPES: [Shape; 4] = [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single];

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

    // 변형 열두 가지마다 한 송이, 보통 꽃다발, 큰 꽃다발
    fn scenes() -> Vec<Scene> {
        let groups = [
            vec![flower(Role::Main, 0.0, 0.0, 70.0)],
            vec![
                flower(Role::Greenery, 0.0, -60.0, 90.0),
                flower(Role::Main, -90.0, 0.0, 70.0),
                flower(Role::Main, 90.0, 10.0, 70.0),
                flower(Role::Main, 0.0, -50.0, 70.0),
            ],
            vec![
                flower(Role::Main, -200.0, 0.0, 70.0),
                flower(Role::Main, 200.0, 0.0, 70.0),
                flower(Role::Main, 0.0, 150.0, 70.0),
            ],
        ];
        SHAPES
            .iter()
            .flat_map(|&shape| forms_of(shape).iter().map(move |&form| (shape, form)))
            .flat_map(|(shape, form)| {
                groups.clone().into_iter().map(move |flowers| Scene {
                    shape,
                    form,
                    wrapping: "kraft".into(),
                    flowers,
                })
            })
            .collect()
    }

    // 장면이 그려지는 픽셀 범위 (왼쪽, 위, 오른쪽, 아래)
    fn drawn(scene: &Scene, frame: &Frame) -> (f64, f64, f64, f64) {
        edges(scene).into_iter().fold(
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
            |(l, t, r, b), (x, y, radius)| {
                let (px, py) = frame.to_px(x, y);
                let pr = radius * frame.scale;
                (
                    l.min(px - pr),
                    t.min(py - pr),
                    r.max(px + pr),
                    b.max(py + pr),
                )
            },
        )
    }

    #[test]
    fn everything_fits_inside_the_margins() {
        for scene in scenes() {
            let frame = Frame::fit(&scene);
            let (left, top, right, bottom) = drawn(&scene, &frame);
            let form = scene.form;
            assert!(
                left >= MARGIN_PX - EPS && top >= MARGIN_PX - EPS,
                "{form:?}"
            );
            assert!(
                right <= f64::from(CANVAS_WIDTH) - MARGIN_PX + EPS,
                "{form:?}"
            );
            assert!(
                bottom <= f64::from(CANVAS_HEIGHT) - MARGIN_PX + EPS,
                "{form:?}"
            );
        }
    }

    #[test]
    fn fills_the_canvas_in_at_least_one_direction_and_is_centred() {
        for scene in scenes() {
            let (left, top, right, bottom) = drawn(&scene, &Frame::fit(&scene));
            let (w, h) = (f64::from(CANVAS_WIDTH), f64::from(CANVAS_HEIGHT));
            let full_w = (right - left - (w - 2.0 * MARGIN_PX)).abs() < EPS;
            let full_h = (bottom - top - (h - 2.0 * MARGIN_PX)).abs() < EPS;
            assert!(full_w || full_h, "{:?}", scene.form);
            assert!((left + right - w).abs() < EPS, "{:?}", scene.form);
            assert!((top + bottom - h).abs() < EPS, "{:?}", scene.form);
        }
    }

    #[test]
    fn a_tall_spike_stays_on_the_canvas() {
        // 델피니움은 지름(꽃대 폭)의 네 배쯤 길게 그려진다. 지름만 보고 맞추면 위가 잘렸다
        let mut spike = flower(Role::Main, 0.0, -80.0, 40.0);
        spike.flower = "delphinium".into();
        for lean in [-30.0, 0.0, 30.0] {
            spike.rotation_deg = lean;
            let scene = Scene {
                shape: Shape::OneSide,
                form: Form::Diagonal,
                wrapping: "sky".into(),
                flowers: vec![spike.clone(), flower(Role::Main, 0.0, 0.0, 70.0)],
            };
            let frame = Frame::fit(&scene);
            let (sin, cos) = lean.to_radians().sin_cos();
            let (x, y) = frame.to_px(80.0 * sin, -80.0 - 80.0 * cos);
            assert!(
                (0.0..=800.0).contains(&x) && y >= 0.0,
                "{lean}: {x:.0}, {y:.0}"
            );
        }
    }

    #[test]
    fn a_tilted_form_turns_the_whole_bouquet() {
        // 비스듬한 다발: 꽃은 오른쪽 위, 묶는 점은 왼쪽 아래
        let scene = Scene {
            shape: Shape::OneSide,
            form: Form::Diagonal,
            wrapping: "kraft".into(),
            flowers: vec![flower(Role::Main, 0.0, 0.0, 70.0)],
        };
        let frame = Frame::fit(&scene);
        assert_eq!(frame.tilt_deg, Form::Diagonal.spec().tilt_deg);
        let (flower, tie) = (frame.to_px(0.0, 0.0), frame.to_px(0.0, scene.paper().tie));
        assert!(
            tie.0 < flower.0 - 50.0 && tie.1 > flower.1,
            "{flower:?} {tie:?}"
        );
    }

    #[test]
    fn a_single_flower_is_drawn_larger_than_one_of_many() {
        let all = scenes();
        // 같은 변형(첫 번째)의 한 송이와 큰 꽃다발
        let (single, many) = (Frame::fit(&all[0]), Frame::fit(&all[2]));
        assert!(single.scale > many.scale * 1.2, "{single:?} {many:?}");
    }
}

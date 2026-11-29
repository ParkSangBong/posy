//! 꽃다발 레이아웃: 꽃 한 송이마다 위치·크기·회전·앞뒤 순서를 계산한다.
//! 단위는 실제 크기(mm)다. 픽셀 변환은 render가 한다.
//! `validate`를 통과한 입력만 받는다고 가정한다.

use std::f64::consts::PI;

use crate::catalog::{Catalog, Role};
use crate::input::{BouquetInput, Shape};
use crate::rng::Rng;

/// 꽃송이 면적 합을 영역 면적으로 바꿀 때 나누는 값. 꽃이 원이라 빈틈이 생기므로 1보다 작다.
/// 값이 작을수록 꽃다발이 크고 성기게, 클수록 작고 빽빽하게 보인다. 디버그 SVG를 보며 다듬는다
pub const PACKING_DENSITY: f64 = 0.75;

// 아래 비율은 t1/t2/t3 시안(AI가 송이 수를 지킨 밑그림)의 영역 크기에서 가져왔다
/// 라운드 타원의 가로:세로 (시안 112:86). 앞에서 보면 돔이 옆으로 넓다
pub const ROUND_ASPECT: f64 = 1.3;
/// 내추럴 타원의 가로:세로 (시안 140:98)
pub const NATURAL_ASPECT: f64 = 1.43;
/// 내추럴은 같은 꽃이라도 라운드보다 성기게 놓는다 (시안 면적 비 약 1.4)
pub const NATURAL_LOOSENESS: f64 = 1.4;

/// 꽃송이(주인공 꽃 + 필러) 면적 합으로 꽃다발 윗면의 반지름(mm)을 정한다.
/// 같은 면적의 원으로 계산하고, 모양(타원·삼각형)은 이 반지름을 바탕으로 만든다.
/// 잎은 테두리에 따로 놓으므로 넣지 않는다.
pub fn bouquet_radius(input: &BouquetInput, catalog: &Catalog) -> f64 {
    let head_area: f64 = input
        .items
        .iter()
        .map(|item| {
            let flower = catalog
                .flowers
                .iter()
                .find(|f| f.slug == item.flower)
                .expect("validate를 통과한 입력의 꽃은 카탈로그에 있다");
            if flower.role == Role::Greenery {
                return 0.0;
            }
            let r = f64::from(flower.head_size_mm) / 2.0;
            f64::from(item.stems) * PI * r * r
        })
        .sum();
    // 면적 = π·R² 이므로 R = √(면적 / π)
    (head_area / PACKING_DENSITY / PI).sqrt()
}

/// 완성된 장면. render가 이대로 밑그림을 그린다
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub shape: Shape,
    pub region: Region,
    pub wrapping: String,
    /// 목록 순서 = 그리는 순서(뒤 → 앞). 뒤에 있는 꽃이 앞의 꽃을 가린다
    pub flowers: Vec<PlacedFlower>,
}

/// 장면에 놓인 꽃 한 송이(또는 잎 한 줄기)
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedFlower {
    pub flower: String,
    pub color: String,
    pub role: Role,
    pub x_mm: f64,
    pub y_mm: f64,
    pub diameter_mm: f64,
    pub rotation_deg: f64,
}

/// 아직 자리를 정하지 않은 한 송이
#[derive(Debug, Clone, PartialEq)]
pub struct Stem {
    pub flower: String,
    pub color: String,
    pub role: Role,
    pub head_size_mm: f64,
}

/// "장미 빨강 4송이"처럼 묶인 입력을 한 송이씩 펼친다. 입력 순서를 지킨다.
/// 장면의 꽃 수가 입력 송이 수와 같다는 보장은 여기서 시작된다.
pub fn expand_stems(input: &BouquetInput, catalog: &Catalog) -> Vec<Stem> {
    // flat_map: 항목 하나를 여러 개로 펼친 뒤 하나의 목록으로 이어 붙인다 (JS의 flatMap)
    input
        .items
        .iter()
        .flat_map(|item| {
            let flower = catalog
                .flowers
                .iter()
                .find(|f| f.slug == item.flower)
                .expect("validate를 통과한 입력의 꽃은 카탈로그에 있다");
            let stem = Stem {
                flower: item.flower.clone(),
                color: item.color.clone(),
                role: flower.role,
                head_size_mm: f64::from(flower.head_size_mm),
            };
            // repeat_n: 같은 값을 n번 내놓는다 (값을 복제해서)
            std::iter::repeat_n(stem, usize::from(item.stems))
        })
        .collect()
}

/// 꽃송이를 놓을 수 있는 영역. 좌표는 mm, 원점은 꽃다발 윗면의 중심, y는 아래로 갈수록 커진다
/// (이미지 좌표와 같은 방향이라 render가 그대로 옮길 수 있다).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Region {
    /// 라운드·내추럴: 가로 반지름 rx, 세로 반지름 ry인 타원
    Ellipse { rx: f64, ry: f64 },
    /// 원사이드: 꼭짓점 세 개로 정한 삼각형
    Triangle {
        a: (f64, f64),
        b: (f64, f64),
        c: (f64, f64),
    },
}

impl Region {
    /// 꽃다발 모양과 반지름(`bouquet_radius`)으로 영역을 만든다.
    /// 영역 넓이는 반지름 R인 원과 같다(내추럴만 NATURAL_LOOSENESS배). 모양만 바뀌고 꽃이 들어갈 자리는 같다.
    pub fn for_shape(shape: Shape, radius: f64) -> Region {
        match shape {
            Shape::Round => ellipse(radius * radius, ROUND_ASPECT),
            Shape::Natural => ellipse(radius * radius * NATURAL_LOOSENESS, NATURAL_ASPECT),
            Shape::Single => Region::Ellipse {
                rx: radius,
                ry: radius,
            },
            Shape::OneSide => {
                // 폭 = 높이 = h인 삼각형의 넓이 h²/2 = πR² → h = R·√(2π)
                let h = radius * (2.0 * PI).sqrt();
                // 무게중심은 꼭짓점에서 높이의 2/3 아래. 그 점을 원점에 둔다
                Region::Triangle {
                    a: (0.0, -h * 2.0 / 3.0),
                    b: (-h / 2.0, h / 3.0),
                    c: (h / 2.0, h / 3.0),
                }
            }
        }
    }

    /// 영역 안의 점 하나를 고르게(어느 자리든 같은 확률로) 뽑는다
    pub fn sample(&self, rng: &mut Rng) -> (f64, f64) {
        // 거절 샘플링: 영역을 감싸는 사각형에서 고르게 뽑고, 영역 밖이면 다시 뽑는다.
        // 타원은 약 79%, 삼각형은 50%가 한 번에 들어와서 몇 번 안에 끝난다
        let (min_x, min_y, max_x, max_y) = self.bounding_box();
        loop {
            let x = rng.range(min_x, max_x);
            let y = rng.range(min_y, max_y);
            if self.contains(x, y) {
                return (x, y);
            }
        }
    }

    // 영역을 감싸는 가장 작은 사각형 (왼쪽, 위, 오른쪽, 아래)
    fn bounding_box(&self) -> (f64, f64, f64, f64) {
        match *self {
            Region::Ellipse { rx, ry } => (-rx, -ry, rx, ry),
            Region::Triangle { a, b, c } => (
                a.0.min(b.0).min(c.0),
                a.1.min(b.1).min(c.1),
                a.0.max(b.0).max(c.0),
                a.1.max(b.1).max(c.1),
            ),
        }
    }

    /// 점 (x, y)가 영역 안(경계 포함)에 있는가
    pub fn contains(&self, x: f64, y: f64) -> bool {
        // match: enum의 경우마다 안의 데이터를 꺼내 다른 계산을 한다
        match *self {
            // 타원 방정식 (x/rx)² + (y/ry)² ≤ 1
            Region::Ellipse { rx, ry } => (x / rx).powi(2) + (y / ry).powi(2) <= 1.0,
            // 점이 세 변 모두의 같은 쪽에 있으면 안이다. 변마다 외적의 부호를 보고,
            // 꼭짓점 순서(시계/반시계)와 상관없도록 "부호가 섞였는가"만 확인한다
            Region::Triangle { a, b, c } => {
                let d1 = side((x, y), a, b);
                let d2 = side((x, y), b, c);
                let d3 = side((x, y), c, a);
                let has_negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
                let has_positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
                !(has_negative && has_positive)
            }
        }
    }
}

// 넓이 π·r2, 가로:세로 = aspect인 타원. rx·ry = r2이고 rx = aspect·ry
fn ellipse(r2: f64, aspect: f64) -> Region {
    let ry = (r2 / aspect).sqrt();
    Region::Ellipse {
        rx: ry * aspect,
        ry,
    }
}

// 점 p가 선분 a→b의 어느 쪽에 있는지 (양수/음수/0 = 선 위)
fn side(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::FlowerSpec;
    use crate::input::{ItemInput, Shape, Size};

    fn flower(slug: &str, role: Role, head_size_mm: u16) -> FlowerSpec {
        FlowerSpec {
            slug: slug.into(),
            role,
            head_size_mm,
            available_months: (1..=12).collect(),
            colors: vec![],
            caution_in: vec![],
        }
    }

    fn catalog() -> Catalog {
        Catalog {
            flowers: vec![
                flower("rose", Role::Main, 70),
                flower("gypsophila", Role::Filler, 8),
                flower("eucalyptus", Role::Greenery, 40),
            ],
            wrappings: vec![],
            sizes: vec![],
        }
    }

    fn input(items: &[(&str, u16)]) -> BouquetInput {
        BouquetInput {
            shape: Shape::Round,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items: items
                .iter()
                .map(|&(flower, stems)| ItemInput {
                    flower: flower.into(),
                    color: "red".into(),
                    stems,
                })
                .collect(),
        }
    }

    // 실수 계산은 마지막 자리에서 오차가 날 수 있어서 아주 작은 차이는 같다고 본다.
    // 넓이(수만 mm²)처럼 큰 값도 있어서 값 크기에 비례한 오차(10억분의 1)를 허용한다
    fn assert_close(actual: f64, expected: f64) {
        let tolerance = 1e-9 * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= tolerance,
            "{actual} != {expected}"
        );
    }

    #[test]
    fn single_rose_radius_comes_from_its_head_area() {
        // 지름 70mm 장미 1송이: 면적 π·35² / 0.75 인 원의 반지름
        let expected = (PI * 35.0 * 35.0 / PACKING_DENSITY / PI).sqrt();
        assert_close(bouquet_radius(&input(&[("rose", 1)]), &catalog()), expected);
    }

    #[test]
    fn ten_roses_make_a_bouquet_about_25cm_wide() {
        // 실제 감각과 맞는지 확인: 장미 10송이 라운드 꽃다발 윗면은 지름 20~30cm 정도
        let r = bouquet_radius(&input(&[("rose", 10)]), &catalog());
        assert!((100.0..150.0).contains(&r), "반지름 {r}mm");
    }

    #[test]
    fn four_times_the_stems_doubles_the_radius() {
        // 면적이 4배면 반지름은 2배
        let one = bouquet_radius(&input(&[("rose", 3)]), &catalog());
        let four = bouquet_radius(&input(&[("rose", 12)]), &catalog());
        assert_close(four, one * 2.0);
    }

    #[test]
    fn small_fillers_add_little() {
        // 안개꽃(8mm) 6송이는 장미(70mm) 한 송이 면적의 10%도 안 된다
        let roses = bouquet_radius(&input(&[("rose", 10)]), &catalog());
        let with_filler = bouquet_radius(&input(&[("rose", 10), ("gypsophila", 6)]), &catalog());
        assert!(with_filler > roses);
        assert!(with_filler < roses * 1.01, "{roses} → {with_filler}");
    }

    #[test]
    fn greenery_does_not_change_the_radius() {
        let roses = bouquet_radius(&input(&[("rose", 10)]), &catalog());
        let with_leaves = bouquet_radius(&input(&[("rose", 10), ("eucalyptus", 5)]), &catalog());
        assert_close(with_leaves, roses);
    }

    // ---- Region::contains ----

    #[test]
    fn ellipse_contains_points_inside_and_on_the_edge() {
        let e = Region::Ellipse {
            rx: 100.0,
            ry: 50.0,
        };
        let cases = [
            ((0.0, 0.0), true),
            ((100.0, 0.0), true), // 경계
            ((99.0, 0.0), true),
            ((101.0, 0.0), false),
            ((0.0, -49.0), true),
            ((0.0, 51.0), false),
            ((60.0, 30.0), true),  // 0.36 + 0.36 = 0.72
            ((70.0, 40.0), false), // 0.49 + 0.64 = 1.13
        ];
        for ((x, y), inside) in cases {
            assert_eq!(e.contains(x, y), inside, "({x}, {y})");
        }
    }

    // 꼭짓점이 위에 있는 삼각형 (원사이드 모양)
    fn upright() -> Region {
        Region::Triangle {
            a: (0.0, -100.0),
            b: (-100.0, 100.0),
            c: (100.0, 100.0),
        }
    }

    #[test]
    fn triangle_contains_points_inside_and_on_the_edge() {
        let cases = [
            ((0.0, 33.0), true),   // 무게중심 근처
            ((0.0, -100.0), true), // 꼭짓점
            ((0.0, -99.0), true),
            ((0.0, -101.0), false),
            ((-99.0, 99.0), true),
            ((0.0, 101.0), false),
            // y = -10에서 왼쪽 변은 x = -45
            ((-40.0, -10.0), true),
            ((-60.0, -10.0), false),
        ];
        for ((x, y), inside) in cases {
            assert_eq!(upright().contains(x, y), inside, "({x}, {y})");
        }
    }

    #[test]
    fn triangle_result_does_not_depend_on_vertex_order() {
        // 꼭짓점을 시계 방향으로 줘도 반시계 방향과 같은 결과
        let reversed = Region::Triangle {
            a: (0.0, -100.0),
            b: (100.0, 100.0),
            c: (-100.0, 100.0),
        };
        for (x, y) in [(0.0, 33.0), (-60.0, -10.0), (-40.0, -10.0), (0.0, 101.0)] {
            assert_eq!(
                reversed.contains(x, y),
                upright().contains(x, y),
                "({x}, {y})"
            );
        }
    }

    // ---- Region::for_shape ----

    fn area(region: Region) -> f64 {
        match region {
            Region::Ellipse { rx, ry } => PI * rx * ry,
            // 신발끈 공식: 꼭짓점 좌표로 삼각형 넓이
            Region::Triangle { a, b, c } => {
                ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)).abs() / 2.0
            }
        }
    }

    const R: f64 = 120.0;

    #[test]
    fn round_is_a_wide_ellipse_with_the_circle_area() {
        let region = Region::for_shape(Shape::Round, R);
        let Region::Ellipse { rx, ry } = region else {
            panic!("타원이어야 한다: {region:?}");
        };
        assert_close(rx / ry, ROUND_ASPECT);
        assert_close(area(region), PI * R * R);
    }

    #[test]
    fn natural_is_a_wider_and_looser_ellipse() {
        let region = Region::for_shape(Shape::Natural, R);
        let Region::Ellipse { rx, ry } = region else {
            panic!("타원이어야 한다: {region:?}");
        };
        assert_close(rx / ry, NATURAL_ASPECT);
        assert_close(area(region), PI * R * R * NATURAL_LOOSENESS);
    }

    #[test]
    fn one_side_is_an_upright_triangle_centred_on_the_origin() {
        let region = Region::for_shape(Shape::OneSide, R);
        let Region::Triangle { a, b, c } = region else {
            panic!("삼각형이어야 한다: {region:?}");
        };
        assert_close(area(region), PI * R * R);
        // 꼭짓점 a가 맨 위(가장 작은 y), b·c는 같은 높이의 밑변
        assert!(a.1 < b.1 && a.1 < c.1);
        assert_close(b.1, c.1);
        // 폭과 높이가 같다 (시안 220:222)
        assert_close((c.0 - b.0).abs(), b.1 - a.1);
        // 무게중심이 원점
        assert_close((a.0 + b.0 + c.0) / 3.0, 0.0);
        assert_close((a.1 + b.1 + c.1) / 3.0, 0.0);
    }

    #[test]
    fn single_is_a_circle() {
        assert_eq!(
            Region::for_shape(Shape::Single, R),
            Region::Ellipse { rx: R, ry: R }
        );
    }

    #[test]
    fn regions_grow_in_proportion_to_the_radius() {
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single] {
            let small = area(Region::for_shape(shape, R));
            let big = area(Region::for_shape(shape, R * 2.0));
            assert_close(big, small * 4.0);
        }
    }

    // ---- Region::sample ----

    const SHAPES: [Shape; 4] = [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single];

    #[test]
    fn samples_stay_inside_every_shape() {
        let mut rng = Rng::new(1);
        for shape in SHAPES {
            let region = Region::for_shape(shape, R);
            for _ in 0..1_000 {
                let (x, y) = region.sample(&mut rng);
                assert!(region.contains(x, y), "{shape:?}: ({x}, {y})");
            }
        }
    }

    #[test]
    fn same_seed_gives_same_points() {
        let region = Region::for_shape(Shape::Round, R);
        let mut a = Rng::new(9);
        let mut b = Rng::new(9);
        for _ in 0..100 {
            assert_eq!(region.sample(&mut a), region.sample(&mut b));
        }
    }

    #[test]
    fn samples_average_out_at_the_centre() {
        // 고르게 뽑으면 평균이 영역의 무게중심(원점)에 가까워야 한다.
        // 한쪽으로 쏠린 뽑기(예: 삼각형의 밑변 쪽만)를 잡아낸다
        let mut rng = Rng::new(5);
        for shape in SHAPES {
            let region = Region::for_shape(shape, R);
            let n = 20_000;
            let (mut sx, mut sy) = (0.0, 0.0);
            for _ in 0..n {
                let (x, y) = region.sample(&mut rng);
                sx += x;
                sy += y;
            }
            let (mx, my) = (sx / n as f64, sy / n as f64);
            // 반지름의 2% 이내
            assert!(
                mx.abs() < R * 0.02 && my.abs() < R * 0.02,
                "{shape:?}: ({mx}, {my})"
            );
        }
    }

    #[test]
    fn samples_reach_all_four_corners_of_the_region() {
        // 네 방향(왼쪽 위·오른쪽 위·왼쪽 아래·오른쪽 아래)에 모두 점이 떨어져야 한다
        let mut rng = Rng::new(8);
        for shape in SHAPES {
            let region = Region::for_shape(shape, R);
            let mut seen = [false; 4];
            for _ in 0..1_000 {
                let (x, y) = region.sample(&mut rng);
                let quadrant = usize::from(x > 0.0) + 2 * usize::from(y > 0.0);
                seen[quadrant] = true;
            }
            assert_eq!(seen, [true; 4], "{shape:?}");
        }
    }

    // ---- expand_stems ----

    fn stem(flower: &str, role: Role, head_size_mm: f64) -> Stem {
        Stem {
            flower: flower.into(),
            color: "red".into(),
            role,
            head_size_mm,
        }
    }

    #[test]
    fn expands_each_item_into_one_stem_per_count_in_input_order() {
        let stems = expand_stems(
            &input(&[("rose", 2), ("gypsophila", 1), ("eucalyptus", 2)]),
            &catalog(),
        );
        assert_eq!(
            stems,
            vec![
                stem("rose", Role::Main, 70.0),
                stem("rose", Role::Main, 70.0),
                stem("gypsophila", Role::Filler, 8.0),
                stem("eucalyptus", Role::Greenery, 40.0),
                stem("eucalyptus", Role::Greenery, 40.0),
            ]
        );
    }

    #[test]
    fn keeps_every_stem_of_a_large_bouquet() {
        // t1 시안과 같은 구성: 장미 10 + 안개꽃 6 + 잎 5 = 21줄기
        let stems = expand_stems(
            &input(&[("rose", 10), ("gypsophila", 6), ("eucalyptus", 5)]),
            &catalog(),
        );
        assert_eq!(stems.len(), 21);
        let roses = stems.iter().filter(|s| s.flower == "rose").count();
        assert_eq!(roses, 10);
    }

    #[test]
    fn empty_input_gives_no_stems() {
        assert_eq!(expand_stems(&input(&[]), &catalog()), vec![]);
    }
}

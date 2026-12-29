//! 꽃다발 레이아웃: 꽃 한 송이마다 위치·크기·기울기·앞뒤 순서를 계산한다.
//! 단위는 실제 크기(mm)다. 픽셀 변환은 render가 한다.
//! `validate`를 통과한 입력만 받는다고 가정한다.

use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, Role};
use crate::form::{Form, Paper, pick_form};
use crate::gather::{fan_greenery, gather, half_extent, scatter_fillers};
use crate::input::{BouquetInput, Shape};
use crate::rng::Rng;

/// 완성된 장면. render가 이대로 밑그림을 그린다.
/// 미리보기와 함께 DB에 JSON으로 저장해 두고, 사진 작업을 내줄 때 다시 읽어 꽃 자리를 뽑는다
// Deserialize: 저장해 둔 JSON을 다시 이 구조체로 읽는다(Serialize의 반대 방향)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub shape: Shape,
    /// 모양의 변형. seed가 고른다
    pub form: Form,
    pub wrapping: String,
    /// 목록 순서 = 그리는 순서(뒤 → 앞). 뒤에 있는 꽃이 앞의 꽃을 가린다
    pub flowers: Vec<PlacedFlower>,
}

/// 장면에 놓인 꽃 한 송이(또는 잎 한 줄기).
/// 꽃 무리의 가운데가 원점이고, y는 이미지처럼 아래로 갈수록 커진다
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedFlower {
    pub flower: String,
    pub color: String,
    pub role: Role,
    pub x_mm: f64,
    pub y_mm: f64,
    pub diameter_mm: f64,
    /// 기울기. 똑바로 서면 0도, 오른쪽으로 기울면 +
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

impl Scene {
    /// 꽃 무리를 이루는 꽃. 주인공 꽃이고, 주인공 꽃이 없으면(안개꽃 다발) 잔꽃이다
    pub fn heads(&self) -> Vec<&PlacedFlower> {
        let of_role = |role| -> Vec<&PlacedFlower> {
            self.flowers.iter().filter(|f| f.role == role).collect()
        };
        let mains = of_role(Role::Main);
        if mains.is_empty() {
            of_role(Role::Filler)
        } else {
            mains
        }
    }

    /// 꽃 무리에 맞춘 종이
    pub fn paper(&self) -> Paper {
        self.form.paper(half_extent(self.heads()))
    }
}

/// 꽃 한 송이가 기우는 한계(도)
pub const MAX_LEAN_DEG: f64 = 55.0;
/// 기울기를 흔드는 폭(도). 실제 꽃은 저마다 조금씩 다른 쪽을 본다
const LEAN_JITTER_DEG: f64 = 10.0;

// 줄기가 묶는 점에서 뻗어 나온 것처럼 보이는 기울기. 오른쪽 꽃은 오른쪽으로 기운다
fn lean(f: &PlacedFlower, tie: f64, rng: &mut Rng) -> f64 {
    let from_tie = f.x_mm.atan2(tie - f.y_mm).to_degrees();
    // clamp: 범위 밖 값을 경계로 자른다
    from_tie.clamp(-MAX_LEAN_DEG, MAX_LEAN_DEG) + rng.range(-LEAN_JITTER_DEG, LEAN_JITTER_DEG)
}

// 소수점 아래 한 자리로. 사인·코사인의 끝자리는 컴퓨터마다 다를 수 있어서, 잘라 두면 어디서나 같은 장면이 된다
fn tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

// 후보 배치 하나를 만든다. 그리는 순서는 잎 → 잔꽃 → 주인공 꽃이다
fn arrange(form: Form, input: &BouquetInput, catalog: &Catalog, rng: &mut Rng) -> Scene {
    let stems = expand_stems(input, catalog);
    // 역할별로 나눈다. cloned(): 빌린 Stem을 복제해 새 목록이 소유하게 한다
    let of_role =
        |role: Role| -> Vec<Stem> { stems.iter().filter(|s| s.role == role).cloned().collect() };
    let (mains, fillers) = (of_role(Role::Main), of_role(Role::Filler));
    let aspect = form.spec().aspect;
    let (mut behind, mut heads) = if mains.is_empty() {
        // 안개꽃만 고른 꽃다발은 안개꽃이 주인공이다
        (vec![], gather(&fillers, aspect, rng))
    } else {
        let heads = gather(&mains, aspect, rng);
        (scatter_fillers(&fillers, &heads, rng), heads)
    };

    let group = half_extent(&heads);
    let tie = form.paper(group).tie;
    // chain: 두 목록을 이어서 하나처럼 돈다. iter_mut: 꽃을 고칠 수 있게 하나씩 빌려준다
    for f in behind.iter_mut().chain(&mut heads) {
        f.rotation_deg = lean(f, tie, rng);
    }

    let mut flowers = fan_greenery(&of_role(Role::Greenery), group, rng);
    flowers.extend(behind);
    flowers.extend(heads);
    for f in &mut flowers {
        f.x_mm = tenth(f.x_mm);
        f.y_mm = tenth(f.y_mm);
        f.diameter_mm = tenth(f.diameter_mm);
        f.rotation_deg = tenth(f.rotation_deg);
    }
    Scene {
        shape: input.shape,
        form,
        wrapping: input.wrapping.clone(),
        flowers,
    }
}

/// seed 하나로 만들어 보는 후보 배치 수
pub const CANDIDATES: usize = 12;
/// 앞의 꽃에 이보다 많이 가려진 꽃이 있으면 그 후보는 되도록 쓰지 않는다
pub const MIN_VISIBILITY: f64 = 0.6;

/// 꽃다발 장면을 만든다. seed가 모양의 변형을 고른다.
/// 같은 입력 + 같은 seed면 항상 같은 장면이다. `validate`를 통과한 입력만 받는다
pub fn layout(input: &BouquetInput, catalog: &Catalog, seed: u64) -> Scene {
    let mut rng = Rng::new(seed);
    let form = pick_form(input.shape, &mut rng);
    layout_in(form, input, catalog, &mut rng)
}

/// 변형을 정해 두고 장면을 만든다. 후보 CANDIDATES개 중 가려진 꽃이 없고 꽃·색이 잘 섞인 것을 고른다
pub fn layout_in(form: Form, input: &BouquetInput, catalog: &Catalog, rng: &mut Rng) -> Scene {
    let mut best: Option<(Scene, f64)> = None;
    for _ in 0..CANDIDATES {
        // 후보마다 난수 생성기를 따로 줘서, 한 후보의 배치가 다른 후보에 영향을 주지 않는다
        let scene = arrange(form, input, catalog, &mut Rng::new(rng.next_u64()));
        let heads = scene.heads();
        // spread는 0~1이라, 1을 빼면 가려진 꽃이 있는 후보는 없는 후보를 이길 수 없다
        let hidden = f64::from(min_visibility(&heads) < MIN_VISIBILITY);
        let score = spread(&heads) - hidden;
        // 점수가 같으면 먼저 만든 후보를 남긴다 (결정적)
        if best.as_ref().is_none_or(|(_, top)| score > *top) {
            best = Some((scene, score));
        }
    }
    best.expect("CANDIDATES는 1 이상이다").0
}

// 격자 한 변의 점 개수. 클수록 정확하지만 느리다
const GRID: usize = 41;

// 사각형 (min_x, min_y, max_x, max_y) 위에 GRID × GRID 격자 점을 찍는다
fn grid_points(
    (min_x, min_y, max_x, max_y): (f64, f64, f64, f64),
) -> impl Iterator<Item = (f64, f64)> {
    let step = |lo: f64, hi: f64, i: usize| lo + (hi - lo) * i as f64 / (GRID - 1) as f64;
    // move: 클로저가 바깥 값(step, min_x 등)을 복사해 가져가서, 함수가 끝난 뒤에도 쓸 수 있게 한다
    (0..GRID)
        .flat_map(move |i| (0..GRID).map(move |j| (step(min_x, max_x, i), step(min_y, max_y, j))))
}

fn inside(f: &PlacedFlower, (x, y): (f64, f64), scale: f64) -> bool {
    (f.x_mm - x).hypot(f.y_mm - y) < f.diameter_mm / 2.0 * scale
}

// 주인공 꽃마다 가장 가까운 같은 꽃·색까지의 거리 / (반지름 × 3), 최대 1의 평균
fn spread(mains: &[&PlacedFlower]) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (i, a) in mains.iter().enumerate() {
        let nearest = mains
            .iter()
            .enumerate()
            .filter(|&(j, b)| j != i && b.flower == a.flower && b.color == a.color)
            .map(|(_, b)| (a.x_mm - b.x_mm).hypot(a.y_mm - b.y_mm))
            .fold(f64::INFINITY, f64::min);
        if nearest.is_finite() {
            sum += (nearest / (a.diameter_mm / 2.0 * 3.0)).min(1.0);
            n += 1.0;
        }
    }
    if n == 0.0 { 1.0 } else { sum / n }
}

// `i`번째 꽃의 원 안 격자 점 중 "나중에 그려지는(앞에 있는) 꽃"에 덮이지 않은 비율
pub(crate) fn visibility(flowers: &[&PlacedFlower], i: usize) -> f64 {
    let back = flowers[i];
    let r = back.diameter_mm / 2.0;
    let bbox = (back.x_mm - r, back.y_mm - r, back.x_mm + r, back.y_mm + r);
    let (mut total, mut visible) = (0, 0);
    for p in grid_points(bbox) {
        if !inside(back, p, 1.0) {
            continue;
        }
        total += 1;
        if !flowers[i + 1..].iter().any(|front| inside(front, p, 1.0)) {
            visible += 1;
        }
    }
    if total == 0 {
        1.0
    } else {
        f64::from(visible) / f64::from(total)
    }
}

// 가장 많이 가려진 꽃이 보이는 비율
pub(crate) fn min_visibility(flowers: &[&PlacedFlower]) -> f64 {
    (0..flowers.len())
        .map(|i| visibility(flowers, i))
        .fold(1.0, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::FlowerSpec;
    use crate::form::{browse, forms_of};
    use crate::input::{ItemInput, Size};

    fn catalog() -> Catalog {
        let flower = |slug: &str, role, head_size_mm| FlowerSpec {
            slug: slug.into(),
            role,
            head_size_mm,
            available_months: (1..=12).collect(),
            colors: vec![],
            caution_in: vec![],
        };
        Catalog {
            flowers: vec![
                flower("rose", Role::Main, 70),
                flower("stock", Role::Main, 40),
                flower("calla", Role::Main, 60),
                flower("carnation", Role::Main, 60),
                flower("delphinium", Role::Main, 40),
                flower("hydrangea", Role::Main, 180),
                flower("gypsophila", Role::Filler, 45),
                flower("eucalyptus", Role::Greenery, 90),
            ],
            wrappings: vec![],
            sizes: vec![],
            prices: vec![],
        }
    }

    fn bouquet(shape: Shape, items: &[(&str, &str, u16)]) -> BouquetInput {
        BouquetInput {
            shape,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items: items
                .iter()
                .map(|&(flower, color, stems)| ItemInput {
                    flower: flower.into(),
                    color: color.into(),
                    stems,
                })
                .collect(),
        }
    }

    // t1: 장미 10송이 + 안개꽃 + 유칼립투스 (사진화 송이 수를 처음 검증한 구성)
    fn t1(shape: Shape) -> BouquetInput {
        bouquet(
            shape,
            &[
                ("rose", "light_pink", 4),
                ("rose", "hot_pink", 3),
                ("rose", "cream", 3),
                ("gypsophila", "white", 6),
                ("eucalyptus", "sage_green", 5),
            ],
        )
    }

    const SHAPES: [Shape; 4] = [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single];

    // ---- expand_stems ----

    #[test]
    fn expands_each_item_into_one_stem_per_count_in_input_order() {
        let stems = expand_stems(
            &bouquet(
                Shape::Round,
                &[
                    ("rose", "red", 2),
                    ("gypsophila", "white", 1),
                    ("eucalyptus", "sage_green", 2),
                ],
            ),
            &catalog(),
        );
        let got: Vec<(&str, &str, Role, f64)> = stems
            .iter()
            .map(|s| (s.flower.as_str(), s.color.as_str(), s.role, s.head_size_mm))
            .collect();
        assert_eq!(
            got,
            [
                ("rose", "red", Role::Main, 70.0),
                ("rose", "red", Role::Main, 70.0),
                ("gypsophila", "white", Role::Filler, 45.0),
                ("eucalyptus", "sage_green", Role::Greenery, 90.0),
                ("eucalyptus", "sage_green", Role::Greenery, 90.0),
            ]
        );
    }

    #[test]
    fn empty_input_gives_no_stems() {
        assert_eq!(
            expand_stems(&bouquet(Shape::Round, &[]), &catalog()),
            vec![]
        );
    }

    // ---- layout ----

    fn count(scene: &Scene, flower: &str, color: &str) -> usize {
        scene
            .flowers
            .iter()
            .filter(|f| f.flower == flower && f.color == color)
            .count()
    }

    #[test]
    fn keeps_every_stem_of_every_flower_and_color() {
        // AI 단계의 핵심 규칙: 장면의 꽃 수 = 입력 송이 수 (꽃·색별로)
        for shape in SHAPES {
            for form in forms_of(shape) {
                let scene = layout_in(*form, &t1(shape), &catalog(), &mut Rng::new(1));
                assert_eq!(scene.flowers.len(), 21, "{form:?}");
                assert_eq!(count(&scene, "rose", "light_pink"), 4);
                assert_eq!(count(&scene, "rose", "hot_pink"), 3);
                assert_eq!(count(&scene, "rose", "cream"), 3);
                assert_eq!(count(&scene, "gypsophila", "white"), 6);
                assert_eq!(count(&scene, "eucalyptus", "sage_green"), 5);
            }
        }
    }

    #[test]
    fn copies_the_shape_and_wrapping_and_picks_a_form_of_that_shape() {
        for shape in SHAPES {
            for seed in 0..10 {
                let scene = layout(&t1(shape), &catalog(), seed);
                assert_eq!((scene.shape, scene.wrapping.as_str()), (shape, "kraft"));
                assert!(
                    forms_of(shape).contains(&scene.form),
                    "{shape:?}: {:?}",
                    scene.form
                );
            }
        }
    }

    #[test]
    fn a_browsed_form_comes_back_from_its_shape_and_seed_alone() {
        // 고르는 화면은 모양과 seed만 돌려받는다. 그 둘로 배치하면 고른 변형이 다시 나와야 한다
        for shape in [Shape::Round, Shape::Single] {
            for index in 0..10 {
                let (form, seed) = browse(shape, 41, index);
                let scene = layout(&t1(form.shape()), &catalog(), u64::from(seed));
                assert_eq!(scene.form, form, "seed {seed}");
            }
        }
    }

    #[test]
    fn draws_greenery_then_fillers_then_mains() {
        for seed in 0..10 {
            let scene = layout(&t1(Shape::Round), &catalog(), seed);
            let roles: Vec<Role> = scene.flowers.iter().map(|f| f.role).collect();
            let mut expected = vec![Role::Greenery; 5];
            expected.extend([Role::Filler; 6]);
            expected.extend([Role::Main; 10]);
            assert_eq!(roles, expected, "seed {seed}");
        }
    }

    #[test]
    fn a_bouquet_of_only_fillers_gathers_them_like_main_flowers() {
        // 안개꽃만 고른 꽃다발. 뒤에 숨길 주인공 꽃이 없으니 안개꽃이 가운데로 모인다
        let input = bouquet(Shape::Natural, &[("gypsophila", "white", 9)]);
        let scene = layout(&input, &catalog(), 1);
        assert_eq!(scene.heads().len(), 9);
        let (half_width, half_height) = half_extent(scene.heads());
        assert!(
            half_width > 45.0 && half_height > 45.0,
            "{half_width} {half_height}"
        );
        // 흩어지지 않는다: 아홉 줄기 넓이의 합보다 네 배 넘게 퍼지지 않는다
        assert!(half_width * half_height < 9.0 * 22.5 * 22.5 * 4.0);
    }

    #[test]
    fn a_single_rose_with_leaves_works() {
        let input = BouquetInput {
            size: None,
            ..bouquet(
                Shape::Single,
                &[("rose", "red", 1), ("eucalyptus", "sage_green", 3)],
            )
        };
        let scene = layout(&input, &catalog(), 3);
        assert_eq!(scene.flowers.len(), 4);
        let rose = &scene.flowers[3];
        assert_eq!((rose.role, rose.x_mm, rose.y_mm), (Role::Main, 0.0, 0.0));
    }

    #[test]
    fn flowers_lean_away_from_the_tie() {
        // 줄기가 모두 묶는 점에서 나오므로 왼쪽 꽃은 왼쪽으로, 오른쪽 꽃은 오른쪽으로 기운다
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            for seed in 0..10 {
                let scene = layout(&t1(shape), &catalog(), seed);
                let mut leaning = 0;
                for f in &scene.flowers {
                    assert!(f.rotation_deg.abs() <= 65.0, "{f:?}");
                    if f.role != Role::Greenery && f.x_mm.abs() > 65.0 {
                        leaning += 1;
                        assert!(
                            f.rotation_deg * f.x_mm > 0.0,
                            "{shape:?} seed {seed}: {f:?}"
                        );
                    }
                }
                assert!(leaning > 0, "{shape:?} seed {seed}");
            }
        }
    }

    #[test]
    fn same_seed_gives_the_same_scene_and_another_seed_another_scene() {
        for shape in SHAPES {
            let at = |seed| layout(&t1(shape), &catalog(), seed);
            assert_eq!(at(1), at(1));
            assert_ne!(at(1), at(2));
        }
    }

    #[test]
    fn numbers_are_rounded_to_a_tenth() {
        // 컴퓨터마다 사인·코사인의 끝자리가 달라도 같은 장면이 되게 한다
        for f in layout(&t1(Shape::Round), &catalog(), 1).flowers {
            for v in [f.x_mm, f.y_mm, f.diameter_mm, f.rotation_deg] {
                assert_eq!((v * 10.0).round() / 10.0, v, "{f:?}");
            }
        }
    }

    #[test]
    fn no_main_flower_is_mostly_hidden() {
        let big_and_small = [
            ("hydrangea", "blue", 2),
            ("rose", "cream", 5),
            ("calla", "white", 3),
        ];
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            for input in [t1(shape), bouquet(shape, &big_and_small)] {
                for seed in 0..5 {
                    let seen = min_visibility(&layout(&input, &catalog(), seed).heads());
                    assert!(seen >= MIN_VISIBILITY, "{shape:?} seed {seed}: {seen:.2}");
                }
            }
        }
    }

    #[test]
    fn choosing_among_candidates_mixes_the_colors_better() {
        let input = bouquet(
            Shape::Round,
            &[
                ("rose", "red", 5),
                ("rose", "white", 5),
                ("carnation", "pink", 5),
            ],
        );
        let (mut chosen, mut single) = (0.0, 0.0);
        for seed in 0..10 {
            chosen +=
                spread(&layout_in(Form::Skirt, &input, &catalog(), &mut Rng::new(seed)).heads());
            single +=
                spread(&arrange(Form::Skirt, &input, &catalog(), &mut Rng::new(seed)).heads());
        }
        assert!(chosen > single, "고른 것 {chosen:.2} / 하나 {single:.2}");
    }

    // ---- 점수 재료 ----

    fn at(color: &str, x_mm: f64, y_mm: f64) -> PlacedFlower {
        PlacedFlower {
            flower: "rose".into(),
            color: color.into(),
            role: Role::Main,
            x_mm,
            y_mm,
            diameter_mm: 40.0,
            rotation_deg: 0.0,
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    #[test]
    fn spread_drops_when_same_colors_sit_side_by_side() {
        // 지름 40(반지름 20). 같은 색이 반지름의 3배(60) 이상 떨어지면 1점
        assert_close(
            spread(&[&at("red", -40.0, 0.0), &at("red", 40.0, 0.0)]),
            1.0,
        );
        // 30 떨어지면 30 / 60 = 0.5
        assert_close(
            spread(&[&at("red", -15.0, 0.0), &at("red", 15.0, 0.0)]),
            0.5,
        );
        // 다른 색끼리는 가까워도 상관없다
        assert_close(
            spread(&[&at("red", -15.0, 0.0), &at("white", 15.0, 0.0)]),
            1.0,
        );
    }

    #[test]
    fn visibility_measures_how_much_of_the_back_flower_shows() {
        // 목록 뒤쪽 꽃이 앞에 그려진다. 같은 자리면 뒤 꽃은 완전히 가려진다
        let (red, white) = (at("red", 0.0, 0.0), at("white", 0.0, 0.0));
        assert!(visibility(&[&red, &white], 0) < 0.05);
        assert_close(visibility(&[&red, &white], 1), 1.0);
        assert_close(visibility(&[&red, &at("white", 100.0, 0.0)], 0), 1.0);
        // 반지름 20인 두 꽃이 20 떨어지면 뒤 꽃의 약 61%가 보인다 (원 두 개가 겹친 넓이 공식)
        let half = visibility(&[&red, &at("white", 20.0, 0.0)], 0);
        assert!((half - 0.609).abs() < 0.03, "{half}");
        // 가장 많이 가려진 꽃이 기준이다
        assert!(min_visibility(&[&red, &white, &at("pink", 100.0, 0.0)]) < 0.05);
        assert_close(min_visibility(&[]), 1.0);
    }

    #[test]
    fn a_saved_scene_reads_back_the_same() {
        // 사진 작업을 내줄 때 DB에 저장해 둔 장면(JSON)을 다시 읽어 꽃 자리를 뽑는다
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            for seed in 0..20 {
                let scene = layout(&t1(shape), &catalog(), seed);
                let saved = serde_json::to_string(&scene).unwrap();
                let read: Scene = serde_json::from_str(&saved).unwrap();
                assert_eq!(read, scene, "{shape:?} {seed}");
            }
        }
    }

    #[test]
    fn a_scene_from_before_the_forms_is_an_error_not_a_guess() {
        // 엔진 6까지의 장면에는 변형(form)이 없다. 엉뚱한 모양으로 읽지 않고 에러여야 한다
        let old = r#"{"shape":"round","wrapping":"kraft","flowers":[]}"#;
        assert!(serde_json::from_str::<Scene>(old).is_err());
    }
}

// ---- 속성 기반 테스트 ----
// proptest가 무작위 입력을 만들어 넣고, 실패하면 그 입력을 가장 단순한 형태로 줄여서 보여 준다
#[cfg(test)]
mod properties {
    use super::*;
    use crate::catalog::{ColorSpec, FlowerSpec};
    use crate::input::{ItemInput, Size};
    use proptest::prelude::*;

    fn catalog() -> Catalog {
        let flower = |slug: &str, role, head_size_mm, colors: &[&str]| FlowerSpec {
            slug: slug.into(),
            role,
            head_size_mm,
            available_months: (1..=12).collect(),
            colors: colors
                .iter()
                .map(|c| ColorSpec {
                    slug: c.to_string(),
                    caution_in: vec![],
                })
                .collect(),
            caution_in: vec![],
        };
        Catalog {
            flowers: vec![
                flower("rose", Role::Main, 70, &["red", "white"]),
                flower("sunflower", Role::Main, 150, &["yellow"]),
                flower("gypsophila", Role::Filler, 45, &["white"]),
                flower("eucalyptus", Role::Greenery, 90, &["sage_green"]),
            ],
            wrappings: vec!["kraft".into()],
            sizes: vec![],
            prices: vec![],
        }
    }

    // (꽃, 색) 후보 중에서 겹치지 않게 1~4종을 고르고 각각 1~8송이
    fn items() -> impl Strategy<Value = Vec<ItemInput>> {
        let kinds = vec![
            ("rose", "red"),
            ("rose", "white"),
            ("sunflower", "yellow"),
            ("gypsophila", "white"),
            ("eucalyptus", "sage_green"),
        ];
        proptest::sample::subsequence(kinds, 1..=4)
            // 잎만 있는 입력은 송이 수 0이라 validate가 막는다. layout은 validate를 통과한 입력만 받는다
            .prop_filter("꽃이 하나도 없는 입력", |chosen| {
                chosen.iter().any(|&(flower, _)| flower != "eucalyptus")
            })
            .prop_flat_map(|chosen| {
                proptest::collection::vec(1u16..=8, chosen.len()).prop_map(move |stems| {
                    chosen
                        .iter()
                        .zip(stems)
                        .map(|(&(flower, color), stems)| ItemInput {
                            flower: flower.into(),
                            color: color.into(),
                            stems,
                        })
                        .collect()
                })
            })
    }

    fn input() -> impl Strategy<Value = BouquetInput> {
        let shape = prop_oneof![
            Just(Shape::Round),
            Just(Shape::OneSide),
            Just(Shape::Natural)
        ];
        (shape, items()).prop_map(|(shape, items)| BouquetInput {
            shape,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items,
        })
    }

    proptest! {
        // 레이아웃 한 번이 후보 여러 개를 만들어서 무겁다. 64가지 입력으로 줄인다
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn every_stem_appears_exactly_once(input in input(), seed in any::<u64>()) {
            let scene = layout(&input, &catalog(), seed);
            let expected: usize = input.items.iter().map(|i| usize::from(i.stems)).sum();
            prop_assert_eq!(scene.flowers.len(), expected);
            for item in &input.items {
                let n = scene.flowers.iter().filter(|f| f.flower == item.flower && f.color == item.color).count();
                prop_assert_eq!(n, usize::from(item.stems), "{}/{}", item.flower, item.color);
            }
        }

        #[test]
        fn the_flower_group_fits_inside_its_paper(input in input(), seed in any::<u64>()) {
            let scene = layout(&input, &catalog(), seed);
            let paper = scene.paper();
            for f in scene.heads() {
                let r = f.diameter_mm / 2.0;
                prop_assert!(r > 0.0);
                prop_assert!(f.x_mm.abs() + r <= paper.half_width, "{:?}", f);
                prop_assert!(f.y_mm - r >= paper.top && f.y_mm + r <= paper.tie, "{:?}", f);
            }
        }

        #[test]
        fn same_input_and_seed_always_give_the_same_scene(input in input(), seed in any::<u64>()) {
            prop_assert_eq!(layout(&input, &catalog(), seed), layout(&input, &catalog(), seed));
        }
    }
}

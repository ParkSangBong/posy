//! 장면에서 사진 AI에 알려 줄 자리 표를 뽑는다: 꽃 한 송이마다의 네모, 종이와 리본.
//! 밑그림과 같은 그림·같은 위치로 재므로, 모양 고르는 화면에서 본 배치 그대로 사진이 된다.
//! 규칙과 숫자는 데스크톱 시험에서 찾았다(ADR-0025). 안에서는 모두 밑그림의 px로 계산한다.

use bouquet_core::areas::{Area, Areas, FlowerArea};
use bouquet_core::catalog::Role;
use bouquet_core::form::Form;
use bouquet_core::layout::{PlacedFlower, Scene};

use crate::assets::{AssetLibrary, RenderError};
use crate::frame::{CANVAS_HEIGHT, CANVAS_WIDTH, Frame};
use crate::svg::{FlowerBox, SIDE_VIEW, pictures};
use crate::wrap::outline;

/// 꽃이 줄기를 따라 길게 달리는 꽃
const LONG_FLOWERS: &[&str] = &["stock", "delphinium", "freesia"];
/// 긴 꽃의 자리로 쓰는 위쪽 부분. 전체를 쓰면 자리가 서로 많이 겹쳐 AI가 몇 대를 하나로 합쳤다
const LONG_PART: f64 = 0.55;
/// 꽃잎이 지름보다 넓게 벌어지는 꽃. 그림 전체를 자리로 쓴다
const WIDE_FLOWERS: &[&str] = &["lily"];
/// 튤립·카라는 그림 위쪽 끝에서 폭의 이 배수까지가 꽃송이고, 그 아래는 줄기다
const CUP_HEIGHT: f64 = 1.15;
/// 묶은 곳에서 리본이 차지하는 범위(px): 양옆, 위, 아래
const RIBBON_PX: (f64, f64, f64) = (95.0, 45.0, 120.0);
/// 종이 아래쪽 끝의 절반 폭(px). 바깥 점들이 이보다 좁아도 이만큼은 종이로 본다
const FOOT_PX: f64 = 60.0;

/// 장면의 자리 표
pub fn areas(scene: &Scene, library: &AssetLibrary) -> Result<Areas, RenderError> {
    let frame = Frame::fit(scene);
    let pictures = pictures(scene, library)?;
    let paper = scene.paper();
    let edge: Vec<(f64, f64)> = outline(scene.form, &paper)
        .into_iter()
        .map(|(x, y)| frame.to_px(x, y))
        .collect();

    // zip: 두 목록을 앞에서부터 짝지어 함께 돈다
    let blooms = scene.flowers.iter().zip(&pictures);

    let (foot_x, foot_y) = frame.to_px(0.0, paper.bottom);
    let foot = [(foot_x - FOOT_PX, foot_y), (foot_x + FOOT_PX, foot_y)];
    let ((tie_x, tie_y), (side, above, below)) = (frame.to_px(0.0, paper.tie), RIBBON_PX);
    let ribbon = Rect::around([(tie_x - side, tie_y - above), (tie_x + side, tie_y + below)]);
    Ok(Areas {
        form: scene.form,
        paper: Rect::around(edge.into_iter().chain(foot)).to_area(),
        // then: 조건이 맞을 때만 값을 만들어 Some으로 감싼다
        ribbon: (scene.form != Form::FromAbove).then(|| ribbon.to_area()),
        flowers: blooms
            .map(|(p, (picture, _))| FlowerArea {
                flower: p.flower.clone(),
                color: p.color.clone(),
                area: bloom(p, picture, &frame).to_area(),
            })
            .collect(),
        bare: vec![],
    })
}

/// 밑그림 위의 네모(px)
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Rect {
    /// 점들을 모두 담는 가장 작은 네모
    fn around(points: impl IntoIterator<Item = (f64, f64)>) -> Rect {
        let start = Rect {
            left: f64::MAX,
            top: f64::MAX,
            right: f64::MIN,
            bottom: f64::MIN,
        };
        // fold: 처음 값에서 시작해 점을 하나씩 더해 가며 한 값으로 모은다 (JS의 reduce)
        points.into_iter().fold(start, |r, (x, y)| Rect {
            left: r.left.min(x),
            top: r.top.min(y),
            right: r.right.max(x),
            bottom: r.bottom.max(y),
        })
    }

    fn width(&self) -> f64 {
        self.right - self.left
    }

    /// 자리 표의 네모로. 그림을 벗어난 부분은 잘라 낸다
    fn to_area(self) -> Area {
        let part = |px: f64, full: u32| -> u16 {
            (px / f64::from(full) * 1000.0).round().clamp(0.0, 1000.0) as u16
        };
        [
            part(self.top, CANVAS_HEIGHT),
            part(self.left, CANVAS_WIDTH),
            part(self.bottom, CANVAS_HEIGHT),
            part(self.right, CANVAS_WIDTH),
        ]
    }
}

// 꽃 한 송이의 자리: 사진에서 "이 꽃은 여기"라고 할 만한 부분
fn bloom(p: &PlacedFlower, picture: &FlowerBox, frame: &Frame) -> Rect {
    let whole = whole(p, picture, frame);
    let flower = p.flower.as_str();
    match p.role {
        Role::Main if LONG_FLOWERS.contains(&flower) => drawn(picture, frame, LONG_PART),
        Role::Main if SIDE_VIEW.contains(&flower) => Rect {
            bottom: whole.bottom.min(whole.top + whole.width() * CUP_HEIGHT),
            ..whole
        },
        // 안개꽃과 잎은 송이를 세지 않는다. 그림이 차지하는 곳을 통째로 쓴다
        Role::Main | Role::Filler | Role::Greenery => whole,
    }
}

// 줄기까지 포함해 꽃 한 송이가 밑그림에서 차지하는 네모. 둥근 꽃은 줄기가 가려지므로 꽃송이만이다
fn whole(p: &PlacedFlower, picture: &FlowerBox, frame: &Frame) -> Rect {
    let with_stem = [SIDE_VIEW, WIDE_FLOWERS, LONG_FLOWERS].concat();
    if p.role == Role::Main && !with_stem.contains(&p.flower.as_str()) {
        disc(p, frame)
    } else {
        drawn(picture, frame, 1.0)
    }
}

// 지름만큼의 네모
fn disc(p: &PlacedFlower, frame: &Frame) -> Rect {
    let (x, y) = frame.to_px(p.x_mm, p.y_mm);
    let r = p.diameter_mm / 2.0 * frame.scale;
    Rect::around([(x - r, y - r), (x + r, y + r)])
}

// 밑그림에서 재료 그림의 위쪽 `part`(0~1)가 차지하는 네모
fn drawn(b: &FlowerBox, frame: &Frame, part: f64) -> Rect {
    let (sin, cos) = b.rotation_deg.to_radians().sin_cos();
    Rect::around(
        [(0.0, 0.0), (1.0, 0.0), (0.0, part), (1.0, part)].map(|(u, v)| {
            // 그림 안의 점을 기준점에서 잰 거리로 바꾸고, 뒤집고, 돌린다(svg::flower_svg와 같은 순서)
            let x = (u - b.anchor.0) * b.width * if b.mirrored { -1.0 } else { 1.0 };
            let y = (v - b.anchor.1) * b.height;
            frame.to_px(b.x + x * cos - y * sin, b.y + x * sin + y * cos)
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{AssetImage, View};
    use bouquet_core::catalog::{Catalog, FlowerSpec};
    use bouquet_core::form::{Form, forms_of};
    use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
    use bouquet_core::layout::layout_in;
    use bouquet_core::rng::Rng;

    const FLOWERS: &[(&str, Role, u16, (u32, u32))] = &[
        // (꽃, 역할, 지름 mm, 재료 그림 크기). 실제 재료와 비슷한 비율이다
        ("rose", Role::Main, 70, (500, 500)),
        ("hydrangea", Role::Main, 180, (500, 480)),
        ("lily", Role::Main, 150, (500, 500)),
        ("tulip", Role::Main, 50, (220, 520)),
        ("calla", Role::Main, 60, (260, 520)),
        ("stock", Role::Main, 40, (180, 520)),
        ("delphinium", Role::Main, 40, (150, 520)),
        ("freesia", Role::Main, 40, (520, 380)),
        ("gypsophila", Role::Filler, 45, (500, 460)),
        ("eucalyptus", Role::Greenery, 90, (260, 520)),
    ];

    fn catalog() -> Catalog {
        Catalog {
            flowers: FLOWERS
                .iter()
                .map(|&(slug, role, head_size_mm, _)| FlowerSpec {
                    slug: slug.into(),
                    role,
                    head_size_mm,
                    available_months: (1..=12).collect(),
                    colors: vec![],
                    caution_in: vec![],
                })
                .collect(),
            wrappings: vec![],
            sizes: vec![],
            prices: vec![],
        }
    }

    fn library() -> AssetLibrary {
        AssetLibrary::from_views(
            FLOWERS
                .iter()
                .map(|&(slug, _, _, (width, height))| {
                    let image = AssetImage {
                        png: vec![],
                        width,
                        height,
                        lean_deg: 0.0,
                    };
                    (slug, "red", View::Front, vec![image])
                })
                .collect(),
        )
    }

    fn scene(form: Form, items: &[(&str, u16)], seed: u64) -> Scene {
        let input = BouquetInput {
            shape: form.shape(),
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
        };
        layout_in(form, &input, &catalog(), &mut Rng::new(seed))
    }

    fn all_forms() -> Vec<Form> {
        [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single]
            .iter()
            .flat_map(|&shape| forms_of(shape).to_vec())
            .collect()
    }

    // 한 송이, 보통 꽃다발, 소재까지 섞은 꽃다발, 안개꽃만
    const BOUQUETS: &[&[(&str, u16)]] = &[
        &[("rose", 1)],
        &[("rose", 10)],
        &[
            ("tulip", 5),
            ("stock", 5),
            ("gypsophila", 4),
            ("eucalyptus", 3),
        ],
        &[("calla", 3), ("lily", 2), ("hydrangea", 1), ("freesia", 4)],
        &[("gypsophila", 9)],
    ];

    fn size([top, left, bottom, right]: Area) -> (f64, f64) {
        (f64::from(right - left), f64::from(bottom - top))
    }

    // 장면의 꽃마다 자리가 하나씩, 같은 순서로, 그림 안에 있는지
    fn check(scene: &Scene, library: &AssetLibrary) {
        let areas = areas(scene, library).unwrap();
        let about = (scene.form, scene.flowers.len());
        assert_eq!(areas.flowers.len(), scene.flowers.len(), "{about:?}");
        for (p, f) in scene.flowers.iter().zip(&areas.flowers) {
            assert_eq!((&p.flower, &p.color), (&f.flower, &f.color), "{about:?}");
        }
        let flowers = areas.flowers.iter().map(|f| f.area);
        for area in flowers.chain([areas.paper]).chain(areas.ribbon) {
            let [top, left, bottom, right] = area;
            assert!(top < bottom && left < right, "{about:?} {area:?}");
            assert!(bottom <= 1000 && right <= 1000, "{about:?} {area:?}");
        }
    }

    #[test]
    fn every_stem_gets_one_area_inside_the_picture_in_scene_order() {
        let library = library();
        for form in all_forms() {
            for items in BOUQUETS {
                for seed in 0..2 {
                    check(&scene(form, items, seed), &library);
                }
            }
        }
    }

    #[test]
    fn fifty_stems_all_get_an_area() {
        for items in [[("rose", 50)], [("stock", 50)]] {
            check(&scene(Form::Cone, &items, 1), &library());
        }
    }

    #[test]
    fn a_round_flower_s_area_is_its_bloom() {
        let scene = scene(Form::Skirt, &[("rose", 10)], 3);
        let frame = Frame::fit(&scene);
        for (p, f) in scene
            .flowers
            .iter()
            .zip(&areas(&scene, &library()).unwrap().flowers)
        {
            let (x, y) = frame.to_px(p.x_mm, p.y_mm);
            let [top, left, bottom, right] = f.area.map(f64::from);
            // 가로 800px, 세로 1000px을 각각 1000으로 본다
            assert!(((left + right) / 2.0 * 0.8 - x).abs() < 1.0);
            assert!(((top + bottom) / 2.0 - y).abs() < 1.0);
            assert!(((right - left) * 0.8 - p.diameter_mm * frame.scale).abs() < 1.5);
        }
    }

    #[test]
    fn a_tulip_s_area_leaves_out_the_stem() {
        // 그림에는 줄기까지 있다. 줄기를 넣은 자리를 주면 카라 5송이가 7송이가 됐다
        let library = library();
        for flower in ["tulip", "calla"] {
            let areas = areas(&scene(Form::Funnel, &[(flower, 5)], 1), &library).unwrap();
            for f in &areas.flowers {
                let (w, h) = size(f.area);
                // 화면 비율(4:5)을 되돌려 px로 견준다
                assert!(h <= w * 0.8 * 1.15 + 2.0, "{flower}: {w} x {h}");
            }
        }
    }

    #[test]
    fn sprigs_get_the_whole_picture() {
        // 안개꽃과 잎은 몇 송이인지 세지 않는다. 그림이 차지하는 곳을 통째로 알려 준다
        let scene = scene(Form::Collar, &[("rose", 5), ("gypsophila", 3)], 2);
        let scale = Frame::fit(&scene).scale;
        let areas = areas(&scene, &library()).unwrap();
        for (p, f) in scene.flowers.iter().zip(&areas.flowers) {
            if p.role == Role::Filler {
                // 지름의 1.6배로 그린다(svg::look). 기울면 네모가 조금 더 커진다
                assert!(size(f.area).0 * 0.8 >= p.diameter_mm * scale * 1.6 - 2.0);
            }
        }
    }

    #[test]
    fn the_paper_holds_every_corner_and_the_ribbon_sits_on_the_tie() {
        for form in all_forms() {
            let scene = scene(form, &[("rose", 7)], 5);
            let frame = Frame::fit(&scene);
            let areas = areas(&scene, &library()).unwrap();
            let [top, left, bottom, right] = areas.paper.map(f64::from);
            for (x, y) in outline(form, &scene.paper()) {
                let (x, y) = frame.to_px(x, y);
                let (x, y) = (x / 0.8, y);
                assert!((left - 1.0..=right + 1.0).contains(&x), "{form:?} {x}");
                assert!((top - 1.0..=bottom + 1.0).contains(&y), "{form:?} {y}");
            }
            if form == Form::FromAbove {
                // 위에서 내려다보면 묶은 곳이 꽃에 가려 보이지 않는다
                assert_eq!(areas.ribbon, None);
            } else {
                let [top, left, bottom, right] = areas.ribbon.unwrap().map(f64::from);
                let (x, y) = frame.to_px(0.0, scene.paper().tie);
                assert!(
                    left < x / 0.8 && x / 0.8 < right && top < y && y < bottom,
                    "{form:?}"
                );
            }
        }
    }

    #[test]
    fn a_missing_picture_is_an_error() {
        let empty = AssetLibrary::default();
        let err = areas(&scene(Form::Skirt, &[("rose", 3)], 1), &empty).unwrap_err();
        assert!(matches!(err, RenderError::MissingAsset { .. }), "{err}");
    }

    #[test]
    fn flower_names_in_the_rules_exist_in_the_seed() {
        // 꽃 이름을 바꾸면 여기 규칙도 함께 바꿔야 한다
        let csv = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../db/seed/flowers.csv"
        ))
        .unwrap();
        let mains: Vec<&str> = csv
            .lines()
            .map(|l| l.split(',').collect::<Vec<_>>())
            .filter(|c| c[3] == "main")
            .map(|c| c[0])
            .collect();
        for flower in LONG_FLOWERS.iter().chain(WIDE_FLOWERS) {
            assert!(mains.contains(flower), "{flower}");
        }
    }
}

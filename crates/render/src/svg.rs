//! 밑그림 SVG 만들기. 꽃 한 송이를 어떤 그림·크기·방향으로 그릴지 정하고,
//! 포장지와 함께 장면 하나의 SVG 전체로 묶는다.
//! 안쪽은 모두 실제 크기(mm)이고, 맨 바깥 그룹 하나가 픽셀로 옮긴다(`frame`).

use std::collections::BTreeMap;

use bouquet_core::catalog::Role;
use bouquet_core::gather::SPIKE_FLOWERS;
use bouquet_core::layout::{PlacedFlower, Scene};

use crate::assets::{AssetImage, AssetLibrary, RenderError, View};
use crate::frame::{CANVAS_HEIGHT, CANVAS_WIDTH, Frame};
use crate::png::data_url;
use crate::wrap::wrap_svg;

/// 송이 하나를 그릴 값(mm)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowerBox {
    /// 기준점 위치
    pub x: f64,
    pub y: f64,
    /// 이미지 크기
    pub width: f64,
    pub height: f64,
    /// 이미지 안에서 기준점의 비율 (0~1, 왼쪽 위가 0)
    pub anchor: (f64, f64),
    /// 시계 방향으로 돌리는 각도(도). 좌우로 뒤집은 다음에 돌린다
    pub rotation_deg: f64,
    /// 좌우로 뒤집어 그리는가
    pub mirrored: bool,
}

/// 줄기까지 옆에서 본 재료
pub(crate) const SIDE_VIEW: &[&str] = &["tulip", "calla"];
/// 납작한 꽃. 똑바로 세운 옆모습은 얇은 원반이라 보는 사람을 향하게 한다
const DISC_FLOWERS: &[&str] = &["gerbera", "sunflower"];
/// 정면도 예쁜 겹꽃. 꽃이 여럿 모인 가운데에서는 보는 사람을 향하고, 한두 송이면 옆모습이 자연스럽다
const ROUND_FLOWERS: &[&str] = &["ranunculus", "rose"];
/// 겹꽃이 보는 사람을 향하기 시작하는 송이 수
const CROWD: usize = 4;
/// 이보다 덜 기운 꽃은 "똑바로 섰다"고 본다(도)
const FACE_LEAN_DEG: f64 = 15.0;

/// 꽃 한 송이에 쓸 재료의 방향. 옆에서 본 재료가 정면보다 실제 꽃 같아서 있으면 그것을 쓴다.
/// `heads`는 꽃 무리의 송이 수다
pub fn view_for(p: &PlacedFlower, heads: usize, library: &AssetLibrary) -> View {
    let has_side = library
        .pick_view(&p.flower, &p.color, View::Angled, 0)
        .is_some();
    let flower = p.flower.as_str();
    let has_face =
        DISC_FLOWERS.contains(&flower) || (ROUND_FLOWERS.contains(&flower) && heads >= CROWD);
    let shows_face = has_face && p.rotation_deg.abs() < FACE_LEAN_DEG;
    if has_side && !shows_face {
        View::Angled
    } else {
        View::Front
    }
}

/// 재료 이미지의 어느 변을 "지름 × 배율"에 맞출지
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fit {
    /// 긴 변. 꽃송이가 가로로 길든 세로로 길든 지름 안에 들어온다
    LongSide,
    Width,
    Height,
}

// 꽃 종류별 그리기 규칙: (맞출 변, 배율, 기준점). 그림에는 여백과 줄기가 있어서 배율이 1보다 크다
fn look(p: &PlacedFlower, view: View) -> (Fit, f64, (f64, f64)) {
    let flower = p.flower.as_str();
    match p.role {
        // 잎과 그라스는 밑동(아래 가운데)에서 길이만큼 자란다
        Role::Greenery => (Fit::Height, 1.0, (0.5, 1.0)),
        Role::Filler => (Fit::Width, 1.6, (0.5, 0.36)),
        Role::Main if SPIKE_FLOWERS.contains(&flower) => (Fit::Width, 1.4, (0.5, 0.5)),
        Role::Main if SIDE_VIEW.contains(&flower) => (Fit::Width, 1.2, (0.5, 0.33)),
        // 프리지아는 꽃 여러 송이가 달린 가지다. 지름은 꽃 한 송이 크기라 크게 그린다
        Role::Main if flower == "freesia" => (Fit::LongSide, 2.0, (0.5, 0.5)),
        Role::Main if view == View::Angled => (Fit::LongSide, 1.3, (0.5, 0.5)),
        Role::Main => (Fit::LongSide, 1.15, (0.5, 0.5)),
    }
}

/// 장면의 꽃 한 송이를 재료 이미지로 그릴 위치·크기·방향
pub fn place_flower(p: &PlacedFlower, image: &AssetImage, view: View) -> FlowerBox {
    let (fit, scale, anchor) = look(p, view);
    let size = p.diameter_mm * scale;
    let (w, h) = (f64::from(image.width), f64::from(image.height));
    let fit_width = match fit {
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

    let flower = p.flower.as_str();
    let faces_viewer =
        view == View::Front && (DISC_FLOWERS.contains(&flower) || ROUND_FLOWERS.contains(&flower));
    let wanted = if faces_viewer {
        // 둥근 얼굴은 어느 쪽으로 돌려도 자연스럽다. 자리로 각도를 정해, 두 장뿐인 그림이 달라 보이게 한다.
        // rem_euclid: 음수여도 0 이상 360 미만인 나머지를 준다
        (p.x_mm * 7.3 + p.y_mm * 13.7).rem_euclid(360.0)
    } else {
        p.rotation_deg
    };
    // 그림 속 꽃은 이미 lean_deg만큼 기울어 있다. 모자란 만큼만 돌리되, 뒤집는 편이 덜 돌면 뒤집는다
    let (straight, flipped) = (wanted - image.lean_deg, wanted + image.lean_deg);
    let mirrored = flipped.abs() < straight.abs();
    // 옆에서 본 그림은 줄기가 있는 쪽이 비어서 꽃송이가 그림 가운데에서 조금 벗어나 있다
    let anchor = if view == View::Angled {
        let (sin, cos) = image.lean_deg.to_radians().sin_cos();
        (anchor.0 + HEAD_OFFSET * sin, anchor.1 - HEAD_OFFSET * cos)
    } else {
        anchor
    };
    FlowerBox {
        x: p.x_mm,
        y: p.y_mm,
        width,
        height,
        anchor,
        rotation_deg: if mirrored { flipped } else { straight },
        mirrored,
    }
}

/// 옆에서 본 그림에서 꽃송이 가운데가 그림 가운데에서 벗어난 정도(그림 크기의 비율)
const HEAD_OFFSET: f64 = 0.08;

/// 송이 하나의 SVG 조각
pub fn flower_svg(b: &FlowerBox, png: &[u8]) -> String {
    let href = data_url(png);
    // 기준점이 (0, 0)에 오게 이미지를 옮긴 뒤, 뒤집고, 돌리고, 기준점 위치로 옮긴다(오른쪽부터 적용된다)
    let (ix, iy) = (-b.anchor.0 * b.width, -b.anchor.1 * b.height);
    let (x, y, rot, w, h) = (b.x, b.y, b.rotation_deg, b.width, b.height);
    let flip = if b.mirrored { " scale(-1 1)" } else { "" };
    format!(
        r#"<image filter="url(#shadow)" transform="translate({x:.1} {y:.1}) rotate({rot:.1}){flip}" x="{ix:.1}" y="{iy:.1}" width="{w:.1}" height="{h:.1}" xlink:href="{href}"/>"#
    )
}

/// 장면의 꽃마다 쓸 재료 그림과 그릴 자리. 밑그림(`scene_svg`)과 자리 표(`areas`)가 같은 것을 본다
// 'a: 돌려주는 그림은 library에서 빌린 것이라 library보다 오래 살 수 없다는 표시
pub fn pictures<'a>(
    scene: &Scene,
    library: &'a AssetLibrary,
) -> Result<Vec<(FlowerBox, &'a AssetImage)>, RenderError> {
    // 같은 꽃·색이 방향별로 몇 번째 나왔는지 세서 재료를 번갈아 쓴다
    let mut seen: BTreeMap<(&str, &str, View), usize> = BTreeMap::new();
    let heads = scene.heads().len();
    let mut pictures = Vec::with_capacity(scene.flowers.len());
    for p in &scene.flowers {
        let view = view_for(p, heads, library);
        let turn = seen.entry((&p.flower, &p.color, view)).or_default();
        let image = library
            .pick_view(&p.flower, &p.color, view, *turn)
            .ok_or_else(|| RenderError::MissingAsset {
                flower: p.flower.clone(),
                color: p.color.clone(),
            })?;
        // *turn: 빌린 값(&mut usize)이 가리키는 숫자 자체를 바꾼다
        *turn += 1;
        pictures.push((place_flower(p, image, view), image));
    }
    Ok(pictures)
}

/// 장면 하나의 밑그림 SVG 전체
/// 순서: 배경 → 뒤 종이·줄기 → 꽃(장면 목록 순서, 뒤에서 앞으로) → 앞 종이·리본.
/// `hex`는 포장지 색 "#RRGGBB"
pub fn scene_svg(scene: &Scene, library: &AssetLibrary, hex: &str) -> Result<String, RenderError> {
    let frame = Frame::fit(scene);
    let wrap = wrap_svg(scene, hex)?;
    let (w, h) = (CANVAS_WIDTH, CANVAS_HEIGHT);
    let (ox, oy) = frame.origin;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><filter id="shadow" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0.6" dy="2" stdDeviation="2.4" flood-color="#2A1E16" flood-opacity="0.3"/></filter></defs><rect width="100%" height="100%" fill="#E9E5DF"/><g transform="translate({ox:.1} {oy:.1}) rotate({:.1}) scale({:.4})">"##,
        frame.tilt_deg, frame.scale
    );
    svg += &wrap.behind;

    for (b, image) in pictures(scene, library)? {
        svg += &flower_svg(&b, &image.png);
    }

    svg += &wrap.front;
    svg += "</g></svg>\n";
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use bouquet_core::form::Form;
    use bouquet_core::input::Shape;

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

    fn image(width: u32, height: u32, lean_deg: f64) -> AssetImage {
        AssetImage {
            png: vec![1, 2, 3],
            width,
            height,
            lean_deg,
        }
    }

    // ---- view_for ----

    fn library_with(flower: &str, views: &[View]) -> AssetLibrary {
        AssetLibrary::from_views(
            views
                .iter()
                .map(|&view| (flower, "red", view, vec![image(100, 100, 0.0)]))
                .collect(),
        )
    }

    #[test]
    fn side_pictures_are_used_whenever_the_flower_has_them() {
        for flower in ["carnation", "peony", "lisianthus", "hydrangea", "lily"] {
            let library = library_with(flower, &[View::Front, View::Angled]);
            for lean in [-40.0, 0.0, 40.0] {
                let p = placed(flower, Role::Main, 60.0, lean);
                assert_eq!(view_for(&p, 10, &library), View::Angled, "{flower} {lean}");
            }
        }
    }

    #[test]
    fn flat_flowers_in_the_middle_face_the_viewer() {
        // 거베라를 똑바로 세운 옆모습은 얇은 원반이라 꽃 얼굴이 보이지 않는다
        for flower in ["gerbera", "sunflower", "ranunculus", "rose"] {
            let library = library_with(flower, &[View::Front, View::Angled]);
            let view = |lean| view_for(&placed(flower, Role::Main, 60.0, lean), 10, &library);
            assert_eq!(view(5.0), View::Front, "{flower}");
            assert_eq!(view(-40.0), View::Angled, "{flower}");
            assert_eq!(view(40.0), View::Angled, "{flower}");
        }
    }

    #[test]
    fn a_single_rose_is_seen_from_the_side_but_a_single_gerbera_shows_its_face() {
        let view = |flower| {
            let library = library_with(flower, &[View::Front, View::Angled]);
            view_for(&placed(flower, Role::Main, 70.0, 0.0), 1, &library)
        };
        assert_eq!((view("rose"), view("gerbera")), (View::Angled, View::Front));
    }

    #[test]
    fn flowers_without_a_side_picture_use_the_front_one() {
        let library = library_with("freesia", &[View::Front]);
        let p = placed("freesia", Role::Main, 40.0, 40.0);
        assert_eq!(view_for(&p, 10, &library), View::Front);
    }

    // ---- place_flower ----

    // 그림 속 꽃이 원래 기운 각도와 돌린 각도를 더해, 실제로 어느 쪽으로 기울어 보이는가
    fn seen_lean(b: &FlowerBox, image: &AssetImage) -> f64 {
        let own = if b.mirrored {
            -image.lean_deg
        } else {
            image.lean_deg
        };
        own + b.rotation_deg
    }

    #[test]
    fn a_flower_ends_up_leaning_as_the_scene_says() {
        for own in [-40.0, 0.0, 25.0, 45.0] {
            for wanted in [-50.0, -10.0, 0.0, 30.0] {
                let picture = image(400, 500, own);
                let b = place_flower(
                    &placed("carnation", Role::Main, 60.0, wanted),
                    &picture,
                    View::Angled,
                );
                assert!(
                    (seen_lean(&b, &picture) - wanted).abs() < 1e-9,
                    "그림 {own}, 원하는 {wanted}: {b:?}"
                );
            }
        }
    }

    #[test]
    fn a_picture_facing_the_wrong_way_is_mirrored_instead_of_turned_far() {
        // 오른쪽을 보는 그림(+40)을 왼쪽(-40)으로 쓸 때 80도 돌리지 않고 뒤집는다
        let picture = image(400, 500, 40.0);
        let p = |lean| placed("carnation", Role::Main, 60.0, lean);
        let left = place_flower(&p(-40.0), &picture, View::Angled);
        assert!(left.mirrored && left.rotation_deg.abs() < 1e-9, "{left:?}");
        let right = place_flower(&p(40.0), &picture, View::Angled);
        assert!(
            !right.mirrored && right.rotation_deg.abs() < 1e-9,
            "{right:?}"
        );
    }

    #[test]
    fn faces_of_the_same_flower_are_turned_differently() {
        // 정면 그림은 꽃마다 두 장뿐이다. 둥근 얼굴은 어느 쪽으로 돌려도 자연스러워서, 자리마다 다르게 돌린다
        let turn = |x_mm: f64, y_mm: f64| {
            let p = PlacedFlower {
                x_mm,
                y_mm,
                ..placed("rose", Role::Main, 70.0, 0.0)
            };
            place_flower(&p, &image(500, 500, 0.0), View::Front).rotation_deg
        };
        let turns = [
            turn(0.0, 0.0),
            turn(57.3, 4.1),
            turn(-60.2, 9.9),
            turn(12.0, 61.4),
        ];
        for (i, a) in turns.iter().enumerate() {
            assert!((0.0..360.0).contains(a), "{turns:?}");
            for b in &turns[i + 1..] {
                assert!((a - b).abs() > 5.0, "{turns:?}");
            }
        }
    }

    #[test]
    fn sizes_follow_the_diameter_and_keep_the_picture_s_shape() {
        for (flower, role, view) in [
            ("rose", Role::Main, View::Front),
            ("rose", Role::Main, View::Angled),
            ("tulip", Role::Main, View::Front),
            ("stock", Role::Main, View::Front),
            ("freesia", Role::Main, View::Front),
            ("gypsophila", Role::Filler, View::Front),
            ("lagurus", Role::Greenery, View::Front),
        ] {
            let picture = image(300, 500, 0.0);
            let at = |d| place_flower(&placed(flower, role, d, 0.0), &picture, view);
            let (small, big) = (at(40.0), at(80.0));
            assert!(small.width > 0.0, "{flower}");
            assert!((big.width - small.width * 2.0).abs() < 1e-9, "{flower}");
            assert!(
                (small.height / small.width - 500.0 / 300.0).abs() < 1e-9,
                "{flower}"
            );
            assert_eq!((small.x, small.y), (10.0, -20.0));
        }
    }

    #[test]
    fn the_head_of_a_main_flower_covers_about_its_diameter() {
        // 배치는 지름만큼 자리를 잡는다. 그림이 그보다 훨씬 크거나 작으면 겹치거나 빈다
        for view in [View::Front, View::Angled] {
            let b = place_flower(
                &placed("rose", Role::Main, 70.0, 0.0),
                &image(500, 500, 0.0),
                view,
            );
            assert!((70.0..=95.0).contains(&b.width), "{view:?}: {}", b.width);
        }
    }

    #[test]
    fn greenery_grows_from_its_base() {
        // 라그라스 길이 80mm: 높이가 길이고, 밑동(아래 가운데)이 기준점이다
        let b = place_flower(
            &placed("lagurus", Role::Greenery, 80.0, 30.0),
            &image(100, 400, 0.0),
            View::Front,
        );
        assert_eq!((b.width, b.height), (20.0, 80.0));
        assert_eq!((b.anchor, b.rotation_deg), ((0.5, 1.0), 30.0));
    }

    #[test]
    fn look_tables_only_name_flowers_in_the_seed() {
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
        let tables = [SIDE_VIEW, SPIKE_FLOWERS, DISC_FLOWERS, ROUND_FLOWERS];
        for slug in tables.concat() {
            assert!(slugs.contains(&slug), "시드에 없는 꽃: {slug}");
        }
    }

    // ---- flower_svg ----

    fn sample_box() -> FlowerBox {
        FlowerBox {
            x: 42.0,
            y: 26.0,
            width: 100.0,
            height: 200.0,
            anchor: (0.5, 0.3),
            rotation_deg: 15.0,
            mirrored: false,
        }
    }

    #[test]
    fn flower_svg_moves_and_turns_around_the_anchor() {
        let svg = flower_svg(&sample_box(), &[1, 2, 3]);
        assert!(
            svg.contains(r#"transform="translate(42.0 26.0) rotate(15.0)""#),
            "{svg}"
        );
        // 기준점이 (0, 0)에 오도록 이미지를 옮긴다: x = -0.5×100, y = -0.3×200
        assert!(
            svg.contains(r#"x="-50.0" y="-60.0" width="100.0" height="200.0""#),
            "{svg}"
        );
    }

    #[test]
    fn a_mirrored_flower_is_flipped_before_it_is_turned() {
        let svg = flower_svg(
            &FlowerBox {
                mirrored: true,
                ..sample_box()
            },
            &[1, 2, 3],
        );
        assert!(
            svg.contains(r#"transform="translate(42.0 26.0) rotate(15.0) scale(-1 1)""#),
            "{svg}"
        );
    }

    #[test]
    fn flower_svg_embeds_the_png_as_base64() {
        let png = vec![137, 80, 78, 71, 0, 255];
        let svg = flower_svg(&sample_box(), &png);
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
        Scene {
            shape: Shape::Round,
            form: Form::Skirt,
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
            r#"class="back""#.to_string(),
            encoded(&fake_png(3, 1)),
            encoded(&fake_png(2, 1)),
            encoded(&fake_png(1, 1)),
            encoded(&fake_png(1, 2)),
            r#"class="front""#.to_string(),
        ]
        .iter()
        .map(|needle| {
            svg.find(needle.as_str())
                .unwrap_or_else(|| panic!("{needle} 없음"))
        })
        .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{positions:?}");
        assert_eq!(svg.matches("<image ").count(), 4, "꽃마다 그림 하나");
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
    fn is_a_canvas_sized_svg_placed_by_the_frame() {
        let scene = sample_scene();
        let svg = scene_svg(&scene, &library(), "#C8A27A").unwrap();
        assert!(svg.starts_with("<svg "), "{svg}");
        assert!(svg.contains(r#"width="800" height="1000" viewBox="0 0 800 1000""#));
        assert_eq!(svg.matches(r#"<filter id="shadow""#).count(), 1);
        let (x, y) = Frame::fit(&scene).origin;
        assert!(svg.contains(&format!(r#"<g transform="translate({x:.1} {y:.1})"#)));
        assert!(svg.trim_end().ends_with("</g></svg>"));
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
}

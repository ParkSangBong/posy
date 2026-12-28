//! 실제 꽃 재료로 시험 꽃다발들의 밑그림을 변형마다 그려 눈으로 확인한다.
//! 재료 이미지(assets/flowers/...)가 있는 컴퓨터에서만 돈다(재료 PNG는 git에 없다).
//!
//! 사용법: just guide [출력 폴더] [seed]  (기본: target/guide, seed 1)

use std::error::Error;
use std::path::PathBuf;

use bouquet_core::catalog::{Catalog, ColorSpec, FlowerSpec, Role};
use bouquet_core::form::forms_of;
use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
use bouquet_core::layout::layout_in;
use bouquet_core::rng::Rng;
use render::assets::AssetLibrary;
use render::png::svg_to_png;
use render::svg::scene_svg;

/// 크라프트 포장지 색 (시드 CSV wrappings.csv)
const KRAFT: &str = "#C8A27A";

// 시험 꽃다발. (꽃, 색, 송이 수)
// t1: 장미 10송이 + 안개꽃 + 유칼립투스 (사진화 송이 수 검증에 쓴 것)
const T1: &[(&str, &str, u16)] = &[
    ("rose", "light_pink", 4),
    ("rose", "hot_pink", 3),
    ("rose", "cream", 3),
    ("gypsophila", "white", 6),
    ("eucalyptus", "sage_green", 5),
];
// t2: 옆모습 꽃(튤립) + 장미
const T2: &[(&str, &str, u16)] = &[
    ("tulip", "yellow", 3),
    ("tulip", "white", 2),
    ("rose", "cream", 2),
    ("eucalyptus", "sage_green", 5),
];
// t3: 한 송이
const T3: &[(&str, &str, u16)] = &[("rose", "red", 1), ("eucalyptus", "sage_green", 3)];
// t4: 꽃대(스토크·델피니움)·가지(프리지아)·칼라처럼 생김새가 다른 재료
const T4: &[(&str, &str, u16)] = &[
    ("calla", "white", 2),
    ("stock", "lavender", 3),
    ("delphinium", "blue", 2),
    ("freesia", "yellow", 3),
    ("waxflower", "white", 4),
    ("ruscus", "deep_green", 3),
];

// 시드 CSV(flowers.csv)와 같은 역할·크기. 이 예제에 나오는 꽃·색만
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
            flower(
                "rose",
                Role::Main,
                70,
                &["light_pink", "hot_pink", "cream", "red"],
            ),
            flower("tulip", Role::Main, 50, &["yellow", "white"]),
            flower("calla", Role::Main, 60, &["white"]),
            flower("stock", Role::Main, 40, &["lavender"]),
            flower("delphinium", Role::Main, 40, &["blue"]),
            flower("freesia", Role::Main, 40, &["yellow"]),
            flower("gypsophila", Role::Filler, 45, &["white"]),
            flower("waxflower", Role::Filler, 40, &["white"]),
            flower("eucalyptus", Role::Greenery, 90, &["sage_green"]),
            flower("ruscus", Role::Greenery, 80, &["deep_green"]),
        ],
        wrappings: vec!["kraft".into()],
        sizes: vec![],
        prices: vec![],
    }
}

fn bouquet(shape: Shape, items: &[(&str, &str, u16)]) -> BouquetInput {
    BouquetInput {
        shape,
        size: if shape == Shape::Single {
            None
        } else {
            Some(Size::M)
        },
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

// Box<dyn Error>: 종류가 다른 에러(RenderError, io::Error, 숫자 변환 에러)를 한 가지로 돌려준다.
// 예제·도구처럼 에러를 출력만 하고 끝낼 때 편하다
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().unwrap_or_else(|| "target/guide".into()));
    let seed: u64 = args.next().map(|s| s.parse()).transpose()?.unwrap_or(1);

    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let library = AssetLibrary::load(&assets)?;
    std::fs::create_dir_all(&out)?;

    let cases = [
        ("t1", T1, Shape::Round),
        ("t1", T1, Shape::OneSide),
        ("t1", T1, Shape::Natural),
        ("t2", T2, Shape::Round),
        ("t2", T2, Shape::OneSide),
        ("t2", T2, Shape::Natural),
        ("t3", T3, Shape::Single),
        ("t4", T4, Shape::Round),
    ];
    for (name, items, shape) in cases {
        for &form in forms_of(shape) {
            let input = bouquet(shape, items);
            let scene = layout_in(form, &input, &catalog(), &mut Rng::new(seed));
            let svg = scene_svg(&scene, &library, KRAFT)?;
            let png = svg_to_png(&svg)?;
            let file = out.join(format!("{name}-{form:?}-seed{seed}.png").to_lowercase());
            std::fs::write(&file, png)?;
            std::fs::write(file.with_extension("svg"), svg)?;
            println!("{} ({}개)", file.display(), scene.flowers.len());
        }
    }
    Ok(())
}

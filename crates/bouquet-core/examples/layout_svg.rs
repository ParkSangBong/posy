//! 레이아웃을 눈으로 확인하는 디버그 그림. 꽃은 색 원, 잎은 길쭉한 타원으로 그린다.
//! 실제 밑그림(사진 합성)은 Phase 4의 render가 만든다.
//!
//! 사용법: cargo run -p bouquet-core --example layout_svg -- [출력 파일] [seed]
//! (기본: target/layout-debug.svg, seed 1)

use std::fmt::Write as _;

use bouquet_core::catalog::{Catalog, ColorSpec, FlowerSpec, Role};
use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
use bouquet_core::layout::{Region, Scene, layout, score};

// 시드 CSV와 같은 크기·색 (디버그용으로 필요한 것만)
const COLORS: &[(&str, &str)] = &[
    ("light_pink", "#F4C2CF"),
    ("hot_pink", "#E0457B"),
    ("cream", "#F3E6C8"),
    ("red", "#C8102E"),
    ("yellow", "#F6D13A"),
    ("white", "#F7F4EE"),
    ("sage_green", "#9DB4A0"),
];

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
            flower("gypsophila", Role::Filler, 45, &["white"]),
            flower("eucalyptus", Role::Greenery, 90, &["sage_green"]),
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

// AI 테스트에 썼던 t1/t2/t3 시안과 같은 구성
const T1: &[(&str, &str, u16)] = &[
    ("rose", "light_pink", 4),
    ("rose", "hot_pink", 3),
    ("rose", "cream", 3),
    ("gypsophila", "white", 6),
    ("eucalyptus", "sage_green", 5),
];
const T2: &[(&str, &str, u16)] = &[
    ("tulip", "yellow", 3),
    ("tulip", "white", 2),
    ("rose", "cream", 2),
    ("eucalyptus", "sage_green", 5),
];
const T3: &[(&str, &str, u16)] = &[("rose", "red", 1), ("eucalyptus", "sage_green", 3)];

const CELL: f64 = 420.0; // 칸 하나의 크기(mm 단위 그대로)

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args
        .next()
        .unwrap_or_else(|| "target/layout-debug.svg".into());
    let seed: u64 = args
        .next()
        .map(|s| s.parse().expect("seed는 숫자"))
        .unwrap_or(1);

    let rows = [
        (
            "t1 장미 10 + 안개꽃 6 + 잎 5",
            T1,
            vec![Shape::Round, Shape::OneSide, Shape::Natural],
        ),
        (
            "t2 튤립 5 + 장미 2 + 잎 5",
            T2,
            vec![Shape::Round, Shape::OneSide, Shape::Natural],
        ),
        ("t3 장미 1 + 잎 3", T3, vec![Shape::Single]),
    ];

    let mut svg = String::new();
    let (w, h) = (CELL * 3.0, CELL * rows.len() as f64);
    writeln!(
        svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="sans-serif">"##
    )
    .unwrap();
    writeln!(
        svg,
        r##"<rect width="100%" height="100%" fill="#FBF8F4"/>"##
    )
    .unwrap();

    for (row, (title, items, shapes)) in rows.iter().enumerate() {
        for (col, &shape) in shapes.iter().enumerate() {
            let scene = layout(&bouquet(shape, items), &catalog(), seed);
            let s = score(&scene);
            let (cx, cy) = (CELL * (col as f64 + 0.5), CELL * (row as f64 + 0.55));
            writeln!(svg, r#"<g transform="translate({cx:.1} {cy:.1})">"#).unwrap();
            draw_region(&mut svg, &scene.region);
            draw_scene(&mut svg, &scene);
            writeln!(svg, "</g>").unwrap();
            let label = format!(
                "{title} · {shape:?} · 점수 {:.2} (빈틈 {:.2} 겹침 {:.2} 분산 {:.2} 균형 {:.2} 가시 {:.2})",
                s.total, s.coverage, s.overlap, s.spread, s.balance, s.min_visibility
            );
            writeln!(
                svg,
                r##"<text x="{:.1}" y="{:.1}" font-size="9" text-anchor="middle" fill="#555">{label}</text>"##,
                cx,
                CELL * row as f64 + 16.0
            )
            .unwrap();
        }
    }
    writeln!(svg, "</svg>").unwrap();

    std::fs::write(&out, svg).expect("SVG 파일 쓰기");
    println!("{out} (seed {seed})");
}

fn draw_region(svg: &mut String, region: &Region) {
    let style = r##"fill="none" stroke="#C9BFB4" stroke-dasharray="4 4""##;
    match *region {
        Region::Ellipse { rx, ry } => {
            writeln!(svg, r#"<ellipse rx="{rx:.1}" ry="{ry:.1}" {style}/>"#).unwrap()
        }
        Region::Triangle { a, b, c } => writeln!(
            svg,
            r#"<polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" {style}/>"#,
            a.0, a.1, b.0, b.1, c.0, c.1
        )
        .unwrap(),
    }
}

fn draw_scene(svg: &mut String, scene: &Scene) {
    for f in &scene.flowers {
        let fill = COLORS
            .iter()
            .find(|(slug, _)| *slug == f.color)
            .map_or("#999999", |(_, hex)| hex);
        let (x, y, r) = (f.x_mm, f.y_mm, f.diameter_mm / 2.0);
        match f.role {
            // 잎: 밑동에서 회전 방향으로 뻗은 길쭉한 타원
            Role::Greenery => writeln!(
                svg,
                r##"<ellipse cx="0" cy="{:.1}" rx="{:.1}" ry="{r:.1}" fill="{fill}" stroke="#6F8A73" transform="translate({x:.1} {y:.1}) rotate({:.1})"/>"##,
                -r,
                r * 0.28,
                f.rotation_deg
            )
            .unwrap(),
            // 필러: 반투명한 점 무리
            Role::Filler => writeln!(
                svg,
                r##"<circle cx="{x:.1}" cy="{y:.1}" r="{r:.1}" fill="{fill}" fill-opacity="0.75" stroke="#D8D2C8" stroke-dasharray="2 2"/>"##
            )
            .unwrap(),
            // 주인공 꽃: 진한 테두리 원 + 회전 표시선
            Role::Main => writeln!(
                svg,
                r##"<g transform="translate({x:.1} {y:.1}) rotate({:.1})"><circle r="{r:.1}" fill="{fill}" stroke="#5A4A42" stroke-width="1.5"/><line y1="0" y2="{:.1}" stroke="#5A4A42" stroke-width="1"/></g>"##,
                f.rotation_deg,
                -r * 0.6
            )
            .unwrap(),
        }
    }
}

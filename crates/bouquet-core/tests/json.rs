//! API가 주고받는 JSON 모양. 웹이 보내는 입력, 검사 결과, DB에 저장하는 장면.
//! 값 문자열은 카탈로그 API와 같은 소문자 snake_case다(웹이 카탈로그의 코드를 그대로 쓴다).

use bouquet_core::catalog::{Culture, Role};
use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
use bouquet_core::layout::{PlacedFlower, Region, Scene};
use bouquet_core::validate::{Report, ValidationError, Warning};
use serde_json::json;

fn rose_input(shape: Shape, size: Option<Size>) -> BouquetInput {
    BouquetInput {
        shape,
        size,
        wrapping: "kraft".into(),
        items: vec![ItemInput {
            flower: "rose".into(),
            color: "red".into(),
            stems: 3,
        }],
    }
}

#[test]
fn input_reads_the_json_the_web_sends() {
    let input: BouquetInput = serde_json::from_value(json!({
        "shape": "one_side",
        "size": "m",
        "wrapping": "kraft",
        "items": [{ "flower": "rose", "color": "red", "stems": 3 }]
    }))
    .unwrap();
    assert_eq!(input, rose_input(Shape::OneSide, Some(Size::M)));

    // 한 송이는 크기가 없다
    let single: BouquetInput = serde_json::from_value(json!({
        "shape": "single", "size": null, "wrapping": "kraft",
        "items": [{ "flower": "rose", "color": "red", "stems": 3 }]
    }))
    .unwrap();
    assert_eq!(single, rose_input(Shape::Single, None));
}

#[test]
fn input_writes_the_same_json_it_reads() {
    // DB에 저장한 입력을 다시 읽어도 같아야 한다
    for input in [
        rose_input(Shape::Round, Some(Size::S)),
        rose_input(Shape::Natural, Some(Size::L)),
        rose_input(Shape::Single, None),
    ] {
        let json = serde_json::to_value(&input).unwrap();
        assert_eq!(serde_json::from_value::<BouquetInput>(json).unwrap(), input);
    }
    assert_eq!(
        serde_json::to_value(rose_input(Shape::OneSide, Some(Size::M))).unwrap(),
        json!({
            "shape": "one_side", "size": "m", "wrapping": "kraft",
            "items": [{ "flower": "rose", "color": "red", "stems": 3 }]
        })
    );
}

#[test]
fn malformed_input_is_rejected() {
    let cases = [
        // 없는 모양
        json!({ "shape": "heart", "size": "m", "wrapping": "kraft", "items": [] }),
        // 크기는 소문자
        json!({ "shape": "round", "size": "M", "wrapping": "kraft", "items": [] }),
        // 음수 송이
        json!({ "shape": "round", "size": "m", "wrapping": "kraft",
                "items": [{ "flower": "rose", "color": "red", "stems": -1 }] }),
        // 빠진 필드
        json!({ "shape": "round", "size": "m", "items": [] }),
        // 모르는 필드 (웹의 오타를 조용히 넘기지 않는다)
        json!({ "shape": "round", "size": "m", "wrapping": "kraft", "items": [], "price": 1 }),
        json!({ "shape": "round", "size": "m", "wrapping": "kraft",
                "items": [{ "flower": "rose", "color": "red", "stems": 1, "colour": "x" }] }),
    ];
    for case in cases {
        assert!(
            serde_json::from_value::<BouquetInput>(case.clone()).is_err(),
            "{case}"
        );
    }
}

#[test]
fn report_tags_each_error_and_warning_by_kind() {
    let report = Report {
        errors: vec![
            ValidationError::NoItems,
            ValidationError::UnknownColor {
                flower: "rose".into(),
                color: "blue".into(),
            },
            ValidationError::StemTotalAboveMax { max: 30, got: 31 },
            ValidationError::LeavesAboveMax { max: 50, got: 51 },
        ],
        warnings: vec![
            Warning::OffSeason {
                flower: "tulip".into(),
            },
            Warning::CautionMeaning {
                flower: "rose".into(),
                color: Some("yellow".into()),
                culture: Culture::Kr,
            },
        ],
    };
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        json!({
            "errors": [
                { "kind": "no_items" },
                { "kind": "unknown_color", "flower": "rose", "color": "blue" },
                { "kind": "stem_total_above_max", "max": 30, "got": 31 },
                { "kind": "leaves_above_max", "max": 50, "got": 51 }
            ],
            "warnings": [
                { "kind": "off_season", "flower": "tulip" },
                { "kind": "caution_meaning", "flower": "rose", "color": "yellow", "culture": "kr" }
            ]
        })
    );
}

#[test]
fn scene_is_stored_with_its_region_and_flowers() {
    let scene = Scene {
        shape: Shape::OneSide,
        region: Region::Triangle {
            a: (0.0, -100.0),
            b: (-80.0, 60.0),
            c: (80.0, 60.0),
        },
        wrapping: "kraft".into(),
        flowers: vec![PlacedFlower {
            flower: "rose".into(),
            color: "red".into(),
            role: Role::Main,
            x_mm: 1.5,
            y_mm: -2.0,
            diameter_mm: 70.0,
            rotation_deg: 10.0,
        }],
    };
    assert_eq!(
        serde_json::to_value(&scene).unwrap(),
        json!({
            "shape": "one_side",
            "region": { "kind": "triangle", "a": [0.0, -100.0], "b": [-80.0, 60.0], "c": [80.0, 60.0] },
            "wrapping": "kraft",
            "flowers": [{
                "flower": "rose", "color": "red", "role": "main",
                "x_mm": 1.5, "y_mm": -2.0, "diameter_mm": 70.0, "rotation_deg": 10.0
            }]
        })
    );
    let round = serde_json::to_value(Region::Ellipse { rx: 90.0, ry: 70.0 }).unwrap();
    assert_eq!(round, json!({ "kind": "ellipse", "rx": 90.0, "ry": 70.0 }));
}

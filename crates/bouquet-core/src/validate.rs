//! 입력 유효성 검사. 에러는 꽃다발을 만들 수 없는 경우, 경고는 만들 수 있지만 알려 줄 경우다.
//! 문장은 웹이 만들고, 여기서는 종류와 값만 돌려준다.

use std::collections::HashSet;

use serde::Serialize;
use ts_rs::TS;

use crate::catalog::{Catalog, Culture, Role, SizeCode};
use crate::input::{BouquetInput, Shape, Size};

// tag = "kind": 어떤 종류인지를 "kind" 필드에 적고 값은 같은 객체에 펼친다.
// 예: UnknownColor { flower, color } → {"kind": "unknown_color", "flower": .., "color": ..}
// (TS의 판별 유니온과 같은 모양이라 웹이 kind로 나눠 문장을 만든다)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ValidationError {
    /// 꽃을 하나도 고르지 않았다
    NoItems,
    UnknownFlower {
        flower: String,
    },
    /// 꽃은 있지만 그 꽃에 없는 색이다
    UnknownColor {
        flower: String,
        color: String,
    },
    UnknownWrapping {
        wrapping: String,
    },
    ZeroStems {
        flower: String,
        color: String,
    },
    /// 같은 꽃 + 색이 두 줄 이상이다
    DuplicateItem {
        flower: String,
        color: String,
    },
    /// 한 송이가 아닌 모양인데 크기를 고르지 않았다
    SizeRequired,
    /// 한 송이 모양은 크기를 고르지 않는다
    SizeNotAllowedForSingle,
    /// 송이 수(잎 제외)가 크기의 절대 범위보다 적다
    StemTotalBelowMin {
        min: u16,
        got: u16,
    },
    StemTotalAboveMax {
        max: u16,
        got: u16,
    },
    /// 잎 소재(송이 수에 세지 않는다)가 모두 합쳐 이만큼보다 많다
    LeavesAboveMax {
        max: u16,
        got: u16,
    },
}

/// 꽃다발은 만들 수 있지만 사용자에게 알려 줄 것
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Warning {
    /// 송이 수(잎 제외)가 권장 범위보다 적다
    StemTotalBelowRecommended {
        min: u16,
        got: u16,
    },
    StemTotalAboveRecommended {
        max: u16,
        got: u16,
    },
    /// 지금 달에 구하기 어려운 꽃. 꽃집에 따라 없거나 비쌀 수 있다
    OffSeason {
        flower: String,
    },
    /// 선물할 때 조심해야 하는 꽃말이 있다. color가 None이면 꽃 전체의 꽃말
    CautionMeaning {
        flower: String,
        color: Option<String>,
        culture: Culture,
    },
}

/// 카탈로그에 없는 꽃·색·포장지, 0송이, 중복 줄을 찾는다.
/// 첫 에러에서 멈추지 않고 찾은 에러를 모두 돌려준다(사용자가 한 번에 고칠 수 있게).
pub fn check_known_items(input: &BouquetInput, catalog: &Catalog) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    if input.items.is_empty() {
        errors.push(ValidationError::NoItems);
    }

    // 이미 본 (꽃, 색) 쌍. HashSet은 중복 없는 모음이다
    let mut seen = HashSet::new();
    for item in &input.items {
        // find(): 조건에 맞는 첫 항목을 Option으로 돌려준다 (JS의 Array.find와 같고, 없으면 None)
        let Some(flower) = catalog.flowers.iter().find(|f| f.slug == item.flower) else {
            // let-else: 패턴이 안 맞으면(None이면) else 블록을 실행하고 빠져나간다
            errors.push(ValidationError::UnknownFlower {
                flower: item.flower.clone(),
            });
            continue;
        };
        if !flower.colors.iter().any(|c| c.slug == item.color) {
            errors.push(ValidationError::UnknownColor {
                flower: item.flower.clone(),
                color: item.color.clone(),
            });
        }
        if item.stems == 0 {
            errors.push(ValidationError::ZeroStems {
                flower: item.flower.clone(),
                color: item.color.clone(),
            });
        }
        // insert()는 이미 있던 값이면 false를 돌려준다
        if !seen.insert((&item.flower, &item.color)) {
            errors.push(ValidationError::DuplicateItem {
                flower: item.flower.clone(),
                color: item.color.clone(),
            });
        }
    }

    if !catalog.wrappings.contains(&input.wrapping) {
        errors.push(ValidationError::UnknownWrapping {
            wrapping: input.wrapping.clone(),
        });
    }
    errors
}

/// 모양·크기 조합을 확인하고, 송이 수(주인공 꽃 + 필러, 잎 제외)를 크기의 범위와 비교한다.
/// 꽃집에서 "장미 10송이"라고 할 때 잎은 세지 않기 때문이다. 잎은 가장 큰 크기의 최대 송이 수까지만 받는다.
/// 결과: 절대 범위 밖이면 에러, 권장 범위 밖이면 경고(Some), 괜찮으면 None.
pub fn check_stem_total(
    input: &BouquetInput,
    catalog: &Catalog,
) -> Result<Option<Warning>, ValidationError> {
    // match로 (모양, 크기) 조합을 모두 따진다. 빠진 조합이 있으면 컴파일 에러가 난다
    let code = match (input.shape, input.size) {
        (Shape::Single, None) => SizeCode::Single,
        (Shape::Single, Some(_)) => return Err(ValidationError::SizeNotAllowedForSingle),
        (_, None) => return Err(ValidationError::SizeRequired),
        (_, Some(Size::S)) => SizeCode::S,
        (_, Some(Size::M)) => SizeCode::M,
        (_, Some(Size::L)) => SizeCode::L,
    };
    // 시드 품질 테스트가 네 가지 크기가 모두 있음을 보장한다
    let spec = catalog
        .sizes
        .iter()
        .find(|s| s.code == code)
        .expect("카탈로그에 모든 크기의 송이 수 범위가 있어야 한다");

    // 꽃(주인공 꽃 + 필러)이나 잎의 줄기 수 합
    let count = |leaves: bool| {
        input
            .items
            .iter()
            // filter_map: Some만 남기고 None은 버린다. 없는 꽃(?로 None)은 세지 않는다
            .filter_map(|item| {
                let flower = catalog.flowers.iter().find(|f| f.slug == item.flower)?;
                ((flower.role == Role::Greenery) == leaves).then_some(item.stems)
            })
            // 아주 큰 입력에서 u16 범위를 넘으면 패닉 대신 최댓값에 멈춘다(그래도 최대 초과 에러가 난다)
            .fold(0u16, |total, stems| total.saturating_add(stems))
    };
    let got = count(false);

    if got < spec.stems_hard_min {
        return Err(ValidationError::StemTotalBelowMin {
            min: spec.stems_hard_min,
            got,
        });
    }
    if got > spec.stems_hard_max {
        return Err(ValidationError::StemTotalAboveMax {
            max: spec.stems_hard_max,
            got,
        });
    }
    // 잎은 위에서 세지 않으니 따로 막는다. 막지 않으면 몇만 줄기를 그리느라 서버가 멈춘다
    let leaves = count(true);
    let most = catalog.sizes.iter().map(|s| s.stems_hard_max).max();
    if let Some(max) = most.filter(|max| leaves > *max) {
        return Err(ValidationError::LeavesAboveMax { max, got: leaves });
    }
    if got < spec.stems_recommended_min {
        return Ok(Some(Warning::StemTotalBelowRecommended {
            min: spec.stems_recommended_min,
            got,
        }));
    }
    if got > spec.stems_recommended_max {
        return Ok(Some(Warning::StemTotalAboveRecommended {
            max: spec.stems_recommended_max,
            got,
        }));
    }
    Ok(None)
}

/// 지금 달(`month`, 1~12)에 구하기 어려운 꽃을 경고한다.
/// 같은 꽃을 여러 색으로 골라도 꽃 하나에 경고 하나만 낸다.
pub fn check_season(input: &BouquetInput, catalog: &Catalog, month: u8) -> Vec<Warning> {
    let mut warned = HashSet::new();
    let mut warnings = Vec::new();
    for item in &input.items {
        // 없는 꽃은 check_known_items가 에러로 알리므로 건너뛴다
        let Some(flower) = catalog.flowers.iter().find(|f| f.slug == item.flower) else {
            continue;
        };
        // 달 목록에 들어 있는지만 보면 되므로 11~2월처럼 해를 넘는 시즌도 따로 처리할 필요가 없다
        if !flower.available_months.contains(&month) && warned.insert(&flower.slug) {
            warnings.push(Warning::OffSeason {
                flower: flower.slug.clone(),
            });
        }
    }
    warnings
}

/// 주의 꽃말(이별, 질투 등)이 있는 꽃·색을 경고한다. 문화권마다 따로 알리고,
/// 어떤 문화권을 보여 줄지는 웹이 정한다. 꽃 전체의 주의 꽃말은 색이 여러 개여도 한 번만 낸다.
pub fn check_caution(input: &BouquetInput, catalog: &Catalog) -> Vec<Warning> {
    // 이미 낸 경고. (꽃, 색, 문화권)으로 기억하고, 꽃 전체 경고는 색을 None으로 둔다.
    // 안에 담는 &str은 catalog를 빌린 것이라, catalog가 살아 있는 동안만 쓸 수 있다
    let mut warned: HashSet<(&str, Option<&str>, Culture)> = HashSet::new();
    let mut warnings = Vec::new();

    for item in &input.items {
        let Some(flower) = catalog.flowers.iter().find(|f| f.slug == item.flower) else {
            continue;
        };
        for &culture in &flower.caution_in {
            if warned.insert((&flower.slug, None, culture)) {
                warnings.push(Warning::CautionMeaning {
                    flower: flower.slug.clone(),
                    color: None,
                    culture,
                });
            }
        }
        let Some(color) = flower.colors.iter().find(|c| c.slug == item.color) else {
            continue;
        };
        for &culture in &color.caution_in {
            if warned.insert((&flower.slug, Some(&color.slug), culture)) {
                warnings.push(Warning::CautionMeaning {
                    flower: flower.slug.clone(),
                    color: Some(color.slug.clone()),
                    culture,
                });
            }
        }
    }
    warnings
}

/// 검사 결과. errors가 비어 있어야 꽃다발을 만들 수 있다. warnings는 보여 주기만 한다
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS)]
#[ts(export)]
pub struct Report {
    pub errors: Vec<ValidationError>,
    pub warnings: Vec<Warning>,
}

/// 모든 검사를 실행해 에러와 경고를 모은다. 에러가 있어도 경고는 함께 돌려준다
/// (사용자가 고칠 때 한 번에 모두 볼 수 있게).
pub fn validate(input: &BouquetInput, catalog: &Catalog, month: u8) -> Report {
    let mut report = Report {
        errors: check_known_items(input, catalog),
        warnings: Vec::new(),
    };
    match check_stem_total(input, catalog) {
        Err(error) => report.errors.push(error),
        Ok(Some(warning)) => report.warnings.push(warning),
        Ok(None) => {}
    }
    // extend: 다른 목록의 항목을 모두 뒤에 붙인다 (JS의 push(...items))
    report.warnings.extend(check_season(input, catalog, month));
    report.warnings.extend(check_caution(input, catalog));
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{ColorSpec, Culture, FlowerSpec, Role, SizeCode, SizeSpec};
    use crate::input::{ItemInput, Shape, Size};
    use ValidationError::*;

    fn flower(slug: &str, role: Role, colors: &[&str]) -> FlowerSpec {
        FlowerSpec {
            slug: slug.into(),
            role,
            head_size_mm: 50,
            available_months: (1..=12).collect(),
            colors: colors
                .iter()
                .map(|c| ColorSpec {
                    slug: c.to_string(),
                    caution_in: vec![],
                })
                .collect(),
            caution_in: vec![],
        }
    }

    fn catalog() -> Catalog {
        Catalog {
            flowers: vec![
                flower("rose", Role::Main, &["red", "light_pink"]),
                flower("gypsophila", Role::Filler, &["white"]),
                flower("eucalyptus", Role::Greenery, &["sage_green"]),
                // 해를 넘는 시즌 (12월~4월)
                FlowerSpec {
                    available_months: vec![12, 1, 2, 3, 4],
                    ..flower("tulip", Role::Main, &["red", "yellow"])
                },
                // 여름 (6월~9월)
                FlowerSpec {
                    available_months: vec![6, 7, 8, 9],
                    ..flower("sunflower", Role::Main, &["yellow"])
                },
            ],
            wrappings: vec!["kraft".into()],
            sizes: vec![
                size(SizeCode::Single, 1, 1, 1, 3),
                size(SizeCode::M, 8, 11, 20, 30),
            ],
            prices: vec![],
        }
    }

    fn size(code: SizeCode, hard_min: u16, rec_min: u16, rec_max: u16, hard_max: u16) -> SizeSpec {
        SizeSpec {
            code,
            stems_hard_min: hard_min,
            stems_recommended_min: rec_min,
            stems_recommended_max: rec_max,
            stems_hard_max: hard_max,
        }
    }

    fn item(flower: &str, color: &str, stems: u16) -> ItemInput {
        ItemInput {
            flower: flower.into(),
            color: color.into(),
            stems,
        }
    }

    // 모든 검사를 통과하는 기준 입력
    fn valid() -> BouquetInput {
        BouquetInput {
            shape: Shape::Round,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items: vec![
                item("rose", "red", 5),
                item("rose", "light_pink", 5),
                item("gypsophila", "white", 6),
                item("eucalyptus", "sage_green", 3),
            ],
        }
    }

    #[test]
    fn valid_input_has_no_errors() {
        assert_eq!(check_known_items(&valid(), &catalog()), vec![]);
    }

    #[test]
    fn rejects_no_items() {
        let input = BouquetInput {
            items: vec![],
            ..valid()
        };
        assert_eq!(check_known_items(&input, &catalog()), vec![NoItems]);
    }

    #[test]
    fn rejects_unknown_flower_without_also_reporting_its_color() {
        // 꽃이 없으면 색 에러는 의미가 없으니 꽃 에러 하나만 낸다
        let input = BouquetInput {
            items: vec![item("cactus", "green", 1)],
            ..valid()
        };
        assert_eq!(
            check_known_items(&input, &catalog()),
            vec![UnknownFlower {
                flower: "cactus".into()
            }]
        );
    }

    #[test]
    fn rejects_color_the_flower_does_not_have() {
        let input = BouquetInput {
            items: vec![item("rose", "blue", 3)],
            ..valid()
        };
        assert_eq!(
            check_known_items(&input, &catalog()),
            vec![UnknownColor {
                flower: "rose".into(),
                color: "blue".into()
            }]
        );
    }

    #[test]
    fn rejects_unknown_wrapping() {
        let input = BouquetInput {
            wrapping: "gold".into(),
            ..valid()
        };
        assert_eq!(
            check_known_items(&input, &catalog()),
            vec![UnknownWrapping {
                wrapping: "gold".into()
            }]
        );
    }

    #[test]
    fn rejects_zero_stems() {
        let input = BouquetInput {
            items: vec![item("rose", "red", 0)],
            ..valid()
        };
        assert_eq!(
            check_known_items(&input, &catalog()),
            vec![ZeroStems {
                flower: "rose".into(),
                color: "red".into()
            }]
        );
    }

    #[test]
    fn rejects_same_flower_and_color_twice_but_allows_other_colors() {
        let input = BouquetInput {
            items: vec![
                item("rose", "red", 3),
                item("rose", "light_pink", 3),
                item("rose", "red", 2),
            ],
            ..valid()
        };
        assert_eq!(
            check_known_items(&input, &catalog()),
            vec![DuplicateItem {
                flower: "rose".into(),
                color: "red".into()
            }]
        );
    }

    #[test]
    fn reports_every_error_in_input_order_then_wrapping() {
        let input = BouquetInput {
            wrapping: "gold".into(),
            items: vec![item("cactus", "green", 1), item("rose", "red", 0)],
            ..valid()
        };
        assert_eq!(
            check_known_items(&input, &catalog()),
            vec![
                UnknownFlower {
                    flower: "cactus".into()
                },
                ZeroStems {
                    flower: "rose".into(),
                    color: "red".into()
                },
                UnknownWrapping {
                    wrapping: "gold".into()
                },
            ]
        );
    }

    // ---- check_stem_total ----

    // 빨간 장미 n송이만 담은 입력
    fn roses(shape: Shape, size: Option<Size>, n: u16) -> BouquetInput {
        BouquetInput {
            shape,
            size,
            items: vec![item("rose", "red", n)],
            ..valid()
        }
    }

    #[test]
    fn leaves_have_a_limit_of_their_own() {
        // 잎은 송이 수에 세지 않아서 몇만 줄기를 보내도 통과했다. 그런 요청 하나를 그리느라 서버가 멈출 수 있었다
        let with_leaves = |leaves: &[u16]| BouquetInput {
            items: std::iter::once(item("rose", "red", 12))
                .chain(leaves.iter().map(|n| item("eucalyptus", "sage_green", *n)))
                .collect(),
            ..valid()
        };
        let above = |got| Err(LeavesAboveMax { max: 30, got });
        // 가장 큰 크기(시험용 카탈로그에서는 M)의 최대 송이 수와 같다
        for (leaves, expected) in [
            (&[30][..], Ok(None)),
            (&[31], above(31)),
            (&[20, 11], above(31)),
            (&[u16::MAX, u16::MAX], above(u16::MAX)),
        ] {
            let got = check_stem_total(&with_leaves(leaves), &catalog());
            assert_eq!(got, expected, "{leaves:?}");
        }
    }

    #[test]
    fn counts_main_and_filler_but_not_greenery() {
        // 장미 6 + 안개꽃 1 = 7송이 (유칼립투스 5는 세지 않는다). 잎까지 세면 12라 통과했을 것이다
        let input = BouquetInput {
            items: vec![
                item("rose", "red", 6),
                item("gypsophila", "white", 1),
                item("eucalyptus", "sage_green", 5),
            ],
            ..valid()
        };
        assert_eq!(
            check_stem_total(&input, &catalog()),
            Err(StemTotalBelowMin { min: 8, got: 7 })
        );
    }

    #[test]
    fn checks_every_boundary_of_the_m_size() {
        // M: 절대 8~30, 권장 11~20
        use Warning::*;
        let m = Some(Size::M);
        let cases = [
            (7, Err(StemTotalBelowMin { min: 8, got: 7 })),
            (8, Ok(Some(StemTotalBelowRecommended { min: 11, got: 8 }))),
            (10, Ok(Some(StemTotalBelowRecommended { min: 11, got: 10 }))),
            (11, Ok(None)),
            (20, Ok(None)),
            (21, Ok(Some(StemTotalAboveRecommended { max: 20, got: 21 }))),
            (30, Ok(Some(StemTotalAboveRecommended { max: 20, got: 30 }))),
            (31, Err(StemTotalAboveMax { max: 30, got: 31 })),
        ];
        for (n, expected) in cases {
            assert_eq!(
                check_stem_total(&roses(Shape::Round, m, n), &catalog()),
                expected,
                "{n}송이"
            );
        }
    }

    #[test]
    fn single_shape_uses_the_single_range() {
        // SINGLE: 절대 1~3, 권장 1
        use Warning::*;
        let catalog = catalog();
        assert_eq!(
            check_stem_total(&roses(Shape::Single, None, 1), &catalog),
            Ok(None)
        );
        assert_eq!(
            check_stem_total(&roses(Shape::Single, None, 2), &catalog),
            Ok(Some(StemTotalAboveRecommended { max: 1, got: 2 }))
        );
        assert_eq!(
            check_stem_total(&roses(Shape::Single, None, 4), &catalog),
            Err(StemTotalAboveMax { max: 3, got: 4 })
        );
    }

    #[test]
    fn single_shape_must_not_have_a_size() {
        assert_eq!(
            check_stem_total(&roses(Shape::Single, Some(Size::M), 1), &catalog()),
            Err(SizeNotAllowedForSingle)
        );
    }

    #[test]
    fn other_shapes_need_a_size() {
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            assert_eq!(
                check_stem_total(&roses(shape, None, 15), &catalog()),
                Err(SizeRequired),
                "{shape:?}"
            );
        }
    }

    // ---- check_season ----

    fn with_items(items: Vec<ItemInput>) -> BouquetInput {
        BouquetInput { items, ..valid() }
    }

    fn off_season(flower: &str) -> Warning {
        Warning::OffSeason {
            flower: flower.into(),
        }
    }

    #[test]
    fn in_season_flower_has_no_warning() {
        let input = with_items(vec![item("tulip", "red", 5)]);
        assert_eq!(check_season(&input, &catalog(), 2), vec![]);
    }

    #[test]
    fn checks_both_edges_of_a_season_that_wraps_the_year() {
        // 튤립 12월~4월: 12월과 4월은 시즌, 11월과 5월은 비수기
        let input = with_items(vec![item("tulip", "red", 5)]);
        for (month, expected) in [
            (11, vec![off_season("tulip")]),
            (12, vec![]),
            (4, vec![]),
            (5, vec![off_season("tulip")]),
        ] {
            assert_eq!(
                check_season(&input, &catalog(), month),
                expected,
                "{month}월"
            );
        }
    }

    #[test]
    fn all_year_flower_never_warns() {
        let input = with_items(vec![item("rose", "red", 5)]);
        for month in 1..=12 {
            assert_eq!(check_season(&input, &catalog(), month), vec![], "{month}월");
        }
    }

    #[test]
    fn warns_once_per_flower_even_with_several_colors() {
        let input = with_items(vec![item("tulip", "red", 3), item("tulip", "yellow", 3)]);
        assert_eq!(
            check_season(&input, &catalog(), 7),
            vec![off_season("tulip")]
        );
    }

    #[test]
    fn warns_for_each_off_season_flower_in_input_order() {
        // 1월: 해바라기는 비수기, 튤립은 시즌, 장미는 연중
        let input = with_items(vec![
            item("sunflower", "yellow", 3),
            item("tulip", "red", 3),
            item("rose", "red", 3),
        ]);
        assert_eq!(
            check_season(&input, &catalog(), 1),
            vec![off_season("sunflower")]
        );
        // 8월: 튤립만 비수기
        assert_eq!(
            check_season(&input, &catalog(), 8),
            vec![off_season("tulip")]
        );
    }

    #[test]
    fn ignores_unknown_flowers() {
        // 없는 꽃은 check_known_items가 에러로 알린다. 여기서는 건너뛴다
        let input = with_items(vec![item("cactus", "green", 1)]);
        assert_eq!(check_season(&input, &catalog(), 1), vec![]);
    }

    // ---- check_caution ----

    fn color(slug: &str, caution_in: Vec<Culture>) -> ColorSpec {
        ColorSpec {
            slug: slug.into(),
            caution_in,
        }
    }

    // 주의 꽃말이 있는 꽃들만 담은 카탈로그
    fn caution_catalog() -> Catalog {
        Catalog {
            flowers: vec![
                FlowerSpec {
                    // 노란 장미: 한국에서만 주의
                    colors: vec![color("red", vec![]), color("yellow", vec![Culture::Kr])],
                    ..flower("rose", Role::Main, &[])
                },
                FlowerSpec {
                    // 노란 카네이션: 한국·서양 모두 주의
                    colors: vec![
                        color("red", vec![]),
                        color("yellow", vec![Culture::Kr, Culture::West]),
                    ],
                    ..flower("carnation", Role::Main, &[])
                },
                FlowerSpec {
                    // 수국: 꽃 전체가 한국에서 주의
                    caution_in: vec![Culture::Kr],
                    ..flower("hydrangea", Role::Main, &["blue", "white"])
                },
            ],
            ..catalog()
        }
    }

    fn caution(flower: &str, color: Option<&str>, culture: Culture) -> Warning {
        Warning::CautionMeaning {
            flower: flower.into(),
            // map: Some 안의 값만 바꾼다. None이면 그대로 None
            color: color.map(String::from),
            culture,
        }
    }

    #[test]
    fn no_warning_without_caution_meanings() {
        let input = with_items(vec![item("rose", "red", 5), item("carnation", "red", 5)]);
        assert_eq!(check_caution(&input, &caution_catalog()), vec![]);
    }

    #[test]
    fn warns_for_a_caution_color_only_in_its_culture() {
        let input = with_items(vec![item("rose", "yellow", 5)]);
        assert_eq!(
            check_caution(&input, &caution_catalog()),
            vec![caution("rose", Some("yellow"), Culture::Kr)]
        );
    }

    #[test]
    fn warns_once_for_each_culture() {
        let input = with_items(vec![item("carnation", "yellow", 5)]);
        assert_eq!(
            check_caution(&input, &caution_catalog()),
            vec![
                caution("carnation", Some("yellow"), Culture::Kr),
                caution("carnation", Some("yellow"), Culture::West),
            ]
        );
    }

    #[test]
    fn warns_once_for_a_whole_flower_caution_even_with_several_colors() {
        let input = with_items(vec![
            item("hydrangea", "blue", 3),
            item("hydrangea", "white", 3),
        ]);
        assert_eq!(
            check_caution(&input, &caution_catalog()),
            vec![caution("hydrangea", None, Culture::Kr)]
        );
    }

    #[test]
    fn warns_in_input_order() {
        let input = with_items(vec![
            item("hydrangea", "blue", 3),
            item("rose", "red", 3),
            item("rose", "yellow", 3),
        ]);
        assert_eq!(
            check_caution(&input, &caution_catalog()),
            vec![
                caution("hydrangea", None, Culture::Kr),
                caution("rose", Some("yellow"), Culture::Kr),
            ]
        );
    }

    #[test]
    fn ignores_unknown_flowers_and_colors() {
        let input = with_items(vec![item("cactus", "green", 1), item("rose", "blue", 1)]);
        assert_eq!(check_caution(&input, &caution_catalog()), vec![]);
    }

    // ---- validate ----

    // 경고를 모두 만들어 볼 수 있는 카탈로그: 주의 꽃말 꽃들 + 비수기용 튤립
    fn full_catalog() -> Catalog {
        let mut c = caution_catalog();
        c.flowers.push(FlowerSpec {
            available_months: vec![12, 1, 2, 3, 4],
            ..flower("tulip", Role::Main, &["red"])
        });
        c
    }

    #[test]
    fn valid_input_gives_an_empty_report() {
        let input = with_items(vec![item("rose", "red", 15)]);
        assert_eq!(validate(&input, &full_catalog(), 1), Report::default());
    }

    #[test]
    fn collects_errors_from_every_check_in_order() {
        // 포장지 없음(check_known_items) + 크기 없음(check_stem_total)
        let input = BouquetInput {
            size: None,
            wrapping: "gold".into(),
            ..with_items(vec![item("rose", "red", 15)])
        };
        let report = validate(&input, &full_catalog(), 1);
        assert_eq!(
            report.errors,
            vec![
                UnknownWrapping {
                    wrapping: "gold".into()
                },
                SizeRequired,
            ]
        );
    }

    #[test]
    fn collects_warnings_from_every_check_in_order() {
        // 9송이(M 권장 11 미만) + 7월 튤립(비수기) + 노란 장미(한국 주의 꽃말)
        let input = with_items(vec![item("tulip", "red", 4), item("rose", "yellow", 5)]);
        let report = validate(&input, &full_catalog(), 7);
        assert_eq!(report.errors, vec![]);
        assert_eq!(
            report.warnings,
            vec![
                Warning::StemTotalBelowRecommended { min: 11, got: 9 },
                off_season("tulip"),
                caution("rose", Some("yellow"), Culture::Kr),
            ]
        );
    }

    #[test]
    fn keeps_warnings_even_when_there_are_errors() {
        let input = BouquetInput {
            wrapping: "gold".into(),
            ..with_items(vec![item("rose", "yellow", 15)])
        };
        let report = validate(&input, &full_catalog(), 1);
        assert_eq!(
            report.errors,
            vec![UnknownWrapping {
                wrapping: "gold".into()
            }]
        );
        assert_eq!(
            report.warnings,
            vec![caution("rose", Some("yellow"), Culture::Kr)]
        );
    }
}

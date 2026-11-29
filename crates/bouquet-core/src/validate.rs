//! 입력 유효성 검사. 에러는 꽃다발을 만들 수 없는 경우, 경고는 만들 수 있지만 알려 줄 경우다.
//! 문장은 웹이 만들고, 여기서는 종류와 값만 돌려준다.

use std::collections::HashSet;

use crate::catalog::Catalog;
use crate::input::BouquetInput;

#[derive(Debug, Clone, PartialEq, Eq)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{ColorSpec, FlowerSpec, Role};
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
                })
                .collect(),
        }
    }

    fn catalog() -> Catalog {
        Catalog {
            flowers: vec![
                flower("rose", Role::Main, &["red", "light_pink"]),
                flower("gypsophila", Role::Filler, &["white"]),
                flower("eucalyptus", Role::Greenery, &["sage_green"]),
            ],
            wrappings: vec!["kraft".into()],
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
}

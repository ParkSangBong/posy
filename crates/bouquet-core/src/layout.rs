//! 꽃다발 레이아웃: 꽃 한 송이마다 위치·크기·회전·앞뒤 순서를 계산한다.
//! 단위는 실제 크기(mm)다. 픽셀 변환은 render가 한다.
//! `validate`를 통과한 입력만 받는다고 가정한다.

use std::f64::consts::PI;

use crate::catalog::{Catalog, Role};
use crate::input::BouquetInput;

/// 꽃송이 면적 합을 영역 면적으로 바꿀 때 나누는 값. 꽃이 원이라 빈틈이 생기므로 1보다 작다.
/// 값이 작을수록 꽃다발이 크고 성기게, 클수록 작고 빽빽하게 보인다. 디버그 SVG를 보며 다듬는다
pub const PACKING_DENSITY: f64 = 0.75;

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

    // 실수 계산은 마지막 자리에서 오차가 날 수 있어서 아주 작은 차이는 같다고 본다
    fn assert_close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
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
}

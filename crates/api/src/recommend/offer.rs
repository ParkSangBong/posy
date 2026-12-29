//! 추천에 내놓을 꽃 목록을 요청에 맞춘다(Phase 44).

use bouquet_core::catalog::Catalog;

use super::allows_white_carnation;
use crate::catalog::CatalogView;

/// 이 요청에 내놓을 꽃 목록: (지시문에 적을 화면 데이터, 답을 검사할 카탈로그).
/// 흰 카네이션은 권해도 되는 요청에만 남긴다
pub fn catalogs_for(
    request: &str,
    view: &CatalogView,
    catalog: &Catalog,
) -> (CatalogView, Catalog) {
    // 요청마다 다르게 고칠 것이라, 모든 요청이 함께 쓰는 원본은 두고 복사본을 고친다
    let (mut view, mut catalog) = (view.clone(), catalog.clone());
    if !allows_white_carnation(request) {
        for flower in view.flowers.iter_mut().filter(|f| f.slug == "carnation") {
            // retain: 조건이 참인 것만 남긴다
            flower.colors.retain(|c| c.slug != "white");
        }
        // 검사용에서도 뺀다. 모델이 목록에 없는 흰 카네이션을 지어내면 없는 색으로 걸려 다시 묻는다
        for flower in catalog.flowers.iter_mut().filter(|f| f.slug == "carnation") {
            flower.colors.retain(|c| c.slug != "white");
        }
    }
    (view, catalog)
}

#[cfg(test)]
mod tests {
    use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
    use bouquet_core::validate::{ValidationError, validate};
    use sqlx::PgPool;

    use super::*;
    use crate::recommend::prompt::system_prompt;
    use crate::test_support::test_state;

    const BIRTHDAY: &str = "엄마 생신, 3만 원 안쪽, 따뜻한 느낌";
    const MEMORIAL: &str = "돌아가신 어머니 제사에 올릴 꽃이요.";

    // 지시문의 카네이션 줄 ("- carnation | 카네이션 | main | …")
    fn carnation_line(view: &CatalogView, catalog: &Catalog) -> String {
        system_prompt(view, &catalog.prices, 12)
            .lines()
            .find(|line| line.starts_with("- carnation |"))
            .expect("지시문에 카네이션이 있다")
            .to_string()
    }

    fn white_carnations() -> BouquetInput {
        BouquetInput {
            shape: Shape::Round,
            size: Some(Size::S),
            wrapping: "kraft".into(),
            items: vec![ItemInput {
                flower: "carnation".into(),
                color: "white".into(),
                stems: 5,
            }],
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn an_ordinary_request_does_not_see_white_carnations(pool: PgPool) {
        let state = test_state(pool).await;
        let (view, catalog) = catalogs_for(BIRTHDAY, &state.catalog_view, &state.catalog);

        let line = carnation_line(&view, &catalog);
        assert!(!line.contains("white="), "{line}");
        assert!(
            line.contains("red=") && line.contains("light_pink="),
            "{line}"
        );
        // 모델이 목록에 없는 흰 카네이션을 지어내도 없는 색으로 걸려 다시 묻는다
        assert_eq!(
            validate(&white_carnations(), &catalog, 12).errors,
            [ValidationError::UnknownColor {
                flower: "carnation".into(),
                color: "white".into()
            }]
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn only_white_carnations_are_taken_out(pool: PgPool) {
        let state = test_state(pool).await;
        let (mut view, mut catalog) = catalogs_for(BIRTHDAY, &state.catalog_view, &state.catalog);

        // 카네이션 줄만 원래대로 돌려놓으면 처음 목록과 같다(흰 장미와 다른 꽃은 그대로다)
        let full = |slug: &str| state.catalog_view.flowers.iter().find(|f| f.slug == slug);
        for flower in view.flowers.iter_mut().filter(|f| f.slug == "carnation") {
            assert_eq!(
                flower.colors.len(),
                full("carnation").unwrap().colors.len() - 1
            );
            *flower = full("carnation").unwrap().clone();
        }
        assert_eq!(view, *state.catalog_view);
        for flower in catalog.flowers.iter_mut().filter(|f| f.slug == "carnation") {
            let original = state.catalog.flowers.iter().find(|f| f.slug == flower.slug);
            *flower = original.unwrap().clone();
        }
        assert_eq!(catalog, *state.catalog);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_memorial_request_sees_every_flower(pool: PgPool) {
        let state = test_state(pool).await;
        let (view, catalog) = catalogs_for(MEMORIAL, &state.catalog_view, &state.catalog);
        assert_eq!(view, *state.catalog_view);
        assert_eq!(catalog, *state.catalog);
        assert!(
            validate(&white_carnations(), &catalog, 12)
                .errors
                .is_empty()
        );
    }
}

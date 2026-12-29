//! 추천에 내놓을 꽃 목록을 요청에 맞춘다(Phase 44).

use bouquet_core::catalog::Catalog;

use super::{allows_white_carnation, is_left_out};
use crate::catalog::{CatalogView, FlowerView};

/// 이 요청에 내놓을 꽃 목록: (지시문에 적을 화면 데이터, 답을 검사할 카탈로그).
/// 흰 카네이션은 권해도 되는 요청에만 남기고, 빼 달라고 한 꽃과 색도 뺀다
pub fn catalogs_for(
    request: &str,
    view: &CatalogView,
    catalog: &Catalog,
) -> (CatalogView, Catalog) {
    // 요청마다 다르게 고칠 것이라, 모든 요청이 함께 쓰는 원본은 두고 복사본을 고친다
    let (mut view, mut catalog) = (view.clone(), catalog.clone());
    let white_carnation = allows_white_carnation(request);
    for flower in &mut view.flowers {
        let no_white = flower.slug == "carnation" && !white_carnation;
        let name = &flower.name_ko;
        // retain: 조건이 참인 것만 남긴다
        flower.colors.retain(|c| {
            // "흰색 말고"는 모든 꽃의 흰색을, "빨간 장미 말고"는 장미의 빨강만 뺀다
            let left_out = color_words(&c.slug).iter().any(|w| {
                is_left_out(request, w)
                    || is_left_out(request, &format!("{w}{name}"))
                    || is_left_out(request, &format!("{w}색{name}"))
            });
            !left_out && !(no_white && c.slug == "white")
        });
    }
    // 남은 색이 없는 꽃(흰색을 뺐을 때의 안개꽃)도 뺀다
    let listed = |f: &FlowerView| !f.colors.is_empty() && !is_left_out(request, &f.name_ko);
    view.flowers.retain(listed);

    // 검사용에서도 뺀다. 모델이 목록에 없는 꽃이나 색을 지어내면 검사에 걸려 다시 묻는다
    // retain_mut: 남길지 정하면서 고칠 수도 있다
    catalog.flowers.retain_mut(|flower| {
        let Some(listed) = view.flowers.iter().find(|f| f.slug == flower.slug) else {
            return false;
        };
        let has = |slug: &str| listed.colors.iter().any(|c| c.slug == slug);
        flower.colors.retain(|c| has(&c.slug));
        true
    });
    let has = |slug: &str| view.flowers.iter().any(|f| f.slug == slug);
    catalog.prices.retain(|p| has(&p.flower));
    (view, catalog)
}

// 손님이 이 색을 부르는 말. "핑크 말고"는 연핑크와 진핑크를 모두 뺀다
fn color_words(slug: &str) -> &'static [&'static str] {
    match slug {
        "white" => &["흰", "하얀", "화이트"],
        "red" => &["빨간", "빨강", "레드"],
        "light_pink" => &["연핑크", "연분홍", "분홍", "핑크"],
        "hot_pink" => &["진핑크", "진분홍", "분홍", "핑크"],
        "yellow" => &["노란", "노랑"],
        "orange" => &["주황", "오렌지"],
        "coral" => &["코랄"],
        "cream" => &["크림", "아이보리"],
        "beige" => &["베이지"],
        "lavender" => &["연보라", "보라"],
        "purple" => &["보라"],
        "deep_purple" => &["진보라", "보라"],
        "blue" => &["파란", "파랑"],
        "light_blue" => &["하늘", "파란", "파랑"],
        "light_green" => &["연두", "초록"],
        _ => &[],
    }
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
    async fn a_flower_the_user_leaves_out_is_gone_from_the_list_and_the_examples(pool: PgPool) {
        let state = test_state(pool).await;
        let request = "장미 말고 다른 꽃으로 여자친구 생일 꽃다발이요";
        let (view, catalog) = catalogs_for(request, &state.catalog_view, &state.catalog);

        let prompt = system_prompt(&view, &catalog.prices, 12);
        // 꽃 목록의 줄과 가격 목록의 줄
        assert!(
            !prompt.contains("- rose |") && !prompt.contains("- rose:"),
            "{prompt}"
        );
        assert!(!prompt.contains(r#""flower":"rose""#), "{prompt}");
        assert!(prompt.contains("- tulip |"), "{prompt}");
        assert!(prompt.contains("느낌 ("), "예시는 남아 있다: {prompt}");
        assert!(catalog.flowers.iter().all(|f| f.slug != "rose"));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn leaving_out_one_color_of_a_flower_keeps_its_other_colors(pool: PgPool) {
        let state = test_state(pool).await;
        for request in [
            "빨간 장미 말고 분홍 장미로요",
            "빨간색 장미는 빼고요, 분홍 장미는 좋아해요",
        ] {
            let (view, _) = catalogs_for(request, &state.catalog_view, &state.catalog);
            let has = |flower: &str, color: &str| {
                let mut flowers = view.flowers.iter();
                flowers.any(|f| f.slug == flower && f.colors.iter().any(|c| c.slug == color))
            };
            assert!(!has("rose", "red"), "{request}");
            assert!(
                has("rose", "light_pink") && has("tulip", "red"),
                "{request}"
            );
        }
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_color_the_user_leaves_out_is_gone_from_every_flower(pool: PgPool) {
        let state = test_state(pool).await;
        for (request, gone) in [
            ("엄마 드릴 건데 흰색은 빼 주세요", &["white"][..]),
            ("노란 꽃은 싫어하세요", &["yellow"]),
            ("핑크 말고요", &["light_pink", "hot_pink"]),
        ] {
            let (view, catalog) = catalogs_for(request, &state.catalog_view, &state.catalog);
            let prompt = system_prompt(&view, &catalog.prices, 12);
            for color in gone {
                // 꽃 줄만 본다. 포장지 이름에도 white가 있다
                let mut flowers = prompt.lines().filter(|l| l.contains(" | colors: "));
                assert!(
                    flowers.all(|l| !l.contains(&format!("{color}="))),
                    "{request}: {prompt}"
                );
                assert!(
                    !prompt.contains(&format!(r#""color":"{color}""#)),
                    "{request}"
                );
            }
            // 그 색뿐인 꽃(하얀 안개꽃)은 꽃째로 빠진다
            assert!(
                view.flowers.iter().all(|f| !f.colors.is_empty()),
                "{request}"
            );
            // 검사용 카탈로그도 같은 꽃과 색만 안다
            let listed = |slug: &str| {
                let flower = view.flowers.iter().find(|f| f.slug == slug);
                flower.map(|f| f.colors.iter().map(|c| c.slug.clone()).collect::<Vec<_>>())
            };
            for flower in &catalog.flowers {
                let mut colors: Vec<_> = flower.colors.iter().map(|c| c.slug.clone()).collect();
                let mut want = listed(&flower.slug).expect("화면 목록에 있는 꽃만 남는다");
                colors.sort();
                want.sort();
                assert_eq!(colors, want, "{request}: {}", flower.slug);
            }
        }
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

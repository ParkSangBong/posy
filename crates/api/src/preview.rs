//! 미리보기 만들기: 입력 정리 → 검사 → 레이아웃 → 밑그림 → 저장.

use std::sync::Arc;

use bouquet_core::input::BouquetInput;
use bouquet_core::layout::layout;
use bouquet_core::validate::{Report, Warning, validate};
use render::assets::RenderError;
use render::png::svg_to_png;
use render::svg::scene_svg;
use sqlx::PgPool;
use sqlx::types::Json;

use crate::routes::AppState;
// RngExt: 난수 생성기에 sample_iter 같은 편의 메서드를 붙이는 트레이트(가져와야 메서드가 보인다)
use rand::RngExt;
use rand::distr::Alphanumeric;

/// 꽃 줄을 (꽃, 색) 순으로 정렬한다. 레이아웃은 꽃 줄 순서에 따라 배치가 달라지므로,
/// 웹에서 고른 순서와 상관없이 같은 꽃다발이면 같은 입력 → 같은 장면·같은 미리보기가 되게 한다
pub fn normalize(mut input: BouquetInput) -> BouquetInput {
    // mut input: 값을 넘겨받았으니(소유권) 복사하지 않고 그 자리에서 정렬해 그대로 돌려준다.
    // 튜플은 앞 칸부터 비교한다 → 꽃이 같으면 색으로
    input
        .items
        .sort_by(|a, b| (&a.flower, &a.color).cmp(&(&b.flower, &b.color)));
    input
}

/// 포장지 색("#RRGGBB"). `validate`를 통과한 포장지만 받는다
pub fn wrapping_hex(state: &AppState, slug: &str) -> String {
    let wrappings = &state.catalog_view.wrappings;
    let found = wrappings.iter().find(|w| w.slug == slug);
    found
        .expect("검사를 통과한 포장지는 카탈로그에 있다")
        .hex
        .clone()
}

/// 미리보기 id 길이. 62^10 ≈ 8×10^17가지라 남의 공유 링크를 추측하기 어렵다
pub const ID_LEN: usize = 10;

/// 공유 링크에도 쓰는 미리보기 id: 영문 대소문자·숫자 ID_LEN자
pub fn new_preview_id() -> String {
    // rand::rng(): 스레드마다 하나씩 있는, OS 난수로 시작한 암호용 난수 생성기.
    // Alphanumeric: 62글자 중 하나를 고르게(치우침 없이) 뽑는다
    rand::rng()
        .sample_iter(Alphanumeric)
        .take(ID_LEN)
        .map(char::from)
        .collect()
}

/// 레이아웃·밑그림 엔진 버전. 레이아웃이나 render를 바꿔 같은 입력·seed의 밑그림이 달라지면 올린다.
/// 저장된 미리보기는 그대로 두고(공유 링크가 바뀌지 않게), 새 요청부터 새 엔진으로 그린다
pub const ENGINE_VERSION: &str = "7";

/// 최근 24시간 동안 새로 만들 수 있는 미리보기 수(전체). 새 미리보기마다 사진화 작업이 하나 생기므로
/// 하루 사진화 수 한도도 된다. 같은 꽃다발을 다시 쓰는 요청은 세지 않는다
pub const DAILY_PREVIEW_LIMIT: i64 = 200;

/// 한 IP가 최근 24시간 동안 새로 만들 수 있는 미리보기 수. 한 사람이 전체 한도를 다 쓰지 못하게 한다(ADR-0011)
pub const IP_PREVIEW_LIMIT: i64 = 50;

/// 만든(또는 다시 쓴) 미리보기
#[derive(Debug, Clone, PartialEq)]
pub struct Created {
    pub id: String,
    pub warnings: Vec<Warning>,
    /// 같은 꽃다발이 이미 있어서 새로 그리지 않았다
    pub reused: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    /// 검사 에러가 있다. 경고도 함께 담는다(사용자가 한 번에 고칠 수 있게)
    #[error("입력 검사 에러 {}개", .0.errors.len())]
    Invalid(Report),
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error("밑그림 작업이 중간에 멈췄다: {0}")]
    Join(#[from] tokio::task::JoinError),
    #[error("미리보기 id가 계속 겹쳤다")]
    IdsExhausted,
    #[error("최근 24시간 새 미리보기 한도({DAILY_PREVIEW_LIMIT}개)를 넘었다")]
    DailyLimit,
    #[error("이 IP의 최근 24시간 새 미리보기 한도({IP_PREVIEW_LIMIT}개)를 넘었다")]
    IpLimit,
}

/// 미리보기를 만든다. `month`는 제철 검사에 쓰는 이번 달(1~12)
pub async fn create_preview(
    state: &AppState,
    input: BouquetInput,
    seed: u32,
    month: u8,
) -> Result<Created, PreviewError> {
    create_preview_with(state, input, seed, month, None, new_preview_id).await
}

/// `create_preview`와 같고, 요청한 사용자의 IP로 IP당 한도를 센다. IP가 없으면(로컬 개발) 세지 않는다
pub async fn create_preview_for(
    state: &AppState,
    input: BouquetInput,
    seed: u32,
    month: u8,
    ip: Option<&str>,
) -> Result<Created, PreviewError> {
    create_preview_with(state, input, seed, month, ip, new_preview_id).await
}

// id를 뽑는 함수를 받는다. 테스트에서 이미 있는 id를 먼저 내놓아 "id가 겹치면 다시 뽑기"를 확인한다
async fn create_preview_with(
    state: &AppState,
    input: BouquetInput,
    seed: u32,
    month: u8,
    ip: Option<&str>,
    mut new_id: impl FnMut() -> String,
) -> Result<Created, PreviewError> {
    let input = normalize(input);
    let report = validate(&input, &state.catalog, month);
    if !report.errors.is_empty() {
        return Err(PreviewError::Invalid(report));
    }
    let warnings = report.warnings;

    // 같은 꽃다발이 이미 있으면 그리지 않고 그대로 쓴다(사진화도 다시 하지 않는다)
    if let Some(id) = find_existing(&state.pool, &input, seed).await? {
        return Ok(Created {
            id,
            warnings,
            reused: true,
        });
    }

    // 그리기 전에 센다(한도를 넘은 요청에 CPU를 쓰지 않는다). 동시에 온 요청이 함께 통과해
    // 한도를 몇 개 넘을 수는 있다. 막으려는 것은 폭주라 그 정도는 괜찮다
    let recent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM previews WHERE created_at > now() - interval '24 hours'",
    )
    .fetch_one(&state.pool)
    .await?;
    if recent >= DAILY_PREVIEW_LIMIT {
        return Err(PreviewError::DailyLimit);
    }
    // 한 IP의 최근 24시간 수. 전체 한도와 같이 그리기 전에 센다
    if let Some(ip) = ip {
        let from_ip: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM preview_requests
             WHERE ip = $1 AND created_at > now() - interval '24 hours'",
        )
        .bind(ip)
        .fetch_one(&state.pool)
        .await?;
        if from_ip >= IP_PREVIEW_LIMIT {
            return Err(PreviewError::IpLimit);
        }
    }

    let scene = layout(&input, &state.catalog, u64::from(seed));
    let hex = wrapping_hex(state, &input.wrapping);
    // 밑그림 그리기는 CPU를 수백 ms 쓰는 일이라, 다른 요청을 막지 않게 별도 스레드에서 한다.
    // spawn_blocking에 넘기는 클로저는 그 스레드로 옮겨 가므로 값을 빌리지 않고 가져가야 한다(move)
    let library = Arc::clone(&state.library);
    let to_draw = scene.clone();
    let png = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, RenderError> {
        svg_to_png(&scene_svg(&to_draw, &library, &hex)?)
    })
    .await??; // 바깥 ?: 스레드가 멈췄는가, 안쪽 ?: 그리기가 실패했는가

    for _ in 0..ID_TRIES {
        let id = new_id();
        // 미리보기와 사진화 작업을 한 트랜잭션으로 넣는다. 미리보기만 있고 작업이 없는 상태가 생기지 않는다.
        // 실패해서 tx가 버려지면(drop) 자동으로 롤백된다
        let mut tx = state.pool.begin().await?;
        // ON CONFLICT ... DO NOTHING: 같은 꽃다발이 그사이 저장됐으면 넣지 않고 행도 돌려주지 않는다.
        // id만 겹친 경우는 다른 제약(기본 키)이라 에러로 온다
        let inserted: Result<Option<String>, sqlx::Error> = sqlx::query_scalar(
            "INSERT INTO previews (id, input, seed, engine_version, scene, guide_png)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (input, seed, engine_version) DO NOTHING
             RETURNING id",
        )
        .bind(&id)
        .bind(Json(&input))
        .bind(i64::from(seed))
        .bind(ENGINE_VERSION)
        .bind(Json(&scene))
        .bind(&png)
        // &mut *tx: 트랜잭션 안의 연결을 빌려 그 안에서 실행한다
        .fetch_optional(&mut *tx)
        .await;
        match inserted {
            Ok(Some(id)) => {
                sqlx::query("INSERT INTO photo_jobs (preview_id) VALUES ($1)")
                    .bind(&id)
                    .execute(&mut *tx)
                    .await?;
                // 같은 트랜잭션에 IP를 기록하고, 24시간 지난 IP는 지운다(오래 남기지 않는다)
                if let Some(ip) = ip {
                    sqlx::query("INSERT INTO preview_requests (ip) VALUES ($1)")
                        .bind(ip)
                        .execute(&mut *tx)
                        .await?;
                    sqlx::query(
                        "DELETE FROM preview_requests WHERE created_at <= now() - interval '24 hours'",
                    )
                    .execute(&mut *tx)
                    .await?;
                }
                tx.commit().await?;
                return Ok(Created {
                    id,
                    warnings,
                    reused: false,
                });
            }
            // 동시에 온 같은 요청이 먼저 저장했다
            Ok(None) => {
                let id = find_existing(&state.pool, &input, seed)
                    .await?
                    .expect("방금 충돌한 행은 있다");
                return Ok(Created {
                    id,
                    warnings,
                    reused: true,
                });
            }
            Err(e) if is_taken_id(&e) => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(PreviewError::IdsExhausted)
}

/// id가 겹쳤을 때 다시 뽑는 횟수 (한 번 겹칠 확률도 10^-17 정도라 사실상 한 번에 끝난다)
const ID_TRIES: usize = 5;

async fn find_existing(
    pool: &PgPool,
    input: &BouquetInput,
    seed: u32,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM previews WHERE input = $1 AND seed = $2 AND engine_version = $3",
    )
    .bind(Json(input))
    .bind(i64::from(seed))
    .bind(ENGINE_VERSION)
    .fetch_optional(pool)
    .await
}

// 기본 키(id) 유니크 위반인가
fn is_taken_id(e: &sqlx::Error) -> bool {
    e.as_database_error()
        .and_then(|db| db.constraint())
        .is_some_and(|name| name == "previews_pkey")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::input::{ItemInput, Shape, Size};

    #[test]
    fn preview_id_is_ten_letters_or_digits() {
        // DB CHECK(^[A-Za-z0-9]{10}$)와 같은 모양
        for _ in 0..1000 {
            let id = new_preview_id();
            assert_eq!(id.len(), ID_LEN, "{id}");
            assert!(id.chars().all(|c| c.is_ascii_alphanumeric()), "{id}");
        }
    }

    #[test]
    fn preview_ids_do_not_repeat_and_use_every_kind_of_character() {
        let ids: Vec<String> = (0..1000).map(|_| new_preview_id()).collect();
        // 1000개가 겹칠 확률은 약 10^-12
        let unique: std::collections::HashSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
        // 1만 글자 안에 대문자·소문자·숫자가 모두 나온다 (한 종류만 쓰면 추측하기 쉬워진다)
        let all: String = ids.concat();
        assert!(all.chars().any(|c| c.is_ascii_uppercase()));
        assert!(all.chars().any(|c| c.is_ascii_lowercase()));
        assert!(all.chars().any(|c| c.is_ascii_digit()));
    }

    fn item(flower: &str, color: &str, stems: u16) -> ItemInput {
        ItemInput {
            flower: flower.into(),
            color: color.into(),
            stems,
        }
    }

    fn input(items: Vec<ItemInput>) -> BouquetInput {
        BouquetInput {
            shape: Shape::OneSide,
            size: Some(Size::L),
            wrapping: "pink".into(),
            items,
        }
    }

    #[test]
    fn sorts_items_by_flower_then_color() {
        let sorted = normalize(input(vec![
            item("tulip", "yellow", 3),
            item("rose", "white", 2),
            item("rose", "red", 5),
        ]));
        assert_eq!(
            sorted.items,
            [
                item("rose", "red", 5),
                item("rose", "white", 2),
                item("tulip", "yellow", 3)
            ]
        );
    }

    #[test]
    fn keeps_everything_else() {
        let sorted = normalize(input(vec![item("rose", "red", 5)]));
        assert_eq!(sorted, input(vec![item("rose", "red", 5)]));
    }

    #[test]
    fn any_order_of_the_same_items_gives_the_same_input() {
        let items = [
            item("gypsophila", "white", 6),
            item("rose", "red", 5),
            item("rose", "cream", 2),
            item("eucalyptus", "sage_green", 4),
        ];
        let expected = normalize(input(items.to_vec()));
        // 꽃 줄 4개의 순서를 모두(4! = 24가지) 바꿔 본다
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        let order = [a, b, c, d];
                        if (0..4).all(|i| order.contains(&i)) {
                            let shuffled = order.iter().map(|&i| items[i].clone()).collect();
                            assert_eq!(normalize(input(shuffled)), expected, "{order:?}");
                        }
                    }
                }
            }
        }
    }

    // ---- create_preview (실제 시드를 넣은 DB + 색만 칠한 가짜 재료) ----

    use crate::test_support::{job_count, preview_count, test_state};
    use bouquet_core::validate::ValidationError;
    use render::assets::{AssetImage, AssetLibrary, View};
    use sqlx::PgPool;

    fn roses(shape: Shape, items: Vec<ItemInput>) -> BouquetInput {
        BouquetInput {
            shape,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items,
        }
    }

    fn ten_roses() -> BouquetInput {
        roses(
            Shape::Round,
            vec![
                item("rose", "red", 6),
                item("rose", "white", 4),
                item("pampas", "beige", 3),
            ],
        )
    }

    const MAY: u8 = 5;

    #[sqlx::test(migrations = "../db/migrations")]
    async fn stores_a_new_preview_with_its_scene_and_guide(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let created = create_preview(&state, ten_roses(), 7, MAY).await.unwrap();
        assert!(!created.reused);
        assert_eq!(created.id.len(), ID_LEN);

        let (input, seed, engine, flowers, png): (serde_json::Value, i64, String, i32, Vec<u8>) =
            sqlx::query_as(
                "SELECT input, seed, engine_version, jsonb_array_length(scene->'flowers'), guide_png
                 FROM previews WHERE id = $1",
            )
            .bind(&created.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        // 정리된 입력이 저장된다
        assert_eq!(input, serde_json::to_value(normalize(ten_roses())).unwrap());
        assert_eq!((seed, engine.as_str()), (7, ENGINE_VERSION));
        // 장면: 장미 10 + 잎 3
        assert_eq!(flowers, 13);
        // PNG 파일 서명
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_new_preview_queues_one_photo_job(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let created = create_preview(&state, ten_roses(), 7, MAY).await.unwrap();
        let (status, attempts): (String, i16) =
            sqlx::query_as("SELECT status, attempts FROM photo_jobs WHERE preview_id = $1")
                .bind(&created.id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!((status.as_str(), attempts), ("queued", 0));
        // 다시 쓴 미리보기는 사진화도 다시 하지 않는다
        create_preview(&state, ten_roses(), 7, MAY).await.unwrap();
        assert_eq!(job_count(&pool).await, 1);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn invalid_input_is_reported_with_warnings_and_not_stored(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let input = roses(
            Shape::Round,
            vec![item("rose", "blue", 10), item("rose", "yellow", 1)],
        );
        let err = create_preview(&state, input, 7, MAY).await.unwrap_err();
        let PreviewError::Invalid(report) = err else {
            panic!("검사 에러여야 한다: {err:?}");
        };
        assert_eq!(
            report.errors,
            [ValidationError::UnknownColor {
                flower: "rose".into(),
                color: "blue".into()
            }]
        );
        // 노란 장미의 조심 꽃말 경고도 함께
        assert!(!report.warnings.is_empty());
        assert_eq!(preview_count(&pool).await, 0);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_same_bouquet_in_any_order_is_reused(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let first = create_preview(&state, ten_roses(), 7, MAY).await.unwrap();
        let mut reordered = ten_roses();
        reordered.items.reverse();
        let second = create_preview(&state, reordered, 7, MAY).await.unwrap();

        assert_eq!(second.id, first.id);
        assert!(second.reused);
        assert_eq!(preview_count(&pool).await, 1);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn another_seed_makes_another_preview(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let a = create_preview(&state, ten_roses(), 7, MAY).await.unwrap();
        let b = create_preview(&state, ten_roses(), 8, MAY).await.unwrap();
        assert_ne!(a.id, b.id);
        assert!(!b.reused);
        assert_eq!(preview_count(&pool).await, 2);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn warnings_come_back_with_the_preview(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        // 튤립은 겨울~봄 꽃이라 7월엔 제철이 아니다
        let input = roses(Shape::Round, vec![item("tulip", "yellow", 11)]);
        let july = create_preview(&state, input.clone(), 7, 7).await.unwrap();
        assert!(
            july.warnings
                .iter()
                .any(|w| matches!(w, Warning::OffSeason { flower } if flower == "tulip")),
            "{:?}",
            july.warnings
        );
        // 다시 쓴 미리보기도 이번 달 기준으로 경고를 다시 계산한다
        let march = create_preview(&state, input, 7, 3).await.unwrap();
        assert!(march.reused);
        assert!(
            !march
                .warnings
                .iter()
                .any(|w| matches!(w, Warning::OffSeason { .. }))
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_taken_id_is_skipped(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let taken = create_preview(&state, ten_roses(), 7, MAY)
            .await
            .unwrap()
            .id;
        // 다른 꽃다발인데 처음 뽑은 id가 이미 쓰였다 → 다음 id로
        let mut ids = vec!["Fresh12345".to_string(), taken].into_iter().rev();
        let created =
            create_preview_with(&state, ten_roses(), 8, MAY, None, || ids.next().unwrap())
                .await
                .unwrap();
        assert_eq!(created.id, "Fresh12345");
        assert_eq!(preview_count(&pool).await, 2);
        // 실패한 첫 시도는 작업을 남기지 않는다
        assert_eq!(job_count(&pool).await, 2);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn simultaneous_requests_for_one_bouquet_share_one_preview(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        // 둘 다 "아직 없다"를 보고 밑그림을 그린 뒤 저장하려 할 수 있다
        let (a, b) = tokio::join!(
            create_preview(&state, ten_roses(), 7, MAY),
            create_preview(&state, ten_roses(), 7, MAY)
        );
        assert_eq!(a.unwrap().id, b.unwrap().id);
        assert_eq!(preview_count(&pool).await, 1);
        assert_eq!(job_count(&pool).await, 1);
    }

    // ---- 엔진 골든 테스트 ----

    // FNV-1a 64비트 해시. std의 해시는 Rust 버전마다 바뀔 수 있어서 직접 쓴다(assets의 asset_seed와 같은 이유)
    fn fnv1a(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| {
            (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }

    /// 이 ENGINE_VERSION에서 아래 꽃다발들을 그린 SVG의 해시
    const GOLDEN: (&str, u64) = ("7", 804_192_873_543_630_333);

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_engine_draws_what_it_drew_when_its_version_was_set(pool: PgPool) {
        // 레이아웃·render·시드 카탈로그를 바꿔 같은 입력·seed의 밑그림이 달라지면 이 테스트가 깨진다.
        // 그때는 ENGINE_VERSION을 올리고 GOLDEN을 (새 버전, 새 해시)로 바꾼다. 그래야 예전 엔진으로
        // 그린 미리보기와 새 엔진의 미리보기가 섞이지 않는다(공유 링크의 밑그림은 저장된 그대로다).
        // resvg를 올려 픽셀만 바뀌는 경우는 SVG가 같아서 못 잡으니 그때도 직접 올린다
        let _ = test_state(pool.clone()).await;
        // 엔진 확인용: 숨긴 잎도 엔진은 같은 그림을 그려야 한다. 카탈로그에서 숨기는 것은 따로 테스트한다
        sqlx::query("UPDATE flowers SET retired = false")
            .execute(&pool)
            .await
            .unwrap();
        let catalog = crate::catalog::load_catalog(&pool).await.unwrap();
        let catalog_view = crate::catalog::load_catalog_view(&pool).await.unwrap();
        // 재료는 카탈로그 색과 상관없는 회색 (시드 hex를 고쳐도 해시가 바뀌지 않게).
        // 방향마다 다른 회색이라 어느 재료를 골랐는지도 해시에 들어간다
        let gray = |hex: &str| {
            AssetImage {
            png: svg_to_png(&format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="{hex}"/></svg>"#
            ))
            .unwrap(),
            width: 16,
            height: 16,
            lean_deg: 0.0,
        }
        };
        let (front, angled, bud) = (gray("#888888"), gray("#666666"), gray("#444444"));
        let kinds = catalog_view
            .flowers
            .iter()
            .flat_map(|f| {
                f.colors
                    .iter()
                    .map(move |c| (f.slug.as_str(), c.slug.as_str()))
            })
            // 엔진 확인용: 모든 꽃에 비스듬·봉오리 재료를 준다. 어느 꽃을 기울일지는 render가 정한다
            .flat_map(|(flower, color)| {
                [
                    (flower, color, View::Front, vec![front.clone()]),
                    (flower, color, View::Angled, vec![angled.clone()]),
                    (flower, color, View::Bud, vec![bud.clone()]),
                ]
            })
            .collect();
        let library = AssetLibrary::from_views(kinds);

        let bouquets = [
            (
                Shape::Round,
                Some(Size::M),
                vec![
                    item("rose", "light_pink", 4),
                    item("rose", "hot_pink", 3),
                    item("rose", "cream", 3),
                    item("gypsophila", "white", 6),
                    item("eucalyptus", "sage_green", 5),
                ],
            ),
            (
                Shape::OneSide,
                Some(Size::M),
                vec![
                    item("tulip", "yellow", 3),
                    item("rose", "cream", 2),
                    item("stock", "lavender", 2),
                    item("ruscus", "deep_green", 3),
                ],
            ),
            (
                Shape::Natural,
                Some(Size::S),
                vec![
                    item("lisianthus", "white", 3),
                    item("waxflower", "white", 3),
                    // 아주 큰 꽃을 조금 작게 보이는 규칙(gather)도 해시에 들어가게
                    item("hydrangea", "blue", 2),
                ],
            ),
            (
                Shape::Single,
                None,
                vec![item("rose", "red", 1), item("eucalyptus", "sage_green", 2)],
            ),
        ];
        let mut all = String::new();
        let mut forms = Vec::new();
        for (shape, size, items) in bouquets {
            let input = normalize(BouquetInput {
                shape,
                size,
                wrapping: "kraft".into(),
                items,
            });
            for seed in 0..12 {
                let scene = layout(&input, &catalog, seed);
                // 모양의 변형마다 한 번씩만 그린다
                if !forms.contains(&scene.form) {
                    forms.push(scene.form);
                    all += &scene_svg(&scene, &library, "#C8A27A").unwrap();
                }
            }
        }
        assert_eq!(forms.len(), 12, "그리지 않은 변형이 있다: {forms:?}");
        assert_eq!(
            (ENGINE_VERSION, fnv1a(all.as_bytes())),
            GOLDEN,
            "밑그림이 바뀌었다. 의도한 변경이면 ENGINE_VERSION을 올리고 GOLDEN을 바꾼다"
        );
    }
}

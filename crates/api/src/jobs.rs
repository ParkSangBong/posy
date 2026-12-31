//! 사진화 작업 대기열. 데스크톱 AI 워커가 작업을 가져가고(claim), 사진을 올리거나 실패를 알린다.
//! 워커가 API에 접속하는 풀 방식이라 데스크톱을 인터넷에 열지 않는다(ADR-0002).

use bouquet_core::input::BouquetInput;
use serde::Serialize;
use serde_json::Value;
use sqlx::PgPool;
use sqlx::types::Json as SqlJson;

/// 한 작업을 가져갈 수 있는 최대 횟수. 이만큼 실패하면 포기(failed)
pub const MAX_ATTEMPTS: i16 = 3;
/// 가져간 뒤 이 시간(분)이 지나도 끝나지 않으면 워커가 죽은 것으로 보고 다시 내준다.
/// 사진화는 장당 약 1분이라 넉넉하게
pub const CLAIM_TIMEOUT_MINUTES: i32 = 10;

/// 워커에게 내주는 작업
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaimedJob {
    pub preview_id: String,
    /// 어느 각도의 사진인가: "front"(밑그림으로 만든다) | "left" | "right"(정면 사진으로 만든다)
    /// | "draft"(모양 고르는 화면의 작은 정면 사진. `drafts` 모듈)
    pub view: String,
    pub input: BouquetInput,
    pub seed: u32,
    /// 이번이 몇 번째 시도인가 (1부터)
    pub attempt: i16,
    pub guide_url: String,
    /// 꽃 줄마다 영어 이름과 송이 수 (입력 순서 = 정리된 순서). 워커가 사진화 프롬프트에 쓴다
    pub flowers: Vec<JobFlower>,
    /// 포장지 영어 이름 (예: "brown kraft paper")
    pub wrapping_en: String,
    /// 미리보기와 함께 저장해 둔 장면. 워커에게는 그대로 보내지 않고 자리 표로 바꿔 보낸다(`worker::claim`)
    // serde(skip): JSON으로 바꿀 때 이 필드를 뺀다
    #[serde(skip)]
    pub scene: Value,
}

/// 작업의 꽃 한 줄
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobFlower {
    /// 예: "rose", "baby's breath"
    pub flower_en: String,
    /// 예: "light pink"
    pub color_en: String,
    /// "main" | "filler" | "greenery"
    pub role: String,
    pub stems: u16,
}

// 입력의 꽃·색·포장지 slug를 시드의 영어 이름으로 바꾼다
pub(crate) async fn english_names(
    pool: &PgPool,
    input: &BouquetInput,
) -> Result<(Vec<JobFlower>, String), sqlx::Error> {
    let mut flowers = Vec::with_capacity(input.items.len());
    // 꽃 줄은 많아야 수십 개라 한 줄씩 묻는다(검사를 통과한 입력이라 꽃·색은 항상 있다)
    for item in &input.items {
        let (flower_en, color_en, role): (String, String, String) = sqlx::query_as(
            "SELECT f.name_en, c.name_en, f.role
             FROM flowers f JOIN flower_colors c ON c.flower_slug = f.slug
             WHERE f.slug = $1 AND c.color_slug = $2",
        )
        .bind(&item.flower)
        .bind(&item.color)
        .fetch_one(pool)
        .await?;
        flowers.push(JobFlower {
            flower_en,
            color_en,
            role,
            stems: item.stems,
        });
    }
    let wrapping_en = sqlx::query_scalar("SELECT name_en FROM wrappings WHERE slug = $1")
        .bind(&input.wrapping)
        .fetch_one(pool)
        .await?;
    Ok((flowers, wrapping_en))
}

/// 기다리는 작업 하나를 running으로 바꿔 내준다. 없으면 None.
/// 정면 사진을 각도 사진보다 먼저, 같은 쪽 안에서는 오래 기다린 것부터 내준다.
/// `angles`가 false인 워커(각도 사진을 만들 줄 모르는 예전 워커)에게는 정면만 내준다.
/// 여러 워커가 동시에 불러도 같은 작업을 받지 않는다
pub async fn claim_job(pool: &PgPool, angles: bool) -> Result<Option<ClaimedJob>, sqlx::Error> {
    // 1. 오래 소식이 없는데 시도 횟수도 다 쓴 작업은 포기한다
    sqlx::query(
        "UPDATE photo_jobs
         SET status = 'failed', finished_at = now(),
             error = '워커가 제한 시간 안에 끝내지 못했다 (' || attempts || '번 시도)'
         WHERE status = 'running'
           AND claimed_at < now() - make_interval(mins => $1)
           AND attempts >= $2",
    )
    .bind(CLAIM_TIMEOUT_MINUTES)
    .bind(MAX_ATTEMPTS)
    .execute(pool)
    .await?;

    // 2. 대기 중이거나 오래 소식이 없는 작업 중 가장 오래된 것 하나를 running으로.
    // FOR UPDATE SKIP LOCKED: 고른 행을 잠그고, 다른 워커가 이미 잠근 행은 건너뛴다.
    // 그래서 동시에 불러도 같은 작업을 두 워커가 받지 않는다(Postgres로 만드는 작업 대기열의 기본 패턴)
    // 기본키가 (미리보기, 각도) 두 칸이라 고른 행도 두 칸 짝으로 맞춘다.
    // ORDER BY view <> 'front': false(정면)가 true(각도)보다 앞에 온다
    type Row = (String, String, i16, SqlJson<BouquetInput>, i64, Value);
    let row: Option<Row> = sqlx::query_as(
        "WITH claimed AS (
             UPDATE photo_jobs
             SET status = 'running', attempts = attempts + 1, claimed_at = now()
             WHERE (preview_id, view) = (
                 SELECT preview_id, view FROM photo_jobs
                 WHERE (status = 'queued'
                        OR (status = 'running' AND claimed_at < now() - make_interval(mins => $1)))
                   AND ($2 OR view = 'front')
                 ORDER BY view <> 'front', created_at, preview_id, view
                 LIMIT 1
                 FOR UPDATE SKIP LOCKED
             )
             RETURNING preview_id, view, attempts
         )
         SELECT c.preview_id, c.view, c.attempts, p.input, p.seed, p.scene
         FROM claimed c JOIN previews p ON p.id = c.preview_id",
    )
    .bind(CLAIM_TIMEOUT_MINUTES)
    .bind(angles)
    .fetch_optional(pool)
    .await?;

    let Some((preview_id, view, attempt, SqlJson(input), seed, scene)) = row else {
        return Ok(None);
    };
    let (flowers, wrapping_en) = english_names(pool, &input).await?;
    Ok(Some(ClaimedJob {
        guide_url: format!("/api/previews/{preview_id}/guide.png"),
        preview_id,
        view,
        input,
        seed: u32::try_from(seed).expect("0 ~ 2^32-1 (CHECK)"),
        attempt,
        flowers,
        wrapping_en,
        scene,
    }))
}

/// 사진을 올려 작업을 끝낸다. 사진을 만든 워크플로 버전과 seed를 함께 저장한다(같은 사진을 다시 만들 수 있게).
/// running인 작업만 끝낼 수 있다(없거나 이미 끝났으면 false).
/// 정면 사진을 끝내면 왼쪽 작업을 같은 트랜잭션에서 쌓는다(한 송이는 빼고). 오른쪽은 왼쪽을 뒤집어 만든다.
/// 시간 초과로 다른 워커가 다시 가져간 작업이면 먼저 끝낸 쪽의 사진을 쓴다(같은 미리보기의 사진이라 괜찮다)
pub async fn complete_job(
    pool: &PgPool,
    preview_id: &str,
    view: &str,
    photo: &[u8],
    workflow_version: &str,
    photo_seed: u32,
) -> Result<bool, sqlx::Error> {
    finish(
        pool,
        preview_id,
        view,
        photo,
        None,
        workflow_version,
        photo_seed,
    )
    .await
}

/// 왼쪽 각도 사진을 올려 작업을 끝내고, 그 사진을 뒤집은 mirrored를 오른쪽 사진으로 함께 저장한다
pub async fn complete_left_job(
    pool: &PgPool,
    preview_id: &str,
    photo: &[u8],
    mirrored: &[u8],
    workflow_version: &str,
    photo_seed: u32,
) -> Result<bool, sqlx::Error> {
    finish(
        pool,
        preview_id,
        "left",
        photo,
        Some(mirrored),
        workflow_version,
        photo_seed,
    )
    .await
}

// complete_job과 complete_left_job이 함께 쓴다. mirrored가 있으면 오른쪽 사진으로 저장한다
async fn finish(
    pool: &PgPool,
    preview_id: &str,
    view: &str,
    photo: &[u8],
    mirrored: Option<&[u8]>,
    workflow_version: &str,
    photo_seed: u32,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let result = sqlx::query(
        "UPDATE photo_jobs
         SET status = 'done', photo = $3, workflow_version = $4, photo_seed = $5,
             finished_at = now(), error = NULL
         WHERE preview_id = $1 AND view = $2 AND status = 'running'",
    )
    .bind(preview_id)
    .bind(view)
    .bind(photo)
    .bind(workflow_version)
    .bind(i64::from(photo_seed))
    .execute(&mut *tx)
    .await?;
    // 바뀐 행이 없으면 끝낼 작업이 없었다
    if result.rows_affected() != 1 {
        return Ok(false);
    }
    if view == "front" {
        // 한 송이는 각도 사진에서 AI가 장미를 9송이쯤으로 늘렸다(Phase 11 실험). 그래서 만들지 않는다.
        // ON CONFLICT DO NOTHING: 이미 있으면(시간 초과로 정면이 두 번 끝난 경우) 그대로 둔다
        sqlx::query(
            "INSERT INTO photo_jobs (preview_id, view)
             SELECT id, 'left' FROM previews
             WHERE id = $1 AND input->>'shape' <> 'single'
             ON CONFLICT DO NOTHING",
        )
        .bind(preview_id)
        .execute(&mut *tx)
        .await?;
    }
    if let Some(mirrored) = mirrored {
        // AI가 그린 왼쪽·오른쪽이 거의 같아서(Phase 11 확인) 오른쪽은 왼쪽의 거울상이다. 워커가 가져갈 일 없이 바로 done.
        // 버전 끝의 +mirror로 뒤집어 만든 사진임을 남긴다.
        // ON CONFLICT DO NOTHING: 예전 흐름에서 이미 쌓인 오른쪽 작업이 있으면 그대로 둔다
        sqlx::query(
            "INSERT INTO photo_jobs
               (preview_id, view, status, photo, workflow_version, photo_seed, finished_at)
             VALUES ($1, 'right', 'done', $2, $3 || '+mirror', $4, now())
             ON CONFLICT DO NOTHING",
        )
        .bind(preview_id)
        .bind(mirrored)
        .bind(workflow_version)
        .bind(i64::from(photo_seed))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// 실패를 알린다. 시도가 남았으면 다시 대기(Some(Queued)), 다 썼으면 포기(Some(Failed)).
/// running인 작업이 아니면 None
pub async fn fail_job(
    pool: &PgPool,
    preview_id: &str,
    view: &str,
    error: &str,
) -> Result<Option<AfterFailure>, sqlx::Error> {
    // attempts는 가져갈 때 이미 올렸으므로, 지금 값이 최대면 이번이 마지막 시도였다
    let status: Option<String> = sqlx::query_scalar(
        "UPDATE photo_jobs
         SET status = CASE WHEN attempts >= $3 THEN 'failed' ELSE 'queued' END,
             error = $2,
             finished_at = CASE WHEN attempts >= $3 THEN now() END
         WHERE preview_id = $1 AND view = $4 AND status = 'running'
         RETURNING status",
    )
    .bind(preview_id)
    .bind(error)
    .bind(MAX_ATTEMPTS)
    .bind(view)
    .fetch_optional(pool)
    .await?;
    Ok(status.map(|s| match s.as_str() {
        "queued" => AfterFailure::Queued,
        "failed" => AfterFailure::Failed,
        other => unreachable!("CASE가 만들 수 없는 상태: {other}"),
    }))
}

/// 실패를 알린 뒤 작업의 상태
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterFailure {
    Queued,
    Failed,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::create_preview;
    use crate::routes::AppState;
    use crate::test_support::test_state;
    use bouquet_core::input::{ItemInput, Shape, Size};
    use bouquet_core::layout::layout;

    fn roses() -> BouquetInput {
        BouquetInput {
            shape: Shape::Round,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items: vec![ItemInput {
                flower: "rose".into(),
                color: "red".into(),
                stems: 10,
            }],
        }
    }

    // seed마다 다른 미리보기(와 작업)를 하나씩 만든다
    async fn preview(state: &AppState, seed: u32) -> String {
        create_preview(state, roses(), seed, 5).await.unwrap().id
    }

    async fn status(pool: &PgPool, id: &str) -> (String, i16, Option<String>) {
        sqlx::query_as("SELECT status, attempts, error FROM photo_jobs WHERE preview_id = $1 AND view = 'front'")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    // 만든 시각을 minutes분 전으로 돌린다 (같은 시각이거나 시계가 흔들려도 순서가 정해지게)
    async fn created_ago(pool: &PgPool, id: &str, minutes: i32) {
        sqlx::query(
            "UPDATE photo_jobs SET created_at = now() - make_interval(mins => $2)
             WHERE preview_id = $1",
        )
        .bind(id)
        .bind(minutes)
        .execute(pool)
        .await
        .unwrap();
    }

    // 가져간 시각을 minutes분 전으로 돌린다 (워커가 그동안 소식이 없었던 것처럼)
    async fn claimed_ago(pool: &PgPool, id: &str, minutes: i32) {
        sqlx::query(
            "UPDATE photo_jobs SET claimed_at = now() - make_interval(mins => $2)
             WHERE preview_id = $1",
        )
        .bind(id)
        .bind(minutes)
        .execute(pool)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn nothing_to_do_gives_none(pool: PgPool) {
        test_state(pool.clone()).await;
        assert_eq!(claim_job(&pool, false).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn gives_the_oldest_waiting_job_once(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let first = preview(&state, 1).await;
        created_ago(&pool, &first, 1).await;
        let second = preview(&state, 2).await;

        let job = claim_job(&pool, false).await.unwrap().unwrap();
        assert_eq!(
            job,
            ClaimedJob {
                preview_id: first.clone(),
                view: "front".into(),
                input: roses(),
                seed: 1,
                attempt: 1,
                guide_url: format!("/api/previews/{first}/guide.png"),
                flowers: vec![JobFlower {
                    flower_en: "rose".into(),
                    color_en: "red".into(),
                    role: "main".into(),
                    stems: 10,
                }],
                wrapping_en: "brown kraft paper".into(),
                scene: serde_json::to_value(layout(&roses(), &state.catalog, 1)).unwrap(),
            }
        );
        assert_eq!(status(&pool, &first).await, ("running".into(), 1, None));

        // 방금 가져간 작업은 다시 내주지 않는다
        assert_eq!(
            claim_job(&pool, false).await.unwrap().unwrap().preview_id,
            second
        );
        assert_eq!(claim_job(&pool, false).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_job_names_every_flower_in_english_in_sorted_order(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let item = |flower: &str, color: &str, stems| ItemInput {
            flower: flower.into(),
            color: color.into(),
            stems,
        };
        let input = BouquetInput {
            shape: Shape::OneSide,
            size: Some(Size::M),
            wrapping: "pink".into(),
            items: vec![
                item("tulip", "yellow", 4),
                item("rose", "white", 5),
                item("gypsophila", "white", 3),
                item("pampas", "beige", 2),
            ],
        };
        create_preview(&state, input, 1, 5).await.unwrap();

        let job = claim_job(&pool, false).await.unwrap().unwrap();
        let named: Vec<(&str, &str, &str, u16)> = job
            .flowers
            .iter()
            .map(|f| {
                (
                    f.flower_en.as_str(),
                    f.color_en.as_str(),
                    f.role.as_str(),
                    f.stems,
                )
            })
            .collect();
        // 정리된 입력 순서((꽃, 색) 순): gypsophila, pampas, rose, tulip
        assert_eq!(
            named,
            [
                ("baby's breath", "white", "filler", 3),
                ("pampas grass", "beige", "greenery", 2),
                ("rose", "white", "main", 5),
                ("tulip", "yellow", "main", 4),
            ]
        );
        assert_eq!(job.wrapping_en, "pastel pink paper");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_job_silent_for_too_long_is_given_again(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool, false).await.unwrap().unwrap();

        claimed_ago(&pool, &id, CLAIM_TIMEOUT_MINUTES - 1).await;
        assert_eq!(
            claim_job(&pool, false).await.unwrap(),
            None,
            "아직 기다린다"
        );

        claimed_ago(&pool, &id, CLAIM_TIMEOUT_MINUTES + 1).await;
        let again = claim_job(&pool, false).await.unwrap().unwrap();
        assert_eq!((again.preview_id, again.attempt), (id, 2));
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_silent_job_out_of_attempts_is_given_up(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        for _ in 0..MAX_ATTEMPTS {
            claim_job(&pool, false).await.unwrap().unwrap();
            claimed_ago(&pool, &id, CLAIM_TIMEOUT_MINUTES + 1).await;
        }
        assert_eq!(claim_job(&pool, false).await.unwrap(), None);
        let (state_name, attempts, error) = status(&pool, &id).await;
        assert_eq!((state_name.as_str(), attempts), ("failed", MAX_ATTEMPTS));
        assert!(error.is_some());
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn workers_asking_at_once_get_different_jobs(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        preview(&state, 1).await;
        preview(&state, 2).await;
        let (a, b) = tokio::join!(claim_job(&pool, false), claim_job(&pool, false));
        let (a, b) = (a.unwrap().unwrap(), b.unwrap().unwrap());
        assert_ne!(a.preview_id, b.preview_id);
    }

    // ---- complete_job / fail_job ----

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];
    const WORKFLOW: &str = "qwen-image-edit-2511-q4km-lightning4/1";

    #[sqlx::test(migrations = "../db/migrations")]
    async fn completing_stores_the_photo_and_its_workflow(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool, false).await.unwrap().unwrap();

        assert!(
            complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
                .await
                .unwrap()
        );
        let (status, photo, workflow, finished, seed): (String, Vec<u8>, String, bool, i64) =
            sqlx::query_as(
                "SELECT status, photo, workflow_version, finished_at IS NOT NULL, photo_seed
                 FROM photo_jobs WHERE preview_id = $1",
            )
            .bind(&id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            (
                status.as_str(),
                photo.as_slice(),
                workflow.as_str(),
                finished
            ),
            ("done", PNG, WORKFLOW, true)
        );
        assert_eq!(seed, 77);
        // 끝난 작업은 다시 내주지 않는다
        assert_eq!(claim_job(&pool, false).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn only_a_running_job_can_be_finished(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        // 아직 아무도 가져가지 않았다
        assert!(
            !complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
                .await
                .unwrap()
        );
        assert_eq!(fail_job(&pool, &id, "front", "x").await.unwrap(), None);
        // 없는 작업
        assert!(
            !complete_job(&pool, "NoSuchJob0", "front", PNG, WORKFLOW, 77)
                .await
                .unwrap()
        );
        // 이미 끝난 작업
        claim_job(&pool, false).await.unwrap().unwrap();
        assert!(
            complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
                .await
                .unwrap()
        );
        assert!(
            !complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
                .await
                .unwrap()
        );
        assert_eq!(fail_job(&pool, &id, "front", "x").await.unwrap(), None);
        assert_eq!(status(&pool, &id).await.0, "done");
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_failed_attempt_waits_again_with_its_reason(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool, false).await.unwrap().unwrap();

        let after = fail_job(&pool, &id, "front", "ComfyUI에 연결할 수 없다")
            .await
            .unwrap();
        assert_eq!(after, Some(AfterFailure::Queued));
        assert_eq!(
            status(&pool, &id).await,
            ("queued".into(), 1, Some("ComfyUI에 연결할 수 없다".into()))
        );
        assert_eq!(claim_job(&pool, false).await.unwrap().unwrap().attempt, 2);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn the_last_failed_attempt_gives_up(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        let mut afters = Vec::new();
        for _ in 0..MAX_ATTEMPTS {
            claim_job(&pool, false).await.unwrap().unwrap();
            afters.push(
                fail_job(&pool, &id, "front", "송이 수가 틀렸다")
                    .await
                    .unwrap(),
            );
        }
        assert_eq!(
            afters,
            [
                Some(AfterFailure::Queued),
                Some(AfterFailure::Queued),
                Some(AfterFailure::Failed)
            ]
        );
        assert_eq!(status(&pool, &id).await.0, "failed");
        assert_eq!(claim_job(&pool, false).await.unwrap(), None);
    }

    // ---- 각도 사진 (Phase 11) ----

    // 미리보기 id의 작업들 (각도, 상태)
    async fn views(pool: &PgPool, id: &str) -> Vec<(String, String)> {
        sqlx::query_as("SELECT view, status FROM photo_jobs WHERE preview_id = $1 ORDER BY view")
            .bind(id)
            .fetch_all(pool)
            .await
            .unwrap()
    }

    fn pair(view: &str, status: &str) -> (String, String) {
        (view.into(), status.into())
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn finishing_the_front_photo_queues_only_left(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool, true).await.unwrap().unwrap();
        assert!(
            complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
                .await
                .unwrap()
        );
        assert_eq!(
            views(&pool, &id).await,
            [pair("front", "done"), pair("left", "queued")]
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn finishing_left_saves_the_mirrored_photo_as_right(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool, true).await.unwrap().unwrap();
        complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
            .await
            .unwrap();
        claim_job(&pool, true).await.unwrap().unwrap(); // left
        const MIRRORED: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 4, 5, 6];
        assert!(
            complete_left_job(&pool, &id, PNG, MIRRORED, "qwen/angle-1", 78)
                .await
                .unwrap()
        );

        assert_eq!(
            views(&pool, &id).await,
            [
                pair("front", "done"),
                pair("left", "done"),
                pair("right", "done")
            ]
        );
        let right: (Vec<u8>, String, i64) = sqlx::query_as(
            "SELECT photo, workflow_version, photo_seed FROM photo_jobs
             WHERE preview_id = $1 AND view = 'right'",
        )
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            right,
            (MIRRORED.to_vec(), "qwen/angle-1+mirror".to_string(), 78)
        );
        // 오른쪽은 워커가 가져갈 일이 없다
        assert_eq!(claim_job(&pool, true).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_failed_left_photo_makes_no_right(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool, true).await.unwrap().unwrap();
        complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
            .await
            .unwrap();
        for _ in 0..MAX_ATTEMPTS {
            claim_job(&pool, true).await.unwrap().unwrap();
            fail_job(&pool, &id, "left", "x").await.unwrap();
        }
        assert_eq!(
            views(&pool, &id).await,
            [pair("front", "done"), pair("left", "failed")]
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_single_stem_gets_no_angle_photos(pool: PgPool) {
        // 실험에서 한 송이의 각도 사진은 장미가 약 9송이로 늘었다
        let state = test_state(pool.clone()).await;
        let single = BouquetInput {
            shape: Shape::Single,
            size: None,
            wrapping: "kraft".into(),
            items: vec![ItemInput {
                flower: "rose".into(),
                color: "red".into(),
                stems: 1,
            }],
        };
        let id = create_preview(&state, single, 1, 5).await.unwrap().id;
        claim_job(&pool, true).await.unwrap().unwrap();
        complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
            .await
            .unwrap();
        assert_eq!(views(&pool, &id).await, [pair("front", "done")]);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_failed_front_photo_queues_no_angles(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        for _ in 0..MAX_ATTEMPTS {
            claim_job(&pool, true).await.unwrap().unwrap();
            fail_job(&pool, &id, "front", "x").await.unwrap();
        }
        assert_eq!(views(&pool, &id).await, [pair("front", "failed")]);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn front_photos_come_before_angle_photos(pool: PgPool) {
        // 다른 사람의 정면 사진이 각도 사진 2장(약 2분) 뒤로 밀리지 않게
        let state = test_state(pool.clone()).await;
        let older = preview(&state, 1).await;
        claim_job(&pool, true).await.unwrap().unwrap();
        complete_job(&pool, &older, "front", PNG, WORKFLOW, 77)
            .await
            .unwrap();
        let newer = preview(&state, 2).await;

        let mut order = Vec::new();
        // while let: 패턴이 맞는 동안(Some인 동안) 되풀이한다
        while let Some(job) = claim_job(&pool, true).await.unwrap() {
            order.push((job.preview_id, job.view));
        }
        assert_eq!(
            order,
            [(newer, "front".to_string()), (older, "left".to_string()),]
        );
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn a_worker_without_angles_gets_only_front_photos(pool: PgPool) {
        // 지금 데스크톱의 worker.exe는 각도 사진을 만들 줄 모른다
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool, false).await.unwrap().unwrap();
        complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
            .await
            .unwrap();
        assert_eq!(claim_job(&pool, false).await.unwrap(), None);
    }

    #[sqlx::test(migrations = "../db/migrations")]
    async fn each_view_is_finished_on_its_own(pool: PgPool) {
        let state = test_state(pool.clone()).await;
        let id = preview(&state, 1).await;
        claim_job(&pool, true).await.unwrap().unwrap();
        complete_job(&pool, &id, "front", PNG, WORKFLOW, 77)
            .await
            .unwrap();
        let left = claim_job(&pool, true).await.unwrap().unwrap();
        assert_eq!(left.view, "left");
        assert!(
            !complete_job(&pool, &id, "right", PNG, WORKFLOW, 78)
                .await
                .unwrap(),
            "오른쪽 작업은 없다(왼쪽을 뒤집어 만든다)"
        );
        assert!(
            complete_left_job(&pool, &id, PNG, PNG, WORKFLOW, 78)
                .await
                .unwrap()
        );
        assert_eq!(
            views(&pool, &id).await[1..],
            [pair("left", "done"), pair("right", "done")]
        );
    }
}

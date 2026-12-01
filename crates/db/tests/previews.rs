//! `previews` 테이블 제약조건 테스트. 미리보기 하나 = 정리된 입력 + seed + 엔진 버전으로 그린 밑그림.
//! id는 공유 링크에도 쓰고, 같은 꽃다발(입력·seed·엔진 버전)은 한 행만 둔다.

mod common;

use common::{assert_check_violation, assert_violation};
use sqlx::PgPool;
use sqlx::error::ErrorKind;
use sqlx::types::Json;

struct Preview {
    id: &'static str,
    input: serde_json::Value,
    seed: i64,
    engine_version: &'static str,
    guide_png: Vec<u8>,
}

fn red_roses(stems: u16) -> serde_json::Value {
    serde_json::json!({
        "shape": "round", "size": "m", "wrapping": "kraft",
        "items": [{ "flower": "rose", "color": "red", "stems": stems }]
    })
}

// 모든 제약을 통과하는 기준 행
fn preview() -> Preview {
    Preview {
        id: "Ab3dE6gH9k",
        input: red_roses(10),
        seed: 7,
        engine_version: "2026-12-01",
        guide_png: vec![0x89, b'P', b'N', b'G'],
    }
}

async fn insert(pool: &PgPool, p: &Preview) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO previews (id, input, seed, engine_version, scene, guide_png)
         VALUES ($1, $2, $3, $4, '{}', $5)",
    )
    .bind(p.id)
    // Json(...): 값을 jsonb로 보낸다
    .bind(Json(&p.input))
    .bind(p.seed)
    .bind(p.engine_version)
    .bind(&p.guide_png)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test]
async fn accepts_a_valid_preview_and_stamps_its_time(pool: PgPool) {
    insert(&pool, &preview()).await.expect("기준 미리보기");
    let (seed, has_time): (i64, bool) =
        sqlx::query_as("SELECT seed, created_at IS NOT NULL FROM previews WHERE id = 'Ab3dE6gH9k'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((seed, has_time), (7, true));
}

#[sqlx::test]
async fn id_is_ten_letters_or_digits(pool: PgPool) {
    for (id, case) in [
        ("Ab3dE6gH9", "9자"),
        ("Ab3dE6gH9kX", "11자"),
        ("Ab3dE6-H9k", "기호"),
        ("Ab3dE6 H9k", "공백"),
    ] {
        let p = Preview { id, ..preview() };
        assert_check_violation(insert(&pool, &p).await, case);
    }
}

#[sqlx::test]
async fn seed_fits_in_32_bits(pool: PgPool) {
    // 웹(JS number)이 정확히 다룰 수 있는 범위만 쓴다
    let max = Preview {
        seed: 4_294_967_295,
        ..preview()
    };
    insert(&pool, &max).await.expect("2^32 - 1");
    for (seed, case) in [(-1, "음수"), (4_294_967_296, "2^32")] {
        let p = Preview {
            id: "Zz9yX8wV7u",
            seed,
            ..preview()
        };
        assert_check_violation(insert(&pool, &p).await, case);
    }
}

#[sqlx::test]
async fn rejects_an_empty_engine_version_or_guide(pool: PgPool) {
    let blank = Preview {
        engine_version: " ",
        ..preview()
    };
    assert_check_violation(insert(&pool, &blank).await, "빈 엔진 버전");
    let empty = Preview {
        guide_png: vec![],
        ..preview()
    };
    assert_check_violation(insert(&pool, &empty).await, "빈 밑그림");
}

#[sqlx::test]
async fn the_same_bouquet_is_stored_once(pool: PgPool) {
    insert(&pool, &preview()).await.unwrap();

    // 키 순서만 다른 같은 입력도 같은 꽃다발이다 (jsonb는 키 순서를 따지지 않는다)
    let reordered = Preview {
        id: "Zz9yX8wV7u",
        input: serde_json::json!({
            "items": [{ "stems": 10, "color": "red", "flower": "rose" }],
            "wrapping": "kraft", "size": "m", "shape": "round"
        }),
        ..preview()
    };
    assert_violation(
        insert(&pool, &reordered).await,
        ErrorKind::UniqueViolation,
        "같은 입력 + seed + 엔진 버전",
    );

    // 하나라도 다르면 다른 미리보기
    let others = [
        Preview {
            id: "Bb0000000a",
            seed: 8,
            ..preview()
        },
        Preview {
            id: "Bb0000000b",
            engine_version: "2026-12-02",
            ..preview()
        },
        Preview {
            id: "Bb0000000c",
            input: red_roses(11),
            ..preview()
        },
    ];
    for p in &others {
        insert(&pool, p).await.expect(p.id);
    }
}

#[sqlx::test]
async fn a_bouquet_with_many_items_can_be_stored(pool: PgPool) {
    // 같은 꽃다발 검사(유니크)를 입력 JSON에 걸어서, 입력이 크면 색인 한 칸 한도(2704바이트)를
    // 넘을 수 있다. 실제 최대(카탈로그 꽃·색 59가지)보다 이름이 긴 꽃 줄 50개도 저장돼야 한다
    // (재 보니 압축 덕분에 약 400개부터 넘었다)
    let items: Vec<serde_json::Value> = (0..50)
        .map(|i| {
            serde_json::json!({
                "flower": format!("flower_with_a_long_slug_number_{i}"),
                "color": format!("color_with_a_long_slug_number_{i}"),
                "stems": 1
            })
        })
        .collect();
    let big = Preview {
        input: serde_json::json!({
            "shape": "round", "size": "l", "wrapping": "kraft", "items": items
        }),
        ..preview()
    };
    insert(&pool, &big).await.expect("꽃 줄 50개");
}

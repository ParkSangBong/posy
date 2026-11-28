//! `flowers` 테이블 제약조건 테스트.
//!
//! `#[sqlx::test]`는 테스트마다 빈 임시 DB를 새로 만들고 `migrations/`를 적용한 뒤,
//! 그 DB에 연결된 `PgPool`을 인자로 넘겨 준다. 테스트끼리 데이터가 섞이지 않는다.

use sqlx::PgPool;

// 테스트용 꽃 한 행. 테스트마다 필드 하나만 잘못된 값으로 바꿔서,
// "바로 그 필드 때문에" 거부되는지 확인한다.
struct Flower {
    // &'static str: 프로그램이 끝날 때까지 살아 있는 문자열 참조.
    // "rose" 같은 문자열 리터럴이 이 타입이라, 소유권을 신경 쓰지 않고 쓸 수 있다.
    slug: &'static str,
    name_ko: &'static str,
    name_en: &'static str,
    role: &'static str,
    available_months: Vec<i16>,
    head_size_mm: i16,
}

// 모든 제약을 통과하는 기준 행
fn rose() -> Flower {
    Flower {
        slug: "rose",
        name_ko: "장미",
        name_en: "rose",
        role: "main",
        available_months: (1..=12).collect(),
        head_size_mm: 70,
    }
}

// Result<(), sqlx::Error>: 성공하면 아무 값 없이(()), 실패하면 sqlx::Error를 돌려준다.
// Node의 "throw" 대신 Rust는 에러를 반환값으로 다룬다. `?`는 에러면 바로 반환하라는 뜻.
async fn insert(pool: &PgPool, f: &Flower) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO flowers (slug, name_ko, name_en, role, available_months, head_size_mm)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(f.slug)
    .bind(f.name_ko)
    .bind(f.name_en)
    .bind(f.role)
    .bind(&f.available_months)
    .bind(f.head_size_mm)
    .execute(pool)
    .await?;
    Ok(())
}

// 저장이 실패했고, 그 이유가 CHECK 제약 위반인지 확인한다.
// 테이블이 없어서 실패한 경우 등과 구분하려고 에러 종류까지 본다.
fn assert_check_violation(result: Result<(), sqlx::Error>, case: &str) {
    let err = result.expect_err(&format!("{case}: 거부되어야 하는데 저장됐다"));
    let db_err = err
        .as_database_error()
        .unwrap_or_else(|| panic!("{case}: DB 에러가 아니다: {err}"));
    assert!(
        db_err.is_check_violation(),
        "{case}: CHECK 위반이어야 한다: {db_err}"
    );
}

#[sqlx::test]
async fn accepts_valid_flower(pool: PgPool) {
    insert(&pool, &rose())
        .await
        .expect("정상 행은 저장되어야 한다");

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM flowers")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn rejects_invalid_slug(pool: PgPool) {
    // slug는 URL과 공유 입력 JSON에 들어가므로 영어 소문자·숫자·밑줄만 허용한다
    for slug in ["", "Rose", "baby breath", "1rose", "장미"] {
        // `..rose()`: 나머지 필드는 rose()에서 가져온다 (구조체 갱신 문법)
        let f = Flower { slug, ..rose() };
        assert_check_violation(insert(&pool, &f).await, slug);
    }
}

#[sqlx::test]
async fn rejects_blank_names(pool: PgPool) {
    for name in ["", "   "] {
        let ko = Flower {
            name_ko: name,
            ..rose()
        };
        assert_check_violation(insert(&pool, &ko).await, "name_ko");
        let en = Flower {
            name_en: name,
            ..rose()
        };
        assert_check_violation(insert(&pool, &en).await, "name_en");
    }
}

#[sqlx::test]
async fn rejects_unknown_role(pool: PgPool) {
    let f = Flower {
        role: "tree",
        ..rose()
    };
    assert_check_violation(insert(&pool, &f).await, "role");
}

#[sqlx::test]
async fn accepts_every_role(pool: PgPool) {
    for (slug, role) in [
        ("rose", "main"),
        ("gypsophila", "filler"),
        ("eucalyptus", "greenery"),
    ] {
        let f = Flower {
            slug,
            role,
            ..rose()
        };
        insert(&pool, &f).await.expect(role);
    }
}

#[sqlx::test]
async fn rejects_empty_months(pool: PgPool) {
    let f = Flower {
        available_months: vec![],
        ..rose()
    };
    assert_check_violation(insert(&pool, &f).await, "빈 배열");
}

#[sqlx::test]
async fn rejects_month_out_of_range(pool: PgPool) {
    for months in [vec![0], vec![13], vec![1, 13]] {
        let case = format!("{months:?}");
        let f = Flower {
            available_months: months,
            ..rose()
        };
        assert_check_violation(insert(&pool, &f).await, &case);
    }
}

#[sqlx::test]
async fn accepts_month_boundaries_and_wrapping_season(pool: PgPool) {
    // 경계값 1과 12, 그리고 해를 넘는 시즌(11월~2월)
    let f = Flower {
        available_months: vec![11, 12, 1, 2],
        ..rose()
    };
    insert(&pool, &f).await.expect("11~2월은 저장되어야 한다");
}

#[sqlx::test]
async fn rejects_non_positive_head_size(pool: PgPool) {
    for size in [0, -1] {
        let f = Flower {
            head_size_mm: size,
            ..rose()
        };
        assert_check_violation(insert(&pool, &f).await, &size.to_string());
    }
}

//! 시드 데이터(CSV) 읽기와 DB 적재.

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use sqlx::PgPool;

/// 시드를 읽거나 넣다가 생기는 에러.
// enum(열거형): 여러 경우 중 정확히 하나인 값. Rust는 에러 종류를 enum으로 나눠서
// 받는 쪽이 `match`로 종류별 처리를 하게 한다. thiserror가 #[error(...)]로 메시지를 붙인다.
#[derive(Debug, thiserror::Error)]
pub enum SeedError {
    #[error("구입 가능한 달 {input:?}: {reason}")]
    InvalidMonths { input: String, reason: &'static str },

    // csv::Error 안에 몇 번째 줄인지가 들어 있다. 어느 파일인지는 우리가 덧붙인다.
    // `source`라는 이름의 필드는 thiserror가 "이 에러의 원인"으로 연결해 준다
    #[error("{file}: {source}")]
    Csv { file: String, source: csv::Error },

    #[error("{file} 파일을 열 수 없다: {source}")]
    Io {
        file: String,
        source: std::io::Error,
    },

    // #[from]: sqlx::Error를 `?`로 반환하면 자동으로 SeedError::Db로 감싸 준다
    #[error("DB 적재 실패: {0}")]
    Db(#[from] sqlx::Error),

    #[error("{file} 형식이 잘못됐다: {source}")]
    Json {
        file: String,
        source: serde_json::Error,
    },
}

/// CSV의 구입 가능한 달 칸(예: `"11 12 1 2"`)을 달 목록으로 바꾼다.
/// 공백으로 구분하고, 적힌 순서를 그대로 지킨다.
pub fn parse_months(input: &str) -> Result<Vec<i16>, SeedError> {
    // 클로저(익명 함수): 에러를 만드는 코드를 한 번만 쓰려고 둔다.
    // input을 빌려 쓰고(&str), 에러에 담을 때만 to_string()으로 복사해 소유한다
    let invalid = |reason| SeedError::InvalidMonths {
        input: input.to_string(),
        reason,
    };

    let mut months = Vec::new();
    // split_whitespace: 공백이 여러 개여도, 앞뒤에 있어도 단어만 꺼내 준다
    for part in input.split_whitespace() {
        // parse()는 Result를 돌려준다. map_err로 우리 에러로 바꾸고, `?`로 실패면 바로 반환
        let month: i16 = part.parse().map_err(|_| invalid("숫자가 아니다"))?;
        if !(1..=12).contains(&month) {
            return Err(invalid("1~12 밖의 값이 있다"));
        }
        if months.contains(&month) {
            return Err(invalid("같은 달이 두 번 있다"));
        }
        months.push(month);
    }

    if months.is_empty() {
        return Err(invalid("비어 있다"));
    }
    Ok(months)
}

/// CSV(첫 줄은 열 이름)를 읽어 한 줄마다 `T` 하나로 바꾼다.
/// `T`에 없는 열(검수용 열 등)은 무시하고, 값 앞뒤의 공백은 지운다.
/// `file`은 에러 메시지에 쓰는 파일 이름이다.
pub fn read_csv<T: DeserializeOwned>(
    file: &str,
    reader: impl std::io::Read,
) -> Result<Vec<T>, SeedError> {
    let csv_error = |source| SeedError::Csv {
        file: file.to_string(),
        source,
    };

    let mut csv_reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(reader);

    // deserialize()는 한 줄씩 Result<T, csv::Error>를 내놓는 반복자(iterator)다.
    // collect()로 모으면서 Result<Vec<T>, _>를 고르면, 한 줄이라도 실패할 때
    // 그 줄의 에러에서 멈추고 에러를 돌려준다
    csv_reader
        .deserialize()
        .collect::<Result<Vec<T>, csv::Error>>()
        .map_err(csv_error)
}

/// `dir` 안의 시드 CSV 6개를 읽어 DB에 넣는다.
/// 한 트랜잭션으로 넣어서 하나라도 실패하면 아무것도 바뀌지 않는다.
/// 이미 있는 행은 CSV 값으로 갱신한다(upsert). 그래서 여러 번 실행해도 결과가 같다.
pub async fn load_seed(pool: &PgPool, dir: &Path) -> Result<(), SeedError> {
    // 파일을 모두 먼저 읽는다. CSV에 문제가 있으면 DB를 건드리기 전에 멈춘다
    let flowers: Vec<FlowerRow> = read_file(dir, "flowers.csv")?;
    let colors: Vec<ColorRow> = read_file(dir, "flower_colors.csv")?;
    let meanings: Vec<MeaningRow> = read_file(dir, "flower_meanings.csv")?;
    let sizes: Vec<SizeRow> = read_file(dir, "bouquet_sizes.csv")?;
    let wrappings: Vec<WrappingRow> = read_file(dir, "wrappings.csv")?;
    let prices: Vec<PriceRow> = read_file(dir, "flower_prices.csv")?;

    // 트랜잭션을 연다. 아래에서 `?`로 중간에 빠져나가면 tx 변수가 사라지면서(drop)
    // 자동으로 롤백된다. 끝까지 오면 commit()으로 확정한다
    let mut tx = pool.begin().await?;

    // 외래 키 때문에 꽃 → 색 → 꽃말 순서로 넣는다
    for f in &flowers {
        sqlx::query(
            "INSERT INTO flowers
               (slug, name_ko, name_en, role, available_months, head_size_mm, retired)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (slug) DO UPDATE SET
               name_ko = EXCLUDED.name_ko, name_en = EXCLUDED.name_en, role = EXCLUDED.role,
               available_months = EXCLUDED.available_months, head_size_mm = EXCLUDED.head_size_mm,
               retired = EXCLUDED.retired",
        )
        .bind(&f.slug)
        .bind(&f.name_ko)
        .bind(&f.name_en)
        .bind(&f.role)
        .bind(&f.available_months)
        .bind(f.head_size_mm)
        .bind(f.retired)
        // &mut *tx: 트랜잭션 안의 연결을 빌려서 쿼리를 실행한다
        .execute(&mut *tx)
        .await?;
    }
    for c in &colors {
        sqlx::query(
            "INSERT INTO flower_colors (flower_slug, color_slug, name_ko, name_en, hex)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (flower_slug, color_slug) DO UPDATE SET
               name_ko = EXCLUDED.name_ko, name_en = EXCLUDED.name_en, hex = EXCLUDED.hex",
        )
        .bind(&c.flower_slug)
        .bind(&c.color_slug)
        .bind(&c.name_ko)
        .bind(&c.name_en)
        .bind(&c.hex)
        .execute(&mut *tx)
        .await?;
    }
    for m in &meanings {
        sqlx::query(
            "INSERT INTO flower_meanings (flower_slug, color_slug, culture, meaning, is_caution)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (flower_slug, color_slug, culture) DO UPDATE SET
               meaning = EXCLUDED.meaning, is_caution = EXCLUDED.is_caution",
        )
        .bind(&m.flower_slug)
        .bind(&m.color_slug)
        .bind(&m.culture)
        .bind(&m.meaning)
        .bind(m.is_caution)
        .execute(&mut *tx)
        .await?;
    }
    for s in &sizes {
        sqlx::query(
            "INSERT INTO bouquet_sizes
               (code, stems_hard_min, stems_recommended_min, stems_recommended_max, stems_hard_max)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (code) DO UPDATE SET
               stems_hard_min = EXCLUDED.stems_hard_min,
               stems_recommended_min = EXCLUDED.stems_recommended_min,
               stems_recommended_max = EXCLUDED.stems_recommended_max,
               stems_hard_max = EXCLUDED.stems_hard_max",
        )
        .bind(&s.code)
        .bind(s.stems_hard_min)
        .bind(s.stems_recommended_min)
        .bind(s.stems_recommended_max)
        .bind(s.stems_hard_max)
        .execute(&mut *tx)
        .await?;
    }
    // enumerate(): 값과 함께 0부터 세는 번호를 준다. CSV 줄 순서가 곧 보여 줄 순서다
    for (position, w) in wrappings.iter().enumerate() {
        sqlx::query(
            "INSERT INTO wrappings (slug, name_ko, name_en, hex, position)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (slug) DO UPDATE SET
               name_ko = EXCLUDED.name_ko, name_en = EXCLUDED.name_en, hex = EXCLUDED.hex,
               position = EXCLUDED.position",
        )
        .bind(&w.slug)
        .bind(&w.name_ko)
        .bind(&w.name_en)
        .bind(&w.hex)
        // usize를 DB의 smallint(i16)로. 포장지가 3만 개를 넘을 일은 없다
        .bind(position as i16)
        .execute(&mut *tx)
        .await?;
    }
    // 꽃값도 꽃을 가리키므로(외래 키) 꽃보다 뒤에 넣는다
    for p in &prices {
        sqlx::query(
            "INSERT INTO flower_prices (flower_slug, won_per_bunch, stems_per_bunch)
             VALUES ($1, $2, $3)
             ON CONFLICT (flower_slug) DO UPDATE SET
               won_per_bunch = EXCLUDED.won_per_bunch, stems_per_bunch = EXCLUDED.stems_per_bunch",
        )
        .bind(&p.flower_slug)
        .bind(p.won_per_bunch)
        .bind(p.stems_per_bunch)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(())
}

// dir/file을 열어 read_csv로 읽는다. 파일을 못 열면 어느 파일인지 담아 돌려준다
fn read_file<T: DeserializeOwned>(dir: &Path, file: &str) -> Result<Vec<T>, SeedError> {
    let reader = std::fs::File::open(dir.join(file)).map_err(|source| SeedError::Io {
        file: file.to_string(),
        source,
    })?;
    read_csv(file, reader)
}

// ---- CSV 한 줄 = 행 구조체 하나. 검수용 열(source, needs_review, note)은 두지 않는다 ----

#[derive(Deserialize)]
struct FlowerRow {
    slug: String,
    name_ko: String,
    name_en: String,
    role: String,
    // 이 칸은 serde 기본 변환 대신 deserialize_months로 읽는다.
    // 그러면 달 형식 오류도 CSV 에러가 되어 파일 이름과 줄 번호가 함께 나온다
    #[serde(deserialize_with = "deserialize_months")]
    available_months: Vec<i16>,
    head_size_mm: i16,
    // #[serde(default)]: CSV에 이 칸이 없으면 오류 대신 기본값(false)으로 채운다
    #[serde(default)]
    retired: bool,
}

#[derive(Deserialize)]
struct ColorRow {
    flower_slug: String,
    color_slug: String,
    name_ko: String,
    name_en: String,
    hex: String,
}

#[derive(Deserialize)]
struct MeaningRow {
    flower_slug: String,
    // 빈 칸이면 None → DB에는 NULL (꽃 전체 꽃말)
    color_slug: Option<String>,
    culture: String,
    meaning: String,
    is_caution: bool,
}

#[derive(Deserialize)]
struct SizeRow {
    code: String,
    stems_hard_min: i16,
    stems_recommended_min: i16,
    stems_recommended_max: i16,
    stems_hard_max: i16,
}

#[derive(Deserialize)]
struct WrappingRow {
    slug: String,
    name_ko: String,
    name_en: String,
    hex: String,
}

#[derive(Deserialize)]
struct PriceRow {
    flower_slug: String,
    won_per_bunch: i32,
    stems_per_bunch: i16,
}

// serde가 칸 하나를 읽을 때 부르는 함수. 'de는 라이프타임(빌린 값이 살아 있는 범위)의 이름으로,
// "입력 데이터를 빌려 읽는 동안"을 뜻한다. 여기서는 String으로 복사해 받아서 신경 쓸 일이 없다
fn deserialize_months<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<i16>, D::Error> {
    let cell = String::deserialize(deserializer)?;
    parse_months(&cell).map_err(serde::de::Error::custom)
}

/// 꽃 재료 목록 파일(assets/manifest.json)을 flower_assets 테이블에 넣고 넣은 개수를 돌려준다.
/// 시드처럼 한 트랜잭션 + upsert라 여러 번 실행해도 결과가 같다. 파일이 아직 없으면(재료를
/// 만들기 전) 아무것도 하지 않고 0. 목록 파일 형식은 assets 크레이트의 Manifest와 같다.
pub async fn load_assets(pool: &PgPool, manifest: &Path) -> Result<usize, SeedError> {
    let file = manifest.display().to_string();
    let text = match std::fs::read_to_string(manifest) {
        Ok(text) => text,
        // 에러 종류(kind)를 보고 "파일 없음"만 정상으로 본다. 권한 문제 같은 다른 에러는 그대로 알린다
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(source) => return Err(SeedError::Io { file, source }),
    };
    let parsed: ManifestFile = match serde_json::from_str(&text) {
        Ok(parsed) => parsed,
        Err(source) => return Err(SeedError::Json { file, source }),
    };

    let mut tx = pool.begin().await?;
    for a in &parsed.entries {
        sqlx::query(
            "INSERT INTO flower_assets (flower_slug, color_slug, variant, file, width, height, workflow)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (flower_slug, color_slug, variant) DO UPDATE SET
               file = EXCLUDED.file, width = EXCLUDED.width, height = EXCLUDED.height,
               workflow = EXCLUDED.workflow",
        )
        .bind(&a.flower)
        .bind(&a.color)
        .bind(a.variant)
        .bind(&a.file)
        .bind(a.width)
        .bind(a.height)
        .bind(&a.workflow)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(parsed.entries.len())
}

// 목록 파일에서 DB에 넣을 필드만 읽는다. serde는 구조체에 없는 필드(seed, attempts, prompt)를
// 기본으로 무시하므로, assets 크레이트를 의존하지 않고도 같은 파일을 읽을 수 있다
#[derive(Deserialize)]
struct ManifestFile {
    entries: Vec<AssetRow>,
}

#[derive(Deserialize)]
struct AssetRow {
    flower: String,
    color: String,
    // DB 타입에 맞춘다: smallint → i16, integer → i32
    variant: i16,
    file: String,
    width: i32,
    height: i32,
    workflow: String,
}

// #[cfg(test)]: `cargo test`로 빌드할 때만 이 모듈을 컴파일한다.
// 같은 파일 안에 두는 단위 테스트라서 비공개 함수도 테스트할 수 있다.
#[cfg(test)]
mod tests {
    // super: 바깥 모듈(seed). 그 안의 이름을 전부 가져온다
    use super::*;

    // 에러가 났고, 그 종류가 InvalidMonths인지 확인한다
    fn assert_invalid(input: &str) {
        let result = parse_months(input);
        // matches!: 값이 패턴과 맞는지 true/false로 알려 준다. `..`는 "나머지 필드는 상관없음"
        assert!(
            matches!(result, Err(SeedError::InvalidMonths { .. })),
            "{input:?} 는 거부되어야 한다: {result:?}"
        );
    }

    // ---- read_csv ----

    // 테스트용 행. 실제 테이블 행 구조체는 load_seed에서 만든다
    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct Row {
        slug: String,
        size: i16,
    }

    // 에러가 났고, 파일 이름과 줄 번호가 기대한 값인지 확인한다
    fn assert_csv_error_at(result: Result<Vec<Row>, SeedError>, expected_line: u64) {
        match result {
            Err(SeedError::Csv { file, source }) => {
                assert_eq!(file, "test.csv");
                let line = source.position().map(|p| p.line());
                assert_eq!(line, Some(expected_line), "{source}");
            }
            other => panic!("Csv 에러여야 한다: {other:?}"),
        }
    }

    #[test]
    fn reads_rows_in_order() {
        // b"...": 바이트 문자열. &[u8]은 std::io::Read를 구현해서 파일 대신 넘길 수 있다
        let csv = b"slug,size\nrose,70\ntulip,50\n";
        let rows: Vec<Row> = read_csv("test.csv", &csv[..]).unwrap();
        assert_eq!(
            rows,
            vec![
                Row {
                    slug: "rose".into(),
                    size: 70
                },
                Row {
                    slug: "tulip".into(),
                    size: 50
                },
            ]
        );
    }

    #[test]
    fn reads_header_only_file_as_empty() {
        let rows: Vec<Row> = read_csv("test.csv", &b"slug,size\n"[..]).unwrap();
        assert!(rows.is_empty());
    }

    #[test]
    fn ignores_columns_not_in_row_type() {
        // 검수용 열(source, needs_review, note)이 있어도 읽을 수 있어야 한다
        let csv = b"slug,size,source,needs_review,note\nrose,70,common,true,memo\n";
        let rows: Vec<Row> = read_csv("test.csv", &csv[..]).unwrap();
        assert_eq!(
            rows,
            vec![Row {
                slug: "rose".into(),
                size: 70
            }]
        );
    }

    #[test]
    fn trims_spaces_around_values() {
        let csv = b"slug , size\n rose , 70 \n";
        let rows: Vec<Row> = read_csv("test.csv", &csv[..]).unwrap();
        assert_eq!(
            rows,
            vec![Row {
                slug: "rose".into(),
                size: 70
            }]
        );
    }

    #[test]
    fn reports_line_of_bad_value() {
        // 3번째 줄의 size가 숫자가 아니다
        let csv = b"slug,size\nrose,70\ntulip,big\n";
        assert_csv_error_at(read_csv("test.csv", &csv[..]), 3);
    }

    #[test]
    fn reports_line_of_row_with_missing_field() {
        // 2번째 줄에 칸이 하나 모자란다
        let csv = b"slug,size\nrose\n";
        assert_csv_error_at(read_csv("test.csv", &csv[..]), 2);
    }

    #[test]
    fn rejects_file_without_required_column() {
        let csv = b"slug\nrose\n";
        let result: Result<Vec<Row>, _> = read_csv("test.csv", &csv[..]);
        assert!(matches!(result, Err(SeedError::Csv { .. })), "{result:?}");
    }

    // ---- parse_months ----

    #[test]
    fn parses_single_month() {
        assert_eq!(parse_months("5").unwrap(), vec![5]);
    }

    #[test]
    fn parses_wrapping_season_in_written_order() {
        assert_eq!(parse_months("11 12 1 2").unwrap(), vec![11, 12, 1, 2]);
    }

    #[test]
    fn parses_boundaries() {
        assert_eq!(parse_months("1 12").unwrap(), vec![1, 12]);
    }

    #[test]
    fn tolerates_extra_spaces() {
        assert_eq!(parse_months("  3   4 ").unwrap(), vec![3, 4]);
    }

    #[test]
    fn rejects_empty() {
        assert_invalid("");
        assert_invalid("   ");
    }

    #[test]
    fn rejects_out_of_range() {
        assert_invalid("0");
        assert_invalid("13");
        assert_invalid("1 13");
    }

    #[test]
    fn rejects_non_numbers() {
        assert_invalid("a");
        assert_invalid("1,2");
        assert_invalid("3.5");
        assert_invalid("-1");
    }

    #[test]
    fn rejects_duplicates() {
        // DB의 CHECK는 중복을 막지 못하므로 여기서 막는다
        assert_invalid("3 3");
        assert_invalid("1 2 1");
    }
}

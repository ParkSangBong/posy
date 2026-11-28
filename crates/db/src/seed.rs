//! 시드 데이터(CSV) 읽기와 DB 적재.

use serde::de::DeserializeOwned;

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

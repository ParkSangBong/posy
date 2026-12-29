//! 추천 평가: 고정 질문을 읽고, 점수를 모으고, 사람이 볼 결과표를 만든다.
//! LLM을 부르는 일은 실행 파일(`bin/recommend_eval.rs`)이 하고, 여기는 순수 함수만 둔다.

use bouquet_core::price::PriceRange;
use serde::Deserialize;

use ::recommend::won;

use super::score::{Expect, Score};

// 질문 파일을 실행 파일 안에 넣는다(include_str!: 컴파일할 때 파일 내용을 문자열로 읽어 둔다)
/// 고정 질문 20개. 프롬프트를 고칠 때 보는 질문이다
pub const QUESTIONS: &str = include_str!("../../eval/recommend_questions.csv");
/// 처음 보는 질문 20개(Phase 31). 고정 질문에만 맞춘 것이 아닌지 확인할 때만 쓰고, 이 질문을 보고 프롬프트를 고치지 않는다
pub const HOLDOUT_QUESTIONS: &str = include_str!("../../eval/recommend_questions_holdout.csv");
/// 살아 계신 부모님과 어른께 드릴 꽃을 묻는 질문 20개(Phase 44). 흰 카네이션과 한 종류만 고르는 답이 많았던 자리다
pub const PARENT_QUESTIONS: &str = include_str!("../../eval/recommend_questions_parents.csv");

/// 고정 질문 하나 (`crates/api/eval/recommend_questions.csv`의 한 줄)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub id: String,
    pub request: String,
    pub expect: Expect,
}

/// 결과표의 한 줄
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub request: String,
    pub score: Score,
    /// 고른 꽃다발을 짧게 쓴 글 (예: "round s kraft: rose/red×5"). 파싱 실패면 빈 글
    pub bouquet: String,
    pub price: Option<PriceRange>,
    pub duration_ms: Option<u64>,
    /// 몇 번째 답으로 끝났나 (고쳐 묻기). Ollama에 묻지 못했으면 None
    pub attempts: Option<u8>,
    /// 고른 이유, 또는 실패 이유
    pub note: String,
}

/// 항목 하나의 "통과 수 / 해당 질문 수"
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    pub pass: u32,
    pub total: u32,
}

/// 여섯 항목의 합계
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    pub parsed: Tally,
    pub valid: Tally,
    pub in_budget: Tally,
    pub no_caution: Tally,
    pub color_match: Tally,
    pub mixed: Tally,
}

/// 질문 CSV를 읽는다. 예산 빈칸은 없음, 색은 공백으로 나눈다. 잘못된 줄은 질문 id와 함께 알린다
pub fn parse_questions(csv: &str) -> Result<Vec<Question>, String> {
    let mut reader = csv::Reader::from_reader(csv.as_bytes());
    let mut questions = Vec::new();
    for record in reader.deserialize::<QuestionRow>() {
        let row = record.map_err(|e| format!("질문 파일을 읽지 못했다: {e}"))?;
        let budget_won = match row.budget_won.trim() {
            "" => None,
            won => Some(
                won.parse()
                    .map_err(|_| format!("{}: 예산 '{won}'을 숫자로 읽지 못했다", row.id))?,
            ),
        };
        // 클로저: 아래 두 칸을 같은 방법으로 읽는다. 잘못된 값이면 질문 id와 칸 이름을 알린다
        let flag = |column: &str, text: &str| match text.trim() {
            "true" => Ok(true),
            "false" => Ok(false),
            other => Err(format!(
                "{}: {column} '{other}'은 true나 false여야 한다",
                row.id
            )),
        };
        let celebration = flag("celebration", &row.celebration)?;
        let one_kind = flag("one_kind", &row.one_kind)?;
        questions.push(Question {
            id: row.id,
            request: row.request,
            expect: Expect {
                budget_won,
                celebration,
                // split_whitespace: 공백 여러 개나 빈 글도 알아서 나눈다(빈 글이면 빈 목록)
                colors: row.colors.split_whitespace().map(String::from).collect(),
                one_kind,
            },
        });
    }
    Ok(questions)
}

// CSV 한 줄 그대로. 칸을 글로 받아서 위에서 직접 바꾼다(어느 질문이 틀렸는지 id로 알리려고)
#[derive(Deserialize)]
struct QuestionRow {
    id: String,
    request: String,
    budget_won: String,
    celebration: String,
    colors: String,
    one_kind: String,
}

/// 항목마다 통과 수와 해당 질문 수를 센다
pub fn summarize(scores: &[Score]) -> Summary {
    let mut summary = Summary::default();
    for s in scores {
        add(&mut summary.parsed, Some(s.parsed));
        add(&mut summary.valid, Some(s.valid));
        add(&mut summary.in_budget, s.in_budget);
        add(&mut summary.no_caution, s.no_caution);
        add(&mut summary.color_match, s.color_match);
        add(&mut summary.mixed, s.mixed);
    }
    summary
}

// &mut Tally: 빌려 온 값을 고친다. 해당 없음(None)은 세지 않는다
fn add(tally: &mut Tally, result: Option<bool>) {
    if let Some(pass) = result {
        tally.total += 1;
        if pass {
            tally.pass += 1;
        }
    }
}

/// 사람이 볼 마크다운 결과표
pub fn render_report(model: &str, rows: &[Row], summary: &Summary) -> String {
    let mut out = format!("# 추천 평가: {model}\n\n");
    for (name, t) in [
        ("형식", summary.parsed),
        ("검사", summary.valid),
        ("예산", summary.in_budget),
        ("주의 꽃말", summary.no_caution),
        ("색", summary.color_match),
        ("여러 종류", summary.mixed),
    ] {
        out.push_str(&format!("- {name} {}/{}\n", t.pass, t.total));
    }
    // 두 번째 이후의 답으로 끝난 질문 수 / 전체 질문 수
    let retried = rows
        .iter()
        .filter(|r| r.attempts.is_some_and(|n| n > 1))
        .count();
    out.push_str(&format!("- 다시 물음 {retried}/{}\n", rows.len()));
    out.push_str(
        "\n| id | 요청 | 형식 | 검사 | 예산 | 주의 | 색 | 여러 종류 | 꽃다발 | 예상 가격 | 시간 | 답 | 이유·오류 |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for r in rows {
        let price = r
            .price
            .map(|p| format!("{}~{}원", won(p.min_won), won(p.max_won)))
            .unwrap_or_default();
        let time = r
            .duration_ms
            .map(|ms| format!("{:.1}초", ms as f64 / 1000.0))
            .unwrap_or_default();
        let attempts = r
            .attempts
            .map(|n| format!("{n}번째 답"))
            .unwrap_or_default();
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            r.id,
            r.request,
            mark(Some(r.score.parsed)),
            mark(Some(r.score.valid)),
            mark(r.score.in_budget),
            mark(r.score.no_caution),
            mark(r.score.color_match),
            mark(r.score.mixed),
            r.bouquet,
            price,
            time,
            attempts,
            // 표가 깨지지 않게 줄바꿈과 | 를 바꾼다
            r.note.replace('\n', " ").replace('|', "/"),
        ));
    }
    out
}

fn mark(result: Option<bool>) -> &'static str {
    match result {
        Some(true) => "✓",
        Some(false) => "✗",
        None => "-",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recommend::allows_white_carnation;

    fn score(parsed: bool, valid: bool, in_budget: Option<bool>) -> Score {
        Score {
            parsed,
            valid,
            in_budget,
            no_caution: None,
            color_match: None,
            mixed: Some(valid),
        }
    }

    // 점수 3개: 예산 질문 2개 중 1개 통과, 나머지 1개는 예산을 말하지 않았다
    fn scores() -> Vec<Score> {
        vec![
            score(true, true, Some(true)),
            score(true, false, Some(false)),
            score(true, true, None),
        ]
    }

    #[test]
    fn questions_are_read_with_optional_budget_and_colors() {
        let csv = "id,request,budget_won,celebration,colors,one_kind\n\
                   q01,\"엄마 생신, 따뜻하게\",30000,true,,false\n\
                   q02,분홍 꽃 한 송이,,false,light_pink hot_pink,true\n";
        let questions = parse_questions(csv).unwrap();
        assert_eq!(
            questions,
            vec![
                Question {
                    id: "q01".into(),
                    request: "엄마 생신, 따뜻하게".into(),
                    expect: Expect {
                        budget_won: Some(30_000),
                        celebration: true,
                        colors: vec![],
                        one_kind: false,
                    },
                },
                Question {
                    id: "q02".into(),
                    request: "분홍 꽃 한 송이".into(),
                    expect: Expect {
                        budget_won: None,
                        celebration: false,
                        colors: vec!["light_pink".into(), "hot_pink".into()],
                        one_kind: true,
                    },
                },
            ]
        );
    }

    #[test]
    fn a_bad_budget_names_the_row() {
        let csv = "id,request,budget_won,celebration,colors,one_kind\nq07,꽃,삼만,true,,false\n";
        let err = parse_questions(csv).unwrap_err();
        assert!(err.contains("q07"), "{err}");
    }

    #[test]
    fn a_bad_true_or_false_names_the_row_and_the_column() {
        let csv = "id,request,budget_won,celebration,colors,one_kind\nq08,꽃,,true,,네\n";
        let err = parse_questions(csv).unwrap_err();
        assert!(err.contains("q08") && err.contains("one_kind"), "{err}");
    }

    #[test]
    fn the_summary_counts_passes_over_questions_that_apply() {
        let summary = summarize(&scores());
        assert_eq!(summary.parsed, Tally { pass: 3, total: 3 });
        assert_eq!(summary.valid, Tally { pass: 2, total: 3 });
        assert_eq!(summary.in_budget, Tally { pass: 1, total: 2 });
        assert_eq!(summary.no_caution, Tally { pass: 0, total: 0 });
        assert_eq!(summary.mixed, Tally { pass: 2, total: 3 });
    }

    #[test]
    fn every_question_file_has_20_questions_with_distinct_ids() {
        // 세 묶음을 합쳐도 id가 겹치지 않는다(결과표에서 헷갈리지 않게)
        let mut ids = std::collections::HashSet::new();
        for file in [QUESTIONS, HOLDOUT_QUESTIONS, PARENT_QUESTIONS] {
            let questions = parse_questions(file).unwrap();
            assert_eq!(questions.len(), 20);
            ids.extend(questions.into_iter().map(|q| q.id));
        }
        assert_eq!(ids.len(), 60);
    }

    #[test]
    fn no_parent_question_may_be_offered_white_carnations() {
        // 이 묶음은 살아 계신 부모님과 어른께 드리는 꽃만 묻는다
        for q in parse_questions(PARENT_QUESTIONS).unwrap() {
            assert!(!allows_white_carnation(&q.request), "{}", q.request);
        }
    }

    #[test]
    fn the_report_shows_marks_and_the_summary() {
        let attempts = [Some(1), Some(3), None];
        let rows: Vec<Row> = scores()
            .into_iter()
            .enumerate()
            .map(|(i, score)| Row {
                id: format!("q0{}", i + 1),
                request: "꽃".into(),
                score,
                bouquet: "round s kraft: rose/red×5".into(),
                price: Some(PriceRange {
                    min_won: 17_000,
                    max_won: 29_000,
                }),
                duration_ms: Some(1_500),
                attempts: attempts[i],
                note: "이유".into(),
            })
            .collect();
        let report = render_report("qwen-test", &rows, &summarize(&scores()));
        for text in [
            "qwen-test",
            "✓",
            "✗",
            "-",
            "형식 3/3",
            "예산 1/2",
            "여러 종류 2/3",
            "17,000~29,000원",
            "다시 물음 1/3",
            "3번째 답",
            "1번째 답",
        ] {
            assert!(report.contains(text), "{text} 없음:\n{report}");
        }
    }
}

//! 운영자용 사용 통계(Phase 29): 한국 날짜별 새 미리보기 수, 사진 성공·실패, 대기 시간.
//! `just stats [일수]`로 본다. 개인정보(IP 등)는 쓰지 않고 숫자만 센다. 지운 미리보기(Phase 26)는 세지 않는다.

use sqlx::PgPool;

/// 하루(또는 합계) 숫자
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayStats {
    /// 한국 날짜 "2026-12-16". 합계 줄은 "합계"
    pub day: String,
    /// 새 미리보기 수
    pub previews: i64,
    pub front_done: i64,
    pub front_failed: i64,
    /// 대기 중이거나 만드는 중인 정면 사진
    pub front_unfinished: i64,
    /// 끝난 정면 사진의 대기 시간(작업이 생긴 때부터 끝날 때까지, 초). 없으면 None
    pub wait_median_secs: Option<i64>,
    pub wait_max_secs: Option<i64>,
    pub left_done: i64,
    pub left_failed: i64,
}

/// 날짜별 줄(오래된 날부터)과 그 기간 전체 합계
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats {
    pub days: Vec<DayStats>,
    pub total: DayStats,
}

/// 통계를 낼 수 없는 이유
#[derive(Debug, thiserror::Error)]
pub enum StatsError {
    #[error("일수는 1~365일이어야 한다(받은 값: {0})")]
    BadDays(u32),
    #[error("DB 오류: {0}")]
    Db(#[from] sqlx::Error),
}

/// `at`(기준 시각)이 속한 한국 날짜를 포함해 거꾸로 `days`일의 숫자를 센다.
/// `at`은 PostgreSQL이 읽는 시각 글자다. 명령은 "now"(지금), 테스트는 정한 시각을 넘긴다
pub async fn daily_stats(pool: &PgPool, days: u32, at: &str) -> Result<Stats, StatsError> {
    if !(1..=365).contains(&days) {
        return Err(StatsError::BadDays(days));
    }
    // 한 번의 SQL로 날짜별 줄과 합계 줄을 함께 센다.
    // GROUPING SETS ((day), ()): 날짜별로 한 번, 전체로 한 번 묶는다. 전체 줄은 day가 NULL이다.
    // 날짜는 한국 시간으로 자른다(AT TIME ZONE 'Asia/Seoul'). 사진 작업의 날짜는 작업이 생긴 때다
    let rows: Vec<Row> = sqlx::query_as(
        "WITH bounds AS (
             SELECT ($2::timestamptz AT TIME ZONE 'Asia/Seoul')::date AS last_day
         ),
         days AS (
             SELECT (last_day - g)::date AS day FROM bounds, generate_series(0, $1 - 1) AS g
         ),
         p AS (
             SELECT (created_at AT TIME ZONE 'Asia/Seoul')::date AS day FROM previews
         ),
         pw AS (
             SELECT day, count(*) AS n
             FROM p WHERE day IN (SELECT day FROM days)
             GROUP BY GROUPING SETS ((day), ())
         ),
         j AS (
             SELECT (created_at AT TIME ZONE 'Asia/Seoul')::date AS day, view, status,
                    extract(epoch FROM finished_at - created_at) AS wait
             FROM photo_jobs
         ),
         jw AS (
             SELECT day,
                    count(*) FILTER (WHERE view = 'front' AND status = 'done') AS front_done,
                    count(*) FILTER (WHERE view = 'front' AND status = 'failed') AS front_failed,
                    count(*) FILTER (WHERE view = 'front' AND status IN ('queued', 'running')) AS front_unfinished,
                    round(percentile_cont(0.5) WITHIN GROUP (ORDER BY wait)
                          FILTER (WHERE view = 'front' AND status = 'done'))::bigint AS wait_median,
                    round(max(wait) FILTER (WHERE view = 'front' AND status = 'done'))::bigint AS wait_max,
                    count(*) FILTER (WHERE view = 'left' AND status = 'done') AS left_done,
                    count(*) FILTER (WHERE view = 'left' AND status = 'failed') AS left_failed
             FROM j WHERE day IN (SELECT day FROM days)
             GROUP BY GROUPING SETS ((day), ())
         ),
         labels AS (
             SELECT day FROM days UNION ALL SELECT NULL::date
         )
         -- IS NOT DISTINCT FROM: NULL끼리도 같다고 본다(합계 줄끼리 잇는다)
         SELECT coalesce(l.day::text, '합계'),
                coalesce(pw.n, 0),
                coalesce(jw.front_done, 0), coalesce(jw.front_failed, 0), coalesce(jw.front_unfinished, 0),
                jw.wait_median, jw.wait_max,
                coalesce(jw.left_done, 0), coalesce(jw.left_failed, 0)
         FROM labels l
         LEFT JOIN pw ON pw.day IS NOT DISTINCT FROM l.day
         LEFT JOIN jw ON jw.day IS NOT DISTINCT FROM l.day
         ORDER BY l.day NULLS LAST",
    )
    // u32는 PostgreSQL에 같은 크기의 정수형이 없어서 i32로 바꿔 넘긴다. 1~365라 넘치지 않는다
    .bind(days as i32)
    .bind(at)
    .fetch_all(pool)
    .await?;

    // map(DayStats::from): 줄마다 아래 From 구현으로 바꾼다. 마지막 줄(NULLS LAST)이 합계다
    let mut days: Vec<DayStats> = rows.into_iter().map(DayStats::from).collect();
    let total = days.pop().expect("합계 줄은 늘 있다");
    Ok(Stats { days, total })
}

// SQL 한 줄을 그대로 받는 튜플. 칸 순서는 위 SELECT와 같다
type Row = (
    String,
    i64,
    i64,
    i64,
    i64,
    Option<i64>,
    Option<i64>,
    i64,
    i64,
);

// From: 한 타입을 다른 타입으로 바꾸는 표준 트레이트. 구현해 두면 DayStats::from(row)나 row.into()로 쓴다
impl From<Row> for DayStats {
    fn from(row: Row) -> Self {
        let (
            day,
            previews,
            front_done,
            front_failed,
            front_unfinished,
            wait_median_secs,
            wait_max_secs,
            left_done,
            left_failed,
        ) = row;
        DayStats {
            day,
            previews,
            front_done,
            front_failed,
            front_unfinished,
            wait_median_secs,
            wait_max_secs,
            left_done,
            left_failed,
        }
    }
}

/// 운영자가 터미널에서 읽을 표. 한글은 터미널에서 두 칸이라 너비를 맞추지 않고 `|`로 칸을 나눈다
pub fn render_table(stats: &Stats) -> String {
    let mut out = String::from(
        "날짜 | 미리보기 | 정면 완료 | 정면 실패 | 정면 미완료 | 대기 중앙값 | 대기 최대 | 왼쪽 완료 | 왼쪽 실패\n",
    );
    // chain: 날짜별 줄 뒤에 합계 줄 하나를 이어 붙여 같은 모양으로 쓴다. once는 값 하나짜리 반복자
    for d in stats.days.iter().chain(std::iter::once(&stats.total)) {
        out.push_str(&format!(
            "{} | {} | {} | {} | {} | {} | {} | {} | {}\n",
            d.day,
            d.previews,
            d.front_done,
            d.front_failed,
            d.front_unfinished,
            minutes(d.wait_median_secs),
            minutes(d.wait_max_secs),
            d.left_done,
            d.left_failed,
        ));
    }
    out
}

/// 대기 시간(초)을 "분:초"로. 한 시간이 넘어도 분으로 센다. 없으면 "-"
fn minutes(secs: Option<i64>) -> String {
    match secs {
        // {:02}: 두 자리로, 모자라면 앞을 0으로 채운다(5 → "05")
        Some(secs) => format!("{}:{:02}", secs / 60, secs % 60),
        None => "-".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(
        day: &str,
        previews: i64,
        done: i64,
        median: Option<i64>,
        max: Option<i64>,
        left_done: i64,
    ) -> DayStats {
        DayStats {
            day: day.into(),
            previews,
            front_done: done,
            front_failed: 0,
            front_unfinished: 0,
            wait_median_secs: median,
            wait_max_secs: max,
            left_done,
            left_failed: 0,
        }
    }

    #[test]
    fn a_table_has_a_header_one_line_per_day_and_the_total() {
        let stats = Stats {
            days: vec![
                day("2026-12-15", 1, 1, Some(60), Some(60), 0),
                day("2026-12-16", 2, 2, Some(125), Some(300), 1),
            ],
            total: day("합계", 3, 3, Some(125), Some(300), 1),
        };
        // "\ 로 끝나는 첫 줄: 역슬래시 바로 뒤의 줄바꿈은 문자열에 넣지 않는다(여러 줄 기대값을 보기 좋게 쓰려고)
        assert_eq!(
            render_table(&stats),
            "\
날짜 | 미리보기 | 정면 완료 | 정면 실패 | 정면 미완료 | 대기 중앙값 | 대기 최대 | 왼쪽 완료 | 왼쪽 실패
2026-12-15 | 1 | 1 | 0 | 0 | 1:00 | 1:00 | 0 | 0
2026-12-16 | 2 | 2 | 0 | 0 | 2:05 | 5:00 | 1 | 0
합계 | 3 | 3 | 0 | 0 | 2:05 | 5:00 | 1 | 0
"
        );
    }

    #[test]
    fn no_wait_is_a_dash() {
        assert_eq!(minutes(None), "-");
    }

    #[test]
    fn waits_are_minutes_and_two_digit_seconds() {
        assert_eq!(minutes(Some(0)), "0:00");
        assert_eq!(minutes(Some(59)), "0:59");
        assert_eq!(minutes(Some(3_725)), "62:05");
    }
}

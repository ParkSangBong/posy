//! 포장지와 리본. 변형(`Form`)마다 종이를 자른 모양과 묶는 방법이 다르다.
//! 길이는 모두 mm이고 원점은 꽃 무리의 가운데다. 픽셀로 옮기는 것은 `frame`이 한다.

use bouquet_core::form::{Form, Paper};
use bouquet_core::layout::{PlacedFlower, Scene};

use crate::assets::RenderError;

/// 묶는 방법
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tie {
    /// 리본 매듭. 값은 고리 한쪽의 길이(mm)
    Bow(f64),
    /// 가는 노끈
    Twine,
}

/// 종이를 자르고 접은 모양. 가로는 종이 절반 폭의 비율이고,
/// 세로는 -1이 종이 맨 위, 0이 꽃 무리 가운데, 1이 묶는 점이다
#[derive(Debug, Clone, Copy)]
struct Cut {
    /// 뒤 종이의 윗선. 왼쪽 끝에서 오른쪽 끝으로
    back: &'static [(f64, f64)],
    /// 윗선을 둥글게 잇는가(깃). 아니면 각지게 잇는다
    round: bool,
    /// 앞 종이가 시작하는 높이 (왼쪽 끝, 오른쪽 끝)
    rim: (f64, f64),
    /// 앞 종이의 폭 ÷ 종이 폭
    front_width: f64,
    /// 앞 종이 가운데가 묶는 점 쪽으로 벌어진 정도. 0이면 꽃 바로 아래까지 덮고 1이면 묶는 점까지 벌어진다
    open: f64,
    /// 묶은 아래 종이의 폭 ÷ 종이 폭. 0이면 종이 대신 줄기가 보인다
    flare: f64,
    /// 앞 종이 위로 흰 속지가 살짝 보이는가
    tissue: bool,
    tie: Tie,
}

fn cut(form: Form) -> Cut {
    let plain = Cut {
        back: &[],
        round: false,
        rim: (0.10, 0.10),
        front_width: 1.0,
        open: 0.0,
        flare: 0.4,
        tissue: false,
        tie: Tie::Bow(36.0),
    };
    // ..plain: 적지 않은 칸은 plain의 값을 쓴다 (JS의 { ...plain, back }와 비슷하다)
    match form {
        Form::Skirt => Cut {
            back: &[
                (-1.0, 0.10),
                (-0.92, -0.45),
                (-0.55, -0.85),
                (-0.12, -0.72),
                (0.28, -1.0),
                (0.72, -0.70),
                (1.0, 0.05),
            ],
            flare: 0.62,
            ..plain
        },
        Form::Collar => Cut {
            back: &[
                (-1.0, 0.20),
                (-1.05, -0.20),
                (-0.86, -0.62),
                (-0.50, -0.82),
                (-0.16, -1.0),
                (0.24, -0.88),
                (0.58, -0.92),
                (0.90, -0.52),
                (1.05, -0.12),
                (1.0, 0.24),
            ],
            round: true,
            rim: (0.24, 0.28),
            flare: 0.36,
            ..plain
        },
        Form::Standing => Cut {
            back: &[
                (-1.0, 0.0),
                (-1.04, -0.62),
                (-0.62, -0.48),
                (-0.34, -1.0),
                (0.06, -0.60),
                (0.46, -0.94),
                (0.70, -0.44),
                (1.04, -0.72),
                (1.0, 0.0),
            ],
            rim: (0.04, 0.0),
            flare: 0.34,
            tie: Tie::Bow(46.0),
            ..plain
        },
        Form::Cone => Cut {
            back: &[
                (-1.0, 0.05),
                (-0.86, -0.62),
                (-0.30, -0.74),
                (0.15, -1.0),
                (0.74, -0.66),
                (1.0, 0.0),
            ],
            rim: (0.05, 0.14),
            flare: 0.38,
            tissue: true,
            tie: Tie::Bow(28.0),
            ..plain
        },
        Form::Funnel => Cut {
            back: &[
                (-1.0, -0.40),
                (-0.62, -0.60),
                (-0.56, -0.92),
                (0.30, -1.0),
                (0.44, -0.72),
                (1.0, -0.52),
            ],
            rim: (-0.06, -0.10),
            open: 0.35,
            flare: 0.42,
            ..plain
        },
        Form::Diagonal => Cut {
            back: &[
                (-1.0, 0.20),
                (-0.94, -0.50),
                (-0.30, -0.72),
                (0.36, -1.0),
                (0.86, -0.55),
                (1.0, 0.05),
            ],
            rim: (0.16, 0.34),
            flare: 0.0,
            tie: Tie::Bow(30.0),
            ..plain
        },
        Form::TallBack => Cut {
            back: &[
                (-1.0, 0.02),
                (-0.50, -0.50),
                (0.0, -1.0),
                (0.52, -0.48),
                (1.0, 0.0),
            ],
            rim: (0.06, 0.04),
            open: 0.55,
            flare: 0.40,
            ..plain
        },
        Form::FromAbove => Cut {
            back: &[
                (-0.95, -0.25),
                (-0.80, -0.72),
                (-0.30, -0.90),
                (0.12, -1.0),
                (0.62, -0.84),
                (0.98, -0.35),
                (0.92, 0.18),
                (1.0, 0.55),
                (0.55, 0.92),
                (0.05, 1.0),
                (-0.50, 0.90),
                (-0.90, 0.62),
                (-1.0, 0.15),
            ],
            ..plain
        },
        Form::Leaning => Cut {
            back: &[
                (-1.0, 0.10),
                (-0.98, -0.55),
                (-0.64, -1.0),
                (-0.12, -0.60),
                (0.42, -0.72),
                (1.0, -0.05),
            ],
            rim: (0.04, 0.26),
            flare: 0.30,
            tie: Tie::Twine,
            ..plain
        },
        Form::Envelope => Cut {
            back: &[
                (-1.0, 0.0),
                (-1.04, -0.36),
                (-0.68, -0.88),
                (-0.10, -0.70),
                (0.42, -1.0),
                (1.05, -0.42),
                (1.0, 0.02),
            ],
            rim: (0.0, 0.10),
            open: 0.25,
            flare: 0.44,
            tissue: true,
            ..plain
        },
        Form::Wings => Cut {
            back: &[
                (-0.46, 0.42),
                (-0.30, 0.05),
                (0.03, -0.42),
                (0.34, 0.0),
                (0.46, 0.38),
            ],
            rim: (0.58, 0.52),
            front_width: 0.46,
            open: 0.3,
            flare: 0.24,
            tie: Tie::Twine,
            ..plain
        },
        Form::Sleeve => Cut {
            back: &[(-1.0, 0.0), (-0.60, -0.45), (0.34, -0.62), (1.0, -0.12)],
            rim: (0.16, 0.10),
            open: 0.15,
            flare: 0.46,
            tie: Tie::Bow(24.0),
            ..plain
        },
    }
}

/// 묶는 점에서 모인 줄기의 절반 폭(mm)
const NECK: f64 = 9.0;

// 비율로 적은 점을 mm로. 위쪽(음수)은 종이 맨 위까지, 아래쪽(양수)은 묶는 점까지가 1이다
fn to_mm(form: Form, paper: &Paper, (u, v): (f64, f64)) -> (f64, f64) {
    // 위에서 본 종이는 묶는 점이 보이지 않아서 아래쪽도 위쪽만큼 펼친다
    let down = if form == Form::FromAbove {
        -paper.top
    } else {
        paper.tie
    };
    let y = if v < 0.0 { v * -paper.top } else { v * down };
    (u * paper.half_width, y)
}

/// 종이의 바깥선을 이루는 점들(mm), 한 바퀴 도는 순서로. 캔버스에 맞추고, 종이 안팎을 가를 때 쓴다
pub fn outline(form: Form, paper: &Paper) -> Vec<(f64, f64)> {
    let cut = cut(form);
    let mut points: Vec<(f64, f64)> = cut.back.iter().map(|p| to_mm(form, paper, *p)).collect();
    if form == Form::Wings {
        points.extend(
            WINGS
                .iter()
                .flat_map(|wing| wing.iter().map(|p| to_mm(form, paper, *p))),
        );
    }
    if form != Form::FromAbove {
        // 뒤 종이가 끝난 쪽의 발부터 잇는다. 반대쪽부터 이으면 바깥선이 꼬인다
        let half = paper.half_width * cut.flare;
        let ends_right = points[points.len() - 1].0 > points[0].0;
        let near = if ends_right { half } else { -half };
        points.extend([(near, paper.bottom), (-near, paper.bottom)]);
    }
    points
}

/// 앞 종이의 윗선. 양 끝(rim)에서 가운데(dip)로 내려가는 포물선이다
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrontLine {
    pub half_width: f64,
    pub rim: (f64, f64),
    pub dip: f64,
}

impl FrontLine {
    /// 가로 위치 x에서 윗선의 y
    pub fn y_at(&self, x: f64) -> f64 {
        let rim = if x < 0.0 { self.rim.0 } else { self.rim.1 };
        let t = (x / self.half_width).powi(2).min(1.0);
        self.dip * (1.0 - t) + rim * t
    }
}

/// 꽃 가운데에서 반지름의 이만큼 아래까지는 앞 종이가 덮지 않는다
const SHOWN_BELOW_MIDDLE: f64 = 0.45;

/// 앞 종이의 윗선을 정한다. 어떤 꽃의 가운데도 덮지 않는다. 위에서 본 종이에는 앞 종이가 없다
pub fn front_line(form: Form, paper: &Paper, heads: &[&PlacedFlower]) -> Option<FrontLine> {
    if form == Form::FromAbove {
        return None;
    }
    let cut = cut(form);
    let y = |v| to_mm(form, paper, (0.0, v)).1;
    let mut line = FrontLine {
        half_width: paper.half_width * cut.front_width,
        rim: (y(cut.rim.0), y(cut.rim.1)),
        dip: 0.0,
    };
    // 포물선 y = dip·(1-t) + rim·t 가 꽃마다 보여야 하는 곳보다 아래에 있으려면 dip이 얼마여야 하는가
    let lowest = heads
        .iter()
        .map(|f| {
            let t = (f.x_mm / line.half_width).powi(2).min(0.95);
            let rim = if f.x_mm < 0.0 { line.rim.0 } else { line.rim.1 };
            let must_show = f.y_mm + f.diameter_mm / 2.0 * SHOWN_BELOW_MIDDLE;
            (must_show - rim * t) / (1.0 - t)
        })
        .fold(0.0, f64::max);
    // 묶는 점 가까이까지 벌어질 수 있지만 넘어가지는 않는다
    let deepest = paper.tie - NECK;
    line.dip = (lowest + (deepest - lowest) * cut.open).min(deepest);
    Some(line)
}

/// 종이와 리본의 SVG 조각 두 개. 꽃을 사이에 두고 그린다
#[derive(Debug, Clone, PartialEq)]
pub struct WrapSvg {
    /// 꽃보다 먼저 그린다: 묶은 아래 종이, 뒤 종이, 줄기
    pub behind: String,
    /// 꽃 다음에 그린다: 속지, 앞 종이, 리본
    pub front: String,
}

/// 한 송이 고깔의 흰 속지. 줄기 양옆으로 날개처럼 벌어진다.
/// 날개 하나는 점 다섯 개다: 시작 → (당기는 점) → 날개 끝 → (당기는 점) → 끝
const WINGS: [[(f64, f64); 5]; 2] = [
    [
        (-0.03, 0.74),
        (-0.22, 0.30),
        (-1.0, -0.32),
        (-1.0, 0.36),
        (-0.16, 0.92),
    ],
    [
        (0.03, 0.74),
        (0.24, 0.20),
        (1.0, -0.62),
        (1.04, 0.30),
        (0.16, 0.92),
    ],
];

const TISSUE: &str = "#FBFAF6";
const STEM_GREENS: [&str; 3] = ["#6E8F55", "#7C9B62", "#5F8049"];

/// 장면의 종이·줄기·리본을 그린다. `hex`는 종이 색 "#RRGGBB"
pub fn wrap_svg(scene: &Scene, hex: &str) -> Result<WrapSvg, RenderError> {
    // 종이 색을 밝게·어둡게 한 색. 형식이 잘못되면 첫 번째에서 `?`로 에러를 돌려준다
    let color = |k: f64| {
        shade(hex, k).ok_or_else(|| RenderError::BadColor {
            hex: hex.to_string(),
        })
    };
    let (back_color, line_color) = (color(-0.07)?, color(-0.3)?);
    let form = scene.form;
    let paper = scene.paper();
    let heads = scene.heads();
    let cut = cut(form);
    // 종이 한 장: 색을 칠하고 그 위에 왼쪽에서 드는 빛을 덮는다
    let sheet = |class: &str, d: &str, fill: &str| {
        format!(
            r#"<path class="{class}" d="{d}" fill="{fill}" stroke="{line_color}" stroke-width="0.4" stroke-opacity="0.5" filter="url(#shadow)"/><path d="{d}" fill="url(#light)"/>"#
        )
    };
    let at = |p: (f64, f64)| to_mm(form, &paper, p);

    let mut behind = String::from(
        r##"<defs><linearGradient id="light" x1="0" y1="0" x2="1" y2="0.3"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.32"/><stop offset="0.45" stop-color="#FFFFFF" stop-opacity="0"/><stop offset="1" stop-color="#000000" stop-opacity="0.15"/></linearGradient></defs>"##,
    );
    if form == Form::FromAbove {
        // 위에서 본 종이: 넓은 종이 위에 조금 작은 종이를 어긋나게 겹친다
        let outer: Vec<(f64, f64)> = cut.back.iter().map(|p| at(*p)).collect();
        let (sin, cos) = 25_f64.to_radians().sin_cos();
        let inner: Vec<(f64, f64)> = outer
            .iter()
            .map(|(x, y)| ((x * cos - y * sin) * 0.78, (x * sin + y * cos) * 0.78))
            .collect();
        for (sheet_edge, fill) in [(&outer, back_color.as_str()), (&inner, hex)] {
            behind += &sheet("back", &closed(sheet_edge), fill);
            behind += &creases(sheet_edge);
        }
        return Ok(WrapSvg {
            behind,
            front: String::new(),
        });
    }

    let (w, tie) = (paper.half_width, paper.tie);
    // 묶은 아래: 종이 자락, 또는 잘린 줄기 끝
    if cut.flare > 0.0 {
        behind += &sheet("tail", &tail(w * cut.flare, tie, paper.bottom), &back_color);
    } else {
        let n = heads.len().clamp(3, 11);
        for i in 0..n {
            let side = i as f64 / (n - 1) as f64 * 2.0 - 1.0;
            behind += &format!(
                r#"<path d="M{:.1} {tie:.1} L{:.1} {:.1}" stroke="{}" stroke-width="4" stroke-linecap="round"/>"#,
                side * NECK * 0.7,
                side * 24.0,
                paper.bottom - 6.0 * (i % 3) as f64,
                STEM_GREENS[i % 3],
            );
        }
    }

    // 뒤 종이: 윗선에서 묶는 점으로 오므라든다
    let edge: Vec<(f64, f64)> = cut.back.iter().map(|p| at(*p)).collect();
    let (left, right) = (edge[0], edge[edge.len() - 1]);
    let top = if cut.round {
        smooth(&edge)
    } else {
        straight(&edge)
    };
    behind += &sheet(
        "back",
        &format!(
            "{top} {} L{:.1} {tie:.1} {} Z",
            narrow(right, tie),
            -NECK,
            widen(left, tie),
        ),
        &back_color,
    );
    // 윗선의 봉우리마다 접힌 자국
    for peak in edge
        .windows(3)
        .filter(|e| e[1].1 < e[0].1 && e[1].1 < e[2].1)
    {
        let (x, y) = peak[1];
        behind += &fold((x, y + 3.0), (x * 0.55, y * 0.25), &line_color);
    }
    if form == Form::Wings {
        for wing in WINGS {
            // map: 배열의 칸마다 같은 일을 해서 길이가 같은 새 배열을 만든다
            let [start, pull, tip, pull_back, end] = wing.map(at);
            let d = format!(
                "M{:.1} {:.1} Q{:.1} {:.1} {:.1} {:.1} Q{:.1} {:.1} {:.1} {:.1} Z",
                start.0,
                start.1,
                pull.0,
                pull.1,
                tip.0,
                tip.1,
                pull_back.0,
                pull_back.1,
                end.0,
                end.1
            );
            behind += &sheet("tissue", &d, TISSUE);
        }
    }
    // 줄기: 꽃마다 묶는 점까지
    for (i, f) in heads.iter().enumerate() {
        behind += &format!(
            r#"<path class="stem" d="M{:.1} {:.1} Q{:.1} {:.1} {:.1} {tie:.1}" fill="none" stroke="{}" stroke-width="3.4" stroke-linecap="round"/>"#,
            f.x_mm,
            f.y_mm,
            f.x_mm * 0.35,
            (f.y_mm + tie) / 2.0,
            f.x_mm / w * NECK,
            STEM_GREENS[i % 3],
        );
    }

    let mut front = String::new();
    // front_line은 위에서 본 종이만 None이고, 그 경우는 앞에서 돌려보냈다
    if let Some(line) = front_line(form, &paper, &heads) {
        if cut.tissue {
            // 속지는 앞 종이 위로 조금만 나온다
            let raised = FrontLine {
                rim: (line.rim.0 - 6.0, line.rim.1 - 6.0),
                dip: line.dip - 8.0,
                ..line
            };
            front += &sheet("tissue", &flap(&raised, -1.0, tie), TISSUE);
            front += &sheet("tissue", &flap(&raised, 1.0, tie), TISSUE);
        }
        // 오른쪽 자락 위에 왼쪽 자락이 겹친다
        front += &sheet("front", &flap(&line, 1.0, tie), hex);
        front += &sheet("front", &flap(&line, -1.0, tie), hex);
    }
    front += &fastening(cut.tie, tie, hex);
    Ok(WrapSvg { behind, front })
}

// 점들을 곧은 선으로 잇는다
fn straight(points: &[(f64, f64)]) -> String {
    let mut d = format!("M{:.1} {:.1}", points[0].0, points[0].1);
    for (x, y) in &points[1..] {
        d += &format!(" L{x:.1} {y:.1}");
    }
    d
}

// 점들을 둥글게 잇는다. 이웃한 점의 가운데를 지나고, 점은 곡선을 당기는 자리가 된다
fn smooth(points: &[(f64, f64)]) -> String {
    let mut d = format!("M{:.1} {:.1}", points[0].0, points[0].1);
    for pair in points[1..].windows(2) {
        let (a, b) = (pair[0], pair[1]);
        d += &format!(
            " Q{:.1} {:.1} {:.1} {:.1}",
            a.0,
            a.1,
            (a.0 + b.0) / 2.0,
            (a.1 + b.1) / 2.0
        );
    }
    let last = points[points.len() - 1];
    d + &format!(" L{:.1} {:.1}", last.0, last.1)
}

fn closed(points: &[(f64, f64)]) -> String {
    straight(points) + " Z"
}

// 종이 옆선: 넓은 곳(from)에서 오른쪽 목으로 오므라든다. 앞 점에 이어 붙인다
fn narrow(from: (f64, f64), tie: f64) -> String {
    let drop = tie - from.1;
    format!(
        "C{:.1} {:.1} {:.1} {:.1} {NECK:.1} {tie:.1}",
        from.0,
        from.1 + drop * 0.38,
        from.0 * 0.40,
        from.1 + drop * 0.80,
    )
}

// narrow를 거꾸로: 목에서 넓은 곳(to)으로 벌어진다
fn widen(to: (f64, f64), tie: f64) -> String {
    let drop = tie - to.1;
    format!(
        "C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
        to.0 * 0.40,
        to.1 + drop * 0.80,
        to.0,
        to.1 + drop * 0.38,
        to.0,
        to.1
    )
}

// 앞 종이 자락 하나. side가 -1이면 왼쪽, 1이면 오른쪽이다. 가운데를 조금 넘어가서 서로 겹친다
fn flap(line: &FrontLine, side: f64, tie: f64) -> String {
    let rim = if side < 0.0 { line.rim.0 } else { line.rim.1 };
    let outer = (line.half_width * side, rim);
    let inner = -line.half_width * 0.16 * side;
    // 포물선은 2차 베지에 곡선과 똑같다: 가운데 조절점은 (반쯤, dip)
    format!(
        "M{:.1} {:.1} Q{:.1} {:.1} 0 {:.1} L{inner:.1} {:.1} L{:.1} {tie:.1} L{:.1} {tie:.1} {} Z",
        outer.0,
        outer.1,
        outer.0 / 2.0,
        line.dip,
        line.dip,
        line.dip + (tie - line.dip) * 0.18,
        -NECK * side,
        NECK * side,
        widen(outer, tie),
    )
}

// 묶은 아래로 퍼지는 종이 자락
fn tail(half: f64, tie: f64, bottom: f64) -> String {
    let drop = bottom - tie;
    format!(
        "M{:.1} {tie:.1} C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1} L{:.1} {:.1} L{:.1} {bottom:.1} L{half:.1} {:.1} C{:.1} {:.1} {:.1} {:.1} {NECK:.1} {tie:.1} Z",
        -NECK,
        -NECK * 1.6,
        tie + drop * 0.35,
        -half * 0.9,
        tie + drop * 0.7,
        -half,
        bottom - drop * 0.03,
        -half * 0.3,
        bottom - drop * 0.06,
        half * 0.25,
        bottom - drop * 0.04,
        half * 0.9,
        tie + drop * 0.7,
        NECK * 1.6,
        tie + drop * 0.35,
    )
}

// 종이가 접힌 자국
fn fold(from: (f64, f64), to: (f64, f64), color: &str) -> String {
    format!(
        r#"<path d="M{:.1} {:.1} L{:.1} {:.1}" stroke="{color}" stroke-width="0.9" stroke-opacity="0.35" fill="none"/>"#,
        from.0, from.1, to.0, to.1
    )
}

// 구겨진 종이의 면. 모서리에서 가운데 쪽으로 이어지는 삼각형을 밝게, 어둡게 번갈아 칠한다
fn creases(edge: &[(f64, f64)]) -> String {
    let n = edge.len();
    (0..n)
        .map(|i| {
            let (a, b) = (edge[i], edge[(i + 1) % n]);
            // 안쪽 꼭짓점의 깊이를 달리해서 주름이 고르지 않게 한다
            let depth = 0.30 + 0.12 * (i % 3) as f64;
            let c = ((a.0 + b.0) / 2.0 * depth, (a.1 + b.1) / 2.0 * depth);
            let (fill, opacity) = if i % 2 == 0 {
                ("#FFFFFF", 0.10)
            } else {
                ("#000000", 0.05)
            };
            format!(
                r#"<path d="{}" fill="{fill}" fill-opacity="{opacity}"/>"#,
                closed(&[a, b, c])
            )
        })
        .collect()
}

// 묶는 점의 리본이나 노끈
fn fastening(kind: Tie, tie: f64, hex: &str) -> String {
    match kind {
        Tie::Twine => {
            let mut turns = String::from(
                r##"<g class="ribbon" fill="none" stroke="#A47C50" stroke-width="1.7" stroke-linecap="round" filter="url(#shadow)" "##,
            );
            turns += &format!(r#"transform="translate(0 {tie:.1})">"#);
            for i in 0..4 {
                let y = f64::from(i) * 3.0 - 5.0;
                turns += &format!(
                    r#"<path d="M{:.1} {y:.1} Q0 {:.1} {:.1} {:.1}"/>"#,
                    -NECK - 2.0,
                    y + 3.0,
                    NECK + 2.0,
                    y - 1.0
                );
            }
            turns + r#"<path d="M2 4 Q10 16 6 32 M0 4 Q-12 14 -16 26"/></g>"#
        }
        Tie::Bow(size) => format!(
            r##"<g class="ribbon" fill="{}" stroke="#00000022" stroke-width="{:.3}" filter="url(#shadow)" transform="translate(0 {tie:.1}) scale({size:.1})"><path d="M-0.05 0 C-0.25 0.58 -0.52 0.92 -0.62 1.42 L-0.33 1.33 C-0.22 0.83 0 0.5 0.07 0 Z"/><path d="M0.02 0 C0.2 0.5 0.33 1 0.38 1.67 L0.65 1.55 C0.55 0.92 0.28 0.42 0.12 0 Z"/><path d="M0 0 C-0.5 -0.58 -1.08 -0.42 -1 -0.04 C-0.93 0.28 -0.42 0.22 0 0 Z"/><path d="M0 0 C0.5 -0.55 1.05 -0.38 0.97 -0.02 C0.9 0.3 0.42 0.22 0 0 Z"/><circle r="0.16"/></g>"##,
            ribbon_color(hex),
            0.6 / size,
        ),
    }
}

// 밝은 종이에는 분홍 리본, 나머지에는 크림색 리본. 흰 종이에 크림색을 두면 보이지 않는다
fn ribbon_color(hex: &str) -> &'static str {
    // 빨강·초록·파랑의 평균이 235(0xEB)보다 밝으면 흰 종이로 본다
    let bright = (1..7)
        .step_by(2)
        .filter_map(|i| hex.get(i..i + 2))
        .filter_map(|c| u32::from_str_radix(c, 16).ok())
        .sum::<u32>()
        > 235 * 3;
    if bright { "#D9A3A6" } else { "#F6F1E8" }
}

/// 색을 밝게(k > 0, 흰색 쪽) 또는 어둡게(k < 0, 검은색 쪽). "#RRGGBB" 형식이 아니면 None
fn shade(hex: &str, k: f64) -> Option<String> {
    // strip_prefix: 앞이 "#"이면 나머지를 Some으로, 아니면 None. `?`는 None이면 바로 None을 돌려준다
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let channel = |shift: u32| {
        let x = f64::from((value >> shift) & 0xFF);
        let y = if k >= 0.0 {
            x + (255.0 - x) * k
        } else {
            x * (1.0 + k)
        };
        // as u8: 0~255로 자른 뒤 정수로 바꾼다
        y.round().clamp(0.0, 255.0) as u8
    };
    Some(format!(
        "#{:02X}{:02X}{:02X}",
        channel(16),
        channel(8),
        channel(0)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::catalog::Role;
    use bouquet_core::form::forms_of;
    use bouquet_core::input::Shape;

    fn all_forms() -> Vec<Form> {
        [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single]
            .iter()
            .flat_map(|s| forms_of(*s))
            .copied()
            .collect()
    }

    fn head(x_mm: f64, y_mm: f64, diameter_mm: f64) -> PlacedFlower {
        PlacedFlower {
            flower: "rose".into(),
            color: "red".into(),
            role: Role::Main,
            x_mm,
            y_mm,
            diameter_mm,
            rotation_deg: 0.0,
        }
    }

    // 꽃 무리의 바깥 줄을 따라 늘어선 꽃들. 앞 종이에 가려지기 쉬운 아래쪽과 옆쪽이 모두 있다
    fn ring(half_width: f64, half_height: f64) -> Vec<PlacedFlower> {
        let r = 35.0;
        (0..12)
            .map(|i| {
                let angle = f64::from(i) * std::f64::consts::TAU / 12.0;
                head(
                    (half_width - r) * angle.cos(),
                    (half_height - r) * angle.sin(),
                    r * 2.0,
                )
            })
            .collect()
    }

    fn scene(form: Form, flowers: Vec<PlacedFlower>) -> Scene {
        Scene {
            shape: Shape::Round,
            form,
            wrapping: "kraft".into(),
            flowers,
        }
    }

    #[test]
    fn the_outline_spans_the_whole_paper() {
        for form in all_forms() {
            let paper = form.paper((120.0, 90.0));
            let points = outline(form, &paper);
            let reach = points.iter().map(|p| p.0.abs()).fold(0.0, f64::max);
            let top = points.iter().map(|p| p.1).fold(f64::MAX, f64::min);
            let bottom = points.iter().map(|p| p.1).fold(f64::MIN, f64::max);
            assert!(
                (0.9..=1.1).contains(&(reach / paper.half_width)),
                "{form:?}: {reach}"
            );
            assert!(top >= paper.top - 1e-6, "{form:?}: {top}");
            // 한 송이 변형만 꽃이 종이 위로 올라온다
            let single = forms_of(Shape::Single).contains(&form);
            assert!(top < -90.0 || single, "{form:?}: {top}");
            if form == Form::FromAbove {
                assert!(bottom > 90.0, "{form:?}: {bottom}");
            } else {
                assert!((bottom - paper.bottom).abs() < 1e-6, "{form:?}: {bottom}");
            }
        }
    }

    // 바깥선은 종이 안팎을 가를 때도 쓴다. 아래쪽 두 점을 거꾸로 이으면 선이 꼬여, 종이 위의 빈 곳을 밖으로 본다
    #[test]
    fn no_outline_crosses_itself() {
        type Point = (f64, f64);
        let turn =
            |p: Point, q: Point, r: Point| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
        // 날개 모양은 종이가 세 장으로 떨어져 있어 한 줄로 이어지지 않는다
        for form in all_forms().into_iter().filter(|f| *f != Form::Wings) {
            let points = outline(form, &form.paper((120.0, 90.0)));
            let sides: Vec<(Point, Point)> = (0..points.len())
                .map(|i| (points[i], points[(i + 1) % points.len()]))
                .collect();
            for (i, (a, b)) in sides.iter().enumerate() {
                for (c, d) in &sides[i + 1..] {
                    let crosses = turn(*a, *b, *c) * turn(*a, *b, *d) < 0.0
                        && turn(*c, *d, *a) * turn(*c, *d, *b) < 0.0;
                    assert!(!crosses, "{form:?}: {a:?}-{b:?}, {c:?}-{d:?}");
                }
            }
        }
    }

    #[test]
    fn every_form_has_its_own_outline() {
        let paper = Form::Skirt.paper((120.0, 90.0));
        let outlines: Vec<_> = all_forms().iter().map(|f| outline(*f, &paper)).collect();
        for (i, a) in outlines.iter().enumerate() {
            assert!(!outlines[i + 1..].contains(a), "{:?}", all_forms()[i]);
        }
    }

    #[test]
    fn front_paper_never_covers_the_middle_of_a_flower() {
        // 가운데가 가려진 꽃은 AI가 빠뜨리기 쉽다. 가운데에서 반지름의 0.45배 아래까지는 보여야 한다
        for form in all_forms() {
            for (half_width, half_height) in [(35.1, 35.1), (120.0, 90.0), (230.0, 180.0)] {
                let flowers = ring(half_width, half_height);
                let heads: Vec<&PlacedFlower> = flowers.iter().collect();
                let paper = form.paper((half_width, half_height));
                let Some(line) = front_line(form, &paper, &heads) else {
                    continue;
                };
                for f in &heads {
                    let covered_from = line.y_at(f.x_mm);
                    let must_show = f.y_mm + f.diameter_mm / 2.0 * 0.45;
                    assert!(
                        covered_from >= must_show - 1e-6,
                        "{form:?} {half_width}: ({:.0}, {:.0})이 {covered_from:.0}부터 가려진다",
                        f.x_mm,
                        f.y_mm
                    );
                }
                assert!(
                    line.dip < paper.tie,
                    "{form:?}: 앞 종이가 묶는 점 아래로 내려갔다"
                );
            }
        }
    }

    #[test]
    fn only_the_sheet_seen_from_above_has_no_front() {
        let flowers = ring(120.0, 90.0);
        let heads: Vec<&PlacedFlower> = flowers.iter().collect();
        for form in all_forms() {
            let line = front_line(form, &form.paper((120.0, 90.0)), &heads);
            assert_eq!(line.is_none(), form == Form::FromAbove, "{form:?}");
        }
    }

    #[test]
    fn paper_colors_come_from_the_wrapping_hex() {
        for form in all_forms() {
            let wrap = wrap_svg(&scene(form, ring(120.0, 90.0)), "#C8A27A").unwrap();
            assert!(wrap.behind.contains("#C8A27A") || wrap.front.contains("#C8A27A"));
            assert!(!wrap.behind.contains("#7A2435"));
            let red = wrap_svg(&scene(form, ring(120.0, 90.0)), "#7A2435").unwrap();
            assert_ne!(wrap, red, "{form:?}");
        }
    }

    #[test]
    fn a_bad_color_is_an_error() {
        let err = wrap_svg(&scene(Form::Skirt, ring(120.0, 90.0)), "kraft").unwrap_err();
        assert!(
            matches!(&err, RenderError::BadColor { hex } if hex == "kraft"),
            "{err:?}"
        );
    }

    #[test]
    fn a_stem_runs_from_every_flower_to_the_tie() {
        let flowers = ring(120.0, 90.0);
        for form in all_forms().into_iter().filter(|f| *f != Form::FromAbove) {
            let wrap = wrap_svg(&scene(form, flowers.clone()), "#C8A27A").unwrap();
            assert_eq!(
                wrap.behind.matches(r#"class="stem""#).count(),
                flowers.len(),
                "{form:?}"
            );
        }
    }

    #[test]
    fn the_ribbon_sits_on_the_tie_and_stands_out_from_the_paper() {
        let flowers = ring(120.0, 90.0);
        let form = Form::Skirt;
        let tie = form.paper((120.0, 90.0)).tie;
        let ribbon = |hex: &str| {
            let front = wrap_svg(&scene(form, flowers.clone()), hex).unwrap().front;
            assert!(
                front.contains(&format!(r#"transform="translate(0 {tie:.1})"#)),
                "{front}"
            );
            // class="ribbon" fill="#......"
            let at = front.find(r#"class="ribbon" fill=""#).unwrap() + 21;
            front[at..at + 7].to_string()
        };
        // 흰 종이에 크림색 리본은 보이지 않는다
        assert_ne!(ribbon("#F7F5F0"), ribbon("#C8A27A"));
        assert_eq!(ribbon("#2B2B2B"), ribbon("#C8A27A"));
    }

    #[test]
    fn shade_moves_each_channel_toward_white_or_black() {
        assert_eq!(shade("#C8A27A", 0.0).unwrap(), "#C8A27A");
        // 0x80 = 128 → 128 + (255 - 128)×0.5 = 191.5 → 192 = C0
        assert_eq!(shade("#808080", 0.5).unwrap(), "#C0C0C0");
        assert_eq!(shade("#808080", -0.5).unwrap(), "#404040");
        assert_eq!(shade("#123456", 1.0).unwrap(), "#FFFFFF");
        assert_eq!(shade("#123456", -1.0).unwrap(), "#000000");
    }

    #[test]
    fn shade_rejects_anything_but_six_hex_digits() {
        for bad in ["C8A27A", "#C8A27", "#C8A27AA", "#G8A27A", ""] {
            assert_eq!(shade(bad, 0.1), None, "{bad}");
        }
    }
}

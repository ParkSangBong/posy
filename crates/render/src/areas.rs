//! 장면에서 사진 AI에 알려 줄 자리 표를 뽑는다: 꽃 한 송이마다의 네모, 종이와 리본, 비워 둘 곳.
//! 밑그림과 같은 그림·같은 위치로 재므로, 모양 고르는 화면에서 본 배치 그대로 사진이 된다.
//! 규칙과 숫자는 데스크톱 시험에서 찾았다(ADR-0025). 안에서는 모두 밑그림의 px로 계산한다.

use bouquet_core::areas::{Area, Areas, FlowerArea};
use bouquet_core::catalog::Role;
use bouquet_core::form::Form;
use bouquet_core::layout::{PlacedFlower, Scene};

use crate::assets::{AssetLibrary, RenderError};
use crate::frame::{CANVAS_HEIGHT, CANVAS_WIDTH, Frame};
use crate::svg::{FlowerBox, SIDE_VIEW, pictures};
use crate::wrap::outline;

/// 꽃이 줄기를 따라 길게 달리는 꽃
const LONG_FLOWERS: &[&str] = &["stock", "delphinium", "freesia"];
/// 긴 꽃은 위쪽의 이만큼으로 서로 벌린다. 전체를 쓰면 자리가 서로 많이 겹쳐 AI가 몇 대를 하나로 합쳤다
const LONG_PART: f64 = 0.55;
/// 꽃이 꽃대를 따라 아래까지 이어지는 꽃. 다 벌린 뒤에 자리를 LONG_LENGTH배로 늘여 꽃의 길이를 알려 준다.
/// 위쪽만 알려 주면 AI가 그 아래를 종이로 덮어서, 꽃이 종이 사이에 한 대씩 꽂힌 것처럼 나왔다
const SPIKES: &[&str] = &["stock", "delphinium"];
const LONG_LENGTH: f64 = 1.6;
/// 이 꽃이 이만큼을 넘고 다른 꽃과 섞이면 늘이지 않는다. 위아래로 놓인 자리가 맞닿아 두세 대가 긴 한 대로 그려졌다
const MOST_SPIKES: usize = 8;
/// 꽃잎이 지름보다 넓게 벌어지는 꽃. 그림 전체를 자리로 쓴다
const WIDE_FLOWERS: &[&str] = &["lily"];
/// 튤립·카라는 그림 위쪽 끝에서 폭의 CUP_HEIGHT배까지가 꽃송이고, 그 아래는 줄기다. 꽃송이의 폭은 그림 폭의 CUP_WIDTH배다
const CUP_HEIGHT: f64 = 0.85;
const CUP_WIDTH: f64 = 0.82;
/// 묶은 곳에서 리본이 차지하는 범위(px): 양옆, 위, 아래
const RIBBON_PX: (f64, f64, f64) = (95.0, 45.0, 120.0);
/// 종이 아래쪽 끝의 절반 폭(px). 바깥 점들이 이보다 좁아도 이만큼은 종이로 본다
const FOOT_PX: f64 = 60.0;

/// 꽃이 꽃대 아래까지 성기게 이어지는 꽃. 기운 꽃대가 아래의 같은 꽃을 지나가면 AI가 긴 한 대로 그렸다.
/// 스토크는 끝이 뚜렷해서 그런 일이 없었다
const RUNS_ON: &str = "delphinium";

/// 긴 꽃의 자리를 벌릴 때 줄이는 배율(폭, 높이). 앞에서부터 해 보고, 모두 떨어지면 멈춘다
const SHRINKS: [(f64, f64); 4] = [(0.80, 0.95), (0.72, 0.85), (0.64, 0.75), (0.56, 0.66)];
/// 긴 꽃이 이보다 많으면 마지막 배율은 쓰지 않고 조금 겹치게 둔다. 더 줄이면 점처럼 흩어져 어색했다
const CROWD: usize = 12;
/// 두 대가 따로 보이려면 옆으로 폭의 이만큼 떨어지거나
const SIDE_GAP: f64 = 0.95;
/// 위아래로 높이의 이만큼 비어 있어야 한다
const COLUMN_GAP: f64 = 0.55;
/// 옆으로 벌릴 거리가 위아래로 띄울 거리의 이 배수 안이면 옆으로 벌린다
const PREFER_SIDE: f64 = 2.2;
/// 둥근 꽃 뒤로 이만큼까지는 숨어도 된다. 실제 꽃다발도 그렇다
const HIDDEN: f64 = 0.30;
/// 델피니움이 이만큼까지면 옆으로 폭의 ROOMY_GAPS배만큼 더 벌려 본다. 대각선으로 붙은 두 대가 한 대로 이어져 보였다
const FEW: usize = 8;
const ROOMY_GAPS: [f64; 3] = [1.3, 1.1, SIDE_GAP];
/// 카라·튤립·백합의 자리는 옆 꽃과 이만큼까지만 겹친다. 더 겹치면 AI가 두 송이를 하나로 그렸다
const OPEN_HIDDEN: f64 = 0.42;
/// 둥근 꽃끼리는 이만큼까지 겹쳐도 한 송이씩 그려진다
const ROUND_HIDDEN: f64 = 0.60;
/// 겹친 꽃을 밀 때, 밑그림의 자리보다 위로 이만큼(px), 꽃 무리의 맨 아래보다 아래로 이만큼(px)까지만 옮긴다
const RISE_PX: f64 = 55.0;
const DROP_PX: f64 = 12.0;
/// 한 번에 미는 거리(px)와 되풀이하는 횟수의 한도
const PUSH_PX: f64 = 1.2;
const PUSHES: usize = 900;
/// 그림 맨 위에서, 그리고 종이 양옆에서 비워 두는 거리(px)
const TOP_PX: f64 = 24.0;
const PAPER_SIDE_PX: f64 = 8.0;

/// 비워 둘 곳의 크기: 꽃 지름의 이 배수, 많아야 이만큼(px). 꽃 하나가 더 들어갈 만한 크기다
const BARE_SIZE: f64 = 1.05;
const BARE_MAX_PX: f64 = 110.0;
/// 비워 둘 곳은 많아야 이만큼만 알려 준다
const BARE_MOST: usize = 4;
/// 비워 둘 곳을 찾아 훑는 간격(px)
const GRID_PX: f64 = 8.0;
/// 긴 꽃 아래로 줄기가 지나가는 곳(px): 절반 폭, 길이
const STEM_PX: (f64, f64) = (22.0, 170.0);

/// 장면의 자리 표
pub fn areas(scene: &Scene, library: &AssetLibrary) -> Result<Areas, RenderError> {
    let frame = Frame::fit(scene);
    let pictures = pictures(scene, library)?;
    let paper = scene.paper();
    let edge: Vec<(f64, f64)> = outline(scene.form, &paper)
        .into_iter()
        .map(|(x, y)| frame.to_px(x, y))
        .collect();

    // 꽃마다 알려 줄 자리(blooms)와, 줄기까지 그림이 차지한 곳(wholes).
    // unzip: (a, b)의 목록을 a의 목록과 b의 목록으로 나눈다
    let (mut blooms, mut wholes): (Vec<Rect>, Vec<Rect>) = scene
        .flowers
        .iter()
        .zip(&pictures)
        .map(|(p, (picture, _))| (bloom(p, picture, &frame), whole(p, picture, &frame)))
        .unzip();

    // 긴 꽃만 골라 서로 벌린다. 다른 꽃은 그대로 둔다
    // partition: 조건에 맞는 것과 아닌 것, 두 목록으로 나눈다
    let (long, others): (Vec<usize>, Vec<usize>) = (0..scene.flowers.len())
        .filter(|&i| scene.flowers[i].role == Role::Main)
        .partition(|&i| LONG_FLOWERS.contains(&scene.flowers[i].flower.as_str()));
    let from: Vec<Rect> = long.iter().map(|&i| blooms[i]).collect();
    let around: Vec<Rect> = others.iter().map(|&i| wholes[i]).collect();
    let spread = spread_long_flowers(&from, &around, &edge);
    for (&i, r) in long.iter().zip(&spread) {
        blooms[i] = *r;
        wholes[i] = *r;
    }

    // 주인공 꽃을 모두 놓고, 옆 꽃과 합쳐질 만큼 겹친 것을 민다. 줄기까지의 네모(wholes)도 같은 만큼 옮긴다
    let mains: Vec<usize> = long.iter().chain(&others).copied().collect();
    let about: Vec<Bloom> = mains
        .iter()
        .map(|&i| Bloom {
            flower: &scene.flowers[i].flower,
            kind: kind(&scene.flowers[i].flower),
            // 시계 방향으로 돌린 그림은 아래로 갈수록 왼쪽으로 간다
            lean: -pictures[i].0.rotation_deg.to_radians().tan(),
        })
        .collect();
    let from: Vec<Rect> = mains.iter().map(|&i| blooms[i]).collect();
    for (&i, to) in mains.iter().zip(loosen(&from, &about, &edge)) {
        let (x, y) = (to.left - blooms[i].left, to.top - blooms[i].top);
        wholes[i] = wholes[i].moved(x, y);
        blooms[i] = to;
    }

    // 꽃 무리의 맨 아래. 주인공 꽃이 없으면(안개꽃 다발) 가지의 맨 아래
    let discs: Vec<Rect> = scene.heads().iter().map(|p| disc(p, &frame)).collect();
    let lowest = if mains.is_empty() {
        discs.iter().map(|r| r.bottom).fold(0.0, f64::max)
    } else {
        mains.iter().map(|&i| wholes[i].bottom).fold(0.0, f64::max)
    };
    // 벌리기를 마쳤으니 꽃대를 따라 이어지는 꽃의 자리를 꽃의 길이만큼 늘인다. 거의 그 꽃뿐인 다발은 많아도 늘인다.
    // 꽃대 앞을 채울 다른 꽃이 없어서 그 자리에 종이가 들어온다
    let is_spike = |i: &usize| SPIKES.contains(&scene.flowers[*i].flower.as_str());
    let spikes: Vec<usize> = long.iter().copied().filter(is_spike).collect();
    let rest = mains.len() - spikes.len();
    if spikes.len() <= MOST_SPIKES || rest * 4 < spikes.len() {
        for i in spikes {
            blooms[i] = full_length(blooms[i], lowest);
            wholes[i] = blooms[i];
        }
    }

    // 꽃 무리의 크기와 가운데로, 꽃이 하나 더 들어갈 만한 빈 종이를 찾는다
    let mean = |of: fn(&Rect) -> f64| discs.iter().map(of).sum::<f64>() / discs.len() as f64;
    let stems = long.iter().map(|&i| {
        let (r, (half, length)) = (blooms[i], STEM_PX);
        let (x, _) = r.middle();
        Rect::around([(x - half, r.bottom), (x + half, r.bottom + length)])
    });
    let bare = bare_spots(
        &wholes.iter().copied().chain(stems).collect::<Vec<_>>(),
        (mean(Rect::width) * BARE_SIZE).min(BARE_MAX_PX),
        (mean(|r| r.middle().0), mean(|r| r.middle().1)),
        lowest,
        &edge,
    );

    let (foot_x, foot_y) = frame.to_px(0.0, paper.bottom);
    let foot = [(foot_x - FOOT_PX, foot_y), (foot_x + FOOT_PX, foot_y)];
    let ((tie_x, tie_y), (side, above, below)) = (frame.to_px(0.0, paper.tie), RIBBON_PX);
    let ribbon = Rect::around([(tie_x - side, tie_y - above), (tie_x + side, tie_y + below)]);
    Ok(Areas {
        form: scene.form,
        paper: Rect::around(edge.into_iter().chain(foot)).to_area(),
        // then: 조건이 맞을 때만 값을 만들어 Some으로 감싼다
        ribbon: (scene.form != Form::FromAbove).then(|| ribbon.to_area()),
        flowers: scene
            .flowers
            .iter()
            .zip(&blooms)
            .map(|(p, r)| FlowerArea {
                flower: p.flower.clone(),
                color: p.color.clone(),
                area: r.to_area(),
            })
            .collect(),
        bare: bare.into_iter().map(Rect::to_area).collect(),
    })
}

/// 밑그림 위의 네모(px)
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Rect {
    /// 점들을 모두 담는 가장 작은 네모
    fn around(points: impl IntoIterator<Item = (f64, f64)>) -> Rect {
        let start = Rect {
            left: f64::MAX,
            top: f64::MAX,
            right: f64::MIN,
            bottom: f64::MIN,
        };
        // fold: 처음 값에서 시작해 점을 하나씩 더해 가며 한 값으로 모은다 (JS의 reduce)
        points.into_iter().fold(start, |r, (x, y)| Rect {
            left: r.left.min(x),
            top: r.top.min(y),
            right: r.right.max(x),
            bottom: r.bottom.max(y),
        })
    }

    fn width(&self) -> f64 {
        self.right - self.left
    }

    fn height(&self) -> f64 {
        self.bottom - self.top
    }

    fn middle(&self) -> (f64, f64) {
        (
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        )
    }

    fn moved(self, x: f64, y: f64) -> Rect {
        Rect {
            left: self.left + x,
            top: self.top + y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }

    /// 겹친 부분의 폭과 높이. 떨어져 있으면 (0, 0)
    fn overlap(&self, other: &Rect) -> (f64, f64) {
        let x = self.right.min(other.right) - self.left.max(other.left);
        let y = self.bottom.min(other.bottom) - self.top.max(other.top);
        if x > 0.0 && y > 0.0 {
            (x, y)
        } else {
            (0.0, 0.0)
        }
    }

    /// 겹친 넓이 ÷ 둘 중 작은 쪽의 넓이
    fn covered(&self, other: &Rect) -> f64 {
        let (x, y) = self.overlap(other);
        x * y / (self.width() * self.height()).min(other.width() * other.height())
    }

    /// 자리 표의 네모로. 그림을 벗어난 부분은 잘라 낸다
    fn to_area(self) -> Area {
        let part = |px: f64, full: u32| -> u16 {
            (px / f64::from(full) * 1000.0).round().clamp(0.0, 1000.0) as u16
        };
        [
            part(self.top, CANVAS_HEIGHT),
            part(self.left, CANVAS_WIDTH),
            part(self.bottom, CANVAS_HEIGHT),
            part(self.right, CANVAS_WIDTH),
        ]
    }
}

// 꽃 한 송이의 자리: 사진에서 "이 꽃은 여기"라고 할 만한 부분
fn bloom(p: &PlacedFlower, picture: &FlowerBox, frame: &Frame) -> Rect {
    let whole = whole(p, picture, frame);
    let flower = p.flower.as_str();
    match p.role {
        Role::Main if LONG_FLOWERS.contains(&flower) => drawn(picture, frame, LONG_PART),
        Role::Main if SIDE_VIEW.contains(&flower) => {
            let ((x, _), half) = (whole.middle(), whole.width() * CUP_WIDTH / 2.0);
            Rect {
                left: x - half,
                right: x + half,
                bottom: whole.bottom.min(whole.top + whole.width() * CUP_HEIGHT),
                ..whole
            }
        }
        // 안개꽃과 잎은 송이를 세지 않는다. 그림이 차지하는 곳을 통째로 쓴다
        Role::Main | Role::Filler | Role::Greenery => whole,
    }
}

// 줄기까지 포함해 꽃 한 송이가 밑그림에서 차지하는 네모. 둥근 꽃은 줄기가 가려지므로 꽃송이만이다
fn whole(p: &PlacedFlower, picture: &FlowerBox, frame: &Frame) -> Rect {
    let with_stem = [SIDE_VIEW, WIDE_FLOWERS, LONG_FLOWERS].concat();
    if p.role == Role::Main && !with_stem.contains(&p.flower.as_str()) {
        disc(p, frame)
    } else {
        drawn(picture, frame, 1.0)
    }
}

// 지름만큼의 네모
fn disc(p: &PlacedFlower, frame: &Frame) -> Rect {
    let (x, y) = frame.to_px(p.x_mm, p.y_mm);
    let r = p.diameter_mm / 2.0 * frame.scale;
    Rect::around([(x - r, y - r), (x + r, y + r)])
}

// 밑그림에서 재료 그림의 위쪽 `part`(0~1)가 차지하는 네모
fn drawn(b: &FlowerBox, frame: &Frame, part: f64) -> Rect {
    let (sin, cos) = b.rotation_deg.to_radians().sin_cos();
    Rect::around(
        [(0.0, 0.0), (1.0, 0.0), (0.0, part), (1.0, part)].map(|(u, v)| {
            // 그림 안의 점을 기준점에서 잰 거리로 바꾸고, 뒤집고, 돌린다(svg::flower_svg와 같은 순서)
            let x = (u - b.anchor.0) * b.width * if b.mirrored { -1.0 } else { 1.0 };
            let y = (v - b.anchor.1) * b.height;
            frame.to_px(b.x + x * cos - y * sin, b.y + x * sin + y * cos)
        }),
    )
}

// 긴 꽃 두 대가 한 대로 이어져 보이면, 떨어지는 데 모자란 거리(옆으로, 위아래로)를 돌려준다.
// `side_gap`: 옆으로 폭의 몇 배만큼 떨어져야 하는가
fn missing_gap(a: &Rect, b: &Rect, side_gap: f64) -> Option<(f64, f64)> {
    let side = a.width().min(b.width()) * side_gap - (a.middle().0 - b.middle().0).abs();
    let column =
        a.height().min(b.height()) * COLUMN_GAP - (a.top.max(b.top) - a.bottom.min(b.bottom));
    (side > 0.0 && column > 0.0).then_some((side, column))
}

/// 자리가 겹칠 때 어떻게 되는지로 나눈 주인공 꽃의 종류
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// 꽃대가 긴 꽃. 서로 붙으면 한 대로 이어져 보인다
    Long,
    /// 꽃잎이 벌어진 큰 꽃(카라, 튤립, 백합). 옆 꽃과 많이 겹치면 한 송이로 합쳐진다
    Open,
    /// 장미처럼 둥근 꽃. 많이 겹쳐도 한 송이씩 그려진다
    Round,
}

fn kind(flower: &str) -> Kind {
    if LONG_FLOWERS.contains(&flower) {
        Kind::Long
    } else if SIDE_VIEW.contains(&flower) || WIDE_FLOWERS.contains(&flower) {
        Kind::Open
    } else {
        Kind::Round
    }
}

/// 주인공 꽃 한 송이를 밀 때 보는 것
#[derive(Debug, Clone, Copy)]
struct Bloom<'a> {
    flower: &'a str,
    kind: Kind,
    /// 꽃대의 기울기: 1px 내려갈 때 옆으로 가는 거리(px)
    lean: f64,
}

/// 옆 꽃과 한 송이로 합쳐질 만큼 가까운 꽃을 민다. 넓게 벌리는 것부터 해 보고, 어긋난 짝이 가장 적은 배치를 고른다.
/// 좁은 종이에서 무리하게 벌리면 오히려 다른 꽃과 붙기 때문이다
fn loosen(first: &[Rect], blooms: &[Bloom], paper: &[(f64, f64)]) -> Vec<Rect> {
    let long = blooms.iter().filter(|b| b.flower == RUNS_ON).count();
    let gaps = if long <= FEW {
        &ROOMY_GAPS[..]
    } else {
        &[SIDE_GAP]
    };
    let tries = gaps.iter().map(|gap| settle(first, blooms, paper, *gap));
    // min_by_key는 똑같이 적은 것이 여럿이면 먼저 해 본 것을 준다. gaps는 비어 있지 않아 늘 하나는 있다
    tries
        .min_by_key(|at| clashes(first, at, blooms))
        .unwrap_or_else(|| first.to_vec())
}

// 규칙에 어긋난 짝의 수. `first`는 밀기 전의 자리다
fn clashes(first: &[Rect], at: &[Rect], blooms: &[Bloom]) -> usize {
    let pairs = (0..at.len()).flat_map(|i| (0..i).map(move |j| [j, i]));
    pairs
        .filter(|&pair| push(first, at, blooms, pair, SIDE_GAP).is_some())
        .count()
}

// 어긋난 짝을 조금씩 민다. 더 밀 것이 없으면 멈춘다. 종이 양옆과 그림 위쪽은 넘지 않고, 밑그림의 자리에서 멀리 가지도 않는다
fn settle(first: &[Rect], blooms: &[Bloom], paper: &[(f64, f64)], gap: f64) -> Vec<Rect> {
    let sides = Rect::around(paper.iter().copied());
    let lowest = first.iter().map(|r| r.bottom).fold(0.0, f64::max) + DROP_PX;
    let mut at = first.to_vec();
    for _ in 0..PUSHES {
        let mut moved = false;
        for i in 0..at.len() {
            for j in i + 1..at.len() {
                let Some([a, b]) = push(first, &at, blooms, [i, j], gap) else {
                    continue;
                };
                moved = true;
                at[i] = at[i].moved(a.0, a.1);
                at[j] = at[j].moved(b.0, b.1);
            }
        }
        if !moved {
            break;
        }
        for (r, first) in at.iter_mut().zip(first) {
            let (w, h) = (r.width(), r.height());
            let left = r
                .left
                .min(sides.right - PAPER_SIDE_PX - w)
                .max(sides.left + PAPER_SIDE_PX);
            let highest = (first.top - RISE_PX).max(TOP_PX);
            let top = r.top.min(lowest - h).max(highest);
            *r = r.moved(left - r.left, top - r.top);
        }
    }
    at
}

// 두 꽃(i, j)이 규칙에 어긋나면 각각을 밀 거리(가로, 세로). `gap`: 델피니움끼리 옆으로 폭의 몇 배만큼 떨어져야 하는가.
// 밀기 전(`first`)부터 다른 꽃에 가려져 있던 긴 꽃은 그대로 둔다. 그런 자리로도 AI가 앞뒤로 나눠 잘 그렸다. 새로 가려지는 것만 막는다
fn push(
    first: &[Rect],
    at: &[Rect],
    blooms: &[Bloom],
    [i, j]: [usize; 2],
    gap: f64,
) -> Option<[(f64, f64); 2]> {
    let (a, b) = (&at[i], &at[j]);
    let (x, y) = (b.middle().0 - a.middle().0, b.middle().1 - a.middle().1);
    let toward = |d: f64| if d < 0.0 { -PUSH_PX } else { PUSH_PX };
    let apart = |x: f64, y: f64| Some([(-x, -y), (x, y)]);
    // 가운데를 잇는 방향. 같은 자리에 있으면 방향이 없어서 옆으로 민다
    let far = x.hypot(y);
    let along = if far < 1e-6 {
        (PUSH_PX, 0.0)
    } else {
        (x / far * PUSH_PX, y / far * PUSH_PX)
    };
    match (blooms[i].kind, blooms[j].kind) {
        (Kind::Long, Kind::Long) => {
            // 다른 긴 꽃끼리는 앞에서(spread_long_flowers) 벌려 둔 대로 둔다
            if blooms[i].flower != RUNS_ON || blooms[j].flower != RUNS_ON {
                return None;
            }
            if let Some((side, column)) = missing_gap(a, b, gap) {
                return if side <= column * PREFER_SIDE {
                    apart(toward(x), 0.0)
                } else {
                    apart(0.0, toward(y))
                };
            }
            let off = if y >= 0.0 {
                off_stalk(a, blooms[i].lean, b)?
            } else {
                -off_stalk(b, blooms[j].lean, a)?
            };
            apart(toward(off), 0.0)
        }
        (Kind::Long, _) | (_, Kind::Long) => {
            let before = first[i].covered(&first[j]);
            if a.covered(b) <= HIDDEN.max(before) + 0.01 {
                return None;
            }
            // 다른 꽃에 가린 긴 꽃만 비켜난다
            Some(if blooms[i].kind == Kind::Long {
                [out_from(a, b), (0.0, 0.0)]
            } else {
                [(0.0, 0.0), out_from(b, a)]
            })
        }
        (Kind::Round, Kind::Round) if a.covered(b) > ROUND_HIDDEN => apart(along.0, along.1),
        (Kind::Open, _) | (_, Kind::Open) if a.covered(b) > OPEN_HIDDEN => apart(along.0, along.1),
        _ => None,
    }
}

// 긴 꽃이 다른 꽃에 가렸을 때 비킬 거리. 옆으로 얇게 걸쳤으면 옆으로, 아니면 위로
fn out_from(long: &Rect, other: &Rect) -> (f64, f64) {
    let (w, h) = long.overlap(other);
    if w >= h * 0.6 {
        (0.0, -PUSH_PX)
    } else if long.middle().0 <= other.middle().0 {
        (-PUSH_PX, 0.0)
    } else {
        (PUSH_PX, 0.0)
    }
}

// 위쪽 꽃의 꽃대를 아래로 이으면 아래쪽 꽃의 가운데에서 옆으로 얼마나 벗어나는가(px). 지나가지 않으면 None
fn off_stalk(upper: &Rect, lean: f64, lower: &Rect) -> Option<f64> {
    let ((x, y), (to_x, to_y)) = (upper.middle(), lower.middle());
    // 자리로 준 것은 꽃대의 위쪽 LONG_PART뿐이다. 나머지는 자리 아래로 이어진다
    let end = upper.bottom + upper.height() * (1.0 / LONG_PART - 1.0);
    let off = to_x - (x + lean * (to_y - y));
    let near = upper.width().min(lower.width()) * SIDE_GAP;
    (to_y < end && off.abs() < near).then_some(off)
}

/// 긴 꽃끼리 겹치거나 위아래로 이어지면 AI가 한 대로 그린다. 떨어질 때까지 조금씩 밀어 자리를 벌린다.
/// `others`는 움직이지 않는 다른 꽃, `paper`는 종이의 바깥 점이다
fn spread_long_flowers(long: &[Rect], others: &[Rect], paper: &[(f64, f64)]) -> Vec<Rect> {
    let tries = if long.len() > CROWD { 3 } else { 4 };
    let mut best: Option<(usize, Vec<Rect>)> = None;
    for (w, h) in &SHRINKS[..tries] {
        let smaller = long.iter().map(|r| {
            let (x, half) = (r.middle().0, r.width() * w / 2.0);
            Rect::around([(x - half, r.top), (x + half, r.top + r.height() * h)])
        });
        let at = push_apart(smaller.collect(), long, others, paper);
        let joined = (0..at.len())
            .flat_map(|i| (0..i).map(move |j| (i, j)))
            .filter(|&(i, j)| missing_gap(&at[i], &at[j], SIDE_GAP).is_some())
            .count();
        // is_none_or: 아직 없거나, 있으면 조건이 맞을 때 true
        if best.as_ref().is_none_or(|(least, _)| joined < *least) {
            best = Some((joined, at));
        }
        if joined == 0 {
            break;
        }
    }
    best.map(|(_, at)| at).unwrap_or_default()
}

// 이어져 보이는 둘을 서로 반대로, 다른 꽃에 가린 것은 바깥으로 조금씩 민다. 더 밀 것이 없으면 멈춘다
fn push_apart(
    mut at: Vec<Rect>,
    from: &[Rect],
    others: &[Rect],
    paper: &[(f64, f64)],
) -> Vec<Rect> {
    let sides = Rect::around(paper.iter().copied());
    for _ in 0..PUSHES {
        let mut moved = false;
        for i in 0..at.len() {
            for j in i + 1..at.len() {
                // let-else: 모양이 맞으면 값을 꺼내고, 아니면 else를 실행한다(다음 짝으로)
                let Some((side, column)) = missing_gap(&at[i], &at[j], SIDE_GAP) else {
                    continue;
                };
                moved = true;
                let (a, b) = (at[i].middle(), at[j].middle());
                let push = |a: f64, b: f64| if a <= b { PUSH_PX } else { -PUSH_PX };
                let (x, y) = if side <= column * PREFER_SIDE {
                    (push(a.0, b.0), 0.0)
                } else {
                    (0.0, push(a.1, b.1))
                };
                at[i] = at[i].moved(-x, -y);
                at[j] = at[j].moved(x, y);
            }
            for other in others {
                if at[i].covered(other) <= HIDDEN {
                    continue;
                }
                moved = true;
                let (x, y) = at[i].overlap(other);
                // 옆으로 얇게 걸쳤으면 옆으로, 아니면 위로 민다
                at[i] = if x < y * 0.6 {
                    let on_the_left = at[i].middle().0 <= other.middle().0;
                    at[i].moved(if on_the_left { -PUSH_PX } else { PUSH_PX }, 0.0)
                } else {
                    at[i].moved(0.0, -PUSH_PX)
                };
            }
            at[i] = keep_near_paper(at[i], from[i].top, &sides, paper);
        }
        if !moved {
            break;
        }
    }
    at
}

// 위쪽 절반만 재어 둔 긴 꽃의 자리를 꽃의 길이만큼 아래로 늘인다. 꽃 무리의 맨 아래(`lowest`)까지만
fn full_length(upper: Rect, lowest: f64) -> Rect {
    let end = upper.top + upper.height() * LONG_LENGTH;
    Rect {
        bottom: end.min(lowest),
        ..upper
    }
}

// 종이 양옆을 벗어나지 않게, 위로는 종이 끝에서 꽃대의 절반까지만 솟게 한다. 더 솟으면 다발에서 떨어져 보였다.
// 밑그림에서 이미 더 위에 있던 꽃(`first_top`)은 그 자리까지 둔다
fn keep_near_paper(r: Rect, first_top: f64, sides: &Rect, paper: &[(f64, f64)]) -> Rect {
    let (w, h) = (r.width(), r.height());
    let left = r
        .left
        .min(sides.right - PAPER_SIDE_PX - w)
        .max(sides.left + PAPER_SIDE_PX);
    let highest = (paper_top(left + w / 2.0, paper) - h / 2.0).min(first_top);
    let top = r.top.max(highest).max(TOP_PX);
    Rect::around([(left, top), (left + w, top + h)])
}

// 가로 위치 x에서 종이의 맨 위. 종이 바깥이면 그림 맨 위로 본다
fn paper_top(x: f64, paper: &[(f64, f64)]) -> f64 {
    sides_of(paper)
        .filter(|(a, b)| a.0 != b.0 && a.0.min(b.0) <= x && x <= a.0.max(b.0))
        .map(|(a, b)| a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0))
        // 실수에는 NaN이 있어서 그냥 min()을 쓸 수 없다. total_cmp는 NaN까지 순서를 정한 비교다
        .min_by(f64::total_cmp)
        .unwrap_or(TOP_PX)
}

/// 꽃 하나가 더 들어갈 만큼 빈 종이를 꽃 무리 가운데(`middle`)에서 가까운 것부터 찾는다.
/// AI는 이런 곳에 꽃을 더 그리므로 "여기는 종이만"이라고 알려 준다.
/// `taken`은 꽃이 차지한 곳, `size`는 찾을 네모의 한 변이고, `lowest`보다 아래는 보지 않는다
fn bare_spots(
    taken: &[Rect],
    size: f64,
    middle: (f64, f64),
    lowest: f64,
    paper: &[(f64, f64)],
) -> Vec<Rect> {
    // (0..).map(..).take_while(..): 끝이 없는 목록을 조건이 맞는 동안만 만든다
    let steps = |end: f64| {
        (0..)
            .map(|i| f64::from(i) * GRID_PX)
            .take_while(move |start| start + size <= end)
    };
    let is_paper = |r: &Rect| {
        // 네 모서리 조금 안쪽이 모두 종이 위인가
        let near = |start: f64| [start + size * 0.1, start + size * 0.9];
        let corners = near(r.left).map(|x| near(r.top).map(|y| (x, y)));
        corners.as_flattened().iter().all(|&p| is_inside(p, paper))
    };
    let is_empty = |r: &Rect| {
        taken.iter().all(|t| {
            let (w, h) = r.overlap(t);
            w * h < size * size * 0.10
        })
    };
    let mut empty: Vec<Rect> = steps(f64::from(CANVAS_WIDTH))
        .flat_map(|x| steps(lowest).map(move |y| Rect::around([(x, y), (x + size, y + size)])))
        .filter(|r| is_paper(r) && is_empty(r))
        .collect();
    let far = |r: &Rect| (r.middle().0 - middle.0).hypot(r.middle().1 - middle.1);
    // sort_by는 거리가 같으면 훑은 순서(왼쪽 위부터)를 지킨다. 그래서 언제나 같은 결과가 나온다
    empty.sort_by(|a, b| far(a).total_cmp(&far(b)));

    let mut spots: Vec<Rect> = vec![];
    for r in empty {
        let apart =
            |s: &Rect| (r.left - s.left).abs() > size * 0.9 || (r.top - s.top).abs() > size * 0.9;
        if spots.len() < BARE_MOST && spots.iter().all(apart) {
            spots.push(r);
        }
    }
    spots
}

// 점이 다각형 안에 있는가. 점에서 오른쪽으로 그은 선이 변을 홀수 번 지나면 안이다
fn is_inside((x, y): (f64, f64), polygon: &[(f64, f64)]) -> bool {
    let crossed = sides_of(polygon)
        .filter(|(a, b)| (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0);
    crossed.count() % 2 == 1
}

type Side = ((f64, f64), (f64, f64));

// 다각형의 변들. 마지막 점은 첫 점과 이어진다
fn sides_of(polygon: &[(f64, f64)]) -> impl Iterator<Item = Side> {
    let ends = polygon.iter().cycle().skip(1);
    polygon.iter().zip(ends).map(|(a, b)| (*a, *b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{AssetImage, View};
    use bouquet_core::catalog::{Catalog, FlowerSpec};
    use bouquet_core::form::{Form, forms_of};
    use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
    use bouquet_core::layout::layout_in;
    use bouquet_core::rng::Rng;

    const FLOWERS: &[(&str, Role, u16, (u32, u32))] = &[
        // (꽃, 역할, 지름 mm, 재료 그림 크기). 실제 재료와 비슷한 비율이다
        ("rose", Role::Main, 70, (500, 500)),
        ("hydrangea", Role::Main, 180, (500, 480)),
        ("lily", Role::Main, 150, (500, 500)),
        ("tulip", Role::Main, 50, (220, 520)),
        ("calla", Role::Main, 60, (260, 520)),
        ("stock", Role::Main, 40, (180, 520)),
        ("delphinium", Role::Main, 40, (150, 520)),
        ("freesia", Role::Main, 40, (520, 380)),
        ("gypsophila", Role::Filler, 45, (500, 460)),
        ("eucalyptus", Role::Greenery, 90, (260, 520)),
    ];

    fn catalog() -> Catalog {
        Catalog {
            flowers: FLOWERS
                .iter()
                .map(|&(slug, role, head_size_mm, _)| FlowerSpec {
                    slug: slug.into(),
                    role,
                    head_size_mm,
                    available_months: (1..=12).collect(),
                    colors: vec![],
                    caution_in: vec![],
                })
                .collect(),
            wrappings: vec![],
            sizes: vec![],
            prices: vec![],
        }
    }

    fn library() -> AssetLibrary {
        AssetLibrary::from_views(
            FLOWERS
                .iter()
                .map(|&(slug, _, _, (width, height))| {
                    let image = AssetImage {
                        png: vec![],
                        width,
                        height,
                        lean_deg: 0.0,
                    };
                    (slug, "red", View::Front, vec![image])
                })
                .collect(),
        )
    }

    fn scene(form: Form, items: &[(&str, u16)], seed: u64) -> Scene {
        let input = BouquetInput {
            shape: form.shape(),
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items: items
                .iter()
                .map(|&(flower, stems)| ItemInput {
                    flower: flower.into(),
                    color: "red".into(),
                    stems,
                })
                .collect(),
        };
        layout_in(form, &input, &catalog(), &mut Rng::new(seed))
    }

    fn all_forms() -> Vec<Form> {
        [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single]
            .iter()
            .flat_map(|&shape| forms_of(shape).to_vec())
            .collect()
    }

    // 한 송이, 보통 꽃다발, 소재까지 섞은 꽃다발, 안개꽃만
    const BOUQUETS: &[&[(&str, u16)]] = &[
        &[("rose", 1)],
        &[("rose", 10)],
        &[
            ("tulip", 5),
            ("stock", 5),
            ("gypsophila", 4),
            ("eucalyptus", 3),
        ],
        &[("calla", 3), ("lily", 2), ("hydrangea", 1), ("freesia", 4)],
        &[("gypsophila", 9)],
    ];

    fn size([top, left, bottom, right]: Area) -> (f64, f64) {
        (f64::from(right - left), f64::from(bottom - top))
    }

    // 장면의 꽃마다 자리가 하나씩, 같은 순서로, 그림 안에 있는지
    fn check(scene: &Scene, library: &AssetLibrary) {
        let areas = areas(scene, library).unwrap();
        let about = (scene.form, scene.flowers.len());
        assert_eq!(areas.flowers.len(), scene.flowers.len(), "{about:?}");
        for (p, f) in scene.flowers.iter().zip(&areas.flowers) {
            assert_eq!((&p.flower, &p.color), (&f.flower, &f.color), "{about:?}");
        }
        let flowers = areas.flowers.iter().map(|f| f.area);
        for area in flowers.chain([areas.paper]).chain(areas.ribbon) {
            let [top, left, bottom, right] = area;
            assert!(top < bottom && left < right, "{about:?} {area:?}");
            assert!(bottom <= 1000 && right <= 1000, "{about:?} {area:?}");
        }
    }

    #[test]
    fn every_stem_gets_one_area_inside_the_picture_in_scene_order() {
        let library = library();
        for form in all_forms() {
            for items in BOUQUETS {
                for seed in 0..2 {
                    check(&scene(form, items, seed), &library);
                }
            }
        }
    }

    #[test]
    fn fifty_stems_all_get_an_area() {
        for items in [[("rose", 50)], [("stock", 50)]] {
            check(&scene(Form::Cone, &items, 1), &library());
        }
    }

    #[test]
    fn a_round_flower_s_area_is_its_bloom() {
        let scene = scene(Form::Skirt, &[("rose", 10)], 3);
        let frame = Frame::fit(&scene);
        for (p, f) in scene
            .flowers
            .iter()
            .zip(&areas(&scene, &library()).unwrap().flowers)
        {
            let (x, y) = frame.to_px(p.x_mm, p.y_mm);
            let [top, left, bottom, right] = f.area.map(f64::from);
            // 가로 800px, 세로 1000px을 각각 1000으로 본다
            assert!(((left + right) / 2.0 * 0.8 - x).abs() < 1.0);
            assert!(((top + bottom) / 2.0 - y).abs() < 1.0);
            assert!(((right - left) * 0.8 - p.diameter_mm * frame.scale).abs() < 1.5);
        }
    }

    #[test]
    fn a_tulip_s_area_leaves_out_the_stem() {
        // 그림에는 줄기까지 있다. 줄기를 넣은 자리를 주면 카라 5송이가 7송이가 됐다
        let library = library();
        for flower in ["tulip", "calla"] {
            let areas = areas(&scene(Form::Funnel, &[(flower, 5)], 1), &library).unwrap();
            for f in &areas.flowers {
                let (w, h) = size(f.area);
                // 화면 비율(4:5)을 되돌려 px로 견준다
                // 꽃송이는 폭보다 조금 길 뿐이다. 자리가 크면 옆 꽃과 겹쳐 한 송이로 합쳐진다
                assert!(h <= w * 0.8 * 1.10 + 2.0, "{flower}: {w} x {h}");
            }
        }
    }

    #[test]
    fn sprigs_get_the_whole_picture() {
        // 안개꽃과 잎은 몇 송이인지 세지 않는다. 그림이 차지하는 곳을 통째로 알려 준다
        let scene = scene(Form::Collar, &[("rose", 5), ("gypsophila", 3)], 2);
        let scale = Frame::fit(&scene).scale;
        let areas = areas(&scene, &library()).unwrap();
        for (p, f) in scene.flowers.iter().zip(&areas.flowers) {
            if p.role == Role::Filler {
                // 지름의 1.6배로 그린다(svg::look). 기울면 네모가 조금 더 커진다
                assert!(size(f.area).0 * 0.8 >= p.diameter_mm * scale * 1.6 - 2.0);
            }
        }
    }

    #[test]
    fn the_paper_holds_every_corner_and_the_ribbon_sits_on_the_tie() {
        for form in all_forms() {
            let scene = scene(form, &[("rose", 7)], 5);
            let frame = Frame::fit(&scene);
            let areas = areas(&scene, &library()).unwrap();
            let [top, left, bottom, right] = areas.paper.map(f64::from);
            for (x, y) in outline(form, &scene.paper()) {
                let (x, y) = frame.to_px(x, y);
                let (x, y) = (x / 0.8, y);
                assert!((left - 1.0..=right + 1.0).contains(&x), "{form:?} {x}");
                assert!((top - 1.0..=bottom + 1.0).contains(&y), "{form:?} {y}");
            }
            if form == Form::FromAbove {
                // 위에서 내려다보면 묶은 곳이 꽃에 가려 보이지 않는다
                assert_eq!(areas.ribbon, None);
            } else {
                let [top, left, bottom, right] = areas.ribbon.unwrap().map(f64::from);
                let (x, y) = frame.to_px(0.0, scene.paper().tie);
                assert!(
                    left < x / 0.8 && x / 0.8 < right && top < y && y < bottom,
                    "{form:?}"
                );
            }
        }
    }

    #[test]
    fn a_missing_picture_is_an_error() {
        let empty = AssetLibrary::default();
        let err = areas(&scene(Form::Skirt, &[("rose", 3)], 1), &empty).unwrap_err();
        assert!(matches!(err, RenderError::MissingAsset { .. }), "{err}");
    }

    // ---- spread_long_flowers ----

    // 위쪽 가운데가 (x, y)인 네모
    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect {
            left: x - w / 2.0,
            top: y,
            right: x + w / 2.0,
            bottom: y + h,
        }
    }

    // 가로 100~700, 세로 100~900인 네모난 종이
    const PAPER: &[(f64, f64)] = &[
        (100.0, 100.0),
        (700.0, 100.0),
        (700.0, 900.0),
        (100.0, 900.0),
    ];

    fn joined_pairs(at: &[Rect]) -> usize {
        let pairs = (0..at.len()).flat_map(|i| (0..i).map(move |j| (i, j)));
        pairs
            .filter(|&(i, j)| missing_gap(&at[i], &at[j], SIDE_GAP).is_some())
            .count()
    }

    #[test]
    fn long_flowers_side_by_side_stop_overlapping() {
        // 겹친 자리를 그대로 주면 스토크 5대가 3대로 합쳐졌다
        let long = [
            rect(380.0, 300.0, 90.0, 140.0),
            rect(420.0, 320.0, 90.0, 140.0),
        ];
        assert_eq!(joined_pairs(&long), 1);
        let at = spread_long_flowers(&long, &[], PAPER);
        assert_eq!(joined_pairs(&at), 0, "{at:?}");
        // 왼쪽 것은 왼쪽에, 오른쪽 것은 오른쪽에 남는다
        assert!(at[0].right <= at[1].left + 10.0, "{at:?}");
    }

    #[test]
    fn long_flowers_in_one_column_do_not_read_as_one() {
        // 위아래로 바짝 이어진 두 대는 겹치지 않아도 긴 한 대로 그려졌다
        let long = [
            rect(400.0, 200.0, 80.0, 120.0),
            rect(400.0, 325.0, 80.0, 120.0),
        ];
        assert_eq!(joined_pairs(&long), 1);
        assert_eq!(joined_pairs(&spread_long_flowers(&long, &[], PAPER)), 0);
    }

    #[test]
    fn a_long_flower_hidden_behind_a_bloom_moves_out() {
        let bloom = rect(400.0, 300.0, 200.0, 200.0);
        let at = spread_long_flowers(&[rect(400.0, 290.0, 80.0, 120.0)], &[bloom], PAPER);
        let (w, h) = at[0].overlap(&bloom);
        let hidden = w * h / (at[0].width() * at[0].height());
        assert!(hidden <= 0.31, "{hidden} {at:?}");
        // 종이 위로 솟을 수는 있어도 꽃대의 절반까지만. 더 올라가면 다발에서 떨어져 보였다
        assert!(at[0].top >= 100.0 - at[0].height() / 2.0 - 1.0, "{at:?}");
    }

    #[test]
    fn long_flowers_stay_between_the_paper_s_sides() {
        let long: Vec<Rect> = (0..9).map(|_| rect(690.0, 200.0, 90.0, 140.0)).collect();
        for r in spread_long_flowers(&long, &[], PAPER) {
            assert!(r.left >= 100.0 && r.right <= 700.0, "{r:?}");
        }
    }

    #[test]
    fn a_crowd_of_long_flowers_is_not_shrunk_into_dots() {
        // 22대를 모두 떼어 놓으려고 작게 줄였더니 종이 사이에 하나씩 꽂힌 것처럼 어색했다
        let long: Vec<Rect> = (0..22)
            .map(|i| rect(200.0 + f64::from(i) * 18.0, 250.0, 100.0, 160.0))
            .collect();
        for r in spread_long_flowers(&long, &[], PAPER) {
            assert!(
                r.width() >= 100.0 * 0.64 - 1e-6 && r.height() >= 160.0 * 0.75 - 1e-6,
                "{r:?}"
            );
        }
    }

    // 자리 표(1000 기준)를 px 네모로 되돌린다. 반올림한 만큼(1px) 안쪽으로 줄여, 경계에서 틀리지 않게 한다
    fn to_px([top, left, bottom, right]: Area) -> Rect {
        Rect {
            left: f64::from(left) * 0.8 + 1.0,
            top: f64::from(top) + 1.0,
            right: f64::from(right) * 0.8 - 1.0,
            bottom: f64::from(bottom) - 1.0,
        }
    }

    #[test]
    fn five_long_flowers_can_be_told_apart_in_every_wide_form() {
        let library = library();
        for form in all_forms() {
            // 고깔과 깔때기는 좁아서 다 떼어 놓지 못할 때가 있다. 한 송이 모양에는 여러 대가 없다
            if [Form::Cone, Form::Funnel, Form::Wings, Form::Sleeve].contains(&form) {
                continue;
            }
            // 프리지아는 꽃가지가 옆으로 넓어 한 쌍까지는 가까이 남는다
            for (flower, left) in [("stock", 0), ("delphinium", 0), ("freesia", 1)] {
                for seed in 0..3 {
                    let scene = scene(form, &[(flower, 5), ("rose", 5)], seed);
                    let areas = areas(&scene, &library).unwrap();
                    let is_spike = SPIKES.contains(&flower);
                    let length = if is_spike { LONG_LENGTH } else { 1.0 };
                    let long: Vec<Rect> = areas
                        .flowers
                        .iter()
                        .filter(|f| f.flower == flower)
                        // 서로 떨어져야 하는 것은 꽃대의 위쪽이다. 아래쪽은 앞의 꽃에 가려도 된다
                        .map(|f| to_px(f.area))
                        .map(|r| Rect {
                            bottom: r.top + r.height() / length,
                            ..r
                        })
                        .collect();
                    assert!(
                        joined_pairs(&long) <= left,
                        "{form:?} {flower} {seed}: {long:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_long_flower_gets_its_whole_length_once_they_are_apart() {
        // 위쪽 절반만 알려 주니 그 아래를 종이로 덮어, 꽃이 종이 사이에 한 대씩 꽂힌 것처럼 그렸다
        let library = library();
        for form in [Form::Skirt, Form::Collar, Form::TallBack, Form::Standing] {
            let scene = scene(form, &[("stock", 8), ("delphinium", 7)], 1);
            let areas = areas(&scene, &library).unwrap();
            let long: Vec<Rect> = areas.flowers.iter().map(|f| to_px(f.area)).collect();
            let lowest = long.iter().map(|r| r.bottom).fold(0.0, f64::max);
            for r in &long {
                let is_long = r.height() >= r.width() * 1.8;
                assert!(is_long || r.bottom >= lowest - 3.0, "{form:?} {r:?}");
            }
        }
    }

    #[test]
    fn many_long_flowers_among_others_keep_their_short_places() {
        let library = library();
        // 스토크 자리의 높이를 폭으로 나눈 값의 가운데 값
        let shape = |stocks: u16, roses: u16| {
            let scene = scene(Form::Collar, &[("stock", stocks), ("rose", roses)], 1);
            let areas = areas(&scene, &library).unwrap();
            let stocks = areas.flowers.iter().filter(|f| f.flower == "stock");
            let mut shapes: Vec<f64> = stocks
                .map(|f| to_px(f.area))
                .map(|r| r.height() / r.width())
                .collect();
            shapes.sort_by(f64::total_cmp);
            shapes[shapes.len() / 2]
        };
        // 12대가 장미와 섞인 다발에서 자리를 늘이니, 위아래로 놓인 세 대가 긴 한 대로 이어졌다
        let short = shape(12, 9);
        assert!(shape(8, 9) > short * 1.4);
        // 거의 스토크뿐이면 많아도 늘인다. 그대로 두면 사이에 종이가 들어온다
        assert!(shape(12, 2) > short * 1.4);
    }

    #[test]
    fn a_freesia_keeps_the_place_of_its_bloom() {
        // 프리지아는 꽃이 꽃대 끝에만 가로로 달린다. 자리를 늘이니 꽃이 뭉치고 수가 틀어졌다
        let scene = scene(Form::Skirt, &[("freesia", 5), ("rose", 3)], 1);
        let areas = areas(&scene, &library()).unwrap();
        for f in areas.flowers.iter().filter(|f| f.flower == "freesia") {
            let r = to_px(f.area);
            assert!(r.height() < r.width(), "{r:?}");
        }
    }

    #[test]
    fn a_longer_place_stops_at_the_lowest_flower() {
        // 꽃 무리의 맨 아래보다 낮은 곳은 앞 포장지가 가린다
        let upper = rect(400.0, 100.0, 80.0, 100.0);
        assert_eq!(full_length(upper, 900.0), rect(400.0, 100.0, 80.0, 160.0));
        assert_eq!(full_length(upper, 230.0), rect(400.0, 100.0, 80.0, 130.0));
    }

    // ---- loosen ----

    fn bloom_of(flower: &str) -> Bloom<'_> {
        Bloom {
            flower,
            kind: kind(flower),
            lean: 0.0,
        }
    }

    fn loosened(flowers: &[&str], at: &[Rect]) -> Vec<Rect> {
        let blooms: Vec<Bloom> = flowers.iter().map(|f| bloom_of(f)).collect();
        loosen(at, &blooms, PAPER)
    }

    #[test]
    fn an_open_flower_hides_less_than_half_of_its_neighbour() {
        // 자리가 많이 겹친 카라 24송이가 20송이로, 튤립 10송이가 9송이로 합쳐졌다
        for flowers in [["calla", "calla"], ["lily", "rose"], ["rose", "tulip"]] {
            let near = [
                rect(380.0, 300.0, 80.0, 80.0),
                rect(395.0, 310.0, 80.0, 80.0),
            ];
            let at = loosened(&flowers, &near);
            assert!(at[0].covered(&at[1]) <= 0.43, "{flowers:?} {at:?}");
            // 두 송이가 같은 만큼 서로 반대로 간다. 꽃 무리의 가운데는 그대로다
            let middle = (at[0].middle().0 + at[1].middle().0) / 2.0;
            assert!((middle - 387.5).abs() < 1.0, "{at:?}");
        }
    }

    #[test]
    fn round_flowers_may_stay_close_but_not_on_top_of_each_other() {
        // 장미나 작약은 절반쯤 겹쳐도 한 송이씩 그려졌다. 옮기지 않는다
        let near = [
            rect(380.0, 300.0, 80.0, 80.0),
            rect(410.0, 310.0, 80.0, 80.0),
        ];
        assert_eq!(loosened(&["rose", "peony"], &near), near);
        // 백합에 밀려 거의 포개진 리시안셔스 세 송이는 한두 송이로 보였다
        let piled = [
            rect(380.0, 300.0, 80.0, 80.0),
            rect(385.0, 305.0, 80.0, 80.0),
        ];
        let at = loosened(&["lisianthus", "lisianthus"], &piled);
        assert!(at[0].covered(&at[1]) <= 0.61, "{at:?}");
    }

    #[test]
    fn flowers_on_the_same_spot_come_apart() {
        let same = [rect(400.0, 300.0, 80.0, 80.0); 2];
        let at = loosened(&["calla", "calla"], &same);
        assert!(at[0].covered(&at[1]) <= 0.43, "{at:?}");
    }

    #[test]
    fn a_few_long_flowers_stand_further_apart() {
        // 대각선으로 붙은 델피니움 두 대가 긴 한 대로 이어져 보였다
        let near = [
            rect(300.0, 300.0, 80.0, 140.0),
            rect(377.0, 380.0, 80.0, 140.0),
        ];
        let at = loosened(&["delphinium", "delphinium"], &near);
        let side = at[1].middle().0 - at[0].middle().0;
        assert!(side >= 80.0 * 1.3 - 1.0, "{at:?}");
        // 많을 때는 더 벌릴 자리가 없다. 그대로 둔다
        let many: Vec<Rect> = (0..9)
            .map(|i| rect(140.0 + f64::from(i) * 62.0, 300.0, 64.0, 140.0))
            .collect();
        assert_eq!(loosened(&["delphinium"; 9], &many), many);
    }

    #[test]
    fn a_long_flower_does_not_run_into_the_one_below_it() {
        // 자리로 준 것은 위쪽 절반뿐이고 꽃은 그 아래로도 이어진다. 기운 꽃대가 아래 꽃을 지나가면 한 대로 그려졌다
        let upper = rect(300.0, 200.0, 70.0, 110.0);
        let lower = rect(390.0, 290.0, 70.0, 110.0);
        let leaning = Bloom {
            lean: 0.9,
            ..bloom_of("delphinium")
        };
        let runs_into = |at: &[Rect]| off_stalk(&at[0], 0.9, &at[1]).is_some();
        assert!(runs_into(&[upper, lower]));
        let at = loosen(&[upper, lower], &[leaning, leaning], PAPER);
        assert!(!runs_into(&at), "{at:?}");
        // 다른 꽃이면 이어져 보이지 않는다
        let stock = bloom_of("stock");
        assert_eq!(
            loosen(&[upper, lower], &[leaning, stock], PAPER),
            [upper, lower]
        );
    }

    #[test]
    fn a_long_flower_moves_when_another_bloom_is_pushed_in_front_of_it() {
        // 튤립끼리 벌어지면서 프리지아 앞을 가려, 여섯 대 중 한 대가 보이지 않았다
        let freesia = rect(345.0, 265.0, 100.0, 60.0);
        let tulips = [
            rect(430.0, 260.0, 90.0, 90.0),
            rect(436.0, 260.0, 90.0, 90.0),
        ];
        assert!(freesia.covered(&tulips[0]) < HIDDEN);
        let at = loosened(
            &["freesia", "tulip", "tulip"],
            &[freesia, tulips[0], tulips[1]],
        );
        assert!(
            at[1].left < tulips[0].left - 10.0,
            "튤립이 밀려온다: {at:?}"
        );
        assert!(at[0].covered(&at[1]) <= HIDDEN + 0.02, "{at:?}");
    }

    #[test]
    fn long_flowers_that_were_close_from_the_start_stay() {
        // 처음부터 꽃 앞에 놓인 프리지아는 AI가 앞뒤로 나눠 잘 그렸다. 옮기니 빈 곳이 생겨 꽃이 셋 늘었다
        let near = [
            rect(400.0, 280.0, 100.0, 60.0),
            rect(410.0, 300.0, 150.0, 150.0),
            rect(420.0, 290.0, 100.0, 60.0),
        ];
        assert_eq!(loosened(&["freesia", "peony", "freesia"], &near), near);
    }

    #[test]
    fn spreading_never_leaves_more_clashes_than_before() {
        // 좁은 종이에서 여덟 대를 넓게 벌리려다 오히려 한 줄로 붙었다
        let narrow = &[
            (300.0, 100.0),
            (560.0, 100.0),
            (560.0, 900.0),
            (300.0, 900.0),
        ];
        let blooms = [bloom_of("delphinium"); 8];
        let first: Vec<Rect> = (0..8)
            .map(|i| {
                let (column, row) = (f64::from(i % 4), f64::from(i / 4));
                rect(340.0 + column * 60.0, 200.0 + row * 190.0, 56.0, 100.0)
            })
            .collect();
        assert_eq!(clashes(&first, &first, &blooms), 0);
        let at = loosen(&first, &blooms, narrow);
        assert_eq!(clashes(&first, &at, &blooms), 0, "{at:?}");
    }

    #[test]
    fn loosened_flowers_stay_in_the_picture_and_between_the_paper_s_sides() {
        let pile: Vec<Rect> = (0..12)
            .map(|i| rect(660.0, 30.0 + f64::from(i), 80.0, 80.0))
            .collect();
        for flower in ["calla", "rose", "delphinium"] {
            for r in loosened(&[flower; 12], &pile) {
                assert!(r.left >= 100.0 && r.right <= 700.0, "{flower} {r:?}");
                assert!(r.top >= TOP_PX, "{flower} {r:?}");
                // 처음 가장 낮던 꽃은 아래 끝이 121이다. 앞 포장지 속으로 들어가지 않는다
                assert!(r.bottom <= 121.0 + DROP_PX + 0.1, "{flower} {r:?}");
            }
        }
    }

    #[test]
    fn cups_and_lilies_can_be_told_apart_in_every_wide_form() {
        let library = library();
        let bouquets: [&[(&str, u16)]; 4] = [
            &[("calla", 9), ("rose", 3)],
            &[("tulip", 10), ("hydrangea", 3)],
            &[("lily", 4), ("rose", 6)],
            &[("lily", 3), ("calla", 6), ("gypsophila", 2)],
        ];
        for form in all_forms() {
            if [Form::Cone, Form::Funnel, Form::Wings, Form::Sleeve].contains(&form) {
                continue;
            }
            for items in bouquets {
                for seed in 0..3 {
                    let areas = areas(&scene(form, items, seed), &library).unwrap();
                    let mains = areas.flowers.iter().filter(|f| f.flower != "gypsophila");
                    let at: Vec<(bool, Rect)> = mains
                        .map(|f| (kind(&f.flower) == Kind::Open, to_px(f.area)))
                        .collect();
                    for (i, (open, a)) in at.iter().enumerate() {
                        for (other_open, b) in &at[..i] {
                            if *open || *other_open {
                                let hidden = a.covered(b);
                                assert!(hidden <= 0.5, "{form:?} {items:?} {seed}: {hidden}");
                            }
                        }
                    }
                }
            }
        }
    }

    // ---- bare_spots ----

    #[test]
    fn bare_spots_are_inside_the_paper_and_away_from_the_flowers() {
        let bloom = rect(400.0, 450.0, 200.0, 200.0);
        let spots = bare_spots(&[bloom], 100.0, (400.0, 550.0), 650.0, PAPER);
        // 꽃 둘레가 모두 빈 종이라 가장 많이 알려 주는 네 곳이 다 나온다
        assert_eq!(spots.len(), 4, "{spots:?}");
        for (i, s) in spots.iter().enumerate() {
            assert!(s.left >= 100.0 - 10.0 && s.right <= 700.0 + 10.0, "{s:?}");
            assert!(s.top >= 100.0 - 10.0 && s.bottom <= 650.0, "{s:?}");
            assert!(s.covered(&bloom) < 0.10, "{s:?}");
            for other in &spots[..i] {
                assert!(s.covered(other) < 0.12, "{s:?} {other:?}");
            }
        }
    }

    #[test]
    fn the_nearest_empty_place_comes_first() {
        // AI는 꽃 무리 바로 옆 빈 곳에 꽃을 더 그렸다. 멀리 있는 빈 종이보다 거기부터 막는다
        let bloom = rect(200.0, 450.0, 100.0, 100.0);
        let spots = bare_spots(&[bloom], 100.0, (200.0, 500.0), 700.0, PAPER);
        let far = |s: &Rect| (s.middle().0 - 200.0).hypot(s.middle().1 - 500.0);
        assert!(
            spots.windows(2).all(|w| far(&w[0]) <= far(&w[1]) + 1e-9),
            "{spots:?}"
        );
        assert!(far(&spots[0]) < 120.0, "{spots:?}");
    }

    #[test]
    fn a_full_paper_has_no_bare_spot() {
        let all = rect(400.0, 100.0, 600.0, 800.0);
        assert_eq!(bare_spots(&[all], 100.0, (400.0, 500.0), 900.0, PAPER), []);
    }

    #[test]
    fn nothing_bare_is_asked_for_where_a_long_flower_s_stem_runs() {
        // 꽃대 아래를 빈 종이라고 했더니, 종이 조각이 줄기를 가려 꽃대가 떠 보였다
        let library = library();
        let mut seen = 0;
        for form in [Form::Skirt, Form::Collar, Form::TallBack, Form::Envelope] {
            for seed in 0..4 {
                let areas =
                    areas(&scene(form, &[("stock", 3), ("rose", 5)], seed), &library).unwrap();
                for f in areas.flowers.iter().filter(|f| f.flower == "stock") {
                    let long = to_px(f.area);
                    let stem = rect(long.middle().0, long.bottom, 2.0, 100.0);
                    for bare in &areas.bare {
                        seen += 1;
                        assert_eq!(to_px(*bare).overlap(&stem), (0.0, 0.0), "{form:?} {seed}");
                    }
                }
            }
        }
        assert!(
            seen > 20,
            "빈 자리가 거의 없으면 이 테스트가 아무것도 보지 않는다: {seen}"
        );
    }

    #[test]
    fn bare_areas_never_cover_a_flower_in_real_scenes() {
        let library = library();
        for form in all_forms() {
            for items in BOUQUETS {
                let areas = areas(&scene(form, items, 1), &library).unwrap();
                assert!(areas.bare.len() <= 4);
                for bare in &areas.bare {
                    for f in &areas.flowers {
                        let covered = to_px(*bare).covered(&to_px(f.area));
                        assert!(covered < 0.35, "{form:?} {items:?} {}: {covered}", f.flower);
                    }
                }
            }
        }
    }

    #[test]
    fn flower_names_in_the_rules_exist_in_the_seed() {
        // 꽃 이름을 바꾸면 여기 규칙도 함께 바꿔야 한다
        let csv = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../db/seed/flowers.csv"
        ))
        .unwrap();
        let mains: Vec<&str> = csv
            .lines()
            .map(|l| l.split(',').collect::<Vec<_>>())
            .filter(|c| c[3] == "main")
            .map(|c| c[0])
            .collect();
        for flower in LONG_FLOWERS.iter().chain(WIDE_FLOWERS).chain(SPIKES) {
            assert!(mains.contains(flower), "{flower}");
        }
    }
}

//! 꽃다발 레이아웃: 꽃 한 송이마다 위치·크기·회전·앞뒤 순서를 계산한다.
//! 단위는 실제 크기(mm)다. 픽셀 변환은 render가 한다.
//! `validate`를 통과한 입력만 받는다고 가정한다.

use std::f64::consts::PI;

use serde::Serialize;

use crate::catalog::{Catalog, Role};
use crate::input::{BouquetInput, Shape};
use crate::rng::Rng;

/// 꽃송이 면적 합을 영역 면적으로 바꿀 때 나누는 값. 꽃이 원이라 빈틈이 생기므로 1보다 작다.
/// 값이 작을수록 꽃다발이 크고 성기게, 클수록 작고 빽빽하게 보인다. 디버그 SVG를 보며 다듬는다
pub const PACKING_DENSITY: f64 = 0.75;

// 아래 비율은 t1/t2/t3 시안(AI가 송이 수를 지킨 밑그림)의 영역 크기에서 가져왔다
/// 라운드 타원의 가로:세로 (시안 112:86). 앞에서 보면 돔이 옆으로 넓다
pub const ROUND_ASPECT: f64 = 1.3;
/// 내추럴 타원의 가로:세로 (시안 140:98)
pub const NATURAL_ASPECT: f64 = 1.43;
/// 내추럴은 같은 꽃이라도 라운드보다 성기게 놓는다. 처음엔 시안 면적 비(약 1.4)였지만,
/// 사진화에서 AI가 성긴 밑그림의 빈자리를 꽃으로 채워 송이 수가 늘어서 1.2로 줄였다 (Phase 4-3)
pub const NATURAL_LOOSENESS: f64 = 1.2;

/// 꽃송이(주인공 꽃 + 필러) 면적 합으로 꽃다발 윗면의 반지름(mm)을 정한다.
/// 같은 면적의 원으로 계산하고, 모양(타원·삼각형)은 이 반지름을 바탕으로 만든다.
/// 잎은 테두리에 따로 놓으므로 넣지 않는다.
pub fn bouquet_radius(input: &BouquetInput, catalog: &Catalog) -> f64 {
    let head_area: f64 = input
        .items
        .iter()
        .map(|item| {
            let flower = catalog
                .flowers
                .iter()
                .find(|f| f.slug == item.flower)
                .expect("validate를 통과한 입력의 꽃은 카탈로그에 있다");
            if flower.role == Role::Greenery {
                return 0.0;
            }
            let r = f64::from(flower.head_size_mm) / 2.0;
            f64::from(item.stems) * PI * r * r
        })
        .sum();
    // 면적 = π·R² 이므로 R = √(면적 / π)
    (head_area / PACKING_DENSITY / PI).sqrt()
}

/// 완성된 장면. render가 이대로 밑그림을 그린다.
/// 미리보기와 함께 DB에 JSON으로 저장해 두고, 밑그림이 왜 그렇게 나왔는지 나중에 다시 본다
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    pub shape: Shape,
    pub region: Region,
    pub wrapping: String,
    /// 목록 순서 = 그리는 순서(뒤 → 앞). 뒤에 있는 꽃이 앞의 꽃을 가린다
    pub flowers: Vec<PlacedFlower>,
}

/// 장면에 놓인 꽃 한 송이(또는 잎 한 줄기)
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlacedFlower {
    pub flower: String,
    pub color: String,
    pub role: Role,
    pub x_mm: f64,
    pub y_mm: f64,
    pub diameter_mm: f64,
    pub rotation_deg: f64,
}

/// 아직 자리를 정하지 않은 한 송이
#[derive(Debug, Clone, PartialEq)]
pub struct Stem {
    pub flower: String,
    pub color: String,
    pub role: Role,
    pub head_size_mm: f64,
}

/// "장미 빨강 4송이"처럼 묶인 입력을 한 송이씩 펼친다. 입력 순서를 지킨다.
/// 장면의 꽃 수가 입력 송이 수와 같다는 보장은 여기서 시작된다.
pub fn expand_stems(input: &BouquetInput, catalog: &Catalog) -> Vec<Stem> {
    // flat_map: 항목 하나를 여러 개로 펼친 뒤 하나의 목록으로 이어 붙인다 (JS의 flatMap)
    input
        .items
        .iter()
        .flat_map(|item| {
            let flower = catalog
                .flowers
                .iter()
                .find(|f| f.slug == item.flower)
                .expect("validate를 통과한 입력의 꽃은 카탈로그에 있다");
            let stem = Stem {
                flower: item.flower.clone(),
                color: item.color.clone(),
                role: flower.role,
                head_size_mm: f64::from(flower.head_size_mm),
            };
            // repeat_n: 같은 값을 n번 내놓는다 (값을 복제해서)
            std::iter::repeat_n(stem, usize::from(item.stems))
        })
        .collect()
}

/// 주인공 꽃 한 송이 자리를 정할 때 뽑아 보는 후보 자리 수 (시안과 같은 값)
pub const MAIN_TRIES: usize = 12;
/// 그 안에 심하게 포개지지 않는 자리가 없으면 이만큼까지 더 뽑아 본다
pub const MAX_MAIN_TRIES: usize = 200;
/// 꽃 중심끼리 반지름 합의 이 비율보다 가까우면 "심하게 포개짐". AI가 가려진 꽃을 빼먹기 쉽다.
/// 0.5에서 0.35로 낮춰 꽃끼리 조금 더 붙을 수 있게 했다(Phase 34 실험 L1)
pub const MIN_GAP_RATIO: f64 = 0.35;
/// 주인공 꽃 지름을 흔드는 폭 (±15%). 크기가 고르면 꽃다발이 찍어 낸 듯 보인다(Phase 34)
pub const SIZE_JITTER: f64 = 0.15;
/// 어떤 꽃과도 심하게 포개지지 않는가
fn is_clear(radius: f64, (x, y): (f64, f64), placed: &[PlacedFlower]) -> bool {
    placed.iter().all(|q| {
        let touch = q.diameter_mm / 2.0 + radius;
        (q.x_mm - x).hypot(q.y_mm - y) > touch * MIN_GAP_RATIO
    })
}

// 원사이드 원근감: 꼭짓점의 꽃은 0.82배, 밑변의 꽃은 1.08배 (시안과 같은 값)
pub const PERSPECTIVE_APEX: f64 = 0.82;
pub const PERSPECTIVE_BASE: f64 = 1.08;
/// 꽃 회전 범위 (±28도). 옆모습 꽃(튤립·카라)을 거꾸로 돌리지 않을 만큼만
pub const MAX_ROTATION_DEG: f64 = 28.0;

/// 주인공 꽃을 한 송이씩 놓는다. 순서를 섞은 뒤, 송이마다 후보 자리를 최소 MAIN_TRIES개 뽑아
/// "이미 놓인 꽃과 많이 겹치거나, 같은 꽃·색이 바로 옆인" 정도(비용)가 가장 낮은 자리를 고른다.
/// 그때까지 심하게 포개지지 않는 자리가 없으면 MAX_MAIN_TRIES까지 더 뽑는다.
/// `inner`: 영역의 몇 배 안쪽까지 쓸지 (라운드 0.88, 내추럴 1.0). 가장자리는 필러와 잎 몫이다.
/// 원사이드는 꼭짓점(뒤쪽 높은 곳)에 가까울수록 작게 그려 원근감을 준다.
pub fn place_mains(
    stems: &[Stem],
    region: &Region,
    inner: f64,
    rng: &mut Rng,
) -> Vec<PlacedFlower> {
    // 같은 색이 입력 순서대로 몰려 놓이지 않게 순서를 섞는다
    let mut order: Vec<&Stem> = stems.iter().collect();
    shuffle(&mut order, rng);
    // 앞뒤 줄을 정한다 (rows[i]가 order[i]의 줄)
    let rows = assign_rows(&order);

    let mut placed: Vec<PlacedFlower> = Vec::with_capacity(stems.len());
    // zip: 꽃과 그 줄을 짝지어 하나씩 꺼낸다
    for (stem, &row) in order.into_iter().zip(&rows) {
        let radius = stem.head_size_mm / 2.0
            * rng.range(1.0 - SIZE_JITTER, 1.0 + SIZE_JITTER)
            * row_scale(row);

        let mut best = (0.0, 0.0);
        let mut best_cost = f64::INFINITY;
        for attempt in 1..=MAX_MAIN_TRIES {
            // 안쪽 영역(inner배)에서 고르게 뽑는다. 시안은 중심 쪽으로 몰아 뽑아서
            // 꽃이 많으면 가운데에서 심하게 포개졌다(10송이 배치의 81%)
            // 그 줄이 설 수 없는 높이면 다시 뽑는다(시도 횟수에 세지 않는다).
            // loop는 break에 준 값을 돌려주는 식이다
            let candidate = loop {
                let (x, y) = region.sample(rng);
                let c = (x * inner, y * inner);
                if row_allows(row, region, c.1) {
                    break c;
                }
            };
            let cost = row_cost(stem, row, radius, candidate, &placed, &rows);
            if cost < best_cost {
                best_cost = cost;
                best = candidate;
            }
            // 최소 MAIN_TRIES번은 보고, 그 뒤로는 심하게 포개지지 않는 자리를 찾으면 멈춘다
            if attempt >= MAIN_TRIES && is_clear(radius, best, &placed) {
                break;
            }
        }

        placed.push(PlacedFlower {
            flower: stem.flower.clone(),
            color: stem.color.clone(),
            role: stem.role,
            x_mm: best.0,
            y_mm: best.1,
            diameter_mm: radius * 2.0 * perspective(region, best.1),
            rotation_deg: rng.range(-MAX_ROTATION_DEG, MAX_ROTATION_DEG),
        });
    }
    placed
}

// 자리 비용: 이미 놓인 꽃과 반지름 합의 60%보다 가까우면 겹친 만큼, 같은 꽃·색이
// 반지름 합의 1.35배 안에 있으면 조금 더한다 (60%는 Phase 34에서 80%를 낮춘 값)
fn placement_cost(stem: &Stem, radius: f64, (x, y): (f64, f64), placed: &[PlacedFlower]) -> f64 {
    let mut cost = 0.0;
    for q in placed {
        let d = (q.x_mm - x).hypot(q.y_mm - y);
        let touch = q.diameter_mm / 2.0 + radius;
        let allowed = touch * 0.6;
        if d < allowed {
            cost += (allowed - d) / allowed * 3.0;
        }
        if q.flower == stem.flower && q.color == stem.color && d < touch * 1.35 {
            cost += 0.7;
        }
    }
    cost
}

// 원사이드 원근감: 꼭짓점(뒤쪽 높은 곳)에서 밑변으로 갈수록 0.82배 → 1.08배
fn perspective(region: &Region, y: f64) -> f64 {
    match *region {
        Region::Ellipse { .. } => 1.0,
        Region::Triangle { a, b, .. } => {
            // clamp: 범위 밖 값을 경계로 자른다
            let t = ((y - a.1) / (b.1 - a.1)).clamp(0.0, 1.0);
            PERSPECTIVE_APEX + (PERSPECTIVE_BASE - PERSPECTIVE_APEX) * t
        }
    }
}

// 피셔-예이츠 섞기: 뒤에서부터 남은 것 중 하나를 골라 자리를 바꾼다. 모든 순서가 같은 확률
fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for i in (1..items.len()).rev() {
        // as usize: 0 이상 i+1 미만 실수를 정수로 자른다
        let j = (rng.next_f64() * (i + 1) as f64) as usize;
        items.swap(i, j);
    }
}

/// 필러 한 줄기 자리를 정할 때 뽑아 보는 후보 수 (시안과 같은 값)
pub const FILLER_TRIES: usize = 18;
/// 필러는 영역 가장자리를 살짝 넘어서도 놓는다 (꽃다발 윤곽이 부드러워진다)
pub const FILLER_REACH: f64 = 1.02;

/// 필러(안개꽃 등)를 주인공 꽃 사이 빈틈에 놓는다. 줄기마다 후보 FILLER_TRIES개 중
/// 이미 놓인 꽃(주인공 + 먼저 놓은 필러)과 가장 멀리 떨어진 자리를 고른다.
pub fn place_fillers(
    stems: &[Stem],
    region: &Region,
    mains: &[PlacedFlower],
    rng: &mut Rng,
) -> Vec<PlacedFlower> {
    let mut fillers: Vec<PlacedFlower> = Vec::with_capacity(stems.len());
    for stem in stems {
        let mut best = (0.0, 0.0);
        let mut best_gap = f64::NEG_INFINITY;
        for _ in 0..FILLER_TRIES {
            let (x, y) = region.sample(rng);
            let candidate = (x * FILLER_REACH, y * FILLER_REACH);
            // chain: 두 목록을 이어서 하나처럼 돈다 (주인공 꽃 + 먼저 놓은 필러)
            let gap = mains
                .iter()
                .chain(&fillers)
                .map(|q| {
                    (q.x_mm - candidate.0).hypot(q.y_mm - candidate.1) - q.diameter_mm / 2.0 * 0.7
                })
                .fold(f64::INFINITY, f64::min);
            if gap > best_gap {
                best_gap = gap;
                best = candidate;
            }
        }
        fillers.push(PlacedFlower {
            flower: stem.flower.clone(),
            color: stem.color.clone(),
            role: stem.role,
            x_mm: best.0,
            y_mm: best.1,
            diameter_mm: stem.head_size_mm * rng.range(1.0 - SIZE_JITTER, 1.0 + SIZE_JITTER),
            rotation_deg: rng.range(-MAX_ROTATION_DEG, MAX_ROTATION_DEG),
        });
    }
    fillers
}

/// 잎 밑동을 영역 경계의 몇 배 지점에 둘지. 잎은 밑동에서 바깥으로 뻗어 테두리를 살짝 넘는다.
/// 0.8이면 잎이 포장지 밖으로 길게 뻗어 "잎 다발"처럼 보여서, 꽃 사이로 비치도록 안쪽으로 당겼다
pub const GREENERY_ANCHOR: f64 = 0.75;
/// 잎 방향을 흔드는 폭 (±8도, 시안과 같은 값)
pub const GREENERY_JITTER_DEG: f64 = 8.0;

/// 잎을 테두리를 따라 고르게 펼쳐 놓는다. 방향 각도(오른쪽 0도, y가 아래로 커지므로 위쪽 -90도)를
/// 타원은 -195~15도(위쪽 반원과 양옆), 삼각형은 -160~-20도(위쪽 부채꼴)에 나눠 주고 조금 흔든다.
/// 위치(x, y)는 잎 밑동, 회전은 "위를 향한 잎 이미지"를 시계 방향으로 돌린 각도라서 잎이 바깥을 향한다.
pub fn place_greenery(stems: &[Stem], region: &Region, rng: &mut Rng) -> Vec<PlacedFlower> {
    let (from, to) = match region {
        Region::Ellipse { .. } => (-195.0, 15.0),
        Region::Triangle { .. } => (-160.0, -20.0),
    };
    let n = stems.len();
    let mut leaves = Vec::with_capacity(n);
    // enumerate: (순번, 값)을 함께 준다
    for (i, stem) in stems.iter().enumerate() {
        // 첫 잎은 from, 마지막 잎은 to. 한 장뿐이면 가운데
        let t = if n > 1 {
            i as f64 / (n - 1) as f64
        } else {
            0.5
        };
        let angle = from + (to - from) * t + rng.range(-GREENERY_JITTER_DEG, GREENERY_JITTER_DEG);
        let (dx, dy) = (angle.to_radians().cos(), angle.to_radians().sin());
        let edge = region.reach(dx, dy);
        leaves.push(PlacedFlower {
            flower: stem.flower.clone(),
            color: stem.color.clone(),
            role: stem.role,
            x_mm: dx * edge * GREENERY_ANCHOR,
            y_mm: dy * edge * GREENERY_ANCHOR,
            diameter_mm: stem.head_size_mm * rng.range(1.0 - SIZE_JITTER, 1.0 + SIZE_JITTER),
            // 위를 향한 잎(-90도)을 바깥 방향(angle)으로 돌리는 각도
            rotation_deg: angle + 90.0,
        });
    }
    leaves
}

/// 꽃대가 길쭉한 꽃(지름 = 꽃대 폭). render는 이 꽃들을 폭에 맞춰 위아래로 길게 그린다
pub const SPIKE_FLOWERS: &[&str] = &["stock", "delphinium"];

fn is_spike(f: &PlacedFlower) -> bool {
    SPIKE_FLOWERS.contains(&f.flower.as_str())
}

/// 앞뒤 깊이 배치에서 주인공 꽃 한 송이가 설 줄 (Phase 34).
/// 꽃집 꽃다발처럼 뒷줄은 위쪽에 조금 작게, 앞줄은 아래쪽에 조금 크게 둔다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// 줄을 나누지 않는다(주인공 꽃이 MIN_STEMS_FOR_ROWS송이 미만). 지금까지와 같다
    Free,
    /// 뒷줄: 위쪽에 조금 작게
    Back,
    /// 뒷줄로 먼저 보낸 옆모습 꽃(카라·튤립): 더 작게
    BackSide,
    /// 뒷줄로 먼저 보낸 꽃대 꽃(스토크·델피니움): 띠보다 위에만 선다.
    /// render가 꽃을 계산보다 크게 그려서, 가운데에 두면 앞줄 꽃에 가려졌다
    BackSpike,
    /// 앞줄: 아래쪽에 조금 크게
    Front,
}

/// 옆모습이 예쁜 꽃. 앞에 정면으로 크게 두면 꽃다발에서 떡하니 튀어서 뒷줄로 보낸다
pub const SIDE_VIEW_FLOWERS: &[&str] = &["calla", "tulip"];
/// 주인공 꽃이 이만큼 이상일 때만 앞뒤 줄로 나눈다 (한 송이·두 송이는 나눌 깊이가 없다)
pub const MIN_STEMS_FOR_ROWS: usize = 3;

/// 놓을 순서대로 받은 주인공 꽃의 줄을 정한다(돌려주는 순서 = 받은 순서).
/// 절반(내림)을 뒷줄로 보내되, 다른 꽃과 섞여 있으면 옆모습 꽃과 꽃대 꽃을 먼저 보낸다.
/// 먼저 보낼 꽃이 절반보다 많으면 그 꽃들은 모두 뒷줄이다
pub fn assign_rows(order: &[&Stem]) -> Vec<Row> {
    let n = order.len();
    if n < MIN_STEMS_FOR_ROWS {
        return vec![Row::Free; n];
    }
    let side = |s: &Stem| SIDE_VIEW_FLOWERS.contains(&s.flower.as_str());
    let early = |s: &Stem| side(s) || SPIKE_FLOWERS.contains(&s.flower.as_str());
    let early_count = order.iter().filter(|s| early(s)).count();
    // 모두 먼저 보낼 꽃이면(튤립만 7송이 등) 가릴 것이 없으니 보통처럼 나눈다
    let mixed = early_count < n;

    let mut rows = vec![Row::Front; n];
    let mut backs = 0;
    if mixed {
        for (row, s) in rows.iter_mut().zip(order) {
            if early(s) {
                *row = if side(s) {
                    Row::BackSide
                } else {
                    Row::BackSpike
                };
                backs += 1;
            }
        }
    }
    // 남은 뒷줄 자리는 앞에서부터 채운다
    for (row, s) in rows.iter_mut().zip(order) {
        if backs >= n / 2 {
            break;
        }
        if !(mixed && early(s)) {
            *row = Row::Back;
            backs += 1;
        }
    }
    rows
}

/// 뒷줄 꽃 크기 배율. 멀리 있는 꽃이 작아 보이는 원근감
pub const BACK_SCALE: f64 = 0.9;
/// 뒷줄로 보낸 옆모습 꽃(카라·튤립) 배율. 한 송이가 떡하니 튀지 않게 더 작게
pub const BACK_SIDE_SCALE: f64 = 0.8;
/// 앞줄 꽃 크기 배율
pub const FRONT_SCALE: f64 = 1.05;

/// 줄에 따라 꽃 지름에 곱하는 배율
pub fn row_scale(row: Row) -> f64 {
    match row {
        Row::Free => 1.0,
        Row::Back | Row::BackSpike => BACK_SCALE,
        Row::BackSide => BACK_SIDE_SCALE,
        Row::Front => FRONT_SCALE,
    }
}

/// 두 줄이 섞이는 가운데 띠의 절반 높이(영역 높이의 비율).
/// 뒷줄은 중심에서 이만큼 아래까지, 앞줄은 이만큼 위까지 올 수 있다.
/// 위아래로 딱 나누면 꽃이 흩어져 포장지가 많이 보였다(Phase 34 실험)
pub const ROW_BAND: f64 = 0.15;

/// 그 줄의 꽃이 높이 y(아래로 갈수록 큼)에 설 수 있는가. 뒷줄은 위쪽, 앞줄은 아래쪽
pub fn row_allows(row: Row, region: &Region, y: f64) -> bool {
    let (_, top, _, bottom) = region.bounding_box();
    let band = (bottom - top) * ROW_BAND;
    match row {
        Row::Free => true,
        Row::Back | Row::BackSide => y <= band,
        Row::BackSpike => y <= -band,
        Row::Front => y >= -band,
    }
}

/// 다른 줄 꽃과 겹칠 때 비용에 곱하는 값. 앞줄이 뒷줄을 조금 가려야 층이 생긴다
pub const CROSS_ROW_WEIGHT: f64 = 0.5;

// 같은 줄인가 (뒷줄의 세 종류는 같은 줄로 본다)
fn same_row(a: Row, b: Row) -> bool {
    let back = |r| matches!(r, Row::Back | Row::BackSide | Row::BackSpike);
    a == b || (back(a) && back(b))
}

/// 줄을 따지는 자리 비용. `placed`와 `rows`는 같은 순서로 짝을 이룬다.
/// 다른 줄 꽃과의 겹침은 CROSS_ROW_WEIGHT만 센다. 줄이 없거나(Free) 꽃대 꽃이면 전부 센다:
/// 꽃대 꽃이 반쯤 가려지면 AI가 가려진 조각을 다른 꽃으로 그렸다
pub fn row_cost(
    stem: &Stem,
    row: Row,
    radius: f64,
    pos: (f64, f64),
    placed: &[PlacedFlower],
    rows: &[Row],
) -> f64 {
    placed
        .iter()
        .zip(rows)
        .map(|(q, &q_row)| {
            let full = row == Row::Free
                || q_row == Row::Free
                || same_row(row, q_row)
                || is_spike(q)
                || SPIKE_FLOWERS.contains(&stem.flower.as_str());
            let weight = if full { 1.0 } else { CROSS_ROW_WEIGHT };
            // slice::from_ref: 꽃 하나를 복사 없이 길이 1짜리 목록처럼 빌려 준다
            weight * placement_cost(stem, radius, pos, std::slice::from_ref(q))
        })
        .sum()
}

/// 라운드·원사이드·한 송이는 주인공 꽃을 영역의 0.88배 안쪽에 둔다(가장자리는 필러·잎 몫).
/// 내추럴은 성기게 퍼지도록 영역 끝까지 쓴다 (시안과 같은 값)
pub const MAIN_INNER: f64 = 0.88;

/// 후보 장면 하나를 만든다: 송이를 펼치고, 모양 영역을 정하고, 주인공 꽃 → 필러 → 잎 순서로
/// 자리를 정한 뒤 그리는 순서(잎 → 필러 → 주인공, 주인공은 꽃대 먼저, 그다음 위쪽 먼저)로 늘어놓는다.
/// 앞에서 보면 아래쪽 꽃이 보는 사람에게 더 가까워서 위쪽 꽃을 살짝 가린다.
pub fn place_candidate(input: &BouquetInput, catalog: &Catalog, rng: &mut Rng) -> Scene {
    let stems = expand_stems(input, catalog);
    let region = Region::for_shape(input.shape, bouquet_radius(input, catalog));
    let inner = if input.shape == Shape::Natural {
        1.0
    } else {
        MAIN_INNER
    };

    // 역할별로 나눈다. cloned(): 빌린 Stem을 복제해 새 목록이 소유하게 한다
    let of_role =
        |role: Role| -> Vec<Stem> { stems.iter().filter(|s| s.role == role).cloned().collect() };
    let mut mains = place_mains(&of_role(Role::Main), &region, inner, rng);
    let fillers = place_fillers(&of_role(Role::Filler), &region, &mains, rng);
    let greenery = place_greenery(&of_role(Role::Greenery), &region, rng);

    // 주인공 꽃은 꽃대를 먼저(맨 뒤에), 그다음 위쪽(y가 작은 쪽)부터 그린다.
    // 꽃대는 위아래로 길게 그려져서 앞에 오면 위쪽 꽃을 가린다(꽃집에서도 키 큰 꽃대는 뒤에 꽂는다).
    // bool은 false < true라서 b와 a를 바꿔 비교하면 꽃대(true)가 앞에 온다.
    // then: 앞의 비교가 같을 때만 다음 비교를 쓴다. total_cmp: NaN까지 포함해 실수의 순서를 정한다
    mains.sort_by(|a, b| {
        is_spike(b)
            .cmp(&is_spike(a))
            .then(a.y_mm.total_cmp(&b.y_mm))
    });

    let mut flowers = greenery;
    flowers.extend(fillers);
    flowers.extend(mains);
    Scene {
        shape: input.shape,
        region,
        wrapping: input.wrapping.clone(),
        flowers,
    }
}

// 점수 가중치 (시안과 같은 값). 합이 1이라 total은 0~1 (가려짐 감점 전)
pub const WEIGHT_COVERAGE: f64 = 0.36;
pub const WEIGHT_OVERLAP: f64 = 0.30;
pub const WEIGHT_SPREAD: f64 = 0.22;
pub const WEIGHT_BALANCE: f64 = 0.12;
/// 주인공 꽃이 앞의 꽃에 가려지지 않고 보이는 비율의 최소값.
/// 이보다 많이 가려진 꽃이 있으면 AI가 빼먹을 수 있어서 그 후보는 크게 감점한다
pub const MIN_VISIBILITY: f64 = 0.6;
/// 가려짐 감점. 다른 점수를 모두 더해도 1을 넘지 않으므로, 감점된 후보는 감점 없는 후보를 이길 수 없다
pub const HIDDEN_PENALTY: f64 = 1.0;
/// 좌우 균형: 주인공 꽃 무게중심이 영역 가로 반지름의 이 비율만큼 치우치면 균형 0점 (시안 30/112)
pub const BALANCE_RANGE: f64 = 0.27;

/// 후보 장면의 점수. 각 항목은 0~1이고 클수록 좋다
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Score {
    /// 영역(0.9배 안쪽)이 꽃으로 채워진 비율. 빈틈이 적을수록 높다
    pub coverage: f64,
    /// 주인공 꽃끼리 심하게 겹치지 않은 정도
    pub overlap: f64,
    /// 같은 꽃·색끼리 떨어져 있는 정도 (색이 한쪽에 뭉치지 않음)
    pub spread: f64,
    /// 주인공 꽃이 좌우로 고르게 놓인 정도 (내추럴은 일부러 비대칭이라 항상 1)
    pub balance: f64,
    /// 가장 많이 가려진 주인공 꽃이 보이는 비율
    pub min_visibility: f64,
    /// 가중 합. min_visibility가 MIN_VISIBILITY보다 작으면 HIDDEN_PENALTY를 뺀다
    pub total: f64,
}

/// 후보 장면에 점수를 매긴다. `layout`이 후보 여러 개 중 total이 가장 높은 것을 고른다
pub fn score(scene: &Scene) -> Score {
    // 목록 순서(그리는 순서)를 지킨 채로 역할별로 나눈다
    let mains: Vec<&PlacedFlower> = scene
        .flowers
        .iter()
        .filter(|f| f.role == Role::Main)
        .collect();
    let fillers: Vec<&PlacedFlower> = scene
        .flowers
        .iter()
        .filter(|f| f.role == Role::Filler)
        .collect();

    let coverage = coverage(&scene.region, &mains, &fillers);
    let overlap = overlap(&mains);
    let spread = spread(&mains);
    let balance = if scene.shape == Shape::Natural {
        1.0
    } else {
        balance(&scene.region, &mains)
    };
    let min_visibility = min_visibility(&mains);

    let mut total = WEIGHT_COVERAGE * coverage
        + WEIGHT_OVERLAP * overlap
        + WEIGHT_SPREAD * spread
        + WEIGHT_BALANCE * balance;
    if min_visibility < MIN_VISIBILITY {
        total -= HIDDEN_PENALTY;
    }
    Score {
        coverage,
        overlap,
        spread,
        balance,
        min_visibility,
        total,
    }
}

// 격자 한 변의 점 개수. 클수록 정확하지만 느리다
const GRID: usize = 41;

// 사각형 (min_x, min_y, max_x, max_y) 위에 GRID × GRID 격자 점을 찍는다
fn grid_points(
    (min_x, min_y, max_x, max_y): (f64, f64, f64, f64),
) -> impl Iterator<Item = (f64, f64)> {
    let step = |lo: f64, hi: f64, i: usize| lo + (hi - lo) * i as f64 / (GRID - 1) as f64;
    // move: 클로저가 바깥 값(step, min_x 등)을 복사해 가져가서, 함수가 끝난 뒤에도 쓸 수 있게 한다
    (0..GRID)
        .flat_map(move |i| (0..GRID).map(move |j| (step(min_x, max_x, i), step(min_y, max_y, j))))
}

fn inside(f: &PlacedFlower, (x, y): (f64, f64), scale: f64) -> bool {
    (f.x_mm - x).hypot(f.y_mm - y) < f.diameter_mm / 2.0 * scale
}

// 영역 0.9배 안쪽의 격자 점 중 꽃(주인공은 반지름 1.05배, 필러는 0.8배)에 덮인 비율 (시안과 같은 값)
fn coverage(region: &Region, mains: &[&PlacedFlower], fillers: &[&PlacedFlower]) -> f64 {
    let (min_x, min_y, max_x, max_y) = region.bounding_box();
    let (mut total, mut covered) = (0, 0);
    for p in grid_points((min_x * 0.9, min_y * 0.9, max_x * 0.9, max_y * 0.9)) {
        if !region.contains(p.0 / 0.9, p.1 / 0.9) {
            continue;
        }
        total += 1;
        if mains.iter().any(|f| inside(f, p, 1.05)) || fillers.iter().any(|f| inside(f, p, 0.8)) {
            covered += 1;
        }
    }
    if total == 0 {
        0.0
    } else {
        f64::from(covered) / f64::from(total)
    }
}

// 주인공 꽃 쌍마다 중심 거리가 반지름 합의 0.66배보다 가까우면 가까운 만큼 더해 점수를 깎는다 (시안과 같은 값)
fn overlap(mains: &[&PlacedFlower]) -> f64 {
    let mut sum = 0.0;
    for (i, a) in mains.iter().enumerate() {
        for b in &mains[i + 1..] {
            let q =
                (a.x_mm - b.x_mm).hypot(a.y_mm - b.y_mm) / ((a.diameter_mm + b.diameter_mm) / 2.0);
            if q < 0.66 {
                sum += (0.66 - q) / 0.66;
            }
        }
    }
    1.0 - (sum / mains.len().max(1) as f64 * 2.2).min(1.0)
}

// 주인공 꽃마다 가장 가까운 같은 꽃·색까지의 거리 / (반지름 × 3), 최대 1의 평균
fn spread(mains: &[&PlacedFlower]) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (i, a) in mains.iter().enumerate() {
        let nearest = mains
            .iter()
            .enumerate()
            .filter(|&(j, b)| j != i && b.flower == a.flower && b.color == a.color)
            .map(|(_, b)| (a.x_mm - b.x_mm).hypot(a.y_mm - b.y_mm))
            .fold(f64::INFINITY, f64::min);
        if nearest.is_finite() {
            sum += (nearest / (a.diameter_mm / 2.0 * 3.0)).min(1.0);
            n += 1.0;
        }
    }
    if n == 0.0 { 1.0 } else { sum / n }
}

// 주인공 꽃 x 평균이 가운데(0)에서 영역 가로 반지름 × BALANCE_RANGE만큼 치우치면 0점
fn balance(region: &Region, mains: &[&PlacedFlower]) -> f64 {
    if mains.is_empty() {
        return 1.0;
    }
    let (min_x, _, max_x, _) = region.bounding_box();
    let half_width = (max_x - min_x) / 2.0;
    let mean_x = mains.iter().map(|f| f.x_mm).sum::<f64>() / mains.len() as f64;
    1.0 - (mean_x.abs() / (half_width * BALANCE_RANGE)).min(1.0)
}

// `i`번째 꽃의 원 안 격자 점 중 "나중에 그려지는(앞에 있는) 꽃"에 덮이지 않은 비율
pub(crate) fn visibility(flowers: &[&PlacedFlower], i: usize) -> f64 {
    let back = flowers[i];
    let r = back.diameter_mm / 2.0;
    let bbox = (back.x_mm - r, back.y_mm - r, back.x_mm + r, back.y_mm + r);
    let (mut total, mut visible) = (0, 0);
    for p in grid_points(bbox) {
        if !inside(back, p, 1.0) {
            continue;
        }
        total += 1;
        if !flowers[i + 1..].iter().any(|front| inside(front, p, 1.0)) {
            visible += 1;
        }
    }
    if total == 0 {
        1.0
    } else {
        f64::from(visible) / f64::from(total)
    }
}

// 가장 많이 가려진 꽃이 보이는 비율
pub(crate) fn min_visibility(flowers: &[&PlacedFlower]) -> f64 {
    (0..flowers.len())
        .map(|i| visibility(flowers, i))
        .fold(1.0, f64::min)
}

/// seed 하나로 만들어 보는 후보 장면 수
pub const CANDIDATES: usize = 30;

/// 꽃다발 장면을 만든다. seed에서 후보 CANDIDATES개를 만들어 점수(total)가 가장 높은 것을 고른다.
/// 같은 입력 + 같은 seed면 항상 같은 장면이다. `validate`를 통과한 입력만 받는다.
pub fn layout(input: &BouquetInput, catalog: &Catalog, seed: u64) -> Scene {
    // seed로 만든 생성기에서 후보마다 seed를 하나씩 뽑아 쓴다.
    // 후보끼리 생성기를 나눠 쓰지 않아서, 한 후보의 배치가 다른 후보에 영향을 주지 않는다
    let mut seeds = Rng::new(seed);
    let mut best: Option<(Scene, f64)> = None;
    for _ in 0..CANDIDATES {
        let scene = place_candidate(input, catalog, &mut Rng::new(seeds.next_u64()));
        let total = score(&scene).total;
        // 점수가 같으면 먼저 만든 후보를 남긴다 (결정적)
        if best
            .as_ref()
            .is_none_or(|(_, best_total)| total > *best_total)
        {
            best = Some((scene, total));
        }
    }
    best.expect("CANDIDATES는 1 이상이다").0
}

/// 꽃송이를 놓을 수 있는 영역. 좌표는 mm, 원점은 꽃다발 윗면의 중심, y는 아래로 갈수록 커진다
/// (이미지 좌표와 같은 방향이라 render가 그대로 옮길 수 있다).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Region {
    /// 라운드·내추럴: 가로 반지름 rx, 세로 반지름 ry인 타원
    Ellipse { rx: f64, ry: f64 },
    /// 원사이드: 꼭짓점 세 개로 정한 삼각형
    Triangle {
        a: (f64, f64),
        b: (f64, f64),
        c: (f64, f64),
    },
}

impl Region {
    /// 꽃다발 모양과 반지름(`bouquet_radius`)으로 영역을 만든다.
    /// 영역 넓이는 반지름 R인 원과 같다(내추럴만 NATURAL_LOOSENESS배). 모양만 바뀌고 꽃이 들어갈 자리는 같다.
    pub fn for_shape(shape: Shape, radius: f64) -> Region {
        match shape {
            Shape::Round => ellipse(radius * radius, ROUND_ASPECT),
            Shape::Natural => ellipse(radius * radius * NATURAL_LOOSENESS, NATURAL_ASPECT),
            Shape::Single => Region::Ellipse {
                rx: radius,
                ry: radius,
            },
            Shape::OneSide => {
                // 폭 = 높이 = h인 삼각형의 넓이 h²/2 = πR² → h = R·√(2π)
                let h = radius * (2.0 * PI).sqrt();
                // 무게중심은 꼭짓점에서 높이의 2/3 아래. 그 점을 원점에 둔다
                Region::Triangle {
                    a: (0.0, -h * 2.0 / 3.0),
                    b: (-h / 2.0, h / 3.0),
                    c: (h / 2.0, h / 3.0),
                }
            }
        }
    }

    /// 영역 안의 점 하나를 고르게(어느 자리든 같은 확률로) 뽑는다
    pub fn sample(&self, rng: &mut Rng) -> (f64, f64) {
        // 거절 샘플링: 영역을 감싸는 사각형에서 고르게 뽑고, 영역 밖이면 다시 뽑는다.
        // 타원은 약 79%, 삼각형은 50%가 한 번에 들어와서 몇 번 안에 끝난다
        let (min_x, min_y, max_x, max_y) = self.bounding_box();
        loop {
            let x = rng.range(min_x, max_x);
            let y = rng.range(min_y, max_y);
            if self.contains(x, y) {
                return (x, y);
            }
        }
    }

    // 원점에서 방향 (dx, dy)로 뻗은 선이 경계와 만나는 거리. 이분 탐색으로 찾아서
    // 타원과 삼각형에 같은 방법을 쓴다 (원점은 항상 영역 안이다)
    fn reach(&self, dx: f64, dy: f64) -> f64 {
        let (min_x, min_y, max_x, max_y) = self.bounding_box();
        let (mut inside, mut outside) = (0.0, (max_x - min_x).hypot(max_y - min_y));
        // 60번이면 구간이 처음의 2^-60배로 줄어 mm 단위에서는 충분하다
        for _ in 0..60 {
            let mid = (inside + outside) / 2.0;
            if self.contains(dx * mid, dy * mid) {
                inside = mid;
            } else {
                outside = mid;
            }
        }
        inside
    }

    // 영역을 감싸는 가장 작은 사각형 (왼쪽, 위, 오른쪽, 아래)
    fn bounding_box(&self) -> (f64, f64, f64, f64) {
        match *self {
            Region::Ellipse { rx, ry } => (-rx, -ry, rx, ry),
            Region::Triangle { a, b, c } => (
                a.0.min(b.0).min(c.0),
                a.1.min(b.1).min(c.1),
                a.0.max(b.0).max(c.0),
                a.1.max(b.1).max(c.1),
            ),
        }
    }

    /// 점 (x, y)가 영역 안(경계 포함)에 있는가
    pub fn contains(&self, x: f64, y: f64) -> bool {
        // match: enum의 경우마다 안의 데이터를 꺼내 다른 계산을 한다
        match *self {
            // 타원 방정식 (x/rx)² + (y/ry)² ≤ 1
            Region::Ellipse { rx, ry } => (x / rx).powi(2) + (y / ry).powi(2) <= 1.0,
            // 점이 세 변 모두의 같은 쪽에 있으면 안이다. 변마다 외적의 부호를 보고,
            // 꼭짓점 순서(시계/반시계)와 상관없도록 "부호가 섞였는가"만 확인한다
            Region::Triangle { a, b, c } => {
                let d1 = side((x, y), a, b);
                let d2 = side((x, y), b, c);
                let d3 = side((x, y), c, a);
                let has_negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
                let has_positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
                !(has_negative && has_positive)
            }
        }
    }
}

// 넓이 π·r2, 가로:세로 = aspect인 타원. rx·ry = r2이고 rx = aspect·ry
fn ellipse(r2: f64, aspect: f64) -> Region {
    let ry = (r2 / aspect).sqrt();
    Region::Ellipse {
        rx: ry * aspect,
        ry,
    }
}

// 점 p가 선분 a→b의 어느 쪽에 있는지 (양수/음수/0 = 선 위)
fn side(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::FlowerSpec;
    use crate::input::{ItemInput, Shape, Size};

    fn flower(slug: &str, role: Role, head_size_mm: u16) -> FlowerSpec {
        FlowerSpec {
            slug: slug.into(),
            role,
            head_size_mm,
            available_months: (1..=12).collect(),
            colors: vec![],
            caution_in: vec![],
        }
    }

    fn catalog() -> Catalog {
        Catalog {
            flowers: vec![
                flower("rose", Role::Main, 70),
                flower("stock", Role::Main, 40),
                flower("calla", Role::Main, 60),
                flower("carnation", Role::Main, 60),
                flower("delphinium", Role::Main, 40),
                flower("gypsophila", Role::Filler, 8),
                flower("eucalyptus", Role::Greenery, 40),
            ],
            wrappings: vec![],
            sizes: vec![],
            prices: vec![],
        }
    }

    fn input(items: &[(&str, u16)]) -> BouquetInput {
        BouquetInput {
            shape: Shape::Round,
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
        }
    }

    // 실수 계산은 마지막 자리에서 오차가 날 수 있어서 아주 작은 차이는 같다고 본다.
    // 넓이(수만 mm²)처럼 큰 값도 있어서 값 크기에 비례한 오차(10억분의 1)를 허용한다
    fn assert_close(actual: f64, expected: f64) {
        let tolerance = 1e-9 * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= tolerance,
            "{actual} != {expected}"
        );
    }

    #[test]
    fn single_rose_radius_comes_from_its_head_area() {
        // 지름 70mm 장미 1송이: 면적 π·35² / 0.75 인 원의 반지름
        let expected = (PI * 35.0 * 35.0 / PACKING_DENSITY / PI).sqrt();
        assert_close(bouquet_radius(&input(&[("rose", 1)]), &catalog()), expected);
    }

    #[test]
    fn ten_roses_make_a_bouquet_about_25cm_wide() {
        // 실제 감각과 맞는지 확인: 장미 10송이 라운드 꽃다발 윗면은 지름 20~30cm 정도
        let r = bouquet_radius(&input(&[("rose", 10)]), &catalog());
        assert!((100.0..150.0).contains(&r), "반지름 {r}mm");
    }

    #[test]
    fn four_times_the_stems_doubles_the_radius() {
        // 면적이 4배면 반지름은 2배
        let one = bouquet_radius(&input(&[("rose", 3)]), &catalog());
        let four = bouquet_radius(&input(&[("rose", 12)]), &catalog());
        assert_close(four, one * 2.0);
    }

    #[test]
    fn small_fillers_add_little() {
        // 안개꽃(8mm) 6송이는 장미(70mm) 한 송이 면적의 10%도 안 된다
        let roses = bouquet_radius(&input(&[("rose", 10)]), &catalog());
        let with_filler = bouquet_radius(&input(&[("rose", 10), ("gypsophila", 6)]), &catalog());
        assert!(with_filler > roses);
        assert!(with_filler < roses * 1.01, "{roses} → {with_filler}");
    }

    #[test]
    fn greenery_does_not_change_the_radius() {
        let roses = bouquet_radius(&input(&[("rose", 10)]), &catalog());
        let with_leaves = bouquet_radius(&input(&[("rose", 10), ("eucalyptus", 5)]), &catalog());
        assert_close(with_leaves, roses);
    }

    // ---- Region::contains ----

    #[test]
    fn ellipse_contains_points_inside_and_on_the_edge() {
        let e = Region::Ellipse {
            rx: 100.0,
            ry: 50.0,
        };
        let cases = [
            ((0.0, 0.0), true),
            ((100.0, 0.0), true), // 경계
            ((99.0, 0.0), true),
            ((101.0, 0.0), false),
            ((0.0, -49.0), true),
            ((0.0, 51.0), false),
            ((60.0, 30.0), true),  // 0.36 + 0.36 = 0.72
            ((70.0, 40.0), false), // 0.49 + 0.64 = 1.13
        ];
        for ((x, y), inside) in cases {
            assert_eq!(e.contains(x, y), inside, "({x}, {y})");
        }
    }

    // 꼭짓점이 위에 있는 삼각형 (원사이드 모양)
    fn upright() -> Region {
        Region::Triangle {
            a: (0.0, -100.0),
            b: (-100.0, 100.0),
            c: (100.0, 100.0),
        }
    }

    #[test]
    fn triangle_contains_points_inside_and_on_the_edge() {
        let cases = [
            ((0.0, 33.0), true),   // 무게중심 근처
            ((0.0, -100.0), true), // 꼭짓점
            ((0.0, -99.0), true),
            ((0.0, -101.0), false),
            ((-99.0, 99.0), true),
            ((0.0, 101.0), false),
            // y = -10에서 왼쪽 변은 x = -45
            ((-40.0, -10.0), true),
            ((-60.0, -10.0), false),
        ];
        for ((x, y), inside) in cases {
            assert_eq!(upright().contains(x, y), inside, "({x}, {y})");
        }
    }

    #[test]
    fn triangle_result_does_not_depend_on_vertex_order() {
        // 꼭짓점을 시계 방향으로 줘도 반시계 방향과 같은 결과
        let reversed = Region::Triangle {
            a: (0.0, -100.0),
            b: (100.0, 100.0),
            c: (-100.0, 100.0),
        };
        for (x, y) in [(0.0, 33.0), (-60.0, -10.0), (-40.0, -10.0), (0.0, 101.0)] {
            assert_eq!(
                reversed.contains(x, y),
                upright().contains(x, y),
                "({x}, {y})"
            );
        }
    }

    // ---- Region::for_shape ----

    fn area(region: Region) -> f64 {
        match region {
            Region::Ellipse { rx, ry } => PI * rx * ry,
            // 신발끈 공식: 꼭짓점 좌표로 삼각형 넓이
            Region::Triangle { a, b, c } => {
                ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)).abs() / 2.0
            }
        }
    }

    const R: f64 = 120.0;

    #[test]
    fn round_is_a_wide_ellipse_with_the_circle_area() {
        let region = Region::for_shape(Shape::Round, R);
        let Region::Ellipse { rx, ry } = region else {
            panic!("타원이어야 한다: {region:?}");
        };
        assert_close(rx / ry, ROUND_ASPECT);
        assert_close(area(region), PI * R * R);
    }

    #[test]
    fn natural_is_a_wider_and_looser_ellipse() {
        let region = Region::for_shape(Shape::Natural, R);
        let Region::Ellipse { rx, ry } = region else {
            panic!("타원이어야 한다: {region:?}");
        };
        assert_close(rx / ry, NATURAL_ASPECT);
        assert_close(area(region), PI * R * R * NATURAL_LOOSENESS);
    }

    #[test]
    fn one_side_is_an_upright_triangle_centred_on_the_origin() {
        let region = Region::for_shape(Shape::OneSide, R);
        let Region::Triangle { a, b, c } = region else {
            panic!("삼각형이어야 한다: {region:?}");
        };
        assert_close(area(region), PI * R * R);
        // 꼭짓점 a가 맨 위(가장 작은 y), b·c는 같은 높이의 밑변
        assert!(a.1 < b.1 && a.1 < c.1);
        assert_close(b.1, c.1);
        // 폭과 높이가 같다 (시안 220:222)
        assert_close((c.0 - b.0).abs(), b.1 - a.1);
        // 무게중심이 원점
        assert_close((a.0 + b.0 + c.0) / 3.0, 0.0);
        assert_close((a.1 + b.1 + c.1) / 3.0, 0.0);
    }

    #[test]
    fn single_is_a_circle() {
        assert_eq!(
            Region::for_shape(Shape::Single, R),
            Region::Ellipse { rx: R, ry: R }
        );
    }

    #[test]
    fn regions_grow_in_proportion_to_the_radius() {
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single] {
            let small = area(Region::for_shape(shape, R));
            let big = area(Region::for_shape(shape, R * 2.0));
            assert_close(big, small * 4.0);
        }
    }

    // ---- Region::sample ----

    const SHAPES: [Shape; 4] = [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single];

    #[test]
    fn samples_stay_inside_every_shape() {
        let mut rng = Rng::new(1);
        for shape in SHAPES {
            let region = Region::for_shape(shape, R);
            for _ in 0..1_000 {
                let (x, y) = region.sample(&mut rng);
                assert!(region.contains(x, y), "{shape:?}: ({x}, {y})");
            }
        }
    }

    #[test]
    fn same_seed_gives_same_points() {
        let region = Region::for_shape(Shape::Round, R);
        let mut a = Rng::new(9);
        let mut b = Rng::new(9);
        for _ in 0..100 {
            assert_eq!(region.sample(&mut a), region.sample(&mut b));
        }
    }

    #[test]
    fn samples_average_out_at_the_centre() {
        // 고르게 뽑으면 평균이 영역의 무게중심(원점)에 가까워야 한다.
        // 한쪽으로 쏠린 뽑기(예: 삼각형의 밑변 쪽만)를 잡아낸다
        let mut rng = Rng::new(5);
        for shape in SHAPES {
            let region = Region::for_shape(shape, R);
            let n = 20_000;
            let (mut sx, mut sy) = (0.0, 0.0);
            for _ in 0..n {
                let (x, y) = region.sample(&mut rng);
                sx += x;
                sy += y;
            }
            let (mx, my) = (sx / n as f64, sy / n as f64);
            // 반지름의 2% 이내
            assert!(
                mx.abs() < R * 0.02 && my.abs() < R * 0.02,
                "{shape:?}: ({mx}, {my})"
            );
        }
    }

    #[test]
    fn samples_reach_all_four_corners_of_the_region() {
        // 네 방향(왼쪽 위·오른쪽 위·왼쪽 아래·오른쪽 아래)에 모두 점이 떨어져야 한다
        let mut rng = Rng::new(8);
        for shape in SHAPES {
            let region = Region::for_shape(shape, R);
            let mut seen = [false; 4];
            for _ in 0..1_000 {
                let (x, y) = region.sample(&mut rng);
                let quadrant = usize::from(x > 0.0) + 2 * usize::from(y > 0.0);
                seen[quadrant] = true;
            }
            assert_eq!(seen, [true; 4], "{shape:?}");
        }
    }

    // ---- expand_stems ----

    fn stem(flower: &str, role: Role, head_size_mm: f64) -> Stem {
        Stem {
            flower: flower.into(),
            color: "red".into(),
            role,
            head_size_mm,
        }
    }

    #[test]
    fn expands_each_item_into_one_stem_per_count_in_input_order() {
        let stems = expand_stems(
            &input(&[("rose", 2), ("gypsophila", 1), ("eucalyptus", 2)]),
            &catalog(),
        );
        assert_eq!(
            stems,
            vec![
                stem("rose", Role::Main, 70.0),
                stem("rose", Role::Main, 70.0),
                stem("gypsophila", Role::Filler, 8.0),
                stem("eucalyptus", Role::Greenery, 40.0),
                stem("eucalyptus", Role::Greenery, 40.0),
            ]
        );
    }

    #[test]
    fn keeps_every_stem_of_a_large_bouquet() {
        // t1 시안과 같은 구성: 장미 10 + 안개꽃 6 + 잎 5 = 21줄기
        let stems = expand_stems(
            &input(&[("rose", 10), ("gypsophila", 6), ("eucalyptus", 5)]),
            &catalog(),
        );
        assert_eq!(stems.len(), 21);
        let roses = stems.iter().filter(|s| s.flower == "rose").count();
        assert_eq!(roses, 10);
    }

    #[test]
    fn empty_input_gives_no_stems() {
        assert_eq!(expand_stems(&input(&[]), &catalog()), vec![]);
    }

    // ---- place_mains ----

    fn main_stem(color: &str) -> Stem {
        Stem {
            flower: "rose".into(),
            color: color.into(),
            role: Role::Main,
            head_size_mm: 70.0,
        }
    }

    // 장미 n송이가 들어갈 크기의 영역
    fn region_for(shape: Shape, n: u16) -> Region {
        Region::for_shape(shape, bouquet_radius(&input(&[("rose", n)]), &catalog()))
    }

    fn distance(a: &PlacedFlower, b: &PlacedFlower) -> f64 {
        (a.x_mm - b.x_mm).hypot(a.y_mm - b.y_mm)
    }

    #[test]
    fn places_every_stem_exactly_once() {
        let stems: Vec<Stem> = ["red", "red", "white", "white", "white"]
            .iter()
            .map(|c| main_stem(c))
            .collect();
        let placed = place_mains(&stems, &region_for(Shape::Round, 5), 0.88, &mut Rng::new(1));
        assert_eq!(placed.len(), 5);
        let reds = placed.iter().filter(|p| p.color == "red").count();
        assert_eq!(reds, 2);
        assert!(
            placed
                .iter()
                .all(|p| p.flower == "rose" && p.role == Role::Main)
        );
    }

    #[test]
    fn keeps_centres_inside_the_inner_region_with_bounded_size_and_rotation() {
        for shape in SHAPES {
            let region = region_for(shape, 10);
            let stems = vec![main_stem("red"); 10];
            for seed in 0..20 {
                for p in place_mains(&stems, &region, 0.88, &mut Rng::new(seed)) {
                    assert!(
                        region.contains(p.x_mm / 0.88, p.y_mm / 0.88),
                        "{shape:?} 안쪽 영역 밖: {p:?}"
                    );
                    assert!(p.rotation_deg.abs() <= MAX_ROTATION_DEG, "{p:?}");
                    // 지름 = 70mm × 흔들기(±15%) × 원근감(원사이드만 0.82~1.08) × 줄 배율(0.8~1.05)
                    let (lo, hi) = if shape == Shape::OneSide {
                        (PERSPECTIVE_APEX, PERSPECTIVE_BASE)
                    } else {
                        (1.0, 1.0)
                    };
                    let ratio = p.diameter_mm / 70.0;
                    assert!(
                        ratio >= lo * BACK_SIDE_SCALE * (1.0 - SIZE_JITTER) - 1e-9
                            && ratio <= hi * FRONT_SCALE * (1.0 + SIZE_JITTER) + 1e-9,
                        "{shape:?} {ratio}"
                    );
                }
            }
        }
    }

    #[test]
    fn same_seed_gives_same_placement() {
        let region = region_for(Shape::Round, 8);
        let stems = vec![main_stem("red"); 8];
        assert_eq!(
            place_mains(&stems, &region, 0.88, &mut Rng::new(4)),
            place_mains(&stems, &region, 0.88, &mut Rng::new(4))
        );
    }

    #[test]
    fn spreads_flowers_so_none_sits_on_top_of_another() {
        // 자리 비용 덕분에 꽃 중심끼리 반지름 합의 MIN_GAP_RATIO(35%)보다 가까이 붙지 않아야 한다
        // (AI가 가려진 꽃을 빼먹는 문제를 줄이는 첫 단계). 여러 seed에서 확인한다
        let region = region_for(Shape::Round, 10);
        let stems = vec![main_stem("red"); 10];
        for seed in 0..20 {
            let placed = place_mains(&stems, &region, 0.88, &mut Rng::new(seed));
            for (i, a) in placed.iter().enumerate() {
                for b in &placed[i + 1..] {
                    let touch = (a.diameter_mm + b.diameter_mm) / 2.0;
                    assert!(
                        distance(a, b) > touch * MIN_GAP_RATIO,
                        "seed {seed}: {a:?} / {b:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn one_side_draws_flowers_near_the_apex_smaller() {
        // 꼭짓점 쪽(위쪽 절반) 꽃의 평균 지름이 밑변 쪽(아래쪽 절반)보다 작다
        let region = region_for(Shape::OneSide, 12);
        let stems = vec![main_stem("red"); 12];
        let (mut top, mut bottom) = (Vec::new(), Vec::new());
        for seed in 0..20 {
            for p in place_mains(&stems, &region, 0.88, &mut Rng::new(seed)) {
                if p.y_mm < 0.0 {
                    top.push(p.diameter_mm)
                } else {
                    bottom.push(p.diameter_mm)
                }
            }
        }
        let mean = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
        assert!(
            mean(&top) < mean(&bottom),
            "위 {} / 아래 {}",
            mean(&top),
            mean(&bottom)
        );
    }

    // 흔들기(±15%) 안에 드는 배율인가
    fn within_jitter(ratio: f64) -> bool {
        (1.0 - SIZE_JITTER - 1e-9..=1.0 + SIZE_JITTER + 1e-9).contains(&ratio)
    }

    #[test]
    fn back_half_stays_up_and_front_half_stays_down() {
        // 같은 장미만 있으면 놓는 순서의 앞 절반이 뒷줄이다
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            let region = region_for(shape, 10);
            for seed in 0..20 {
                let placed = place_mains(
                    &vec![main_stem("red"); 10],
                    &region,
                    0.88,
                    &mut Rng::new(seed),
                );
                for p in &placed[..5] {
                    assert!(
                        row_allows(Row::Back, &region, p.y_mm),
                        "{shape:?} {seed}: {p:?}"
                    );
                }
                for p in &placed[5..] {
                    assert!(
                        row_allows(Row::Front, &region, p.y_mm),
                        "{shape:?} {seed}: {p:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn back_half_is_drawn_smaller_than_the_front_half() {
        // 둥근 모양(원근감 없음): 뒷줄은 0.9배, 앞줄은 1.05배를 기준으로 ±15% 흔들린다
        let region = region_for(Shape::Round, 10);
        for seed in 0..20 {
            let placed = place_mains(
                &vec![main_stem("red"); 10],
                &region,
                0.88,
                &mut Rng::new(seed),
            );
            for (i, p) in placed.iter().enumerate() {
                let scale = if i < 5 { BACK_SCALE } else { FRONT_SCALE };
                assert!(within_jitter(p.diameter_mm / 70.0 / scale), "{seed}: {p:?}");
            }
        }
    }

    #[test]
    fn side_view_flower_goes_up_and_smaller_among_other_flowers() {
        // b1 구성(카라 1 + 카네이션 3 + 델피니움 1): 카라는 어느 seed에서도 뒷줄 높이에 0.8배로 놓인다
        let stems = vec![
            stem("calla", Role::Main, 60.0),
            stem("carnation", Role::Main, 60.0),
            stem("carnation", Role::Main, 60.0),
            stem("carnation", Role::Main, 60.0),
            stem("delphinium", Role::Main, 40.0),
        ];
        let region = region_for(Shape::Round, 5);
        for seed in 0..20 {
            let placed = place_mains(&stems, &region, 0.88, &mut Rng::new(seed));
            let calla = placed.iter().find(|p| p.flower == "calla").unwrap();
            assert!(
                row_allows(Row::BackSide, &region, calla.y_mm),
                "{seed}: {calla:?}"
            );
            assert!(
                within_jitter(calla.diameter_mm / 60.0 / BACK_SIDE_SCALE),
                "{seed}: {calla:?}"
            );
        }
    }

    #[test]
    fn spike_row_stays_above_the_middle_band() {
        // 꽃대 꽃은 띠보다 위(y ≤ −띠)에만 선다. 가운데에 두면 크게 그려지는 앞줄 꽃에 가려졌다
        let region = region_for(Shape::Round, 5);
        let (_, top, _, bottom) = region.bounding_box();
        let band = (bottom - top) * ROW_BAND;
        assert!(row_allows(Row::BackSpike, &region, -band - 1.0));
        assert!(row_allows(Row::BackSpike, &region, -band));
        assert!(!row_allows(Row::BackSpike, &region, 0.0));
        assert!(!row_allows(Row::BackSpike, &region, band));
    }

    #[test]
    fn spike_flower_goes_above_the_band_among_other_flowers() {
        // b1 구성: 델피니움은 어느 seed에서도 띠보다 위에 놓인다
        let stems = vec![
            stem("calla", Role::Main, 60.0),
            stem("carnation", Role::Main, 60.0),
            stem("carnation", Role::Main, 60.0),
            stem("carnation", Role::Main, 60.0),
            stem("delphinium", Role::Main, 40.0),
        ];
        let region = region_for(Shape::Round, 5);
        for seed in 0..20 {
            let placed = place_mains(&stems, &region, 0.88, &mut Rng::new(seed));
            let spike = placed.iter().find(|p| p.flower == "delphinium").unwrap();
            assert!(
                row_allows(Row::BackSpike, &region, spike.y_mm),
                "{seed}: {spike:?}"
            );
        }
    }

    #[test]
    fn two_flowers_keep_their_size() {
        // 두 송이는 줄을 나누지 않으니 크기 배율도 1이다
        let region = region_for(Shape::Round, 2);
        for seed in 0..20 {
            for p in place_mains(
                &vec![main_stem("red"); 2],
                &region,
                0.88,
                &mut Rng::new(seed),
            ) {
                assert!(within_jitter(p.diameter_mm / 70.0), "{seed}: {p:?}");
            }
        }
    }

    // ---- place_fillers ----

    fn filler_stem() -> Stem {
        Stem {
            flower: "gypsophila".into(),
            color: "white".into(),
            role: Role::Filler,
            head_size_mm: 45.0,
        }
    }

    // 장미 10송이를 놓은 뒤의 상태
    fn ten_roses(seed: u64) -> (Region, Vec<PlacedFlower>) {
        let region = region_for(Shape::Round, 10);
        let mains = place_mains(
            &vec![main_stem("red"); 10],
            &region,
            0.88,
            &mut Rng::new(seed),
        );
        (region, mains)
    }

    // 점에서 가장 가까운 주인공 꽃 가장자리까지의 거리
    fn gap_to_mains((x, y): (f64, f64), mains: &[PlacedFlower]) -> f64 {
        mains
            .iter()
            .map(|m| (m.x_mm - x).hypot(m.y_mm - y) - m.diameter_mm / 2.0)
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn places_every_filler_inside_the_slightly_wider_region() {
        let (region, mains) = ten_roses(1);
        let fillers = place_fillers(&vec![filler_stem(); 6], &region, &mains, &mut Rng::new(2));
        assert_eq!(fillers.len(), 6);
        for f in &fillers {
            assert_eq!((f.flower.as_str(), f.role), ("gypsophila", Role::Filler));
            assert!(
                region.contains(f.x_mm / FILLER_REACH, f.y_mm / FILLER_REACH),
                "{f:?}"
            );
            assert!(f.rotation_deg.abs() <= MAX_ROTATION_DEG);
            let ratio = f.diameter_mm / 45.0;
            assert!(
                (1.0 - SIZE_JITTER..=1.0 + SIZE_JITTER).contains(&ratio),
                "{ratio}"
            );
        }
    }

    #[test]
    fn same_seed_gives_same_fillers() {
        let (region, mains) = ten_roses(3);
        let stems = vec![filler_stem(); 6];
        assert_eq!(
            place_fillers(&stems, &region, &mains, &mut Rng::new(7)),
            place_fillers(&stems, &region, &mains, &mut Rng::new(7))
        );
    }

    #[test]
    fn fillers_land_in_gaps_further_from_roses_than_random_spots() {
        // 필러 자리가 아무 데나 뽑은 자리보다 장미에서 평균적으로 더 멀어야 "빈틈을 채운다"
        let mut filler_gap = 0.0;
        let mut random_gap = 0.0;
        let mut n = 0.0;
        for seed in 0..20 {
            let (region, mains) = ten_roses(seed);
            let mut rng = Rng::new(seed + 100);
            for f in place_fillers(&vec![filler_stem(); 6], &region, &mains, &mut rng) {
                filler_gap += gap_to_mains((f.x_mm, f.y_mm), &mains);
                let (x, y) = region.sample(&mut rng);
                random_gap += gap_to_mains((x * FILLER_REACH, y * FILLER_REACH), &mains);
                n += 1.0;
            }
        }
        assert!(
            filler_gap / n > random_gap / n,
            "필러 {} / 무작위 {}",
            filler_gap / n,
            random_gap / n
        );
    }

    #[test]
    fn later_fillers_avoid_earlier_ones() {
        // 주인공 꽃이 없으면 필러끼리 서로 떨어져야 한다 (한곳에 몰리지 않음)
        let region = region_for(Shape::Round, 10);
        let fillers = place_fillers(&vec![filler_stem(); 8], &region, &[], &mut Rng::new(5));
        for (i, a) in fillers.iter().enumerate() {
            for b in &fillers[i + 1..] {
                assert!(distance(a, b) > 20.0, "{a:?} / {b:?}");
            }
        }
    }

    // ---- place_greenery ----

    fn leaf_stem() -> Stem {
        Stem {
            flower: "eucalyptus".into(),
            color: "sage_green".into(),
            role: Role::Greenery,
            head_size_mm: 90.0,
        }
    }

    #[test]
    fn places_every_leaf_with_its_length() {
        let region = region_for(Shape::Round, 10);
        let leaves = place_greenery(&vec![leaf_stem(); 5], &region, &mut Rng::new(1));
        assert_eq!(leaves.len(), 5);
        for l in &leaves {
            assert_eq!(l.role, Role::Greenery);
            let ratio = l.diameter_mm / 90.0;
            assert!(
                (1.0 - SIZE_JITTER..=1.0 + SIZE_JITTER).contains(&ratio),
                "{ratio}"
            );
        }
    }

    #[test]
    fn anchors_sit_inside_near_the_rim() {
        // 밑동은 경계의 0.75배 지점: 1.3배로 늘려도 안, 1.4배로 늘리면 밖
        for shape in SHAPES {
            let region = region_for(shape, 10);
            for l in place_greenery(&vec![leaf_stem(); 6], &region, &mut Rng::new(2)) {
                let (x, y) = (l.x_mm, l.y_mm);
                assert!(
                    region.contains(x * 1.3, y * 1.3),
                    "{shape:?} 너무 바깥: {l:?}"
                );
                assert!(
                    !region.contains(x * 1.4, y * 1.4),
                    "{shape:?} 너무 안쪽: {l:?}"
                );
            }
        }
    }

    #[test]
    fn leaves_point_away_from_the_centre() {
        // 회전 - 90 = 중심에서 밑동을 향하는 방향 (잎이 바깥으로 뻗는다)
        for shape in SHAPES {
            let region = region_for(shape, 10);
            for l in place_greenery(&vec![leaf_stem(); 6], &region, &mut Rng::new(3)) {
                let outward = l.y_mm.atan2(l.x_mm).to_degrees();
                // rem_euclid: 항상 0 이상인 나머지. 각도 차이를 -180~180으로 맞춘다
                let diff = (l.rotation_deg - 90.0 - outward + 180.0).rem_euclid(360.0) - 180.0;
                assert!(diff.abs() < 1e-6, "{shape:?}: {l:?}");
            }
        }
    }

    #[test]
    fn leaves_spread_from_left_to_right_across_the_top() {
        let region = region_for(Shape::Round, 10);
        let leaves = place_greenery(&vec![leaf_stem(); 5], &region, &mut Rng::new(4));
        // 첫 잎은 왼쪽, 마지막 잎은 오른쪽, 평균은 위쪽(뒤쪽)
        assert!(leaves[0].x_mm < 0.0, "{:?}", leaves[0]);
        assert!(leaves[4].x_mm > 0.0, "{:?}", leaves[4]);
        let mean_y = leaves.iter().map(|l| l.y_mm).sum::<f64>() / 5.0;
        assert!(mean_y < 0.0, "{mean_y}");
    }

    #[test]
    fn a_single_leaf_goes_to_the_top() {
        let region = region_for(Shape::Round, 10);
        let leaf = &place_greenery(&[leaf_stem()], &region, &mut Rng::new(5))[0];
        // 위쪽 가운데(-90도) ± 흔들기 8도
        let angle = leaf.y_mm.atan2(leaf.x_mm).to_degrees();
        assert!(
            (angle + 90.0).abs() <= GREENERY_JITTER_DEG + 1e-9,
            "{angle}"
        );
    }

    #[test]
    fn same_seed_gives_same_leaves() {
        let region = region_for(Shape::OneSide, 10);
        let stems = vec![leaf_stem(); 5];
        assert_eq!(
            place_greenery(&stems, &region, &mut Rng::new(6)),
            place_greenery(&stems, &region, &mut Rng::new(6))
        );
    }

    // ---- place_candidate ----

    // t1 시안과 같은 구성: 장미 3색 10송이 + 안개꽃 6 + 유칼립투스 5
    fn t1(shape: Shape) -> BouquetInput {
        let item = |flower: &str, color: &str, stems| ItemInput {
            flower: flower.into(),
            color: color.into(),
            stems,
        };
        BouquetInput {
            shape,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items: vec![
                item("rose", "light_pink", 4),
                item("rose", "hot_pink", 3),
                item("rose", "cream", 3),
                item("gypsophila", "white", 6),
                item("eucalyptus", "sage_green", 5),
            ],
        }
    }

    // Phase 24 시험 꽃다발 b1: 카라 1 + 카네이션 3 + 델피니움 1
    fn b1() -> BouquetInput {
        let item = |flower: &str, color: &str, stems| ItemInput {
            flower: flower.into(),
            color: color.into(),
            stems,
        };
        BouquetInput {
            shape: Shape::Round,
            size: Some(Size::S),
            wrapping: "kraft".into(),
            items: vec![
                item("calla", "yellow", 1),
                item("carnation", "white", 3),
                item("delphinium", "light_blue", 1),
            ],
        }
    }

    fn count(scene: &Scene, flower: &str, color: &str) -> usize {
        scene
            .flowers
            .iter()
            .filter(|f| f.flower == flower && f.color == color)
            .count()
    }

    #[test]
    fn keeps_every_stem_of_every_flower_and_color() {
        // AI 단계의 핵심 규칙: 장면의 꽃 수 = 입력 송이 수 (꽃·색별로)
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            let scene = place_candidate(&t1(shape), &catalog(), &mut Rng::new(1));
            assert_eq!(scene.flowers.len(), 21, "{shape:?}");
            assert_eq!(count(&scene, "rose", "light_pink"), 4);
            assert_eq!(count(&scene, "rose", "hot_pink"), 3);
            assert_eq!(count(&scene, "rose", "cream"), 3);
            assert_eq!(count(&scene, "gypsophila", "white"), 6);
            assert_eq!(count(&scene, "eucalyptus", "sage_green"), 5);
        }
    }

    #[test]
    fn copies_shape_wrapping_and_builds_the_matching_region() {
        let input = t1(Shape::OneSide);
        let scene = place_candidate(&input, &catalog(), &mut Rng::new(2));
        assert_eq!(scene.shape, Shape::OneSide);
        assert_eq!(scene.wrapping, "kraft");
        assert_eq!(
            scene.region,
            Region::for_shape(Shape::OneSide, bouquet_radius(&input, &catalog()))
        );
    }

    #[test]
    fn orders_flowers_leaves_then_fillers_then_mains_from_top_to_bottom() {
        for seed in 0..10 {
            let scene = place_candidate(&t1(Shape::Round), &catalog(), &mut Rng::new(seed));
            let roles: Vec<Role> = scene.flowers.iter().map(|f| f.role).collect();
            // 역할 순서가 잎(5) → 필러(6) → 주인공(10)
            let mut expected = vec![Role::Greenery; 5];
            expected.extend(vec![Role::Filler; 6]);
            expected.extend(vec![Role::Main; 10]);
            assert_eq!(roles, expected);
            // 주인공 꽃은 위쪽(y가 작은 쪽)부터
            let ys: Vec<f64> = scene.flowers[11..].iter().map(|f| f.y_mm).collect();
            // windows(2): 이웃한 두 개씩 묶어 본다
            assert!(ys.windows(2).all(|w| w[0] <= w[1]), "seed {seed}: {ys:?}");
        }
    }

    #[test]
    fn natural_is_looser_than_round_but_not_full_of_gaps() {
        // 사진화에서 AI가 성긴 밑그림의 빈자리를 꽃으로 채워 송이 수가 늘었다.
        // 내추럴은 라운드보다 성기되, 라운드가 채우는 정도의 80% 이상은 채운다
        let mean_coverage = |shape| {
            (0..20)
                .map(|seed| score(&layout(&t1(shape), &catalog(), seed)).coverage)
                .sum::<f64>()
                / 20.0
        };
        let (round, natural) = (mean_coverage(Shape::Round), mean_coverage(Shape::Natural));
        assert!(natural < round, "{natural} vs {round}");
        assert!(natural >= round * 0.8, "{natural} vs {round}");
    }

    #[test]
    fn spike_flowers_are_drawn_behind_the_other_mains() {
        // 꽃대(스토크 등)는 위아래로 길게 그려져서, 앞에 그리면 위쪽 꽃을 가린다
        for seed in 0..10 {
            let scene = place_candidate(
                &input(&[("rose", 4), ("stock", 3)]),
                &catalog(),
                &mut Rng::new(seed),
            );
            let mains: Vec<&PlacedFlower> = scene
                .flowers
                .iter()
                .filter(|f| f.role == Role::Main)
                .collect();
            let names: Vec<&str> = mains.iter().map(|f| f.flower.as_str()).collect();
            assert_eq!(
                names,
                ["stock", "stock", "stock", "rose", "rose", "rose", "rose"],
                "seed {seed}"
            );
            // 꽃대끼리, 나머지끼리는 위쪽부터
            for group in [&mains[..3], &mains[3..]] {
                assert!(
                    group.windows(2).all(|w| w[0].y_mm <= w[1].y_mm),
                    "seed {seed}"
                );
            }
        }
    }

    #[test]
    fn single_rose_with_leaves_works() {
        let input = BouquetInput {
            shape: Shape::Single,
            size: None,
            ..input(&[("rose", 1), ("eucalyptus", 3)])
        };
        let scene = place_candidate(&input, &catalog(), &mut Rng::new(3));
        assert_eq!(scene.flowers.len(), 4);
        assert_eq!(scene.flowers[3].role, Role::Main);
    }

    #[test]
    fn same_seed_same_scene_and_different_seed_different_scene() {
        let input = t1(Shape::Natural);
        let a = place_candidate(&input, &catalog(), &mut Rng::new(7));
        let b = place_candidate(&input, &catalog(), &mut Rng::new(7));
        let c = place_candidate(&input, &catalog(), &mut Rng::new(8));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    // ---- score ----

    // 반지름 100mm 원 영역에 꽃들을 직접 놓은 장면
    fn scene_with(shape: Shape, flowers: Vec<PlacedFlower>) -> Scene {
        Scene {
            shape,
            region: Region::Ellipse {
                rx: 100.0,
                ry: 100.0,
            },
            wrapping: "kraft".into(),
            flowers,
        }
    }

    fn at(role: Role, color: &str, x: f64, y: f64, diameter: f64) -> PlacedFlower {
        PlacedFlower {
            flower: "rose".into(),
            color: color.into(),
            role,
            x_mm: x,
            y_mm: y,
            diameter_mm: diameter,
            rotation_deg: 0.0,
        }
    }

    fn main_at(color: &str, x: f64, y: f64) -> PlacedFlower {
        at(Role::Main, color, x, y, 40.0)
    }

    #[test]
    fn coverage_is_full_when_one_big_flower_covers_the_region() {
        let full = scene_with(Shape::Round, vec![at(Role::Main, "red", 0.0, 0.0, 200.0)]);
        assert!(score(&full).coverage > 0.99, "{:?}", score(&full));
        let tiny = scene_with(Shape::Round, vec![at(Role::Main, "red", 0.0, 0.0, 2.0)]);
        assert!(score(&tiny).coverage < 0.05, "{:?}", score(&tiny));
    }

    #[test]
    fn overlap_is_perfect_when_flowers_are_apart_and_zero_when_stacked() {
        let apart = scene_with(
            Shape::Round,
            vec![main_at("red", -50.0, 0.0), main_at("white", 50.0, 0.0)],
        );
        assert_close(score(&apart).overlap, 1.0);
        let stacked = scene_with(
            Shape::Round,
            vec![main_at("red", 0.0, 0.0), main_at("white", 0.0, 0.0)],
        );
        assert_close(score(&stacked).overlap, 0.0);
    }

    #[test]
    fn spread_drops_when_same_colors_sit_side_by_side() {
        // 지름 40(반지름 20). 같은 색이 반지름의 3배(60) 이상 떨어지면 1점
        let far = scene_with(
            Shape::Round,
            vec![main_at("red", -40.0, 0.0), main_at("red", 40.0, 0.0)],
        );
        assert_close(score(&far).spread, 1.0);
        // 30 떨어지면 30 / 60 = 0.5
        let near = scene_with(
            Shape::Round,
            vec![main_at("red", -15.0, 0.0), main_at("red", 15.0, 0.0)],
        );
        assert_close(score(&near).spread, 0.5);
        // 다른 색끼리는 가까워도 상관없다
        let mixed = scene_with(
            Shape::Round,
            vec![main_at("red", -15.0, 0.0), main_at("white", 15.0, 0.0)],
        );
        assert_close(score(&mixed).spread, 1.0);
    }

    #[test]
    fn balance_falls_as_mains_lean_to_one_side_except_for_natural() {
        let centred = vec![main_at("red", -30.0, 0.0), main_at("red", 30.0, 0.0)];
        assert_close(
            score(&scene_with(Shape::Round, centred.clone())).balance,
            1.0,
        );
        // 가로 반지름 100 × 0.27 = 27mm 이상 치우치면 0점
        let right: Vec<PlacedFlower> = centred
            .iter()
            .map(|f| PlacedFlower {
                x_mm: f.x_mm + 30.0,
                ..f.clone()
            })
            .collect();
        assert_close(score(&scene_with(Shape::Round, right.clone())).balance, 0.0);
        assert_close(score(&scene_with(Shape::Natural, right)).balance, 1.0);
    }

    #[test]
    fn visibility_measures_how_much_of_the_back_flower_shows() {
        // 목록 뒤쪽 꽃이 앞에 그려진다. 같은 자리면 뒤 꽃은 완전히 가려진다
        let hidden = scene_with(
            Shape::Round,
            vec![main_at("red", 0.0, 0.0), main_at("white", 0.0, 0.0)],
        );
        assert!(score(&hidden).min_visibility < 0.05, "{:?}", score(&hidden));
        let apart = scene_with(
            Shape::Round,
            vec![main_at("red", -50.0, 0.0), main_at("white", 50.0, 0.0)],
        );
        assert_close(score(&apart).min_visibility, 1.0);
        // 반지름 20인 두 꽃이 20 떨어지면 뒤 꽃의 약 61%가 보인다 (원 두 개가 겹친 넓이 공식)
        let half = scene_with(
            Shape::Round,
            vec![main_at("red", 0.0, 0.0), main_at("white", 20.0, 0.0)],
        );
        let v = score(&half).min_visibility;
        assert!((v - 0.609).abs() < 0.03, "{v}");
    }

    #[test]
    fn fillers_and_leaves_do_not_hide_main_flowers() {
        // 필러·잎은 주인공 꽃보다 먼저(뒤에) 그려지므로 가리지 않는다
        let scene = scene_with(
            Shape::Round,
            vec![
                main_at("red", 0.0, 0.0),
                at(Role::Filler, "white", 0.0, 0.0, 40.0),
            ],
        );
        assert_close(score(&scene).min_visibility, 1.0);
    }

    #[test]
    fn total_is_the_weighted_sum_and_hidden_flowers_are_penalised() {
        let apart = scene_with(
            Shape::Round,
            vec![main_at("red", -50.0, 0.0), main_at("white", 50.0, 0.0)],
        );
        let s = score(&apart);
        let weighted = WEIGHT_COVERAGE * s.coverage
            + WEIGHT_OVERLAP * s.overlap
            + WEIGHT_SPREAD * s.spread
            + WEIGHT_BALANCE * s.balance;
        assert_close(s.total, weighted);

        let hidden = scene_with(
            Shape::Round,
            vec![main_at("red", 0.0, 0.0), main_at("white", 0.0, 0.0)],
        );
        let h = score(&hidden);
        assert!(h.total < 0.0, "가려진 후보는 음수: {h:?}");
    }

    // ---- layout ----

    #[test]
    fn same_seed_same_scene_and_different_seed_different_scene_after_choosing() {
        let input = t1(Shape::Round);
        assert_eq!(layout(&input, &catalog(), 1), layout(&input, &catalog(), 1));
        assert_ne!(layout(&input, &catalog(), 1), layout(&input, &catalog(), 2));
    }

    #[test]
    fn chosen_scene_hides_no_main_flower() {
        // 후보 30개 중에서 고르므로 t1 구성에서는 가려진 주인공 꽃이 없는 장면이 나와야 한다
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            for seed in 0..5 {
                let s = score(&layout(&t1(shape), &catalog(), seed));
                assert!(
                    s.min_visibility >= MIN_VISIBILITY,
                    "{shape:?} seed {seed}: {s:?}"
                );
            }
        }
    }

    #[test]
    fn chosen_b1_scene_hides_no_main_flower() {
        // 꽃대 꽃(델피니움)은 다른 줄 꽃과의 겹침도 전부 세므로, 고른 장면에서 가려지지 않는다
        for seed in 0..10 {
            let s = score(&layout(&b1(), &catalog(), seed));
            assert!(s.min_visibility >= MIN_VISIBILITY, "seed {seed}: {s:?}");
        }
    }

    #[test]
    fn choosing_beats_a_single_candidate_on_average() {
        // 1위를 고른 장면의 평균 점수가 후보 하나를 그냥 쓴 것보다 높다
        let input = t1(Shape::Round);
        let (mut chosen, mut single) = (0.0, 0.0);
        for seed in 0..10 {
            chosen += score(&layout(&input, &catalog(), seed)).total;
            single += score(&place_candidate(&input, &catalog(), &mut Rng::new(seed))).total;
        }
        assert!(chosen > single, "고른 것 {chosen} / 하나 {single}");
    }

    // 줄 나누기 테스트용: 이름만 다른 주인공 꽃
    fn mains(names: &[&str]) -> Vec<Stem> {
        names.iter().map(|n| stem(n, Role::Main, 60.0)).collect()
    }

    // iter().collect(): Vec<Stem>을 빌린 참조 목록 Vec<&Stem>으로 바꾼다
    fn rows_of(stems: &[Stem]) -> Vec<Row> {
        assign_rows(&stems.iter().collect::<Vec<_>>())
    }

    #[test]
    fn fewer_than_three_mains_are_not_split_into_rows() {
        assert_eq!(
            rows_of(&mains(&["rose", "rose"])),
            vec![Row::Free, Row::Free]
        );
        assert_eq!(rows_of(&mains(&["rose"])), vec![Row::Free]);
    }

    #[test]
    fn sends_the_first_half_to_the_back_row() {
        // 5송이 → 절반(내림) 2송이가 뒷줄
        use Row::*;
        assert_eq!(
            rows_of(&mains(&["rose"; 5])),
            vec![Back, Back, Front, Front, Front]
        );
    }

    #[test]
    fn side_view_and_spike_flowers_go_back_first_when_mixed() {
        // b1(카라 1, 카네이션 3, 델피니움 1): 카라와 델피니움이 뒷줄 두 자리를 먼저 차지한다
        use Row::*;
        let stems = mains(&["carnation", "carnation", "calla", "carnation", "delphinium"]);
        assert_eq!(
            rows_of(&stems),
            vec![Front, Front, BackSide, Front, BackSpike]
        );
    }

    #[test]
    fn early_flowers_fill_the_back_even_past_half() {
        // 카라 3송이 + 장미 1송이: 카라는 모두 뒷줄, 장미는 앞줄
        use Row::*;
        let stems = mains(&["calla", "calla", "calla", "rose"]);
        assert_eq!(rows_of(&stems), vec![BackSide, BackSide, BackSide, Front]);
    }

    #[test]
    fn a_bouquet_of_only_side_view_flowers_splits_normally() {
        // 튤립만 7송이(b5): 먼저 보낼 꽃을 가리지 않고 3송이만 뒷줄, 작게 그리지도 않는다
        use Row::*;
        assert_eq!(
            rows_of(&mains(&["tulip"; 7])),
            vec![Back, Back, Back, Front, Front, Front, Front]
        );
    }

    #[test]
    fn back_rows_are_drawn_smaller_and_the_front_row_larger() {
        assert_eq!(row_scale(Row::Free), 1.0);
        assert_eq!(row_scale(Row::Back), BACK_SCALE);
        assert_eq!(row_scale(Row::BackSide), BACK_SIDE_SCALE);
        assert_eq!(row_scale(Row::BackSpike), BACK_SCALE);
        assert_eq!(row_scale(Row::Front), FRONT_SCALE);
        // const 블록: 상수끼리의 비교라 컴파일할 때 검사한다
        const { assert!(BACK_SIDE_SCALE < BACK_SCALE && BACK_SCALE < 1.0 && 1.0 < FRONT_SCALE) };
    }

    #[test]
    fn back_row_stays_up_and_front_row_stays_down_except_in_the_middle_band() {
        let region = region_for(Shape::Round, 10);
        // let-else: 타원이면 ry를 꺼내고, 아니면 여기 올 수 없다
        let Region::Ellipse { ry, .. } = region else {
            unreachable!()
        };
        let band = 2.0 * ry * ROW_BAND; // 영역 높이 × 15%
        for row in [Row::Back, Row::BackSide] {
            assert!(row_allows(row, &region, -ry)); // 맨 위
            assert!(row_allows(row, &region, band)); // 띠 아래 끝까지는 된다
            assert!(!row_allows(row, &region, band + 1.0));
            assert!(!row_allows(row, &region, ry)); // 맨 아래
        }
        assert!(row_allows(Row::Front, &region, ry));
        assert!(row_allows(Row::Front, &region, -band));
        assert!(!row_allows(Row::Front, &region, -band - 1.0));
        for y in [-ry, 0.0, ry] {
            assert!(row_allows(Row::Free, &region, y)); // 줄 없음은 어디든
        }
    }

    #[test]
    fn overlapping_the_other_row_costs_half_unless_it_is_a_spike() {
        let placed = |flower: &str| PlacedFlower {
            flower: flower.into(),
            color: "red".into(),
            role: Role::Main,
            x_mm: 0.0,
            y_mm: 0.0,
            diameter_mm: 60.0,
            rotation_deg: 0.0,
        };
        let carnation = stem("carnation", Role::Main, 60.0);
        let pos = (10.0, 0.0); // 이미 놓인 꽃과 많이 겹치는 자리
        let cost = |row, q: &PlacedFlower| {
            row_cost(
                &carnation,
                row,
                30.0,
                pos,
                std::slice::from_ref(q),
                &[Row::Back],
            )
        };

        let rose = placed("rose");
        let same = cost(Row::Back, &rose);
        assert!(same > 0.0);
        assert_eq!(cost(Row::BackSide, &rose), same); // 뒷줄끼리는 같은 줄
        assert_eq!(cost(Row::Front, &rose), same * CROSS_ROW_WEIGHT); // 다른 줄은 절반
        assert_eq!(cost(Row::Free, &rose), same);

        // 꽃대 꽃은 앞줄이 가리지 못하게 전부 센다
        let delphinium = placed("delphinium");
        assert_eq!(cost(Row::Front, &delphinium), cost(Row::Back, &delphinium));
    }
}

// ---- 속성 기반 테스트 ----
// proptest가 무작위 입력을 만들어 넣고, 실패하면 그 입력을 가장 단순한 형태로 줄여서 보여 준다
#[cfg(test)]
mod properties {
    use super::*;
    use crate::catalog::{ColorSpec, FlowerSpec};
    use crate::input::{ItemInput, Size};
    use proptest::prelude::*;

    fn catalog() -> Catalog {
        let flower = |slug: &str, role, head_size_mm, colors: &[&str]| FlowerSpec {
            slug: slug.into(),
            role,
            head_size_mm,
            available_months: (1..=12).collect(),
            colors: colors
                .iter()
                .map(|c| ColorSpec {
                    slug: c.to_string(),
                    caution_in: vec![],
                })
                .collect(),
            caution_in: vec![],
        };
        Catalog {
            flowers: vec![
                flower("rose", Role::Main, 70, &["red", "white"]),
                flower("sunflower", Role::Main, 150, &["yellow"]),
                flower("gypsophila", Role::Filler, 45, &["white"]),
                flower("eucalyptus", Role::Greenery, 90, &["sage_green"]),
            ],
            wrappings: vec!["kraft".into()],
            sizes: vec![],
            prices: vec![],
        }
    }

    // (꽃, 색) 후보 중에서 겹치지 않게 1~4종을 고르고 각각 1~8송이
    fn items() -> impl Strategy<Value = Vec<ItemInput>> {
        let kinds = vec![
            ("rose", "red"),
            ("rose", "white"),
            ("sunflower", "yellow"),
            ("gypsophila", "white"),
            ("eucalyptus", "sage_green"),
        ];
        proptest::sample::subsequence(kinds, 1..=4)
            // 잎만 있는 입력은 송이 수 0이라 validate가 막는다. layout은 validate를 통과한 입력만 받는다
            .prop_filter("꽃이 하나도 없는 입력", |chosen| {
                chosen.iter().any(|&(flower, _)| flower != "eucalyptus")
            })
            .prop_flat_map(|chosen| {
                proptest::collection::vec(1u16..=8, chosen.len()).prop_map(move |stems| {
                    chosen
                        .iter()
                        .zip(stems)
                        .map(|(&(flower, color), stems)| ItemInput {
                            flower: flower.into(),
                            color: color.into(),
                            stems,
                        })
                        .collect()
                })
            })
    }

    fn input() -> impl Strategy<Value = BouquetInput> {
        let shape = prop_oneof![
            Just(Shape::Round),
            Just(Shape::OneSide),
            Just(Shape::Natural)
        ];
        (shape, items()).prop_map(|(shape, items)| BouquetInput {
            shape,
            size: Some(Size::M),
            wrapping: "kraft".into(),
            items,
        })
    }

    proptest! {
        // 레이아웃 한 번이 후보 30개를 만들어서 무겁다. 64가지 입력으로 줄인다
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn every_stem_appears_exactly_once(input in input(), seed in any::<u64>()) {
            let scene = layout(&input, &catalog(), seed);
            let expected: usize = input.items.iter().map(|i| usize::from(i.stems)).sum();
            prop_assert_eq!(scene.flowers.len(), expected);
            for item in &input.items {
                let n = scene.flowers.iter().filter(|f| f.flower == item.flower && f.color == item.color).count();
                prop_assert_eq!(n, usize::from(item.stems), "{}/{}", item.flower, item.color);
            }
        }

        #[test]
        fn flowers_stay_where_they_belong(input in input(), seed in any::<u64>()) {
            let scene = layout(&input, &catalog(), seed);
            for f in &scene.flowers {
                let reach = if f.role == Role::Filler { FILLER_REACH } else { 1.0 };
                prop_assert!(scene.region.contains(f.x_mm / reach, f.y_mm / reach), "{:?}", f);
                prop_assert!(f.diameter_mm > 0.0);
            }
        }

        #[test]
        fn same_input_and_seed_always_give_the_same_scene(input in input(), seed in any::<u64>()) {
            prop_assert_eq!(layout(&input, &catalog(), seed), layout(&input, &catalog(), seed));
        }
    }
}

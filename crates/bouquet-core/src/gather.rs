//! 꽃을 실제 꽃다발처럼 가운데로 모으는 배치.
//! 대강 흩어 놓은 꽃을 "겹치면 서로 밀고, 떨어지면 가운데로 당기기"를 되풀이해 자리를 잡는다.
//! 꽃은 가운데에서 살짝 닿고 빈 공간은 꽃 무리 둘레(종이 안쪽)에 남는다.

use crate::catalog::Role;
use crate::layout::{PlacedFlower, Stem};
use crate::rng::Rng;

/// 꽃 크기를 흔드는 폭 (±15%). 크기가 똑같으면 꽃이 바둑판처럼 놓여 찍어 낸 듯 보인다
pub const SIZE_JITTER: f64 = 0.15;
/// 이웃한 두 꽃의 중심 거리 = 반지름 합 × 이 값. 1보다 작아서 꽃잎이 살짝 겹친다
pub const TOUCH: f64 = 0.80;
/// 잔꽃은 가지 사이가 비어서 꽃송이보다 촘촘히 모인다 (반지름 × 이 값만큼만 자리를 차지한다)
const AIRY: f64 = 0.62;
/// 꽃대끼리는 세로 거리를 이만큼만 쳐준다. 위아래로 길어서 옆으로 비켜서야 둘 다 보인다
const SPIKE_SQUASH: f64 = 0.3;
/// 한 번에 가운데로 당기는 정도
const PULL: f64 = 0.03;
/// 밀고 당기기를 되풀이하는 횟수. 이쯤이면 꽃이 더 움직이지 않는다
const STEPS: usize = 260;
/// 위쪽 꽃을 솟게 한 뒤 겹친 곳만 밀어내는 횟수
const SETTLE_STEPS: usize = 30;
/// 줄기가 길어 위로 서는 꽃이 꽃 무리 가운데보다 올라가는 높이 (꽃 무리 크기의 비율)
const TALL_LIFT: f64 = 0.8;
/// 꽃대 꽃은 맨 뒤에 그려서 더 올려야 앞의 꽃에 가리지 않는다
const SPIKE_LIFT: f64 = 1.3;

/// 실제로 아주 큰 꽃은 조금 작게 보인다. 실제 크기로 두면 한 송이가 다른 꽃을 덮는다
const SHOWN_SCALE: &[(&str, f64)] = &[
    ("hydrangea", 0.7),
    ("lily", 0.65),
    ("sunflower", 0.65),
    ("peony", 0.8),
    ("gerbera", 0.8),
];

/// 줄기가 길어서 다른 꽃과 섞이면 위로 서는 꽃. 앞에 크게 놓이면 그 꽃만 보였다(Phase 34)
pub const TALL_FLOWERS: &[&str] = &["calla", "tulip", "stock", "delphinium"];

/// 꽃대가 길쭉한 꽃. 지름은 꽃대 폭이고 위아래로 길게 그려진다
pub const SPIKE_FLOWERS: &[&str] = &["stock", "delphinium"];

/// 꽃다발 안에서 보이는 지름(mm)
pub fn shown_size(flower: &str, head_size_mm: f64) -> f64 {
    // find는 Option을 돌려줘서 map_or로 "표에 없으면 1배"를 정한다
    head_size_mm
        * SHOWN_SCALE
            .iter()
            .find(|(slug, _)| *slug == flower)
            .map_or(1.0, |(_, scale)| *scale)
}

/// 주인공 꽃을 가운데로 모은다. `aspect`는 꽃 무리의 가로 ÷ 세로다.
/// 꽃 무리의 가운데가 원점(0, 0)이고, 목록 순서는 그리는 순서(뒤 → 앞)다. 기울기는 0으로 둔다
pub fn gather(stems: &[Stem], aspect: f64, rng: &mut Rng) -> Vec<PlacedFlower> {
    if stems.is_empty() {
        return vec![];
    }
    // 같은 꽃이 입력 순서대로 몰리지 않게 섞는다
    let mut order: Vec<&Stem> = stems.iter().collect();
    shuffle(&mut order, rng);
    let radii: Vec<f64> = order
        .iter()
        .map(|s| {
            shown_size(&s.flower, s.head_size_mm) / 2.0
                * rng.range(1.0 - SIZE_JITTER, 1.0 + SIZE_JITTER)
        })
        .collect();
    // 밀고 당길 때 차지하는 자리: (반지름, 꽃대 꽃인가)
    let room: Vec<(f64, bool)> = order
        .iter()
        .zip(&radii)
        .map(|(s, r)| {
            let airy = if s.role == Role::Filler { AIRY } else { 1.0 };
            (r * airy, SPIKE_FLOWERS.contains(&s.flower.as_str()))
        })
        .collect();
    // 꽃 넓이를 모두 더한 원의 반지름. 꽃 무리가 대략 이만하다
    let spread = radii.iter().map(|r| r * r).sum::<f64>().sqrt();

    // 섞인 꽃다발에서 줄기가 긴 꽃이 자리 잡을 높이. 긴 꽃만 있으면 올릴 까닭이 없다
    let mixed = order
        .iter()
        .any(|s| !TALL_FLOWERS.contains(&s.flower.as_str()));
    let homes: Vec<f64> = order
        .iter()
        .map(|s| {
            let flower = s.flower.as_str();
            let lift = if !mixed || !TALL_FLOWERS.contains(&flower) {
                0.0
            } else if SPIKE_FLOWERS.contains(&flower) {
                SPIKE_LIFT
            } else {
                TALL_LIFT
            };
            -spread * lift
        })
        .collect();

    // 해바라기 씨처럼 돌아가며 놓는다(황금각). 어느 쪽으로도 몰리지 않는 시작 자리다
    let n = order.len() as f64;
    let mut at: Vec<(f64, f64)> = homes
        .iter()
        .enumerate()
        .map(|(i, home)| {
            let angle = i as f64 * GOLDEN_ANGLE + rng.range(-0.5, 0.5);
            let from_middle = spread * ((i as f64 + 0.5) / n).sqrt();
            (
                from_middle * angle.cos() * aspect,
                from_middle * angle.sin() / aspect + home,
            )
        })
        .collect();

    for _ in 0..STEPS {
        push_apart(&mut at, &room);
        for ((x, y), home) in at.iter_mut().zip(&homes) {
            // *x: 빌린 값(&mut f64)이 가리키는 숫자 자체를 바꾼다.
            // 가로는 약하게, 세로는 세게 당기면(aspect > 1) 옆으로 넓은 무리가 된다
            *x -= *x * PULL / aspect;
            *y -= (*y - home) * PULL * aspect;
        }
    }
    lift(&mut at, &radii, rng);
    for _ in 0..SETTLE_STEPS {
        push_apart(&mut at, &room);
    }
    centre(&mut at, &radii);

    let mut placed: Vec<PlacedFlower> = order
        .iter()
        .zip(at.iter().zip(&radii))
        .map(|(stem, (&(x_mm, y_mm), r))| PlacedFlower {
            flower: stem.flower.clone(),
            color: stem.color.clone(),
            role: stem.role,
            x_mm,
            y_mm,
            diameter_mm: r * 2.0,
            rotation_deg: 0.0,
        })
        .collect();
    back_to_front(&mut placed);
    placed
}

// 그리는 순서(뒤 → 앞)로 늘어놓는다. 위쪽 꽃이 뒤, 아래쪽 꽃이 앞이다.
// 큰 꽃은 지름만큼 더 뒤로 보내 옆의 작은 꽃을 덮지 않게 한다.
// 꽃대 꽃은 위아래로 길게 그려져서 앞에 오면 위쪽 꽃을 가린다. 늘 맨 뒤에 둔다
fn back_to_front(flowers: &mut [PlacedFlower]) {
    let depth = |f: &PlacedFlower| {
        if SPIKE_FLOWERS.contains(&f.flower.as_str()) {
            f.y_mm - 1_000.0
        } else {
            f.y_mm - f.diameter_mm
        }
    };
    // total_cmp: 실수에 순서를 정해 준다(f64는 NaN 때문에 그냥은 정렬할 수 없다)
    flowers.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
}

/// 황금각(라디안, 약 137.5도)
const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;

// 너무 겹친 두 꽃을 반씩 밀어낸다. `room`은 꽃마다 (차지하는 반지름, 꽃대 꽃인가)다
fn push_apart(at: &mut [(f64, f64)], room: &[(f64, bool)]) {
    for i in 1..at.len() {
        for j in 0..i {
            let ((ri, spike_i), (rj, spike_j)) = (room[i], room[j]);
            let squash = if spike_i && spike_j {
                SPIKE_SQUASH
            } else {
                1.0
            };
            let (dx, dy) = (at[i].0 - at[j].0, (at[i].1 - at[j].1) * squash);
            let distance = dx.hypot(dy);
            let wanted = (ri + rj) * TOUCH;
            if distance >= wanted {
                continue;
            }
            // 두 꽃이 똑같은 자리면 방향이 없으니 옆으로 민다
            let (ux, uy) = if distance > 0.0 {
                (dx / distance, dy / distance)
            } else {
                (1.0, 0.0)
            };
            let half = (wanted - distance) / 2.0;
            at[i].0 += ux * half;
            at[i].1 += uy * half;
            at[j].0 -= ux * half;
            at[j].1 -= uy * half;
        }
    }
}

/// 꽃 무리의 (가로 절반, 세로 절반). 꽃 무리 가운데가 원점이라고 본다
// impl IntoIterator<Item = &PlacedFlower>: 꽃을 하나씩 빌려주는 것이면 무엇이든 받는다(배열, Vec<&꽃> 등)
pub fn half_extent<'a>(flowers: impl IntoIterator<Item = &'a PlacedFlower>) -> (f64, f64) {
    // fold: 처음 값에서 시작해 꽃마다 더 먼 쪽을 남긴다
    flowers.into_iter().fold((0.0, 0.0), |(w, h), f| {
        let r = f.diameter_mm / 2.0;
        (f64::max(w, f.x_mm.abs() + r), f64::max(h, f.y_mm.abs() + r))
    })
}

/// 잔꽃 한 줄기 자리를 정할 때 뽑아 보는 후보 수
const FILLER_TRIES: usize = 60;
/// 잔꽃은 꽃 무리 둘레를 조금 넘어서까지 놓는다. 윤곽이 부드러워진다
const FILLER_REACH: f64 = 1.1;
/// 잔꽃이 내려갈 수 있는 곳(꽃 무리 절반 높이의 비율). 더 아래는 앞 포장지에 가린다
const FILLER_LOWEST: f64 = 0.35;

/// 잔꽃(안개꽃 등)을 주인공 꽃 뒤와 둘레에 놓는다. 후보 자리 중 "주인공 꽃에 덜 가려지고
/// 다른 잔꽃과 떨어진" 곳을 고른다. 그릴 때는 주인공 꽃보다 먼저 그린다
pub fn scatter_fillers(stems: &[Stem], mains: &[PlacedFlower], rng: &mut Rng) -> Vec<PlacedFlower> {
    let (half_width, half_height) = half_extent(mains);
    let mut fillers: Vec<PlacedFlower> = Vec::with_capacity(stems.len());
    for stem in stems {
        let radius = stem.head_size_mm / 2.0 * rng.range(1.0 - SIZE_JITTER, 1.0 + SIZE_JITTER);
        let mut best = (0.0, 0.0);
        let mut best_room = f64::NEG_INFINITY;
        for _ in 0..FILLER_TRIES {
            // 타원 안의 점을 고르게 뽑는다. 사각형에서 뽑아 타원 밖이거나 너무 아래면 다시 뽑는다.
            // loop는 break에 준 값을 돌려주는 식이다
            let (x, y) = loop {
                let (u, v) = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
                if u.hypot(v) <= 1.0 && v * FILLER_REACH <= FILLER_LOWEST {
                    break (
                        u * half_width * FILLER_REACH,
                        v * half_height * FILLER_REACH,
                    );
                }
            };
            let nearest = |flowers: &[PlacedFlower], edge: f64| {
                flowers
                    .iter()
                    .map(|q| (q.x_mm - x).hypot(q.y_mm - y) - q.diameter_mm / 2.0 * edge)
                    .fold(f64::INFINITY, f64::min)
            };
            // 주인공 꽃 가장자리에서 반지름의 0.6배쯤 벗어난 자리가 가장 좋다. 안쪽이면 가려지고
            // 멀면 외따로 선다. 다른 잔꽃과는 멀수록 좋다
            let off = nearest(mains, 1.0) - radius * 0.6;
            let room = nearest(&fillers, 0.0).min(radius * 4.0) * 0.25 - off.abs();
            if room > best_room {
                best_room = room;
                best = (x, y);
            }
        }
        fillers.push(PlacedFlower {
            flower: stem.flower.clone(),
            color: stem.color.clone(),
            role: stem.role,
            x_mm: best.0,
            y_mm: best.1,
            diameter_mm: radius * 2.0,
            rotation_deg: 0.0,
        });
    }
    fillers
}

/// 그라스와 잎이 펼쳐지는 각도의 절반(도). 똑바로 위가 0도다. 줄기가 적으면 덜 벌어진다
const FAN_HALF_DEG: f64 = 55.0;
const FAN_PER_STEM_DEG: f64 = 14.0;
/// 그라스 방향을 흔드는 폭(도)
const FAN_JITTER_DEG: f64 = 8.0;

/// 그라스와 잎을 꽃 무리 위쪽에 부채처럼 펼친다. `group`은 꽃 무리의 절반 크기(`half_extent`)다.
/// 위치(x, y)는 줄기 밑동이고, 절반쯤은 꽃 뒤에 숨고 절반쯤은 무리 밖으로 나온다
pub fn fan_greenery(stems: &[Stem], group: (f64, f64), rng: &mut Rng) -> Vec<PlacedFlower> {
    let n = stems.len();
    let half = (n as f64 * FAN_PER_STEM_DEG).min(FAN_HALF_DEG);
    // enumerate: (순번, 값)을 함께 준다
    stems
        .iter()
        .enumerate()
        .map(|(i, stem)| {
            // 첫 줄기는 왼쪽 끝(-1), 마지막은 오른쪽 끝(1). 하나뿐이면 가운데(0)
            let side = if n > 1 {
                i as f64 / (n - 1) as f64 * 2.0 - 1.0
            } else {
                0.0
            };
            let lean = side * half + rng.range(-FAN_JITTER_DEG, FAN_JITTER_DEG);
            let length = stem.head_size_mm * rng.range(1.0 - SIZE_JITTER, 1.0 + SIZE_JITTER);
            // 그 방향으로 꽃 무리(타원)의 가장자리까지 거리
            let (dx, dy) = (lean.to_radians().sin(), -lean.to_radians().cos());
            let edge = 1.0 / (dx / group.0).hypot(dy / group.1);
            let base = (edge - length / 2.0).max(edge * 0.3);
            PlacedFlower {
                flower: stem.flower.clone(),
                color: stem.color.clone(),
                role: stem.role,
                x_mm: dx * base,
                y_mm: dy * base,
                diameter_mm: length,
                rotation_deg: lean,
            }
        })
        .collect()
}

/// 이만큼 이상이면 위쪽 몇 송이를 솟게 한다. 서너 송이까지는 솟으면 외따로 떨어져 보인다
const MIN_FLOWERS_TO_LIFT: usize = 4;
/// 솟게 할 꽃의 비율
const LIFT_SHARE: f64 = 0.22;

// 위쪽 꽃 몇 송이를 반지름의 0.45~0.9배만큼 솟게 한다. 윤곽이 매끈하면 만든 꽃처럼 보인다
fn lift(at: &mut [(f64, f64)], radii: &[f64], rng: &mut Rng) {
    let n = at.len();
    if n < MIN_FLOWERS_TO_LIFT {
        return;
    }
    let mut from_top: Vec<usize> = (0..n).collect();
    from_top.sort_by(|&i, &j| at[i].1.total_cmp(&at[j].1));
    let count = ((n as f64 * LIFT_SHARE).round() as usize).max(1);
    for &i in &from_top[..count] {
        at[i].0 += radii[i] * rng.range(-0.3, 0.3);
        at[i].1 -= radii[i] * rng.range(0.45, 0.9);
    }
}

// 꽃 무리의 가운데(차지하는 네모의 가운데)를 원점으로 옮긴다
fn centre(at: &mut [(f64, f64)], radii: &[f64]) {
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (&(x, y), r) in at.iter().zip(radii) {
        lo = (lo.0.min(x - r), lo.1.min(y - r));
        hi = (hi.0.max(x + r), hi.1.max(y + r));
    }
    let middle = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    for (x, y) in at {
        *x -= middle.0;
        *y -= middle.1;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{min_visibility, visibility};

    fn stems(items: &[(&str, &str, f64, usize)]) -> Vec<Stem> {
        items
            .iter()
            .flat_map(|&(flower, color, head_size_mm, n)| {
                let stem = Stem {
                    flower: flower.into(),
                    color: color.into(),
                    role: Role::Main,
                    head_size_mm,
                };
                std::iter::repeat_n(stem, n)
            })
            .collect()
    }

    fn roses(n: usize) -> Vec<Stem> {
        stems(&[("rose", "red", 70.0, n)])
    }

    // 적은 꽃, 많은 꽃, 큰 꽃과 작은 꽃, 키 큰 꽃이 섞인 꽃다발
    fn bouquets() -> Vec<Vec<Stem>> {
        vec![
            roses(1),
            roses(3),
            roses(10),
            roses(24),
            stems(&[("lisianthus", "white", 50.0, 5), ("rose", "red", 70.0, 5)]),
            stems(&[
                ("hydrangea", "blue", 180.0, 2),
                ("rose", "cream", 70.0, 5),
                ("tulip", "white", 50.0, 5),
            ]),
            stems(&[
                ("sunflower", "yellow", 150.0, 3),
                ("freesia", "white", 40.0, 6),
            ]),
            stems(&[
                ("stock", "lavender", 40.0, 3),
                ("rose", "cream", 70.0, 6),
                ("calla", "white", 60.0, 2),
            ]),
        ]
    }

    fn gap(a: &PlacedFlower, b: &PlacedFlower) -> f64 {
        (a.x_mm - b.x_mm).hypot(a.y_mm - b.y_mm) - (a.diameter_mm + b.diameter_mm) / 2.0
    }

    // 꽃 무리가 차지하는 (가로, 세로)
    fn extent(flowers: &[PlacedFlower]) -> (f64, f64) {
        let edge = |pick: fn(&PlacedFlower) -> f64| {
            let lo = flowers
                .iter()
                .map(|f| pick(f) - f.diameter_mm / 2.0)
                .fold(f64::INFINITY, f64::min);
            let hi = flowers
                .iter()
                .map(|f| pick(f) + f.diameter_mm / 2.0)
                .fold(f64::NEG_INFINITY, f64::max);
            hi - lo
        };
        (edge(|f| f.x_mm), edge(|f| f.y_mm))
    }

    #[test]
    fn places_every_stem_exactly_once() {
        for stems in bouquets() {
            let placed = gather(&stems, 1.3, &mut Rng::new(1));
            let mut wanted: Vec<_> = stems.iter().map(|s| (&s.flower, &s.color)).collect();
            let mut got: Vec<_> = placed.iter().map(|f| (&f.flower, &f.color)).collect();
            wanted.sort();
            got.sort();
            assert_eq!(got, wanted);
        }
        assert!(gather(&[], 1.3, &mut Rng::new(1)).is_empty());
    }

    #[test]
    fn same_seed_gives_same_places_and_another_seed_moves_them() {
        let stems = roses(10);
        let at = |seed| gather(&stems, 1.3, &mut Rng::new(seed));
        assert_eq!(at(7), at(7));
        assert_ne!(at(7), at(8));
    }

    #[test]
    fn every_flower_has_a_close_neighbour() {
        // 꽃이 하나씩 떨어져 흩어지면 꽃다발이 아니라 꽃을 늘어놓은 것처럼 보인다(Phase 34의 문제)
        for stems in bouquets().into_iter().filter(|s| s.len() > 1) {
            for seed in 0..20 {
                let placed = gather(&stems, 1.3, &mut Rng::new(seed));
                for (i, a) in placed.iter().enumerate() {
                    let nearest = placed
                        .iter()
                        .enumerate()
                        .filter(|&(j, _)| j != i)
                        .map(|(_, b)| gap(a, b))
                        .fold(f64::INFINITY, f64::min);
                    // 꽃대는 지름(폭)의 네 배쯤 길게 그려져서 조금 떨어져도 닿아 보인다
                    let spike = SPIKE_FLOWERS.contains(&a.flower.as_str());
                    let allowed = a.diameter_mm * if spike { 1.0 } else { 0.25 };
                    assert!(
                        nearest <= allowed,
                        "seed {seed}: {} 옆이 {nearest:.0}mm 비었다",
                        a.flower
                    );
                }
            }
        }
    }

    #[test]
    fn no_flower_is_mostly_hidden() {
        // 반 넘게 가려진 꽃은 사진에서 빠지기 쉽다. 큰 꽃 옆의 작은 꽃도 보여야 한다
        for stems in bouquets() {
            for seed in 0..20 {
                let placed = gather(&stems, 1.3, &mut Rng::new(seed));
                let seen = min_visibility(&placed.iter().collect::<Vec<_>>());
                assert!(seen >= 0.5, "seed {seed}, {}송이: {seen:.2}", stems.len());
            }
        }
    }

    #[test]
    fn aspect_makes_the_group_wide_or_tall() {
        for n in [5, 10, 24] {
            let ratio = |aspect| {
                let sum: f64 = (0..10)
                    .map(|seed| {
                        let (w, h) = extent(&gather(&roses(n), aspect, &mut Rng::new(seed)));
                        w / h
                    })
                    .sum();
                sum / 10.0
            };
            let (tall, wide) = (ratio(0.7), ratio(1.5));
            assert!(tall < 0.95 && wide > 1.15, "{n}송이: {tall:.2}, {wide:.2}");
        }
    }

    #[test]
    fn the_group_is_centred_on_the_origin() {
        for stems in bouquets() {
            let placed = gather(&stems, 1.3, &mut Rng::new(3));
            for pick in [|f: &PlacedFlower| f.x_mm, |f: &PlacedFlower| f.y_mm] {
                let lo = placed
                    .iter()
                    .map(|f| pick(f) - f.diameter_mm / 2.0)
                    .fold(f64::INFINITY, f64::min);
                let hi = placed
                    .iter()
                    .map(|f| pick(f) + f.diameter_mm / 2.0)
                    .fold(f64::NEG_INFINITY, f64::max);
                assert!((lo + hi).abs() < 1e-6, "{lo} ~ {hi}");
            }
        }
    }

    #[test]
    fn sizes_differ_a_little_from_flower_to_flower() {
        let placed = gather(&roses(20), 1.3, &mut Rng::new(1));
        let ratios: Vec<f64> = placed.iter().map(|f| f.diameter_mm / 70.0).collect();
        assert!(
            ratios.iter().all(|r| (0.85..=1.15).contains(r)),
            "{ratios:?}"
        );
        assert!(ratios.iter().any(|r| (r - ratios[0]).abs() > 0.05));
    }

    #[test]
    fn very_big_flowers_are_shown_a_little_smaller() {
        // 실제 크기로 그리면 수국 한 송이가 장미를 덮었다(Phase 12)
        assert!(shown_size("hydrangea", 180.0) < 150.0);
        assert!(shown_size("hydrangea", 180.0) > shown_size("rose", 70.0) * 1.5);
        assert_eq!(shown_size("rose", 70.0), 70.0);
    }

    #[test]
    fn tables_only_name_flowers_in_the_seed() {
        // 오타로 없는 꽃을 적으면 기본 규칙으로 조용히 넘어가므로 시드 CSV와 대조한다
        let csv = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../db/seed/flowers.csv"
        ))
        .unwrap();
        let slugs: Vec<&str> = csv
            .lines()
            .skip(1)
            .filter_map(|line| line.split(',').next())
            .collect();
        let scaled = SHOWN_SCALE.iter().map(|(slug, _)| slug);
        for slug in scaled.chain(TALL_FLOWERS).chain(SPIKE_FLOWERS) {
            assert!(slugs.contains(slug), "시드에 없는 꽃: {slug}");
        }
    }

    #[test]
    fn upper_flowers_and_big_flowers_are_drawn_first() {
        let at = |flower: &str, y_mm: f64, diameter_mm: f64| PlacedFlower {
            flower: flower.into(),
            color: "white".into(),
            role: Role::Main,
            x_mm: 0.0,
            y_mm,
            diameter_mm,
            rotation_deg: 0.0,
        };
        let mut flowers = vec![
            at("small", 0.0, 50.0),
            at("low rose", 40.0, 70.0),
            at("high rose", -40.0, 70.0),
            at("big", 0.0, 130.0),
            at("stock", 30.0, 40.0),
        ];
        back_to_front(&mut flowers);
        // 크기가 같으면 위쪽부터, 높이가 같으면 큰 꽃부터. 작은 꽃이 큰 꽃 앞에 오고, 꽃대 꽃은 맨 뒤다
        let order: Vec<&str> = flowers.iter().map(|f| f.flower.as_str()).collect();
        assert_eq!(order, ["stock", "big", "high rose", "small", "low rose"]);
    }

    #[test]
    fn long_stemmed_flowers_stand_above_the_others() {
        // 카라 한 송이가 앞에 떡하니 서면 그것만 보였다(Phase 34). 꽃대 꽃은 가려지면 조각나 보인다
        for tall in ["calla", "tulip", "stock", "delphinium"] {
            let stems = stems(&[(tall, "white", 50.0, 2), ("rose", "red", 70.0, 7)]);
            for seed in 0..20 {
                let placed = gather(&stems, 1.3, &mut Rng::new(seed));
                let mean = |yes: bool| {
                    let ys: Vec<f64> = placed
                        .iter()
                        .filter(|f| (f.flower == tall) == yes)
                        .map(|f| f.y_mm)
                        .collect();
                    ys.iter().sum::<f64>() / ys.len() as f64
                };
                assert!(mean(true) < mean(false) - 20.0, "{tall} seed {seed}");
            }
        }
    }

    #[test]
    fn spikes_stand_side_by_side_instead_of_in_front_of_each_other() {
        // 꽃대는 위아래로 길어서, 세로로 포개지면 앞의 하나만 보인다
        for aspect in [0.72, 1.3] {
            let stems = stems(&[("stock", "pink", 40.0, 5), ("rose", "white", 70.0, 5)]);
            for seed in 0..20 {
                let placed = gather(&stems, aspect, &mut Rng::new(seed));
                let spikes: Vec<&PlacedFlower> =
                    placed.iter().filter(|f| f.flower == "stock").collect();
                for (i, a) in spikes.iter().enumerate() {
                    for b in &spikes[i + 1..] {
                        let (dx, dy) = ((a.x_mm - b.x_mm).abs(), (a.y_mm - b.y_mm).abs());
                        assert!(dx > 15.0 || dy > 60.0, "seed {seed}: {dx:.0}, {dy:.0}");
                    }
                }
            }
        }
    }

    #[test]
    fn airy_sprigs_gather_closer_than_solid_flowers() {
        // 안개꽃만 고른 꽃다발. 가지 사이가 비어 보여서 꽃송이보다 촘촘해야 구름처럼 보인다
        let sprig = |role| Stem {
            flower: "gypsophila".into(),
            color: "white".into(),
            role,
            head_size_mm: 45.0,
        };
        let width = |role| extent(&gather(&vec![sprig(role); 10], 1.2, &mut Rng::new(1))).0;
        assert!(width(Role::Filler) < width(Role::Main) * 0.85);
    }

    #[test]
    fn the_outline_is_uneven_from_four_flowers_on() {
        // 위쪽 몇 송이가 조금 더 솟아 윤곽이 고르지 않다. 세 송이까지는 그대로 둔다
        let mut heads = vec![(-50.0, 0.0), (0.0, 0.0), (50.0, 0.0), (0.0, 50.0)];
        let before = heads.clone();
        lift(&mut heads, &[35.0; 4], &mut Rng::new(1));
        assert!(heads.iter().zip(&before).all(|(a, b)| a.1 <= b.1));
        assert!(heads.iter().zip(&before).any(|(a, b)| a.1 < b.1 - 10.0));
        assert_eq!(heads[3], before[3], "맨 아래 꽃은 솟지 않는다");

        let mut three = before[..3].to_vec();
        lift(&mut three, &[35.0; 3], &mut Rng::new(1));
        assert_eq!(three, before[..3]);
    }

    #[test]
    fn half_extent_reaches_the_farthest_petals() {
        let mut placed = gather(&roses(1), 1.0, &mut Rng::new(1));
        let r = placed[0].diameter_mm / 2.0;
        assert_eq!(half_extent(&placed), (r, r));
        placed[0].x_mm = -20.0;
        placed[0].y_mm = 10.0;
        assert_eq!(half_extent(&placed), (r + 20.0, r + 10.0));
        assert_eq!(half_extent(&[]), (0.0, 0.0));
    }

    fn sprigs(role: Role, flower: &str, head_size_mm: f64, n: usize) -> Vec<Stem> {
        let stem = Stem {
            flower: flower.into(),
            color: "white".into(),
            role,
            head_size_mm,
        };
        vec![stem; n]
    }

    #[test]
    fn places_every_filler_close_to_the_flowers() {
        for seed in 0..20 {
            let mut rng = Rng::new(seed);
            let mains = gather(&roses(8), 1.3, &mut rng);
            let fillers = scatter_fillers(
                &sprigs(Role::Filler, "gypsophila", 45.0, 6),
                &mains,
                &mut rng,
            );
            assert_eq!(fillers.len(), 6);
            for f in &fillers {
                assert_eq!((f.flower.as_str(), f.role), ("gypsophila", Role::Filler));
                let nearest = mains
                    .iter()
                    .map(|m| gap(f, m))
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    nearest < 20.0,
                    "seed {seed}: 꽃에서 {nearest:.0}mm 떨어졌다"
                );
            }
        }
    }

    #[test]
    fn fillers_peek_out_around_the_flowers() {
        // 잔꽃은 주인공 꽃 뒤에 그린다. 꽃에 다 가려지면 고른 보람이 없다
        let mut shown = 0;
        for seed in 0..20 {
            let mut rng = Rng::new(seed);
            let mains = gather(&roses(8), 1.3, &mut rng);
            let fillers = scatter_fillers(
                &sprigs(Role::Filler, "gypsophila", 45.0, 6),
                &mains,
                &mut rng,
            );
            shown += fillers
                .iter()
                .filter(|f| {
                    let mut stack = vec![*f];
                    stack.extend(&mains);
                    // 맨 뒤의 잔꽃 하나가 주인공 꽃들 사이로 보이는 비율
                    visibility(&stack, 0) >= 0.4
                })
                .count();
        }
        assert!(shown >= 108, "120줄기 중 {shown}줄기만 잘 보인다");
    }

    #[test]
    fn fillers_stay_out_of_the_front_paper() {
        // 아래쪽은 앞 포장지가 덮는다
        for seed in 0..20 {
            let mut rng = Rng::new(seed);
            let mains = gather(&roses(8), 1.3, &mut rng);
            let (_, half_height) = half_extent(&mains);
            for f in scatter_fillers(&sprigs(Role::Filler, "statice", 40.0, 8), &mains, &mut rng) {
                assert!(f.y_mm <= half_height * 0.35, "seed {seed}: {}", f.y_mm);
            }
        }
    }

    #[test]
    fn fillers_do_not_pile_up() {
        for seed in 0..20 {
            let mut rng = Rng::new(seed);
            let mains = gather(&roses(8), 1.3, &mut rng);
            let fillers = scatter_fillers(
                &sprigs(Role::Filler, "waxflower", 40.0, 5),
                &mains,
                &mut rng,
            );
            for (i, a) in fillers.iter().enumerate() {
                for b in &fillers[i + 1..] {
                    let apart = (a.x_mm - b.x_mm).hypot(a.y_mm - b.y_mm);
                    assert!(apart > 20.0, "seed {seed}: {apart:.0}mm");
                }
            }
        }
    }

    #[test]
    fn greenery_fans_out_over_the_top() {
        let group = (120.0, 90.0);
        let grass = fan_greenery(
            &sprigs(Role::Greenery, "lagurus", 80.0, 5),
            group,
            &mut Rng::new(2),
        );
        assert_eq!(grass.len(), 5);
        for g in &grass {
            // 밑동은 꽃 무리 안쪽 위에 있고(꽃 뒤에 숨는다), 끝은 무리 밖으로 나온다
            let inside = (g.x_mm / group.0).hypot(g.y_mm / group.1);
            assert!(inside < 0.85 && g.y_mm < 0.0, "{g:?}");
            let lean = g.rotation_deg.to_radians();
            let tip = (
                g.x_mm + g.diameter_mm * lean.sin(),
                g.y_mm - g.diameter_mm * lean.cos(),
            );
            assert!((tip.0 / group.0).hypot(tip.1 / group.1) > 1.2, "{g:?}");
        }
        // 왼쪽에서 오른쪽으로 펼쳐지고, 왼쪽 줄기는 왼쪽으로 기운다
        assert!(grass.windows(2).all(|w| w[0].x_mm < w[1].x_mm));
        assert!(grass[0].rotation_deg < -30.0 && grass[4].rotation_deg > 30.0);
    }

    #[test]
    fn two_stems_of_greenery_stay_close_together() {
        // 튤립 한 송이에 라그라스 두 줄기. 양옆으로 활짝 벌어지면 꽃과 따로 논다
        for seed in 0..20 {
            let two = fan_greenery(
                &sprigs(Role::Greenery, "lagurus", 80.0, 2),
                (30.0, 30.0),
                &mut Rng::new(seed),
            );
            assert!(two.iter().all(|g| g.rotation_deg.abs() <= 40.0), "{two:?}");
        }
    }

    #[test]
    fn a_single_stem_of_greenery_stands_nearly_upright() {
        for seed in 0..20 {
            let one = fan_greenery(
                &sprigs(Role::Greenery, "pampas", 90.0, 1),
                (100.0, 80.0),
                &mut Rng::new(seed),
            );
            assert!(one[0].rotation_deg.abs() <= 20.0, "{:?}", one[0]);
        }
    }

    #[test]
    fn same_seed_gives_the_same_fillers_and_greenery() {
        let mains = gather(&roses(8), 1.3, &mut Rng::new(1));
        let filler = sprigs(Role::Filler, "gypsophila", 45.0, 4);
        let grass = sprigs(Role::Greenery, "pampas", 90.0, 3);
        let fillers = |seed| scatter_fillers(&filler, &mains, &mut Rng::new(seed));
        let greens = |seed| fan_greenery(&grass, (100.0, 80.0), &mut Rng::new(seed));
        assert_eq!((fillers(5), greens(5)), (fillers(5), greens(5)));
        assert_ne!(fillers(5), fillers(6));
        assert_ne!(greens(5), greens(6));
    }
}

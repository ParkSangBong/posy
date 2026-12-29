//! 꽃다발 모양의 변형. 사용자가 고르는 모양(라운드·원사이드·내추럴·한 송이)마다 꽃집에서 볼 수 있는
//! 포장을 몇 가지씩 두고, seed가 하나를 고른다. 같은 꽃이라도 "다른 배치"를 누르면 포장과 각도가 달라진다.

use serde::Serialize;

use crate::input::Shape;
use crate::rng::Rng;

/// 꽃다발 모양의 변형 12가지
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// 라운드: 종이 두 겹. 묶은 아래가 치마처럼 퍼진다
    Skirt,
    /// 라운드: 종이가 둥근 깃처럼 꽃을 두른다
    Collar,
    /// 라운드: 세워 둔 꽃다발. 종이 모서리가 뾰족하게 솟고 아래가 짧다
    Standing,
    /// 원사이드: 눕혀 둔 가늘고 긴 고깔
    Cone,
    /// 원사이드: 곧은 깔때기
    Funnel,
    /// 원사이드: 비스듬히 누운 다발
    Diagonal,
    /// 내추럴: 뒤에서 큰 종이 한 장이 높이 솟는다
    TallBack,
    /// 내추럴: 위에서 내려다본 넓은 종이
    FromAbove,
    /// 내추럴: 한쪽으로 기운 다발
    Leaning,
    /// 내추럴: 봉투처럼 활짝 펼친 종이
    Envelope,
    /// 한 송이: 속지가 날개처럼 벌어진 작은 고깔
    Wings,
    /// 한 송이: 가늘고 긴 종이 소매
    Sleeve,
}

/// 변형 하나의 생김새. 길이는 실제 크기(mm), y는 아래로 갈수록 커진다
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormSpec {
    /// 꽃 무리의 가로 ÷ 세로
    pub aspect: f64,
    /// 꽃다발 전체를 기울인 각도(도). 0보다 크면 꽃이 오른쪽으로 기운다
    pub tilt_deg: f64,
    /// 꽃 무리 가운데에서 묶는 점까지의 거리. 꽃이 많으면 더 길어진다
    pub tie_mm: f64,
    /// 묶는 점 아래로 남는 종이 길이
    pub tail_mm: f64,
    /// 종이 폭 ÷ 꽃 무리 폭
    pub paper_width: f64,
    /// 맨 위 꽃보다 종이가 더 올라가는 길이
    pub rise_mm: f64,
}

/// 꽃 무리에 맞춘 종이. 길이는 mm, 꽃 무리 가운데가 원점이고 y는 아래로 갈수록 커진다
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paper {
    /// 가장 넓은 곳의 절반 폭
    pub half_width: f64,
    /// 종이 맨 위
    pub top: f64,
    /// 묶는 점
    pub tie: f64,
    /// 종이 맨 아래
    pub bottom: f64,
}

/// 모양마다 고를 수 있는 변형
// &'static [Form]: 프로그램에 통째로 들어 있는 고정 목록을 빌려준다('static = 프로그램이 끝날 때까지 산다)
pub fn forms_of(shape: Shape) -> &'static [Form] {
    match shape {
        Shape::Round => &[Form::Skirt, Form::Collar, Form::Standing],
        Shape::OneSide => &[Form::Cone, Form::Funnel, Form::Diagonal],
        Shape::Natural => &[
            Form::TallBack,
            Form::FromAbove,
            Form::Leaning,
            Form::Envelope,
        ],
        Shape::Single => &[Form::Wings, Form::Sleeve],
    }
}

/// 모양의 변형 중 하나를 고른다. 같은 난수 상태면 같은 변형이다
pub fn pick_form(shape: Shape, rng: &mut Rng) -> Form {
    let forms = forms_of(shape);
    // as usize: 0 이상 forms.len() 미만 실수를 정수로 자른다
    forms[(rng.next_f64() * forms.len() as f64) as usize]
}

impl Form {
    /// 변형의 생김새. 실제 꽃집 꽃다발 사진을 보고 정한 뒤, 밑그림을 보며 맞춘 값이다
    pub fn spec(self) -> FormSpec {
        // 순서: 가로÷세로, 기울기, 묶는 점까지, 아래 종이, 종이 폭, 위 종이
        let (aspect, tilt_deg, tie_mm, tail_mm, paper_width, rise_mm) = match self {
            Form::Skirt => (1.35, 0.0, 185.0, 170.0, 1.45, 25.0),
            Form::Collar => (1.2, 0.0, 165.0, 115.0, 1.6, 40.0),
            Form::Standing => (1.5, 0.0, 180.0, 70.0, 1.55, 35.0),
            Form::Cone => (0.72, -8.0, 180.0, 160.0, 1.5, 25.0),
            Form::Funnel => (1.05, 0.0, 195.0, 140.0, 1.5, 15.0),
            Form::Diagonal => (1.25, 32.0, 235.0, 80.0, 1.35, 30.0),
            Form::TallBack => (1.25, 0.0, 165.0, 165.0, 1.75, 130.0),
            Form::FromAbove => (1.0, 0.0, 170.0, 0.0, 1.9, 75.0),
            Form::Leaning => (1.2, 14.0, 200.0, 95.0, 1.5, 70.0),
            Form::Envelope => (1.25, -20.0, 210.0, 100.0, 1.65, 35.0),
            Form::Wings => (1.0, -6.0, 180.0, 65.0, 2.6, 15.0),
            Form::Sleeve => (1.0, 0.0, 190.0, 110.0, 2.0, 15.0),
        };
        FormSpec {
            aspect,
            tilt_deg,
            tie_mm,
            tail_mm,
            paper_width,
            rise_mm,
        }
    }

    /// 꽃 무리(가로 절반, 세로 절반)를 감싸는 종이의 크기
    pub fn paper(self, (half_width, half_height): (f64, f64)) -> Paper {
        let spec = self.spec();
        let half_width = (half_width * spec.paper_width).max(MIN_HALF_WIDTH_MM);
        // 종이가 넓어지면 목과 아래 자락도 길어진다. 폭만 넓으면 접시처럼 납작해 보인다
        let tie = spec
            .tie_mm
            .max(half_height + MIN_NECK_MM)
            .max(half_width * MIN_SLOPE);
        let longer = (half_width / USUAL_HALF_WIDTH_MM).clamp(1.0, 1.6);
        Paper {
            half_width,
            top: -(half_height + spec.rise_mm),
            tie,
            bottom: tie + spec.tail_mm * longer,
        }
    }
}

/// 작은 꽃 한 송이라도 종이의 절반 폭은 이만큼은 된다
const MIN_HALF_WIDTH_MM: f64 = 70.0;
/// 맨 아래 꽃과 묶는 점 사이의 최소 거리. 너무 가까우면 앞 포장지가 꽃을 덮는다
const MIN_NECK_MM: f64 = 60.0;
/// 묶는 점까지의 거리 ÷ 종이 절반 폭의 최소값
const MIN_SLOPE: f64 = 0.9;
/// 장미 열 송이쯤일 때 종이의 절반 폭
const USUAL_HALF_WIDTH_MM: f64 = 170.0;

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: [Shape; 4] = [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single];

    fn all_forms() -> Vec<Form> {
        // copied(): 빌린 &Form을 값(Form)으로 복사한다. Copy 타입이라 가능하다
        SHAPES.iter().flat_map(|s| forms_of(*s)).copied().collect()
    }

    #[test]
    fn there_are_twelve_forms_and_each_belongs_to_one_shape() {
        let forms = all_forms();
        assert_eq!(forms.len(), 12);
        for (i, form) in forms.iter().enumerate() {
            assert!(!forms[i + 1..].contains(form), "{form:?}가 두 번 나온다");
        }
    }

    #[test]
    fn every_shape_has_at_least_two_forms() {
        // 하나뿐이면 "다른 배치"를 눌러도 늘 같은 포장이다
        for shape in SHAPES {
            assert!(forms_of(shape).len() >= 2, "{shape:?}");
        }
    }

    #[test]
    fn picks_a_form_of_the_chosen_shape() {
        for shape in SHAPES {
            for seed in 0..50 {
                let form = pick_form(shape, &mut Rng::new(seed));
                assert!(
                    forms_of(shape).contains(&form),
                    "{shape:?} seed {seed}: {form:?}"
                );
            }
        }
    }

    #[test]
    fn every_form_comes_up_for_some_seed() {
        for shape in SHAPES {
            let picked: Vec<Form> = (0..100)
                .map(|seed| pick_form(shape, &mut Rng::new(seed)))
                .collect();
            for form in forms_of(shape) {
                assert!(picked.contains(form), "{form:?}가 나오지 않는다");
            }
        }
    }

    #[test]
    fn same_seed_picks_the_same_form() {
        for shape in SHAPES {
            for seed in 0..20 {
                assert_eq!(
                    pick_form(shape, &mut Rng::new(seed)),
                    pick_form(shape, &mut Rng::new(seed))
                );
            }
        }
    }

    #[test]
    fn paper_is_wider_than_the_flowers_and_reaches_above_them() {
        // 꽃 둘레에 종이가 보여야 꽃다발에 빈 공간이 생긴다
        for form in all_forms() {
            let spec = form.spec();
            assert!(spec.paper_width >= 1.3, "{form:?}");
            assert!(spec.rise_mm > 0.0, "{form:?}");
            assert!(spec.tie_mm > 0.0 && spec.tail_mm >= 0.0, "{form:?}");
        }
    }

    #[test]
    fn forms_of_one_shape_look_different() {
        // 비율, 기울기, 종이 길이 중 하나는 눈에 띄게 달라야 한다
        for shape in SHAPES {
            let forms = forms_of(shape);
            for (i, a) in forms.iter().enumerate() {
                for b in &forms[i + 1..] {
                    let (p, q) = (a.spec(), b.spec());
                    assert!(
                        (p.aspect - q.aspect).abs() >= 0.2
                            || (p.tilt_deg - q.tilt_deg).abs() >= 10.0
                            || (p.tail_mm - q.tail_mm).abs() >= 40.0
                            || (p.rise_mm - q.rise_mm).abs() >= 40.0,
                        "{a:?}와 {b:?}가 거의 같다"
                    );
                }
            }
        }
    }

    // 한 송이, 보통 꽃다발, 아주 큰 꽃다발
    const GROUPS: [(f64, f64); 3] = [(35.0, 35.0), (120.0, 90.0), (230.0, 180.0)];

    #[test]
    fn paper_surrounds_the_flowers_and_narrows_below_them() {
        for form in all_forms() {
            for group in GROUPS {
                let paper = form.paper(group);
                assert!(paper.half_width >= group.0 * 1.3, "{form:?} {group:?}");
                assert!(paper.top < -group.1, "{form:?} {group:?}");
                // 묶는 점이 꽃에 너무 가까우면 앞 포장지가 꽃을 덮는다
                assert!(paper.tie >= group.1 + 60.0, "{form:?} {group:?}");
                assert!(paper.bottom >= paper.tie, "{form:?} {group:?}");
            }
        }
    }

    #[test]
    fn a_small_flower_still_gets_a_sheet_wide_enough_to_hold() {
        // 리시안셔스 한 송이(지름 50mm)
        for form in all_forms() {
            assert!(form.paper((25.0, 25.0)).half_width >= 70.0, "{form:?}");
        }
    }

    #[test]
    fn wide_paper_gets_a_longer_neck_and_tail() {
        // 장미 35송이에 종이만 넓어지면 접시처럼 납작해 보였다
        let flat = (260.0, 150.0);
        for form in all_forms() {
            let paper = form.paper(flat);
            assert!(paper.tie >= paper.half_width * 0.85, "{form:?}: {paper:?}");
            assert!(
                paper.bottom - paper.tie >= form.spec().tail_mm * 1.3,
                "{form:?}: {paper:?}"
            );
        }
    }

    #[test]
    fn paper_grows_with_the_bouquet() {
        for form in all_forms() {
            let (small, big) = (form.paper(GROUPS[1]), form.paper(GROUPS[2]));
            assert!(big.half_width > small.half_width, "{form:?}");
            assert!(big.top < small.top, "{form:?}");
            assert!(big.tie >= small.tie, "{form:?}");
        }
    }
}

//! 각도 사진 프롬프트. 정면 사진을 옆에서 다시 찍은 것처럼 그리되 꽃 종류·색·송이 수는 그대로 두라고
//! Qwen에 지시한다. 정면 사진의 글은 `front_prompt`에 있다.

use bouquet_core::form::Form;

use crate::job::{Job, JobFlower, View};

/// 위에서 내려다보고 찍은, 바닥에 누운 꽃다발. 한 송이 모양은 각도 사진을 만들지 않아 넣지 않는다
const LYING: &[Form] = &[Form::Cone, Form::Diagonal, Form::FromAbove, Form::Envelope];

/// 정면 사진을 다른 각도에서 다시 그리는 프롬프트(영어). Phase 11 실험의 프롬프트(각도 사진 10장 모두 송이 수 유지).
/// Phase 35(angle-3): 정면 사진(photo-4)이 실제 사진에 가까워지자 30도 문장으로는 카메라가 거의 돌지 않았다.
/// 45도 + 돌았을 때 보일 모습 + "같은 사진이면 안 된다"로 33장 모두 돌았다. 빛·배경은 정면 그대로 따른다.
/// Phase 43(angle-4): 누운 꽃다발은 세워 둔 꽃다발의 문장으로 돌지 않아서, 탁자를 돌아가 앉은 높이에서 본 문장을 쓴다
/// Phase 45(angle-5): "왼쪽 가장자리의 꽃이 앞으로 온다"를 사진의 가장자리로 읽고, 가늘고 작은 꽃다발 옆에 꽃을 더 그리기도 했다.
/// 꽃다발의 그쪽 꽃이 카메라에 가장 가깝다고 적는다.
/// Phase 46(angle-6): 왼쪽 사진 14장 중 6장이 오른쪽에서 본 모습이었다. 포장지의 어느 쪽이 넓게 보이는지까지 적고,
/// AI가 알아듣는 대로 반대쪽 이름을 쓰니 13장이 맞았다
/// Phase 47(angle-7): 위에서 내려다본 꽃다발은 정면에서 줄기가 보이지 않는다. 꽃을 가까이 당겨 찍고 옆에 꽃다발을 하나 더 그린 사진이
/// 있어서, 뒤로 뻗은 줄기까지 꽃다발 전체의 모습을 적는다
pub fn angle_prompt(job: &Job) -> String {
    let side = job.view.as_str();
    let far = if job.view == View::Right {
        "left"
    } else {
        "right"
    };
    let form = job.areas.as_ref().map(|areas| areas.form);
    let camera = if form.is_some_and(|form| LYING.contains(&form)) {
        let seen = if form == Some(Form::FromAbove) {
            format!(
                "the whole bouquet is in the picture, lying on its side: the open paper with the flowers faces the \
                 camera at an angle, and the wrapped stems, tied with the ribbon, reach away behind it to the {far}."
            )
        } else {
            format!(
                "the flowers on the {side} edge are close to the camera, large and in front, the {far} side of the \
                 bouquet is far away and smaller, the paper cone looks shorter because it is seen at an angle, and \
                 its side is visible."
            )
        };
        format!(
            "Show the exact same bouquet photographed again after walking around the table to its {side} side. The \
             bouquet still lies on the same surface. It is now seen from the {side} in perspective, from about the \
             height of a seated person: {seen}"
        )
    } else {
        // AI는 "오른쪽으로 돌아가 찍었다"고 적으면 꽃다발의 왼쪽 옆이 보이게 그린다. 그래서 반대쪽(far)을 적는다
        format!(
            "Show the exact same bouquet photographed from a clearly different camera position. The camera has \
             moved about 45 degrees to the {far} around the bouquet and is slightly higher, looking down at about \
             20 degrees; the bouquet still stands upright in the same place. Because the camera moved, the bouquet \
             is now seen from its {far} side: the {far} half of the wrapping faces the camera and looks wide, the \
             {side} half turns away and looks narrow, the ribbon is seen at an angle, the flowers on the {far} half \
             of the bouquet are nearest to the camera, and some flowers partly hide others."
        )
    };
    format!(
        "{camera} It must not look like the same photo as before. {keep} Do not change the flower types, colors or \
         count, and do not add or remove any flowers. Keep the same {wrapping} and ribbon, the same light and the \
         same background, realistic photo.",
        keep = keep_sentence(job),
        wrapping = job.wrapping_en,
    )
}

/// 지킬 꽃 문장. 주인공 꽃은 정확한 송이 수와 함께, 필러·잎은 덩어리라 세지 않고 이름만
fn keep_sentence(job: &Job) -> String {
    let (mains, others): (Vec<&JobFlower>, Vec<&JobFlower>) =
        job.flowers.iter().partition(|f| f.role == "main");
    let mains: Vec<String> = mains
        .iter()
        .map(|f| {
            let name = if f.stems == 1 {
                f.flower_en.clone()
            } else {
                plural(&f.flower_en)
            };
            format!("{} {} {name}", f.stems, f.color_en)
        })
        .collect();
    let others: Vec<String> = others
        .iter()
        .map(|f| format!("{} {}", f.color_en, f.flower_en))
        .collect();
    match (mains.is_empty(), others.is_empty()) {
        (false, true) => format!("Keep exactly {}.", join_and(&mains)),
        (false, false) => format!(
            "Keep exactly {}, plus {}.",
            join_and(&mains),
            join_and(&others)
        ),
        (true, _) => format!("Keep only {}.", join_and(&others)),
    }
}

/// 꽃 이름의 복수형. 시드의 주인공 꽃 이름에 맞춘 규칙(자음 + y → ies, s로 끝나면 그대로, 나머지 + s)
pub(crate) fn plural(name: &str) -> String {
    if name.ends_with('s') {
        // ranunculus, lisianthus
        return name.to_string();
    }
    if let Some(stem) = name.strip_suffix('y')
        && !stem.ends_with(['a', 'e', 'i', 'o', 'u'])
    {
        // lily → lilies, peony → peonies (모음 + y는 그대로 + s)
        return format!("{stem}ies");
    }
    format!("{name}s")
}

/// ["a", "b", "c"] → "a, b and c"
pub(crate) fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        // 슬라이스 패턴: 마지막 하나와 나머지로 나눈다
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::areas::Areas;
    use bouquet_core::form::forms_of;
    use bouquet_core::input::{BouquetInput, Shape, Size};

    fn flower(flower_en: &str, color_en: &str, role: &str, stems: u16) -> JobFlower {
        JobFlower {
            flower_en: flower_en.into(),
            color_en: color_en.into(),
            role: role.into(),
            stems,
        }
    }

    fn job(shape: Shape, flowers: Vec<JobFlower>) -> Job {
        Job {
            preview_id: "Ab3dE6gH9k".into(),
            input: BouquetInput {
                shape,
                size: if shape == Shape::Single {
                    None
                } else {
                    Some(Size::M)
                },
                wrapping: "kraft".into(),
                items: vec![],
            },
            seed: 1,
            attempt: 1,
            flowers,
            wrapping_en: "brown kraft paper".into(),
            view: View::Front,
            areas: None,
        }
    }

    #[test]
    fn an_angle_photo_moves_the_camera_and_keeps_the_same_flowers() {
        let mut job = job(
            Shape::Round,
            vec![
                flower("baby's breath", "white", "filler", 6),
                flower("rose", "cream", "main", 3),
                flower("rose", "hot pink", "main", 4),
            ],
        );
        job.view = View::Left;
        assert_eq!(
            angle_prompt(&job),
            "Show the exact same bouquet photographed from a clearly different camera position. The camera has \
             moved about 45 degrees to the right around the bouquet and is slightly higher, looking down at about \
             20 degrees; the bouquet still stands upright in the same place. Because the camera moved, the bouquet \
             is now seen from its right side: the right half of the wrapping faces the camera and looks wide, the \
             left half turns away and looks narrow, the ribbon is seen at an angle, the flowers on the right half of \
             the bouquet are nearest to the camera, and some flowers partly hide others. It must not look like \
             the same photo as before. Keep exactly 3 cream roses and 4 hot pink roses, plus white baby's breath. \
             Do not change the flower types, colors or count, and do not add or remove any flowers. \
             Keep the same brown kraft paper and ribbon, the same light and the same background, \
             realistic photo."
        );
    }

    #[test]
    fn an_angle_photo_keeps_the_background_of_the_front_photo() {
        // Phase 35: 정면 사진(photo-4)이 창가·천 배경이 되어, 각도 사진도 같은 배경을 따른다
        let mut job = job(Shape::Round, vec![flower("tulip", "yellow", "main", 7)]);
        job.view = View::Left;
        let prompt = angle_prompt(&job);
        assert!(
            prompt.contains("the same light and the same background"),
            "{prompt}"
        );
        assert!(!prompt.contains("plain light gray background"), "{prompt}");
    }

    // 이 모양의 꽃다발을 왼쪽에서 찍는 작업
    fn left_of(form: Form) -> Job {
        let mut job = job(form.shape(), vec![flower("peony", "light pink", "main", 5)]);
        job.view = View::Left;
        job.areas = Some(Areas {
            form,
            paper: [50, 100, 950, 900],
            ribbon: None,
            flowers: vec![],
            bare: vec![],
        });
        job
    }

    #[test]
    fn a_lying_bouquet_is_photographed_from_a_seat_beside_the_table() {
        // 세워 둔 꽃다발의 문장으로는 누운 다발이 정면과 똑같이 나왔다
        assert_eq!(
            angle_prompt(&left_of(Form::Cone)),
            "Show the exact same bouquet photographed again after walking around the table to its left side. The \
             bouquet still lies on the same surface. It is now seen from the left in perspective, from about the \
             height of a seated person: the flowers on the left edge are close to the camera, large and in front, \
             the right side of the bouquet is far away and smaller, the paper cone looks shorter because it is seen \
             at an angle, and its side is visible. It must not look like the same photo as before. Keep exactly 5 \
             light pink peonies. Do not change the flower types, colors or count, and do not add or remove any \
             flowers. Keep the same brown kraft paper and ribbon, the same light and the same background, realistic \
             photo."
        );
    }

    #[test]
    fn a_bouquet_seen_from_above_shows_its_stems_from_the_side() {
        // 정면에서 보이지 않던 줄기를 적지 않으니, 꽃을 가까이 당겨 찍고 옆에 작은 꽃다발을 하나 더 그린 사진이 있었다
        let prompt = angle_prompt(&left_of(Form::FromAbove));
        assert!(
            prompt.contains(
                "from about the height of a seated person: the whole bouquet is in the picture, lying on its side: \
                 the open paper with the flowers faces the camera at an angle, and the wrapped stems, tied with the \
                 ribbon, reach away behind it to the right. It must not look like the same photo as before."
            ),
            "{prompt}"
        );
        // 다른 누운 모양은 정면에서도 줄기와 리본이 보인다
        for form in [Form::Cone, Form::Diagonal, Form::Envelope] {
            let prompt = angle_prompt(&left_of(form));
            assert!(!prompt.contains("the wrapped stems"), "{form:?}: {prompt}");
        }
    }

    #[test]
    fn only_forms_photographed_from_above_count_as_lying() {
        let lying = [Form::Cone, Form::Diagonal, Form::FromAbove, Form::Envelope];
        for shape in [Shape::Round, Shape::OneSide, Shape::Natural] {
            for &form in forms_of(shape) {
                let prompt = angle_prompt(&left_of(form));
                assert_eq!(
                    prompt.contains("still lies on"),
                    lying.contains(&form),
                    "{form:?}"
                );
                assert_eq!(
                    prompt.contains("still stands upright"),
                    !lying.contains(&form),
                    "{form:?}"
                );
            }
        }
    }

    #[test]
    fn the_right_side_of_a_lying_bouquet_swaps_both_sides() {
        let mut job = left_of(Form::Cone);
        job.view = View::Right;
        let prompt = angle_prompt(&job);
        assert!(
            prompt.contains("the flowers on the right edge are close"),
            "{prompt}"
        );
        assert!(
            prompt.contains("the left side of the bouquet is far away"),
            "{prompt}"
        );
    }

    #[test]
    fn the_right_view_asks_for_the_left_side() {
        // 왼쪽 사진과 거울처럼 바뀐다
        let mut job = job(Shape::Round, vec![flower("tulip", "yellow", "main", 7)]);
        job.view = View::Right;
        let prompt = angle_prompt(&job);
        assert!(
            prompt.contains("about 45 degrees to the left around the bouquet"),
            "{prompt}"
        );
        assert!(prompt.contains("seen from its left side"), "{prompt}");
        assert!(prompt.contains("the left half of the wrapping faces the camera"));
    }

    #[test]
    fn without_fillers_or_leaves_there_is_no_plus() {
        let prompt = angle_prompt(&job(
            Shape::Round,
            vec![flower("tulip", "yellow", "main", 7)],
        ));
        assert!(
            prompt.contains("Keep exactly 7 yellow tulips. Do not change"),
            "{prompt}"
        );
    }

    #[test]
    fn a_bouquet_of_only_fillers_keeps_them_without_counts() {
        let prompt = angle_prompt(&job(
            Shape::Natural,
            vec![flower("baby's breath", "white", "filler", 10)],
        ));
        assert!(
            prompt.contains("Keep only white baby's breath. Do not change"),
            "{prompt}"
        );
        assert!(!prompt.contains("exactly"), "{prompt}");
    }

    #[test]
    fn every_main_flower_in_the_seed_has_a_natural_plural() {
        // 시드의 주인공 꽃 이름이 바뀌면 이 표도 확인한다
        let expected = [
            ("rose", "roses"),
            ("ranunculus", "ranunculus"),
            ("lisianthus", "lisianthus"),
            ("peony", "peonies"),
            ("carnation", "carnations"),
            ("gerbera daisy", "gerbera daisies"),
            ("sunflower", "sunflowers"),
            ("tulip", "tulips"),
            ("calla lily", "calla lilies"),
            ("lily", "lilies"),
            ("freesia", "freesias"),
            ("hydrangea", "hydrangeas"),
            ("stock flower", "stock flowers"),
            ("delphinium", "delphiniums"),
        ];
        let csv = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../db/seed/flowers.csv"
        ))
        .unwrap();
        let mains: Vec<&str> = csv
            .lines()
            .skip(1)
            .map(|line| line.split(',').collect::<Vec<_>>())
            .filter(|cols| cols[3] == "main")
            .map(|cols| cols[2])
            .collect();
        assert_eq!(mains, expected.map(|(name, _)| name));
        for (name, plural_name) in expected {
            assert_eq!(plural(name), plural_name, "{name}");
        }
    }

    #[test]
    fn lists_read_like_english() {
        let words = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(join_and(&words(&["a"])), "a");
        assert_eq!(join_and(&words(&["a", "b"])), "a and b");
        assert_eq!(join_and(&words(&["a", "b", "c"])), "a, b and c");
    }
}

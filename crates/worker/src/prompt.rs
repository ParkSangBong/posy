//! 사진화 프롬프트. 밑그림을 사진처럼 바꾸되 꽃 종류·색·송이 수는 그대로 두라고 Qwen에 지시한다.
//! Phase 4 사진화 실험의 프롬프트(24장 중 23장 정확)를 일반화했다.

use bouquet_core::input::Shape;

use crate::job::{Job, JobFlower};

/// 작업 하나의 사진화 프롬프트(영어)
pub fn photo_prompt(job: &Job) -> String {
    let keep = keep_sentence(job);
    // Phase 35: 자세한 문장은 한 송이에 꽃을 더 그렸다(seed 12에서 장미 1 → 4송이). 한 송이는 예전 문장(photo-3)
    if job.input.shape == Shape::Single {
        return single_prompt(&keep, &job.wrapping_en);
    }
    let subject = "a florist bouquet";
    // "do not add any other flowers": Phase 4 사진화에서 틀린 경우는 대부분 AI가 빈자리에 꽃을 더한 것이었다.
    // 초록 잎 금지: 잎을 고르지 않아도 AI가 고사리·잎을 채워 넣어 나뭇잎 묶음처럼 보였다(Phase 10)
    // Phase 35(photo-4): 포장·꽃 질감·빛·배경을 자세히 적어 실제 사진처럼. 시점은 밑그림 그대로 둔다.
    // 카메라를 옮기라고 하면 AI가 꽃다발을 새로 그리며 꽃을 늘렸다
    format!(
        "Turn this into a realistic photo of {subject}, as made by a skilled florist and photographed by a customer. \
         {keep} Do not change the flower types, colors or count, and do not add any other flowers. \
         Wrapping: {wrapping} folded in several soft, loose layers that hug the flowers closely, with \
         gentle ruffled edges and natural creases, matte paper texture. The flowers nestle inside the \
         wrapping rather than sitting on top of it. A soft satin ribbon tied at the stems. \
         Flowers: fresh cut flowers with natural petal texture, slight variation between blooms, soft \
         muted natural colors, not glossy or waxy. \
         Photo: keep the same camera angle, composition and framing as this image, with every flower in the same place. \
         Soft daylight from a window, gentle shadows, shallow depth of field, light neutral fabric \
         in the background. Looks like a real smartphone photo, not a 3D render or studio product shot. \
         Do not add any green leaves, ferns, eucalyptus or other foliage.",
        wrapping = job.wrapping_en
    )
}

/// 한 송이 사진화 프롬프트(photo-3 문장 그대로)
fn single_prompt(keep: &str, wrapping: &str) -> String {
    format!(
        "Turn this into a realistic professional photo of a single-stem flower gift wrapped in {wrapping} with a ribbon. \
         {keep} Do not change the flower types, colors or count, and do not add any other flowers. \
         Do not add any green leaves, ferns, eucalyptus or other foliage: fill the gaps between the blooms only with the flowers listed above. \
         The arrangement may be adjusted slightly to look more natural. Soft natural light, plain background."
    )
}

/// 정면 사진을 다른 각도에서 다시 그리는 프롬프트(영어). Phase 11 실험의 프롬프트(각도 사진 10장 모두 송이 수 유지).
/// Phase 35(angle-3): 정면 사진(photo-4)이 실제 사진에 가까워지자 30도 문장으로는 카메라가 거의 돌지 않았다.
/// 45도 + 돌았을 때 보일 모습 + "같은 사진이면 안 된다"로 33장 모두 돌았다. 빛·배경은 정면 그대로 따른다
pub fn angle_prompt(job: &Job) -> String {
    format!(
        "Show the exact same bouquet photographed from a clearly different camera position. The camera has \
         moved about 45 degrees around the bouquet to its {side} and is slightly higher, looking down at about \
         20 degrees; the bouquet still stands upright in the same place. Because the camera moved, the bouquet \
         is now seen from its {side} side: the wrapping and ribbon are seen at an angle, the flowers on the {side} \
         edge come to the front, and some flowers partly hide others. It must not look like the same photo as \
         before. {keep} Do not change the flower types, colors or count, and do not add or remove any flowers. \
         Keep the same {wrapping} and ribbon, the same light and the same background, realistic photo.",
        side = job.view.as_str(),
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
    use crate::job::View;
    use bouquet_core::input::{BouquetInput, Size};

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
            guide_url: "/api/previews/Ab3dE6gH9k/guide.png".into(),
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
             moved about 45 degrees around the bouquet to its left and is slightly higher, looking down at about \
             20 degrees; the bouquet still stands upright in the same place. Because the camera moved, the bouquet \
             is now seen from its left side: the wrapping and ribbon are seen at an angle, the flowers on the left \
             edge come to the front, and some flowers partly hide others. It must not look like the same photo as \
             before. Keep exactly 3 cream roses and 4 hot pink roses, plus white baby's breath. \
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

    #[test]
    fn the_right_view_moves_the_camera_to_the_right() {
        let mut job = job(Shape::Round, vec![flower("tulip", "yellow", "main", 7)]);
        job.view = View::Right;
        let prompt = angle_prompt(&job);
        assert!(
            prompt.contains("about 45 degrees around the bouquet to its right"),
            "{prompt}"
        );
        assert!(prompt.contains("seen from its right side"), "{prompt}");
    }

    #[test]
    fn a_bouquet_keeps_exact_counts_of_its_main_flowers() {
        // Phase 4 시험 꽃다발 t1과 같은 구성
        let prompt = photo_prompt(&job(
            Shape::Round,
            vec![
                flower("pampas grass", "beige", "greenery", 5),
                flower("baby's breath", "white", "filler", 6),
                flower("rose", "cream", "main", 3),
                flower("rose", "hot pink", "main", 3),
                flower("rose", "light pink", "main", 4),
            ],
        ));
        assert_eq!(
            prompt,
            "Turn this into a realistic photo of a florist bouquet, as made by a skilled florist and \
             photographed by a customer. Keep exactly 3 cream roses, 3 hot pink roses and 4 light pink roses, \
             plus beige pampas grass and white baby's breath. Do not change the flower types, colors \
             or count, and do not add any other flowers. Wrapping: brown kraft paper folded in several soft, \
             loose layers that hug the flowers closely, with gentle ruffled edges and natural creases, matte \
             paper texture. The flowers nestle inside the wrapping rather than sitting on top of it. A soft \
             satin ribbon tied at the stems. Flowers: fresh cut flowers with natural petal texture, slight \
             variation between blooms, soft muted natural colors, not glossy or waxy. Photo: keep the same \
             camera angle, composition and framing as this image, with every flower in the same place. Soft \
             daylight from a window, gentle shadows, shallow depth of field, light neutral fabric in the \
             background. Looks like a real smartphone photo, not a 3D render or studio product shot. Do not \
             add any green leaves, ferns, eucalyptus or other foliage."
        );
    }

    #[test]
    fn no_green_leaves_are_added_even_when_none_were_chosen() {
        // 잎을 고르지 않아도 AI가 고사리·잎을 채워 넣었다(Phase 10 실험). 초록 잎은 넣지 않게.
        // Phase 35: F1은 "빈자리는 고른 꽃으로만" 구절 없이 실험했고 송이 수를 지켰다
        let prompt = photo_prompt(&job(
            Shape::Round,
            vec![flower("tulip", "yellow", "main", 7)],
        ));
        assert!(
            prompt.ends_with("Do not add any green leaves, ferns, eucalyptus or other foliage."),
            "{prompt}"
        );
    }

    #[test]
    fn the_photo_keeps_the_composition_of_the_guide() {
        // Phase 35: 카메라를 옮기라고 하면(F의 "three-quarter view") AI가 꽃다발을 새로 그리며 꽃을 늘렸다(장미 11 → 약 25)
        let prompt = photo_prompt(&job(Shape::Round, vec![flower("rose", "red", "main", 11)]));
        assert!(
            prompt.contains(
                "Photo: keep the same camera angle, composition and framing as this image, \
                 with every flower in the same place."
            ),
            "{prompt}"
        );
        assert!(!prompt.contains("three-quarter"), "{prompt}");
    }

    #[test]
    fn a_single_stem_keeps_the_older_plain_prompt() {
        // Phase 35: 자세한 문장(F1)은 한 송이에서 장미를 3송이 더 그렸다(seed 12). 한 송이는 예전 문장 A 그대로
        let prompt = photo_prompt(&job(
            Shape::Single,
            vec![
                flower("pampas grass", "beige", "greenery", 2),
                flower("rose", "red", "main", 1),
            ],
        ));
        assert_eq!(
            prompt,
            "Turn this into a realistic professional photo of a single-stem flower gift wrapped in brown kraft paper \
             with a ribbon. Keep exactly 1 red rose, plus beige pampas grass. Do not change the flower types, colors \
             or count, and do not add any other flowers. Do not add any green leaves, ferns, eucalyptus \
             or other foliage: fill the gaps between the blooms only with the flowers listed above. \
             The arrangement may be adjusted slightly to look more natural. Soft natural light, plain background."
        );
    }

    #[test]
    fn without_fillers_or_leaves_there_is_no_plus() {
        let prompt = photo_prompt(&job(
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
        let prompt = photo_prompt(&job(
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

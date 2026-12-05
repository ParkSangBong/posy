//! 재료 생성 프롬프트. 역할(주인공·필러·잎)마다 기본 문장이 있고,
//! 모양이 특별한 꽃(옆모습인 튤립, 꽃대가 긴 스토크 등)과 이름만으로는 잘못 그려지는 잎
//! (고사리처럼 나온 루스커스)과 가볍게 보여야 하는 잎(틀라스피 등)은 VIEW_OVERRIDES로 바꾼다.

use bouquet_core::catalog::Role;

/// 재료 한 장을 만들 꽃·색 정보 (시드 CSV의 값)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetSpec {
    pub flower_slug: String,
    /// 꽃 영어 이름 (예: "rose", "baby's breath")
    pub flower_en: String,
    pub role: Role,
    pub color_slug: String,
    /// 색 영어 이름 (예: "light pink")
    pub color_en: String,
    /// "#F4C2CF"
    pub hex: String,
}

/// 역할별 기본 모습 대신 쓰는 꽃·잎별 모습. {color}와 {flower}를 바꿔 넣는다
pub const VIEW_OVERRIDES: &[(&str, &str)] = &[
    (
        "tulip",
        "a single {color} {flower} flower seen from the front, cup shape, with a short piece of green stem",
    ),
    (
        "calla",
        "a single {color} {flower} seen from the side, elegant trumpet shape, with a short piece of green stem",
    ),
    (
        "lily",
        "a single {color} {flower} flower seen from the front, open star shape, no stem, no leaves",
    ),
    (
        "freesia",
        "a short branch of {color} {flower} with several funnel-shaped blossoms in a row",
    ),
    (
        "stock",
        "a single upright spike of {color} {flower}, densely covered with ruffled blossoms",
    ),
    (
        "delphinium",
        "a single upright spike of {color} {flower}, covered with open blossoms",
    ),
    (
        "hydrangea",
        "a single round {color} {flower} flower cluster seen from slightly above, many small four-petal florets, no stem, no leaves",
    ),
    (
        "ruscus",
        "a single stem of Italian {flower} with a few broad flat oval leaves in {color}, spaced far apart and alternating along the stem like bay leaves, not feathery, not fern-like, the stem pointing straight up",
    ),
    // 초록이 아닌 소재(Phase 10)
    (
        "lagurus",
        "a single thin stem of {flower} with one soft fluffy oval {color} grass seed head on top like a small cotton tuft, no ears, no animal, no leaves, the stem pointing straight up",
    ),
    (
        "pampas",
        "a single stem of {color} {flower} with one soft feathery plume, no leaves, the stem pointing straight up",
    ),
    // 가벼운 잎(초록 소재 개선): 큰 잎 대신 가늘고 비치는 모습
    (
        "thlaspi",
        "a single thin branching stem of {color} {flower} with many small round flat seed pods like tiny coins, airy and light, no large leaves, the stem pointing straight up",
    ),
    (
        "eucalyptus_parvifolia",
        "a single thin stem of {flower} with many small round {color} leaves, each leaf smaller than a fingernail, spaced along the stem, the stem pointing straight up",
    ),
];

// 역할별 기본 모습
const MAIN_VIEW: &str = "a single {color} {flower} flower head seen from slightly above, fully open, no stem, no leaves";
const FILLER_VIEW: &str =
    "one small sprig of {color} {flower}: a cluster of small blossoms on thin branching stems";
const GREENERY_VIEW: &str =
    "a single stem of {flower} with {color} leaves, the stem pointing straight up";

// 모든 프롬프트 뒤에 붙는 조건. 크기·잘림·배경은 실험에서 문제가 됐던 부분이다
const COMMON: &str = "The subject is centered, fully visible and not cropped, \
    filling about 70% of the image, isolated on a pure plain white background with nothing else. \
    Realistic botanical product photo, soft even studio light, sharp focus, no shadow.";

/// 재료 한 장을 만드는 영어 프롬프트
pub fn build_prompt(spec: &AssetSpec) -> String {
    let view = VIEW_OVERRIDES
        .iter()
        .find(|(slug, _)| *slug == spec.flower_slug)
        .map(|(_, view)| *view)
        .unwrap_or(match spec.role {
            Role::Main => MAIN_VIEW,
            Role::Filler => FILLER_VIEW,
            Role::Greenery => GREENERY_VIEW,
        })
        .replace("{color}", &spec.color_en)
        .replace("{flower}", &spec.flower_en);

    // 주인공 꽃은 가운데까지 같은 색이어야 한다 (크림 장미 가운데가 살구색으로 나왔다)
    let uniform = if spec.role == Role::Main {
        format!(
            " The petals are a uniform {} color all over, including the center.",
            spec.color_en
        )
    } else {
        String::new()
    };

    format!(
        "Replace the white canvas with a photo of {view}. The color is {} ({}).{uniform} {COMMON}",
        spec.color_en, spec.hex
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(
        flower_slug: &str,
        flower_en: &str,
        role: Role,
        color_en: &str,
        hex: &str,
    ) -> AssetSpec {
        AssetSpec {
            flower_slug: flower_slug.into(),
            flower_en: flower_en.into(),
            role,
            color_slug: color_en.replace(' ', "_"),
            color_en: color_en.into(),
            hex: hex.into(),
        }
    }

    #[test]
    fn main_flower_is_a_head_seen_from_above_in_one_uniform_color() {
        let p = build_prompt(&spec("rose", "rose", Role::Main, "cream", "#F3E6C8"));
        for expected in [
            "single cream rose flower head",
            "#F3E6C8",
            "seen from slightly above",
            "no stem",
            // 지난 실험에서 크림 장미 가운데가 살구색으로 나와서 넣었다
            "uniform cream color all over, including the center",
        ] {
            assert!(p.contains(expected), "{expected:?} 없음: {p}");
        }
    }

    #[test]
    fn every_prompt_asks_for_a_whole_subject_on_plain_white() {
        // 지난 실험에서 튤립이 화면을 꽉 채워 줄기가 잘렸다
        for role in [Role::Main, Role::Filler, Role::Greenery] {
            let p = build_prompt(&spec("x", "x", role, "red", "#C8102E"));
            for expected in ["pure plain white background", "fully visible", "about 70%"] {
                assert!(p.contains(expected), "{role:?}: {expected:?} 없음: {p}");
            }
        }
    }

    #[test]
    fn tulip_uses_its_own_front_view_instead_of_a_head_from_above() {
        let p = build_prompt(&spec("tulip", "tulip", Role::Main, "yellow", "#F6D13A"));
        assert!(p.contains("cup shape"), "{p}");
        assert!(p.contains("yellow tulip"), "{p}");
        assert!(!p.contains("seen from slightly above"), "{p}");
    }

    #[test]
    fn filler_is_a_small_sprig() {
        let p = build_prompt(&spec(
            "gypsophila",
            "baby's breath",
            Role::Filler,
            "white",
            "#F7F4EE",
        ));
        assert!(p.contains("small sprig of white baby's breath"), "{p}");
        assert!(p.contains("thin branching stems"), "{p}");
    }

    #[test]
    fn greenery_is_a_single_upright_stem_with_colored_leaves() {
        let p = build_prompt(&spec(
            "eucalyptus",
            "eucalyptus",
            Role::Greenery,
            "sage green",
            "#9DB4A0",
        ));
        assert!(p.contains("single stem of eucalyptus"), "{p}");
        assert!(p.contains("sage green leaves"), "{p}");
        assert!(p.contains("pointing straight up"), "{p}");
    }

    #[test]
    fn ruscus_has_flat_oval_leaves_instead_of_fern_like_ones() {
        // 첫 일괄 생성에서 루스커스가 고사리처럼 잘게 갈라진 잎으로 나왔다.
        // 다시 만든 재료도 잎이 촘촘히 마주 붙어 있어서 사진화하면 고사리가 됐다(Phase 4-3)
        // → 넓은 잎 몇 장이 서로 떨어져 붙은 모습으로
        let p = build_prompt(&spec(
            "ruscus",
            "ruscus",
            Role::Greenery,
            "deep green",
            "#3E6B3A",
        ));
        for expected in [
            "single stem of Italian ruscus",
            "deep green",
            "a few broad flat oval leaves",
            "spaced far apart",
            "not feathery, not fern-like",
            "pointing straight up",
        ] {
            assert!(p.contains(expected), "{expected:?} 없음: {p}");
        }
    }

    #[test]
    fn airy_greens_are_thin_and_light_not_big_leaves() {
        // 초록 소재 개선: 잎이 크면 "잎 다발"처럼 보여서, 새 잎은 가늘고 가벼운 모습으로 만든다
        let cases = [
            (
                "thlaspi",
                "thlaspi",
                "light green",
                &[
                    "thin branching stem",
                    "small round flat seed pods",
                    "no large leaves",
                ][..],
            ),
            (
                "eucalyptus_parvifolia",
                "small-leaf eucalyptus",
                "blue-green",
                &[
                    "thin stem",
                    "small round blue-green leaves",
                    "smaller than a fingernail",
                ][..],
            ),
        ];
        for (slug, name, color, expected) in cases {
            let p = build_prompt(&spec(slug, name, Role::Greenery, color, "#8FAAA0"));
            for e in expected {
                assert!(p.contains(e), "{slug}: {e:?} 없음: {p}");
            }
            assert!(p.contains("pointing straight up"), "{slug}: {p}");
        }
    }

    #[test]
    fn non_green_textures_are_described_by_shape_not_by_name() {
        // "bunny tail grass"라는 이름만 주면 진짜 토끼 모양이 나왔다(Phase 10 실험)
        let lagurus = build_prompt(&spec(
            "lagurus",
            "bunny tail grass",
            Role::Greenery,
            "cream",
            "#EEE0C0",
        ));
        assert!(
            lagurus.contains("soft fluffy oval cream grass seed head"),
            "{lagurus}"
        );
        assert!(lagurus.contains("no ears, no animal"), "{lagurus}");
        let pampas = build_prompt(&spec(
            "pampas",
            "pampas grass",
            Role::Greenery,
            "beige",
            "#D9C7A7",
        ));
        assert!(
            pampas.contains("one soft feathery plume, no leaves"),
            "{pampas}"
        );
    }

    #[test]
    fn overrides_only_name_flowers_in_the_seed() {
        // 오타로 존재하지 않는 꽃을 적으면 조용히 무시되므로 시드 CSV와 대조한다
        let csv = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../db/seed/flowers.csv"
        ))
        .unwrap();
        let slugs: Vec<&str> = csv
            .lines()
            .skip(1)
            .filter_map(|l| l.split(',').next())
            .collect();
        for (slug, view) in VIEW_OVERRIDES {
            assert!(slugs.contains(slug), "시드에 없는 꽃: {slug}");
            assert!(
                view.contains("{color}") && view.contains("{flower}"),
                "{slug}: 자리표시자 없음"
            );
        }
        assert!(!VIEW_OVERRIDES.is_empty());
    }
}

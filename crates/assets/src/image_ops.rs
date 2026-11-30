//! 재료 이미지 다듬기: 투명 여백 잘라내기, 크기 줄이기, 대표 색 측정.

use image::{RgbaImage, imageops};

/// 알파가 이 값보다 크면 "꽃이 있는 픽셀"로 본다. 배경 제거가 남긴 아주 옅은 얼룩은 무시한다
pub const ALPHA_THRESHOLD: u8 = 8;
/// 잘라낸 꽃 둘레에 남길 투명 여백(px). 가장자리의 부드러운 경계가 잘리지 않게 한다
pub const TRIM_PADDING: u32 = 4;
/// 재료 이미지의 긴 변 최대 길이(px). 밑그림(800px 안팎)에서 꽃 하나가 이보다 크게 그려질 일은 없다
pub const MAX_SIDE: u32 = 512;

/// 꽃이 있는 영역만 남기고(둘레 여백 TRIM_PADDING) 긴 변이 `max_side`보다 크면 비율을 지켜 줄인다.
/// 작은 이미지는 키우지 않는다. 꽃이 하나도 없으면(전부 투명) None.
pub fn trim_to_alpha(image: &RgbaImage, max_side: u32) -> Option<RgbaImage> {
    // 꽃이 있는 픽셀들을 감싸는 사각형 (왼쪽, 위, 오른쪽, 아래)
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] > ALPHA_THRESHOLD {
            bounds = Some(match bounds {
                None => (x, y, x, y),
                Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
            });
        }
    }
    // ?: 꽃이 하나도 없으면(None) 바로 None을 돌려준다
    let (left, top, right, bottom) = bounds?;

    // 여백을 두되 이미지 밖으로 나가지 않게
    let x0 = left.saturating_sub(TRIM_PADDING);
    let y0 = top.saturating_sub(TRIM_PADDING);
    let x1 = (right + 1 + TRIM_PADDING).min(image.width());
    let y1 = (bottom + 1 + TRIM_PADDING).min(image.height());
    let cropped = imageops::crop_imm(image, x0, y0, x1 - x0, y1 - y0).to_image();

    let longest = cropped.width().max(cropped.height());
    if longest <= max_side {
        return Some(cropped);
    }
    let scale = f64::from(max_side) / f64::from(longest);
    let size = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    // Lanczos3: 줄일 때 꽃잎 가장자리가 계단지지 않는 고품질 필터
    Some(imageops::resize(
        &cropped,
        size(cropped.width()),
        size(cropped.height()),
        imageops::FilterType::Lanczos3,
    ))
}

/// 사람 눈의 색 차이에 가까운 Lab 색공간의 색. l = 밝기(0~100), a = 초록↔빨강, b = 파랑↔노랑
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lab {
    pub l: f64,
    pub a: f64,
    pub b: f64,
}

/// 대표 색을 잴 때 이보다 불투명한 픽셀만 쓴다 (가장자리의 반투명 픽셀은 배경색이 섞여 있다)
pub const OPAQUE_THRESHOLD: u8 = 200;

/// "#F4C2CF" → (244, 194, 207). 형식이 틀리면 None
pub fn parse_hex(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    // 두 글자씩 16진수로 읽는다
    let channel = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// sRGB(0~255) → Lab (D65 백색 기준)
pub fn srgb_to_lab(rgb: [u8; 3]) -> Lab {
    // 1) 화면 값(감마 적용)을 빛의 세기(선형)로
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(rgb[0]), linear(rgb[1]), linear(rgb[2]));
    // 2) 선형 RGB → XYZ (sRGB 표준 행렬), D65 백색으로 나눈다
    let x = (0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b) / 0.950_47;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
    let z = (0.019_333_9 * r + 0.119_192_0 * g + 0.950_304_1 * b) / 1.088_83;
    // 3) XYZ → Lab
    let f = |t: f64| {
        if t > 0.008_856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    Lab {
        l: 116.0 * fy - 16.0,
        a: 500.0 * (fx - fy),
        b: 200.0 * (fy - fz),
    }
}

/// 두 색의 차이 ΔE (CIE76: Lab 공간의 거리). 약 2 이하는 사람이 거의 구분하지 못한다
pub fn color_distance(x: Lab, y: Lab) -> f64 {
    ((x.l - y.l).powi(2) + (x.a - y.a).powi(2) + (x.b - y.b).powi(2)).sqrt()
}

/// 재료의 대표 색: 불투명한 픽셀들의 Lab 값을 성분별 중앙값으로 고른다.
/// 평균 대신 중앙값이라 안개꽃의 가는 초록 줄기처럼 적은 부분에 끌려가지 않는다.
/// 불투명한 픽셀이 없으면 None
pub fn dominant_color(image: &RgbaImage) -> Option<Lab> {
    let colors: Vec<Lab> = image
        .pixels()
        .filter(|p| p[3] > OPAQUE_THRESHOLD)
        .map(|p| srgb_to_lab([p[0], p[1], p[2]]))
        .collect();
    if colors.is_empty() {
        return None;
    }
    Some(Lab {
        l: median(colors.iter().map(|c| c.l).collect()),
        a: median(colors.iter().map(|c| c.a).collect()),
        b: median(colors.iter().map(|c| c.b).collect()),
    })
}

// 중앙값. 개수가 짝수면 가운데 두 값의 평균
fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) / 2.0
    } else {
        values[mid]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const CLEAR: Rgba<u8> = Rgba([255, 255, 255, 0]);
    const RED: Rgba<u8> = Rgba([200, 16, 46, 255]);

    // w×h 투명 캔버스에 (x, y)부터 cw×ch 크기의 빨간 사각형을 그린다
    fn canvas_with_block(w: u32, h: u32, x: u32, y: u32, cw: u32, ch: u32) -> RgbaImage {
        // from_fn: 좌표마다 색을 정하는 클로저로 이미지를 만든다
        RgbaImage::from_fn(w, h, |px, py| {
            if (x..x + cw).contains(&px) && (y..y + ch).contains(&py) {
                RED
            } else {
                CLEAR
            }
        })
    }

    #[test]
    fn crops_to_the_flower_with_padding() {
        let image = canvas_with_block(100, 100, 30, 40, 10, 20);
        let trimmed = trim_to_alpha(&image, MAX_SIDE).unwrap();
        assert_eq!(
            trimmed.dimensions(),
            (10 + 2 * TRIM_PADDING, 20 + 2 * TRIM_PADDING)
        );
        // 여백 바로 안쪽이 꽃의 왼쪽 위 모서리
        assert_eq!(*trimmed.get_pixel(TRIM_PADDING, TRIM_PADDING), RED);
        assert_eq!(trimmed.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn ignores_faint_leftovers_from_background_removal() {
        let mut image = canvas_with_block(100, 100, 30, 40, 10, 20);
        // 구석에 거의 투명한 얼룩
        image.put_pixel(2, 2, Rgba([255, 255, 255, ALPHA_THRESHOLD]));
        let trimmed = trim_to_alpha(&image, MAX_SIDE).unwrap();
        assert_eq!(trimmed.dimensions(), (18, 28));
    }

    #[test]
    fn padding_stops_at_the_image_edge() {
        // 꽃이 왼쪽 위 모서리에 붙어 있으면 그쪽 여백은 없다
        let image = canvas_with_block(50, 50, 0, 0, 10, 10);
        let trimmed = trim_to_alpha(&image, MAX_SIDE).unwrap();
        assert_eq!(trimmed.dimensions(), (10 + TRIM_PADDING, 10 + TRIM_PADDING));
    }

    #[test]
    fn large_flowers_shrink_to_max_side_keeping_aspect() {
        // 여백 포함 1008×508 → 긴 변 512: 512×258
        let image = canvas_with_block(1100, 600, 50, 50, 1000, 500);
        let trimmed = trim_to_alpha(&image, 512).unwrap();
        assert_eq!(trimmed.width(), 512);
        assert!(
            (257..=259).contains(&trimmed.height()),
            "{:?}",
            trimmed.dimensions()
        );
    }

    #[test]
    fn small_flowers_are_not_enlarged() {
        let image = canvas_with_block(100, 100, 10, 10, 30, 30);
        assert_eq!(trim_to_alpha(&image, 512).unwrap().dimensions(), (38, 38));
    }

    #[test]
    fn fully_transparent_image_has_nothing_to_keep() {
        let image = RgbaImage::from_pixel(64, 64, CLEAR);
        assert_eq!(trim_to_alpha(&image, MAX_SIDE), None);
    }

    // ---- 색 검사 ----

    fn assert_lab(actual: Lab, (l, a, b): (f64, f64, f64)) {
        let close = |x: f64, y: f64| (x - y).abs() < 0.05;
        assert!(
            close(actual.l, l) && close(actual.a, a) && close(actual.b, b),
            "{actual:?} != ({l}, {a}, {b})"
        );
    }

    #[test]
    fn parses_hex_colors() {
        assert_eq!(parse_hex("#F4C2CF"), Some([244, 194, 207]));
        assert_eq!(parse_hex("#000000"), Some([0, 0, 0]));
        for bad in ["F4C2CF", "#F4C2C", "#F4C2CF0", "#GGGGGG", ""] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn converts_reference_colors_to_lab() {
        // 널리 쓰이는 참조값 (D65)
        assert_lab(srgb_to_lab([255, 255, 255]), (100.0, 0.0, 0.0));
        assert_lab(srgb_to_lab([0, 0, 0]), (0.0, 0.0, 0.0));
        assert_lab(srgb_to_lab([255, 0, 0]), (53.24, 80.09, 67.20));
        assert_lab(srgb_to_lab([0, 0, 255]), (32.30, 79.19, -107.86));
    }

    #[test]
    fn distance_is_zero_for_the_same_color_and_100_between_black_and_white() {
        let pink = srgb_to_lab([244, 194, 207]);
        assert!(color_distance(pink, pink).abs() < 1e-9);
        let d = color_distance(srgb_to_lab([0, 0, 0]), srgb_to_lab([255, 255, 255]));
        assert!((d - 100.0).abs() < 0.05, "{d}");
    }

    #[test]
    fn dominant_color_follows_the_majority_not_thin_stems() {
        // 분홍 꽃 90% + 초록 줄기 10%
        let pink = Rgba([244, 194, 207, 255]);
        let green = Rgba([60, 120, 50, 255]);
        let image = RgbaImage::from_fn(10, 10, |x, _| if x == 0 { green } else { pink });
        let d = color_distance(
            dominant_color(&image).unwrap(),
            srgb_to_lab([244, 194, 207]),
        );
        assert!(d < 1.0, "ΔE {d}");
    }

    #[test]
    fn dominant_color_ignores_half_transparent_edges() {
        // 가장자리(반투명)는 검정, 안쪽(불투명)은 분홍
        let image = RgbaImage::from_fn(10, 10, |x, y| {
            if x == 0 || y == 0 || x == 9 || y == 9 {
                Rgba([0, 0, 0, OPAQUE_THRESHOLD])
            } else {
                Rgba([244, 194, 207, 255])
            }
        });
        let d = color_distance(
            dominant_color(&image).unwrap(),
            srgb_to_lab([244, 194, 207]),
        );
        assert!(d < 1.0, "ΔE {d}");
    }

    #[test]
    fn no_dominant_color_without_opaque_pixels() {
        assert_eq!(dominant_color(&RgbaImage::from_pixel(8, 8, CLEAR)), None);
    }
}

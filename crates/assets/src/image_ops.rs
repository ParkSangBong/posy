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
}

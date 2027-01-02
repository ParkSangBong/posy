//! ComfyUI가 준 PNG 사진을 JPEG로 바꾼다. 사진은 PNG로 1MB가 넘지만 JPEG(품질 85)면 몇 분의 1이라
//! 올리는 시간, DB 용량, 휴대폰이 받는 양이 모두 준다. 눈으로는 차이가 거의 없다.

use image::codecs::jpeg::JpegEncoder;
use image::{ImageError, ImageFormat, RgbImage, imageops};

/// JPEG 품질(1~100). 85는 크기와 화질의 흔한 절충점이다
pub const JPEG_QUALITY: u8 = 85;

/// 빨강, 초록, 파랑이 모두 이보다 어두우면 검은 점으로 본다
const BLACK: u8 = 40;
/// 테두리 안쪽의 흐린 줄까지 변마다 이만큼 더 자른다(px)
const SOFT_PX: u32 = 2;

/// PNG를 JPEG로 바꾼다. PNG가 아니거나 깨졌으면 Err
pub fn png_to_jpeg(png: &[u8]) -> Result<Vec<u8>, ImageError> {
    // `?`: Err면 여기서 바로 Err를 돌려주고 함수를 끝낸다(TS에서 throw를 위로 넘기는 것과 비슷)
    let image = image::load_from_memory_with_format(png, ImageFormat::Png)?;
    // JPEG는 투명 채널을 담지 못해서 RGB로 바꾼다(투명한 부분은 버려진다. ComfyUI 사진은 원래 불투명하다)
    let rgb = without_film_border(image.to_rgb8());
    let mut jpeg = Vec::new();
    // &mut jpeg: 인코더에 벡터를 "고칠 수 있게" 빌려준다. 인코딩이 끝나면 빌림이 끝나 다시 jpeg를 쓸 수 있다
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode_image(&rgb)?;
    Ok(jpeg)
}

/// 네 변이 모두 검으면 사진 둘레에 그려진 필름 테두리로 보고 잘라 낸다. 글에 필름 이름을 적으니 200장에 한 장쯤 그려졌고,
/// 글을 고쳐도 그대로였다(ADR-0027). 검은 포장지가 몇 변에만 닿은 사진은 그대로 둔다
fn without_film_border(photo: RgbImage) -> RgbImage {
    let (width, height) = photo.dimensions();
    let is_black = |x, y| photo.get_pixel(x, y).0.iter().all(|&c| c < BLACK);
    // 한 줄의 10분의 9가 검으면 테두리의 줄이다. 테두리에 필름의 눈금이 조금 그려지기도 한다
    let column = |x| (0..height).filter(|&y| is_black(x, y)).count() * 10 >= height as usize * 9;
    let row = |y| (0..width).filter(|&x| is_black(x, y)).count() * 10 >= width as usize * 9;

    // 변마다 바깥에서부터 검은 줄이 몇 개 이어지는지 센다.
    // take_while: 조건이 맞는 동안만 꺼낸다. 처음 어긋난 줄에서 멈춘다
    let most = width.min(height) / 10;
    let border = [
        (0..most).take_while(|&n| column(n)).count(),
        (0..most).take_while(|&n| row(n)).count(),
        (0..most).take_while(|&n| column(width - 1 - n)).count(),
        (0..most).take_while(|&n| row(height - 1 - n)).count(),
    ];
    if border.contains(&0) {
        return photo;
    }
    let [left, top, right, bottom] = border.map(|n| n as u32 + SOFT_PX);
    // crop_imm: 사진을 복사하지 않고 그 안의 네모만 가리킨다. to_image가 그 네모를 새 사진으로 만든다
    imageops::crop_imm(
        &photo,
        left,
        top,
        width - left - right,
        height - top - bottom,
    )
    .to_image()
}

/// 테스트용 작은 PNG. 다른 모듈의 테스트(가짜 ComfyUI)도 쓴다
#[cfg(test)]
pub fn test_png(width: u32, height: u32) -> Vec<u8> {
    use image::{ImageFormat, RgbImage};
    use std::io::Cursor;
    let mut out = Cursor::new(Vec::new());
    RgbImage::from_fn(width, height, |x, y| image::Rgb([x as u8, y as u8, 128]))
        .write_to(&mut out, ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgb, RgbaImage};
    use std::io::Cursor;

    const JPEG_SIGNATURE: &[u8] = &[0xff, 0xd8, 0xff];

    // 네 변에 검은 테두리가 있는 사진. 테두리의 두께는 [왼쪽, 위, 오른쪽, 아래]
    fn framed([left, top, right, bottom]: [u32; 4]) -> RgbImage {
        let (width, height) = (80, 100);
        RgbImage::from_fn(width, height, |x, y| {
            let (across, down) = (left..width - right, top..height - bottom);
            let inside = across.contains(&x) && down.contains(&y);
            Rgb(if inside { [200, 190, 180] } else { [3, 1, 0] })
        })
    }

    #[test]
    fn a_black_film_border_is_cut_off() {
        // 글에 필름 이름을 적으니 사진 둘레에 필름 한 칸의 검은 테두리가 그려지는 일이 드물게 있었다
        let mut photo = framed([2, 4, 1, 3]);
        // 테두리에는 필름의 눈금 같은 밝은 점이 조금 있다
        photo.put_pixel(0, 50, Rgb([220, 160, 90]));
        let cut = without_film_border(photo);
        // 테두리 바로 안쪽의 흐린 줄까지 변마다 2px씩 더 자른다
        assert_eq!(cut.dimensions(), (80 - 3 - 4, 100 - 7 - 4));
        assert!(cut.pixels().all(|p| p.0 == [200, 190, 180]));
    }

    #[test]
    fn a_photo_is_left_alone_unless_all_four_sides_are_black() {
        // 검은 포장지나 어두운 구석이 몇 변에 닿은 사진은 테두리가 아니다
        for sides in [[0, 0, 0, 0], [5, 0, 0, 0], [3, 3, 3, 0]] {
            let photo = framed(sides);
            assert_eq!(without_film_border(photo.clone()), photo, "{sides:?}");
        }
    }

    #[test]
    fn a_black_photo_does_not_disappear() {
        // 모두 검으면 어디까지가 테두리인지 알 수 없다. 많아야 한 변의 10분의 1까지만 자른다
        let cut = without_film_border(RgbImage::new(80, 100));
        assert_eq!(cut.dimensions(), (80 - 20, 100 - 20));
    }

    #[test]
    fn the_border_is_cut_before_the_photo_is_saved() {
        let mut png = Cursor::new(Vec::new());
        framed([4, 4, 4, 4])
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let jpeg = png_to_jpeg(&png.into_inner()).unwrap();
        let saved = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).unwrap();
        assert_eq!((saved.width(), saved.height()), (80 - 12, 100 - 12));
    }

    #[test]
    fn a_png_becomes_a_jpeg_of_the_same_size() {
        let jpeg = png_to_jpeg(&test_png(40, 30)).unwrap();
        assert!(jpeg.starts_with(JPEG_SIGNATURE));
        let back = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).unwrap();
        assert_eq!((back.width(), back.height()), (40, 30));
    }

    #[test]
    fn a_png_with_transparency_becomes_a_jpeg_too() {
        // JPEG에는 투명 채널이 없다. 그대로 넘기면 인코더가 거절한다
        let mut out = Cursor::new(Vec::new());
        RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 100]))
            .write_to(&mut out, ImageFormat::Png)
            .unwrap();
        let jpeg = png_to_jpeg(&out.into_inner()).unwrap();
        assert!(jpeg.starts_with(JPEG_SIGNATURE));
    }

    #[test]
    fn something_that_is_not_a_png_is_an_error() {
        let cases: [(&[u8], &str); 3] = [
            (b"", "빈 바이트"),
            (b"GIF89a....", "GIF"),
            (
                &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 1, 2],
                "잘린 PNG",
            ),
        ];
        for (bytes, case) in cases {
            assert!(png_to_jpeg(bytes).is_err(), "{case}");
        }
    }
}

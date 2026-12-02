//! ComfyUI가 준 PNG 사진을 JPEG로 바꾼다. 사진은 PNG로 1MB가 넘지만 JPEG(품질 85)면 몇 분의 1이라
//! 올리는 시간, DB 용량, 휴대폰이 받는 양이 모두 준다. 눈으로는 차이가 거의 없다.

use image::codecs::jpeg::JpegEncoder;
use image::{ImageError, ImageFormat};

/// JPEG 품질(1~100). 85는 크기와 화질의 흔한 절충점이다
pub const JPEG_QUALITY: u8 = 85;

/// PNG를 JPEG로 바꾼다. PNG가 아니거나 깨졌으면 Err
pub fn png_to_jpeg(png: &[u8]) -> Result<Vec<u8>, ImageError> {
    // `?`: Err면 여기서 바로 Err를 돌려주고 함수를 끝낸다(TS에서 throw를 위로 넘기는 것과 비슷)
    let image = image::load_from_memory_with_format(png, ImageFormat::Png)?;
    // JPEG는 투명 채널을 담지 못해서 RGB로 바꾼다(투명한 부분은 버려진다. ComfyUI 사진은 원래 불투명하다)
    let rgb = image.to_rgb8();
    let mut jpeg = Vec::new();
    // &mut jpeg: 인코더에 벡터를 "고칠 수 있게" 빌려준다. 인코딩이 끝나면 빌림이 끝나 다시 jpeg를 쓸 수 있다
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode_image(&rgb)?;
    Ok(jpeg)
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
    use image::{ImageFormat, RgbaImage};
    use std::io::Cursor;

    const JPEG_SIGNATURE: &[u8] = &[0xff, 0xd8, 0xff];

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

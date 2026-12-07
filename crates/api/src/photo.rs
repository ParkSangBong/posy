//! 사진 다루기: 왼쪽 각도 사진을 좌우로 뒤집어 오른쪽 사진을 만든다 (ADR-0009).
//! AI에게 왼쪽·오른쪽을 따로 그리게 하면 두 장이 거의 같게 나와서, 오른쪽은 왼쪽의 거울상으로 둔다.

use image::codecs::jpeg::JpegEncoder;

/// 워커가 사진을 JPEG로 바꿀 때와 같은 품질
const JPEG_QUALITY: u8 = 85;

/// 사진(PNG·JPEG)을 좌우로 뒤집어 JPEG로 돌려준다. 읽을 수 없는 사진이면 에러
pub fn mirror_photo(photo: &[u8]) -> Result<Vec<u8>, image::ImageError> {
    // load_from_memory: 앞부분을 보고 형식을 알아내 읽는다. fliph: 좌우(horizontal)로 뒤집은 새 이미지
    let flipped = image::load_from_memory(photo)?.fliph().to_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode_image(&flipped)?;
    Ok(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::red_blue_png;
    use crate::worker::photo_type;

    #[test]
    fn mirroring_swaps_left_and_right() {
        let out = mirror_photo(&red_blue_png()).unwrap();
        assert_eq!(photo_type(&out), Some("image/jpeg"));
        let image = image::load_from_memory(&out).unwrap().to_rgb8();
        assert_eq!(image.dimensions(), (16, 8));
        // JPEG는 색이 조금 번지니 가장자리에서 떨어진 곳을 본다
        let [r, _, b] = image.get_pixel(2, 4).0;
        assert!(b > 200 && r < 60, "왼쪽이 파랑이어야: {r} {b}");
        let [r, _, b] = image.get_pixel(13, 4).0;
        assert!(r > 200 && b < 60, "오른쪽이 빨강이어야: {r} {b}");
    }

    #[test]
    fn a_photo_that_cannot_be_read_is_an_error() {
        // PNG 서명만 있고 내용은 없다 (photo_type은 통과한다)
        let fake = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 1, 2, 3];
        assert!(mirror_photo(&fake).is_err());
    }
}

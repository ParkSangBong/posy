//! 저장용 AI 사진: 사진 오른쪽 아래에 "posy · AI 생성" 글자 그림을 얹고,
//! PNG 안에 "AI로 만든 이미지"라는 표시(XMP 메타데이터)를 넣는다. (AI 기본법의 결과물 표시)
//! 서버에는 한글 글꼴이 없어서 글자는 미리 그린 그림(ai-label.png, scripts/ai-label.swift)을 쓴다.

use crate::assets::RenderError;
use crate::png::svg_to_png;

/// 미리 그린 "posy · AI 생성" 글자 그림 (투명 PNG)
pub const AI_LABEL_PNG: &[u8] = include_bytes!("../ai-label.png");

/// PNG·JPEG 머리말에서 (너비, 높이)를 읽는다. 둘 다 아니면 None
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    // `?`: Option이 None이면 그 자리에서 None을 돌려주고 빠져나간다(에러의 `?`와 같은 모양)
    let be16 = |i: usize| -> Option<u32> {
        Some(u16::from_be_bytes(bytes.get(i..i + 2)?.try_into().ok()?) as u32)
    };
    let be32 = |i: usize| -> Option<u32> {
        Some(u32::from_be_bytes(bytes.get(i..i + 4)?.try_into().ok()?))
    };

    // PNG: 서명 8바이트 뒤 첫 조각(IHDR)에 너비·높이가 있다
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be32(16)?, be32(20)?));
    }
    // JPEG: 표시(FF xx)와 길이로 이어진 구획을 따라가다 크기 구획(SOF)을 찾는다
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2;
    loop {
        if *bytes.get(i)? != 0xFF {
            return None;
        }
        let marker = *bytes.get(i + 1)?;
        match marker {
            0xFF => i += 1, // 채움 바이트
            // SOF0~SOF15 (DHT C4, JPG C8, DAC CC는 아니다): [길이 2][정밀도 1][높이 2][너비 2]
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                return Some((be16(i + 7)?, be16(i + 5)?));
            }
            // 이미지 끝, 압축 데이터 시작: 그 전에 SOF가 없었다
            0xD9 | 0xDA => return None,
            // 길이가 없는 표시
            0x01 | 0xD0..=0xD7 => i += 2,
            _ => i += 2 + be16(i + 2)? as usize,
        }
    }
}

/// 사진 오른쪽 아래에 글자 그림을 얹은 PNG. 글자 그림 너비는 사진 너비의 20%
pub fn label_photo(photo: &[u8], label: &[u8]) -> Result<Vec<u8>, RenderError> {
    use base64::Engine;
    let not_image = |what: &str| RenderError::Svg {
        reason: format!("{what} 크기를 읽지 못했다"),
    };
    let (w, h) = image_size(photo).ok_or_else(|| not_image("사진"))?;
    let (lw0, lh0) = image_size(label).ok_or_else(|| not_image("글자 그림"))?;
    let mime = if photo.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else {
        "image/png"
    };

    // 글자 그림은 사진 너비의 20%, 오른쪽·아래 여백은 2%. 비율은 그대로 둔다
    let (w, h) = (f64::from(w), f64::from(h));
    let lw = w * 0.2;
    let lh = lw * f64::from(lh0) / f64::from(lw0);
    let margin = w * 0.02;
    let (x, y) = (w - margin - lw, h - margin - lh);

    let b64 = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><image x="0" y="0" width="{w}" height="{h}" preserveAspectRatio="none" xlink:href="data:{mime};base64,{photo}"/><image x="{x}" y="{y}" width="{lw}" height="{lh}" preserveAspectRatio="none" xlink:href="data:image/png;base64,{label}"/></svg>"#,
        photo = b64(photo),
        label = b64(label),
    );
    Ok(with_ai_metadata(svg_to_png(&svg)?))
}

/// PNG에 "AI로 만든 이미지" XMP(IPTC DigitalSourceType = trainedAlgorithmicMedia)를 넣는다
pub fn with_ai_metadata(png: Vec<u8>) -> Vec<u8> {
    const XMP: &str = concat!(
        "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>",
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\" xmlns:Iptc4xmpExt=\"http://iptc.org/std/Iptc4xmpExt/2008-02-29/\" ",
        "xmlns:photoshop=\"http://ns.adobe.com/photoshop/1.0/\" ",
        "Iptc4xmpExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia\" ",
        "photoshop:Credit=\"posy · AI 생성\"/></rdf:RDF></x:xmpmeta><?xpacket end=\"r\"?>",
    );
    // iTXt 조각 내용: 키워드\0 + 압축 안 함(0, 0) + 언어\0 + 번역 키워드\0 + 본문
    let mut body = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
    body.extend_from_slice(XMP.as_bytes());
    let mut chunk = (body.len() as u32).to_be_bytes().to_vec();
    chunk.extend_from_slice(b"iTXt");
    chunk.extend_from_slice(&body);
    let crc = crc32(&chunk[4..]);
    chunk.extend_from_slice(&crc.to_be_bytes());

    // 서명(8) + IHDR 조각(길이 4 + 종류 4 + 내용 13 + CRC 4) 바로 뒤에 끼운다
    let at = 8 + 4 + 4 + 13 + 4;
    let mut out = png;
    out.splice(at..at, chunk);
    out
}

/// PNG 조각 끝에 붙는 CRC-32 (PNG 규격의 다항식)
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            // 맨 아래 비트가 1이면 다항식(0xEDB88320, 비트를 뒤집은 모양)과 XOR
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::tiny_skia::{Color, Pixmap};

    // 40×30 JPEG 사진 (실제 AI 사진을 줄인 것)
    const JPEG: &[u8] = include_bytes!("../tests/fixtures/photo-40x30.jpg");

    // 한 가지 색으로 꽉 찬 PNG
    fn solid_png(w: u32, h: u32, color: Color) -> Vec<u8> {
        let mut pixmap = Pixmap::new(w, h).unwrap();
        pixmap.fill(color);
        pixmap.encode_png().unwrap()
    }

    // PNG를 (종류, 내용) 조각 목록으로 나누고, 조각마다 CRC가 맞는지도 돌려준다
    fn chunks(png: &[u8]) -> Vec<(String, Vec<u8>, bool)> {
        let mut out = Vec::new();
        let mut i = 8;
        while i < png.len() {
            let n = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
            let kind = String::from_utf8(png[i + 4..i + 8].to_vec()).unwrap();
            let body = png[i + 8..i + 8 + n].to_vec();
            let crc = u32::from_be_bytes(png[i + 8 + n..i + 12 + n].try_into().unwrap());
            out.push((kind, body, crc == crc32(&png[i + 4..i + 8 + n])));
            i += 12 + n;
        }
        out
    }

    #[test]
    fn image_size_reads_png_and_jpeg_headers() {
        let png = solid_png(7, 5, Color::WHITE);
        assert_eq!(image_size(&png), Some((7, 5)));
        assert_eq!(image_size(JPEG), Some((40, 30)));
        assert_eq!(image_size(AI_LABEL_PNG), Some((339, 76)));
    }

    #[test]
    fn image_size_is_none_for_other_bytes() {
        assert_eq!(image_size(b""), None);
        assert_eq!(image_size(b"not an image at all"), None);
        // JPEG 시작만 있고 크기 정보(SOF)가 없다
        assert_eq!(image_size(&[0xFF, 0xD8, 0xFF, 0xD9]), None);
    }

    #[test]
    fn labeled_photo_keeps_the_photo_size() {
        let photo = solid_png(400, 300, Color::WHITE);
        let out = label_photo(&photo, AI_LABEL_PNG).unwrap();
        assert_eq!(image_size(&out), Some((400, 300)));
        assert_eq!(
            image_size(&label_photo(JPEG, AI_LABEL_PNG).unwrap()),
            Some((40, 30))
        );
    }

    #[test]
    fn label_sits_at_the_bottom_right_and_the_rest_is_untouched() {
        // 흰 사진 + 빨간 글자 그림(100×20): 사진 400 → 글자 그림 80×16, 오른쪽·아래 여백 8
        let photo = solid_png(400, 300, Color::WHITE);
        let label = solid_png(100, 20, Color::from_rgba8(255, 0, 0, 255));
        let pixmap = Pixmap::decode_png(&label_photo(&photo, &label).unwrap()).unwrap();
        let rgb = |x, y| {
            let p = pixmap.pixel(x, y).unwrap();
            (p.red(), p.green(), p.blue())
        };
        // 글자 그림 한가운데: (400-8-40, 300-8-8)
        assert_eq!(rgb(352, 284), (255, 0, 0));
        // 왼쪽 위, 가운데, 글자 그림 바로 위는 그대로 흰색
        assert_eq!(rgb(5, 5), (255, 255, 255));
        assert_eq!(rgb(200, 150), (255, 255, 255));
        assert_eq!(rgb(352, 270), (255, 255, 255));
    }

    #[test]
    fn labeling_something_that_is_not_an_image_is_an_error() {
        let err = label_photo(b"not an image", AI_LABEL_PNG).unwrap_err();
        assert!(matches!(err, RenderError::Svg { .. }), "{err:?}");
    }

    #[test]
    fn labeled_photo_says_it_was_made_by_ai() {
        let out = label_photo(JPEG, AI_LABEL_PNG).unwrap();
        let xmp = chunks(&out)
            .into_iter()
            .find(|(kind, _, _)| kind == "iTXt")
            .expect("iTXt 조각이 있어야 한다");
        let text = String::from_utf8_lossy(&xmp.1);
        assert!(text.starts_with("XML:com.adobe.xmp"), "{text}");
        assert!(text.contains("trainedAlgorithmicMedia"), "{text}");
    }

    #[test]
    fn metadata_keeps_the_png_valid_and_the_pixels_the_same() {
        let png = solid_png(10, 10, Color::from_rgba8(10, 200, 30, 255));
        let out = with_ai_metadata(png.clone());
        assert!(chunks(&out).iter().all(|(_, _, crc_ok)| *crc_ok));
        assert_eq!(chunks(&out)[0].0, "IHDR");
        assert_eq!(chunks(&out).last().unwrap().0, "IEND");
        assert_eq!(
            Pixmap::decode_png(&out).unwrap().data(),
            Pixmap::decode_png(&png).unwrap().data()
        );
    }
}

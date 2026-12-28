//! SVG → PNG. resvg(순수 Rust SVG 렌더러)로 그린다. 같은 SVG면 항상 같은 바이트가 나온다.

use crate::assets::RenderError;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

/// SVG 글자 → PNG 바이트. 크기는 SVG의 width·height 그대로
pub fn svg_to_png(svg: &str) -> Result<Vec<u8>, RenderError> {
    // SVG 안의 이미지는 모두 base64로 들어 있어서 파일을 읽지 않는다. 글자도 쓰지 않으니 글꼴도 필요 없다
    let tree = Tree::from_str(svg, &Options::default()).map_err(|e| RenderError::Svg {
        reason: e.to_string(),
    })?;
    let size = tree.size().to_int_size();
    let mut pixmap = Pixmap::new(size.width(), size.height()).ok_or(RenderError::Svg {
        reason: "크기가 0이다".to_string(),
    })?;
    resvg::render(&tree, Transform::default(), &mut pixmap.as_mut());
    // 메모리 위 픽셀을 PNG로 쓰는 일은 실패하지 않는다
    Ok(pixmap.encode_png().expect("PNG 인코딩"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{AssetImage, AssetLibrary};
    use crate::frame::{CANVAS_HEIGHT, CANVAS_WIDTH, Frame};
    use crate::svg::scene_svg;
    use bouquet_core::catalog::Role;
    use bouquet_core::input::Shape;
    use bouquet_core::layout::{PlacedFlower, Region, Scene};
    use resvg::tiny_skia::{Color, Pixmap};

    // 한 가지 색으로 꽉 찬 재료 이미지
    fn solid(r: u8, g: u8, b: u8) -> AssetImage {
        let mut pixmap = Pixmap::new(64, 64).unwrap();
        pixmap.fill(Color::from_rgba8(r, g, b, 255));
        AssetImage {
            png: pixmap.encode_png().unwrap(),
            width: 64,
            height: 64,
            lean_deg: 0.0,
        }
    }

    fn library() -> AssetLibrary {
        AssetLibrary::from_images(vec![
            ("rose", "red", vec![solid(220, 20, 40)]),
            ("rose", "blue", vec![solid(30, 60, 220)]),
        ])
    }

    fn rose(color: &str, x_mm: f64, y_mm: f64) -> PlacedFlower {
        PlacedFlower {
            flower: "rose".into(),
            color: color.into(),
            role: Role::Main,
            x_mm,
            y_mm,
            diameter_mm: 70.0,
            rotation_deg: 0.0,
        }
    }

    fn scene(flowers: Vec<PlacedFlower>) -> Scene {
        Scene {
            shape: Shape::Round,
            region: Region::Ellipse {
                rx: 100.0,
                ry: 100.0,
            },
            wrapping: "kraft".into(),
            flowers,
        }
    }

    // 장면 하나를 PNG로 그리고 다시 픽셀로 읽는다
    fn render(s: &Scene) -> (Vec<u8>, Pixmap) {
        let png = svg_to_png(&scene_svg(s, &library(), "#C8A27A").unwrap()).unwrap();
        let pixmap = Pixmap::decode_png(&png).unwrap();
        (png, pixmap)
    }

    // 장면 좌표(mm)에 있는 픽셀의 RGB
    fn rgb_at(s: &Scene, pixmap: &Pixmap, x_mm: f64, y_mm: f64) -> (u8, u8, u8) {
        let (x, y) = Frame::fit(s).to_px(x_mm, y_mm);
        let p = pixmap.pixel(x as u32, y as u32).unwrap();
        (p.red(), p.green(), p.blue())
    }

    // 이미지를 늘려 그릴 때 색이 1~2 정도 섞이므로 채널마다 조금은 봐준다
    fn looks_like(actual: (u8, u8, u8), expected: (u8, u8, u8)) -> bool {
        let near = |a: u8, b: u8| a.abs_diff(b) <= 4;
        near(actual.0, expected.0) && near(actual.1, expected.1) && near(actual.2, expected.2)
    }

    #[test]
    fn png_has_the_canvas_size() {
        let (_, pixmap) = render(&scene(vec![rose("red", 0.0, 0.0)]));
        assert_eq!(
            (pixmap.width(), pixmap.height()),
            (CANVAS_WIDTH, CANVAS_HEIGHT)
        );
    }

    #[test]
    fn same_svg_gives_the_same_bytes() {
        let s = scene(vec![rose("red", -30.0, 0.0), rose("blue", 30.0, 10.0)]);
        assert_eq!(render(&s).0, render(&s).0);
    }

    #[test]
    fn a_flower_appears_where_the_scene_put_it() {
        let s = scene(vec![rose("red", -60.0, 0.0), rose("blue", 60.0, 0.0)]);
        let (_, pixmap) = render(&s);
        let (left, right) = (
            rgb_at(&s, &pixmap, -60.0, 0.0),
            rgb_at(&s, &pixmap, 60.0, 0.0),
        );
        assert!(looks_like(left, (220, 20, 40)), "{left:?}");
        assert!(looks_like(right, (30, 60, 220)), "{right:?}");
    }

    #[test]
    fn later_flowers_cover_earlier_ones() {
        // 같은 자리에 빨강 다음 파랑 → 파랑이 보인다
        let s = scene(vec![rose("red", 0.0, 0.0), rose("blue", 0.0, 0.0)]);
        let (_, pixmap) = render(&s);
        let center = rgb_at(&s, &pixmap, 0.0, 0.0);
        assert!(looks_like(center, (30, 60, 220)), "{center:?}");
    }

    #[test]
    fn broken_svg_is_an_error() {
        let err = svg_to_png("<svg width=").unwrap_err();
        assert!(matches!(err, RenderError::Svg { .. }), "{err:?}");
    }
}

//! SVG → PNG. resvg(순수 Rust SVG 렌더러)로 그린다. 같은 SVG면 항상 같은 바이트가 나온다.

use crate::assets::RenderError;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

/// SVG 글자 → PNG 바이트. 크기는 SVG의 width·height 그대로
pub fn svg_to_png(svg: &str) -> Result<Vec<u8>, RenderError> {
    draw(svg, 1.0)
}

/// 모양 고르는 화면에 쓰는 작은 PNG. 밑그림 SVG를 절반 크기로 그린다.
/// 절반 크기에서도 시간의 3분의 2가 그림자에 들어서 그림자를 뺀다. 네 장을 한꺼번에 보여 줄 만큼
/// 빨라진다(맥에서 장미 10송이 네 장이 약 2초 → 0.25초)
pub fn svg_to_small_png(svg: &str) -> Result<Vec<u8>, RenderError> {
    draw(&without_shadows(svg), 0.5)
}

/// PNG를 글자로 바꾼 data: 주소. `<img src>`나 SVG의 이미지 주소 자리에 바로 넣는다
pub fn data_url(png: &[u8]) -> String {
    use base64::Engine;
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    format!("data:image/png;base64,{data}")
}

// 그림자(svg.rs의 #shadow)를 쓰는 곳만 지운다. 종이와 꽃의 모양은 그대로다
fn without_shadows(svg: &str) -> String {
    svg.replace(r#" filter="url(#shadow)""#, "")
}

fn draw(svg: &str, scale: f32) -> Result<Vec<u8>, RenderError> {
    // SVG 안의 이미지는 모두 base64로 들어 있어서 파일을 읽지 않는다. 글자도 쓰지 않으니 글꼴도 필요 없다
    let tree = Tree::from_str(svg, &Options::default()).map_err(|e| RenderError::Svg {
        reason: e.to_string(),
    })?;
    // and_then: 앞이 Some일 때만 이어서 한다. 줄인 크기가 0이면 scale_by도 None을 준다
    let size = tree.size().to_int_size();
    let mut pixmap = size
        .scale_by(scale)
        .and_then(|size| Pixmap::new(size.width(), size.height()))
        .ok_or(RenderError::Svg {
            reason: "크기가 0이다".to_string(),
        })?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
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
    use bouquet_core::form::Form;
    use bouquet_core::input::Shape;
    use bouquet_core::layout::{PlacedFlower, Scene};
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
            form: Form::Skirt,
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
        for draw in [svg_to_png, svg_to_small_png] {
            let err = draw("<svg width=").unwrap_err();
            assert!(matches!(err, RenderError::Svg { .. }), "{err:?}");
        }
    }

    // ---- 작은 그림 ----

    #[test]
    fn small_png_is_half_the_canvas() {
        let s = scene(vec![rose("red", 0.0, 0.0)]);
        let svg = scene_svg(&s, &library(), "#C8A27A").unwrap();
        let small = Pixmap::decode_png(&svg_to_small_png(&svg).unwrap()).unwrap();
        assert_eq!(
            (small.width(), small.height()),
            (CANVAS_WIDTH / 2, CANVAS_HEIGHT / 2)
        );
    }

    #[test]
    fn small_png_shows_the_same_bouquet() {
        // 고른 그림과 다른 꽃다발이 나오면 안 된다. 꽃은 같은 자리(절반 좌표)에 같은 색으로 있다
        let s = scene(vec![rose("red", -60.0, 0.0), rose("blue", 60.0, 0.0)]);
        let svg = scene_svg(&s, &library(), "#C8A27A").unwrap();
        let small = Pixmap::decode_png(&svg_to_small_png(&svg).unwrap()).unwrap();
        let at = |x_mm: f64| {
            let (x, y) = Frame::fit(&s).to_px(x_mm, 0.0);
            let p = small.pixel((x / 2.0) as u32, (y / 2.0) as u32).unwrap();
            (p.red(), p.green(), p.blue())
        };
        assert!(looks_like(at(-60.0), (220, 20, 40)), "{:?}", at(-60.0));
        assert!(looks_like(at(60.0), (30, 60, 220)), "{:?}", at(60.0));
    }

    #[test]
    fn small_png_leaves_out_every_shadow() {
        // 시간의 3분의 2가 그림자다. 종이, 꽃, 리본 어디에도 남아 있으면 안 된다.
        // 한 송이 변형의 삼끈 리본은 다른 코드가 그리므로 변형마다 본다
        use bouquet_core::form::{browse_order, forms_of};
        for form in browse_order(Shape::Round)
            .iter()
            .chain(forms_of(Shape::Single))
        {
            let s = Scene {
                shape: form.shape(),
                form: *form,
                ..scene(vec![rose("red", 0.0, 0.0)])
            };
            let svg = scene_svg(&s, &library(), "#C8A27A").unwrap();
            assert!(svg.contains("filter=\""), "{form:?}: 밑그림에는 있다");
            assert!(
                !without_shadows(&svg).contains("filter=\""),
                "{form:?}: 작은 그림에 남았다"
            );
        }
    }
}

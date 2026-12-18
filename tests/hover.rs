use iced_tiny_skia::{
    Renderer,
    core::{
        Color, Font, Pixels, Rectangle, Size, Svg,
        svg::{Handle, Renderer as _},
    },
    graphics::Viewport,
};

#[test]
fn hover_tiles_match_full_window_at_every_scale() {
    let source = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><circle cx="10" cy="10" r="8" fill="white"/></svg>"#;
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let w = (640.0 * scale) as u32;
        let h = (400.0 * scale) as u32;
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(14.));
        let viewport = Viewport::with_physical_size(Size::new(w, h), scale);
        let full = Rectangle::with_size(viewport.logical_size());
        let mut pixels = tiny_skia::Pixmap::new(w, h).unwrap();
        let mut mask = tiny_skia::Mask::new(w, h).unwrap();
        let mut dirty = vec![];
        for (x, y) in [(28.0, 76.0), (28., 128.), (395.5, 222.5)] {
            let bounds = Rectangle {
                x,
                y,
                width: 20.,
                height: 20.,
            };
            renderer.draw_svg(
                Svg::new(Handle::from_memory(source.as_slice())),
                bounds,
                full,
            );
            dirty.push(Rectangle {
                x: x - 12.,
                y: y - 12.,
                width: 44.,
                height: 44.,
            });
        }
        renderer.draw(
            &mut pixels.as_mut(),
            &mut mask,
            &viewport,
            &[full],
            Color::BLACK,
        );
        let original = pixels.clone();
        assert!(original.pixels().iter().any(|p| p.red() > 200));
        // Repaint just the button under the pointer, including a partial overlap.
        dirty.push(Rectangle {
            x: 36.,
            y: 129.,
            width: 13.,
            height: 24.,
        });
        for area in dirty {
            renderer.draw(
                &mut pixels.as_mut(),
                &mut mask,
                &viewport,
                &[area],
                Color::BLACK,
            );
            assert!(
                pixels.data() == original.data(),
                "lost icon at {scale}x, region {area:?}"
            );
        }
    }
}

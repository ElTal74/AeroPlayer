//! Liquid Glass. Render the same field behind the window and the rounded
//! lenses, with successively smaller refraction near the centre of a lens.
use super::{El, Msg};
use crate::style::{Ink, WHITE, alpha};
use iced::advanced::{
    Layout, Widget,
    image::{Handle, Image, Renderer as _},
    layout, mouse,
    renderer::{self, Renderer as _},
    widget::Tree,
};
use iced::{
    Border, Color, Element, Gradient, Length, Radians, Rectangle, Renderer, Shadow, Size, Theme,
    Vector, gradient,
};
use std::sync::OnceLock;

// A continuous folded surface in window coordinates. Only built on first use.
fn field() -> Handle {
    static FIELD: OnceLock<Handle> = OnceLock::new();
    FIELD
        .get_or_init(|| {
            const W: u32 = 1440;
            const H: u32 = 960;
            let mut pixels = vec![0; (W * H * 4) as usize];
            for i in 0..W {
                let x = i as f32 / W as f32;
                let crest = 0.16 + 0.33 * (x * 4.9 + 0.13).cos() + 0.42 * x;
                let trough = 0.79 - 0.44 * (x * 3.1 - 0.8).cos() + 0.08 * (x * 5.2).sin();
                let arc = 0.88 - 0.67 * x + 0.17 * (x * 6.4).sin();
                for j in 0..H {
                    let y = j as f32 / H as f32;
                    let lobe = |t: f32, w: f32| 1. / (1. + (t / w).powi(2));
                    let a = y - crest;
                    let b = y - trough;
                    let d = y - arc;
                    let sheen = lobe(a, if a > 0. { 0.19 } else { 0.036 }) * (1. - x * 0.68);
                    let slate = lobe(b, if b > 0. { 0.048 } else { 0.26 });
                    let sky = lobe(d, if d > 0. { 0.021 } else { 0.17 }) * x;
                    let edge =
                        lobe(a, 0.0045) * 0.46 + lobe(b, 0.005) * 0.38 + lobe(d, 0.0035) * 0.24;
                    let ocean = 0.54 * slate + 0.32 * sheen;
                    let grain = (((i.wrapping_mul(7393) ^ j.wrapping_mul(12071))
                        .wrapping_mul(1274126177)
                        >> 29) as f32
                        - 3.5)
                        * 0.43;
                    let v = (j * W + i) as usize * 4;
                    let light = edge * 78. + grain;
                    pixels[v..v + 4].copy_from_slice(&[
                        (10. + sheen * 50. + sky * 145. + ocean * 22. + light) as u8,
                        (21. + sheen * 63. + sky * 69. + ocean * 89. + light) as u8,
                        (37. + sheen * 76. + sky * 52. + ocean * 161. + light) as u8,
                        255,
                    ]);
                }
            }
            Handle::from_rgba(W, H, pixels)
        })
        .clone()
}

pub fn background<'a>(radius: f32, ink: Ink) -> El<'a> {
    iced::widget::image(field())
        .content_fit(iced::ContentFit::Fill)
        .width(Length::Fill)
        .height(Length::Fill)
        .border_radius(radius)
        .opacity(0.10 + ink.glass * 0.64)
        .into()
}

struct Lens {
    size: Size,
    radius: f32,
    ink: Ink,
    motion: bool,
}
pub fn lens<'a>(size: Size, radius: f32, ink: Ink, motion: bool) -> El<'a> {
    Element::new(Lens {
        size,
        radius,
        ink,
        motion,
    })
}
impl Widget<Msg, Theme, Renderer> for Lens {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width < 12. || bounds.height < 12. {
            return;
        }
        let centre = bounds.center();
        let pointer = if self.motion {
            cursor.position().unwrap_or(centre)
        } else {
            centre
        };
        let tilt = ((pointer.x - centre.x) / self.size.width.max(1.)).clamp(-1., 1.);
        let opacity = self.ink.glass;
        let radius = self.radius;
        let outline = Border::default()
            .rounded(radius)
            .width(1.)
            .color(alpha(WHITE, 0.32));
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: outline,
                shadow: Shadow {
                    color: alpha(Color::BLACK, 0.22),
                    offset: Vector::new(0., 6.),
                    blur_radius: 15.,
                },
                ..Default::default()
            },
            alpha(self.ink.bg, 0.17),
        );
        for (inset, scale) in [(0.8, 1.42), (2., 1.21), (4., 1.07)] {
            let frame = Rectangle {
                x: centre.x * (1. - scale),
                y: centre.y * (1. - scale),
                width: self.size.width * scale,
                height: self.size.height * scale,
            };
            let clip = Rectangle {
                x: bounds.x + inset,
                y: bounds.y + inset,
                width: bounds.width - 2. * inset,
                height: bounds.height - 2. * inset,
            };
            let mut image = Image::new(field()).opacity(0.25 + 0.36 * opacity);
            image.border_radius = (radius - inset).into();
            renderer.draw_image(image, frame, clip);
        }
        let g = gradient::Linear::new(Radians(2.40 + tilt * 0.42))
            .add_stop(0., alpha(WHITE, 0.24))
            .add_stop(0.28, alpha(self.ink.bg, 0.22))
            .add_stop(0.73, alpha(self.ink.bg, 0.20))
            .add_stop(1., alpha(WHITE, 0.19));
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: outline,
                ..Default::default()
            },
            Gradient::Linear(g),
        );
    }
}

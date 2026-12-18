//! Thin control highlights over the native desktop backdrop.
use super::{El, Msg};
use crate::style::{Ink, WHITE, alpha};
use iced::advanced::{
    Layout, Widget, layout, mouse,
    renderer::{self, Renderer as _},
    widget::Tree,
};
use iced::{
    Border, Color, Element, Gradient, Length, Radians, Rectangle, Renderer, Shadow, Size, Theme,
    Vector, gradient,
};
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
                    color: alpha(Color::BLACK, 0.09),
                    offset: Vector::new(0., 6.),
                    blur_radius: 15.,
                },
                ..Default::default()
            },
            alpha(self.ink.bg, 0.045 + 0.08 * opacity),
        );
        let g = gradient::Linear::new(Radians(2.40 + tilt * 0.42))
            .add_stop(0., alpha(WHITE, 0.24))
            .add_stop(0.28, alpha(self.ink.bg, 0.06))
            .add_stop(0.73, alpha(self.ink.bg, 0.045))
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

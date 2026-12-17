use crate::{Msg, desk::Action as A, style::c};
use iced::{
    Point, Rectangle, Renderer, Theme, mouse,
    widget::canvas::{self, Action, Frame, Geometry, Path, Stroke},
};
use image::{Rgba, RgbaImage};
#[derive(Clone, Debug)]
pub struct Mark {
    pub points: Vec<Point>,
    pub color: u32,
    pub radius: f32,
    pub tool: usize,
}
pub struct Board {
    pub color: u32,
    pub radius: f32,
    pub tool: usize,
}
impl canvas::Program<Msg> for Board {
    type State = Option<Mark>;
    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Msg>> {
        use iced::mouse::{Button::Left, Event as Mouse};
        let pos = cursor
            .position_in(bounds)
            .map(|p| Point::new(p.x / bounds.width, p.y / bounds.height));
        match event {
            canvas::Event::Mouse(Mouse::ButtonPressed(Left)) => {
                *state = Some(Mark {
                    points: vec![pos?],
                    color: self.color,
                    radius: self.radius / bounds.width,
                    tool: self.tool,
                });
                Some(Action::request_redraw().and_capture())
            }
            canvas::Event::Mouse(Mouse::CursorMoved { .. }) => {
                let m = state.as_mut()?;
                let p = pos?;
                if m.tool > 1 {
                    m.points.truncate(1)
                }
                m.points.push(p);
                Some(Action::request_redraw().and_capture())
            }
            canvas::Event::Mouse(Mouse::ButtonReleased(Left)) => {
                Some(Action::publish(Msg::Desk(A::Draw(state.take()?))).and_capture())
            }
            _ => None,
        }
    }
    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _: &Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        if let Some(m) = state {
            let color = c(m.color);
            let r = b.width * m.radius;
            let p = Path::new(|path| {
                for (j, v) in m.vertices().iter().enumerate() {
                    let pt = Point::new(v.x * b.width, v.y * b.height);
                    if j == 0 {
                        path.move_to(pt)
                    } else {
                        path.line_to(pt)
                    }
                }
            });
            f.stroke(
                &p,
                Stroke::default()
                    .with_width(r * 2.)
                    .with_color(color)
                    .with_line_cap(canvas::LineCap::Round),
            );
        }
        vec![f.into_geometry()]
    }
    fn mouse_interaction(
        &self,
        _: &Self::State,
        b: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(b) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}
impl Mark {
    fn vertices(&self) -> Vec<Point> {
        let a = self.points[0];
        let b = self.points.last().copied().unwrap_or(a);
        if self.tool == 3 {
            vec![a, Point::new(b.x, a.y), b, Point::new(a.x, b.y), a]
        } else {
            self.points.clone()
        }
    }
    pub fn render(&self, im: &mut RgbaImage) -> Touched {
        let (w, h) = (im.width() as i32, im.height() as i32);
        let r = (self.radius * w as f32).round().clamp(1., 250.) as i32;
        let color = Rgba([
            (self.color >> 16) as u8,
            (self.color >> 8) as u8,
            self.color as u8,
            255,
        ]);
        let mut rows = vec![(usize::MAX, 0); h as usize];
        let mut stamp = |x: i32, y: i32| {
            for j in (y - r).max(0)..=(y + r).min(h - 1) {
                let half = (((r * r - (j - y) * (j - y)) as f32).sqrt()) as i32;
                let left = (x - half).max(0);
                let right = (x + half).min(w - 1);
                if left > right {
                    continue;
                }
                let range = &mut rows[j as usize];
                range.0 = range.0.min(((j as usize * w as usize) + left as usize) * 4);
                range.1 = range
                    .1
                    .max(((j as usize * w as usize) + right as usize + 1) * 4);
                for i in left..=right {
                    im.put_pixel(i as u32, j as u32, color)
                }
            }
        };
        let mut prev = None;
        for p in self.vertices() {
            let (x, y) = (p.x * w as f32, p.y * h as f32);
            let (a, b) = prev.unwrap_or((x, y));
            let steps = ((x - a).hypot(y - b) / (r as f32 * 0.42).max(1.))
                .ceil()
                .max(1.) as usize;
            for j in 1..=steps {
                let v = j as f32 / steps as f32;
                stamp((a + (x - a) * v) as i32, (b + (y - b) * v) as i32)
            }
            prev = Some((x, y))
        }
        Touched(rows)
    }
}

pub struct Touched(Vec<(usize, usize)>);
pub struct Undo {
    spans: Vec<(usize, usize)>,
    data: Vec<u8>,
}
impl Touched {
    pub fn original(self, before: &RgbaImage, after: &RgbaImage) -> Undo {
        let mut spans = vec![];
        let mut data = vec![];
        let a = before.as_raw();
        let b = after.as_raw();
        for (start, end) in self.0 {
            if end <= start {
                continue;
            }
            // Keep separate runs for the two vertical sides of a rectangle.
            let mut cursor = start;
            while cursor < end {
                if a[cursor..cursor + 4] == b[cursor..cursor + 4] {
                    cursor += 4;
                    continue;
                }
                let first = cursor;
                cursor += 4;
                while cursor < end && a[cursor..cursor + 4] != b[cursor..cursor + 4] {
                    cursor += 4
                }
                spans.push((first, cursor - first));
                data.extend_from_slice(&a[first..cursor]);
            }
        }
        Undo { spans, data }
    }
}
impl Undo {
    pub fn bytes(&self) -> usize {
        self.data.capacity() + self.spans.capacity() * std::mem::size_of::<(usize, usize)>()
    }
    pub fn restore(self, image: &mut RgbaImage) {
        let mut offset = 0;
        for (start, len) in self.spans {
            image.as_flat_samples_mut().samples[start..start + len]
                .copy_from_slice(&self.data[offset..offset + len]);
            offset += len;
        }
    }
}

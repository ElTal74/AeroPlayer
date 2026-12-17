use super::*;

// A test can specify the exact logical position before the OS shows the window.
pub fn position() -> window::Position {
    let point = std::env::args_os().skip(1).find_map(|s| {
        let (x, y) = s.to_str()?.strip_prefix("--at=")?.split_once(',')?;
        let p = iced::Point::new(x.parse::<f32>().ok()?, y.parse::<f32>().ok()?);
        (p.x.is_finite() && p.y.is_finite()).then_some(p)
    });
    point.map_or(window::Position::Centered, window::Position::Specific)
}

#[cfg(windows)]
pub fn material(glass: bool) -> Work {
    window::oldest().then(move |id| {
        let Some(id) = id else { return Task::none() };
        window::run(id, move |w| {
            if glass {
                // A uniform blur retains context when the user works on another display.
                if window_vibrancy::apply_blur(w, Some((15, 22, 32, 26))).is_err() {
                    let _ = window_vibrancy::apply_acrylic(w, Some((15, 22, 32, 145)));
                }
            } else {
                let _ = window_vibrancy::clear_blur(w);
                let _ = window_vibrancy::clear_acrylic(w);
            }
        })
        .discard()
    })
}
#[cfg(not(windows))]
pub fn material(_: bool) -> Work {
    Task::none()
}

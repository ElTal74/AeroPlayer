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
fn desktop_glass(hwnd: isize, enabled: bool) -> bool {
    // The default Windows 11 system backdrop uses the system tint. Use a
    // low-opacity acrylic accent so the entire client area shows the desktop.
    #[repr(C)]
    struct Attribute {
        kind: u32,
        data: *const u32,
        length: usize,
    }
    #[link(name = "user32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn SetWindowCompositionAttribute(hwnd: isize, attribute: *const Attribute) -> i32;
    }
    const WINDOW_ACCENT_POLICY: u32 = 19;
    const ACRYLIC: u32 = 4;
    let policy = [if enabled { ACRYLIC } else { 0 }, 0, 0x26161410, 0];
    let attribute = Attribute {
        kind: WINDOW_ACCENT_POLICY,
        data: policy.as_ptr(),
        length: std::mem::size_of_val(&policy),
    };
    // SAFETY: the live HWND and policy buffer are valid for this synchronous call.
    unsafe { SetWindowCompositionAttribute(hwnd, &attribute) != 0 }
}

#[cfg(windows)]
pub fn material(glass: bool) -> Work {
    window::oldest().then(move |id| {
        let Some(id) = id else { return Task::none() };
        window::run(id, move |w| {
            if let Ok(handle) = w.window_handle()
                && let raw_window_handle::RawWindowHandle::Win32(win) = handle.as_raw()
                && desktop_glass(win.hwnd.get(), glass)
                && glass
            {
                return;
            }
            if glass {
                if window_vibrancy::apply_blur(w, Some((15, 22, 32, 26))).is_err() {
                    let _ = window_vibrancy::apply_acrylic(w, Some((15, 22, 32, 56)));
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

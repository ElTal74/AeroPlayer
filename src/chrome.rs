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
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::{Graphics::Dwm::*, UI::Controls::MARGINS};
    window::oldest().then(move |id| {
        let Some(id) = id else { return Task::none() };
        window::run(id, move |w| {
            if let Ok(handle) = w.window_handle()
                && let RawWindowHandle::Win32(win) = handle.as_raw()
            {
                let hwnd = win.hwnd.get() as *mut std::ffi::c_void;
                let value = if glass {
                    DWMSBT_TRANSIENTWINDOW
                } else {
                    DWMSBT_NONE
                };
                let inset = if glass { -1 } else { 0 };
                let margins = MARGINS {
                    cxLeftWidth: inset,
                    cxRightWidth: inset,
                    cyTopHeight: inset,
                    cyBottomHeight: inset,
                };
                // SAFETY: iced supplies the live HWND for the duration of this callback
                // on the UI thread. DWM copies both input structures synchronously.
                unsafe {
                    let result = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_SYSTEMBACKDROP_TYPE as u32,
                        (&value as *const i32).cast(),
                        std::mem::size_of_val(&value) as u32,
                    );
                    if result >= 0 {
                        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
                    }
                }
            }
        })
        .discard()
    })
}
#[cfg(not(windows))]
pub fn material(_: bool) -> Work {
    Task::none()
}

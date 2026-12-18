//! Windows setup entry point. Built after signing the player so the exact
//! same executable ships standalone, in the portable ZIP and in setup.
#![windows_subsystem = "windows"]
use std::{
    env, fs,
    io::{self, Write},
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};
static PLAYER: &[u8] = include_bytes!(env!("AERO_SETUP_PAYLOAD"));

fn launch() -> io::Result<()> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = env::temp_dir().join(format!("AeroSetup-{}-{nonce}", process::id()));
    fs::create_dir(&dir)?;
    let exe = dir.join("AERO-Player.exe");
    let result = (|| {
        let mut file = fs::File::create_new(&exe)?;
        file.write_all(PLAYER)?;
        file.sync_all()?;
        drop(file);
        let mut cmd = Command::new(&exe);
        cmd.arg("--setup");
        // Only pass through the non-interactive visual QA switches.
        for arg in env::args_os().skip(1) {
            if arg == "--review" || arg == "--long" || arg.to_string_lossy().starts_with("--at=") {
                cmd.arg(arg);
            }
        }
        let status = cmd.status()?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "El instalador se cerró con {status}"
            )));
        }
        Ok(())
    })();
    let _ = fs::remove_file(exe);
    let _ = fs::remove_dir(dir);
    result
}
fn main() {
    if let Err(e) = launch() {
        if !env::args_os().any(|a| a == "--review") {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn MessageBoxW(hwnd: usize, text: *const u16, title: *const u16, flags: u32)
                -> i32;
            }
            let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
            let text = wide(&format!("No se pudo iniciar la instalación.\n{e}"));
            let title = wide("AERO Player 2");
            unsafe {
                MessageBoxW(0, text.as_ptr(), title.as_ptr(), 16);
            }
        }
        process::exit(1)
    }
}

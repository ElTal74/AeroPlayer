//! Per-user Explorer integration. UserChoice is owned entirely by Windows.
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Foundation::HWND,
        System::{Com::*, Variant::VARIANT},
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};
use winreg::{RegKey, enums::*};
const APP: &str = "AERO Player 2";
const CAP: &str = r"Software\AERO Player 2\Capabilities";
const REG: &str = r"Software\RegisteredApplications";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\AeroPlayer2";
const TYPES: &[(&str, &str)] = &[
    ("Audio", "mp3 wav aiff m4a flac aac ogg oga opus"),
    ("Video", "mp4 mkv webm mov m4v avi mpg mpeg wmv"),
    (
        "Image",
        "jpg jpeg jpe png webp bmp tif tiff gif ico heic heif avif",
    ),
    ("Archive", "zip tar gz tgz 7z rar xz txz cab iso"),
    ("Torrent", "torrent"),
    (
        "Document",
        "pdf txt csv md docx odt pptx xlsx xls xlsb ods lrc srt",
    ),
];
fn user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}
fn set(key: &RegKey, path: &str, name: &str, value: &str) -> Result<()> {
    key.create_subkey(path)?.0.set_value(name, &value)?;
    Ok(())
}

#[cfg(test)]
#[test]
fn setup_registration_and_links_in_isolated_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let dummy = dir.path().join("AERO Player.exe");
    std::fs::write(&dummy, b"fixture")?;
    let base = user();
    let test_key = format!(
        r"Software\AeroSetupTest-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    );
    let (registry, _) = base.create_subkey(&test_key)?;
    let result = (|| -> Result<()> {
        registration(&registry, &dummy)?;
        associations(&registry, &dummy, true)?;
        for verb in [
            r"Directory\shell\AeroPlayer2Zip",
            r"*\shell\AeroPlayer2Zip",
            r"SystemFileAssociations\.zip\shell\AeroPlayer2Extract",
        ] {
            registry.open_subkey(format!(r"Software\Classes\{verb}\command"))?;
        }
        associations(&registry, &dummy, false)?;
        let key = registry.open_subkey(UNINSTALL)?;
        ensure!(
            key.get_value::<String, _>("DisplayVersion")? == env!("CARGO_PKG_VERSION"),
            "version"
        );
        ensure!(key.get_value::<u32, _>("SystemComponent")? == 0, "hidden");
        for name in ["Desktop", "Start"] {
            let path = dir.path().join(name).join("AERO Player 2.lnk");
            shortcut(&dummy, path.clone(), false)?;
            ensure!(path.metadata()?.len() > 64, "empty link");
            ensure!(
                shortcut(&dummy, path.clone(), false).is_err(),
                "replaced unmanaged link"
            );
            shortcut(&dummy, path, true)?;
        }
        Ok(())
    })();
    drop(registry);
    base.delete_subkey_all(test_key)?;
    result
}
fn remove_value(key: &RegKey, path: &str, name: &str) {
    if let Ok(k) = key.open_subkey_with_flags(path, KEY_WRITE) {
        let _ = k.delete_value(name);
    }
}
fn associations(key: &RegKey, exe: &Path, enable: bool) -> Result<()> {
    let path = exe.to_str().context("Ruta de aplicación no válida")?;
    let classes = r"Software\Classes";
    if enable {
        set(key, CAP, "ApplicationName", APP)?;
        set(
            key,
            CAP,
            "ApplicationDescription",
            "Música, vídeo, imágenes, documentos y archivos comprimidos",
        )?;
        set(key, CAP, "ApplicationIcon", &format!("\"{path}\",0"))?;
        set(key, REG, APP, CAP)?;
    } else {
        remove_value(key, REG, APP);
        let _ = key.delete_subkey_all(CAP);
    }
    for (kind, list) in TYPES {
        let id = format!("AeroPlayer2.{kind}");
        let prog = format!(r"{classes}\{id}");
        if enable {
            set(key, &prog, "", &format!("AERO Player · {kind}"))?;
            set(
                key,
                &format!(r"{prog}\DefaultIcon"),
                "",
                &format!("\"{path}\",0"),
            )?;
            set(
                key,
                &format!(r"{prog}\shell\open\command"),
                "",
                &format!("\"{path}\" --open \"%1\""),
            )?;
        } else {
            let _ = key.delete_subkey_all(&prog);
        }
        for ext in list.split_whitespace() {
            let open = format!(r"{classes}\.{ext}\OpenWithProgids");
            if enable {
                set(
                    key,
                    &format!(r"{CAP}\FileAssociations"),
                    &format!(".{ext}"),
                    &id,
                )?;
                set(key, &open, &id, "")?;
            } else {
                remove_value(key, &open, &id);
            }
        }
    }
    for (verb, label, arg) in [
        ("Extract", "Extraer en carpeta con AERO", "--extract"),
        ("Preview", "Vista rápida con AERO", "--quick"),
        ("Convert", "Convertir con AERO", "--convert"),
        ("Zip", "Comprimir en ZIP con AERO", "--zip"),
    ] {
        let mut targets = vec!["*".to_string()];
        if verb == "Zip" {
            targets.push("Directory".into())
        }
        if verb == "Extract" {
            let _ = key.delete_subkey_all(r"Software\Classes\*\shell\AeroPlayer2Extract");
            targets = TYPES[3]
                .1
                .split_whitespace()
                .map(|ext| format!(r"SystemFileAssociations\.{ext}"))
                .collect();
        }
        for target in targets {
            let dir = format!(r"{classes}\{target}\shell\AeroPlayer2{verb}");
            if enable {
                set(key, &dir, "", label)?;
                set(key, &dir, "MUIVerb", label)?;
                set(key, &dir, "Icon", &format!("\"{path}\",0"))?;
                set(key, &dir, "MultiSelectModel", "Single")?;

                set(
                    key,
                    &format!(r"{dir}\command"),
                    "",
                    &format!("\"{path}\" {arg} \"%1\""),
                )?;
            } else {
                let _ = key.delete_subkey_all(&dir);
            }
        }
    }
    Ok(())
}
pub fn installed() -> bool {
    std::env::current_exe().ok().is_some_and(|p| {
        p.file_name() == Some("AERO Player.exe".as_ref())
            && p.with_file_name("aero-theme.json").is_file()
            && p.with_file_name("AERO-LICENSE.txt").is_file()
            && !p.with_file_name("portable.flag").exists()
    })
}
pub fn enabled() -> bool {
    user().open_subkey(CAP).is_ok()
}
pub fn hotkeys() -> bool {
    user()
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>(APP))
        .is_ok()
}
pub fn defaults() -> Result<()> {
    let outcome = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:defaultapps"),
            None,
            None,
            SW_SHOW,
        )
    };
    ensure!(outcome.0 as isize > 32, "No se pudo abrir Configuración");
    Ok(())
}
fn shortcut_path(desktop: bool) -> Result<PathBuf> {
    let folder = if desktop {
        FOLDERID_Desktop
    } else {
        FOLDERID_Programs
    };
    // Respect redirected desktops (including OneDrive) and localized Start menus.
    unsafe {
        let raw = SHGetKnownFolderPath(&folder, KF_FLAG_DEFAULT, None)?;
        let name = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(PathBuf::from(name?).join("AERO Player 2.lnk"))
    }
}
fn shortcut(exe: &Path, name: PathBuf, owned: bool) -> Result<()> {
    ensure!(
        !name.exists() || owned,
        "Ya existe otro acceso llamado AERO Player 2 en {}",
        name.display()
    );
    std::fs::create_dir_all(name.parent().context("Carpeta de accesos no disponible")?)?;
    let exe = exe.to_owned();
    std::thread::spawn(move || -> Result<()> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let result = (|| -> Result<()> {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                let target = HSTRING::from(exe.as_os_str());
                link.SetPath(&target)?;
                link.SetWorkingDirectory(&HSTRING::from(
                    exe.parent().context("Carpeta no válida")?.as_os_str(),
                ))?;
                link.SetIconLocation(&target, 0)?;
                link.SetDescription(w!("AERO Player 2"))?;
                link.cast::<IPersistFile>()?
                    .Save(&HSTRING::from(name.as_os_str()), true)?;
                ensure!(name.is_file(), "Windows no guardó el acceso directo");
                Ok(())
            })();
            CoUninitialize();
            result
        }
    })
    .join()
    .map_err(|_| anyhow::anyhow!("No se pudo crear el acceso directo"))?
}
fn registration(user: &RegKey, exe: &Path) -> Result<()> {
    let path = exe.to_str().context("Ruta no válida")?;
    let dir = exe
        .parent()
        .and_then(Path::to_str)
        .context("Falta la carpeta de instalación")?;
    let key = user.create_subkey(UNINSTALL)?.0;
    for (name, value) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", "David Seva Gonzalvez"),
        ("InstallLocation", dir),
        ("DisplayIcon", path),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        key.set_value(name, &value)?
    }
    key.set_value(
        "EstimatedSize",
        &(exe.metadata()?.len().div_ceil(1024) as u32),
    )?;
    key.set_value("NoModify", &1u32)?;
    key.set_value("NoRepair", &1u32)?;
    key.set_value("SystemComponent", &0u32)?;
    let saved = user.open_subkey(UNINSTALL)?;
    ensure!(
        saved.get_value::<String, _>("InstallLocation")? == dir
            && saved.get_value::<String, _>("DisplayName")? == APP
            && saved.get_value::<String, _>("UninstallString")?
                == format!("\"{path}\" --uninstall"),
        "No se pudo verificar el registro de Windows"
    );
    Ok(())
}
pub fn registered_folder() -> Option<PathBuf> {
    let exe = PathBuf::from(
        user()
            .open_subkey(UNINSTALL)
            .ok()?
            .get_value::<String, _>("DisplayIcon")
            .ok()?,
    );
    let dir = exe.parent()?;
    (exe.file_name()? == "AERO Player.exe" && super::setup::previous(dir)).then(|| dir.to_owned())
}
pub fn refresh_version() -> Result<()> {
    let exe = std::env::current_exe()?;
    let user = user();
    if let Ok(key) = user.open_subkey(UNINSTALL)
        && key
            .get_value::<String, _>("DisplayIcon")
            .is_ok_and(|s| Path::new(&s) == exe)
        && key.get_value::<String, _>("DisplayVersion").ok().as_deref()
            != Some(env!("CARGO_PKG_VERSION"))
    {
        if enabled() {
            associations(&user, &exe, true)?;
            unsafe {
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
            }
        }
        registration(&user, &exe)?;
    }
    Ok(())
}
pub fn register_install(exe: &Path, desktop: bool) -> Result<()> {
    let user = user();
    registration(&user, exe)
        .context("No se pudo registrar AERO Player en Aplicaciones instaladas")?;
    for (desk, key) in [(false, "AeroShortcut"), (true, "AeroDesktop")] {
        if desk && !desktop {
            continue;
        }
        let owned = user
            .open_subkey(UNINSTALL)?
            .get_value::<String, _>(key)
            .is_ok();
        shortcut(exe, shortcut_path(desk)?, owned)?;
        set(&user, UNINSTALL, key, "1")?;
    }
    Ok(())
}
pub fn configure(exe: &Path, assoc: bool, keys: bool) -> Result<()> {
    let path = exe.to_str().context("Ruta no válida")?;
    let user = user();
    associations(&user, exe, assoc)?;
    // SAFETY: association changes take no payload.
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    if keys {
        let cmd = format!("\"{path}\" --explorer");
        ensure!(
            cmd.len() < 260,
            "La ruta de instalación es demasiado larga para el inicio automático"
        );
        set(&user, RUN, APP, &cmd)?;
        std::process::Command::new(exe).arg("--explorer").spawn()?;
    } else {
        remove_value(&user, RUN, APP);
    }
    Ok(())
}
pub fn uninstall() -> Result<()> {
    ensure!(
        installed(),
        "El desinstalador solo está disponible para instalaciones locales"
    );
    let exe = std::env::current_exe()?;
    let user = user();
    if user
        .open_subkey(UNINSTALL)
        .and_then(|k| k.get_value::<String, _>("DisplayIcon"))
        .is_ok_and(|s| Path::new(&s) == exe)
    {
        remove_value(&user, RUN, APP);
        associations(&user, &exe, false)?;
        for (desk, key) in [(false, "AeroShortcut"), (true, "AeroDesktop")] {
            if user
                .open_subkey(UNINSTALL)?
                .get_value::<String, _>(key)
                .is_ok()
            {
                let _ = std::fs::remove_file(shortcut_path(desk)?);
            }
        }
        user.delete_subkey_all(UNINSTALL)?;
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }
    self_replace::self_delete()?;
    for f in ["AERO-LICENSE.txt", "aero-theme.json"] {
        std::fs::remove_file(exe.with_file_name(f))?;
    }
    Ok(())
}

fn class(h: HWND) -> String {
    let mut name = [0u16; 96];
    let len = unsafe { GetClassNameW(h, &mut name) } as usize;
    String::from_utf16_lossy(&name[..len])
}
// Only claim Space in Explorer's file list. Never register while editing a
// filename, searching, entering an address or working in another program.
fn view() -> Option<HWND> {
    unsafe {
        let top = GetForegroundWindow();
        if !matches!(class(top).as_str(), "CabinetWClass" | "ExploreWClass") {
            return None;
        }
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        GetGUIThreadInfo(GetWindowThreadProcessId(top, None), &mut info).ok()?;
        let mut child = info.hwndFocus;
        if !matches!(
            class(child).as_str(),
            "DirectUIHWND" | "SysListView32" | "SHELLDLL_DefView"
        ) || !info.hwndCaret.is_invalid()
        {
            return None;
        }
        for _ in 0..10 {
            if class(child) == "SHELLDLL_DefView" {
                return Some(top);
            }
            child = GetParent(child).ok()?;
        }
        None
    }
}
fn selection(top: HWND) -> Option<PathBuf> {
    // COM object lifetimes are confined to the STA running the message loop.
    unsafe {
        let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        for i in 0..shell.Count().ok()? {
            let Ok(browser) = shell
                .Item(&VARIANT::from(i))
                .and_then(|v| v.cast::<IWebBrowserApp>())
            else {
                continue;
            };
            if browser.HWND().map(|h| h.0).ok() != Some(top.0 as isize) {
                continue;
            }
            // A tab can be hidden even though its outer HWND is the foreground one.
            if let Ok(service) = browser.cast::<IServiceProvider>()
                && let Ok(tab) = service.QueryService::<IShellBrowser>(&SID_STopLevelBrowser)
                && let Ok(hwnd) = tab.GetWindow()
                && !IsWindowVisible(hwnd).as_bool()
            {
                continue;
            }
            let Ok(folder) = browser
                .Document()
                .and_then(|d| d.cast::<IShellFolderViewDual>())
            else {
                continue;
            };
            let items = folder.SelectedItems().ok()?;
            if items.Count().ok()? < 1 {
                continue;
            }
            let file = PathBuf::from(items.Item(&VARIANT::from(0)).ok()?.Path().ok()?.to_string());
            if file.is_file() {
                return Some(file);
            }
        }
        None
    }
}
fn refresh() {
    unsafe {
        let _ = UnregisterHotKey(None, 1);
        let _ = UnregisterHotKey(None, 2);
        if view().is_some() {
            let _ = RegisterHotKey(None, 1, MOD_NOREPEAT, VK_SPACE.0 as u32);
            let _ = RegisterHotKey(
                None,
                2,
                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                VK_SPACE.0 as u32,
            );
        }
    }
}
unsafe extern "system" fn focus(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    refresh()
}
pub fn monitor() -> Result<()> {
    if !installed() || !hotkeys() {
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    let root = super::model::data_root(false);
    std::fs::create_dir_all(&root)?;
    let guard = std::fs::File::create(root.join("explorer.lock"))?;
    if guard.try_lock().is_err() {
        return Ok(());
    }
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_FOCUS].map(|event| {
            SetWinEventHook(event, event, None, Some(focus), 0, 0, WINEVENT_OUTOFCONTEXT)
        });
        refresh();
        let timer = SetTimer(None, 0, 3000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            match msg.message {
                WM_TIMER if !hotkeys() || !installed() => break,
                WM_HOTKEY => {
                    if let Some(top) = view()
                        && let Some(file) = selection(top)
                        && view() == Some(top)
                    {
                        let _ = std::process::Command::new(&exe)
                            .arg("--quick")
                            .arg(file)
                            .spawn();
                    }
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        let _ = KillTimer(None, timer);
        for hook in hooks {
            let _ = UnhookWinEvent(hook);
        }
        CoUninitialize();
    }
    Ok(())
}

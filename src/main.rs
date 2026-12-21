#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod albums;
mod care;
mod chrome;
mod desk;
mod glass;
mod paint;
mod parcel;
mod setup;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod upgrade;
mod views;
use aero_player::{audio, document, jobs, model};
mod style;
mod ui;
use crate::{
    model::*,
    style::{FONT, Ink},
};
use iced::{
    Element, Size, Subscription, Task, Theme, keyboard,
    widget::{image::Handle, text_editor},
    window,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
type El<'a> = Element<'a, Msg>;
type Work = Task<Msg>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Library,
    Files,
    Paint,
    Player,
    Viewer,
    Convert,
    Download,
    Lists,
    Recover,
    Clean,
    Settings,
    Queue,
    Tasks,
    Create,
    Search,
}
use Page::*;
const NAV: [(Page, &str, &str); 16] = [
    (Home, "Inicio", "home"),
    (Library, "Biblioteca", "library"),
    (Files, "Archivos", "folder"),
    (Paint, "Paint", "brush"),
    (Player, "Reproductor", "player"),
    (Viewer, "Visor", "photo"),
    (Convert, "Conversor", "convert"),
    (Download, "Descargas", "download"),
    (Lists, "Listas", "list"),
    (Recover, "Recuperación", "recover"),
    (Clean, "Limpieza", "clean"),
    (Settings, "Ajustes", "settings"),
    (Queue, "Cola", "queue"),
    (Tasks, "Tareas", "tasks"),
    (Create, "Crear", "plus"),
    (Search, "Buscar", "search"),
];
impl Page {
    fn label(self) -> &'static str {
        NAV[self as usize].1
    }
}
#[derive(Debug, Clone)]
enum Msg {
    CoverSize(u16),
    SleepMinutes(u16),
    JumpSeconds(u16),
    DownloadFormat(usize),
    ArchiveFormat(usize),
    Parcel(parcel::Action),
    AlbumAction(albums::Action),
    AlbumArt(Arc<()>, usize, Option<Handle>),
    AlbumPage(usize),
    Album(Option<usize>),
    AlbumPlay(usize),
    QueueIndex(usize),
    ListIndex(usize),
    Frame(Instant),
    Preview(PathBuf),
    Neighbour(i32),
    Integration,
    Defaults,
    #[cfg(windows)]
    AutoUpdate,
    CheckUpdate,
    #[cfg(windows)]
    Updated(Result<String, String>),
    Install,
    LaunchInstalled,
    Location,
    Located(PathBuf),
    Installed(Result<PathBuf, String>),
    Care(care::Action),
    Desk(desk::Action),
    System(iced::theme::Mode),
    Maximized(bool),
    Go(Page),
    Back,
    Forward,
    Window(iced::Event),
    Tick,
    Drag,
    Max,
    Min,
    Exit,
    Expand,
    Full,
    Shot,
    Snapshot(window::Screenshot),
    Subtitle,
    Pick,
    PickFolder,
    Open(PathBuf),
    PlaySet(Vec<PathBuf>, usize),
    Pause,
    Skip(i32),
    Stop,
    Level(f32),
    Mute,
    Speed,
    Seek(f32),
    SeekDone,
    Heart(PathBuf),
    Shuffle,
    Repeat,
    Visual,
    Skin(usize),
    Variant(usize),
    Toggle(&'static str),
    Query(String),
    Tab(usize),
    Dismiss,
}
struct App {
    benchmark: bool,
    first: Option<Instant>,
    frames: usize,
    parcel: Option<parcel::Panel>,
    setup: bool,
    quick_file: Option<PathBuf>,
    associations: bool,
    hotkeys: bool,
    updating: bool,
    update_message: String,
    location: PathBuf,
    installing: bool,
    desktop_link: bool,
    install_error: Option<String>,
    replace_existing: bool,
    installed: Option<PathBuf>,
    care: care::State,
    d: desk::Desk,
    root: PathBuf,
    prefs: model::Settings,
    page: Page,
    past: Vec<Page>,
    future: Vec<Page>,
    size: Size,
    dark: bool,
    full: bool,
    maximized: bool,
    minimized: bool,
    review: bool,
    gallery: bool,
    toast: Option<(String, Instant)>,
    hero: std::cell::OnceCell<Handle>,
    covers: [std::cell::OnceCell<Handle>; 6],
    query: String,
    tab: usize,
    engine: Option<audio::Engine>,
    current: Option<Item>,
    art: Option<Handle>,
    queue: Vec<PathBuf>,
    index: usize,
    paused: bool,
    shuffle: bool,
    repeat: bool,
    muted: bool,
    subtitles: bool,
    seeking: Option<f32>,
    frame: audio::Frame,
    lyrics: Vec<(f32, String)>,
    library: Vec<Item>,
    albums: albums::Shelf,
    dir: Option<PathBuf>,
    files: Vec<Item>,
    cancel: Arc<AtomicBool>,
    editor: text_editor::Content,
}

fn win(f: fn(window::Id) -> Work) -> Work {
    window::oldest().then(move |id| id.map_or_else(Task::none, f))
}
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
fn main() -> iced::Result {
    let _ = START.set(Instant::now());
    // Windows-only, before any threads are started. The command-line option
    // keeps the accelerated compositor available for demanding video workloads.
    #[cfg(windows)]
    if std::env::var_os("ICED_BACKEND").is_none() {
        let gpu = std::env::args_os().any(|arg| arg == "--gpu")
            || (!std::env::args_os().any(|arg| arg == "--review" || arg == "--setup")
                && !setup::requested()
                && model::Settings::load(&data_root(false)).is_ok_and(|s| s.quality == 2));
        // SAFETY: this is the first operation in main that accesses the process
        // environment and no worker has been started. Only this process is changed.
        unsafe {
            std::env::set_var(
                "ICED_BACKEND",
                if gpu {
                    "wgpu,tiny-skia"
                } else {
                    "tiny-skia,wgpu"
                },
            )
        };
    }
    #[cfg(windows)]
    {
        match std::env::args_os()
            .nth(1)
            .and_then(|s| s.into_string().ok())
            .as_deref()
        {
            Some("--refresh-shell") if shell::installed() => {
                if let Err(err) = shell::refresh_version() {
                    eprintln!("{err}");
                    std::process::exit(1)
                }
                return Ok(());
            }
            Some("--explorer") => {
                let _ = shell::monitor();
                return Ok(());
            }
            Some("--uninstall") if shell::installed() => {
                if rfd::MessageDialog::new().set_title("AERO Player").set_description("¿Desinstalar AERO Player y quitar la integración con Windows? Se conservan tus archivos y preferencias.").set_buttons(rfd::MessageButtons::YesNo).show()==rfd::MessageDialogResult::Yes && let Err(e)=shell::uninstall(){
                    rfd::MessageDialog::new().set_title("AERO Player").set_description(e.to_string()).show();
                }
                return Ok(());
            }
            _ => {}
        }
    }
    let archive_window = std::env::args_os().any(|a| a == "--zip" || a == "--extract")
        && std::env::args_os()
            .skip(1)
            .any(|p| !p.to_string_lossy().starts_with("--") && Path::new(&p).exists());
    let compact_size = Size::new(
        508.,
        if std::env::args_os().any(|a| a == "--extract") {
            400.
        } else {
            456.
        },
    );
    let preview = std::env::args_os().any(|a| a == "--quick");
    iced::application(App::new, App::update, App::view)
        .title(|app: &App| {
            if app.parcel.as_ref().is_some_and(|p| p.standalone) {
                "AERO · Archivos"
            } else if app.setup {
                "Instalar AERO Player 2"
            } else {
                "AERO Player"
            }
            .to_owned()
        })
        .theme(App::theme)
        .style(|app, _| iced::theme::Style {
            background_color: iced::Color::TRANSPARENT,
            text_color: app.ink().text,
        })
        .subscription(App::subscriptions)
        .window(window::Settings {
            icon: window::icon::from_rgba(
                include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
                128,
                128,
            )
            .ok(),
            size: if archive_window {
                compact_size
            } else if preview
                && (std::env::args_os().any(|a| a == "--compact-preview")
                    || model::Settings::load(&data_root(false)).is_ok_and(|s| s.compact_preview))
            {
                Size::new(340., 260.)
            } else if preview {
                Size::new(920., 640.)
            } else {
                Size::new(1220., 798.)
            },
            min_size: Some(if archive_window {
                compact_size
            } else if preview {
                Size::new(320., 240.)
            } else {
                Size::new(840., 590.)
            }),
            position: chrome::position(),
            transparent: true,
            #[cfg(windows)]
            platform_specific: window::settings::PlatformSpecific {
                corner_preference: window::settings::platform::CornerPreference::RoundSmall,
                ..Default::default()
            },
            decorations: false,
            exit_on_close_request: false,
            ..Default::default()
        })
        .default_font(FONT)
        .antialiasing(true)
        .run()
}
impl App {
    fn new() -> (Self, Work) {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let review = args.iter().any(|a| a == "--review");
        let root = data_root(review);
        let setup = setup::requested() || args.iter().any(|a| a == "--setup");
        #[cfg(windows)]
        if !setup && !review && shell::installed() {
            let _ = shell::refresh_version();
        }
        let mut prefs = if review || setup {
            model::Settings::default()
        } else {
            model::Settings::load(&root).unwrap_or_default()
        };
        if !review && !setup && !root.join("settings.json").exists() {
            setup::defaults(&mut prefs)
        }
        if review {
            prefs.volume = 0.;
            prefs.tutorial = false;
            if args.iter().any(|a| a == "--equipment") {
                prefs.sessions = false;
                prefs.shortcuts = false;
            }
        }
        if args.iter().any(|s| s == "--glass" || s == "--aero") {
            prefs.skin = 1
        }
        if args.iter().any(|s| s == "--fluent") {
            prefs.skin = 2
        }
        if args.iter().any(|a| a == "--light") {
            prefs.variant = 1
        }
        let page = NAV
            .iter()
            .find(|(_, _, name)| {
                args.iter()
                    .any(|a| a.to_str() == Some(&format!("--{name}")))
            })
            .map_or(Home, |v| v.0);
        let delay = if args.iter().any(|a| a == "--long") {
            6800
        } else {
            1450
        };
        let init = if review {
            Task::perform(
                async move { tokio::time::sleep(Duration::from_millis(delay)).await },
                |_| Msg::Shot,
            )
        } else {
            Task::none()
        };
        let quick = args.iter().any(|s| s == "--quick");
        #[cfg(windows)]
        let (associations, hotkeys) = if setup {
            (true, true)
        } else {
            (shell::enabled(), shell::hotkeys())
        };
        #[cfg(not(windows))]
        let (associations, hotkeys) = (false, false);
        let location = if setup {
            setup::folder().unwrap_or_default()
        } else {
            PathBuf::new()
        };
        let mut app = Self {
            parcel: None,
            quick_file: None,
            associations,
            hotkeys,
            updating: false,
            update_message: String::new(),
            benchmark: review && args.iter().any(|a| a == "--bench"),
            first: None,
            frames: 0,
            setup,
            replace_existing: setup && setup::previous(&location),
            location,
            installing: false,
            desktop_link: true,
            install_error: None,
            installed: None,
            care: Default::default(),
            d: desk::Desk::new(),
            root,
            prefs,
            page,
            past: vec![],
            future: vec![],
            size: Size::new(1220., 798.),
            dark: false,
            full: false,
            maximized: false,
            minimized: false,
            review,
            gallery: review && args.iter().any(|s| s == "--gallery"),
            toast: None,
            hero: Default::default(),
            covers: Default::default(),
            query: String::new(),
            tab: 0,
            engine: None,
            current: None,
            art: None,
            queue: vec![],
            index: 0,
            paused: false,
            shuffle: false,
            repeat: false,
            muted: false,
            subtitles: true,
            seeking: None,
            frame: Default::default(),
            lyrics: vec![],
            library: vec![],
            albums: Default::default(),
            dir: None,
            files: vec![],
            cancel: Arc::default(),
            editor: text_editor::Content::new(),
        };
        app.d.fmt = app.prefs.download_format;
        if review && args.iter().any(|s| s == "--session") {
            app.queue = (0..6).map(session).collect();
            app.start(0.);
            app.go(Player)
        }
        let file = args
            .iter()
            .filter(|a| !a.to_string_lossy().starts_with("--"))
            .map(PathBuf::from)
            .find(|p| p.exists());
        let open = file.map_or_else(Task::none, |p| {
            if quick {
                app.muted = app.prefs.silent_preview;
                app.prefs.history = false;
                app.prefs.remember = false;
                app.update(Msg::Preview(p))
            } else if args.iter().any(|a| a == "--zip" || a == "--extract") && !setup {
                let mut panel = parcel::Panel::new(
                    vec![p],
                    args.iter()
                        .any(|a| a == "--zip")
                        .then_some(app.prefs.archive_format),
                    true,
                );
                panel.auto = app.prefs.archive_close;
                app.parcel = Some(panel);
                Task::none()
            } else if args.iter().any(|a| a == "--convert") {
                app.desk(desk::Action::ToConvert(p))
            } else {
                if Kind::from(&p).media() {
                    app.go(Player)
                }
                app.update(Msg::Open(p))
            }
        });
        let lib = if review && page == Library && args.iter().any(|a| a == "--albums") {
            app.tab = 3;
            app.prefs.folders = vec![app.root.join("album-fixture")];
            app.scan(true)
        } else if app.parcel.is_some() || quick || app.prefs.folders.is_empty() {
            Task::none()
        } else {
            app.scan(false)
        };
        #[cfg(windows)]
        let check = if app.parcel.is_none()
            && !quick
            && !review
            && !setup
            && app.prefs.updates
            && shell::installed()
            && std::fs::metadata(app.root.join("update-check"))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())
                .is_none_or(|d| d.as_secs() >= 43200)
        {
            Task::perform(
                async { tokio::time::sleep(Duration::from_secs(5)).await },
                |_| Msg::AutoUpdate,
            )
        } else {
            Task::none()
        };
        #[cfg(not(windows))]
        let check = Task::none();
        (
            app,
            Task::batch([
                init,
                open,
                lib,
                check,
                iced::system::theme().map(Msg::System),
            ]),
        )
    }
    fn picture(data: &[u8]) -> Handle {
        let img = image::load_from_memory(data)
            .unwrap_or_default()
            .into_rgba8();
        Handle::from_rgba(img.width(), img.height(), img.into_raw())
    }
    fn banner(&self) -> Handle {
        self.hero
            .get_or_init(|| {
                let field =
                    image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/silk.png")))
                        .expect("luminance")
                        .into_luma8();
                let accent = self.ink().accent;
                let rgb = [accent.r, accent.g, accent.b];
                let mut data = Vec::with_capacity(field.len() * 4);
                for &v in field.as_raw() {
                    for (j, base) in [15., 16., 20.].iter().enumerate() {
                        let factor = 0.42 + rgb[j] * 0.55 + [0., 0.04, 0.11][j];
                        data.push((base + factor * v as f32) as u8)
                    }
                    data.push(if self.prefs.skin == 1 {
                        135u8.saturating_add(v)
                    } else {
                        255
                    });
                }
                Handle::from_rgba(field.width(), field.height(), data)
            })
            .clone()
    }
    fn cover(&self, n: usize) -> Handle {
        const DATA: [&[u8]; 6] = [
            include_bytes!(concat!(env!("OUT_DIR"), "/cover-0.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/cover-1.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/cover-2.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/cover-3.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/cover-4.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/cover-5.png")),
        ];
        self.covers[n]
            .get_or_init(|| Self::picture(DATA[n]))
            .clone()
    }
    fn ink(&self) -> Ink {
        Ink::new(&self.prefs, self.dark)
    }
    fn theme(&self) -> Theme {
        self.ink().theme()
    }
    fn subscriptions(&self) -> Subscription<Msg> {
        let audio_visible = self.page == Player && !self.minimized && !self.paused;
        let video = self
            .current
            .as_ref()
            .is_some_and(|item| item.kind == Kind::Video);
        let spectrum = audio_visible && !video && self.prefs.visual != 2;
        if let Some(engine) = &self.engine {
            engine.spectrum.store(spectrum, Ordering::Relaxed)
        }
        let interval = if self.parcel.as_ref().is_some_and(|p| p.progress.is_some())
            && self.engine.is_none()
        {
            150
        } else if audio_visible && self.engine.is_some() && video {
            16
        } else if spectrum && self.engine.is_some() {
            if self.prefs.motion {
                [80, 33, 25][self.prefs.quality]
            } else {
                125
            }
        } else if self.engine.is_some() && !self.paused {
            if self.minimized { 300 } else { 125 }
        } else if self.d.active.is_some()
            || self.engine.is_some()
            || self.toast.is_some()
            || self.care.running()
        {
            500
        } else if self.show_stats() {
            2000
        } else if self.d.sleep.is_some() || self.d.dirty {
            1000
        } else {
            0
        };
        Subscription::batch([
            if self.benchmark {
                window::frames().map(Msg::Frame)
            } else {
                Subscription::none()
            },
            iced::system::theme_changes().map(Msg::System),
            iced::event::listen_with(|event, status, _| match event {
                iced::Event::Window(
                    window::Event::Opened { .. }
                    | window::Event::Resized(_)
                    | window::Event::CloseRequested
                    | window::Event::Focused
                    | window::Event::FileDropped(_),
                ) => Some(Msg::Window(event)),
                iced::Event::Keyboard(keyboard::Event::KeyPressed { .. })
                    if status == iced::event::Status::Ignored =>
                {
                    Some(Msg::Window(event))
                }
                _ => None,
            }),
            if interval == 0 {
                Subscription::none()
            } else {
                iced::time::every(Duration::from_millis(interval)).map(|_| Msg::Tick)
            },
        ])
    }
    fn show_stats(&self) -> bool {
        self.parcel.is_none()
            && self.prefs.stats
            && self.page == Home
            && !self.minimized
            && !self.setup
    }
    fn collect_stats(&mut self) {
        if self.show_stats() && Instant::now() >= self.d.next_sample {
            if let Some(stats) = self.d.monitor.get_or_insert_with(desk::monitor).sample() {
                self.d.stats = stats
            }
            self.d.next_sample = Instant::now() + Duration::from_millis(1800);
        }
    }
    fn go(&mut self, p: Page) {
        if p == Paint && self.d.canvas.width() == 1 {
            self.d.board(desk::blank())
        }
        if p == Download {
            if self.d.fmt > 9 || self.d.fmt == 3 {
                self.d.fmt = self.prefs.download_format
            }
            if !self.d.preparing {
                self.d.tool_status = aero_player::tools::status();
            }
        }
        if self.page != p {
            self.albums = Default::default();
            self.d.quick = false;
            self.d.limit = 100;
            self.past.push(self.page);
            self.future.clear();
            self.page = p;
            if p != Home {
                self.d.monitor = None
            }
            self.query.clear();
            self.tab = 0
        }
    }
    fn note(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()))
    }
    fn playing(&self) -> bool {
        self.engine.is_some() && !self.paused
    }
    fn control(&self, v: audio::Control) {
        if let Some(e) = &self.engine {
            let _ = e.control.send(v);
        }
    }
    fn start(&mut self, from: f32) {
        if let Some(p) = self.queue.get(self.index).cloned() {
            self.engine = None;
            self.frame = audio::Frame {
                position: from,
                ..Default::default()
            };
            self.seeking = None;
            if self.current.as_ref().is_none_or(|t| t.path != p) {
                self.art = demo(&p).map(|i| self.cover(i));
                self.lyrics.clear();
                self.current = Some(Item {
                    title: title(&p),
                    kind: Kind::from(&p),
                    path: p.clone(),
                    ..Default::default()
                });
            }
            self.engine = Some(audio::start(
                p,
                from,
                if self.muted { 0. } else { self.prefs.volume },
                self.prefs.speed,
                self.paused,
            ));
        }
    }
    fn remember(&mut self) {
        if self.prefs.remember
            && let Some(i) = &self.current
            && i.kind == Kind::Video
        {
            let t = self.frame.position;
            if t > 1. && t + 1. < i.duration {
                self.prefs.resume.insert(i.path.clone(), t);
            } else {
                self.prefs.resume.remove(&i.path);
            }
        }
    }
    fn update(&mut self, msg: Msg) -> Work {
        match msg {
            Msg::CoverSize(n) => self.prefs.cover_size = n.clamp(112, 200),
            Msg::SleepMinutes(n) => self.prefs.sleep_minutes = n.clamp(5, 180),
            Msg::JumpSeconds(n) => self.prefs.jump_seconds = n.clamp(1, 60),
            Msg::DownloadFormat(n) if matches!(n,0..=2|4..=9) => {
                self.prefs.download_format = n;
                self.d.fmt = n
            }
            Msg::DownloadFormat(_) => {}
            Msg::ArchiveFormat(n) => self.prefs.archive_format = n.min(3),
            Msg::Parcel(a) => return self.parcel_action(a),
            Msg::QueueIndex(n) => {
                self.remember();
                self.index = n;
                self.paused = false;
                self.start(0.)
            }
            Msg::ListIndex(n) => {
                let playlist = self
                    .list_tracks()
                    .iter()
                    .filter(|p| Kind::from(p).media())
                    .cloned()
                    .collect();
                return self.update(Msg::PlaySet(playlist, n));
            }
            Msg::Frame(t) => {
                self.first.get_or_insert(t);
                self.frames += 1
            }

            Msg::Location => {
                return Task::perform(
                    async { rfd::AsyncFileDialog::new().pick_folder().await },
                    |r| r.map_or(Msg::Dismiss, |f| Msg::Located(f.path().to_path_buf())),
                );
            }
            Msg::Located(p) => {
                self.install_error = None;
                self.replace_existing = setup::previous(&p);
                self.location = p
            }
            Msg::Preview(p) => {
                self.d.quick = true;
                self.quick_file = Some(p.clone());
                self.engine = None;
                self.current = None;
                self.d.request += 1;
                self.d.busy = false;
                self.d.doc = None;
                self.d.display = None;
                self.toast = None;
                return self.update(Msg::Open(p));
            }
            Msg::Neighbour(offset) => {
                if let Some(p) = self.quick_file.clone() {
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || model::sibling(&p, offset))
                                .await
                                .ok()
                                .flatten()
                        },
                        |v| v.map_or(Msg::Dismiss, Msg::Preview),
                    );
                }
            }
            Msg::Defaults => {
                #[cfg(windows)]
                if !self.review
                    && let Err(e) = shell::defaults()
                {
                    self.note(e.to_string())
                }
            }
            Msg::Integration =>
            {
                #[cfg(windows)]
                if !self.setup && !self.review && shell::installed() {
                    let result = std::env::current_exe()
                        .map_err(anyhow::Error::from)
                        .and_then(|exe| shell::configure(&exe, self.associations, self.hotkeys));
                    self.note(result.map_or_else(
                        |e| format!("{e:#}"),
                        |_| "Preferencias del Explorador guardadas".into(),
                    ));
                }
            }
            #[cfg(windows)]
            Msg::AutoUpdate => {
                if self.prefs.updates {
                    return self.update(Msg::CheckUpdate);
                }
            }
            Msg::CheckUpdate => {
                #[cfg(windows)]
                if !self.updating && !self.setup && !self.review && shell::installed() {
                    self.updating = true;
                    self.update_message = "Buscando actualizaciones en GitHub…".into();
                    return Task::perform(upgrade::check(), |r| {
                        Msg::Updated(r.map_err(|e| format!("{e:#}")))
                    });
                }
            }
            #[cfg(windows)]
            Msg::Updated(result) => {
                self.updating = false;
                if result.is_ok() {
                    let _ = std::fs::create_dir_all(&self.root);
                    let _ =
                        std::fs::write(self.root.join("update-check"), env!("CARGO_PKG_VERSION"));
                }
                self.update_message = result.unwrap_or_else(|e| e);
                if self.update_message.starts_with("Versión") || self.page == Settings {
                    self.note(self.update_message.clone())
                }
            }
            Msg::Install => {
                if self.setup && !self.installing && !self.review {
                    let dest = self.location.clone();
                    let upgrade = self.replace_existing;
                    let (skin, v) = (self.prefs.skin, self.prefs.variant);
                    self.installing = true;
                    self.install_error = None;
                    #[cfg(windows)]
                    let (desktop, assoc, keys) =
                        (self.desktop_link, self.associations, self.hotkeys);
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || -> anyhow::Result<PathBuf> {
                                let app = if upgrade {
                                    setup::upgrade(&std::env::current_exe()?, &dest)
                                } else {
                                    setup::install(&std::env::current_exe()?, &dest, skin, v)
                                }?;
                                #[cfg(windows)]
                                {
                                    shell::register_install(&app, desktop)?;
                                    shell::configure(&app, assoc, keys)?;
                                }
                                Ok(app)
                            })
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|r| r.map_err(|e| format!("{e:#}")))
                        },
                        Msg::Installed,
                    );
                }
            }
            Msg::Installed(r) => {
                self.installing = false;
                match r {
                    Ok(p) => self.installed = Some(p),
                    Err(e) => {
                        self.replace_existing = setup::previous(&self.location);
                        self.install_error = Some(e);
                    }
                }
            }
            Msg::LaunchInstalled => {
                if let Some(exe) = &self.installed {
                    match std::process::Command::new(exe).spawn() {
                        Ok(_) => return iced::exit(),
                        Err(e) => self.note(e.to_string()),
                    }
                }
            }

            Msg::Care(a) => return self.care_update(a),
            Msg::Desk(a) => return self.desk(a),
            Msg::Maximized(v) => self.maximized = v,
            Msg::System(m) => self.dark = m == iced::theme::Mode::Dark,
            Msg::Window(iced::Event::Window(e)) => match e {
                window::Event::CloseRequested => return self.update(Msg::Exit),
                window::Event::Focused => self.minimized = false,
                window::Event::Opened { size, .. } => {
                    self.collect_stats();
                    self.size = size;
                    return chrome::material(self.prefs.acrylic());
                }
                window::Event::Resized(size) => {
                    self.minimized = size.width < 1. || size.height < 1.;
                    if self.minimized {
                        return Task::none();
                    }
                    self.size = size;
                    return win(|id| window::is_maximized(id).map(Msg::Maximized));
                }
                window::Event::FileDropped(p) => {
                    if self.parcel.is_some() || self.albums.dialog.is_some() {
                        return Task::none();
                    }
                    return if self.page == Convert {
                        self.desk(desk::Action::Inputs(vec![p]))
                    } else {
                        self.update(Msg::Open(p))
                    };
                }
                _ => {}
            },
            Msg::Window(iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                ..
            })) => {
                use keyboard::{Key, key::Named};
                if self.parcel.is_some() {
                    if matches!(key.as_ref(), Key::Named(Named::Escape)) {
                        return self.parcel_action(parcel::Action::Close);
                    }
                    return Task::none();
                }
                if matches!(self.page, Recover | Clean)
                    && self.care.confirming()
                    && matches!(key.as_ref(), Key::Named(Named::Escape))
                {
                    return self.care_update(care::Action::Cancel);
                }
                if self.albums.dialog.is_some() {
                    if matches!(key.as_ref(), Key::Named(Named::Escape)) {
                        self.albums.dialog = None
                    }
                    return Task::none();
                }
                if self.quick_file.is_some() {
                    return match key.as_ref() {
                        Key::Named(Named::Escape | Named::Space) => self.update(Msg::Exit),
                        Key::Named(Named::ArrowRight | Named::ArrowDown) => {
                            self.update(Msg::Neighbour(1))
                        }
                        Key::Named(Named::ArrowLeft | Named::ArrowUp) => {
                            self.update(Msg::Neighbour(-1))
                        }
                        _ => Task::none(),
                    };
                }
                let m = match key.as_ref() {
                    Key::Character("k") if modifiers.command() => Msg::Go(Search),
                    Key::Character("o") if modifiers.command() => Msg::Pick,
                    Key::Named(Named::Escape | Named::Space) if self.d.quick => {
                        self.d.quick = false;
                        Msg::Back
                    }
                    Key::Named(Named::Escape) if self.full => Msg::Full,
                    Key::Named(Named::Escape) => Msg::Back,
                    Key::Named(Named::F11) => Msg::Full,
                    Key::Named(Named::Space) => Msg::Pause,
                    Key::Named(dir @ (Named::ArrowLeft | Named::ArrowRight))
                        if modifiers.shift() && self.current.is_some() =>
                    {
                        let sign = if dir == Named::ArrowLeft { -1. } else { 1. };
                        let end = self.current.as_ref().map_or(0., |t| t.duration);
                        if end <= 0. {
                            return Task::none();
                        }
                        desk::Action::Jump(
                            (self.frame.position + sign * self.prefs.jump_seconds as f32)
                                .clamp(0., (end - 0.1).max(0.)),
                        )
                        .into()
                    }
                    Key::Named(Named::ArrowRight) => Msg::Skip(1),
                    Key::Named(Named::ArrowLeft) => Msg::Skip(-1),
                    _ => return Task::none(),
                };
                return self.update(m);
            }
            Msg::Window(_) => {}
            Msg::Go(p) => {
                if p == Lists && self.page == Home {
                    self.go(p);
                    self.tab = 1
                } else {
                    self.go(p)
                }
                if p == Clean && !self.review && !self.care.running() {
                    return self.care_update(care::Action::Run(care::Command::Memory(false)));
                }
                if p == Search {
                    return iced::widget::operation::focus("query");
                }
            }
            Msg::Back
                if self.page == Library && self.tab == 3 && self.albums.selected.is_some() =>
            {
                self.albums.selected = None;
            }
            Msg::Back => {
                if let Some(p) = self.past.pop() {
                    self.albums = Default::default();
                    self.future.push(self.page);
                    self.page = p;
                    if p != Home {
                        self.d.monitor = None
                    }
                    self.tab = 0;
                    self.query.clear()
                }
            }
            Msg::Forward => {
                if let Some(p) = self.future.pop() {
                    self.albums = Default::default();
                    self.past.push(self.page);
                    self.page = p;
                    if p != Home {
                        self.d.monitor = None
                    }
                    self.tab = 0;
                    self.query.clear()
                }
            }
            Msg::Expand => self.prefs.expanded = !self.prefs.expanded,
            Msg::Drag => return win(window::drag),
            Msg::Max => return win(window::toggle_maximize),
            Msg::Min => {
                self.minimized = true;
                return win(|id| window::minimize(id, true));
            }
            Msg::Exit => {
                if self.care.running() {
                    self.note(
                        self.ink()
                            .tr("Cancelando la tarea. Cierra de nuevo al terminar."),
                    );
                    return self.care_update(care::Action::Cancel);
                }
                if self.parcel.is_some() {
                    return self.parcel_action(parcel::Action::Close);
                }
                if let Some((_, _, s)) = &self.d.active {
                    s.cancel.store(true, Ordering::Relaxed);
                    self.d.jobs.clear();
                    self.note("Cancelando la tarea. Cierra de nuevo al terminar.");
                    return Task::none();
                }
                if self.installing {
                    return Task::none();
                }
                self.cancel.store(true, Ordering::Relaxed);
                if self.quick_file.is_some() {
                    return iced::exit();
                }
                self.draft();
                self.remember();
                self.engine = None;
                if !self.review
                    && !self.setup
                    && let Err(e) = self.prefs.save(&self.root)
                {
                    self.note(format!("Error al guardar ajustes · {e}"));
                }
                return iced::exit();
            }
            Msg::Full => {
                self.full = !self.full;
                return if self.full {
                    win(|id| window::set_mode(id, window::Mode::Fullscreen))
                } else {
                    win(|id| window::set_mode(id, window::Mode::Windowed))
                };
            }
            Msg::Shot => {
                if self.benchmark
                    && let Some(first) = self.first
                    && let Some(start) = START.get()
                {
                    let mut sys = sysinfo::System::new();
                    if let Ok(pid) = sysinfo::get_current_pid() {
                        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
                        let report = format!(
                            "first_redraw_ms={}\nworking_set_bytes={}\nredraws_per_second={:.1}\n",
                            first.saturating_duration_since(*start).as_millis(),
                            sys.process(pid).map_or(0, |p| p.memory()),
                            self.frames as f32 / first.elapsed().as_secs_f32()
                        );
                        let _ = std::fs::create_dir_all(&self.root);
                        let _ = std::fs::write(self.root.join("benchmark.txt"), report);
                    }
                }
                return win(|id| window::screenshot(id).map(Msg::Snapshot));
            }
            Msg::Snapshot(s) => {
                let _ = std::fs::create_dir_all(&self.root);
                let _ = image::save_buffer(
                    self.root.join(format!(
                        "{}-{}.png",
                        self.prefs.skin,
                        if self.setup {
                            "setup"
                        } else {
                            NAV[self.page as usize].2
                        }
                    )),
                    &s.rgba,
                    s.size.width,
                    s.size.height,
                    image::ColorType::Rgba8,
                );
                if self.gallery {
                    let mut index = self.page as usize + 1;
                    if index == NAV.len() {
                        if self.prefs.skin == 2 {
                            return iced::exit();
                        }
                        index = 0;
                        self.prefs.skin += 1;
                    }
                    self.go(NAV[index].0);
                    let wait = Task::perform(
                        async { tokio::time::sleep(Duration::from_millis(330)).await },
                        |_| Msg::Shot,
                    );
                    return Task::batch([wait, chrome::material(self.prefs.acrylic())]);
                }
                return iced::exit();
            }
            Msg::Subtitle => self.subtitles = !self.subtitles,
            Msg::Pick => {
                return Task::perform(
                    async { rfd::AsyncFileDialog::new().pick_file().await },
                    |f| f.map_or(Msg::Dismiss, |p| Msg::Open(p.path().into())),
                );
            }
            Msg::PickFolder => {
                return Task::perform(
                    async { rfd::AsyncFileDialog::new().pick_folder().await },
                    |f| {
                        f.map_or(Msg::Dismiss, |p| {
                            desk::Action::AddFolder(p.path().into()).into()
                        })
                    },
                );
            }
            Msg::Open(p) => {
                if self.quick_file.is_some() && self.quick_file.as_ref() != Some(&p) {
                    return self.update(Msg::Preview(p));
                }
                if p.is_dir() {
                    return self.desk(desk::Action::Browse(p));
                }
                if Kind::from(&p).media() {
                    if Kind::from(&p) == Kind::Video || self.d.quick {
                        let quick = self.d.quick;
                        self.go(Player);
                        self.d.quick = quick
                    }
                    return self.update(Msg::PlaySet(vec![p], 0));
                }
                let quick = self.d.quick;
                let load = self.desk(desk::Action::Load(p));
                self.d.quick = quick;
                return load;
            }
            Msg::PlaySet(q, i) => {
                self.remember();
                self.queue = q;
                self.index = i;
                let from = self
                    .queue
                    .get(i)
                    .filter(|_| self.prefs.remember && !self.d.quick)
                    .and_then(|p| self.prefs.resume.get(p))
                    .copied()
                    .unwrap_or_default();
                self.paused = self.prefs.start_paused && !self.d.quick;
                self.start(from)
            }
            Msg::Pause => {
                if self.engine.is_some() {
                    self.paused = !self.paused;
                    self.control(audio::Control::Pause(self.paused))
                } else if !self.queue.is_empty() {
                    self.paused = false;
                    self.start(0.)
                } else {
                    return self.update(Msg::Pick);
                }
            }
            Msg::Stop => {
                self.remember();
                self.engine = None;
                self.current = None;
                self.frame = Default::default();
                self.art = None;
                self.lyrics.clear()
            }
            Msg::Skip(delta) => {
                if !self.queue.is_empty() {
                    self.remember();
                    let len = self.queue.len();
                    let delta = if self.shuffle && len > 1 {
                        1 + chrono::Local::now().timestamp_subsec_millis() as i32 % (len as i32 - 1)
                    } else {
                        delta
                    };
                    self.index = (self.index as i32 + delta).rem_euclid(len as i32) as usize;
                    self.paused = false;
                    self.start(0.)
                }
            }
            Msg::Level(v) => {
                self.prefs.volume = v;
                self.muted = false;
                self.control(audio::Control::Level(v))
            }
            Msg::Mute => {
                self.muted = !self.muted;
                self.control(audio::Control::Level(if self.muted {
                    0.
                } else {
                    self.prefs.volume
                }))
            }
            Msg::Speed => {
                self.prefs.speed = if self.prefs.speed >= 2. {
                    0.5
                } else {
                    self.prefs.speed + 0.25
                };
                self.control(audio::Control::Speed(self.prefs.speed))
            }
            Msg::Seek(t) => self.seeking = Some(t),
            Msg::SeekDone => {
                if let Some(t) = self.seeking.take() {
                    self.start(t)
                }
            }
            Msg::Heart(p) => {
                if self.prefs.favorites.contains(&p) {
                    self.prefs.favorites.retain(|v| v != &p)
                } else {
                    self.prefs.favorites.push(p)
                }
            }
            Msg::Shuffle => self.shuffle = !self.shuffle,
            Msg::Repeat => self.repeat = !self.repeat,
            Msg::Visual => self.prefs.visual = (self.prefs.visual + 1) % 3,
            Msg::Skin(n) => {
                self.hero.take();
                self.prefs.skin = n;
                self.prefs.variant = 0;
                self.prefs.accent.clear();
                return chrome::material(self.prefs.acrylic());
            }
            Msg::Variant(n) => {
                self.hero.take();
                self.prefs.variant = n;
                self.prefs.accent.clear()
            }
            Msg::Toggle(k) => {
                let b = match k {
                    "english" => &mut self.prefs.english,
                    "translucent" => &mut self.prefs.translucent,
                    "archive_close" => &mut self.prefs.archive_close,
                    "compact_preview" => &mut self.prefs.compact_preview,
                    "silent_preview" => &mut self.prefs.silent_preview,
                    "start_paused" => &mut self.prefs.start_paused,
                    "hide_timer" => &mut self.prefs.hide_timer,
                    "date" => &mut self.prefs.show_date,
                    "shortcuts" => &mut self.prefs.shortcuts,
                    "recent" => &mut self.prefs.show_recent,
                    "compact" => &mut self.prefs.compact,
                    "torrents" => &mut self.prefs.torrents,
                    "updates" => &mut self.prefs.updates,
                    "associations" => &mut self.associations,
                    "desktop" => &mut self.desktop_link,
                    "keys" => &mut self.hotkeys,
                    "art" => &mut self.prefs.show_art,
                    "sessions" => &mut self.prefs.sessions,
                    "stats" => &mut self.prefs.stats,
                    "motion" => &mut self.prefs.motion,
                    "task_history" => &mut self.prefs.task_history,
                    "history" => &mut self.prefs.history,
                    _ => &mut self.prefs.remember,
                };
                *b = !*b;
                if k == "translucent" {
                    return chrome::material(self.prefs.acrylic());
                }
                if k == "stats" && !self.prefs.stats {
                    self.d.monitor = None
                }
                if k == "torrents" && !self.prefs.torrents {
                    self.d
                        .jobs
                        .retain(|(j, _)| !matches!(j, jobs::Job::Torrent(..)));
                    if let Some((jobs::Job::Torrent(..), _, progress)) = &self.d.active {
                        progress.cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
            Msg::AlbumAction(a) => return self.album_action(a),
            Msg::AlbumArt(key, id, handle) => {
                return self.albums.finish(key, id, handle, &self.library);
            }
            Msg::AlbumPage(n) => {
                if n < self.albums.pages() {
                    self.albums.page = n;
                    return self.albums.load(&self.library);
                }
            }
            Msg::Album(n) => {
                self.albums.selected = n;
                self.d.limit = 100
            }
            Msg::AlbumPlay(n) => {
                if let Some(id) = self.albums.selected
                    && let Some(a) = self.albums.albums.get(id)
                    && n < a.tracks.len()
                {
                    let queue = a
                        .tracks
                        .iter()
                        .map(|&idx| self.library[idx].path.clone())
                        .collect();
                    return self.update(Msg::PlaySet(queue, n));
                }
            }
            Msg::Query(s) => {
                self.query = s;
                if self.page == Library && self.tab == 3 {
                    self.albums.filter(&self.library, &self.query);
                    return self.albums.load(&self.library);
                }
            }
            Msg::Tab(i) => {
                self.tab = i;
                if self.page == Library {
                    self.d.limit = 100;
                    self.albums = Default::default();
                    if i == 3 {
                        return self.rebuild_albums();
                    }
                }
            }
            Msg::Dismiss => {
                self.toast = None;
                self.d.quick = self.quick_file.is_some()
            }
            Msg::Tick => {
                self.collect_stats();
                if self.d.last_draft.elapsed().as_secs() >= 60 {
                    self.draft()
                }
                if self.d.sleep.is_some_and(|t| Instant::now() >= t) {
                    self.d.sleep = None;
                    if self.playing() {
                        return self.update(Msg::Pause);
                    }
                }

                if self
                    .toast
                    .as_ref()
                    .is_some_and(|(_, t)| t.elapsed().as_secs() >= 5)
                {
                    self.toast = None
                }
                if let Some(e) = &self.engine
                    && let Ok(f) = e.state.try_lock()
                {
                    self.frame = f.clone()
                }
                if let Some(status) = self.engine.as_ref().and_then(|e| e.events.try_recv().ok()) {
                    match status {
                        audio::Status::Ready(i, l, a) => {
                            self.prefs.visit(&i.path);
                            self.current = Some(*i);
                            self.lyrics = l;
                            if a.is_some() {
                                self.art = a
                            }
                        }
                        audio::Status::Failed(s) => {
                            self.engine = None;
                            self.note(s)
                        }
                        audio::Status::End => {
                            self.remember();
                            self.engine = None;
                            if self.repeat || self.index + 1 < self.queue.len() || self.shuffle {
                                return self.update(Msg::Skip(1));
                            }
                            self.paused = true
                        }
                    }
                }
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests;

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod chrome;
mod desk;
mod glass;
mod paint;
mod setup;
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
    Settings,
    Queue,
    Tasks,
    Create,
    Search,
}
use Page::*;
const NAV: [(Page, &str, &str); 14] = [
    (Home, "Inicio", "home"),
    (Library, "Biblioteca", "library"),
    (Files, "Archivos", "folder"),
    (Paint, "Paint", "brush"),
    (Player, "Reproductor", "player"),
    (Viewer, "Visor", "photo"),
    (Convert, "Conversor", "convert"),
    (Download, "Descargas", "download"),
    (Lists, "Listas", "list"),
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
    QueueIndex(usize),
    ListIndex(usize),
    Frame(Instant),
    Install,
    Location,
    Located(PathBuf),
    Installed(Result<PathBuf, String>),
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
    setup: bool,
    location: PathBuf,
    installing: bool,
    installed: Option<PathBuf>,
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
    review: bool,
    gallery: bool,
    toast: Option<(String, Instant)>,
    hero: Handle,
    covers: Vec<Handle>,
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
    iced::application(App::new, App::update, App::view)
        .title("AERO Player")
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
            size: Size::new(1220., 798.),
            min_size: Some(Size::new(840., 590.)),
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
        let mut prefs = if review || setup {
            model::Settings::default()
        } else {
            model::Settings::load(&root).unwrap_or_default()
        };
        if !review && !setup && !root.join("settings.json").exists() {
            setup::defaults(&mut prefs)
        }
        let pic = |im: image::RgbaImage| Handle::from_rgba(im.width(), im.height(), im.into_raw());
        let hero = pic(
            image::load_from_memory(include_bytes!("../assets/sunset.png"))
                .unwrap_or_default()
                .into_rgba8(),
        );
        let sheet =
            image::load_from_memory(include_bytes!("../assets/covers.png")).unwrap_or_default();
        let covers = (0..6)
            .map(|i| {
                pic(sheet
                    .crop_imm(i % 3 * 512, i / 3 * 512, 512, 512)
                    .into_rgba8())
            })
            .collect();
        if review {
            prefs.volume = 0.;
            prefs.tutorial = false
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
        let mut app = Self {
            benchmark: review && args.iter().any(|a| a == "--bench"),
            first: None,
            frames: 0,
            setup,
            location: setup::folder().unwrap_or_default(),
            installing: false,
            installed: None,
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
            review,
            gallery: review && args.iter().any(|s| s == "--gallery"),
            toast: None,
            hero,
            covers,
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
            dir: None,
            files: vec![],
            cancel: Arc::default(),
            editor: text_editor::Content::new(),
        };
        if review && args.iter().any(|s| s == "--session") {
            app.queue = (0..6).map(session).collect();
            app.start(0.);
            app.go(Player)
        }
        let open = args
            .iter()
            .map(PathBuf::from)
            .find(|p| p.exists())
            .map_or_else(Task::none, |p| app.update(Msg::Open(p)));
        let lib = if app.prefs.folders.is_empty() {
            Task::none()
        } else {
            app.scan(false)
        };
        (
            app,
            Task::batch([init, open, lib, iced::system::theme().map(Msg::System)]),
        )
    }
    fn ink(&self) -> Ink {
        Ink::new(&self.prefs, self.dark)
    }
    fn theme(&self) -> Theme {
        self.ink().theme()
    }
    fn subscriptions(&self) -> Subscription<Msg> {
        let fast = self.engine.is_some() && !self.paused && self.page == Player;
        let interval = if fast {
            16
        } else if self.engine.is_some() {
            125
        } else {
            500
        };
        Subscription::batch([
            if self.benchmark {
                window::frames().map(Msg::Frame)
            } else {
                Subscription::none()
            },
            iced::system::theme_changes().map(Msg::System),
            iced::event::listen().map(Msg::Window),
            iced::time::every(Duration::from_millis(interval)).map(|_| Msg::Tick),
        ])
    }
    fn go(&mut self, p: Page) {
        if p == Paint && self.d.canvas.width() == 1 {
            self.d.board(desk::blank())
        }
        if p == Download {
            if self.d.fmt > 9 || self.d.fmt == 3 {
                self.d.fmt = 0
            }
            if !self.d.preparing {
                self.d.tool_status = aero_player::tools::status();
            }
        }
        if self.page != p {
            self.d.quick = false;
            self.d.limit = 100;
            self.past.push(self.page);
            self.future.clear();
            self.page = p;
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
            self.art = demo(&p).and_then(|i| self.covers.get(i).cloned());
            self.lyrics.clear();
            self.current = Some(Item {
                title: title(&p),
                kind: Kind::from(&p),
                path: p.clone(),
                ..Default::default()
            });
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
            Msg::Located(p) => self.location = p,
            Msg::Install => {
                if self.setup && !self.installing && !self.review {
                    let dest = self.location.clone();
                    let (skin, v) = (self.prefs.skin, self.prefs.variant);
                    self.installing = true;
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                setup::install(&std::env::current_exe()?, &dest, skin, v)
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
                    Err(e) => self.note(e),
                }
            }

            Msg::Desk(a) => return self.desk(a),
            Msg::Maximized(v) => self.maximized = v,
            Msg::System(m) => self.dark = m == iced::theme::Mode::Dark,
            Msg::Window(iced::Event::Window(e)) => match e {
                window::Event::CloseRequested => return self.update(Msg::Exit),
                window::Event::Opened { size, .. } => {
                    self.size = size;
                    return chrome::material(self.prefs.skin == 1);
                }
                window::Event::Resized(size) => {
                    self.size = size;
                    return win(|id| window::is_maximized(id).map(Msg::Maximized));
                }
                window::Event::FileDropped(p) => {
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
                if p == Search {
                    return iced::widget::operation::focus("query");
                }
            }
            Msg::Back => {
                if let Some(p) = self.past.pop() {
                    self.future.push(self.page);
                    self.page = p;
                    self.tab = 0;
                    self.query.clear()
                }
            }
            Msg::Forward => {
                if let Some(p) = self.future.pop() {
                    self.past.push(self.page);
                    self.page = p;
                    self.tab = 0;
                    self.query.clear()
                }
            }
            Msg::Expand => self.prefs.expanded = !self.prefs.expanded,
            Msg::Drag => return win(window::drag),
            Msg::Max => return win(window::toggle_maximize),
            Msg::Min => return win(|id| window::minimize(id, true)),
            Msg::Exit => {
                if let Some((_, _, s)) = &self.d.active {
                    s.cancel.store(true, Ordering::Relaxed);
                    self.d.jobs.clear();
                    self.note("Cancelando la tarea. Cierra de nuevo al terminar.");
                    return Task::none();
                }
                if self.installing {
                    return Task::none();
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
                    return Task::batch([wait, chrome::material(self.prefs.skin == 1)]);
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
                self.paused = false;
                let from = self
                    .queue
                    .get(i)
                    .and_then(|p| self.prefs.resume.get(p))
                    .copied()
                    .unwrap_or_default();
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
                self.prefs.skin = n;
                self.prefs.variant = 0;
                self.prefs.accent.clear();
                return chrome::material(n == 1);
            }
            Msg::Variant(n) => {
                self.prefs.variant = n;
                self.prefs.accent.clear()
            }
            Msg::Toggle(k) => {
                let b = match k {
                    "art" => &mut self.prefs.show_art,
                    "sessions" => &mut self.prefs.sessions,
                    "stats" => &mut self.prefs.stats,
                    "motion" => &mut self.prefs.motion,
                    "history" => &mut self.prefs.history,
                    _ => &mut self.prefs.remember,
                };
                *b = !*b
            }
            Msg::Query(s) => self.query = s,
            Msg::Tab(i) => self.tab = i,
            Msg::Dismiss => {
                self.toast = None;
                self.d.quick = false
            }
            Msg::Tick => {
                if self.prefs.stats
                    && let Ok(stats) = self.d.monitor.try_recv()
                {
                    self.d.stats = stats
                }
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

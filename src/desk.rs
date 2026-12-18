use super::*;
use crate::{
    document::Document,
    jobs::{Job, Progress},
    paint::Mark,
};
use anyhow::{Context, Result, ensure};
use std::collections::VecDeque;
use std::io::Read;

#[derive(Debug, Clone)]
pub enum Action {
    ListLoad,
    ListReady(String, Result<Arc<jobs::Videos>, String>),
    ListCheck(Option<usize>, bool),
    ListPage(usize),
    FrameEdit,
    AddFolder(PathBuf),
    Remove(PathBuf),
    Scan,
    Scanned(Result<Vec<Item>, String>),
    Browse(PathBuf),
    Listed(PathBuf, Result<Vec<Item>, String>),
    Load(PathBuf),
    Sheet(u32),
    #[cfg(windows)]
    Ocr,
    #[cfg(windows)]
    Recognized(u64, Result<String, String>),
    Loaded(u64, Result<Document, String>),
    Edit(text_editor::Action),
    New(&'static str),
    Save(&'static str),
    Saved(Result<PathBuf, String>),
    Draw(Mark),
    Tool(usize),
    Color(u32),
    Width(f32),
    Image(&'static str),
    Undo,
    Select,
    Inputs(Vec<PathBuf>),
    Clear,
    Format(usize),
    Resolution(u16),
    Prepare,
    Prepared(Result<String, String>),
    Destination,
    Dest(Option<PathBuf>),
    Field(&'static str, String),
    Enqueue(&'static str),
    Finished(Result<PathBuf, String>),
    PauseJob,
    Cancel,
    Retry,
    Root,
    Quick,
    ShellJob(PathBuf, bool),
    ToConvert(PathBuf),
    PickTheme,
    SelectList,
    ChooseList(String),
    RemoveTrack(usize),
    NewList,
    AddTrack(PathBuf),
    DeleteList,
    Import(PathBuf),
    Imported(String, Result<Vec<PathBuf>, String>),
    ClearHistory,
    ClearLogs,
    Sort(usize),
    More,
    Jump(f32),
    Quality(usize),
    Opacity(f32),
    ThemeFile(PathBuf),
    ImportTheme(Result<(usize, usize, String, bool, f32), String>),
    Timer,
    Help,
}
use Action as A;
impl From<Action> for Msg {
    fn from(v: Action) -> Msg {
        Msg::Desk(v)
    }
}
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub cpu: String,
    pub usage: f32,
    pub ram: u64,
    pub used: u64,
    pub disks: Vec<(String, u64, u64)>,
    pub os: String,
}
pub struct Monitor {
    request: std::sync::mpsc::SyncSender<()>,
    output: std::sync::mpsc::Receiver<Stats>,
}
impl Monitor {
    pub fn sample(&self) -> Option<Stats> {
        let latest = self.output.try_recv().ok();
        let _ = self.request.try_send(());
        latest
    }
}
fn monitor() -> Monitor {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let (request, work) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        if work.recv().is_err() {
            return;
        }
        let mut sys = sysinfo::System::new();
        sys.refresh_cpu_all();
        let os = sysinfo::System::long_os_version().unwrap_or_default();
        let cpu = sys
            .cpus()
            .first()
            .map(|v| v.brand().trim().to_owned())
            .unwrap_or_default();
        let disks: Vec<_> = sysinfo::Disks::new_with_refreshed_list()
            .iter()
            .map(|d| {
                (
                    d.mount_point().display().to_string(),
                    d.available_space(),
                    d.total_space(),
                )
            })
            .collect();
        loop {
            sys.refresh_memory();
            sys.refresh_cpu_usage();
            if tx
                .send(Stats {
                    cpu: cpu.clone(),
                    usage: sys.global_cpu_usage(),
                    ram: sys.total_memory(),
                    used: sys.used_memory(),
                    os: os.clone(),
                    disks: disks.clone(),
                })
                .is_err()
                || work.recv().is_err()
            {
                break;
            }
        }
    });
    Monitor {
        request,
        output: rx,
    }
}
pub struct Desk {
    pub stats: Stats,
    pub monitor: Monitor,
    pub next_sample: Instant,
    pub scanning: bool,
    pub busy: bool,
    pub request: u64,
    pub doc: Option<Document>,
    pub display: Option<Handle>,
    pub canvas: Arc<image::RgbaImage>,
    pub board: Handle,
    pub undo: Vec<crate::paint::Undo>,
    pub tool: usize,
    pub color: u32,
    pub width: f32,
    pub inputs: Vec<PathBuf>,
    pub fmt: usize,
    pub resolution: u16,
    pub preparing: bool,
    pub tool_status: String,
    pub videos: Arc<jobs::Videos>,
    pub fetching: bool,
    pub list_page: usize,
    pub links: String,
    pub password: String,
    pub member: String,
    pub start: String,
    pub end: String,
    pub list: String,
    pub name: String,
    pub jobs: VecDeque<(Job, PathBuf)>,
    pub active: Option<(Job, PathBuf, Progress)>,
    pub retry: Option<(Job, PathBuf)>,
    pub results: Vec<PathBuf>,
    pub sort: usize,
    pub reverse: bool,
    pub limit: usize,
    pub sleep: Option<Instant>,
    pub help: bool,
    pub dirty: bool,
    pub last_draft: Instant,
    pub quick: bool,
}
struct Pixels(Arc<image::RgbaImage>);
impl AsRef<[u8]> for Pixels {
    fn as_ref(&self) -> &[u8] {
        self.0.as_raw().as_slice()
    }
}
fn handle(r: &Arc<image::RgbaImage>) -> Handle {
    Handle::from_rgba(
        r.width(),
        r.height(),
        bytes::Bytes::from_owner(Pixels(r.clone())),
    )
}
pub fn blank() -> Arc<image::RgbaImage> {
    Arc::new(image::RgbaImage::from_pixel(
        1200,
        750,
        image::Rgba([255; 4]),
    ))
}
impl Desk {
    pub fn new() -> Self {
        let canvas = Arc::new(image::RgbaImage::from_pixel(1, 1, image::Rgba([255; 4])));
        Self {
            stats: Stats::default(),
            monitor: monitor(),
            next_sample: Instant::now(),
            scanning: false,
            busy: false,
            request: 0,
            doc: None,
            display: None,
            board: handle(&canvas),
            canvas,
            undo: vec![],
            tool: 0,
            color: 0x15151b,
            width: 4.,
            inputs: vec![],
            fmt: 0,
            resolution: 0,
            preparing: false,
            tool_status: String::new(),
            videos: Default::default(),
            fetching: false,
            list_page: 0,
            links: String::new(),
            password: String::new(),
            member: String::new(),
            start: String::new(),
            end: String::new(),
            list: String::new(),
            name: String::new(),
            jobs: VecDeque::new(),
            active: None,
            retry: None,
            results: vec![],
            sort: 0,
            reverse: false,
            limit: 100,
            sleep: None,
            help: false,
            dirty: false,
            last_draft: Instant::now(),
            quick: false,
        }
    }
    pub fn board(&mut self, img: Arc<image::RgbaImage>) {
        self.board = handle(&img);
        self.canvas = img
    }
}
pub fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
    done: impl Fn(Result<T, String>) -> Action + Send + 'static,
) -> Work {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(work)
                .await
                .map_err(|e| e.to_string())
                .and_then(|v| v.map_err(|e| format!("{e:#}")))
        },
        move |res| done(res).into(),
    )
}
impl App {
    pub fn scan(&mut self, refresh: bool) -> Work {
        if self.d.scanning {
            return Task::none();
        }
        self.d.scanning = true;
        self.cancel = Arc::default();
        let stop = self.cancel.clone();
        let folders = self.prefs.folders.clone();
        let root = self.root.clone();
        blocking(
            move || model::library(&root, &folders, refresh, "", &stop),
            A::Scanned,
        )
    }
    pub fn destination(&self) -> Option<PathBuf> {
        self.prefs.destination.clone().or_else(|| {
            directories::UserDirs::new()?
                .download_dir()
                .map(PathBuf::from)
        })
    }
    fn run_next(&mut self) -> Work {
        if self.d.active.is_some() {
            return Task::none();
        }
        if let Some((job, dest)) = self.d.jobs.pop_front() {
            let progress = Progress::default();
            self.d.active = Some((job.clone(), dest.clone(), progress.clone()));
            return Task::perform(jobs::run(job, dest, progress), |r| {
                A::Finished(r.map_err(|e| format!("{e:#}"))).into()
            });
        }
        Task::none()
    }
    fn enqueue(&mut self, mode: &str) -> Result<()> {
        let mut batch = vec![];
        let fmt = jobs::FORMATS[self.d.fmt].to_string();
        let paths = &self.d.inputs;
        let pwd = self.d.password.clone();
        match mode {
            "torrent" => {
                ensure!(self.prefs.torrents, "BitTorrent está desactivado");
                let doc = self.d.doc.as_ref().context("Abre un torrent")?;
                batch.push(Job::Torrent(
                    doc.item.path.clone(),
                    self.d.member.clone(),
                    doc.torrent.context("Metadatos no disponibles")?,
                ))
            }
            "dl" => {
                ensure!(!self.d.preparing, "Espera a que termine la preparación.");
                ensure!(
                    !self.d.fetching,
                    "Espera a que termine la lectura de la lista"
                );
                if !self.d.videos.is_empty() {
                    for (_, url, on) in self.d.videos.iter() {
                        if *on {
                            batch.push(Job::Download(url.clone(), fmt.clone(), self.d.resolution))
                        }
                    }
                    ensure!(!batch.is_empty(), "Selecciona algún vídeo de la lista");
                } else {
                    for s in self
                        .d
                        .links
                        .split_whitespace()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        ensure!(
                            jobs::youtube_list(s).is_none(),
                            "Pulsa Ver lista con un único enlace de YouTube"
                        );
                        jobs::check_link(s)?;
                        batch.push(Job::Download(s.to_owned(), fmt.clone(), self.d.resolution))
                    }
                }
            }
            "zip" | "tar" | "7z" | "xz" => {
                ensure!(!paths.is_empty(), "Añade archivos primero");
                batch.push(if mode == "7z" {
                    Job::Seven(paths.clone(), pwd)
                } else if mode == "xz" {
                    Job::TarXz(paths.clone())
                } else if mode == "zip" {
                    Job::Zip(paths.clone(), pwd)
                } else {
                    Job::Tar(paths.clone())
                })
            }
            "extract" => {
                let p = &self.d.doc.as_ref().context("Abre un comprimido")?.item.path;
                batch.push(if self.d.member.is_empty() {
                    Job::Extract(p.clone(), pwd)
                } else {
                    Job::Selected(
                        p.clone(),
                        pwd,
                        self.d.member.trim_end_matches('/').to_owned(),
                    )
                })
            }
            _ => {
                let trim = if self.d.start.is_empty() && self.d.end.is_empty() {
                    None
                } else {
                    let a = self
                        .d
                        .start
                        .parse::<f32>()
                        .context("Indica el inicio en segundos")?;
                    let b = self
                        .d
                        .end
                        .parse::<f32>()
                        .context("Indica el final en segundos")?;
                    ensure!(
                        a >= 0. && b > a && b.is_finite(),
                        "Revisa los tiempos de corte"
                    );
                    Some((a, b))
                };
                for p in paths {
                    ensure!(!p.is_dir(), "Selecciona archivos para convertir");
                    batch.push(Job::Convert(p.clone(), fmt.clone(), trim))
                }
            }
        }
        ensure!(!batch.is_empty(), "Añade archivos o enlaces primero");
        let out = self.destination().context("Elige la carpeta de destino")?;
        for j in batch {
            self.d.jobs.push_back((j, out.clone()))
        }
        self.d.password.clear();
        Ok(())
    }
    pub fn draft(&mut self) {
        if self.d.dirty && !self.review {
            let s = self.editor.text();
            let dir = self.root.clone();
            self.d.dirty = false;
            self.d.last_draft = Instant::now();
            let result = (|| -> Result<()> {
                std::fs::create_dir_all(&dir)?;
                let tmp = tempfile::NamedTempFile::new_in(&dir)?;
                std::fs::write(tmp.path(), s)?;
                tmp.persist(dir.join("borrador.txt"))?;
                Ok(())
            })();
            if let Err(e) = result {
                self.note(e.to_string())
            }
        }
    }
    pub fn desk(&mut self, a: Action) -> Work {
        match a {
            A::ListLoad => {
                if !self.d.fetching {
                    self.d.fetching = true;
                    let s = self.d.links.clone();
                    return Task::perform(jobs::playlist(s.clone()), move |r| {
                        A::ListReady(s.clone(), r.map(Arc::new).map_err(|e| e.to_string())).into()
                    });
                }
            }
            A::ListReady(s, r) => {
                self.d.fetching = false;
                if self.d.links == s {
                    match r {
                        Ok(data) => {
                            self.d.videos = data;
                            self.d.list_page = 0
                        }
                        Err(e) => self.note(e),
                    }
                }
            }
            A::ListPage(p) => self.d.list_page = p,
            A::ListCheck(idx, on) => {
                for (n, v) in Arc::make_mut(&mut self.d.videos).iter_mut().enumerate() {
                    if idx.is_none_or(|i| i == n) {
                        v.2 = on
                    }
                }
            }
            A::FrameEdit => {
                if let Some(Handle::Rgba {
                    width,
                    height,
                    pixels,
                    ..
                }) = &self.frame.video
                    && let Some(buf) = image::RgbaImage::from_raw(*width, *height, pixels.to_vec())
                {
                    if !self.paused {
                        self.paused = true;
                        self.control(audio::Control::Pause(true))
                    }
                    self.d.undo.clear();
                    self.d.board(Arc::new(buf));
                    self.go(Paint);
                }
            }
            A::AddFolder(p) => {
                if !self.prefs.folders.contains(&p) {
                    self.prefs.folders.push(p)
                }
                self.go(Library);
                return self.scan(true);
            }
            A::Remove(p) => {
                self.prefs.folders.retain(|d| d != &p);
                self.dir = None;
                return self.scan(true);
            }
            A::Scan => return self.scan(true),
            A::Scanned(res) => {
                self.d.scanning = false;
                match res {
                    Ok(v) => {
                        self.library = v;
                        if self.page == Library && self.tab == 3 {
                            return self.rebuild_albums();
                        }
                    }
                    Err(s) => self.note(s),
                }
            }
            A::Browse(p) => {
                self.go(Files);
                self.query.clear();
                self.d.limit = 100;
                self.dir = Some(p.clone());
                let src = p.clone();
                return blocking(
                    move || model::list_dir(&src),
                    move |r| A::Listed(p.clone(), r),
                );
            }
            A::Listed(p, r) => {
                if self.dir.as_ref() == Some(&p) {
                    match r {
                        Ok(v) => self.files = v,
                        Err(s) => {
                            self.dir = None;
                            self.note(s)
                        }
                    }
                }
            }
            A::Sheet(page) => {
                if let Some(doc) = &self.d.doc
                    && page < doc.pages
                    && page != doc.page
                {
                    self.d.request += 1;
                    let id = self.d.request;
                    let path = doc.item.path.clone();
                    self.d.busy = true;
                    return blocking(
                        move || document::read_page(&path, page),
                        move |r| A::Loaded(id, r),
                    );
                }
            }
            #[cfg(windows)]
            A::Ocr => {
                if let Some(doc) = &self.d.doc {
                    let path = doc.item.path.clone();
                    let page = doc.page;
                    self.d.request += 1;
                    let id = self.d.request;
                    self.d.busy = true;
                    return blocking(
                        move || aero_player::winmedia::recognize(&path, page),
                        move |r| A::Recognized(id, r),
                    );
                }
            }
            #[cfg(windows)]
            A::Recognized(id, result) => {
                if id == self.d.request {
                    self.d.busy = false;
                    match result {
                        Ok(text) => {
                            self.editor = text_editor::Content::with_text(&text);
                            self.d.dirty = true;
                            self.d.display = None;
                            self.d.doc = Some(Document {
                                item: Item::read(Path::new("Texto reconocido.txt"), false),
                                text,
                                pixels: None,
                                page: 0,
                                pages: 1,
                                torrent: None,
                            });
                            self.note(
                                "Texto aproximado. Comprueba el resultado antes de guardarlo.",
                            )
                        }
                        Err(e) => self.note(e),
                    }
                }
            }
            A::Load(p) => {
                if !self.d.quick && matches!(ext(&p).as_str(), "m3u8" | "m3u") {
                    return self.desk(A::Import(p));
                }
                if p.is_dir() {
                    return self.desk(A::Browse(p));
                }
                self.draft();
                self.d.request += 1;
                let id = self.d.request;
                self.d.busy = true;
                self.d.doc = None;
                self.d.display = None;
                self.editor = text_editor::Content::new();
                self.go(Viewer);
                return blocking(move || document::read(&p), move |s| A::Loaded(id, s));
            }
            A::Loaded(id, r) => {
                if id == self.d.request {
                    self.d.busy = false;
                    match r {
                        Ok(doc) => {
                            self.prefs.visit(&doc.item.path);
                            if !self.d.quick && matches!(doc.item.kind, Kind::Book | Kind::Text) {
                                self.editor = text_editor::Content::with_text(&doc.text);
                            }
                            self.d.display = doc.pixels.as_ref().map(handle);
                            self.d.doc = Some(doc);
                            self.d.member.clear();
                            self.d.password.clear()
                        }
                        Err(s) => self.note(s),
                    }
                }
            }
            A::Edit(a) => {
                if a.is_edit() {
                    self.d.dirty = true
                }
                self.editor.perform(a)
            }
            A::New(mode) => {
                if mode == "paint" {
                    self.d.undo.clear();
                    self.d.board(blank());
                    self.go(Paint)
                } else if mode == "zip" || mode == "trim" {
                    self.go(Convert);
                    self.tab = if mode == "zip" { 1 } else { 0 };
                    return self.desk(A::Select);
                } else {
                    self.draft();
                    self.d.request += 1;
                    self.d.busy = false;
                    let p = PathBuf::from(mode);
                    let text = if mode.ends_with(".csv") {
                        "Nombre,Valor\n".to_string()
                    } else {
                        String::new()
                    };
                    self.editor = text_editor::Content::with_text(&text);
                    self.d.display = None;
                    self.d.doc = Some(Document {
                        item: Item::read(&p, false),
                        torrent: None,
                        page: 0,
                        pages: 1,
                        text,
                        pixels: None,
                    });
                    self.go(Viewer)
                }
            }
            A::Save(format) => {
                let pixels = if format == "png" {
                    Some(if self.page == Paint {
                        self.d.canvas.clone()
                    } else if let Some(img) = self.d.doc.as_ref().and_then(|d| d.pixels.clone()) {
                        img
                    } else {
                        return Task::none();
                    })
                } else {
                    None
                };
                let s = match format {
                    "json" => serde_json::to_string_pretty(&(
                        self.prefs.skin,
                        self.prefs.variant,
                        self.prefs.accent.clone(),
                        self.prefs.motion,
                        self.prefs.opacity,
                    ))
                    .unwrap_or_default(),
                    "m3u8" => format!(
                        "#EXTM3U\n{}",
                        self.list_tracks()
                            .iter()
                            .filter(|p| demo(p).is_none())
                            .map(|p| p.to_string_lossy())
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                    _ => self.editor.text(),
                };
                let name = if format == "json" {
                    "Tema".to_string()
                } else if format == "m3u8" {
                    "Lista".to_string()
                } else if self.page == Paint {
                    "Dibujo".to_string()
                } else {
                    self.d
                        .doc
                        .as_ref()
                        .map(|doc| short(&doc.item.title, 70))
                        .unwrap_or_default()
                };
                return Task::perform(
                    async move {
                        let dialog = rfd::AsyncFileDialog::new()
                            .set_title("Guardar una copia")
                            .set_file_name(format!("{name}.{format}"))
                            .add_filter(format, [format].as_slice());
                        let path = dialog.save_file().await?.path().to_path_buf();
                        let saved = tokio::task::spawn_blocking(move || {
                            document::save(&path.with_extension(format), &s, pixels.as_deref())
                        })
                        .await;
                        Some(
                            saved
                                .map_err(|e| e.to_string())
                                .and_then(|r| r.map_err(|e| e.to_string())),
                        )
                    },
                    |v| v.map_or(Msg::Dismiss, |r| A::Saved(r).into()),
                );
            }
            A::Saved(r) => match r {
                Ok(p) => self.note(format!("Guardado en {}", p.display())),
                Err(s) => self.note(s),
            },

            A::Draw(mark) => {
                let mut pixels = self.d.canvas.as_ref().clone();
                let edit = mark.render(&mut pixels).original(&self.d.canvas, &pixels);
                if edit.bytes() == 0 {
                    return Task::none();
                }
                let mut bytes = edit.bytes()
                    + self
                        .d
                        .undo
                        .iter()
                        .map(crate::paint::Undo::bytes)
                        .sum::<usize>();
                while !self.d.undo.is_empty() && (self.d.undo.len() >= 20 || bytes > 16_000_000) {
                    bytes -= self.d.undo.remove(0).bytes()
                }
                self.d.undo.push(edit);
                self.d.board(Arc::new(pixels))
            }
            A::Undo => {
                if let Some(edit) = self.d.undo.pop() {
                    let mut pixels = self.d.canvas.as_ref().clone();
                    edit.restore(&mut pixels);
                    self.d.board(Arc::new(pixels))
                }
            }
            A::Tool(n) => self.d.tool = n,
            A::Width(v) => self.d.width = v,
            A::Color(v) => {
                self.d.color = v;
                if self.d.tool == 1 {
                    self.d.tool = 0
                }
            }
            A::Image(k) => {
                if k == "original"
                    && let Some(doc) = &self.d.doc
                {
                    return self.desk(A::Load(doc.item.path.clone()));
                }
                if let Some(doc) = &mut self.d.doc
                    && let Some(im) = &doc.pixels
                {
                    if k == "paint" {
                        let img = im.clone();
                        self.d.undo.clear();
                        self.d.board(img);
                        self.go(Paint);
                    } else {
                        let buf = match k {
                            "rotate" => image::imageops::rotate90(im.as_ref()),
                            "flip" => image::imageops::flip_horizontal(im.as_ref()),
                            "mono" => image::DynamicImage::ImageLuma8(image::imageops::grayscale(
                                im.as_ref(),
                            ))
                            .into_rgba8(),
                            "bright" => image::imageops::brighten(im.as_ref(), 14),
                            "crop" => {
                                let side = im.width().min(im.height());
                                image::imageops::crop_imm(
                                    im.as_ref(),
                                    (im.width() - side) / 2,
                                    (im.height() - side) / 2,
                                    side,
                                    side,
                                )
                                .to_image()
                            }
                            _ => return Task::none(),
                        };
                        let buf = Arc::new(buf);
                        self.d.display = Some(handle(&buf));
                        doc.pixels = Some(buf);
                    }
                }
            }
            A::Select => {
                return Task::perform(
                    async { rfd::AsyncFileDialog::new().pick_files().await },
                    |r| {
                        A::Inputs(
                            r.unwrap_or_default()
                                .into_iter()
                                .map(|p| p.path().into())
                                .collect(),
                        )
                        .into()
                    },
                );
            }
            A::Inputs(paths) => {
                for p in paths {
                    if !self.d.inputs.contains(&p) {
                        self.d.inputs.push(p)
                    }
                }
            }
            A::Clear => {
                self.d.inputs.clear();
                self.d.start.clear();
                self.d.end.clear()
            }
            A::Format(n) => self.d.fmt = n,
            A::Resolution(n) => self.d.resolution = n,
            A::Prepare => {
                if self.d.preparing {
                    return Task::none();
                }
                if self.d.active.is_some() {
                    self.note("Espera a que terminen las tareas activas.");
                    return Task::none();
                }
                self.d.preparing = true;
                self.d.tool_status = "Comprobando y descargando herramientas oficiales…".into();
                return Task::perform(aero_player::tools::prepare(), |r| {
                    A::Prepared(r.map_err(|e| format!("{e:#}"))).into()
                });
            }
            A::Prepared(r) => {
                self.d.preparing = false;
                self.d.tool_status = r.unwrap_or_else(|e| e);
                self.note(self.d.tool_status.clone());
            }
            A::Destination => {
                return Task::perform(
                    async { rfd::AsyncFileDialog::new().pick_folder().await },
                    |p| A::Dest(p.map(|f| f.path().to_path_buf())).into(),
                );
            }
            A::Dest(Some(p)) => self.prefs.destination = Some(p),
            A::Dest(None) => {}
            A::Field(k, s) => match k {
                "pass" => self.d.password = s,
                "member" => self.d.member = s,
                "links" => {
                    self.d.links = s;
                    self.d.videos = Default::default();
                    self.d.list_page = 0
                }
                "start" => self.d.start = s,
                "end" => self.d.end = s,
                "list" => self.d.name = s,
                "accent" => {
                    self.prefs.accent = s;
                    self.hero.take();
                }
                "greeting" => self.prefs.greeting = s.chars().take(32).collect(),
                _ => {}
            },
            A::Enqueue(k) => match self.enqueue(k) {
                Ok(()) => {
                    self.go(Tasks);
                    return self.run_next();
                }
                Err(e) => self.note(e.to_string()),
            },
            A::Finished(r) => {
                if let Some((j, p, _)) = self.d.active.take() {
                    let log = match r {
                        Ok(out) => {
                            self.d.results.insert(0, out.clone());
                            format!("{}   ·   {}", j.label(), out.display())
                        }
                        Err(e) => {
                            let label = j.label();
                            self.d.retry = Some((j, p));
                            format!("{label}   ·   {e}")
                        }
                    };
                    self.note(log.clone());
                    self.prefs.logs.insert(0, log);
                    self.prefs.logs.truncate(200);
                }
                return self.run_next();
            }
            A::PauseJob => {
                if let Some((Job::Torrent(..), _, p)) = &self.d.active {
                    p.paused.fetch_xor(true, Ordering::Relaxed);
                }
            }
            A::Cancel => {
                self.d.jobs.clear();
                if let Some((_, _, s)) = &self.d.active {
                    s.cancel.store(true, Ordering::Relaxed)
                }
                self.cancel.store(true, Ordering::Relaxed)
            }
            A::Retry => {
                if !self.prefs.torrents && matches!(self.d.retry, Some((Job::Torrent(..), _))) {
                    self.note("BitTorrent está desactivado");
                    return Task::none();
                }
                if let Some(j) = self.d.retry.take() {
                    self.d.jobs.push_back(j);
                    return self.run_next();
                }
            }
            A::RemoveTrack(n) => {
                if n < self.queue.len() && n != self.index {
                    self.queue.remove(n);
                    if self.index > n {
                        self.index -= 1
                    }
                }
            }
            A::NewList => {
                let name = self.d.name.trim().to_owned();
                if name.is_empty() || self.prefs.lists.contains_key(&name) {
                    self.note("Elige otro nombre")
                } else {
                    self.prefs.lists.insert(name.clone(), vec![]);
                    self.d.list = name;
                    self.d.name.clear();
                    self.tab = 2
                }
            }
            A::AddTrack(p) => {
                if let Some(l) = self.prefs.lists.get_mut(&self.d.list) {
                    if l.contains(&p) {
                        l.retain(|v| v != &p)
                    } else {
                        l.push(p)
                    }
                }
            }
            A::DeleteList => {
                self.prefs.lists.remove(&self.d.list);
                self.d.list.clear()
            }
            A::ChooseList(s) => {
                self.d.list = s;
                self.tab = 2
            }
            A::Import(p) => {
                let name = title(&p);
                return blocking(
                    move || {
                        let mut s = String::new();
                        std::fs::File::open(&p)?
                            .take(2_000_000)
                            .read_to_string(&mut s)?;
                        Ok(document::playlist(
                            &s,
                            p.parent().context("Ruta no válida")?,
                        ))
                    },
                    move |r| A::Imported(name.clone(), r),
                );
            }
            A::Imported(name, r) => match r {
                Ok(l) => {
                    if l.is_empty() {
                        self.note("La lista no contiene archivos locales disponibles")
                    } else {
                        let mut key = name.clone();
                        let mut j = 1;
                        while self.prefs.lists.contains_key(&key) {
                            key = format!("{name} ({j})");
                            j += 1
                        }
                        self.d.list = key.clone();
                        self.prefs.lists.insert(key, l);
                        self.go(Lists);
                        self.tab = 2
                    }
                }
                Err(s) => self.note(s),
            },
            A::ClearHistory => {
                self.prefs.recent.clear();
                self.prefs.resume.clear()
            }
            A::ClearLogs => {
                self.prefs.logs.clear();
                self.d.results.clear()
            }
            A::Sort(n) => {
                if self.tab == 3 && self.page == Library {
                    return Task::none();
                }
                self.d.reverse = n == self.d.sort && !self.d.reverse;
                self.d.sort = n;
                self.library.sort_by_cached_key(|i| match n {
                    1 => fold(&i.artist),
                    2 => fold(&i.album),
                    3 => format!("{:012}", i.duration as u64),
                    4 => ext(&i.path),
                    5 => format!("{:020}", i.size),
                    _ => fold(&i.title),
                });
                if self.d.reverse {
                    self.library.reverse()
                }
            }
            A::More => self.d.limit += 100,
            A::Jump(t) => {
                self.seeking = Some(t);
                return self.update(Msg::SeekDone);
            }
            A::Opacity(t) => self.prefs.opacity = t,
            A::ThemeFile(p) => {
                return blocking(
                    move || {
                        let mut b = String::new();
                        std::fs::File::open(p)?.take(8192).read_to_string(&mut b)?;
                        Ok(serde_json::from_str(&b)?)
                    },
                    A::ImportTheme,
                );
            }
            A::ImportTheme(r) => match r {
                Ok((skin, variant, accent, motion, opacity)) => {
                    self.prefs.skin = skin.min(2);
                    self.prefs.variant = variant;
                    self.prefs.accent = accent;
                    self.hero.take();
                    self.prefs.motion = motion;
                    self.prefs.opacity = opacity.clamp(0.1, 1.);
                    return chrome::material(self.prefs.acrylic());
                }
                Err(s) => self.note(s),
            },
            A::Timer => {
                self.d.sleep = if self.d.sleep.is_some() {
                    None
                } else {
                    Some(Instant::now() + Duration::from_secs(1800))
                }
            }
            A::Help => {
                self.d.help = !self.d.help;
                self.prefs.tutorial = false
            }
            A::Quality(n) => self.prefs.quality = n.min(2),
            A::Root => self.dir = None,
            A::ShellJob(p, compress) => {
                if let Some(dir) = p.parent().map(PathBuf::from) {
                    self.d.jobs.push_back((
                        if compress {
                            Job::Zip(vec![p], String::new())
                        } else {
                            Job::Extract(p, String::new())
                        },
                        dir,
                    ));
                    self.go(Tasks);
                    return self.run_next();
                }
            }
            A::Quick => {
                return Task::perform(
                    async {
                        if let Some(f) = rfd::AsyncFileDialog::new().pick_file().await {
                            std::process::Command::new(std::env::current_exe()?)
                                .arg("--quick")
                                .arg(f.path())
                                .spawn()?;
                        }
                        Ok::<_, std::io::Error>(())
                    },
                    |_| Msg::Dismiss,
                );
            }
            A::ToConvert(p) => {
                self.go(Convert);
                self.tab = 0;
                self.d.inputs = vec![p]
            }
            A::PickTheme => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .add_filter("Tema", &["json"])
                            .pick_file()
                            .await
                    },
                    |r| r.map_or(Msg::Dismiss, |p| A::ThemeFile(p.path().into()).into()),
                );
            }
            A::SelectList => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .add_filter("M3U8", &["m3u8", "m3u"])
                            .pick_file()
                            .await
                    },
                    |r| r.map_or(Msg::Dismiss, |p| A::Import(p.path().into()).into()),
                );
            }
        }
        Task::none()
    }
    pub fn list_tracks(&self) -> &[PathBuf] {
        match self.tab {
            0 => &self.prefs.favorites,
            1 => &self.prefs.recent,
            _ => self
                .prefs
                .lists
                .get(&self.d.list)
                .map_or(&[], Vec::as_slice),
        }
    }
}

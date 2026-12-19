//! Compact archive window shared with the in-app dialog.
use super::*;
use crate::{
    jobs::{Job, Progress},
    style::*,
    ui::*,
};
use Mode::*;
use iced::{
    Center, Fill,
    widget::{self as w, column, container, mouse_area, row, text, text_input},
};
const FORMATS: [&str; 4] = ["ZIP", "7Z", "TAR.GZ", "TAR.XZ"];
#[derive(Debug, Clone)]
pub enum Action {
    Name(String),
    Password(String),
    Format(usize),
    Browse,
    Folder(Option<PathBuf>),
    Run,
    Done(Result<PathBuf, String>),
    Open,
    Close,
    Auto(bool),
}
impl From<Action> for Msg {
    fn from(v: Action) -> Self {
        Msg::Parcel(v)
    }
}
pub struct Panel {
    pub standalone: bool,
    inputs: Vec<PathBuf>,
    member: String,
    format: Option<usize>,
    dest: PathBuf,
    name: String,
    password: String,
    pub progress: Option<Progress>,
    result: Option<PathBuf>,
    error: String,
    pub auto: bool,
}
impl Panel {
    pub fn new(inputs: Vec<PathBuf>, format: Option<usize>, standalone: bool) -> Self {
        let path = &inputs[0];
        let stem = if path.is_dir() {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        } else {
            title(path)
        };
        let name = if format.is_none() {
            format!("{} - extraído", stem.strip_suffix(".tar").unwrap_or(&stem))
        } else {
            stem
        };
        let dest = path
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .map(Path::to_owned)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            standalone,
            inputs,
            format,
            dest,
            name,
            password: String::new(),
            member: String::new(),
            progress: None,
            result: None,
            error: String::new(),
            auto: false,
        }
    }
    fn job(&mut self) -> Job {
        let pass = std::mem::take(&mut self.password);
        match self.format {
            Some(0) => Job::Zip(self.inputs.clone(), pass),
            Some(1) => Job::Seven(self.inputs.clone(), pass),
            Some(2) => Job::Tar(self.inputs.clone()),
            Some(_) => Job::TarXz(self.inputs.clone()),
            None if !self.member.is_empty() => {
                Job::Selected(self.inputs[0].clone(), pass, self.member.clone())
            }
            None => Job::Extract(self.inputs[0].clone(), pass),
        }
    }
}
impl App {
    pub fn archive_dialog(&mut self, mode: &str) {
        let format = match mode {
            "zip" => Some(0),
            "7z" => Some(1),
            "tar" => Some(2),
            "xz" => Some(3),
            _ => None,
        };
        let inputs = if format.is_some() {
            self.d.inputs.clone()
        } else {
            self.d.doc.iter().map(|d| d.item.path.clone()).collect()
        };
        if inputs.is_empty() {
            self.note("Añade archivos primero");
            return;
        }
        let mut panel = Panel::new(inputs, format, false);
        if let Some(dest) = self.destination() {
            panel.dest = dest
        }
        panel.auto = self.prefs.archive_close;
        panel.member = self.d.member.trim_end_matches('/').to_owned();
        self.parcel = Some(panel)
    }
    pub fn parcel_action(&mut self, action: Action) -> Work {
        use Action::*;
        let Some(p) = &mut self.parcel else {
            return Task::none();
        };
        match action {
            Close => {
                if let Some(state) = &p.progress {
                    state.cancel.store(true, Ordering::Relaxed);
                    return Task::none();
                }
                if p.standalone {
                    return iced::exit();
                }
                self.parcel = None;
            }
            Done(result) => {
                p.progress = None;
                match result {
                    Ok(out) => {
                        p.result = Some(out.clone());
                        if !p.standalone {
                            self.d.results.insert(0, out.clone());
                            self.d.results.truncate(4);
                            if self.prefs.task_history {
                                self.prefs
                                    .logs
                                    .insert(0, format!("Archivo · {}", out.display()));
                                self.prefs.logs.truncate(200)
                            }
                        }
                        if p.auto {
                            return self.parcel_action(Close);
                        }
                    }
                    Err(e) => p.error = e,
                }
            }
            _ if p.progress.is_some() => {}
            Run if p.result.is_none() => {
                if p.name.trim().is_empty() {
                    p.error = "Escribe un nombre".into();
                    return Task::none();
                }
                let mut name = p.name.trim().to_owned();
                if let Some(f) = p.format {
                    let suffix = format!(".{}", FORMATS[f].to_lowercase());
                    if name.to_lowercase().ends_with(&suffix) && name.len() > suffix.len() {
                        name.truncate(name.len() - suffix.len())
                    }
                }
                let dest = p.dest.clone();
                let job = p.job();
                p.error.clear();
                let state = Progress::default();
                p.progress = Some(state.clone());
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            jobs::archive_named(job, &dest, &state, Some(&name))
                        })
                        .await
                        .map_err(|e| e.to_string())?
                        .map_err(|e| format!("{e:#}"))
                    },
                    |r| Done(r).into(),
                );
            }
            Open => {
                if let Some(out) = &p.result {
                    let folder = if p.format.is_some() { &p.dest } else { out };
                    #[cfg(windows)]
                    let tool = "explorer.exe";
                    #[cfg(target_os = "macos")]
                    let tool = "open";
                    #[cfg(not(any(windows, target_os = "macos")))]
                    let tool = "xdg-open";
                    if let Err(e) = folder
                        .canonicalize()
                        .and_then(|path| std::process::Command::new(tool).arg(path).spawn())
                    {
                        p.error = e.to_string()
                    }
                }
            }
            Browse => {
                let dir = p.dest.clone();
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_directory(dir)
                            .pick_folder()
                            .await
                    },
                    |f| Folder(f.map(|x| x.path().to_owned())).into(),
                );
            }
            Folder(Some(dir)) => p.dest = dir,
            Format(n) if n < 4 => {
                p.format = Some(n);
                if n >= 2 {
                    p.password.clear()
                }
            }
            Name(s) => p.name = s,
            Password(s) => p.password = s,
            Auto(auto) => p.auto = auto,
            _ => {}
        }
        Task::none()
    }
    pub fn parcel_view<'a>(&'a self, p: &'a Panel) -> El<'a> {
        use Action::*;
        let i = self.ink();
        let compress = p.format.is_some();
        let verb = if compress { "Comprimir" } else { "Extraer" };
        let header = row![
            icon("logo", 22., i.text),
            text(i.tr(verb)).font(SEMI).size(16),
            h(),
            p.standalone
                .then(|| i.ib("min", "Minimizar", Msg::Min, false)),
            i.ib("close", "Cerrar", Close.into(), false)
        ]
        .align_y(Center)
        .spacing(10);
        let mut drag = mouse_area(header);
        if p.standalone {
            drag = drag.on_press(Msg::Drag)
        }
        let mut body = column![drag, line(i)].spacing(14);
        let src = &p.inputs[0];
        let summary = if p.inputs.len() > 1 {
            format!("{} archivos", p.inputs.len())
        } else {
            src.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        body = body.push(
            row![
                icon(if compress { "folder" } else { "zip" }, 19., i.sub),
                tip(
                    text(short(&summary, 48)).font(SEMI).size(14),
                    src.display().to_string()
                )
            ]
            .spacing(10)
            .align_y(Center),
        );
        if let Some(out) = &p.result {
            body = body
                .push(v())
                .push(
                    row![
                        icon("check", 24., i.accent),
                        text(if compress {
                            "Compresión completada"
                        } else {
                            "Extracción completada"
                        })
                        .size(19)
                        .font(SEMI)
                    ]
                    .align_y(Center)
                    .spacing(12),
                )
                .push(tip(
                    text(short(&out.display().to_string(), 156)).size(14),
                    out.display().to_string(),
                ))
                .push((!p.error.is_empty()).then(|| i.small(short(&p.error, 60))))
                .push(v())
                .push(
                    row![
                        h(),
                        i.btn("folder", "Abrir carpeta", Open.into(), Soft),
                        i.btn("", "Cerrar", Close.into(), Solid)
                    ]
                    .spacing(10),
                )
        } else if let Some(state) = &p.progress {
            let total = state.total.load(Ordering::Relaxed);
            let done = state.processed.load(Ordering::Relaxed);
            let n = done
                .saturating_mul(100)
                .checked_div(total)
                .unwrap_or_else(|| state.percent.load(Ordering::Relaxed))
                .min(99);
            let cancelled = state.cancel.load(Ordering::Relaxed);
            let label = if cancelled {
                "Cancelando…"
            } else if compress {
                "Comprimiendo…"
            } else {
                "Extrayendo…"
            };
            body = body
                .push(v())
                .push(row![
                    text(label).size(17).font(SEMI),
                    h(),
                    i.small(if total > 0 {
                        format!("{} / {}", bytes(done), bytes(total))
                    } else {
                        bytes(done)
                    })
                ])
                .push(w::progress_bar(0.0..=100., n as f32).girth(6))
                .push(i.small(format!(
                    "{} %  ·  {}",
                    n,
                    short(&p.dest.display().to_string(), 49)
                )))
                .push(v())
                .push(row![h(), i.btn("", "Cancelar", Close.into(), Soft)])
        } else {
            if let Some(f) = p.format {
                let mut modes = row![].spacing(6);
                for (n, title) in FORMATS.iter().enumerate() {
                    modes = modes.push(i.btn(
                        "",
                        *title,
                        Format(n).into(),
                        if f == n { Tab } else { Plain },
                    ))
                }
                body = body.push(modes)
            }
            let mut name = row![
                text_input(
                    i.tr(if compress {
                        "Nombre del archivo"
                    } else {
                        "Carpeta de extracción"
                    }),
                    &p.name
                )
                .on_input(|s| Name(s).into())
                .style(crate::views::input_look)
                .on_submit(Run.into())
                .padding(10)
                .size(14)
            ]
            .align_y(Center)
            .spacing(10);
            if let Some(f) = p.format {
                name = name.push(i.small(format!(".{}", FORMATS[f].to_lowercase())))
            }
            let dest = p.dest.display().to_string();
            body = body.push(name).push(
                row![
                    tip(i.small(short(&dest, 40)), dest),
                    h(),
                    i.btn("folder", "Destino", Browse.into(), Soft)
                ]
                .align_y(Center)
                .spacing(6),
            );
            if matches!(p.format, None | Some(0 | 1)) {
                body = body.push(
                    text_input(
                        i.tr(if compress {
                            "Contraseña opcional · AES-256"
                        } else {
                            "Contraseña si el archivo está protegido"
                        }),
                        &p.password,
                    )
                    .on_input(|s| Password(s).into())
                    .style(crate::views::input_look)
                    .on_submit(Run.into())
                    .secure(true)
                    .size(14)
                    .padding(10),
                )
            }
            body = body
                .push(
                    w::checkbox(p.auto)
                        .label(i.tr("Cerrar al terminar"))
                        .on_toggle(|v| Auto(v).into())
                        .text_size(14),
                )
                .push(v());
            if !p.error.is_empty() {
                body = body.push(tip(i.small(short(&p.error, 96)), p.error.clone()))
            }
            body = body.push(
                row![
                    h(),
                    i.btn("", "Cancelar", Close.into(), Plain),
                    i.btn(
                        if compress { "zip" } else { "download" },
                        verb,
                        Run.into(),
                        Solid
                    )
                ]
                .spacing(8),
            )
        }
        container(body)
            .width(Fill)
            .height(Fill)
            .padding([16, 22])
            .style(move |_| {
                surface(
                    if p.standalone && self.prefs.acrylic() {
                        alpha(i.bg, 0.42 + 0.46 * i.glass)
                    } else {
                        alpha(i.bg, 1.)
                    },
                    7.,
                    i.line,
                )
            })
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_archive_controls() {
        use iced_runtime::{
            core::{Event, Point, Rectangle, clipboard, mouse, renderer},
            user_interface::{Cache, UserInterface},
        };
        use iced_tiny_skia::graphics::Viewport;
        let (mut app, _) = App::new();
        app.prefs = model::Settings::default();
        app.prefs.tutorial = false;

        for (mode, name, format) in [
            ("zip", "Grabaciones de estudio.flac", Some(0)),
            ("extract", "Grabaciones de estudio.zip", None),
        ] {
            let height = if format.is_some() { 456 } else { 400 };
            app.size = Size::new(508., height as f32);
            let mut panel = Panel::new(vec![PathBuf::from("Música").join(name)], format, true);
            panel.dest = PathBuf::from(r"D:\Música\Sesiones");
            app.parcel = Some(panel);
            assert!(!app.show_stats());
            let mut ren =
                iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(FONT, iced::Pixels(16.)));
            let mut ui = UserInterface::build(app.view(), app.size, Cache::new(), &mut ren);
            let mut msgs = vec![];
            let _ = ui.update(
                &[Event::Window(
                    window::Event::RedrawRequested(Instant::now()),
                )],
                mouse::Cursor::Unavailable,
                &mut ren,
                &mut clipboard::Null,
                &mut msgs,
            );
            ui.draw(
                &mut ren,
                &app.theme(),
                &renderer::Style {
                    text_color: app.ink().text,
                },
                mouse::Cursor::Unavailable,
            );
            if let Ok(dir) = std::env::var("AERO_SNAPSHOT_DIR") {
                let iced::Renderer::Secondary(r) = &mut ren else {
                    panic!()
                };
                let mut pix = tiny_skia::Pixmap::new(508, height).unwrap();
                let mut mask = tiny_skia::Mask::new(508, height).unwrap();
                r.draw(
                    &mut pix.as_mut(),
                    &mut mask,
                    &Viewport::with_physical_size(Size::new(508, height), 1.),
                    &[Rectangle::with_size(app.size)],
                    iced::Color::TRANSPARENT,
                );
                image::save_buffer(
                    PathBuf::from(dir).join(format!("{mode}.png")),
                    pix.data(),
                    508,
                    height,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            let pos = Point::new(435., height as f32 - 36.);
            let _ = ui.update(
                &[
                    Event::Mouse(mouse::Event::CursorMoved { position: pos }),
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                ],
                mouse::Cursor::Available(pos),
                &mut ren,
                &mut clipboard::Null,
                &mut msgs,
            );
            assert!(
                msgs.iter().any(|m| matches!(m, Msg::Parcel(Action::Run))),
                "{mode}: {msgs:?}"
            );
        }
    }
}

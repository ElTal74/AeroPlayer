use super::*;
use crate::{desk::Action as A, style::*, ui::*};
use Mode::*;
use iced::{
    Center, Color, ContentFit, Fill, Font,
    widget::{
        self as w, button, center, column, container, mouse_area, row, scrollable, slider, space,
        stack, text, text_input,
    },
};

fn heading<'a>(t: impl Into<String>) -> w::Text<'a> {
    text(t.into()).size(30).font(BOLD)
}
fn label<'a>(t: impl Into<String>) -> w::Text<'a> {
    text(t.into()).size(17).font(SEMI)
}
pub(crate) fn input_look(theme: &Theme, status: w::text_input::Status) -> w::text_input::Style {
    let mut style = w::text_input::default(theme, status);
    let fg = theme.palette().text;
    style.border.radius = 10.into();
    style.border.color = alpha(
        fg,
        if matches!(status, w::text_input::Status::Focused { .. }) {
            0.42
        } else {
            0.12
        },
    );
    style.background = alpha(fg, 0.04).into();
    style
}
fn field<'a>(hint: &str, value: &str, key: &'static str) -> w::TextInput<'a, Msg> {
    text_input(hint, value)
        .style(input_look)
        .on_input(move |s| A::Field(key, s).into())
        .size(15)
        .padding(12)
}
fn tabs<'a>(i: Ink, titles: &[&str], active: usize) -> El<'a> {
    let mut bar = row![].spacing(3);
    for (n, title) in titles.iter().enumerate() {
        bar = bar.push(i.btn(
            "",
            *title,
            Msg::Tab(n),
            if active == n { Solid } else { Plain },
        ))
    }
    bar.wrap().into()
}
fn page<'a>(content: impl Into<El<'a>>) -> El<'a> {
    container(content)
        .padding([14, 34])
        .width(Fill)
        .height(Fill)
        .into()
}
fn scroll<'a>(content: w::Column<'a, Msg>) -> El<'a> {
    scrollable(content.push(pad(22.)).width(Fill).padding([12, 34]))
        .height(Fill)
        .into()
}
impl App {
    pub fn inner(&self) -> El<'_> {
        match self.page {
            Library | Files | Search => self.catalog(),
            Lists | Queue => self.lists(),
            Player => self.player_view(),
            Viewer => self.viewer(),
            Paint => self.paint_view(),
            Convert | Download => self.convert(),
            Tasks => self.tasks(),
            Recover | Clean => self.care_view(),
            Settings => self.settings_view(),
            Create => self.create(),
            Home => h().into(),
        }
    }
    pub fn equipment(&self) -> El<'_> {
        let i = self.ink();
        let s = &self.d.stats;
        let mut r = row![].spacing(14);
        let metric = |name: &str, value: String, detail: String, ratio: f32| {
            let detail = short(&detail, 28);
            let mut col = column![
                i.small(name),
                text(value).size(19).font(SEMI),
                i.small(detail)
            ]
            .spacing(6);
            if ratio >= 0. {
                col = col
                    .push(pad(2.))
                    .push(w::progress_bar(0.0..=1., ratio).length(Fill).girth(4))
            }
            container(col.width(Fill))
                .width(Fill)
                .padding(18)
                .style(move |_| i.panel())
        };
        r = r
            .push(metric(
                "Procesador",
                format!("{:.0} %", s.usage),
                s.cpu.clone(),
                s.usage / 100.,
            ))
            .push(metric(
                "Memoria",
                bytes(s.used),
                format!("{} en total", bytes(s.ram)),
                s.used as f32 / s.ram.max(1) as f32,
            ))
            .push(metric(
                "Sistema",
                std::env::consts::ARCH.into(),
                s.os.clone(),
                -1.,
            ));
        let mut disks = column![].spacing(12);
        let name_width = s
            .disks
            .iter()
            .map(|(name, _, _)| name.chars().count())
            .max()
            .unwrap_or(3)
            .clamp(3, 14);
        for (name, free, total) in &s.disks {
            if *total > 0 {
                disks = disks.push(
                    row![
                        icon("folder", 17., i.sub),
                        text(short(name, name_width))
                            .size(14)
                            .font(SEMI)
                            .width((name_width * 9 + 3) as f32),
                        w::progress_bar(0.0..=1., 1. - *free as f32 / *total as f32)
                            .length(Fill)
                            .girth(5),
                        i.small(format!("{} libres de {}", bytes(*free), bytes(*total)))
                            .width(190)
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
            }
        }
        column![r, disks].spacing(19).into()
    }
    pub fn album_dialog(&self) -> Option<El<'_>> {
        use albums::Action as B;
        let d = self.albums.dialog.as_ref()?;
        let i = self.ink();
        let a = &self.albums.albums[d.id];
        let art: El = if let Some(path) = &d.draft.cover {
            w::image(path.clone())
                .width(72)
                .height(72)
                .content_fit(ContentFit::Cover)
                .border_radius(8)
                .into()
        } else if a.cover.is_some() {
            center(icon("music", 24., i.sub))
                .width(72)
                .height(72)
                .into()
        } else {
            self.album_cover(d.id, 72.)
        };
        let mut body = column![
            row![
                art,
                column![label(short(&a.title, 29)), i.small(short(&a.artist, 32))]
                    .spacing(5)
                    .width(Fill),
                i.ib("close", "Cerrar", B::Cancel.into(), false)
            ]
            .align_y(Center)
            .spacing(14),
            line(i)
        ]
        .spacing(12);
        if d.editing {
            body =
                body.push(i.small("Nombre del álbum"))
                    .push(
                        text_input("Álbum", &d.draft.title)
                            .on_input(|s| B::Title(s).into())
                            .style(input_look)
                            .padding(10),
                    )
                    .push(i.small("Artista del álbum"))
                    .push(
                        text_input("Artista", &d.draft.artist)
                            .on_input(|s| B::Artist(s).into())
                            .style(input_look)
                            .padding(10),
                    )
                    .push(
                        row![
                            i.btn("photo", "Cambiar portada", B::Pick.into(), Soft),
                            d.draft.cover.as_ref().map(|_| i.btn(
                                "undo",
                                "Usar original",
                                B::Clear.into(),
                                Plain
                            ))
                        ]
                        .spacing(6),
                    )
                    .push(i.small(
                        "Los cambios se guardan en AERO. Se conservan los archivos originales.",
                    ))
                    .push(
                        row![
                            h(),
                            i.btn("", "Cancelar", B::Cancel.into(), Plain),
                            i.btn("check", "Guardar", B::Save.into(), Solid)
                        ]
                        .spacing(8),
                    );
        } else {
            body = body
                .push(i.btn("play", "Reproducir álbum", B::Play.into(), Plain))
                .push(i.btn("brush", "Editar álbum", B::Edit.into(), Plain));
            if self.prefs.album_edits.contains_key(&a.key) && !self.albums.hidden {
                body =
                    body.push(i.btn("undo", "Restaurar datos originales", B::Reset.into(), Plain))
            }
            body = body.push(line(i)).push(i.btn(
                "eye",
                if self.albums.hidden {
                    "Mostrar álbum"
                } else {
                    "Ocultar álbum"
                },
                B::Hide.into(),
                Plain,
            ));
            if !self.albums.hidden {
                body =
                    body.push(i.small("Puedes recuperarlo en Ocultos. Las canciones se conservan."))
            }
        }
        if !d.error.is_empty() {
            body = body.push(i.small(short(&d.error, 85)))
        }
        let panel = container(body).padding(22).width(438).style(move |_| {
            let mut s = i.panel();
            s.background = Some(alpha(i.surface, 1.).into());
            s
        });
        Some(
            stack![
                mouse_area(
                    container(space())
                        .width(Fill)
                        .height(Fill)
                        .style(|_| container::background(alpha(Color::BLACK, 0.46)))
                )
                .on_press(B::Cancel.into()),
                center(w::opaque(panel))
            ]
            .into(),
        )
    }
    fn album_cover(&self, id: usize, edge: f32) -> El<'_> {
        if let Some(Some(handle)) = self.albums.art.get(&id) {
            return w::image(handle.clone())
                .width(edge)
                .height(edge)
                .content_fit(ContentFit::Cover)
                .border_radius(12)
                .into();
        }
        let title = &self.albums.albums[id].title;
        let tint = ["#96c9b0", "#d2ab89", "#9ca8d0", "#c99eae", "#b5c2c9"]
            [title.bytes().map(usize::from).sum::<usize>() % 5];
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="160" viewBox="0 0 160 160">
        <defs><linearGradient id="s" x2="1" y2="1"><stop stop-color="{tint}" stop-opacity=".45"/><stop offset="1" stop-color="{tint}" stop-opacity=".1"/></linearGradient>
        <linearGradient id="v" x2=".8" y2="1"><stop stop-color="#101012"/><stop offset=".47" stop-color="#303034"/><stop offset=".52" stop-color="#161618"/><stop offset="1" stop-color="#07070a"/></linearGradient></defs>
        <rect width="160" height="160" rx="12" fill="#141418"/><rect width="160" height="160" rx="12" fill="url(#s)"/>
        <circle cx="80" cy="80" r="61" fill="url(#v)"/><g fill="none" stroke="#fff" stroke-opacity=".09" stroke-width=".8"><circle cx="80" cy="80" r="56"/><circle cx="80" cy="80" r="47"/><circle cx="80" cy="80" r="39"/><circle cx="80" cy="80" r="31"/></g>
        <circle cx="80" cy="80" r="20" fill="{tint}"/><circle cx="80" cy="80" r="4" fill="#151516"/></svg>"##
        );
        w::svg(w::svg::Handle::from_memory(svg.into_bytes()))
            .width(edge)
            .height(edge)
            .into()
    }
    fn album_browser(&self) -> El<'_> {
        let i = self.ink();
        let shelf = &self.albums;
        if let Some(id) = shelf.selected
            && let Some(a) = shelf.albums.get(id)
        {
            let mut list = column![
                row![
                    self.album_cover(id, 128.),
                    column![
                        text(short(&a.title, 38)).font(BOLD).size(24),
                        text(short(&a.artist, 46)).size(15).color(i.sub),
                        pad(5.),
                        i.btn("play", "Reproducir álbum", Msg::AlbumPlay(0), Solid)
                    ]
                    .spacing(6)
                    .width(Fill)
                ]
                .spacing(22)
                .align_y(Center),
                pad(18.),
                line(i)
            ]
            .padding([8, 2]);
            for (n, &track) in a.tracks.iter().enumerate().take(self.d.limit) {
                let t = &self.library[track];
                let current = self.current.as_ref().is_some_and(|v| v.path == t.path);
                let name = text(short(&t.title, (self.wide() / 17.) as usize))
                    .size(15)
                    .font(SEMI)
                    .width(Fill)
                    .color(if current { i.accent } else { i.text });
                let duration = if t.duration > 0. {
                    time(t.duration)
                } else {
                    "—".into()
                };
                let action = button(
                    row![
                        i.small(format!("{:02}", n + 1)).width(32),
                        name,
                        i.small(short(
                            if t.artist.is_empty() {
                                &a.artist
                            } else {
                                &t.artist
                            },
                            20
                        ))
                        .width(154),
                        i.small(duration).width(62)
                    ]
                    .align_y(Center)
                    .spacing(8),
                )
                .width(Fill)
                .padding([12, 10])
                .style(i.button(Plain))
                .on_press(Msg::AlbumPlay(n));
                let liked = self.prefs.favorites.contains(&t.path);
                list = list.push(
                    row![
                        action,
                        i.ib(
                            if liked { "love" } else { "heart" },
                            "Favorito",
                            Msg::Heart(t.path.clone()),
                            liked
                        ),
                        i.ib(
                            "convert",
                            "Convertir",
                            A::ToConvert(t.path.clone()).into(),
                            false
                        )
                    ]
                    .align_y(Center),
                );
            }
            if a.tracks.len() > self.d.limit {
                list = list.push(i.btn("plus", "Mostrar más", A::More.into(), Soft))
            }
            let count = a.tracks.len();
            return column![
                row![
                    i.btn("back", "Álbumes", Msg::Album(None), Plain),
                    h(),
                    i.small(if count == 1 {
                        "1 canción".to_owned()
                    } else {
                        format!("{count} canciones")
                    })
                ]
                .align_y(Center),
                scrollable(list.width(Fill)).height(Fill)
            ]
            .spacing(8)
            .into();
        }
        let switch = i.btn(
            "eye",
            if shelf.hidden {
                "Volver a álbumes"
            } else {
                "Ocultos"
            },
            albums::Action::Hidden.into(),
            Plain,
        );
        let has_hidden = shelf.hidden || self.prefs.album_edits.values().any(|e| e.hidden);
        if shelf.matches.is_empty() {
            if has_hidden {
                return center(
                    column![i.small("No hay álbumes que coincidan"), switch]
                        .align_x(Center)
                        .spacing(12),
                )
                .into();
            }
            if self.prefs.folders.is_empty() {
                return self.empty(
                    "library",
                    "Tu colección de álbumes",
                    "Añade una carpeta de música para ver sus portadas.",
                    Msg::PickFolder,
                    "Añadir carpeta",
                );
            }
            return center(i.small(if self.d.scanning {
                "Buscando álbumes…"
            } else {
                "No hay álbumes que coincidan"
            }))
            .into();
        }
        let count = shelf.matches.len();
        let mut bar = row![
            label(if count == 1 {
                "1 álbum".to_owned()
            } else {
                format!("{count} álbumes")
            }),
            h()
        ]
        .height(36)
        .align_y(Center)
        .spacing(8);
        if has_hidden {
            bar = bar.push(switch)
        }
        if shelf.pages() > 1 {
            if shelf.page > 0 {
                bar = bar.push(i.ib(
                    "back",
                    "Página anterior",
                    Msg::AlbumPage(shelf.page - 1),
                    false,
                ))
            }
            bar = bar.push(i.small(format!("{} / {}", shelf.page + 1, shelf.pages())));
            if shelf.page + 1 < shelf.pages() {
                bar = bar.push(i.ib(
                    "next",
                    "Página siguiente",
                    Msg::AlbumPage(shelf.page + 1),
                    false,
                ))
            }
        }
        let edge = self.prefs.cover_size;
        let chars = (edge / 8) as usize;
        let mut grid = row![].spacing(8);
        for &id in shelf.visible() {
            let a = &shelf.albums[id];
            let card = column![
                self.album_cover(id, edge as f32),
                pad(10.),
                text(short(&a.title, chars))
                    .font(SEMI)
                    .size(14)
                    .align_x(Center)
                    .width(Fill)
                    .wrapping(w::text::Wrapping::None),
                pad(3.),
                i.small(short(&a.artist, chars + 2))
                    .align_x(Center)
                    .width(Fill)
                    .wrapping(w::text::Wrapping::None)
            ]
            .width(edge as f32)
            .align_x(Center);
            let card = button(card)
                .padding(10)
                .on_press(Msg::Album(Some(id)))
                .style(move |theme, status| {
                    let mut style = i.button(Cover)(theme, status);
                    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        style.background = Some(alpha(i.text, 0.07).into());
                    }
                    style.border = iced::Border::default().rounded(17);
                    style
                });
            grid = grid.push(tip(
                mouse_area(card).on_right_press(albums::Action::Menu(id).into()),
                format!(
                    "{} · {}   ·   Clic derecho para opciones",
                    a.title, a.artist
                ),
            ))
        }
        column![
            bar,
            scrollable(column![grid.wrap(), pad(22.)].width(Fill)).height(Fill)
        ]
        .spacing(6)
        .into()
    }
    fn catalog(&self) -> El<'_> {
        let i = self.ink();
        let library = self.page == Library;
        let files = self.page == Files;
        let global = self.page == Search;
        let q = fold(&self.query);
        let title = if global {
            "Búsqueda global".into()
        } else if files {
            self.dir.as_ref().map_or_else(
                || "Mis carpetas".to_string(),
                |d| short(&d.display().to_string(), 42),
            )
        } else {
            "Mi biblioteca".into()
        };
        let mut header = row![heading(title), h()].spacing(10).align_y(Center);
        if !global && !self.prefs.folders.is_empty() {
            if self.d.scanning {
                header = header.push(i.btn("close", "Cancelar escaneo", A::CancelScan.into(), Soft))
            } else if library {
                header = header.push(i.ib("repeat", "Volver a escanear", A::Scan.into(), false))
            }
            if files && self.dir.is_some() {
                header = header.push(i.btn("home", "Carpetas", A::Root.into(), Soft))
            }
            header = header.push(i.btn("plus", "Añadir carpeta", Msg::PickFolder, Solid))
        }
        let mut body = column![
            header,
            pad(20.),
            text_input(
                if global {
                    "Buscar herramientas, archivos o música…"
                } else {
                    "Filtrar por nombre, artista o carpeta…"
                },
                &self.query
            )
            .id("query")
            .style(input_look)
            .on_input(Msg::Query)
            .size(15)
            .padding(12),
            pad(18.)
        ];
        let mut rows = column![].spacing(3);
        if global {
            for &(p, name, ic) in &NAV[..NAV.len() - 1] {
                if fold(name).contains(&q) {
                    rows = rows.push(i.btn(ic, name, Msg::Go(p), Plain))
                }
            }
            for p in &self.prefs.recent {
                if fold(&title_file(p)).contains(&q) {
                    rows = rows.push(i.btn(
                        Kind::from(p).icon(),
                        short(&title_file(p), 80),
                        Msg::Open(p.clone()),
                        Plain,
                    ))
                }
            }
        } else if library {
            body = body
                .push(tabs(
                    i,
                    &[
                        "Canciones",
                        "Vídeos",
                        "Series",
                        "Álbumes",
                        "Artistas",
                        "Carpetas",
                    ],
                    self.tab,
                ))
                .push(pad(14.));
        } else if self.dir.is_some() {
            let mut controls = row![].spacing(10).align_y(Center);
            if let Some(parent) = self.dir.as_ref().and_then(|p| p.parent()) {
                controls = controls.push(i.ib(
                    "up",
                    "Subir un nivel",
                    A::Browse(parent.into()).into(),
                    false,
                ))
            }
            body = body
                .push(controls.push(tabs(
                    i,
                    &[
                        "Todo",
                        "Audio",
                        "Vídeo",
                        "Imágenes",
                        "Textos",
                        "Comprimidos",
                    ],
                    self.tab,
                )))
                .push(pad(10.))
        }
        if library && self.tab == 3 {
            return page(body.push(self.album_browser()));
        }
        if files && self.dir.is_none() || library && self.tab == 5 {
            for p in &self.prefs.folders {
                if fold(&p.display().to_string()).contains(&q) {
                    rows = rows.push(
                        row![
                            i.btn(
                                "folder",
                                short(&p.display().to_string(), 64),
                                A::Browse(p.clone()).into(),
                                Soft
                            ),
                            h(),
                            i.ib(
                                "close",
                                "Quitar de la biblioteca",
                                A::Remove(p.clone()).into(),
                                false
                            )
                        ]
                        .align_y(Center),
                    )
                }
            }
            if self.prefs.folders.is_empty() {
                rows = rows.push(self.empty(
                    "folder",
                    "Elige tu primera carpeta",
                    "Los archivos se quedan donde están.",
                    Msg::PickFolder,
                    "Añadir carpeta",
                ))
            }
        } else {
            let base = if files { &self.files } else { &self.library };
            let mut items = base
                .iter()
                .filter(|item| {
                    if !q.is_empty()
                        && !fold(&format!(
                            "{} {} {} {}",
                            item.title,
                            item.artist,
                            self.album_edit(item).map_or_else(
                                || item.album.clone(),
                                |a| format!("{} {}", a.title, a.artist)
                            ),
                            item.path.display()
                        ))
                        .contains(&q)
                    {
                        return false;
                    }
                    if global {
                        return true;
                    }
                    if files {
                        return self.tab == 0
                            || item.kind == Kind::Folder
                            || [
                                Kind::Other,
                                Kind::Audio,
                                Kind::Video,
                                Kind::Photo,
                                Kind::Text,
                                Kind::Archive,
                            ]
                            .get(self.tab)
                                == Some(&item.kind);
                    }
                    match self.tab {
                        1 => item.kind == Kind::Video,
                        2 => item.kind == Kind::Video && episode(&item.title),
                        _ => item.kind == Kind::Audio,
                    }
                })
                .take(if library && self.tab == 4 {
                    usize::MAX
                } else {
                    self.d.limit.saturating_add(1)
                })
                .collect::<Vec<_>>();
            if library && self.tab == 4 {
                items.sort_by_cached_key(|t| fold(&t.artist))
            }
            if library && !items.is_empty() {
                let mut r = row![gap(30.)].align_y(Center);
                for (n, (s, w)) in [
                    ("Título", 0.),
                    ("Artista", 130.),
                    ("Álbum", 120.),
                    ("Tiempo", 77.),
                    ("Tipo", 60.),
                    ("Tamaño", 84.),
                ]
                .iter()
                .enumerate()
                {
                    if *w == 120. && self.wide() < 900. {
                        continue;
                    }
                    r = r.push(
                        button(i.small(*s).font(SEMI))
                            .padding([7, 0])
                            .width(if *w == 0. {
                                Fill
                            } else {
                                iced::Length::Fixed(*w)
                            })
                            .on_press(A::Sort(n).into())
                            .style(i.button(Plain)),
                    );
                }
                body = body.push(r.push(gap(86.))).push(line(i))
            }
            let mut group = String::new();
            for t in items.iter().take(self.d.limit) {
                if library && self.tab == 4 {
                    let s = &t.artist;
                    if s != &group {
                        group = s.clone();
                        rows = rows.push(pad(10.)).push(label(short(s, 55)))
                    }
                }
                let kind = t.kind;
                let path = t.path.clone();
                let mut r = row![
                    icon(kind.icon(), 18., i.sub),
                    gap(12.),
                    text(short(
                        &t.title,
                        if library {
                            (self.wide() / 29.) as usize
                        } else {
                            60
                        }
                    ))
                    .size(14)
                    .font(SEMI)
                    .width(Fill)
                ]
                .align_y(Center);
                if library {
                    r = r.push(i.small(short(&t.artist, 17)).width(130));
                    if self.wide() >= 900. {
                        r = r.push(
                            i.small(short(self.album_edit(t).map_or(&t.album, |a| &a.title), 16))
                                .width(120),
                        )
                    }
                    r = r.push(
                        i.small(if t.duration > 0. {
                            time(t.duration)
                        } else {
                            "—".into()
                        })
                        .width(77),
                    )
                }
                r = r.push(i.small(ext(&path).to_uppercase()).width(60)).push(
                    i.small(if kind == Kind::Folder {
                        String::new()
                    } else {
                        bytes(t.size)
                    })
                    .width(84),
                );
                let btn = button(r)
                    .width(Fill)
                    .padding([10, 0])
                    .on_press(Msg::Open(path.clone()))
                    .style(i.button(Plain));
                let liked = self.prefs.favorites.contains(&path);
                let row = row![
                    tip(btn, path.display().to_string()),
                    i.ib(
                        if liked { "love" } else { "heart" },
                        "Favorito",
                        Msg::Heart(path.clone()),
                        liked
                    ),
                    i.ib("convert", "Convertir", A::ToConvert(path).into(), false)
                ]
                .align_y(Center)
                .spacing(5);
                rows = rows.push(row)
            }
            if items.len() > self.d.limit {
                rows = rows.push(i.btn("plus", "Mostrar más", A::More.into(), Soft))
            }
            if !global && items.is_empty() {
                rows = rows.push(if library && self.prefs.folders.is_empty() {
                    self.empty(
                        "library",
                        "Aún no hay pistas",
                        "Explora tu música y tus vídeos sin mover los originales.",
                        Msg::PickFolder,
                        "Añadir carpeta",
                    )
                } else {
                    center(i.small(if self.d.scanning {
                        "Buscando archivos…"
                    } else {
                        "No hay resultados"
                    }))
                    .height(160)
                    .into()
                })
            }
        }
        page(body.push(scrollable(rows.width(Fill)).height(Fill)))
    }
    fn empty<'a>(&self, ic: &str, title: &str, sub: &str, msg: Msg, action: &str) -> El<'a> {
        let i = self.ink();
        center(
            column![
                icon(ic, 42., i.sub),
                pad(7.),
                text(title.to_owned()).size(24).font(SEMI),
                i.small(sub),
                pad(8.),
                i.btn("plus", action, msg, Solid)
            ]
            .align_x(Center)
            .spacing(9),
        )
        .height(295)
        .into()
    }
    fn lists(&self) -> El<'_> {
        let i = self.ink();
        let queue = self.page == Queue;
        let mut b = column![heading(if queue {
            "Cola de reproducción"
        } else {
            "Listas y favoritos"
        })]
        .spacing(15);
        if !queue {
            b = b.push(tabs(i, &["Favoritos", "Historial", "Mis listas"], self.tab));
            if self.tab == 2 {
                b = b.push(
                    row![
                        field("Nombre de la lista", &self.d.name, "list")
                            .on_submit(A::NewList.into()),
                        i.btn("plus", "Crear lista", A::NewList.into(), Solid),
                        i.btn("open", "Importar M3U8", A::SelectList.into(), Soft)
                    ]
                    .spacing(10),
                );
                let mut names = row![].spacing(5);
                for name in self.prefs.lists.keys() {
                    names = names.push(i.btn(
                        "list",
                        short(name, 24),
                        A::ChooseList(name.clone()).into(),
                        if *name == self.d.list { Solid } else { Soft },
                    ))
                }
                b = b.push(names.wrap());
                if self.prefs.lists.contains_key(&self.d.list) {
                    let mut r = row![
                        i.btn("save", "Exportar M3U8", A::Save("m3u8").into(), Soft),
                        i.btn("trash", "Eliminar lista", A::DeleteList.into(), Plain)
                    ]
                    .spacing(8);
                    if let Some(t) = &self.current
                        && demo(&t.path).is_none()
                    {
                        r = r.push(i.btn(
                            "plus",
                            if self.list_tracks().contains(&t.path) {
                                "Quitar pista actual"
                            } else {
                                "Añadir pista actual"
                            },
                            A::AddTrack(t.path.clone()).into(),
                            Soft,
                        ))
                    }
                    b = b.push(r.wrap())
                }
            }
        }
        let list = if queue {
            &self.queue[..]
        } else {
            self.list_tracks()
        };
        let mut rows = column![].spacing(4);
        let media: Vec<_> = list
            .iter()
            .filter(|p| Kind::from(p).media())
            .cloned()
            .collect();
        if !media.is_empty() {
            b = b.push(i.btn(
                "play",
                "Reproducir todo",
                Msg::PlaySet(media.clone(), 0),
                Solid,
            ))
        }
        for (n, p) in list.iter().take(self.d.limit).enumerate() {
            let msg = if queue {
                Msg::QueueIndex(n)
            } else if let Some(j) = media.iter().position(|v| v == p) {
                Msg::ListIndex(j)
            } else {
                Msg::Open(p.clone())
            };
            let mut r = row![
                i.small(format!("{:02}", n + 1)),
                i.btn(
                    Kind::from(p).icon(),
                    short(&title(p), 56),
                    msg,
                    if queue && self.index == n { Tab } else { Plain }
                ),
                h()
            ]
            .spacing(14)
            .align_y(Center);
            if queue && self.index != n {
                r = r.push(i.ib(
                    "close",
                    "Quitar de la cola",
                    A::RemoveTrack(n).into(),
                    false,
                ))
            }
            if !queue && self.tab == 0 {
                r = r.push(i.ib("love", "Quitar de favoritos", Msg::Heart(p.clone()), true))
            }
            if !queue && self.tab == 2 {
                r = r.push(i.ib(
                    "close",
                    "Quitar pista",
                    A::AddTrack(p.clone()).into(),
                    false,
                ))
            }
            rows = rows.push(r)
        }
        if list.len() > self.d.limit {
            rows = rows.push(i.btn("plus", "Mostrar más", A::More.into(), Soft))
        }
        if list.is_empty() {
            rows = rows.push(self.empty(
                "list",
                "Sin elementos",
                "Abre un archivo o elige una pista de tu biblioteca.",
                Msg::Go(Library),
                "Biblioteca",
            ))
        }
        page(b.push(scrollable(rows.width(Fill)).height(Fill)))
    }

    fn player_view(&self) -> El<'_> {
        let i = self.ink();
        let Some(t) = &self.current else {
            return center(self.empty(
                "player",
                "Reproductor",
                "Arrastra música o vídeo a la ventana.",
                Msg::Pick,
                "Abrir archivo",
            ))
            .into();
        };
        let content: El = if let Some(video) = &self.frame.video {
            let frame = center(
                w::image(video.clone())
                    .width(Fill)
                    .height(Fill)
                    .content_fit(ContentFit::Contain),
            )
            .style(|_| container::background(Color::BLACK));
            let mut video = stack![frame];
            if self.subtitles
                && let Some((_, line)) = self
                    .lyrics
                    .iter()
                    .rev()
                    .find(|(t, _)| *t <= self.frame.position)
                && !line.is_empty()
            {
                video = video.push(
                    w::bottom_center(
                        container(
                            text(line.clone())
                                .color(WHITE)
                                .size(20)
                                .font(SEMI)
                                .align_x(Center),
                        )
                        .padding([6, 12])
                        .style(|_| container::background(alpha(Color::BLACK, 0.75))),
                    )
                    .padding(18),
                )
            }
            mouse_area(video)
                .on_press(Msg::Pause)
                .on_double_click(Msg::Full)
                .into()
        } else {
            let side = (self.size.height * 0.36).min(390.);
            let art: El = if let Some(pic) = self.playback_art() {
                w::image(pic.clone())
                    .width(side)
                    .height(side)
                    .content_fit(ContentFit::Cover)
                    .border_radius(i.radius)
                    .into()
            } else {
                center(icon(t.kind.icon(), 76., i.sub))
                    .width(side)
                    .height(side)
                    .style(move |_| i.panel())
                    .into()
            };
            let track = column![
                art,
                pad(16.),
                text(short(&t.title, 35)).size(25).font(BOLD),
                i.small(short(
                    self.playback_edit().map_or(&t.artist, |e| &e.artist),
                    48
                ))
            ]
            .align_x(Center)
            .spacing(4);
            let mut bars = row![]
                .align_y(if self.prefs.visual == 1 {
                    iced::Bottom
                } else {
                    iced::alignment::Vertical::Center
                })
                .spacing(4);
            for value in self.frame.bars {
                let height = 3. + value * if self.prefs.motion { 125. } else { 32. };
                bars = bars.push(container(v()).width(5).height(height).style(move |_| {
                    surface(alpha(i.accent, 0.42 + value * 0.58), 5., Color::TRANSPARENT)
                }));
            }
            let spec: El = if self.prefs.visual != 2 {
                center(bars).width(340).height(150).into()
            } else {
                h().into()
            };
            let mut lyrics = column![].spacing(6).align_x(Center);
            let active = self
                .lyrics
                .partition_point(|(s, _)| *s <= self.frame.position)
                .saturating_sub(1);
            for (n, (sec, line)) in self
                .lyrics
                .iter()
                .enumerate()
                .skip(active.saturating_sub(2))
                .take(5)
            {
                lyrics = lyrics.push(i.btn(
                    "",
                    short(line, 48),
                    A::Jump(*sec).into(),
                    if n == active { Solid } else { Plain },
                ))
            }
            center(
                row![track, column![spec, lyrics].spacing(16).align_x(Center)]
                    .align_y(Center)
                    .spacing(48),
            )
            .into()
        };
        if self.full || self.d.quick {
            return content;
        }
        let mut tools = row![i.btn("open", "Abrir", Msg::Pick, Soft), h()]
            .align_y(Center)
            .spacing(6);
        if t.kind == Kind::Video && self.frame.video.is_some() {
            tools = tools.push(i.btn("brush", "Editar fotograma", A::FrameEdit.into(), Soft));
        }
        if t.kind == Kind::Video && !self.lyrics.is_empty() {
            tools = tools.push(i.btn(
                "file",
                "Subtítulos",
                Msg::Subtitle,
                if self.subtitles { Solid } else { Soft },
            ))
        }
        if t.kind == Kind::Audio {
            tools = tools.push(i.btn(
                "wave",
                ["Onda", "Barras", "Sin espectro"][self.prefs.visual % 3],
                Msg::Visual,
                Plain,
            ))
        }
        if demo(&t.path).is_none() {
            tools = tools.push(i.btn(
                "convert",
                "Convertir",
                A::ToConvert(t.path.clone()).into(),
                Plain,
            ))
        }
        tools = tools
            .push((!self.prefs.hide_timer).then(|| {
                i.btn(
                    "clock",
                    if self.d.sleep.is_some() {
                        i.tr("Cancelar pausa").to_owned()
                    } else if self.prefs.english {
                        format!("Pause in {} min", self.prefs.sleep_minutes)
                    } else {
                        format!("Pausar en {} min", self.prefs.sleep_minutes)
                    },
                    A::Timer.into(),
                    Plain,
                )
            }))
            .push(i.ib("close", "Detener y cerrar", Msg::Stop, false));
        page(column![tools, content].spacing(16))
    }
    fn viewer(&self) -> El<'_> {
        let i = self.ink();
        if self.d.busy {
            return center(i.small("Leyendo archivo…")).into();
        }
        let Some(doc) = &self.d.doc else {
            return center(self.empty(
                "photo",
                "Visor",
                "Imágenes, textos, hojas y comprimidos.",
                Msg::Pick,
                "Abrir archivo",
            ))
            .into();
        };
        let item = &doc.item;
        if self.d.quick {
            if let Some(a) = &self.d.display {
                return w::image::viewer(a.clone())
                    .width(Fill)
                    .height(Fill)
                    .max_scale(15.)
                    .into();
            }
            return page(scrollable(text(&doc.text).size(15).font(Font::MONOSPACE)).height(Fill));
        }
        let mut tools = row![
            i.ib("open", "Abrir otro archivo", Msg::Pick, false),
            tip(
                label(short(
                    &item.title,
                    if self.wide() > 1050. { 34 } else { 18 }
                )),
                item.path.display().to_string()
            ),
            h()
        ]
        .spacing(7)
        .align_y(Center);
        let mut body: w::Column<'_, Msg> = column![].spacing(12);
        let content: El = if let Some(a) = &self.d.display {
            if doc.pages > 1 {
                body = body.push(
                    row![
                        i.ib(
                            "back",
                            "Página anterior",
                            A::Sheet(doc.page.saturating_sub(1)).into(),
                            false
                        ),
                        i.small(format!("Página {} de {}", doc.page + 1, doc.pages)),
                        i.ib(
                            "next",
                            "Página siguiente",
                            A::Sheet(doc.page + 1).into(),
                            false
                        )
                    ]
                    .align_y(Center)
                    .spacing(10),
                )
            }
            #[cfg(windows)]
            {
                tools = tools.push(i.ib(
                    "file",
                    "Reconocer texto del original con OCR",
                    A::Ocr.into(),
                    false,
                ));
            }
            for (action, name, ic) in [
                ("rotate", "Girar", "repeat"),
                ("flip", "Voltear", "convert"),
                ("crop", "Recorte cuadrado", "max"),
                ("mono", "Blanco y negro", "photo"),
                ("bright", "Aclarar", "plus"),
                ("original", "Restaurar original", "undo"),
            ] {
                tools = tools.push(i.ib(ic, name, A::Image(action).into(), false))
            }
            if ext(&item.path) != "pdf" {
                tools = tools.push(i.ib(
                    "convert",
                    "Convertir",
                    A::ToConvert(item.path.clone()).into(),
                    false,
                ));
            }
            tools = tools.push(i.btn("brush", "Editar", A::Image("paint").into(), Soft));
            tools = tools.push(i.btn("save", "Guardar PNG", A::Save("png").into(), Solid));
            w::image::viewer(a.clone())
                .width(Fill)
                .height(Fill)
                .max_scale(15.)
                .into()
        } else if matches!(item.kind, Kind::Book | Kind::Text) {
            if item.kind == Kind::Book {
                tools = tools
                    .push(i.btn("table", "XLSX", A::Save("xlsx").into(), Soft))
                    .push(i.btn("save", "Guardar CSV", A::Save("csv").into(), Solid));
                body = body
                    .push(i.small("Primera hoja en formato CSV. Separa las columnas con comas."))
            } else {
                tools = tools
                    .push(i.btn("file", "Markdown", A::Save("md").into(), Soft))
                    .push(i.btn("save", "Guardar TXT", A::Save("txt").into(), Solid));
                if matches!(ext(&item.path).as_str(), "docx" | "pptx" | "odt") {
                    body = body.push(
                        i.small("Texto extraído. Las imágenes y el diseño del original se omiten."),
                    )
                }
            }
            w::text_editor(&self.editor)
                .padding(20)
                .font(Font::MONOSPACE)
                .size(15)
                .height(Fill)
                .on_action(|a| A::Edit(a).into())
                .into()
        } else {
            if item.kind == Kind::Torrent {
                if self.prefs.torrents {
                    tools = tools.push(i.btn(
                        "download",
                        "Iniciar descarga",
                        A::Enqueue("torrent").into(),
                        Solid,
                    ));
                    body=body.push(i.small("Al descargar, los pares y rastreadores pueden ver tu IP. Descarga solo contenido autorizado."))
                    .push(field("Números de archivo separados por comas · en blanco para todos",&self.d.member,"member")).push(self.output())
                } else {
                    body = body.push(i.small("BitTorrent desactivado en Ajustes › Sistema."))
                }
            }
            if item.kind == Kind::Archive {
                tools =
                    tools.push(i.btn("download", "Extraer…", A::Enqueue("extract").into(), Solid));
                body = body
                    .push(field(
                        "Ruta interna de archivo o carpeta · en blanco para extraer todo",
                        &self.d.member,
                        "member",
                    ))
                    .push(self.output())
            }
            scrollable(text(&doc.text).size(15).font(Font::MONOSPACE))
                .height(Fill)
                .into()
        };

        page(column![tools, line(i), body.push(content)].spacing(14))
    }
    fn paint_view(&self) -> El<'_> {
        let i = self.ink();
        let mut tools = row![].spacing(6).align_y(Center);
        for (n, (ic, s)) in [
            ("brush", "Pincel"),
            ("edit", "Borrador blanco"),
            ("min", "Línea"),
            ("max", "Rectángulo"),
        ]
        .iter()
        .enumerate()
        {
            tools = tools.push(i.ib(ic, s, A::Tool(n).into(), n == self.d.tool))
        }
        tools = tools.push(slider(1.0..=32., self.d.width, |v| A::Width(v).into()).width(80));
        for color in [
            0x15151b, 0xf45361, 0xfabb46, 0x33b988, 0x4077fc, 0x974adc, 0xffffff,
        ] {
            let active = color == self.d.color;
            tools =
                tools.push(
                    button(container(space()).width(22).height(22).style(move |_| {
                        surface(c(color), 15., if active { i.text } else { i.line })
                    }))
                    .padding(1)
                    .on_press(A::Color(color).into())
                    .style(i.button(Cover)),
                )
        }
        tools = tools
            .push(h())
            .push(i.ib("undo", "Deshacer", A::Undo.into(), false))
            .push(i.ib("open", "Abrir en el visor", Msg::Pick, false))
            .push(i.btn("save", "Guardar PNG", A::Save("png").into(), Solid));
        let ratio = self.d.canvas.width() as f32 / self.d.canvas.height() as f32;
        let maxh = (self.size.height - if self.current.is_some() { 264. } else { 174. }).max(100.);
        let width = (maxh * ratio).min(self.wide() - 75.);
        let height = width / ratio;
        let board = paint::Board {
            radius: self.d.width,
            color: if self.d.tool == 1 {
                0xffffff
            } else {
                self.d.color
            },
            tool: self.d.tool,
        };
        let sheet = stack![
            w::image(self.d.board.clone())
                .width(width)
                .height(height)
                .content_fit(ContentFit::Fill),
            w::canvas(board).width(width).height(height)
        ];
        page(column![tools, center(sheet)].spacing(10))
    }
    fn output(&self) -> El<'_> {
        let i = self.ink();
        row![
            icon("folder", 18., i.sub),
            i.small(self.destination().map_or_else(
                || "Elige una carpeta".into(),
                |d| short(&d.display().to_string(), 68)
            )),
            h(),
            i.btn("", "Cambiar destino", A::Destination.into(), Soft)
        ]
        .align_y(Center)
        .spacing(10)
        .into()
    }
    fn convert(&self) -> El<'_> {
        let i = self.ink();
        let dl = self.page == Download;
        let zip = !dl && self.tab > 0;
        let mut b = column![heading(if dl {
            i.tr("Descargar de internet")
        } else {
            i.tr("Procesar archivos")
        })]
        .spacing(18);
        if dl {
            b=b.push(i.small("Usa enlaces públicos de contenido propio o con permiso. Pega enlaces individuales o una lista de YouTube."))
                .push(field("Pega un enlace o varios separados por espacios",&self.d.links,"links"));
            if jobs::youtube_list(&self.d.links).is_some() {
                let rows = &self.d.videos;
                if rows.is_empty() {
                    b = b.push(i.btn(
                        "list",
                        if self.d.fetching {
                            "Leyendo lista…"
                        } else {
                            "Ver lista"
                        },
                        A::ListLoad.into(),
                        Soft,
                    ))
                } else {
                    let p = self.d.list_page;
                    let mut panel = column![
                        row![
                            label(format!(
                                "{} de {} vídeos",
                                rows.iter().filter(|v| v.2).count(),
                                rows.len()
                            )),
                            h(),
                            i.btn("", "Todos", A::ListCheck(None, true).into(), Soft),
                            i.btn("", "Ninguno", A::ListCheck(None, false).into(), Plain)
                        ]
                        .align_y(Center)
                        .spacing(10)
                    ]
                    .spacing(10);
                    for (n, (title, _, on)) in rows.iter().enumerate().skip(p * 12).take(12) {
                        panel = panel.push(
                            w::checkbox(*on)
                                .label(format!("{}   {}", n + 1, short(title, 76)))
                                .on_toggle(move |x| A::ListCheck(Some(n), x).into()),
                        )
                    }
                    if rows.len() > 12 {
                        panel = panel.push(
                            row![
                                i.ib(
                                    "back",
                                    "Anterior",
                                    A::ListPage(p.saturating_sub(1)).into(),
                                    false
                                ),
                                i.small(format!("{} / {}", p + 1, rows.len().div_ceil(12))),
                                i.ib(
                                    "next",
                                    "Siguiente",
                                    A::ListPage((p + 1).min((rows.len() - 1) / 12)).into(),
                                    false
                                )
                            ]
                            .align_y(Center)
                            .spacing(12),
                        )
                    }
                    b = b.push(container(panel).padding(18).style(move |_| i.panel()))
                }
            }
        } else {
            b = b.push(tabs(
                i,
                &["Convertir", "ZIP", "TAR.GZ", "7Z", "TAR.XZ"],
                self.tab,
            ));
            let mut inputs = column![].spacing(12);
            if self.d.inputs.is_empty() {
                inputs = inputs.push(label("Arrastra archivos aquí"))
            }
            for path in self.d.inputs.iter().take(12) {
                inputs = inputs.push(i.small(short(&path.display().to_string(), 90)))
            }
            let mut actions = row![i.btn("plus", "Añadir archivos", A::Select.into(), Soft)]
                .spacing(10)
                .align_y(Center);
            if !self.d.inputs.is_empty() {
                actions = actions
                    .push(i.small(format!("{} seleccionados", self.d.inputs.len())))
                    .push(i.btn("trash", "Vaciar", A::Clear.into(), Plain))
            }
            b = b.push(
                container(inputs.push(actions).width(Fill))
                    .padding(22)
                    .style(move |_| i.panel()),
            )
        }
        if !zip {
            let mut formats = row![].spacing(5);
            for (n, f) in jobs::FORMATS.iter().enumerate() {
                if dl && (n == 3 || n > 9) {
                    continue;
                }
                formats = formats.push(i.btn(
                    "",
                    *f,
                    A::Format(n).into(),
                    if self.d.fmt == n { Solid } else { Plain },
                ))
            }
            b = b
                .push(label("Formato de salida"))
                .push(formats.wrap().vertical_spacing(6));
            if dl && self.d.fmt < 3 {
                let mut quality = row![].spacing(6);
                for (n, title) in [
                    (0, "Máxima"),
                    (2160, "4K"),
                    (1080, "1080p"),
                    (720, "720p"),
                    (480, "480p"),
                    (360, "360p"),
                ] {
                    quality = quality.push(i.btn(
                        "",
                        title,
                        A::Resolution(n).into(),
                        if self.d.resolution == n { Solid } else { Plain },
                    ));
                }
                b = b
                    .push(label("Resolución preferida"))
                    .push(quality.wrap().vertical_spacing(6));
            }
            if !dl {
                b = b.push(
                    row![
                        i.small("Recorte opcional en segundos"),
                        field("Inicio", &self.d.start, "start").width(112),
                        field("Final", &self.d.end, "end").width(112)
                    ]
                    .align_y(Center)
                    .spacing(12),
                )
            }
        }
        let (action, caption) = if dl {
            ("dl", "Descargar")
        } else if self.tab == 1 {
            ("zip", "Comprimir en ZIP")
        } else if self.tab == 2 {
            ("tar", "Comprimir en TAR.GZ")
        } else if self.tab == 3 {
            ("7z", "Comprimir en 7Z")
        } else if self.tab == 4 {
            ("xz", "Comprimir en TAR.XZ")
        } else {
            ("convert", "Convertir")
        };
        b = b.push(line(i));
        if !zip {
            b = b.push(self.output())
        }
        b = b.push(i.btn(
            if dl {
                "download"
            } else if zip {
                "zip"
            } else {
                "convert"
            },
            caption,
            A::Enqueue(action).into(),
            Solid,
        ));
        if dl {
            let controls=column![
                i.small(self.d.tool_status.clone()),
                i.small("Actualiza yt-dlp e instala Deno y FFmpeg si faltan. Desde GitHub, con verificación SHA-256. Hasta 300 MB."),
                i.btn("download",if self.d.preparing{"Preparando…"}else{"Preparar descargas"},A::Prepare.into(),Soft)
            ].spacing(10).width(Fill);
            b = b.push(container(controls).padding(16).style(move |_| i.panel()))
        }
        scroll(b)
    }
    fn tasks(&self) -> El<'_> {
        let i = self.ink();
        let mut b = column![heading("Centro de tareas")].spacing(16);
        if let Some((j, _, state)) = &self.d.active {
            let n = state.percent.load(Ordering::Relaxed);
            b = b
                .push(
                    row![
                        label(short(&j.label(), 54)),
                        h(),
                        i.small(format!("{n} %")),
                        matches!(j, jobs::Job::Torrent(..)).then(|| i.btn(
                            "player",
                            if state.paused.load(Ordering::Relaxed) {
                                "Reanudar"
                            } else {
                                "Pausar"
                            },
                            A::PauseJob.into(),
                            Soft
                        )),
                        i.btn("close", "Cancelar cola", A::Cancel.into(), Soft)
                    ]
                    .align_y(Center)
                    .spacing(12),
                )
                .push(w::progress_bar(0.0..=100., n as f32).girth(6))
        } else {
            b = b.push(i.small("No hay operaciones en curso."))
        }
        if self.d.jobs.len() > 12 {
            b = b.push(i.small(format!(
                "{} tareas pendientes · Próximas 12",
                self.d.jobs.len()
            )))
        }
        for (j, _) in self.d.jobs.iter().take(12) {
            b = b.push(i.small(j.label()))
        }
        if self.d.retry.is_some() {
            b = b.push(i.btn(
                "repeat",
                "Reintentar última tarea fallida",
                A::Retry.into(),
                Soft,
            ))
        }
        for path in self.d.results.iter().take(4) {
            b = b.push(i.btn(
                "open",
                short(&path.display().to_string(), 88),
                Msg::Open(path.clone()),
                Soft,
            ))
        }
        b = b.push(line(i)).push(
            row![
                label("Historial"),
                h(),
                i.btn("trash", "Borrar", A::ClearLogs.into(), Plain)
            ]
            .align_y(Center),
        );
        for entry in &self.prefs.logs {
            b = b.push(i.small(entry))
        }
        scroll(b)
    }

    fn create(&self) -> El<'_> {
        let i = self.ink();
        let mut b = column![heading(i.tr("Crear")), pad(10.)].spacing(8);
        for (ic, name, detail, msg) in [
            (
                "file",
                "Documento",
                "Texto o Markdown",
                A::New("Documento.md").into(),
            ),
            (
                "table",
                "Hoja de cálculo",
                "Editar CSV y guardar en XLSX",
                A::New("Hoja.csv").into(),
            ),
            (
                "brush",
                "Dibujo",
                "Lienzo de 1200 × 750",
                A::New("paint").into(),
            ),
            ("photo", "Editar imagen", "Abrir en el visor", Msg::Pick),
            (
                "film",
                "Recortar vídeo",
                "Elegir los tiempos de inicio y final",
                A::New("trim").into(),
            ),
            (
                "zip",
                "Comprimir",
                "ZIP, 7Z, TAR.GZ o TAR.XZ",
                A::New("zip").into(),
            ),
            (
                "open",
                "Abrir comprimido",
                "Ver el contenido o extraer",
                Msg::Pick,
            ),
        ] {
            b = b
                .push(
                    button(
                        row![
                            icon(ic, 22., i.text),
                            column![label(name), i.small(detail)].spacing(4),
                            h(),
                            icon("next", 18., i.sub)
                        ]
                        .align_y(Center)
                        .spacing(16),
                    )
                    .width(Fill)
                    .padding(14)
                    .style(i.button(Plain))
                    .on_press(msg),
                )
                .push(line(i))
        }
        let draft = self.root.join("borrador.txt");
        if draft.is_file() {
            b = b.push(i.btn("undo", "Recuperar borrador", A::Load(draft).into(), Soft))
        }
        scroll(b)
    }
    fn settings_view(&self) -> El<'_> {
        let i = self.ink();
        let s = &self.prefs;
        let mut b = column![
            heading(i.tr("Ajustes")),
            tabs(
                i,
                &[
                    "Apariencia",
                    "General",
                    "Privacidad",
                    "Sistema",
                    "Multimedia",
                    "Acerca de"
                ],
                self.tab
            ),
            line(i)
        ]
        .spacing(19);
        let toggle = |k, name: &'static str, flag| {
            row![
                text(i.tr(name)).size(15),
                h(),
                w::toggler(flag).on_toggle(move |_| Msg::Toggle(k)).size(20)
            ]
            .align_y(Center)
        };
        match self.tab{
 0=>{
   let mut previews=row![].spacing(16);
   for (n,title) in SKINS.iter().enumerate(){
    let theme=Ink::new(&model::Settings{skin:n,..Default::default()},false);
    let active=n==s.skin;
    let color=theme.text;
    let stub=|width:f32,height:f32|container(space()).width(width).height(height).style(move |_|surface(alpha(color,0.28),6.,Color::TRANSPARENT));
    let nav=column![icon("logo",17.,color),pad(4.),icon("home",14.,color),icon("library",14.,color),icon("folder",14.,color)].align_x(Center).spacing(9);
    let mock=row![nav,column![stub(74.,7.),pad(3.),container(icon("play",13.,contrast(theme.accent))).padding([6,14]).style(move |_|surface(theme.accent,if n==2{5.}else{18.},Color::TRANSPARENT)),row![stub(38.,32.),stub(38.,32.),stub(38.,32.)].spacing(7)].spacing(9)].align_y(Center).spacing(18);
    let window=container(mock).width(Fill).padding([20,22]).style(move |_|{let mut st=surface(theme.bg,13.,if active{i.accent}else{i.line});if n==1{st.background=Some(theme.frosted())}st});
    let subtitle=row![text(*title).font(SEMI).size(16),h(),icon(if active{"check"}else{"next"},17.,if active{i.accent}else{i.sub})].align_y(Center);
    previews=previews.push(button(column![window,subtitle].spacing(10)).padding(0).width(Fill).style(i.button(Cover)).on_press(Msg::Skin(n)));
   }
   b=b.push(previews).push(pad(4.)).push(label(i.tr("Tema")));
   let mut variants=row![].spacing(6);
   for (n,(name,color)) in VARIANTS[s.skin].iter().enumerate(){
      let dot=container(space()).width(13).height(13).style(move |_|surface(c(*color),20.,i.line));
      variants=variants.push(button(row![dot,text(*name).font(SEMI).size(14)].align_y(Center).spacing(9)).padding([9,13]).style(i.button(if n==s.variant{Tab}else{Plain})).on_press(Msg::Variant(n)));
   }
   b=b.push(variants.wrap().vertical_spacing(6)).push(line(i));
   if s.skin!=1{b=b.push(toggle("translucent","Transparencia en Onyx y Sistema",s.translucent))}
   if s.acrylic(){b=b.push(row![label(i.tr("Opacidad del cristal")),h(), i.small(format!("{:.0} %",s.opacity*100.)),gap(12),slider(0.1..=1.,s.opacity,|x|A::Opacity(x).into()).width(240).step(0.01f32)].align_y(Center))}
   b=b.push(row![text("Acento personalizado").size(15),h(),field("#RRGGBB",&s.accent,"accent").width(134),i.btn("open","Importar",A::PickTheme.into(),Soft),i.btn("save","Exportar",A::Save("json").into(),Soft)].align_y(Center).spacing(10))
   .push(toggle("motion","Animaciones",s.motion)).push(toggle("art","Ondas de luz en la cabecera",s.show_art))
 },
 1=>{b=b.push(toggle("english","English · Interfaz en inglés (beta)",s.english)).push(toggle("start_paused","Abrir contenido en pausa",s.start_paused)).push(toggle("compact_preview","Vista rápida compacta al abrir",s.compact_preview)).push(toggle("silent_preview","Silenciar la vista rápida",s.silent_preview)).push(toggle("hide_timer","Ocultar temporizador del reproductor",s.hide_timer)).push(label(i.tr("Inicio"))).push(field("Saludo automático según la hora",&s.greeting,"greeting")).push(toggle("date","Fecha",s.show_date)).push(toggle("compact","Cabecera compacta",s.compact)).push(toggle("shortcuts","Accesos rápidos",s.shortcuts)).push(toggle("recent","Mostrar recientes",s.show_recent)).push(toggle("sessions","Mostrar sesiones AERO en Inicio",s.sessions)).push(toggle("stats","Mostrar Tu equipo",s.stats)).push(toggle("remember","Recordar la posición de los vídeos",s.remember)).push(line(i)).push(label("Archivos comprimidos")).push(toggle("archive_close","Cerrar al terminar correctamente",s.archive_close)).push(i.small("Formato predeterminado del Explorador")).push(row(["ZIP","7Z","TAR.GZ","TAR.XZ"].iter().enumerate().map(|(n,f)|i.btn("",*f,Msg::ArchiveFormat(n),if s.archive_format==n{Tab}else{Plain}))).spacing(6)).push(line(i)).push(label(i.tr("Rendimiento"))).push(row(["Ahorro","Equilibrado","GPU"].iter().enumerate().map(|(n,name)|i.btn("",*name,A::Quality(n).into(),if s.quality==n{Solid}else{Soft}))).spacing(8)).push(i.small("Ahorro reduce la frecuencia del espectro. El cambio de motor gráfico se aplica al reiniciar.")).push(self.output()).push(i.btn("eye","Ver bienvenida",A::Help.into(),Soft))},
 2=>{b=b.push(toggle("history","Guardar archivos recientes",s.history)).push(toggle("task_history","Guardar historial de tareas",s.task_history)).push(i.btn("trash","Borrar historial y posiciones",A::ClearHistory.into(),Soft)).push(i.btn("trash","Borrar historial de tareas",A::ClearLogs.into(),Soft)).push(i.small(format!("Datos locales en {}",self.root.display())))},
 3=>{
    b=b.push(toggle("torrents","Permitir descargas BitTorrent",s.torrents));
    #[cfg(windows)]let installed=crate::shell::installed()||self.review;
    #[cfg(not(windows))]let installed=false;
    if installed{
        b=b.push(label(i.tr("Explorador de Windows"))).push(toggle("associations","Añadir a Abrir con y al menú contextual",self.associations))
        .push(toggle("keys","Vista rápida con Espacio al iniciar sesión",self.hotkeys))
        .push(i.small("En el Explorador, selecciona un archivo y pulsa Espacio o Ctrl + Mayús + Espacio. Usa las flechas para navegar y Esc para cerrar."))
        .push(i.btn("check","Aplicar al Explorador",Msg::Integration,Soft)).push(i.btn("open","Aplicaciones predeterminadas de Windows",Msg::Defaults,Plain))
        .push(line(i)).push(toggle("updates","Actualizar desde GitHub automáticamente",s.updates))
        .push(i.small("Se comprueba al iniciar cada 12 horas. Las versiones verificadas se aplican en el siguiente inicio."))
        .push(i.btn("download",if self.updating{"Comprobando…"}else{"Buscar e instalar actualizaciones"},Msg::CheckUpdate,Soft))
        .push(i.small(self.update_message.clone()))
    }else{b=b.push(i.small("Instala AERO con setup.exe en Windows para integrar el Explorador y recibir actualizaciones automáticas."))}
 },
 4=>{
 b=b.push(label(i.tr("Álbumes")))
 .push(row![i.small(i.tr("Tamaño de portada")),h(),i.small(format!("{} px",s.cover_size)),slider(112..=200,s.cover_size,Msg::CoverSize).width(240).step(2u16)].spacing(14).align_y(Center))
 .push(line(i)).push(label(i.tr("Reproductor")))
 .push(row![i.small(i.tr("Temporizador de pausa")),h(),i.small(format!("{} min",s.sleep_minutes)),slider(5..=180,s.sleep_minutes,Msg::SleepMinutes).width(240).step(5u16)].spacing(14).align_y(Center))
 .push(row![i.small("Shift + ← / →"),h(),i.small(format!("{} s",s.jump_seconds)),slider(1..=60,s.jump_seconds,Msg::JumpSeconds).width(240)].spacing(14).align_y(Center))
 .push(line(i)).push(label(i.tr("Descargas"))).push(i.small(i.tr("Formato inicial")))
 .push(row(jobs::FORMATS[..10].iter().enumerate().filter(|(n,_)|*n!=3).map(|(n,name)|i.btn("",*name,Msg::DownloadFormat(n),if s.download_format==n{Tab}else{Plain}))).spacing(6).wrap().vertical_spacing(6))
 },
 _=>{b=b.push(row![icon("logo",34.,i.text),label(concat!("AERO Player  ",env!("CARGO_PKG_VERSION")))].align_y(Center).spacing(14)).push(i.small("David Seva Gonzalvez (ElTal74)   ·   GPL-3.0-or-later")).push(i.small("https://eltal74.github.io/AeroPlayer/")).push(line(i)).push(label(i.tr("Atajos de teclado"))).push(text("Ctrl + O     Abrir archivo\nCtrl + K     Buscar\nEspacio     Reproducir o pausar\n←   →         Anterior o siguiente\nShift + ← / →    Retroceder o avanzar\nF11             Pantalla completa\nEsc             Volver").size(15).line_height(iced::widget::text::LineHeight::Relative(1.7)))}
 }
        scroll(b)
    }
}
fn title_file(path: &Path) -> String {
    title(path)
}
fn episode(s: &str) -> bool {
    let s = s.to_lowercase();
    s.contains("episodio")
        || s.as_bytes().windows(6).any(|p| {
            p[0] == b's' && p[3] == b'e' && [1, 2, 4, 5].iter().all(|i| p[*i].is_ascii_digit())
        })
}

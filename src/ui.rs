use super::*;
use crate::style::*;
use Mode::*;
use chrono::{Datelike, Timelike};
use iced::{
    Center, Color, ContentFit, Fill,
    widget::{
        self as w, button, center, center_y, column, container, hover, mouse_area, row, scrollable,
        space, stack, text, tooltip,
    },
};
pub fn h() -> w::Space {
    space().width(Fill)
}
pub fn v() -> w::Space {
    space().height(Fill)
}
pub fn pad(t: impl Into<iced::Length>) -> w::Space {
    space().height(t)
}
pub fn gap(t: impl Into<iced::Length>) -> w::Space {
    space().width(t)
}
pub fn line<'a>(i: Ink) -> El<'a> {
    container(h())
        .height(1)
        .style(move |_| container::background(i.line))
        .into()
}
pub fn tip<'a>(content: impl Into<El<'a>>, s: impl Into<String>) -> El<'a> {
    tooltip(
        content,
        text(s.into()).size(12).color(WHITE),
        tooltip::Position::FollowCursor,
    )
    .gap(12)
    .padding(8)
    .snap_within_viewport(true)
    .delay(Duration::from_millis(440))
    .style(|_| surface(c(0x212126), 7., alpha(WHITE, 0.12)))
    .into()
}
impl Ink {
    pub fn btn<'a>(self, name: &str, label: impl Into<String>, msg: Msg, mode: Mode) -> El<'a> {
        let label = label.into();
        let label = self.tr(&label).to_owned();
        let color = match mode {
            Solid => contrast(self.accent),
            Hero => c(0x0b0b0d),
            Shade => WHITE,
            Plain => self.sub,
            _ => self.text,
        };
        let mut r = row![].spacing(9).align_y(Center);
        if !name.is_empty() {
            r = r.push(icon(name, 17., color))
        }
        r = r.push(text(label.clone()).font(SEMI).size(14));
        tip(
            button(r)
                .style(self.button(mode))
                .padding([10, 17])
                .on_press(msg),
            label,
        )
    }
    pub fn ib<'a>(self, name: &str, label: &str, msg: Msg, on: bool) -> El<'a> {
        tip(
            button(center(icon(
                name,
                18.,
                if on { self.accent } else { self.sub },
            )))
            .width(35)
            .height(35)
            .padding(0)
            .style(self.button(if on { Tab } else { Plain }))
            .on_press(msg),
            self.tr(label),
        )
    }
    pub fn small<'a>(self, s: impl Into<String>) -> w::Text<'a> {
        text(s.into()).size(13).color(self.sub)
    }
}
impl App {
    pub fn expanded(&self) -> bool {
        (self.prefs.expanded != (self.prefs.skin == 2)) && self.size.width > 1010.
    }
    pub fn wide(&self) -> f32 {
        self.size.width - if self.expanded() { 200. } else { 76. }
    }
    pub fn view(&self) -> El<'_> {
        let i = self.ink();
        if let Some(p) = &self.parcel
            && p.standalone
        {
            return self.parcel_view(p);
        }
        let page = if self.setup {
            self.setup_view()
        } else {
            match self.page {
                Home => self.home(),
                _ => self.inner(),
            }
        };
        let mut main = if let Some(path) = &self.quick_file {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let header = row![
                i.ib("back", "Anterior", Msg::Neighbour(-1), false),
                i.ib("next", "Siguiente", Msg::Neighbour(1), false),
                mouse_area(
                    container(
                        text(short(
                            &name,
                            ((self.size.width - 200.) / 10.).clamp(6., 46.) as usize
                        ))
                        .font(SEMI)
                        .size(14)
                    )
                    .width(Fill)
                    .padding(10)
                )
                .on_press(Msg::Drag),
                (self.size.width > 720.).then(|| i.small("Espacio o Esc para cerrar")),
                i.ib("close", "Cerrar", Msg::Exit, false)
            ]
            .align_y(Center)
            .spacing(8)
            .padding([6, 14]);
            column![header, line(i), page]
        } else if self.full || self.d.quick || self.setup {
            column![page]
        } else {
            column![row![self.rail(), column![self.header(), page].width(Fill)].height(Fill)]
        };
        if self.current.is_some() {
            main = main.push(self.bar())
        }
        let radius = if self.full || self.maximized { 0. } else { 6. };
        let body = container(main)
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(if i.skin == 1 {
                    i.frosted()
                } else if self.prefs.translucent {
                    alpha(i.bg, 0.14 + 0.64 * i.glass).into()
                } else {
                    gradient(
                        if i.skin == 0 && !i.light {
                            c(0x101013)
                        } else {
                            i.bg
                        },
                        i.bg,
                    )
                }),
                border: iced::Border::default()
                    .rounded(radius)
                    .width(if radius == 0. { 0. } else { 1. })
                    .color(alpha(i.text, if i.skin == 1 { 0.2 } else { 0.09 })),
                text_color: Some(i.text),
                ..Default::default()
            });
        let mut layers = stack![body];
        if let Some(p) = &self.parcel {
            return layers
                .push(w::opaque(
                    center(container(self.parcel_view(p)).width(508).height(468))
                        .style(|_| container::background(alpha(Color::BLACK, 0.5))),
                ))
                .into();
        }
        if let Some(dialog) = self.album_dialog() {
            return layers.push(w::opaque(dialog)).into();
        }
        if self.d.help {
            let guide=column![icon("logo",40.,i.accent),text("Bienvenido a AERO").font(BOLD).size(26),text("Abre un archivo con Ctrl + O o arrástralo aquí. Añade una carpeta para indexar música y vídeo. Ctrl + K busca en todas las secciones.").size(16),i.btn("check","Entendido",desk::Action::Help.into(),Solid)].spacing(20);
            layers = layers.push(w::opaque(
                center(
                    container(guide)
                        .width(460)
                        .padding(32)
                        .style(move |_| i.panel()),
                )
                .style(|_| container::background(alpha(Color::BLACK, 0.55))),
            ))
        } else if self.prefs.tutorial
            && self.page == Home
            && !self.setup
            && !self.full
            && !self.d.quick
        {
            layers = layers.push(
                w::bottom_right(i.btn("eye", "Guía rápida", desk::Action::Help.into(), Soft))
                    .padding(18),
            )
        }
        if let Some((s, _)) = &self.toast {
            layers = layers.push(
                w::bottom_right(
                    container(
                        row![
                            text(short(s, 105)).size(14),
                            i.ib("close", "Cerrar", Msg::Dismiss, false)
                        ]
                        .align_y(Center)
                        .spacing(10),
                    )
                    .max_width(500)
                    .padding([8, 14])
                    .style(move |_| i.panel()),
                )
                .padding(20),
            )
        }
        layers.into()
    }
    fn header(&self) -> El<'_> {
        let i = self.ink();
        let mut controls = row![
            i.ib("back", "Atrás", Msg::Back, false),
            i.ib("next", "Adelante", Msg::Forward, false),
            gap(8),
            text(i.tr(self.page.label())).size(16).font(SEMI)
        ]
        .align_y(Center);
        if self.size.width > 1000. {
            controls = controls.push(gap(10))
        }
        let key = container(text("Ctrl  K").font(SEMI).size(11).color(i.sub))
            .padding([2, 6])
            .style(move |_| surface(alpha(i.text, 0.03), 5., i.line));
        let search = button(
            row![
                icon("search", 16., i.sub),
                text(i.tr("Buscar en AERO")).size(14).color(i.sub),
                h(),
                key
            ]
            .align_y(Center)
            .spacing(10),
        )
        .width((self.size.width * 0.32).min(440.))
        .padding([8, 14])
        .style(i.button(Soft))
        .on_press(Msg::Go(Search));
        let head = row![
            controls,
            h(),
            search,
            h(),
            i.ib(
                "tasks",
                "Centro de tareas",
                Msg::Go(Tasks),
                self.page == Tasks
            ),
            i.ib(
                "queue",
                "Cola de reproducción",
                Msg::Go(Queue),
                self.page == Queue
            ),
            gap(12),
            container(v())
                .height(18)
                .width(1)
                .style(move |_| container::background(i.line)),
            gap(9),
            i.ib("min", "Minimizar", Msg::Min, false),
            i.ib("max", "Maximizar o restaurar", Msg::Max, false),
            i.ib("close", "Cerrar", Msg::Exit, false)
        ]
        .align_y(Center)
        .height(70)
        .padding([0, 17]);
        mouse_area(head)
            .on_press(Msg::Drag)
            .on_double_click(Msg::Max)
            .into()
    }
    fn rail(&self) -> El<'_> {
        let i = self.ink();
        let expanded = self.expanded();
        let width = if expanded { 200. } else { 76. };
        let brand = row![icon("logo", 32., i.text)]
            .align_y(Center)
            .spacing(12)
            .push(expanded.then_some(text("AERO").size(20).font(BOLD)));
        let mut r = column![
            tip(
                button(center(brand))
                    .height(70)
                    .width(width)
                    .padding(0)
                    .style(i.button(Cover))
                    .on_press(Msg::Expand),
                "AERO Player · Contraer o ampliar"
            ),
            pad(10)
        ]
        .align_x(Center)
        .height(Fill);
        for (n, &(p, name, ic)) in NAV.iter().take(10).enumerate() {
            if n == 3 || n == 6 {
                r = r.push(
                    container(line(i))
                        .width(if expanded { 155 } else { 26 })
                        .padding([9, 0]),
                )
            }
            if n == 9 {
                r = r.push(v())
            }
            let name = if self.prefs.english {
                [
                    "Home",
                    "Library",
                    "Files",
                    "Paint",
                    "Player",
                    "Viewer",
                    "Convert",
                    "Downloads",
                    "Playlists",
                    "Settings",
                ][n]
            } else {
                name
            };
            let active = self.page == p;
            let color = if active { i.accent } else { i.sub };
            let row = row![icon(ic, 21., color)]
                .align_y(Center)
                .spacing(15)
                .push(expanded.then_some(text(name).font(SEMI).size(14).color(i.text)));
            let b = button(if expanded {
                center_y(row).padding([0, 15])
            } else {
                center(row)
            })
            .padding(0)
            .width(width - 32.)
            .height(if self.size.height < 700. { 35 } else { 43 })
            .style(i.button(if active { Tab } else { Plain }))
            .on_press(Msg::Go(p));
            let marker = container(v()).width(3).height(23).style(move |_| {
                surface(
                    if active && i.skin != 1 {
                        i.accent
                    } else {
                        Color::TRANSPARENT
                    },
                    3.,
                    Color::TRANSPARENT,
                )
            });
            r = r
                .push(row![marker, gap(13.), tip(b, name), gap(16.)].align_y(Center))
                .push(pad(4.));
        }
        let r = r.push(pad(11.));
        if i.skin == 1 {
            let rail = container(glass::lens(self.size, 27., i, self.prefs.motion))
                .height(Fill)
                .width(Fill)
                .padding([9, 7]);
            return stack![rail, r].width(width).height(Fill).into();
        }
        row![
            container(r)
                .width(width - 1.)
                .clip(true)
                .style(move |_| surface(
                    alpha(i.bg, if i.skin == 1 { 0.32 } else { 0.64 }),
                    6.,
                    Color::TRANSPARENT
                )),
            container(v())
                .width(1)
                .style(move |_| container::background(i.line))
        ]
        .into()
    }
    fn home(&self) -> El<'_> {
        let i = self.ink();
        let now = chrono::Local::now();
        let hello = match now.hour() {
            6..=12 => "Buenos días",
            13..=19 => "Buenas tardes",
            _ => "Buenas noches",
        };
        let hello = i.tr(hello);
        let date = format!(
            "{}, {} de {} de {}",
            [
                "Lunes",
                "Martes",
                "Miércoles",
                "Jueves",
                "Viernes",
                "Sábado",
                "Domingo"
            ][now.weekday().num_days_from_monday() as usize],
            now.day(),
            [
                "enero",
                "febrero",
                "marzo",
                "abril",
                "mayo",
                "junio",
                "julio",
                "agosto",
                "septiembre",
                "octubre",
                "noviembre",
                "diciembre"
            ][now.month0() as usize],
            now.year()
        );
        let wide = self.wide() - 68.;
        let tall = if self.prefs.compact {
            168.
        } else {
            (wide * 0.205).clamp(192., 275.)
        };
        let hello = if self.prefs.greeting.trim().is_empty() {
            hello.to_owned()
        } else {
            short(
                self.prefs.greeting.trim(),
                if wide > 900. { 27 } else { 19 },
            )
        };
        let art = self.prefs.show_art;
        let welcome = column![
            text(hello)
                .size(if wide > 900. && !self.prefs.compact {
                    40
                } else {
                    32
                })
                .font(BOLD)
                .color(if art { WHITE } else { i.text }),
            pad(3.),
            self.prefs
                .show_date
                .then(|| text(date)
                    .size(15)
                    .color(if art { c(0xbfbfc6) } else { i.sub })),
            pad(if self.prefs.compact { 14. } else { 22. }),
            row![
                i.btn(
                    "open",
                    "Abrir archivo",
                    Msg::Pick,
                    if art { Hero } else { Solid }
                ),
                i.btn(
                    "plus",
                    "Añadir carpeta",
                    Msg::PickFolder,
                    if art { Shade } else { Soft }
                )
            ]
            .spacing(12)
        ]
        .align_x(iced::Left);
        let banner: El = if art {
            stack![
                w::image(self.banner())
                    .opacity(if i.skin == 1 {
                        0.24 + 0.20 * i.glass
                    } else {
                        1.
                    })
                    .width(Fill)
                    .height(tall)
                    .content_fit(ContentFit::Cover)
                    .border_radius(i.radius + 4.),
                center_y(welcome).padding([0, 38]).height(tall)
            ]
            .into()
        } else {
            container(welcome).padding([16, 0]).into()
        };
        let mut quick = row![].spacing(12);
        for (label, g, m) in [
            ("Biblioteca", "library", Msg::Go(Library)),
            ("Archivos", "folder", Msg::Go(Files)),
            ("Convertir", "convert", Msg::Go(Convert)),
            ("Crear", "plus", Msg::Go(Create)),
            ("Vista rápida", "eye", desk::Action::Quick.into()),
        ] {
            let b = button(center(
                row![icon(g, 18., i.text), text(label).font(SEMI).size(14)]
                    .spacing(10)
                    .align_y(Center),
            ))
            .height(48)
            .width(Fill)
            .padding(0)
            .style(move |theme, status| {
                let mut b = i.button(Soft)(theme, status);
                if i.skin == 1 {
                    b.border.radius = 24.into();
                    if matches!(status, button::Status::Active) {
                        b.border.color = alpha(WHITE, 0.16);
                        b.background = Some(alpha(WHITE, 0.055).into());
                        b.shadow = Default::default();
                    }
                } else {
                    b.border.radius = i.radius.into();
                }
                b
            })
            .on_press(m);
            if i.skin == 1 {
                quick = quick.push(
                    stack![
                        glass::lens(self.size, 24., i, self.prefs.motion),
                        tip(b, label)
                    ]
                    .width(Fill)
                    .height(48),
                )
            } else {
                quick = quick.push(tip(b, label))
            }
        }
        let mut body = column![
            banner,
            self.prefs.shortcuts.then(|| column![pad(16.), quick]),
            pad(if self.prefs.compact { 16. } else { 26. })
        ];
        if !self.prefs.resume.is_empty() && self.prefs.remember {
            let mut items = row![].spacing(10);
            for (p, sec) in self.prefs.resume.iter().take(3) {
                items = items.push(i.btn(
                    "play",
                    format!("{}  ·  {}", short(&title(p), 21), time(*sec)),
                    Msg::Open(p.clone()),
                    Soft,
                ))
            }
            body = body
                .push(text("Continuar viendo").font(BOLD).size(21))
                .push(pad(12.))
                .push(items.wrap())
                .push(pad(22.));
        }
        if self.prefs.show_recent && !self.prefs.recent.is_empty() {
            body = body.push(self.section("Recientes", Lists)).push(pad(12.));
            let mut items = row![].spacing(10);
            for p in self.prefs.recent.iter().take(3) {
                items = items.push(i.btn(
                    Kind::from(p).icon(),
                    short(&title(p), 23),
                    Msg::Open(p.clone()),
                    Soft,
                ))
            }
            body = body.push(items.wrap()).push(pad(25.));
        }
        if self.prefs.sessions {
            let tracks = (0..6).map(session).collect::<Vec<_>>();
            let mut gallery = row![].spacing(16.);
            for (j, (name, genre)) in SESSIONS.iter().enumerate() {
                let tile = (wide - 80.) / 6.;
                let over = center(
                    container(center(icon("play", 20., c(0x09090b))))
                        .width(42)
                        .height(42)
                        .style(|_| surface(WHITE, 25., Color::TRANSPARENT)),
                );
                let im = hover(
                    w::image(self.cover(j))
                        .width(Fill)
                        .height(tile)
                        .border_radius(i.radius - 2.)
                        .content_fit(ContentFit::Cover),
                    over,
                );
                gallery = gallery.push(
                    button(
                        column![
                            im,
                            pad(9.),
                            text(*name).font(SEMI).size(15),
                            pad(2.),
                            i.small(*genre)
                        ]
                        .width(Fill),
                    )
                    .padding(0)
                    .width(Fill)
                    .style(i.button(Cover))
                    .on_press(Msg::PlaySet(tracks.clone(), j)),
                );
            }
            let heading = row![
                text("Sesiones AERO").font(BOLD).size(21),
                h(),
                i.btn("play", "Reproducir todo", Msg::PlaySet(tracks, 0), Plain)
            ]
            .align_y(Center);
            body = body
                .push(heading)
                .push(pad(10.))
                .push(gallery)
                .push(pad(25.))
        }
        if self.prefs.stats {
            body = body
                .push(self.section("Tu equipo", Settings))
                .push(pad(12.))
                .push(self.equipment())
        }
        scrollable(body.padding([2, 34]).push(pad(36.)))
            .height(Fill)
            .into()
    }
    fn section(&self, label: &str, p: Page) -> El<'_> {
        row![
            text(label.to_string()).font(BOLD).size(21),
            h(),
            self.ink().ib("next", p.label(), Msg::Go(p), false)
        ]
        .align_y(Center)
        .into()
    }
    fn bar(&self) -> El<'_> {
        let i = self.ink();
        let Some(t) = &self.current else {
            return h().into();
        };
        if self.d.quick {
            let pos = self.seeking.unwrap_or(self.frame.position);
            return container(
                row![
                    i.ib(
                        if self.paused { "play" } else { "pause" },
                        "Pausa",
                        Msg::Pause,
                        false
                    ),
                    i.small(time(pos)),
                    w::slider(0.0..=t.duration.max(0.1), pos, Msg::Seek)
                        .step(0.1f32)
                        .on_release(Msg::SeekDone),
                    i.small(time(t.duration)),
                    i.ib(
                        if self.muted { "mute" } else { "speaker" },
                        "Silencio",
                        Msg::Mute,
                        self.muted
                    )
                ]
                .align_y(Center)
                .spacing(8),
            )
            .padding(8)
            .into();
        }
        let art: El = if let Some(a) = self.playback_art() {
            w::image(a.clone())
                .width(48)
                .height(48)
                .border_radius(7)
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            center(icon(t.kind.icon(), 24., i.sub))
                .width(48)
                .height(48)
                .style(move |_| i.panel())
                .into()
        };
        let liked = self.prefs.favorites.contains(&t.path);
        let left = row![
            art,
            column![
                text(short(&t.title, (self.size.width / 55.) as usize))
                    .size(14)
                    .font(SEMI),
                i.small(short(
                    self.playback_edit().map_or(&t.artist, |e| &e.artist),
                    20
                ))
            ]
            .spacing(3),
            i.ib(
                if liked { "love" } else { "heart" },
                "Favorito",
                Msg::Heart(t.path.clone()),
                liked
            )
        ]
        .spacing(7)
        .width(iced::Length::FillPortion(3))
        .align_y(Center);
        let controls = row![
            i.ib("shuffle", "Aleatorio", Msg::Shuffle, self.shuffle),
            i.ib("prev", "Anterior", Msg::Skip(-1), false),
            tip(
                button(center(icon(
                    if self.playing() { "pause" } else { "play" },
                    18.,
                    contrast(i.accent)
                )))
                .width(38)
                .height(38)
                .padding(0)
                .style(i.button(Solid))
                .on_press(Msg::Pause),
                "Reproducir o pausar"
            ),
            i.ib("skip", "Siguiente", Msg::Skip(1), false),
            i.ib("repeat", "Repetir cola", Msg::Repeat, self.repeat)
        ]
        .spacing(8)
        .align_y(Center);
        let pos = self.seeking.unwrap_or(self.frame.position);
        let seek = row![
            i.small(time(pos)),
            w::slider(0.0..=t.duration.max(0.1), pos, Msg::Seek)
                .step(0.1f32)
                .on_release(Msg::SeekDone),
            i.small(time(t.duration))
        ]
        .spacing(9)
        .align_y(Center);
        let mid = column![controls, seek]
            .align_x(Center)
            .spacing(4)
            .width(iced::Length::FillPortion(5));
        let right = row![h()]
            .push(
                (self.size.width >= 1060.)
                    .then(|| i.btn("", format!("{}×", self.prefs.speed), Msg::Speed, Plain)),
            )
            .push(i.ib("wave", "Reproductor", Msg::Go(Player), self.page == Player))
            .push(i.ib(
                if self.muted { "mute" } else { "speaker" },
                "Silencio",
                Msg::Mute,
                false,
            ))
            .push(
                w::slider(
                    0.0..=1.,
                    if self.muted { 0. } else { self.prefs.volume },
                    Msg::Level,
                )
                .step(0.01f32)
                .width(72),
            )
            .push(i.ib("full", "Pantalla completa", Msg::Full, self.full))
            .align_y(Center)
            .width(iced::Length::FillPortion(3));
        container(column![
            line(i),
            row![left, mid, right]
                .align_y(Center)
                .spacing(10)
                .padding([12, 20])
        ])
        .style(move |_| {
            surface(
                if i.skin == 1 {
                    alpha(i.surface, 0.09 + 0.18 * i.glass)
                } else {
                    i.surface
                },
                6.,
                Color::TRANSPARENT,
            )
        })
        .into()
    }
}

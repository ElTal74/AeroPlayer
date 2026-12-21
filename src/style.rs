use crate::model::Settings;
use iced::{
    Background, Border, Color, Font, Gradient, Radians, Theme,
    font::Weight,
    gradient,
    widget::{button, container, svg},
};
pub const BOLD: Font = Font {
    weight: Weight::Bold,
    ..FONT
};
pub const SEMI: Font = Font {
    weight: Weight::Semibold,
    ..FONT
};
#[cfg(target_os = "windows")]
pub const FONT: Font = Font::with_name("Segoe UI");
#[cfg(not(target_os = "windows"))]
pub const FONT: Font = Font::DEFAULT;
pub const WHITE: Color = Color::WHITE;
pub fn c(v: u32) -> Color {
    Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub fn alpha(v: Color, a: f32) -> Color {
    Color { a, ..v }
}
pub fn contrast(v: Color) -> Color {
    if v.relative_luminance() > 0.18 {
        c(0x08080a)
    } else {
        WHITE
    }
}
pub const SKINS: [&str; 3] = ["Ónix", "Liquid Glass", "Fluent"];
pub const VARIANTS: [&[(&str, u32)]; 3] = [
    &[
        ("Ónix", 0xffffff),
        ("Medianoche", 0x8fb1ff),
        ("Ámbar", 0xf5b54a),
        ("Rubí", 0xff5c72),
        ("Jade", 0x4be0a6),
        ("Ónix claro", 0x16161b),
    ],
    &[
        ("Cristal", 0xe7eeff),
        ("Zafiro", 0x91c1ff),
        ("Bosque", 0x8ddbc4),
        ("Cielo", 0xc1dbff),
        ("Agua", 0x9fe5ec),
        ("Océano", 0x67b9ee),
        ("Humo", 0xcfcfd6),
        ("Perla", 0xe7d9f9),
        ("Laguna", 0x80e6ce),
        ("Aurora", 0x7be6d6),
        ("Grafito", 0xeeeeff),
        ("Índigo", 0xbfbaff),
        ("Malva", 0xe2b7ff),
        ("Azul noche", 0xb2c4ff),
        ("Champán", 0xffdfa0),
        ("Cobre", 0xffae88),
    ],
    &[
        ("Sistema", 0x0067c0),
        ("Claro", 0x0067c0),
        ("Oscuro", 0x60cdff),
        ("Alto contraste", 0xfff600),
    ],
];
#[derive(Clone, Copy)]
pub struct Ink {
    pub skin: usize,
    pub bg: Color,
    pub surface: Color,
    pub text: Color,
    pub sub: Color,
    pub line: Color,
    pub accent: Color,
    pub radius: f32,
    pub english: bool,
    pub glass: f32,
    pub light: bool,
}
pub fn gradient(a: Color, b: Color) -> Background {
    Gradient::Linear(
        gradient::Linear::new(Radians(0.))
            .add_stop(0., a)
            .add_stop(1., b),
    )
    .into()
}
impl Ink {
    pub fn tr(self, s: &str) -> &str {
        if !self.english {
            return s;
        }
        match s {
            "Tamaño de portada" => "Cover size",
            "Temporizador de pausa" => "Sleep timer",
            "Formato inicial" => "Default format",
            "Cerrar al terminar" => "Close when finished",
            "Cerrar al terminar correctamente" => "Close after successful archive operations",
            "Nombre del archivo" => "File name",
            "Carpeta de extracción" => "Extraction folder",
            "Contraseña opcional · AES-256" => "Optional password · AES-256",
            "Contraseña si el archivo está protegido" => "Password for protected archives",
            "Compresión completada" => "Compression complete",
            "Extracción completada" => "Extraction complete",
            "Ocultar álbum" => "Hide album",
            "Mostrar álbum" => "Unhide album",
            "Ocultos" => "Hidden",
            "Editar álbum" => "Edit album",
            "Cambiar portada" => "Change cover",
            "Comprimir" => "Compress",
            "Extraer" => "Extract",
            "Destino" => "Destination",
            "Abrir carpeta" => "Open folder",
            "Cancelar" => "Cancel",
            "Inicio" => "Home",
            "Biblioteca" => "Library",
            "Archivos" => "Files",
            "Reproductor" => "Player",
            "Visor" => "Viewer",
            "Conversor" => "Converter",
            "Descargas" => "Downloads",
            "Listas" => "Playlists",
            "Recuperación" => "Recovery",
            "Limpieza" => "Cleanup",
            "Cancelando la tarea. Cierra de nuevo al terminar." => {
                "Cancelling. Close again once the task has finished."
            }
            "Ajustes" => "Settings",
            "Cola" => "Queue",
            "Tareas" => "Tasks",
            "Crear" => "Create",
            "Buscar" => "Search",
            "Buscar en AERO" => "Search AERO",
            "Buenos días" => "Good morning",
            "Buenas tardes" => "Good afternoon",
            "Buenas noches" => "Good evening",
            "Apariencia" => "Appearance",
            "Privacidad" => "Privacy",
            "Sistema" => "System",
            "Acerca de" => "About",
            "Tema" => "Theme",
            "Opacidad del cristal" => "Glass opacity",
            "Transparencia en Onyx y Sistema" => "Transparency in Onyx and System",
            "Animaciones" => "Animations",
            "Ondas de luz en la cabecera" => "Header light waves",
            "Abrir contenido en pausa" => "Start playback paused",
            "Vista rápida compacta al abrir" => "Start with a compact preview",
            "Silenciar la vista rápida" => "Mute quick preview",
            "Ocultar temporizador del reproductor" => "Hide player timer",
            "Fecha" => "Date",
            "Cabecera compacta" => "Compact header",
            "Accesos rápidos" => "Shortcuts",
            "Mostrar recientes" => "Show recent files",
            "Mostrar sesiones AERO en Inicio" => "Show AERO sessions on Home",
            "Mostrar Tu equipo" => "Show computer information",
            "Recordar la posición de los vídeos" => "Resume videos",
            "Guardar archivos recientes" => "Keep recent files",
            "Permitir descargas BitTorrent" => "Allow BitTorrent downloads",
            "Actualizar desde GitHub automáticamente" => "Update automatically from GitHub",
            "Rendimiento" => "Performance",
            "Ahorro" => "Eco",
            "Equilibrado" => "Balanced",
            "Mi biblioteca" => "My library",
            "Canciones" => "Songs",
            "Vídeos" => "Videos",
            "Series" => "Shows",
            "Álbumes" => "Albums",
            "Artistas" => "Artists",
            "Carpetas" => "Folders",
            "Añadir carpeta" => "Add folder",
            "Abrir" => "Open",
            "Abrir archivo" => "Open file",
            "Abrir otro archivo" => "Open another file",
            "Editar" => "Edit",
            "Editar fotograma" => "Edit frame",
            "Guardar PNG" => "Save PNG",
            "Convertir" => "Convert",
            "Descargar" => "Download",
            "Descargar de internet" => "Download from the web",
            "Procesar archivos" => "Process files",
            "Ver lista" => "View playlist",
            "Todos" => "All",
            "Ninguno" => "None",
            "Anterior" => "Previous",
            "Siguiente" => "Next",
            "Atrás" => "Back",
            "Adelante" => "Forward",
            "Cerrar" => "Close",
            "Reproducir o pausar" => "Play or pause",
            "Pausa" => "Pause",
            "Pausar en 30 min" => "Pause in 30 min",
            "Cancelar pausa" => "Cancel timer",
            "Pantalla completa" => "Full screen",
            "Silencio" => "Mute",
            "Detener y cerrar" => "Stop and close",
            "Guardar" => "Save",
            "Vaciar" => "Clear",
            "Importar" => "Import",
            "Exportar" => "Export",
            "Girar" => "Rotate",
            "Voltear" => "Flip",
            "Aclarar" => "Brighten",
            "Blanco y negro" => "Grayscale",
            "Restaurar original" => "Reset",
            "Recorte cuadrado" => "Square crop",
            "Vista rápida" => "Quick preview",
            "Añadir archivos" => "Add files",
            "Preparar descargas" => "Set up downloads",
            "Tu equipo" => "Your computer",
            "Recientes" => "Recent files",
            "Explorador de Windows" => "Windows Explorer",
            "Aplicar al Explorador" => "Apply to Explorer",
            "Añadir a Abrir con y al menú contextual" => "Add to Open with and the context menu",
            "Vista rápida con Espacio al iniciar sesión" => "Enable Space preview at sign-in",
            "Ver bienvenida" => "Show welcome screen",
            "Atajos de teclado" => "Keyboard shortcuts",
            "Borrar historial y posiciones" => "Clear history and resume points",
            "Borrar historial de tareas" => "Clear task history",
            _ => s,
        }
    }
    pub fn new(s: &Settings, dark: bool) -> Self {
        let skin = s.skin.min(2);
        let v = s.variant;
        let light = skin == 0 && v == 5 || skin == 2 && (v == 1 || v == 0 && !dark);
        let mut accent = c(VARIANTS[skin].get(v).unwrap_or(&VARIANTS[skin][0]).1);
        if skin == 2 && v == 0 && dark {
            accent = c(0x60cdff)
        }
        if s.accent.trim_start_matches('#').len() == 6
            && let Ok(value) = u32::from_str_radix(s.accent.trim_start_matches('#'), 16)
        {
            accent = c(value)
        }
        let (bg, surface, text, sub, line) = match (skin, light) {
            (1, _) => {
                let base = if (10..14).contains(&v) {
                    c(0x121221)
                } else {
                    c(0x11151c)
                };
                (
                    base,
                    c(0x212633),
                    c(0xf9fbff),
                    c(0xdce6f5),
                    alpha(WHITE, 0.22),
                )
            }
            (2, true) => (
                c(0xf3f3f5),
                WHITE,
                c(0x19191b),
                c(0x57585e),
                alpha(Color::BLACK, 0.09),
            ),
            (2, false) if v == 3 => (Color::BLACK, Color::BLACK, WHITE, WHITE, WHITE),
            (2, false) => (
                c(0x202020),
                c(0x2d2d2d),
                WHITE,
                c(0xd0d0d0),
                alpha(WHITE, 0.09),
            ),
            (_, true) => (
                c(0xf9f9fa),
                WHITE,
                c(0x131316),
                c(0x5c5c65),
                alpha(Color::BLACK, 0.105),
            ),
            _ => (
                c(0x09090b),
                c(0x141417),
                c(0xf4f4f5),
                c(0xa1a1aa),
                alpha(WHITE, 0.09),
            ),
        };
        Self {
            skin,
            bg,
            surface: if skin != 1 && s.translucent {
                alpha(surface, 0.22 + 0.44 * s.opacity)
            } else {
                surface
            },
            text,
            sub,
            line,
            accent,
            radius: [12., 19., 8.][skin],
            english: s.english,
            glass: s.opacity.clamp(0.1, 1.),
            light,
        }
    }
    pub fn theme(self) -> Theme {
        Theme::custom(
            SKINS[self.skin],
            iced::theme::Palette {
                background: self.bg,
                text: self.text,
                primary: self.accent,
                success: c(0x29b67a),
                danger: c(0xef5267),
                warning: c(0xf4ad45),
            },
        )
    }
    pub fn frosted(self) -> Background {
        let a = self.accent;
        let tint = |k: f32| Color {
            r: 0.03 + k * a.r,
            g: 0.045 + k * a.g,
            b: 0.075 + k * a.b,
            a: 0.14 + 0.64 * self.glass,
        };
        Gradient::Linear(
            gradient::Linear::new(Radians(2.26))
                .add_stop(0., tint(0.18))
                .add_stop(0.29, tint(0.058))
                .add_stop(0.54, tint(0.112))
                .add_stop(0.76, tint(0.035))
                .add_stop(1., tint(0.16)),
        )
        .into()
    }
    pub fn panel(self) -> container::Style {
        let mut st = surface(self.surface, self.radius, self.line);
        if self.skin == 1 {
            st.background = Some(self.glaze(0.));
            st.shadow = iced::Shadow {
                color: alpha(Color::BLACK, 0.14),
                offset: iced::Vector::new(0., 3.),
                blur_radius: 12.,
            }
        }
        if self.skin == 2 {
            st.shadow = iced::Shadow {
                color: alpha(Color::BLACK, 0.09),
                offset: iced::Vector::new(0., 2.),
                blur_radius: 6.,
            }
        }
        st
    }
    pub fn button(self, mode: Mode) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let hi = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let mut fill = match mode {
                Mode::Solid => self.accent,
                Mode::Tab => alpha(self.text, 0.105),
                Mode::Plain => Color::TRANSPARENT,
                Mode::Soft => alpha(self.text, 0.055),
                Mode::Hero => WHITE,
                Mode::Shade => alpha(WHITE, 0.125),
                Mode::Cover => Color::TRANSPARENT,
            };
            let text = match mode {
                Mode::Solid => contrast(self.accent),
                Mode::Plain if !hi => self.sub,
                Mode::Hero => c(0x0b0b0d),
                Mode::Shade => WHITE,
                _ => self.text,
            };
            if hi && mode != Mode::Cover {
                if matches!(mode, Mode::Solid | Mode::Hero) {
                    fill = alpha(fill, 0.86)
                } else {
                    fill = alpha(
                        if mode == Mode::Shade {
                            WHITE
                        } else {
                            self.text
                        },
                        0.14,
                    )
                }
            }
            let radius = if self.skin == 1 {
                24.
            } else if self.skin == 2 {
                7.
            } else if mode == Mode::Tab {
                11.
            } else {
                40.
            };
            let border = if mode == Mode::Soft || mode == Mode::Shade {
                alpha(
                    if mode == Mode::Shade {
                        WHITE
                    } else {
                        self.text
                    },
                    if hi { 0.21 } else { 0.1 },
                )
            } else {
                Color::TRANSPARENT
            };
            let glass = self.skin == 1 && fill.a > 0. && !matches!(mode, Mode::Hero | Mode::Solid);
            let border = if glass {
                alpha(WHITE, if hi { 0.58 } else { 0.30 })
            } else {
                border
            };
            let bg = if glass {
                let l = if hi { 0.07 } else { 0. };
                self.glaze(l + if mode == Mode::Tab { 0.10 } else { 0. })
            } else {
                fill.into()
            };
            button::Style {
                background: Some(bg),
                text_color: text,
                border: Border::default().color(border).width(1).rounded(radius),
                shadow: if glass {
                    iced::Shadow {
                        color: alpha(Color::BLACK, 0.18),
                        offset: iced::Vector::new(0., 3.),
                        blur_radius: 9.,
                    }
                } else {
                    Default::default()
                },
                ..Default::default()
            }
        }
    }
    fn glaze(self, shine: f32) -> Background {
        let lift = self.glass * 0.055 + shine;
        Gradient::Linear(
            gradient::Linear::new(Radians(std::f32::consts::PI))
                .add_stop(0., alpha(WHITE, 0.29 + lift))
                .add_stop(0.055, alpha(WHITE, 0.115 + lift))
                .add_stop(0.45, alpha(self.accent, 0.042 + lift))
                .add_stop(0.88, alpha(WHITE, 0.060 + lift))
                .add_stop(1., alpha(WHITE, 0.20 + lift)),
        )
        .into()
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Plain,
    Soft,
    Solid,
    Shade,
    Hero,
    Tab,
    Cover,
}
pub fn surface(bg: Color, r: f32, line: Color) -> container::Style {
    container::Style {
        background: Some(bg.into()),
        border: Border::default().width(1).rounded(r).color(line),
        ..Default::default()
    }
}
pub fn icon<'a>(name: &str, size: f32, color: Color) -> svg::Svg<'a> {
    let d = match name {
        "logo" => {
            "M1 21 10.3 3.6Q12 0.6 13.7 3.6L23 21H17.7L12 9.5 6.3 21ZM9.1 21 12 15.2 14.9 21Z"
        }
        "recover" => "M3 11a9 9 0 1 1 2.4 7.2M3 5v6h6M12 7v5l3 2",
        "clean" => "m14 10 6-7a1.4 1.4 0 0 1 2 2l-7 6M3 17l7-9 7 6-5 7H4l2-4-3 2Z",
        "home" => {
            "M3 9.4 10.7 3a2 2 0 0 1 2.6 0L21 9.4V19a2 2 0 0 1-2 2h-4v-7H9v7H5a2 2 0 0 1-2-2Z"
        }
        "library" => "M3 4v16M7 4v16M11 6v14M15.5 4l5 15",
        "folder" => {
            "M2 7V5a1 1 0 0 1 1-1h6l2 2h9a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2ZM2 9h20"
        }
        "open" => "M3 18V6a2 2 0 0 1 2-2h4l2 2h8a1 1 0 0 1 1 1M3 19l3-9h16l-3 9Z",
        "brush" => "M9 14 18.5 3.5q2.7-2 2.3 1L12 16M11 16Q11 22 2 21c3-2 1-6 5-7q3-1 4 2Z",
        "player" => "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM10 8l6 4-6 4Z",
        "photo" => {
            "M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2ZM3 17l6-6 5 5 3-3 4 4M16 8a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0Z"
        }
        "convert" => "M3 8h17l-4-4M21 16H4l4 4",
        "download" => "M12 3v12m-5-5 5 5 5-5M4 16v3q0 2 2 2h12q2 0 2-2v-3",
        "list" => "M3 5h13M3 10h10M3 15h6m8 2V9l4-1M17 17a3 2.5 0 1 1-6 0 3 2.5 0 1 1 6 0Z",
        "settings" => {
            "M10 2h4l1 2.6 2 .9 2.7-.8 2 3.6-2 2v3.4l2 2-2 3.6-2.7-.8-2 .9L14 22h-4l-1-2.6-2-.9-2.7.8-2-3.6 2-2v-3.4l-2-2 2-3.6 2.7.8 2-.9ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0Z"
        }
        "search" => "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0ZM15 15l6 6",
        "close" => "M5 5l14 14m0-14L5 19",
        "min" => "M4 12h16",
        "max" => "M5 5h14v14H5Z",
        "back" => "m14 6-6 6 6 6",
        "next" => "m10 6 6 6-6 6",
        "up" => "m5 14 7-7 7 7",
        "tasks" => "M21 12a9 9 0 1 1-9-9m4 1 1 0m3 3 .3.5M8 12l3 3 6-6",
        "queue" => "M3 6h18M3 12h10M3 18h10M17 12l5 3-5 3Z",
        "panel" => "M4 4h16q1 0 1 1v14q0 1-1 1H4q-1 0-1-1V5q0-1 1-1ZM9 4v16",
        "plus" => "M5 12h14M12 5v14",
        "check" => "m4 12 5 5L20 6",
        "eye" => "M2 12Q12-3 22 12 12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z",
        "play" => "M6 4q0-2 2-1l13 8q1.5 1 0 2L8 21q-2 1-2-1Z",
        "pause" => "M5 4h5v16H5ZM14 4h5v16h-5Z",
        "skip" => "M4 5l11 7-11 7ZM17 5h3v14h-3Z",
        "prev" => "M20 5 9 12l11 7ZM4 5h3v14H4Z",
        "heart" | "love" => "M12 21 4 13C-3 5 7-1 12 6c5-7 15-1 8 7Z",
        "speaker" => "M3 9h4l5-4v14l-5-4H3ZM16 8q4 4 0 8M19 5q6 7 0 14",
        "mute" => "M3 9h4l5-4v14l-5-4H3ZM16 9l6 6m0-6-6 6",
        "full" => "M4 9V4h5m6 0h5v5m0 6v5h-5m-6 0H4v-5",
        "shuffle" => {
            "M3 6h2c7 0 6 12 13 12h3l-3-3m3 3-3 3M3 18h2q3 0 5-4m4-5q2-3 4-3h3l-3-3m3 3-3 3"
        }
        "repeat" => "M4 11V8q0-2 2-2h14l-3-3m3 3-3 3m3 4v3q0 2-2 2H4l3 3m-3-3 3-3",
        "clock" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 7v5l4 2",
        "cpu" => "M5 5h14v14H5ZM9 9h6v6H9ZM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3",
        "wave" => "M3 10v4m4-8v12m5-15v18m5-14v10m4-7v4",
        "music" => {
            "M9 17V6l11-3v12M9 17a3.5 3 0 1 1-7 0 3.5 3 0 1 1 7 0ZM20 15a3.5 3 0 1 1-7 0 3.5 3 0 1 1 7 0Z"
        }
        "film" => "M3 4h18v16H3ZM7 4v16m10-16v16M3 9h4m-4 6h4m10-6h4m-4 6h4",
        "table" => "M3 4h18v16H3ZM3 9h18M3 14h18M9 9v11",
        "zip" => "M5 3h14v18H5ZM11 3v2h2v2h-2v2h2v3h-2v4h3v-4h-2",
        "grid" => "M4 4h6v6H4ZM14 4h6v6h-6ZM4 14h6v6H4ZM14 14h6v6h-6Z",
        "edit" => "m4 15 13-13 5 5-13 13-6 1Zm10-10 5 5M14 21h7",
        "undo" => "M3 10l5-5m-5 5 5 5M4 10h11q6 0 6 6v3",
        "save" => "M4 3h12l5 5v13H3V3ZM8 3v6h8V3M8 21v-7h8v7",
        "trash" => "M3 6h18M9 3h6M6 6l1 15h10l1-15M10 10v7m4-7v7",
        "more" => "M4 12h.2M12 12h.2M20 12h.2",
        _ => "M5 3h9l5 5v13H5ZM14 3v6h5M9 13h6m-6 4h4",
    };
    let fill = matches!(name, "logo" | "love" | "play" | "pause" | "skip" | "prev");
    let (fill, stroke, width) = if fill {
        ("white", "none", 0.)
    } else {
        ("none", "white", if name == "more" { 3.5 } else { 1.72 })
    };
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    svg(svg::Handle::from_memory(source.into_bytes()))
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
}

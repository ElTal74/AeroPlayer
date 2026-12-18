use super::*;
use crate::{style::*, ui::*};
use anyhow::{Context, Result, ensure};
use iced::{
    Center, Fill,
    widget::{center, column, container, row, text},
};
use std::io::Write;
pub fn folder() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(path) = shell::registered_folder() {
        return Some(path);
    }
    directories::BaseDirs::new().map(|d| d.data_local_dir().join("Programs").join("AERO Player 2"))
}
pub fn installer_name(path: &Path) -> bool {
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let base = stem
        .rsplit_once(" (")
        .filter(|(_, end)| {
            end.strip_suffix(')')
                .is_some_and(|s| s.parse::<u32>().is_ok())
        })
        .map_or(stem.as_str(), |(s, _)| s);
    base == "setup" || (base.starts_with("aeroplayer-") && base.ends_with("-setup"))
}
pub fn requested() -> bool {
    std::env::current_exe()
        .ok()
        .is_some_and(|p| installer_name(&p))
}
pub fn install(src: &Path, dir: &Path, skin: usize, variant: usize) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let app = dir.join("AERO Player.exe");
    ensure!(
        !app.try_exists()?,
        "Ya existe AERO Player.exe en esa carpeta. Elige otra ubicación."
    );
    let theme_path = dir.join("aero-theme.json");
    let license_path = dir.join("AERO-LICENSE.txt");
    ensure!(
        !theme_path.try_exists()? && !license_path.try_exists()?,
        "La carpeta ya contiene datos de AERO Player. Elige otra ubicación."
    );
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    std::io::copy(&mut std::fs::File::open(src)?, temp.as_file_mut())?;
    temp.as_file_mut().sync_all()?;
    let mut options = tempfile::NamedTempFile::new_in(dir)?;
    write!(&mut options, "[{skin},{variant}]")?;
    options.as_file().sync_all()?;
    let mut license = tempfile::NamedTempFile::new_in(dir)?;
    license
        .as_file_mut()
        .write_all(include_bytes!("../LICENSE"))?;
    license
        .persist_noclobber(&license_path)
        .context("No se pudo guardar la licencia")?;
    if let Err(e) = options.persist_noclobber(&theme_path) {
        let _ = std::fs::remove_file(&license_path);
        return Err(e.into());
    }
    if let Err(e) = temp.persist_noclobber(&app) {
        let _ = std::fs::remove_file(&theme_path);
        let _ = std::fs::remove_file(&license_path);
        return Err(e.into());
    }
    Ok(app)
}
pub fn previous(dir: &Path) -> bool {
    let Ok(data) = std::fs::read(dir.join("aero-theme.json")) else {
        return false;
    };
    serde_json::from_slice::<(usize, usize)>(&data).is_ok()
        && std::fs::read(dir.join("AERO-LICENSE.txt"))
            .is_ok_and(|v| v == include_bytes!("../LICENSE"))
        && dir
            .join("AERO Player.exe")
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
        && !dir.join("portable.flag").exists()
}
pub fn upgrade(src: &Path, dir: &Path) -> Result<PathBuf> {
    ensure!(previous(dir), "La instalación ya no está disponible.");
    let app = dir.join("AERO Player.exe");
    ensure!(src != app, "Abre setup.exe desde otra carpeta.");
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    std::io::copy(&mut std::fs::File::open(src)?, temp.as_file_mut())?;
    temp.as_file_mut().sync_all()?;
    let backup = dir.join(format!(
        "AERO-{}.bak",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    ensure!(
        !backup.try_exists()?,
        "Reintenta la actualización en un momento."
    );
    std::fs::rename(&app, &backup).context("Cierra la versión anterior antes de actualizarla")?;
    if let Err(e) = temp.persist_noclobber(&app) {
        std::fs::rename(backup, &app).context("No se pudo restaurar la copia de seguridad")?;
        return Err(e.into());
    }
    let _ = std::fs::remove_file(backup);
    Ok(app)
}
pub fn defaults(prefs: &mut model::Settings) {
    let load = || -> Option<(usize, usize)> {
        let p = std::env::current_exe()
            .ok()?
            .parent()?
            .join("aero-theme.json");
        serde_json::from_slice(&std::fs::read(p).ok()?).ok()
    };
    if let Some((skin, v)) = load()
        && skin < 3
        && v < VARIANTS[skin].len()
    {
        prefs.skin = skin;
        prefs.variant = v
    }
}
impl App {
    pub fn setup_view(&self) -> El<'_> {
        let i = self.ink();
        let mut b = column![
            row![
                icon("logo", 28., i.text),
                text("AERO Player").font(BOLD).size(20),
                h(),
                i.ib("close", "Cerrar", Msg::Exit, false)
            ]
            .spacing(10)
            .align_y(Center),
            line(i)
        ]
        .spacing(14);
        if let Some(p) = &self.installed {
            b = b
                .push(text("Instalación completada").size(30).font(BOLD))
                .push(text(p.display().to_string()))
                .push(i.small("Disponible en Inicio y en Configuración › Aplicaciones instaladas."))
                .push(
                    row![
                        i.btn("", "Cerrar", Msg::Exit, Mode::Plain),
                        i.btn(
                            "play",
                            "Abrir AERO Player",
                            Msg::LaunchInstalled,
                            Mode::Solid
                        )
                    ]
                    .spacing(10),
                );
        } else if self.installing {
            b=b.push(text("Instalando AERO Player…").font(BOLD).size(28))
                .push(i.small("Guardando la aplicación, registrándola en Windows y comprobando los accesos directos."));
        } else {
            let mut choices = row![].spacing(10);
            for (n, title) in SKINS.iter().enumerate() {
                choices = choices.push(i.btn(
                    "",
                    *title,
                    Msg::Skin(n),
                    if self.prefs.skin == n {
                        Mode::Solid
                    } else {
                        Mode::Soft
                    },
                ))
            }
            let preview = container(
                row![
                    iced::widget::image(self.cover(self.prefs.skin))
                        .width(96)
                        .height(96)
                        .border_radius(i.radius),
                    column![
                        text("Muestra de apariencia").font(SEMI).size(17),
                        i.small(
                            VARIANTS[self.prefs.skin]
                                .get(self.prefs.variant)
                                .map_or("AERO", |v| v.0)
                        )
                    ]
                    .spacing(8),
                    h(),
                    i.btn(
                        "next",
                        "Otro color",
                        Msg::Variant((self.prefs.variant + 1) % VARIANTS[self.prefs.skin].len()),
                        Mode::Solid
                    )
                ]
                .spacing(16)
                .align_y(Center),
            )
            .padding(18)
            .style(move |_| i.panel());
            if self.replace_existing {
                b=b.push(text("Actualizar o reparar").font(BOLD).size(30))
                  .push(i.small("Conservaremos tus preferencias y tu biblioteca. También se repararán el registro de Windows y los accesos directos."));
            } else {
                b = b
                    .push(text("Elige tu estilo").font(BOLD).size(30))
                    .push(choices)
                    .push(preview);
            }
            b = b
                .push(line(i))
                .push(i.small(
                    "Para tu cuenta de Windows · Incluye un acceso en Inicio y un desinstalador.",
                ))
                .push(
                    iced::widget::toggler(self.desktop_link)
                        .label("Crear acceso directo en el escritorio")
                        .on_toggle(|_| Msg::Toggle("desktop")),
                )
                .push(
                    iced::widget::toggler(self.associations)
                        .label("Añadir a Abrir con y al menú contextual")
                        .on_toggle(|_| Msg::Toggle("associations")),
                )
                .push(
                    iced::widget::toggler(self.hotkeys)
                        .label("Iniciar Vista rápida con Windows · Espacio en el Explorador")
                        .on_toggle(|_| Msg::Toggle("keys")),
                )
                .push(
                    row![
                        text(short(&self.location.display().to_string(), 56)).size(14),
                        h(),
                        i.btn("folder", "Cambiar", Msg::Location, Mode::Soft)
                    ]
                    .align_y(Center),
                )
                .push(self.install_error.as_ref().map(|message| {
                    text(format!("Instalación incompleta. {message}"))
                        .size(15)
                        .font(SEMI)
                }))
                .push(row![
                    h(),
                    i.btn(
                        "download",
                        if self.install_error.is_some() {
                            "Reintentar"
                        } else if self.replace_existing {
                            "Actualizar o reparar"
                        } else {
                            "Instalar AERO Player"
                        },
                        Msg::Install,
                        Mode::Solid
                    )
                ]);
        }
        iced::widget::scrollable(
            center(container(b).max_width(720).padding(34).width(Fill))
                .height(self.size.height.max(680.)),
        )
        .height(Fill)
        .into()
    }
}

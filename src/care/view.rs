use super::*;
use crate::{style::*, ui::*, views::input_look};
use Mode::*;
use iced::{
    Center, Fill,
    widget::{self as w, button, column, container, row, scrollable, text, text_input},
};

fn group<'a>(i: Ink, body: impl Into<El<'a>>) -> El<'a> {
    container(body)
        .width(Fill)
        .padding(20)
        .style(move |_| i.panel())
        .into()
}
fn tag<'a>(i: Ink, s: impl Into<String>, a: Action, active: bool) -> El<'a> {
    button(
        text(s.into())
            .font(SEMI)
            .size(13)
            .color(if active { i.text } else { i.sub }),
    )
    .padding([8, 13])
    .on_press(a.into())
    .style(i.button(if active { Tab } else { Plain }))
    .into()
}
fn tr(en: bool) -> impl Fn(&'static str, &'static str) -> &'static str {
    move |es, eng| if en { eng } else { es }
}
fn heading<'a>(s: impl Into<String>) -> w::Text<'a> {
    text(s.into()).font(SEMI).size(18)
}
fn title(s: Source, en: bool) -> &'static str {
    let t = tr(en);
    match s {
        Source::Bin => t("Papelera", "Recycle Bin"),
        Source::Disk => t("Análisis NTFS", "NTFS scan"),
        Source::Caches => t("Archivos temporales y caché", "Temporary files and cache"),
    }
}
impl App {
    pub(crate) fn care_view(&self) -> El<'_> {
        let i = self.ink();
        let state = &self.care;
        let t = tr(i.english);
        let source = state.source(self.page);
        let report = &state.reports[source as usize];
        let narrow = self.wide() < 890.;
        let mut body = column![text(i.tr(self.page.label())).font(BOLD).size(
            if narrow && report.batch.is_some() {
                24
            } else {
                30
            }
        )]
        .spacing(if report.batch.is_some() { 10 } else { 18 })
        .width(Fill);
        if let Some((s, cmd)) = &state.confirm
            && *s == source
        {
            let purge = matches!(cmd, Command::Purge | Command::Clean);
            let mut list=column![heading(if purge{t("¿Eliminar definitivamente?","Permanently delete?")}else{t("¿Recuperar la selección?","Recover selection?")}),
                text(format!("{}   ·   {}",report.chosen.len(),bytes(report.selection_bytes))).font(SEMI).size(15),
                i.small(if purge{t("Esta acción no se puede deshacer. Los archivos seleccionados no pasarán a la Papelera.","This cannot be undone. Selected files will bypass the Recycle Bin.")}
                    else{t("Se omitirán los archivos que ya existan. Comprueba los resultados antes de abrirlos.","Existing files are skipped. Check recovered files before opening them.")})].spacing(12);
            if let Command::Restore(dir) = cmd {
                list = list.push(
                    text(dir.as_ref().map_or_else(
                        || t("Ubicación original", "Original location").to_owned(),
                        |p| p.display().to_string(),
                    ))
                    .size(14),
                );
            }
            list = list.push(line(i));
            for e in report.selected().take(7) {
                list = list.push(i.small(e.path.display().to_string()))
            }
            if report.chosen.len() > 7 {
                list = list.push(i.small(format!("+ {}", report.chosen.len() - 7)))
            }
            list = list.push(
                row![
                    h(),
                    i.btn("", "Cancelar", Action::Cancel.into(), Soft),
                    i.btn(
                        if purge { "trash" } else { "recover" },
                        if purge {
                            t("Eliminar definitivamente", "Delete permanently")
                        } else {
                            t("Recuperar", "Recover")
                        },
                        Action::Confirm.into(),
                        Solid
                    )
                ]
                .spacing(8),
            );
            return scrollable(body.push(group(i, list)).padding([16, 32]))
                .height(Fill)
                .into();
        }
        if let Some(active) = &state.active
            && !matches!(active.command, Command::Memory(_))
        {
            let count = active.job.progress.load(Ordering::Relaxed);
            let status = match active.command {
                Command::Scan => t("Analizando", "Scanning"),
                Command::Memory(_) => t("Midiendo memoria", "Measuring memory"),
                Command::Restore(_) => t("Recuperando", "Recovering"),
                _ => t("Eliminando", "Deleting"),
            };
            let mut r = row![
                column![
                    heading(title(active.source, i.english)),
                    i.small(format!("{status}   ·   {count}"))
                ]
                .spacing(6),
                h()
            ]
            .align_y(Center);
            if !matches!(active.command, Command::Memory(_)) {
                r = r.push(if active.job.stopped() {
                    i.small(t("Cancelando…", "Cancelling…")).into()
                } else {
                    i.btn("close", "Cancelar", Action::Cancel.into(), Soft)
                })
            }
            return container(body.push(group(i, r))).padding([16, 32]).into();
        }
        if self.page == Recover {
            if !cfg!(windows) {
                return container(body.push(i.small(t(
                    "La recuperación está disponible en Windows.",
                    "Recovery is available on Windows.",
                ))))
                .padding([16, 32])
                .into();
            }
            body = body.push(
                row![
                    tag(
                        i,
                        title(Source::Bin, i.english),
                        Action::Source(Source::Bin),
                        source == Source::Bin
                    ),
                    tag(
                        i,
                        title(Source::Disk, i.english),
                        Action::Source(Source::Disk),
                        source == Source::Disk
                    )
                ]
                .spacing(5),
            );
        }
        let mut top = column![].spacing(14);
        match source {
            Source::Bin => {
                top=top.push(heading(t("Archivos eliminados","Deleted files")))
                    .push(i.small(t("Restaura archivos y carpetas en su ubicación original o elige otro destino. También puedes eliminarlos definitivamente.","Restore files and folders to their original location or a folder of your choice. You can also permanently delete them.")));
            }
            Source::Disk => {
                top=top.push(heading(t("Buscar fuera de la Papelera","Look beyond the Recycle Bin")))
                    .push(i.small(t("Lee los registros borrados de una unidad NTFS local. Abre AERO como administrador. Solo se leen datos de origen y se guardan las copias en otra unidad.","Read deleted records on a local NTFS volume. Run AERO as administrator. AERO reads the source and saves copies on another drive.")))
                    .push(i.small(t("Un nombre encontrado no garantiza que el contenido siga intacto. Los SSD y las escrituras posteriores pueden impedir la recuperación.","A matching name does not guarantee intact data. SSDs and later writes can prevent recovery.")));
            }
            Source::Caches => {
                top=top.push(heading(title(source,i.english)))
                    .push(i.small(if cfg!(windows){t("Temporales, volcados de errores y cachés de DirectX, Edge y Chrome del perfil predeterminado. No se incluyen cookies, contraseñas ni historial.","Temporary files, crash dumps, DirectX and default Edge and Chrome profile caches. Excludes cookies, passwords and history.")}
                        else{t("Miniaturas antiguas de la caché del usuario.","Old thumbnails in your user cache.")}));
            }
        }
        let mut tools = row![].align_y(Center).spacing(6);
        if source == Source::Disk {
            tools = tools.push(i.small(t("Unidad", "Drive"))).push(
                text_input("C:", &state.drive)
                    .on_input(|s| Action::Drive(s).into())
                    .width(72)
                    .padding(10)
                    .style(input_look),
            );
        }
        if source == Source::Caches {
            tools = tools.push(i.small(t("Más de", "Older than")));
            for d in [7, 30, 90] {
                tools = tools.push(tag(
                    i,
                    format!("{d} {}", t("días", "days")),
                    Action::Days(d),
                    state.days == d,
                ))
            }
        }
        if source != Source::Bin {
            tools = tools.push(h())
        }
        tools = tools.push(i.btn(
            "search",
            if report.batch.is_some() {
                t("Volver a analizar", "Scan again")
            } else {
                match source {
                    Source::Bin => t("Ver papelera", "View Recycle Bin"),
                    Source::Disk => t("Analizar unidad", "Scan drive"),
                    Source::Caches => t("Analizar", "Scan"),
                }
            },
            Action::Run(Command::Scan).into(),
            Solid,
        ));
        top = top.push(tools);
        if !report.notice.is_empty() {
            top = top.push(text(report.notice.clone()).font(SEMI).size(14))
        }
        if report.batch.is_none() {
            body = body.push(group(i, top));
        } else if !report.notice.is_empty() {
            body = body.push(i.small(report.notice.clone()))
        }
        let mut footer = column![].spacing(8);
        if let Some(batch) = &report.batch {
            let total = report.total;
            let count = report.visible.len();
            body = body.push(
                row![
                    heading(format!(
                        "{count} {}   ·   {}",
                        t("resultados", "results"),
                        bytes(total)
                    )),
                    h(),
                    i.ib(
                        "repeat",
                        t("Volver a analizar", "Scan again"),
                        Action::Run(Command::Scan).into(),
                        false
                    ),
                    i.btn(
                        "close",
                        t("Cerrar resultados", "Close results"),
                        Action::Forget.into(),
                        Plain
                    )
                ]
                .align_y(Center),
            );
            if !report.groups.is_empty() {
                let mut groups = row![].spacing(6);
                for (n, (g, size, _)) in report.groups.iter().enumerate() {
                    groups = groups.push(i.btn(
                        "check",
                        format!("{}  ·  {}", g.label(i.english), bytes(*size)),
                        Action::SelectGroup(n).into(),
                        Soft,
                    ))
                }
                body = body
                    .push(i.small(t(
                        "Seleccionar o quitar una categoría completa",
                        "Select or clear a whole category",
                    )))
                    .push(groups.wrap());
            }
            if batch.partial || batch.skipped > 0 {
                body = body.push(i.small(format!(
                    "{}   ·   {} {}",
                    t("Análisis parcial", "Partial scan"),
                    batch.skipped,
                    t("omitidos", "skipped")
                )));
            }
            if !batch.rows.is_empty() {
                let order = [
                    t("Más recientes", "Newest"),
                    t("Más antiguos", "Oldest"),
                    t("Mayor tamaño", "Largest"),
                ][report.sort];
                body = body.push(
                    row![
                        text_input(
                            t("Buscar por nombre o ruta", "Search name or path"),
                            &report.query
                        )
                        .padding(11)
                        .size(14)
                        .style(input_look)
                        .on_input(|s| Action::Query(s).into()),
                        i.btn("clock", order, Action::Sort.into(), Soft),
                        i.btn(
                            "check",
                            t("Seleccionar página", "Select page"),
                            Action::SelectPage.into(),
                            Soft
                        )
                    ]
                    .align_y(Center)
                    .spacing(8),
                );
                let pages = count.div_ceil(PAGE);
                if pages > 1 {
                    body = body.push(
                        row![
                            i.ib(
                                "back",
                                "Anterior",
                                Action::Page(report.page.saturating_sub(1)).into(),
                                false
                            ),
                            text(format!("{} / {}", report.page + 1, pages)).size(14),
                            i.ib(
                                "next",
                                "Siguiente",
                                Action::Page(report.page + 1).into(),
                                false
                            )
                        ]
                        .align_y(Center)
                        .spacing(6),
                    )
                }
                let mut results = column![
                    row![
                        gap(34),
                        i.small(t("Nombre", "Name")).width(Fill),
                        i.small(if source == Source::Bin {
                            t("Eliminado", "Deleted")
                        } else {
                            t("Modificado", "Modified")
                        })
                        .width(145),
                        i.small(t("Tamaño", "Size")).width(88)
                    ]
                    .padding([0, 10]),
                    line(i)
                ]
                .spacing(4);
                for &n in report.current() {
                    let e = &batch.rows[n];
                    let selected = report.chosen.contains(&n);
                    let path = e.path.to_string_lossy();
                    let name = e.path.file_name().unwrap_or_default().to_string_lossy();
                    let desc = match &e.key {
                        Key::Cache(g, ..) => format!(
                            "{}   ·   {}",
                            g.label(i.english),
                            e.path.parent().unwrap_or(Path::new("")).display()
                        ),
                        #[cfg(windows)]
                        Key::Disk(letter, ..) => format!("{letter}:   ·   NTFS"),
                        #[cfg(windows)]
                        Key::Bin(..) => e
                            .path
                            .parent()
                            .unwrap_or(Path::new(""))
                            .display()
                            .to_string(),
                    };
                    let stamp = chrono::DateTime::from_timestamp(e.stamp, 0)
                        .map(|d| {
                            d.with_timezone(&chrono::Local)
                                .format("%d/%m/%Y   %H:%M")
                                .to_string()
                        })
                        .unwrap_or_default();
                    let mark: El<'_> = if selected {
                        icon("check", 16., i.accent).into()
                    } else {
                        gap(16).height(16).into()
                    };
                    let check = container(mark).padding(2).style(move |_| {
                        surface(
                            iced::Color::TRANSPARENT,
                            5.,
                            if selected {
                                i.accent
                            } else {
                                alpha(i.text, 0.28)
                            },
                        )
                    });
                    let main = column![
                        text(short(&name, if narrow { 32 } else { 54 }))
                            .font(SEMI)
                            .size(14),
                        i.small(short(&desc, if narrow { 43 } else { 76 }))
                    ]
                    .spacing(3)
                    .width(Fill);
                    let item = button(
                        row![
                            check,
                            gap(14),
                            main,
                            i.small(stamp).width(145),
                            i.small(bytes(e.size)).width(88)
                        ]
                        .align_y(Center),
                    )
                    .padding(10)
                    .width(Fill)
                    .style(i.button(if selected { Tab } else { Plain }))
                    .on_press(Action::Select(n).into());
                    results = results.push(tip(item, path.to_string()));
                }
                body = body.push(results);
            }
            if !report.chosen.is_empty() {
                let mut actions = row![
                    text(format!(
                        "{}   ·   {}",
                        report.chosen.len(),
                        bytes(report.selection_bytes)
                    ))
                    .size(14)
                    .font(SEMI),
                    i.ib(
                        "close",
                        t("Deseleccionar", "Clear selection"),
                        Action::Clear.into(),
                        false
                    ),
                    h()
                ]
                .align_y(Center)
                .spacing(6);
                if source == Source::Bin {
                    actions = actions
                        .push(i.btn(
                            "trash",
                            t("Eliminar", "Delete"),
                            Action::Run(Command::Purge).into(),
                            Plain,
                        ))
                        .push(i.btn(
                            "folder",
                            t("Otra carpeta", "Other folder"),
                            Action::Browse.into(),
                            Soft,
                        ))
                        .push(i.btn(
                            "recover",
                            t("Restaurar", "Restore"),
                            Action::Run(Command::Restore(None)).into(),
                            Solid,
                        ))
                } else if source == Source::Disk {
                    actions = actions.push(i.btn(
                        "folder",
                        t("Recuperar en otra unidad", "Recover to another drive"),
                        Action::Browse.into(),
                        Solid,
                    ))
                } else {
                    actions = actions.push(i.btn(
                        "clean",
                        t("Limpiar selección", "Clean selection"),
                        Action::Run(Command::Clean).into(),
                        Solid,
                    ))
                }
                footer = footer.push(line(i)).push(actions);
            }
        }
        if source == Source::Caches {
            let mut ram = column![
                row![
                    heading(t("Memoria RAM", "Memory")),
                    h(),
                    i.ib(
                        "repeat",
                        t("Actualizar", "Refresh"),
                        Action::Run(Command::Memory(false)).into(),
                        false
                    )
                ]
                .align_y(Center)
            ]
            .spacing(10);
            if let Some(m) = state.ram {
                ram = ram
                    .push(
                        row![
                            text(format!(
                                "{}  {}",
                                bytes(m.available),
                                t("disponibles", "available")
                            ))
                            .size(17)
                            .font(SEMI),
                            h(),
                            i.small(format!("{}  {}", bytes(m.total), t("en total", "total")))
                        ]
                        .align_y(Center),
                    )
                    .push(
                        w::progress_bar(0.0..=1., m.available as f32 / m.total.max(1) as f32)
                            .length(Fill)
                            .girth(4),
                    )
                    .push(i.small(if m.trim {
                        format!("AERO Player    {}   →   {}", bytes(m.before), bytes(m.now))
                    } else {
                        format!("AERO Player    {}", bytes(m.now))
                    }));
            }
            ram=ram.push(i.small(t("Libera cachés de AERO sin cerrar programas. El uso de memoria puede volver a subir al reproducir contenido.","Release AERO caches without closing other apps. Memory use may rise again during playback.")))
                .push(i.btn("clean",t("Liberar RAM de AERO","Release AERO memory"),Action::Run(Command::Memory(true)).into(),Soft));
            body = body.push(group(i, ram));
        }
        column![
            scrollable(body.padding([14, 32])).height(Fill),
            footer.padding([6, 32])
        ]
        .height(Fill)
        .into()
    }
}

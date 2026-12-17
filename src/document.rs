use crate::{
    jobs,
    model::{Item, Kind, ext},
};
use anyhow::{Context, Result, ensure};
use calamine::Reader;
use quick_xml::{Reader as Xml, events::Event};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Debug)]
pub struct Document {
    pub item: Item,
    pub pixels: Option<Arc<image::RgbaImage>>,
    pub text: String,
    pub page: u32,
    pub pages: u32,
    pub torrent: Option<[u8; 32]>,
}
fn office(p: &Path) -> Result<String> {
    let mut archive = zip::ZipArchive::new(File::open(p)?)?;
    let mut parts: Vec<String> = archive
        .file_names()
        .filter(|n| {
            *n == "word/document.xml"
                || *n == "content.xml"
                || n.starts_with("ppt/slides/slide") && n.ends_with(".xml")
        })
        .map(str::to_string)
        .collect();
    parts.sort_by_key(|s| {
        s.trim_start_matches("ppt/slides/slide")
            .trim_end_matches(".xml")
            .parse::<u32>()
            .unwrap_or_default()
    });
    let mut text = String::new();
    let mut size = 0;
    for name in parts {
        let mut xml = String::new();
        let file = archive.by_name(&name)?;
        size += file.size();
        ensure!(size < 16_000_000, "Documento demasiado grande");
        file.take(16_000_000).read_to_string(&mut xml)?;
        if name.contains("slides/") {
            text.push_str("\n── ");
            text.push_str(&name);
            text.push_str(" ──\n")
        }
        let mut reader = Xml::from_str(&xml);
        loop {
            match reader.read_event()? {
                Event::Text(s) => text.push_str(&s.decode()?),
                Event::GeneralRef(s) => {
                    if let Some(c) = s.resolve_char_ref()? {
                        text.push(c)
                    } else {
                        let n = s.decode()?;
                        if let Some(ch) = quick_xml::escape::resolve_xml_entity(&n) {
                            text.push_str(ch)
                        }
                    }
                }
                Event::End(tag) if tag.local_name().as_ref() == b"p" => text.push('\n'),
                Event::Eof => break,
                _ => {}
            }
        }
    }
    Ok(text)
}
pub fn read(p: &Path) -> Result<Document> {
    read_page(p, 0)
}
pub fn read_page(p: &Path, page: u32) -> Result<Document> {
    let item = Item::read(p, false);
    let mut doc = Document {
        item,
        torrent: None,
        page,
        pages: 1,
        pixels: None,
        text: String::new(),
    };
    match doc.item.kind {
        Kind::Torrent => {
            let (list, hash) = crate::torrent::inspect(p)?;
            doc.text = list;
            doc.torrent = Some(hash)
        }
        #[cfg(windows)]
        Kind::Photo if matches!(ext(p).as_str(), "pdf" | "avif" | "heic" | "heif") => {
            let (image, count) = crate::winmedia::pixels(p, page)?;
            doc.pixels = Some(Arc::new(image));
            doc.pages = count;
        }
        Kind::Photo => {
            let reader = image::ImageReader::open(p)?.with_guessed_format()?;
            let (w, h) = reader.into_dimensions()?;
            ensure!(
                (w as u64) * (h as u64) <= 50_000_000,
                "La imagen supera los 50 megapíxeles"
            );
            doc.pixels = Some(Arc::new(image::open(p)?.into_rgba8()));
        }
        Kind::Archive => {
            doc.text = match jobs::contents(p) {
                Ok(s) => s,
                Err(e) if matches!(ext(p).as_str(), "rar" | "7z") => format!(
                    "No se pudo leer el índice. Si está cifrado, introduce la contraseña antes de extraer.\n{e}"
                ),
                Err(e) => return Err(e),
            }
        }
        Kind::Text if matches!(ext(p).as_str(), "docx" | "odt" | "pptx") => doc.text = office(p)?,
        Kind::Book if ext(p) != "csv" => {
            ensure!(doc.item.size < 32_000_000, "Hoja demasiado grande");
            let mut book = calamine::open_workbook_auto(p)?;
            let sheet = book.worksheet_range_at(0).context("No hay hojas")??;
            let formulas = book.worksheet_formula(&book.sheet_names()[0])?;
            let mut csv = csv::Writer::from_writer(vec![]);
            let start = sheet.start().unwrap_or_default();
            for (r, row) in sheet.rows().enumerate() {
                csv.write_record(row.iter().enumerate().map(|(c, cell)| {
                    if let Some(f) = formulas
                        .get_value((start.0 + r as u32, start.1 + c as u32))
                        .filter(|f| !f.is_empty())
                    {
                        format!("={f}")
                    } else {
                        cell.to_string()
                    }
                }))?;
            }
            doc.text = String::from_utf8(csv.into_inner()?)?;
        }
        Kind::Text | Kind::Book => {
            ensure!(
                doc.item.size < 4_000_000,
                "Texto demasiado largo para el editor"
            );
            doc.text = std::fs::read_to_string(p).context("Se necesita texto UTF-8")?;
        }
        _ => {
            let m = p.metadata()?;
            doc.text = format!(
                "{}\n\nFormato   {}\nTamaño   {}\n\nVista previa no disponible para este formato.",
                p.display(),
                ext(p).to_uppercase(),
                crate::model::bytes(m.len())
            )
        }
    }
    Ok(doc)
}
pub fn write_table(s: &str, file: &mut File) -> Result<()> {
    use rust_xlsxwriter::Workbook;
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (row, r) in csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(s.as_bytes())
        .records()
        .enumerate()
    {
        for (col, cell) in r?.iter().enumerate() {
            let (r, c) = (u32::try_from(row)?, u16::try_from(col)?);
            if cell.starts_with('=') {
                sheet.write_formula(r, c, cell)?;
            } else if let Ok(number) = cell.parse::<f64>() {
                sheet.write_number(r, c, number)?;
            } else {
                sheet.write_string(r, c, cell)?;
            }
        }
    }
    file.write_all(&book.save_to_buffer()?)?;
    Ok(())
}
pub fn save(path: &Path, text: &str, pixels: Option<&image::RgbaImage>) -> Result<PathBuf> {
    let parent = path.parent().context("Elige un destino")?;
    let filename = path
        .file_name()
        .context("Falta el nombre")?
        .to_string_lossy();
    jobs::save_new(parent, &filename, |f| {
        match ext(path).as_str() {
            "png" => pixels
                .context("Sin imagen")?
                .write_to(f, image::ImageFormat::Png)?,
            "xlsx" => write_table(text, f)?,
            "txt" | "md" | "m3u8" | "csv" | "json" => f.write_all(text.as_bytes())?,
            _ => anyhow::bail!("Elige una extensión compatible"),
        }
        Ok(())
    })
}
pub fn playlist(s: &str, parent: &Path) -> Vec<PathBuf> {
    s.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#') && !s.contains("://"))
        .map(|s| parent.join(s))
        .filter(|p| Kind::from(p).media() && p.is_file())
        .collect()
}

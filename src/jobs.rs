#[path = "archive.rs"]
mod archive;
use crate::{
    audio::process,
    model::{Kind, ext, title},
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use tokio::io::AsyncBufReadExt;
#[derive(Clone, Debug)]
pub enum Job {
    Convert(PathBuf, String, Option<(f32, f32)>),
    Zip(Vec<PathBuf>, String),
    Tar(Vec<PathBuf>),
    Extract(PathBuf, String),
    Selected(PathBuf, String, String),
    Seven(Vec<PathBuf>, String),
    TarXz(Vec<PathBuf>),
    Torrent(PathBuf, String, [u8; 32]),
    Download(String, String, u16),
}
impl Job {
    pub fn label(&self) -> String {
        match self {
            Self::Torrent(p, _, _) => format!("BitTorrent · {}", title(p)),
            Self::Convert(p, f, _) => format!("{}  →  {}", title(p), f),
            Self::Zip(p, _) => format!("Comprimir {} archivos en ZIP", p.len()),
            Self::Tar(p) => format!("Comprimir {} archivos en TAR.GZ", p.len()),
            Self::Seven(p, _) => format!("Comprimir {} archivos en 7Z", p.len()),
            Self::TarXz(p) => format!("Comprimir {} archivos en TAR.XZ", p.len()),
            Self::Extract(p, _) | Self::Selected(p, _, _) => format!("Extraer {}", title(p)),
            Self::Download(_, f, _) => format!("Descargar {f}"),
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub cancel: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    pub percent: Arc<AtomicU64>,
    pub processed: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
}
impl Progress {
    pub(crate) fn check(&self) -> Result<()> {
        ensure!(!self.cancel.load(Ordering::Relaxed), "Operación cancelada");
        Ok(())
    }
    pub(crate) fn set(&self, n: u64, total: u64) {
        if let Some(value) = n.saturating_mul(100).checked_div(total) {
            self.percent.store(value.min(100), Ordering::Relaxed)
        }
    }
}
const MAX: u64 = 8 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 25000;
pub fn safe_member(s: &str) -> Result<PathBuf> {
    ensure!(
        s.len() < 2048 && !s.contains(['\\', ':', '\0']) && !s.starts_with('/'),
        "Ruta no válida en el comprimido"
    );
    let mut out = PathBuf::new();
    for part in s.trim_end_matches('/').split('/') {
        let base = part
            .split('.')
            .next()
            .unwrap_or_default()
            .trim()
            .to_uppercase();
        ensure!(
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !part.contains(['<', '>', '|', '"', '?', '*'])
                && !part.chars().any(char::is_control)
                && !matches!(
                    base.as_str(),
                    "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
                )
                && !((base.starts_with("COM") || base.starts_with("LPT"))
                    && base.chars().count() == 4),
            "Nombre de archivo peligroso"
        );
        out.push(part);
    }
    ensure!(
        !out.as_os_str().is_empty() && out.is_relative(),
        "Nombre vacío"
    );
    Ok(out)
}
pub fn save_new(
    out: &Path,
    name: &str,
    write: impl FnOnce(&mut File) -> Result<()>,
) -> Result<PathBuf> {
    let mut temp = tempfile::NamedTempFile::new_in(out)?;
    write(temp.as_file_mut())?;
    temp.as_file_mut().sync_all()?;
    publish(temp, out, name)
}
fn publish(mut tempfile: tempfile::NamedTempFile, out: &Path, name: &str) -> Result<PathBuf> {
    let name = Path::new(name)
        .file_name()
        .context("Nombre no válido")?
        .to_string_lossy();
    let path = Path::new(name.as_ref());
    for index in 0..10000 {
        let p = if index == 0 {
            out.join(path)
        } else {
            let suffix = path
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default();
            out.join(format!("{} ({index}){suffix}", title(path)))
        };
        match tempfile.persist_noclobber(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => tempfile = e.file,
            Err(e) => return Err(e.error.into()),
        }
    }
    bail!("No se ha encontrado un nombre libre")
}
fn copy<R: Read, W: Write>(mut r: R, mut w: W, max: u64, progress: &Progress) -> Result<u64> {
    let mut buf = vec![0; 65536];
    let mut len = 0;
    loop {
        progress.check()?;
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        len += n as u64;
        ensure!(len <= max, "Límite de extracción superado");
        w.write_all(&buf[..n])?;
        progress.processed.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(len)
}
struct CancelReader<'a>(File, &'a Progress);
impl Read for CancelReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.1.check().map_err(io::Error::other)?;
        let n = self.0.read(buf)?;
        self.1.processed.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}
pub fn archive_named(
    job: Job,
    dest: &Path,
    progress: &Progress,
    name: Option<&str>,
) -> Result<PathBuf> {
    progress.check()?;
    if let Some(n) = name {
        ensure!(
            n.len() <= 225 && !n.contains('/') && safe_member(n).is_ok(),
            "Elige un nombre válido sin rutas ni caracteres reservados"
        );
    }
    match job {
        Job::Zip(p, pwd) => pack(&p, "zip", &pwd, dest, progress, name),
        Job::Seven(p, pwd) => pack(&p, "7z", &pwd, dest, progress, name),
        Job::Tar(p) => pack(&p, "tar.gz", "", dest, progress, name),
        Job::TarXz(p) => pack(&p, "tar.xz", "", dest, progress, name),
        Job::Extract(p, pwd) => extract(&p, &pwd, "", dest, progress, name),
        Job::Selected(p, pwd, only) => extract(&p, &pwd, &only, dest, progress, name),
        _ => bail!("Tarea desconocida"),
    }
}
fn pack(
    paths: &[PathBuf],
    format: &str,
    pass: &str,
    out: &Path,
    progress: &Progress,
    custom: Option<&str>,
) -> Result<PathBuf> {
    ensure!(!paths.is_empty(), "Elige los archivos");
    let mut files = vec![];
    let mut total = 0u64;
    for p in paths {
        let parent = p.parent().context("Ruta no válida")?;
        for entry in walkdir::WalkDir::new(p).follow_links(false) {
            progress.check()?;
            let e = entry?;
            if e.file_type().is_file() || e.file_type().is_dir() {
                let name = e
                    .path()
                    .strip_prefix(parent)?
                    .to_string_lossy()
                    .replace('\\', "/");
                safe_member(&name)?;
                ensure!(files.len() < MAX_ENTRIES, "Demasiados archivos");
                let is_dir = e.file_type().is_dir();
                if !is_dir {
                    total = total.saturating_add(e.metadata()?.len())
                }
                files.push((e.into_path(), name, is_dir));
            }
        }
    }
    ensure!(
        !files.is_empty() && files.len() <= MAX_ENTRIES,
        "Cantidad de archivos no admitida"
    );
    let mut names = std::collections::HashSet::new();
    progress.total.store(total, Ordering::Relaxed);
    for (_, n, _) in &files {
        ensure!(
            names.insert(n.to_lowercase()),
            "Hay archivos con el mismo nombre"
        )
    }
    let stem = custom
        .map(str::to_owned)
        .unwrap_or_else(|| title(&paths[0]));
    let name = format!("{stem}.{format}");
    save_new(out, &name, |f| {
        if format == "zip" {
            let mut zip = zip::ZipWriter::new(f);
            for (idx, (p, name, is_dir)) in files.iter().enumerate() {
                progress.check()?;
                if *is_dir {
                    zip.add_directory(name, zip::write::SimpleFileOptions::default())?;
                    continue;
                }
                let mut opt = zip::write::SimpleFileOptions::default().large_file(true);
                if !pass.is_empty() {
                    opt = opt.with_aes_encryption(zip::AesMode::Aes256, pass)
                }
                zip.start_file(name, opt)?;
                copy(File::open(p)?, &mut zip, u64::MAX, progress)?;
                progress.set((idx + 1) as u64, files.len() as u64);
            }
            zip.finish()?;
        } else {
            if format == "7z" {
                use sevenz_rust2::{
                    ArchiveEntry, ArchiveWriter,
                    encoder_options::{AesEncoderOptions, Lzma2Options},
                };
                let mut writer = ArchiveWriter::new(f)?;
                writer.set_encrypt_header(false);
                for (idx, (p, name, is_dir)) in files.iter().enumerate() {
                    if !pass.is_empty() {
                        writer.set_content_methods(vec![
                            AesEncoderOptions::new(pass.into()).into(),
                            Lzma2Options::default().into(),
                        ]);
                    }
                    progress.check()?;
                    if *is_dir {
                        writer
                            .push_archive_entry::<File>(ArchiveEntry::new_directory(name), None)?;
                        continue;
                    }
                    writer.push_archive_entry(
                        ArchiveEntry::new_file(name),
                        Some(CancelReader(File::open(p)?, progress)),
                    )?;
                    progress.set((idx + 1) as u64, files.len() as u64);
                }
                writer.finish()?;
            } else {
                let append = |w: &mut dyn Write| -> Result<()> {
                    let mut tar = tar::Builder::new(w);
                    for (idx, (p, name, is_dir)) in files.iter().enumerate() {
                        progress.check()?;
                        if *is_dir {
                            tar.append_dir(name, p)?;
                            continue;
                        }
                        let file = File::open(p)?;
                        let mut h = tar::Header::new_gnu();
                        h.set_metadata(&file.metadata()?);
                        h.set_entry_type(tar::EntryType::Regular);
                        tar.append_data(&mut h, name, CancelReader(file, progress))?;
                        progress.set((idx + 1) as u64, files.len() as u64);
                    }
                    tar.finish()?;
                    Ok(())
                };
                if format == "tar.xz" {
                    let mut encoder =
                        lzma_rust2::XzWriter::new(f, lzma_rust2::XzOptions::with_preset(3))?;
                    append(&mut encoder)?;
                    encoder.finish()?;
                } else {
                    let mut encoder =
                        flate2::write::GzEncoder::new(f, flate2::Compression::default());
                    append(&mut encoder)?;
                    encoder.finish()?;
                }
            }
        }
        progress.check()
    })
}
fn tar_input(p: &Path) -> Result<Box<dyn Read>> {
    let file = File::open(p)?;
    if matches!(ext(p).as_str(), "xz" | "txz") {
        Ok(Box::new(lzma_rust2::XzReader::new(file, true)))
    } else if ext(p) == "tar" {
        Ok(Box::new(file))
    } else {
        Ok(Box::new(flate2::read::GzDecoder::new(file)))
    }
}
pub fn contents(p: &Path) -> Result<String> {
    let mut lines = vec![];
    if ext(p) == "zip" {
        let zip = zip::ZipArchive::new(File::open(p)?)?;
        ensure!(zip.len() <= MAX_ENTRIES, "Demasiadas entradas");
        for name in zip.file_names() {
            lines.push(name.to_string())
        }
    } else {
        if !archive::tar_like(p) {
            archive::walk(p, "", true, &Progress::default(), |name, _, _, _| {
                lines.push(name.to_owned());
                Ok(())
            })?;
            return Ok(lines.join("\n"));
        }
        for entry in tar::Archive::new(tar_input(p)?.take(MAX))
            .entries()?
            .take(MAX_ENTRIES)
        {
            lines.push(entry?.path()?.display().to_string())
        }
    }
    Ok(lines.join("\n"))
}
fn extract(
    p: &Path,
    pass: &str,
    only: &str,
    out: &Path,
    progress: &Progress,
    custom: Option<&str>,
) -> Result<PathBuf> {
    let output = out.join(
        custom
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{} - extraído", title(p))),
    );
    ensure!(
        !output.try_exists()?,
        "Ya existe la carpeta de extracción. Elige otro nombre."
    );
    let temp = tempfile::tempdir_in(out)?;
    let mut left = MAX;
    let mut matched = false;
    let mut unpack = |name: &str, dir: bool, size: u64, input: &mut dyn Read| -> Result<()> {
        progress.check()?;
        let dest = temp.path().join(safe_member(name)?);
        if !only.is_empty()
            && name != only
            && !name.strip_prefix(only).is_some_and(|s| s.starts_with('/'))
        {
            // Drain solid blocks without writing to disk.
            if ext(p) == "7z" {
                copy(input, io::sink(), size, progress)?;
            }
            return Ok(());
        }
        matched = true;
        if dir {
            fs::create_dir_all(dest)?
        } else {
            let stream =
                size == u64::MAX && matches!(ext(p).as_str(), "gz" | "xz") && !archive::tar_like(p);
            let size = if stream { left } else { size };
            ensure!(size <= left, "La extracción supera los 8 GB");
            fs::create_dir_all(dest.parent().context("Directorio no válido")?)?;
            if !stream
                && progress.total.load(Ordering::Relaxed) == 0
                && !only.is_empty()
                && name == only
            {
                progress.total.store(size, Ordering::Relaxed);
            }
            let n = copy(input, File::create_new(dest)?, size, progress)?;
            ensure!(stream || n == size, "Archivo incompleto");
            left -= n;
        }
        Ok(())
    };
    if ext(p) == "zip" {
        let mut z = zip::ZipArchive::new(File::open(p)?)?;
        ensure!(z.len() <= MAX_ENTRIES, "Demasiadas entradas");
        if only.is_empty() {
            let mut total = 0u64;
            for i in 0..z.len() {
                progress.check()?;
                total = total.saturating_add(z.by_index_raw(i)?.size());
            }
            ensure!(total <= MAX, "La extracción supera los 8 GB");
            progress.total.store(total, Ordering::Relaxed);
        }
        for i in 0..z.len() {
            progress.set(i as u64, z.len() as u64);
            let mut file = z
                .by_index_decrypt(i, pass.as_bytes())
                .context("Archivo no válido o contraseña incorrecta")?;
            ensure!(
                !file.is_symlink()
                    && file.size()
                        <= file
                            .compressed_size()
                            .saturating_mul(2000)
                            .saturating_add(1024 * 1024),
                "Entrada peligrosa o compresión excesiva"
            );
            let name = file.name().to_owned();
            unpack(&name, file.is_dir(), file.size(), &mut file)?;
        }
    } else if !archive::tar_like(p) {
        archive::walk(p, pass, false, progress, &mut unpack)?;
    } else {
        for (i, e) in tar::Archive::new(tar_input(p)?.take(MAX))
            .entries()?
            .enumerate()
        {
            ensure!(i < MAX_ENTRIES, "Demasiadas entradas");
            let mut e = e?;
            let t = e.header().entry_type();
            ensure!(t.is_file() || t.is_dir(), "No se admiten enlaces en TAR");
            let s = e.path()?.to_string_lossy().to_string();
            unpack(&s, t.is_dir(), e.size(), &mut e)?;
        }
    }
    progress.check()?;
    ensure!(
        matched || only.is_empty(),
        "No se encontró esa ruta en el archivo"
    );

    ensure!(!output.try_exists()?, "Ya existe la carpeta de extracción");
    fs::rename(temp.path(), &output)?;
    Ok(output)
}

pub const FORMATS: [&str; 15] = [
    "MP4", "MKV", "WEBM", "MOV", "MP3", "WAV", "FLAC", "M4A", "OGG", "OPUS", "PNG", "JPG", "WEBP",
    "GIF", "BMP",
];
pub fn youtube_list(s: &str) -> Option<String> {
    let u = url::Url::parse(s.trim()).ok()?;
    if !matches!(
        u.host_str()?,
        "www.youtube.com" | "youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be"
    ) || check_link(s).is_err()
    {
        return None;
    }
    let (_, id) = u.query_pairs().find(|(k, _)| k == "list")?;
    if id.is_empty()
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    {
        return None;
    }
    Some(format!("https://www.youtube.com/playlist?list={id}"))
}
pub type Videos = Vec<(String, String, bool)>;
fn list_entries(data: &[u8]) -> Result<Videos> {
    let mut entries = Videos::new();
    for line in data.split(|b| *b == 10).filter(|l| !l.is_empty()) {
        let v: serde_json::Value = serde_json::from_slice(line)?;
        let Some(id) = v["id"].as_str() else { continue };
        if id.len() != 11
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            continue;
        }
        let title = v["title"].as_str().unwrap_or(id);
        entries.push((
            title.to_owned(),
            format!("https://www.youtube.com/watch?v={id}"),
            false,
        ));
    }
    ensure!(
        !entries.is_empty(),
        "No se encontraron vídeos. Comprueba que la lista sea pública."
    );
    Ok(entries)
}
pub async fn playlist(s: String) -> Result<Videos> {
    let url = youtube_list(&s).context("Pega un solo enlace de lista de YouTube")?;
    ensure!(
        crate::tools::locate("yt-dlp").is_some(),
        "Pulsa Preparar descargas primero"
    );
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(180),
        process("yt-dlp")
            .args([
                "--ignore-config",
                "--no-plugin-dirs",
                "--flat-playlist",
                "--yes-playlist",
                "--dump-json",
                "--encoding",
                "utf-8",
                "--socket-timeout",
                "15",
                "--",
                &url,
            ])
            .output(),
    )
    .await
    .context("La lista tardó demasiado")??;
    ensure!(
        result.status.success(),
        "No se pudo leer la lista pública. Comprueba el enlace y actualiza yt-dlp."
    );
    list_entries(&result.stdout)
}
#[test]
fn playlist_selection() {
    assert_eq!(
        youtube_list("https://youtu.be/abcd?list=PL_x-1").unwrap(),
        "https://www.youtube.com/playlist?list=PL_x-1"
    );
    assert!(youtube_list("https://example.com/?list=PL123").is_none());
    let rows = list_entries(
        br#"{"id":"abcdef12345","title":"Uno"}
{"id":"ignored"}
{"id":"abcdef12346","title":"Dos"}"#,
    )
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert!(!rows[0].2);
    assert!(rows[1].1.ends_with("abcdef12346"));
}
pub fn check_link(link: &str) -> Result<()> {
    let u = url::Url::parse(link.trim()).context("Revisa el enlace")?;
    ensure!(
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none(),
        "Utiliza una URL web sin credenciales"
    );
    Ok(())
}
fn download_error(error: &str, tool: &Path) -> anyhow::Error {
    let s = error.to_lowercase();
    let message = if s.contains("cancelada") {
        "Operación cancelada"
    } else if s.contains("private video")
        || s.contains("sign in")
        || s.contains("log in")
        || s.contains("members-only")
        || s.contains("age-restricted")
    {
        "El sitio requiere acceso con cuenta, verificación o permisos. Prueba con un enlace público."
    } else if s.contains("403")
        || s.contains("challenge")
        || s.contains("javascript")
        || s.contains("signature extraction")
    {
        "El sitio rechazó la descarga. Pulsa «Preparar descargas» para actualizar yt-dlp y comprobar Deno. Si persiste, el sitio puede restringir el acceso."
    } else if s.contains("unavailable format")
        || s.contains("requested format")
        || s.contains("no video formats")
    {
        "No se encontró esa pista. Prueba otro formato o actualiza el motor en Descargas."
    } else if s.contains("unsupported url") {
        "El motor no reconoce esta página. Pega el enlace directo a un vídeo o una canción compatible."
    } else if s.contains("not available in your country") || s.contains("geo restricted") {
        "Este contenido tiene restricciones regionales."
    } else if s.contains("timed out") || s.contains("resolve") || s.contains("connection") {
        "No se pudo conectar. Comprueba tu conexión y reintenta la tarea."
    } else if s.contains("429") {
        "El sitio está limitando las solicitudes. Espera antes de volver a intentarlo."
    } else if s.contains("unavailable") || s.contains("removed") {
        "El sitio indica que este contenido no está disponible."
    } else if s.contains("ffmpeg") || s.contains("postprocessing") {
        "Error al preparar el formato. Comprueba FFmpeg y ffprobe o prueba con MKV."
    } else if s.contains("disk") || s.contains("space left") {
        "No hay espacio suficiente en la carpeta de destino."
    } else if !tool.is_file() {
        "Falta el motor. Pulsa «Preparar descargas»."
    } else {
        "La descarga falló. Actualiza el motor y comprueba el enlace y la carpeta de destino."
    };
    // Do not write signed URLs, tokens or local paths from external tools to history.
    anyhow::anyhow!("{message}")
}
async fn command(
    cmd: &mut tokio::process::Command,
    progress: &Progress,
    duration: f32,
) -> Result<()> {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Comprueba que el programa externo está instalado y en el PATH")?;
    let mut log =
        tokio::io::BufReader::new(child.stderr.take().context("Error de salida")?).lines();
    let mut out =
        tokio::io::BufReader::new(child.stdout.take().context("Error de salida")?).lines();
    let mut error = String::new();
    let mut stdout = true;
    let mut stderr = true;
    loop {
        tokio::select! {
           line=out.next_line(),if stdout=>if let Some(line)=line?{
              if let Some(s)=line.strip_prefix("out_time_us=")&&let Ok(n)=s.parse::<u64>(){progress.set(n,(duration*1e6)as u64)}
              if let Some((s,_))=line.split_once('%')&&let Some(s)=s.split_whitespace().next_back()&&let Ok(n)=s.parse::<f32>(){progress.set(n as u64,100)}
           }else{stdout=false},
           line=log.next_line(),if stderr=>if let Some(s)=line?{if !s.trim().is_empty(){error=s}}else{stderr=false},
           _=tokio::time::sleep(std::time::Duration::from_millis(100))=>{},
           result=child.wait(),if !stdout&&!stderr=>{ensure!(result?.success(),"{}",if error.is_empty(){"No se pudo completar la tarea"}else{&error});break}
        }
        if progress.check().is_err() {
            let _ = child.kill().await;
            bail!("Operación cancelada")
        }
    }
    Ok(())
}
fn download_cover(dir: &Path) -> Option<Vec<u8>> {
    let path = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|f| f.path())
        .find(|p| {
            matches!(ext(p).as_str(), "png" | "webp" | "jpeg" | "jpg")
                && p.symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= 16 * 1024 * 1024)
        })?;
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(720, 720).into_rgb8();
    let mut data = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 88)
        .encode_image(&img)
        .ok()?;
    Some(data)
}
fn embed_cover(source: &Path, data: &[u8]) -> Result<PathBuf> {
    use lofty::{
        file::TaggedFileExt,
        picture::{Picture, PictureType},
        tag::{Tag, TagExt},
    };
    let mut audio = lofty::read_from_path(source)?;
    let ty = audio.primary_tag_type();
    if audio.primary_tag().is_none() {
        audio.insert_tag(Tag::new(ty));
    }
    let tag = audio
        .primary_tag_mut()
        .context("Sin etiquetas compatibles")?;
    let mut pic = Picture::from_reader(&mut io::Cursor::new(data))?;
    pic.set_pic_type(PictureType::CoverFront);
    tag.remove_picture_type(PictureType::CoverFront);
    tag.push_picture(pic);
    let tagged = source.with_file_name(format!(".aero-tagged.{}", ext(source)));
    fs::copy(source, &tagged)?;
    tag.save_to_path(&tagged, Default::default())?;
    ensure!(
        lofty::read_from_path(&tagged)?
            .tags()
            .iter()
            .any(|tag| tag.pictures().iter().any(|p| p.data() == data)),
        "No se pudo verificar la portada"
    );
    Ok(tagged)
}
pub async fn run(job: Job, dest: PathBuf, progress: Progress) -> Result<PathBuf> {
    progress.check()?;
    let tmp =
        tempfile::tempdir_in(&dest).context("No se puede escribir en la carpeta de destino")?;
    let mut sidecar = None;
    let (path, name) = match job {
        Job::Torrent(p, input, hash) => {
            return crate::torrent::download(&p, &dest, &input, hash, &progress).await;
        }
        Job::Convert(p, fmt, trim) => {
            let format = fmt.to_lowercase();
            let name = format!("{}.{}", title(&p), format);
            ensure!(FORMATS.contains(&fmt.as_str()), "Formato no válido");
            let target = tmp.path().join(format!("output.{format}"));
            if Kind::from(&p) == Kind::Photo && FORMATS[10..].contains(&fmt.as_str()) {
                let target = target.clone();
                tokio::task::spawn_blocking(move || -> Result<()> {
                    #[cfg(windows)]
                    let im = if matches!(ext(&p).as_str(), "avif" | "heic" | "heif" | "pdf") {
                        image::DynamicImage::ImageRgba8(crate::winmedia::pixels(&p, 0)?.0)
                    } else {
                        image::open(p)?
                    };
                    #[cfg(not(windows))]
                    let im = image::open(p)?;
                    if format == "jpg" {
                        im.into_rgb8().save(target)?
                    } else {
                        im.into_rgba8().save(target)?
                    }
                    Ok(())
                })
                .await??;
            } else {
                let mut ff = process("ffmpeg");
                ff.args([
                    "-nostdin",
                    "-v",
                    "error",
                    "-progress",
                    "pipe:1",
                    "-protocol_whitelist",
                    "file,pipe",
                ]);
                let mut duration = 0.;
                if let Some((start, _)) = trim {
                    ff.args(["-ss", &start.to_string()]);
                } else if let Ok(o) = process("ffprobe")
                    .args([
                        "-v",
                        "error",
                        "-protocol_whitelist",
                        "file,pipe",
                        "-show_entries",
                        "format=duration",
                        "-of",
                        "csv=p=0",
                        "-i",
                    ])
                    .arg(&p)
                    .output()
                    .await
                {
                    duration = String::from_utf8_lossy(&o.stdout)
                        .trim()
                        .parse()
                        .unwrap_or_default()
                }
                ff.arg("-i").arg(&p);
                if let Some((a, b)) = trim {
                    duration = b - a;
                    ff.args(["-t", &duration.to_string()]);
                }
                if FORMATS[4..10].contains(&fmt.as_str()) {
                    ff.arg("-vn");
                }
                if matches!(fmt.as_str(), "MP4" | "MOV") {
                    ff.args([
                        "-c:v",
                        "libx264",
                        "-pix_fmt",
                        "yuv420p",
                        "-c:a",
                        "aac",
                        "-movflags",
                        "+faststart",
                    ]);
                }
                if matches!(fmt.as_str(), "PNG" | "JPG" | "BMP" | "WEBP") {
                    ff.args(["-frames:v", "1"]);
                }
                ff.arg("-n").arg(&target);
                command(&mut ff, &progress, duration).await?;
            }
            (target, name)
        }
        Job::Download(link, fmt, height) => {
            check_link(&link)?;
            let audio = FORMATS[4..10].contains(&fmt.as_str());
            ensure!(
                audio || FORMATS[..3].contains(&fmt.as_str()),
                "Formato de descarga no válido"
            );
            let tool = crate::tools::locate("yt-dlp")
                .context("Pulsa «Preparar descargas» para instalar yt-dlp.")?;
            let ff = crate::tools::locate("ffmpeg")
                .context("Pulsa «Preparar descargas» para instalar FFmpeg.")?;
            ensure!(
                crate::tools::locate("ffprobe").is_some(),
                "Falta ffprobe. Pulsa «Preparar descargas»."
            );
            // Invoke absolute paths even when the desktop has a stale PATH after WinGet.
            let mut dl = process("yt-dlp");
            dl.current_dir(tmp.path())
                .args([
                    "--ignore-config",
                    "--no-plugin-dirs",
                    "--no-update",
                    "--no-playlist",
                    "--playlist-end",
                    "1",
                    "--no-overwrites",
                    "--no-cache-dir",
                    "--windows-filenames",
                    "--encoding",
                    "utf-8",
                    "--newline",
                    "--progress",
                    "--socket-timeout",
                    "20",
                    "--retries",
                    "3",
                    "--fragment-retries",
                    "3",
                    "--abort-on-unavailable-fragments",
                    "--ffmpeg-location",
                ])
                .arg(ff)
                .args(["-o", "%(title).105B [%(id).32B].%(ext)s"]);
            if let Some(deno) = crate::tools::locate("deno") {
                let mut spec = std::ffi::OsString::from("deno:");
                spec.push(deno);
                dl.arg("--js-runtimes").arg(spec);
            } else if let Some(node) = crate::tools::locate("node") {
                let mut spec = std::ffi::OsString::from("node:");
                spec.push(node);
                dl.arg("--js-runtimes").arg(spec);
            }
            let format = fmt.to_ascii_lowercase();
            if audio {
                dl.arg("--write-thumbnail");
                dl.args([
                    "-f",
                    "ba/b",
                    "-x",
                    "--audio-format",
                    if format == "ogg" { "vorbis" } else { &format },
                    "--audio-quality",
                    "0",
                ]);
            } else {
                let resolution = if height == 0 {
                    "res".to_string()
                } else {
                    format!("res:{height}")
                };
                let prefer = match format.as_str() {
                    "mp4" => ",ext:mp4:m4a",
                    "webm" => ",ext:webm:webm",
                    _ => "",
                };
                dl.args([
                    "-f",
                    "bv*+ba/b/bv",
                    "-S",
                    &format!("{resolution},fps{prefer}"),
                    "--merge-output-format",
                    "mkv",
                ]);
                if format == "webm" {
                    dl.args(["--recode-video", "webm"]);
                } else {
                    dl.args(["--remux-video", &format]);
                }
            }
            dl.arg("--").arg(link.trim());
            command(&mut dl, &progress, 0.)
                .await
                .map_err(|e| download_error(&e.to_string(), &tool))?;
            let p=fs::read_dir(tmp.path())?.flatten().map(|e|e.path())
                .find(|p|p.is_file()&&ext(p)==format)
                .context("El motor no devolvió el formato pedido. Comprueba que el enlace contiene esa pista.")?;
            let name = p
                .file_name()
                .context("Falta el nombre")?
                .to_string_lossy()
                .to_string();
            let p = if audio {
                let dir = tmp.path().to_owned();
                let (file, extra) = tokio::task::spawn_blocking(move || {
                    if let Some(data) = download_cover(&dir) {
                        if let Ok(tagged) = embed_cover(&p, &data) {
                            return (tagged, None);
                        }
                        return (p, Some(data));
                    }
                    (p, None)
                })
                .await?;
                sidecar = extra;
                file
            } else {
                p
            };
            (p, name)
        }
        other => {
            return tokio::task::spawn_blocking(move || {
                archive_named(other, &dest, &progress, None)
            })
            .await?;
        }
    };
    progress.check()?;
    ensure!(path.metadata()?.len() > 0, "El resultado está vacío");
    let file = tempfile::NamedTempFile::new_in(&dest)?;
    let tmp_path = file.into_temp_path();
    fs::rename(&path, &tmp_path)?;
    let saved = publish(
        tempfile::NamedTempFile::from_parts(File::open(&tmp_path)?, tmp_path),
        &dest,
        &name,
    )?;
    if let Some(data) = sidecar
        && let Ok(mut f) = File::create_new(crate::model::cover_path(&saved))
    {
        let _ = f.write_all(&data);
    }
    Ok(saved)
}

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
    Download(String, String),
}
impl Job {
    pub fn label(&self) -> String {
        match self {
            Self::Convert(p, f, _) => format!("{}  →  {}", title(p), f),
            Self::Zip(p, _) => format!("Comprimir {} archivos en ZIP", p.len()),
            Self::Tar(p) => format!("Comprimir {} archivos en TAR.GZ", p.len()),
            Self::Extract(p, _) => format!("Extraer {}", title(p)),
            Self::Download(_, f) => format!("Descargar {f}"),
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub cancel: Arc<AtomicBool>,
    pub percent: Arc<AtomicU64>,
}
impl Progress {
    fn check(&self) -> Result<()> {
        ensure!(!self.cancel.load(Ordering::Relaxed), "Operación cancelada");
        Ok(())
    }
    fn set(&self, n: u64, total: u64) {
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
        w.write_all(&buf[..n])?
    }
    Ok(len)
}
fn pack(
    paths: &[PathBuf],
    password: Option<&str>,
    out: &Path,
    progress: &Progress,
) -> Result<PathBuf> {
    ensure!(!paths.is_empty(), "Elige los archivos");
    let mut files = vec![];
    for p in paths {
        let parent = p.parent().context("Ruta no válida")?;
        for entry in walkdir::WalkDir::new(p).follow_links(false) {
            progress.check()?;
            let e = entry?;
            if e.file_type().is_file() {
                let name = e
                    .path()
                    .strip_prefix(parent)?
                    .to_string_lossy()
                    .replace('\\', "/");
                safe_member(&name)?;
                files.push((e.into_path(), name));
            }
        }
    }
    ensure!(
        !files.is_empty() && files.len() <= MAX_ENTRIES,
        "Cantidad de archivos no admitida"
    );
    let mut names = std::collections::HashSet::new();
    for (_, n) in &files {
        ensure!(
            names.insert(n.to_lowercase()),
            "Hay archivos con el mismo nombre"
        )
    }
    let name = format!(
        "{}.{}",
        title(&paths[0]),
        if password.is_some() { "zip" } else { "tar.gz" }
    );
    save_new(out, &name, |f| {
        if let Some(pass) = password {
            let mut zip = zip::ZipWriter::new(f);
            for (idx, (p, name)) in files.iter().enumerate() {
                progress.check()?;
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
            let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
                f,
                flate2::Compression::default(),
            ));
            for (idx, (p, name)) in files.iter().enumerate() {
                progress.check()?;
                tar.append_path_with_name(p, name)?;
                progress.set((idx + 1) as u64, files.len() as u64);
            }
            tar.into_inner()?.finish()?;
        }
        progress.check()
    })
}
fn tar_input(p: &Path) -> Result<Box<dyn Read>> {
    let file = File::open(p)?;
    if ext(p) == "tar" {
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
        for entry in tar::Archive::new(tar_input(p)?.take(MAX))
            .entries()?
            .take(MAX_ENTRIES)
        {
            lines.push(entry?.path()?.display().to_string())
        }
    }
    Ok(lines.join("\n"))
}
fn extract(p: &Path, pass: &str, out: &Path, progress: &Progress) -> Result<PathBuf> {
    let temp = tempfile::tempdir_in(out)?;
    let mut left = MAX;
    let mut unpack = |name: &str, dir: bool, size: u64, input: &mut dyn Read| -> Result<()> {
        progress.check()?;
        let dest = temp.path().join(safe_member(name)?);
        if dir {
            fs::create_dir_all(dest)?
        } else {
            ensure!(size <= left, "La extracción supera los 8 GB");
            fs::create_dir_all(dest.parent().context("Directorio no válido")?)?;
            let n = copy(input, File::create_new(dest)?, size, progress)?;
            ensure!(n == size, "Archivo incompleto");
            left -= n;
        }
        Ok(())
    };
    if ext(p) == "zip" {
        let mut z = zip::ZipArchive::new(File::open(p)?)?;
        ensure!(z.len() <= MAX_ENTRIES, "Demasiadas entradas");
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
    let output = out.join(format!("{} - extraído", title(p)));
    ensure!(!output.try_exists()?, "Ya existe la carpeta de extracción");
    fs::rename(temp.path(), &output)?;
    Ok(output)
}

pub const FORMATS: [&str; 15] = [
    "MP4", "MKV", "WEBM", "MOV", "MP3", "WAV", "FLAC", "M4A", "OGG", "OPUS", "PNG", "JPG", "WEBP",
    "GIF", "BMP",
];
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
pub async fn run(job: Job, dest: PathBuf, progress: Progress) -> Result<PathBuf> {
    progress.check()?;
    let tmp =
        tempfile::tempdir_in(&dest).context("No se puede escribir en la carpeta de destino")?;
    let (path, name) = match job {
        Job::Convert(p, fmt, trim) => {
            let format = fmt.to_lowercase();
            let name = format!("{}.{}", title(&p), format);
            ensure!(FORMATS.contains(&fmt.as_str()), "Formato no válido");
            let target = tmp.path().join(format!("output.{format}"));
            if Kind::from(&p) == Kind::Photo && FORMATS[10..].contains(&fmt.as_str()) {
                let target = target.clone();
                tokio::task::spawn_blocking(move || -> Result<()> {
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
        Job::Download(link, fmt) => {
            check_link(&link)?;
            let mut dl = process("yt-dlp");
            dl.current_dir(tmp.path()).args([
                "--ignore-config",
                "--no-playlist",
                "--no-overwrites",
                "--no-warnings",
                "--newline",
                "--no-cache-dir",
                "--restrict-filenames",
                "-o",
                "%(title).120B [%(id)s].%(ext)s",
            ]);
            let format = fmt.to_lowercase();
            if FORMATS[..3].contains(&fmt.as_str()) {
                dl.args([
                    "-f",
                    "bv*+ba/b",
                    "--merge-output-format",
                    &format,
                    "--remux-video",
                    &format,
                ]);
            } else {
                ensure!(FORMATS[4..10].contains(&fmt.as_str()), "Formato no válido");
                dl.args([
                    "-x",
                    "--audio-format",
                    if format == "ogg" { "vorbis" } else { &format },
                    "--audio-quality",
                    "0",
                ]);
            }
            dl.arg("--").arg(link.trim());
            command(&mut dl, &progress, 0.).await?;
            let p = fs::read_dir(tmp.path())?
                .flatten()
                .map(|e| e.path())
                .find(|p| p.is_file() && FORMATS.contains(&ext(p).to_uppercase().as_str()))
                .context("No se obtuvo un archivo multimedia")?;
            let name = p
                .file_name()
                .context("Falta el nombre")?
                .to_string_lossy()
                .to_string();
            (p, name)
        }
        other => {
            return tokio::task::spawn_blocking(move || match other {
                Job::Zip(p, pwd) => pack(&p, Some(&pwd), &dest, &progress),
                Job::Tar(p) => pack(&p, None, &dest, &progress),
                Job::Extract(p, pwd) => extract(&p, &pwd, &dest, &progress),
                _ => bail!("Tarea desconocida"),
            })
            .await?;
        }
    };
    progress.check()?;
    ensure!(path.metadata()?.len() > 0, "El resultado está vacío");
    let file = tempfile::NamedTempFile::new_in(&dest)?;
    let tmp_path = file.into_temp_path();
    fs::rename(&path, &tmp_path)?;
    publish(
        tempfile::NamedTempFile::from_parts(File::open(&tmp_path)?, tmp_path),
        &dest,
        &name,
    )
}

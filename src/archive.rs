//! Additional container formats. Decoders never receive an output path.
use super::*;
use std::io::{Seek, SeekFrom};
pub(super) fn tar_like(p: &Path) -> bool {
    let s = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    matches!(ext(p).as_str(), "tgz" | "txz" | "tar")
        || s.ends_with(".tar.gz")
        || s.ends_with(".tar.xz")
}
pub(super) fn rar(p: &Path, pass: &str) -> Result<rars::Archive> {
    Ok(rars::ArchiveReader::read_path_with_options(
        p,
        rar_limits(pass),
    )?)
}
fn rar_limits(pass: &str) -> rars::ArchiveReadOptions<'_> {
    rars::ArchiveReadOptions::with_optional_password((!pass.is_empty()).then_some(pass.as_bytes()))
        .with_max_header_count(MAX_ENTRIES as u64 + 8)
        .with_max_header_bytes(32 << 20)
        .with_max_total_output_bytes(MAX)
        .with_max_reader_workspace_bytes(256 << 20)
        .with_max_rar50_dictionary_bytes(128 << 20)
}
fn seven(p: &Path, pass: &str) -> Result<sevenz_rust2::ArchiveReader<File>> {
    Ok(sevenz_rust2::ArchiveReader::new_with_memory_limit(
        File::open(p)?,
        pass.into(),
        131072,
    )?)
}
pub(super) fn walk(
    p: &Path,
    pass: &str,
    list: bool,
    progress: &Progress,
    mut visit: impl FnMut(&str, bool, u64, &mut dyn Read) -> Result<()>,
) -> Result<()> {
    match ext(p).as_str() {
        "7z" => {
            let mut reader = seven(p, pass)?;
            let files = &reader.archive().files;
            let len = files.len();
            ensure!(len <= MAX_ENTRIES, "Demasiadas entradas");
            let mut total = 0;
            for e in files {
                total += e.size().min(MAX + 1);
                ensure!(total <= MAX, "La extracción supera los 8 GB");
                if list {
                    visit(e.name(), e.is_directory(), e.size(), &mut io::empty())?
                }
            }
            if !list {
                let mut i = 0;
                reader.for_each_entries(|e, r| {
                    progress.set(i, len as u64);
                    i += 1;
                    visit(e.name(), e.is_directory(), e.size(), r)
                        .map_err(|e| io::Error::other(e.to_string()))?;
                    Ok(true)
                })?;
            }
        }
        "rar" => {
            let a = rar(p, pass)?;
            let encoding = a.detect_legacy_name_encoding();
            let count = a.members().count();
            ensure!(count <= MAX_ENTRIES, "Demasiadas entradas");
            for (idx, member) in a.members().enumerate() {
                progress.check()?;
                ensure!(!member.meta.is_redirection, "Enlace RAR no admitido");
                let name = String::from_utf8(member.decoded_name(encoding)?.into_owned())?
                    .replace('\\', "/");
                if list || member.meta.is_directory {
                    visit(
                        &name,
                        member.meta.is_directory,
                        member.meta.unpacked_size,
                        &mut io::empty(),
                    )?;
                } else {
                    progress.set(idx as u64, count as u64);
                    visit(
                        &name,
                        false,
                        member.meta.unpacked_size,
                        &mut a.open_member(idx, rar_limits(pass))?,
                    )?;
                }
            }
        }
        "cab" => {
            let mut cab = cab::Cabinet::new(File::open(p)?)?;
            let files = cab
                .folder_entries()
                .flat_map(|d| d.file_entries())
                .take(MAX_ENTRIES + 1)
                .map(|e| (e.name().to_owned(), e.uncompressed_size()))
                .collect::<Vec<_>>();
            ensure!(files.len() <= MAX_ENTRIES, "Demasiadas entradas");
            for (idx, (name, len)) in files.iter().enumerate() {
                progress.set(idx as u64, files.len() as u64);
                let path = name.replace('\\', "/");
                if list {
                    visit(&path, false, *len as u64, &mut io::empty())?
                } else {
                    visit(&path, false, *len as u64, &mut cab.read_file(name)?)?
                }
            }
        }
        "iso" => {
            let mut file = File::open(p)?;
            for (name, off, len, dir) in iso_index(&mut file)? {
                progress.check()?;
                file.seek(SeekFrom::Start(off))?;
                visit(&name, dir, len, &mut Read::by_ref(&mut file).take(len))?;
            }
        }
        "gz" | "xz" => {
            let mut r = tar_input(p)?;
            if list {
                visit(&title(p), false, 0, &mut io::empty())?
            } else {
                visit(&title(p), false, u64::MAX, &mut r)?
            }
        }
        _ => bail!("Formato no admitido"),
    }
    Ok(())
}

type IsoEntry = (String, u64, u64, bool);
fn iso_index(file: &mut File) -> Result<Vec<IsoEntry>> {
    let size = file.metadata()?.len();
    let mut root = None;
    let mut joliet = false;
    let num = |data: &[u8]| u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as u64;
    let extent = |rec: &[u8]| -> Result<(u64, u64)> {
        let off = (num(&rec[2..]) + rec[1] as u64) * 2048;
        let len = num(&rec[10..]);
        ensure!(
            off + len <= size && rec[25] & 0x80 == 0 && rec[26] == 0 && rec[27] == 0,
            "Extensión ISO no válida o no compatible"
        );
        Ok((off, len))
    };
    file.seek(SeekFrom::Start(16 * 2048))?;
    for _ in 0..64 {
        let mut sector = [0; 2048];
        file.read_exact(&mut sector)?;
        ensure!(&sector[1..6] == b"CD001", "Se necesita una imagen ISO 9660");
        if sector[0] == 255 {
            break;
        }
        if sector[0] == 1 || (sector[0] == 2 && &sector[88..90] == b"%/") {
            ensure!(sector[128..130] == [0, 8], "Bloque ISO no compatible");
            root = Some(extent(&sector[156..])?);
            if sector[0] == 2 {
                joliet = true;
                break;
            }
        }
    }
    let mut dirs = vec![(String::new(), root.context("Sin directorio raíz")?)];
    let mut seen = std::collections::HashSet::new();
    let mut budget = 32 << 20;
    let mut entries = vec![];
    while let Some((parent, (off, len))) = dirs.pop() {
        ensure!(
            seen.insert(off) && len <= budget,
            "Directorio ISO cíclico o excesivo"
        );
        budget -= len;
        file.seek(SeekFrom::Start(off))?;
        let mut buf = vec![0; len as usize];
        file.read_exact(&mut buf)?;
        let mut pos = 0;
        while pos < buf.len() {
            let n = buf[pos] as usize;
            if n == 0 {
                pos = (pos / 2048 + 1) * 2048;
                continue;
            }
            ensure!(n >= 34 && pos + n <= buf.len(), "Registro ISO truncado");
            let r = &buf[pos..pos + n];
            pos += n;
            let raw = r
                .get(33..33 + r[32] as usize)
                .context("Nombre ISO truncado")?;
            if raw == [0] || raw == [1] {
                continue;
            }
            let name = if joliet {
                ensure!(raw.len().is_multiple_of(2), "Nombre Joliet no válido");
                String::from_utf16(
                    &raw.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|v| u16::from_be_bytes([v[0], v[1]]))
                        .collect::<Vec<_>>(),
                )?
            } else {
                String::from_utf8(raw.to_vec())?
            };
            let path = format!(
                "{parent}{}",
                name.split(';')
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches('.')
            );
            safe_member(&path)?;
            let (start, length) = extent(r)?;
            let dir = r[25] & 2 != 0;
            if dir {
                dirs.push((format!("{path}/"), (start, length)))
            }
            entries.push((path, start, length, dir));
            ensure!(entries.len() <= MAX_ENTRIES, "Demasiadas entradas");
        }
    }
    Ok(entries)
}

//! Locate external media tools, including per-user WinGet installations.
use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn folder() -> PathBuf {
    crate::model::data_root(false).join("tools")
}

pub fn locate(bin: &str) -> Option<PathBuf> {
    let exe = format!("{bin}{}", env::consts::EXE_SUFFIX);
    let managed = folder().join(&exe);
    if managed.is_file() {
        return Some(managed);
    }
    if let Some(paths) = env::var_os("PATH")
        && let Some(path) = env::split_paths(&paths)
            .filter(|p| p.is_absolute())
            .map(|p| p.join(&exe))
            .find(|p| p.is_file())
    {
        return Some(path);
    }
    #[cfg(windows)]
    {
        let home = PathBuf::from(env::var_os("LOCALAPPDATA")?).join("Microsoft/WinGet");
        let link = home.join("Links").join(&exe);
        if link.is_file() {
            return Some(link);
        }
        let prefix = match bin {
            "yt-dlp" => "yt-dlp.yt-dlp_",
            "deno" => "DenoLand.Deno_",
            "ffmpeg" | "ffprobe" => "yt-dlp.FFmpeg_",
            _ => return None,
        };
        for d in fs::read_dir(home.join("Packages")).ok()?.flatten() {
            if d.file_name().to_string_lossy().starts_with(prefix) {
                for file in walkdir::WalkDir::new(d.path())
                    .max_depth(3)
                    .into_iter()
                    .flatten()
                {
                    if file.file_name() == exe.as_str() && file.path().is_file() {
                        return Some(file.into_path());
                    }
                }
            }
        }
    }
    None
}

pub fn status() -> String {
    let mut list = vec![];
    for (name, label) in [
        ("yt-dlp", "yt-dlp"),
        ("ffmpeg", "FFmpeg"),
        ("ffprobe", "ffprobe"),
        ("deno", "Deno"),
    ] {
        if locate(name).is_none() {
            list.push(label)
        }
    }
    if !list.is_empty() {
        return format!("Falta instalar {}", list.join(", "));
    }
    if let Some(path) = locate("yt-dlp")
        && let Ok(time) = fs::metadata(path).and_then(|v| v.modified())
        && time.elapsed().is_ok_and(|d| d.as_secs() > 45 * 86400)
    {
        return "El motor tiene más de 45 días. Actualízalo si falla algún enlace.".into();
    }
    "yt-dlp, FFmpeg, ffprobe y Deno disponibles".into()
}

// Only request known HTTPS assets. Verify GitHub's published digest before opening a ZIP
// or replacing any file. User-supplied media URLs never reach this installer.
pub async fn fetch(link: &str, file: &Path, limit: u64) -> Result<()> {
    let curl = if cfg!(windows) {
        PathBuf::from(env::var_os("SystemRoot").context("No se encontró Windows")?)
            .join("System32/curl.exe")
    } else {
        PathBuf::from("/usr/bin/curl")
    };
    let mut cmd = tokio::process::Command::new(curl);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let output = cmd
        .kill_on_drop(true)
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--retry",
            "2",
            "--connect-timeout",
            "20",
            "--max-time",
            "900",
            "--max-filesize",
            &limit.to_string(),
            "--user-agent",
            "AERO-Player-2",
            "--output",
        ])
        .arg(file)
        .arg(link)
        .output()
        .await
        .context("Falta curl en el sistema")?;
    ensure!(
        output.status.success(),
        "No se pudo conectar con GitHub. {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    ensure!(
        file.metadata()?.len() <= limit,
        "Tamaño de descarga inesperado"
    );
    Ok(())
}

pub fn verify(path: &Path, expected: &str) -> Result<()> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    ensure!(
        format!("sha256:{:x}", hash.finalize()) == expected,
        "El SHA-256 no coincide. Se ha descartado la descarga."
    );
    Ok(())
}

async fn install(dir: &Path, repo: &str, asset: &str, bins: &[&str]) -> Result<()> {
    let stage = tempfile::tempdir_in(dir)?;
    let info = stage.path().join("release.json");
    fetch(
        &format!("https://api.github.com/repos/{repo}/releases/latest"),
        &info,
        4_000_000,
    )
    .await?;
    let data: serde_json::Value = serde_json::from_slice(&fs::read(info)?)?;
    let a = data["assets"]
        .as_array()
        .and_then(|assets| assets.iter().find(|a| a["name"] == asset))
        .with_context(|| format!("Falta {asset} en la publicación oficial"))?;
    let url = a["browser_download_url"]
        .as_str()
        .context("Enlace de GitHub no válido")?;
    ensure!(
        url.starts_with(&format!("https://github.com/{repo}/releases/download/"))
            && url.ends_with(&format!("/{asset}")),
        "Origen de descarga no válido"
    );
    let digest = a["digest"]
        .as_str()
        .context("GitHub no ha proporcionado el SHA-256")?
        .to_owned();
    let path = stage.path().join("package");
    fetch(url, &path, 400_000_000).await?;
    let dir = dir.to_owned();
    let bins = bins.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    tokio::task::spawn_blocking(move || -> Result<()> {
        verify(&path, &digest)?;
        if bins.is_empty() {
            fs::rename(&path, dir.join("yt-dlp.exe"))
                .context("Cierra las descargas antes de actualizar el motor")?;
        } else {
            let mut archive = zip::ZipArchive::new(fs::File::open(&path)?)?;
            for bin in &bins {
                let name = archive
                    .file_names()
                    .find(|s| s.rsplit('/').next() == Some(bin.as_str()))
                    .context("Paquete incompleto")?
                    .to_owned();
                let mut entry = archive.by_name(&name)?;
                ensure!(
                    entry.is_file() && entry.size() > 0 && entry.size() < 600_000_000,
                    "Archivo inesperado"
                );
                let written =
                    std::io::copy(&mut entry, &mut fs::File::create(stage.path().join(bin))?)?;
                ensure!(written == entry.size(), "Archivo incompleto");
            }
            for bin in bins {
                fs::rename(stage.path().join(&bin), dir.join(bin))?;
            }
        }
        Ok(())
    })
    .await?
}

pub async fn prepare() -> Result<String> {
    ensure!(
        cfg!(all(windows, target_arch = "x86_64")),
        "En este sistema instala yt-dlp, Deno y FFmpeg desde tu gestor de paquetes."
    );
    ensure!(
        locate("yt-dlp").is_some() || !folder().join("yt-dlp.exe").exists(),
        "Revisa la carpeta de herramientas"
    );
    let dir = folder();
    fs::create_dir_all(&dir)?;
    install(&dir, "yt-dlp/yt-dlp", "yt-dlp.exe", &[])
        .await
        .context("No se pudo actualizar yt-dlp")?;
    if locate("deno").is_none() {
        install(
            &dir,
            "denoland/deno",
            "deno-x86_64-pc-windows-msvc.zip",
            &["deno.exe"],
        )
        .await
        .context("No se pudo instalar Deno")?;
    }
    if locate("ffmpeg").is_none() || locate("ffprobe").is_none() {
        install(
            &dir,
            "yt-dlp/FFmpeg-Builds",
            "ffmpeg-master-latest-win64-gpl.zip",
            &["ffmpeg.exe", "ffprobe.exe"],
        )
        .await
        .context("No se pudo instalar FFmpeg")?;
    }
    Ok(status())
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_wrong_tool_hash() {
        let f = tempfile::NamedTempFile::new().unwrap();
        assert!(super::verify(f.path(), "sha256:0000").is_err());
        assert!(
            super::verify(
                f.path(),
                "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            )
            .is_ok()
        );
    }
}

use super::*;
use anyhow::{Context, Result, ensure};
use jobs::{Job, Progress};
use std::fs;
use tempfile::tempdir;
#[test]
fn accented_search() {
    assert_eq!(fold("ÁrBOL, Música y Ñ"), "arbol, musica y n")
}
#[test]
fn unicode_truncation() {
    assert_eq!(short("海边 🎵 测试", 5), "海边 🎵…");
    assert_eq!(short("a", 1), "a")
}
#[test]
fn clock() {
    for (v, s) in [
        (0., "0:00"),
        (59.99, "0:59"),
        (60., "1:00"),
        (3600., "1:00:00"),
        (9073., "2:31:13"),
    ] {
        assert_eq!(time(v), s)
    }
}
#[test]
fn lyrics() {
    let s = audio::parse_lines("[ar:Unknown]\n[00:45][00:13.12]Dos\n[01:99]Error\n[00:02.30]Uno");
    assert_eq!(
        s,
        vec![
            (2.3, "Uno".into()),
            (13.12, "Dos".into()),
            (45., "Dos".into())
        ]
    )
}
#[test]
fn library_index() -> Result<()> {
    let d = tempdir()?;
    let file = d.path().join("Canción Ácida.MP3");
    fs::write(&file, b"")?;
    let stop = AtomicBool::new(false);
    let folders = [d.path().to_owned()];
    assert_eq!(library(d.path(), &folders, true, "", &stop)?.len(), 1);
    assert_eq!(
        library(d.path(), &folders, false, "cancion aci", &stop)?[0].path,
        file
    );
    assert!(library(d.path(), &folders, false, "zz", &stop)?.is_empty());
    stop.store(true, Ordering::Relaxed);
    assert!(library(d.path(), &folders, true, "", &stop).is_err());
    stop.store(false, Ordering::Relaxed);
    assert_eq!(library(d.path(), &folders, false, "", &stop)?.len(), 1);
    assert!(library(d.path(), &[], true, "", &stop)?.is_empty());
    Ok(())
}
#[test]
fn settings_roundtrip() -> Result<()> {
    let d = tempdir()?;
    let mut s = model::Settings::default();
    for n in 0..250 {
        s.visit(&PathBuf::from(format!("Archivo {n}")))
    }
    s.visit(Path::new("Archivo 101"));
    s.save(d.path())?;
    let mut prefs = model::Settings::load(d.path())?;
    assert_eq!(prefs.recent.len(), 200);
    assert_eq!(prefs.recent[0], Path::new("Archivo 101"));
    prefs.history = false;
    prefs.visit(Path::new("Nada"));
    assert_eq!(prefs.recent, s.recent);
    Ok(())
}
#[test]
fn explicit_inputs() {
    for link in [
        "file:///etc/hosts",
        "data:,hola",
        "--exec",
        "http://user:pass@example.org",
        "ftp://invalid",
        "test",
        "javascript:hi",
    ] {
        assert!(jobs::check_link(link).is_err())
    }
    assert!(jobs::check_link("https://example.org/a?q=1").is_ok());
}
#[test]
fn archive_paths() {
    for s in [
        "../..",
        "C:/Users",
        "/tmp/x",
        "foo//x",
        "a\\b",
        "NUL",
        "COM1.txt",
        "LPT3",
        "aux.txt",
        "a. ",
        "dir/.",
        "dir/../x",
        "script:stream",
        "\0",
        "a/b.",
        "con.txt",
    ] {
        assert!(jobs::safe_member(s).is_err(), "{s}")
    }
    for s in ["Música/Año 2026.flac", "右/图.png", "a/b/c/", "álbum #1"] {
        assert!(jobs::safe_member(s).is_ok())
    }
}
#[test]
fn no_clobber() -> Result<()> {
    let d = tempdir()?;
    let p = d.path().join("a.txt");
    fs::write(&p, b"original")?;
    let other = document::save(&p, "copia", None)?;
    assert_eq!(fs::read_to_string(p)?, "original");
    assert_eq!(fs::read_to_string(other)?, "copia");
    let failed = jobs::save_new(d.path(), "vacio.txt", |_| anyhow::bail!("cancelado"));
    assert!(failed.is_err());
    assert_eq!(fs::read_dir(d.path())?.count(), 2);
    Ok(())
}
#[tokio::test]
async fn archive_roundtrip() -> Result<()> {
    for mode in 0..3 {
        let d = tempdir()?;
        let p = d.path().join("Canción 音.txt");
        fs::write(&p, "contenido")?;
        let pwd = if mode == 0 { "secreto" } else { "" };
        let paths = vec![p.clone()];
        let job = if mode == 2 {
            Job::Tar(paths)
        } else {
            Job::Zip(paths, pwd.into())
        };
        let packed = jobs::run(job, d.path().into(), Progress::default()).await?;
        assert_eq!(jobs::contents(&packed)?, "Canción 音.txt");
        if mode == 0 {
            assert!(
                jobs::run(
                    Job::Extract(packed.clone(), "incorrecta".into()),
                    d.path().into(),
                    Progress::default()
                )
                .await
                .is_err()
            );
            assert_eq!(fs::read_dir(d.path())?.count(), 2)
        }
        let out = jobs::run(
            Job::Extract(packed.clone(), pwd.into()),
            d.path().into(),
            Progress::default(),
        )
        .await?;
        assert_eq!(fs::read_to_string(out.join("Canción 音.txt"))?, "contenido");
        assert!(
            jobs::run(
                Job::Extract(packed, pwd.into()),
                d.path().into(),
                Progress::default()
            )
            .await
            .is_err()
        );
    }
    Ok(())
}
#[tokio::test]
async fn cancelled() -> Result<()> {
    let d = tempdir()?;
    let progress = Progress::default();
    progress.cancel.store(true, Ordering::Relaxed);
    assert!(
        jobs::run(Job::Zip(vec![], String::new()), d.path().into(), progress)
            .await
            .is_err()
    );
    assert_eq!(fs::read_dir(d.path())?.count(), 0);
    Ok(())
}
#[tokio::test]
async fn unsafe_zip() -> Result<()> {
    let d = tempdir()?;
    let p = d.path().join("in.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&p)?);
    z.start_file("fine", zip::write::SimpleFileOptions::default())?;
    z.start_file("../../escape.txt", zip::write::SimpleFileOptions::default())?;
    z.finish()?;
    assert!(
        jobs::run(
            Job::Extract(p, "".into()),
            d.path().into(),
            Progress::default()
        )
        .await
        .is_err()
    );
    assert_eq!(fs::read_dir(d.path())?.count(), 1);
    Ok(())
}
#[tokio::test]
async fn paint_and_convert() -> Result<()> {
    let d = tempdir()?;
    let mut im = image::RgbaImage::from_pixel(100, 50, image::Rgba([255; 4]));
    paint::Mark {
        color: 0x00aa11,
        points: vec![iced::Point::new(0.1, 0.5), iced::Point::new(0.9, 0.5)],
        radius: 0.02,
        tool: 2,
    }
    .render(&mut im);
    assert_eq!(im.get_pixel(50, 25).0, [0, 170, 17, 255]);
    let input = document::save(&d.path().join("arte.png"), "", Some(&im))?;
    let original = fs::read(&input)?;
    for fmt in ["PNG", "JPG", "BMP", "WEBP", "GIF"] {
        let result = jobs::run(
            Job::Convert(input.clone(), fmt.into(), None),
            d.path().into(),
            Progress::default(),
        )
        .await?;
        assert_ne!(input, result);
        assert_eq!(image::image_dimensions(result)?, (100, 50));
    }
    assert_eq!(fs::read(input)?, original);
    Ok(())
}
#[test]
fn workbook() -> Result<()> {
    let d = tempdir()?;
    let path = document::save(
        &d.path().join("libro.xlsx"),
        "Nombre,Valor\nPista,24\nTotal,=B2*2",
        None,
    )?;
    let text = document::read(&path)?.text;
    assert!(text.contains("Pista,24"));
    assert!(text.contains("=B2*2"));
    Ok(())
}
#[test]
fn local_playlist() -> Result<()> {
    let d = tempdir()?;
    fs::write(d.path().join("canción.mp3"), [])?;
    let paths = document::playlist(
        "\u{feff}#EXTM3U\n#EXTINF:32\ncanción.mp3\nhttps://example.com/a.mp3\nnada.mp3",
        d.path(),
    );
    assert_eq!(paths, [d.path().join("canción.mp3")]);
    Ok(())
}
#[test]
fn themes() {
    for (skin, all) in style::VARIANTS.iter().enumerate() {
        for variant in 0..all.len() {
            for dark in [true, false] {
                let ink = Ink::new(
                    &model::Settings {
                        skin,
                        variant,
                        ..Default::default()
                    },
                    dark,
                );
                let a = ink.accent.relative_luminance();
                let b = style::contrast(ink.accent).relative_luminance();
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) > 4.4);
            }
        }
    }
}
#[tokio::test]
async fn local_av() -> Result<()> {
    if std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_err()
    {
        return Ok(());
    }
    let d = tempdir()?;
    let p = d.path().join("prueba.mkv");
    let result = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=320x240:rate=25",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440",
            "-t",
            "3",
            "-c:v",
            "libx264",
            "-c:a",
            "aac",
        ])
        .arg(&p)
        .output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let out = jobs::run(
        Job::Convert(p.clone(), "MP4".into(), Some((0.5, 2.5))),
        d.path().into(),
        Progress::default(),
    )
    .await?;
    let e = audio::start(out, 0.25, 0., 1., true);
    let status = e.events.recv_timeout(Duration::from_secs(30))?;
    if let audio::Status::Failed(s) = &status {
        anyhow::bail!("{s}")
    }
    ensure!(matches!(status, audio::Status::Ready(_, _, _)), "Sin vídeo");
    std::thread::sleep(Duration::from_millis(100));
    let paused = e.state.lock().ok().context("estado")?.clone();
    ensure!(
        paused.video.is_some() && paused.position == 0.25,
        "No se respetó la pausa"
    );
    e.control.send(audio::Control::Pause(false))?;
    std::thread::sleep(Duration::from_millis(350));
    let playing = e.state.lock().ok().context("estado")?.clone();
    ensure!(playing.position > 0.45, "No avanzó el vídeo");
    Ok(())
}

#[test]
fn installer_does_not_replace_existing_files() -> Result<()> {
    let d = tempdir()?;
    let app = d.path().join("source.bin");
    fs::write(&app, "test")?;
    let dir = d.path().join("app");
    let installed = setup::install(&app, &dir, 1, 2)?;
    assert_eq!(fs::read_to_string(&installed)?, "test");
    assert_eq!(fs::read_to_string(dir.join("aero-theme.json"))?, "[1,2]");
    fs::write(&app, "other")?;
    assert!(setup::install(&app, &dir, 1, 2).is_err());
    assert_eq!(fs::read_to_string(&installed)?, "test");
    Ok(())
}

#[test]
fn subtitles() {
    let cues = audio::parse_srt(
        "1\r\n00:01:03,400 --> 00:01:05,100\r\nQué tal\r\nAERO\r\n\r\n2\r\nInvalid",
    );
    assert_eq!(
        cues,
        vec![(63.4, "Qué tal\nAERO".into()), (65.1, String::new())]
    )
}

#[test]
fn setup_handles_browser_renames() {
    for name in [
        "setup.exe",
        "setup (2).exe",
        "AeroPlayer-2.0.0-alpha.1-setup.exe",
        "AeroPlayer-2.0.0-alpha.1-Setup (1).exe",
    ] {
        assert!(setup::installer_name(Path::new(name)))
    }
    for name in [
        "AERO Player.exe",
        "AeroPlayer.exe",
        "AeroPlayer-2.0.0-alpha.1.exe",
        "AeroPlayer (2).exe",
    ] {
        assert!(!setup::installer_name(Path::new(name)))
    }
}
#[test]
fn installer_respects_existing_metadata() -> Result<()> {
    let d = tempdir()?;
    let app = d.path().join("source.bin");
    fs::write(&app, "test")?;
    fs::write(d.path().join("aero-theme.json"), "reserved")?;
    assert!(setup::install(&app, d.path(), 0, 0).is_err());
    assert_eq!(fs::read_dir(d.path())?.count(), 2);
    Ok(())
}

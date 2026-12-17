//! Parse and validate metainfo locally. Networking is only reached from
//! an explicit download job and uses trackers, with no listener or DHT.
use crate::{
    jobs::{Progress, safe_member},
    model,
};
use anyhow::{Context, Result, bail, ensure};
use librqbit::{AddTorrent, AddTorrentOptions, Session, SessionOptions};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::Duration,
};
fn read(p: &Path) -> Result<Vec<u8>> {
    let mut data = vec![];
    std::fs::File::open(p)?
        .take(8_000_001)
        .read_to_end(&mut data)?;
    ensure!(data.len() <= 8_000_000, "Metadatos demasiado grandes");
    Ok(data)
}
fn parse(data: &[u8]) -> Result<Vec<(usize, PathBuf, u64)>> {
    let meta = librqbit::torrent_from_bytes(data).context("Archivo .torrent no válido")?;
    let raw = meta.info.data;
    ensure!(
        (1..=16_777_216).contains(&raw.piece_length),
        "Longitud de pieza no compatible"
    );
    ensure!(
        raw.files.as_ref().is_none_or(|a| a.len() <= 20000),
        "Demasiados archivos"
    );
    if let Some(name) = &raw.name {
        safe_member(std::str::from_utf8(name.as_ref())?)?;
    }
    let info = raw.validate()?;
    let mut items = vec![];
    let mut seen = HashSet::new();
    let mut total = 0u64;
    for (index, f) in info.iter_file_details().enumerate() {
        ensure!(!f.attrs().symlink, "No se admiten enlaces simbólicos");
        for component in f.filename.iter_components() {
            ensure!(
                !component.contains(['/', '\\']),
                "Nombre de archivo peligroso"
            );
            safe_member(&component)?;
        }
        let path = f.filename.to_pathbuf();
        let name = path.to_string_lossy().replace('\\', "/");
        safe_member(&name)?;
        ensure!(seen.insert(name.to_lowercase()), "Nombre repetido");
        total = total.checked_add(f.len).context("Tamaño no válido")?;
        ensure!(total <= 1 << 40, "El torrent supera 1 TB");
        if !f.attrs().padding {
            items.push((index, path, f.len))
        }
    }
    ensure!(!items.is_empty(), "El torrent no contiene archivos");
    Ok(items)
}
pub fn inspect(p: &Path) -> Result<(String, [u8; 32])> {
    let data = read(p)?;
    let mut text = String::new();
    for (idx, path, size) in parse(&data)? {
        text.push_str(&format!(
            "{:>4}   {:>10}   {}\n",
            idx + 1,
            model::bytes(size),
            path.display()
        ));
        ensure!(text.len() < 4_000_000, "Índice demasiado grande");
    }
    Ok((text, Sha256::digest(data).into()))
}
fn select(input: &str, entries: &[(usize, PathBuf, u64)]) -> Result<Vec<usize>> {
    if input.trim().is_empty() {
        return Ok(entries.iter().map(|e| e.0).collect());
    }
    let mut indices = vec![];
    for token in input.split(',') {
        let id = token
            .trim()
            .parse::<usize>()
            .context("Indica números separados por comas")?
            .checked_sub(1)
            .context("El primer archivo es el 1")?;
        ensure!(
            entries.iter().any(|e| e.0 == id),
            "Número de archivo no válido"
        );
        if !indices.contains(&id) {
            indices.push(id)
        }
    }
    Ok(indices)
}
pub async fn download(
    p: &Path,
    out: &Path,
    input: &str,
    digest: [u8; 32],
    progress: &Progress,
) -> Result<PathBuf> {
    let data = read(p)?;
    ensure!(
        <[u8; 32]>::from(Sha256::digest(&data)) == digest,
        "El torrent ha cambiado. Vuelve a abrirlo."
    );
    let entries = parse(&data)?;
    let selected = select(input, &entries)?;
    let target = out.join(format!("{} - descarga", model::title(p)));
    ensure!(!target.try_exists()?, "Ya existe la carpeta de descarga");
    let stage = tempfile::tempdir_in(out)?;
    let opts = SessionOptions {
        dht: None,
        listen: None,
        disable_upload: true,
        disable_local_service_discovery: true,
        peer_limit: Some(32),
        ..Default::default()
    };
    let session = Session::new_with_opts(stage.path().to_owned(), opts).await?;
    let result = async {
        let torrent = session
            .add_torrent(
                AddTorrent::from_bytes(data),
                Some(AddTorrentOptions {
                    only_files: Some(selected.clone()),
                    output_folder: Some(
                        stage.path().to_str().context("Ruta no válida")?.to_owned(),
                    ),
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("Torrent no disponible")?;
        let mut paused = false;
        loop {
            progress.check()?;
            let s = torrent.stats();
            if let Some(e) = s.error {
                bail!("{e}")
            }
            progress.set(s.progress_bytes, s.total_bytes);
            if s.finished {
                break;
            }
            let want = progress.paused.load(Ordering::Relaxed);
            if want != paused
                && !matches!(s.state, librqbit::TorrentStatsState::Initializing { .. })
            {
                if want {
                    session.pause(&torrent).await?
                } else {
                    session.unpause(&torrent).await?
                }
                paused = want;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    session.stop().await;
    drop(session);
    result?;
    // A piece can overlap a deselected file. Publish only verified selections.
    let publish = tempfile::tempdir_in(out)?;
    for (idx, path, len) in entries {
        if selected.contains(&idx) {
            progress.check()?;
            let source = stage.path().join(&path);
            let dest = publish.path().join(&path);
            ensure!(
                source.symlink_metadata()?.is_file() && source.metadata()?.len() == len,
                "Archivo incompleto"
            );
            std::fs::create_dir_all(dest.parent().context("Ruta no válida")?)?;
            std::fs::rename(source, dest)?;
        }
    }
    ensure!(!target.try_exists()?, "La carpeta ya existe");
    std::fs::rename(publish.path(), &target)?;
    Ok(target)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn local_transfer() -> Result<()> {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };
        // A loopback tracker and a single peer serving the five bytes "hello".
        let peer = TcpListener::bind("127.0.0.1:0").await?;
        let port = peer.local_addr()?.port();
        let tracker = TcpListener::bind("127.0.0.1:0").await?;
        let announce = format!("http://{}/announce", tracker.local_addr()?);
        let mut bytes = format!(
            "d8:announce{}:{}4:infod6:lengthi5e4:name5:a.txt12:piece lengthi16384e6:pieces20:",
            announce.len(),
            announce
        )
        .into_bytes();
        bytes.extend_from_slice(&[
            0xaa, 0xf4, 0xc6, 0x1d, 0xdc, 0xc5, 0xe8, 0xa2, 0xda, 0xbe, 0xde, 0x0f, 0x3b, 0x48,
            0x2c, 0xd9, 0xae, 0xa9, 0x43, 0x4d,
        ]);
        bytes.extend_from_slice(b"ee");
        tokio::spawn(async move {
            let mut answer = b"d8:intervali600e5:peers6:\x7f\0\0\x01".to_vec();
            answer.extend_from_slice(&port.to_be_bytes());
            answer.push(b'e');
            while let Ok((mut client, _)) = tracker.accept().await {
                let _ = client.read(&mut [0; 4096]).await;
                let _ = client
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                            answer.len()
                        )
                        .as_bytes(),
                    )
                    .await;
                let _ = client.write_all(&answer).await;
            }
        });
        tokio::spawn(async move {
            let (mut client, _) = peer.accept().await?;
            let mut handshake = [0; 68];
            client.read_exact(&mut handshake).await?;
            handshake[20..28].fill(0);
            handshake[48..].fill(b'X');
            client.write_all(&handshake).await?;
            client
                .write_all(&[0, 0, 0, 2, 5, 128, 0, 0, 0, 1, 1])
                .await?;
            loop {
                let len = client.read_u32().await?;
                if len == 0 {
                    continue;
                }
                let mut msg = vec![0; len as usize];
                client.read_exact(&mut msg).await?;
                if msg[0] == 6 {
                    client
                        .write_all(&[0, 0, 0, 14, 7, 0, 0, 0, 0, 0, 0, 0, 0])
                        .await?;
                    client.write_all(b"hello").await?;
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    break;
                }
            }
            Ok::<(), std::io::Error>(())
        });
        let root = tempfile::tempdir()?;
        let file = root.path().join("test.torrent");
        std::fs::write(&file, &bytes)?;
        let result = tokio::time::timeout(
            Duration::from_secs(20),
            download(
                &file,
                root.path(),
                "1",
                inspect(&file)?.1,
                &Progress::default(),
            ),
        )
        .await??;
        assert_eq!(std::fs::read(result.join("a.txt"))?, b"hello");
        Ok(())
    }
    #[test]
    fn offline() {
        let meta=b"d4:infod6:lengthi5e4:name5:a.txt12:piece lengthi16384e6:pieces20:12345678901234567890ee";
        let files = parse(meta).unwrap();
        assert_eq!(files[0].1, Path::new("a.txt"));
        assert_eq!(select("1,1", &files).unwrap(), [0]);
        for bad in ["0", "-1", "1,5", "abc"] {
            assert!(select(bad, &files).is_err())
        }
        assert!(parse(b"d4:infod6:lengthi5e4:name5:../xx12:piece lengthi16384e6:pieces20:12345678901234567890ee").is_err());
    }
}

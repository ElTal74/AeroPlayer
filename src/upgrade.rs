//! The app trusts only the release channel of its own repository. A digest
//! checks integrity, not the identity of the publisher (see RELEASE.md).
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde_json::Value;
use std::fs;
const REPO: &str = "ElTal74/AeroPlayer";
fn candidate(releases: &Value, current: &Version) -> Option<(Version, String)> {
    releases
        .as_array()?
        .iter()
        .filter_map(|r| {
            if r["draft"] != false {
                return None;
            }
            let v = Version::parse(r["tag_name"].as_str()?.strip_prefix('v')?).ok()?;
            if v <= *current
                || v.major != current.major
                || (!v.pre.is_empty()
                    && (current.pre.is_empty() || !v.pre.as_str().starts_with("alpha.")))
                || !v.build.is_empty()
            {
                return None;
            }
            let asset = r["assets"]
                .as_array()?
                .iter()
                .find(|a| a["name"] == "AERO-Player.exe")?;
            let hash = asset["digest"].as_str()?;
            let hex = hash.strip_prefix("sha256:")?;
            if hex.len() != 64 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            Some((v, hash.to_owned()))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
}
pub async fn check() -> Result<String> {
    use aero_player::tools::{fetch, verify};
    ensure!(
        super::shell::installed(),
        "Instala la aplicación para activar esta función."
    );
    let dir = tempfile::tempdir()?;
    let list = dir.path().join("releases.json");
    fetch(
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=20"),
        &list,
        4_000_000,
    )
    .await?;
    let data: Value = serde_json::from_slice(&fs::read(list)?)?;
    let version = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let Some((new, hash)) = candidate(&data, &version) else {
        return Ok("AERO Player está al día.".into());
    };
    let file = dir.path().join("download");
    let url = format!("https://github.com/{REPO}/releases/download/v{new}/AERO-Player.exe");
    fetch(&url, &file, 160_000_000).await?;
    tokio::task::spawn_blocking(move || -> Result<()> {
        verify(&file, &hash)?;
        let _dir = dir;
        ensure!(super::shell::installed(), "La instalación ha cambiado");
        self_replace::self_replace(file).context("No se pudo actualizar AERO Player")?;
        Ok(())
    })
    .await??;
    Ok(format!(
        "Versión {new} instalada. Se abrirá la próxima vez que inicies AERO."
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_newer_same_channel_only() {
        let release = |tag: &str, draft: bool, digest: String| serde_json::json!({"tag_name":tag,"draft":draft,"assets":[{"name":"AERO-Player.exe","digest":digest}]});
        let hash = format!("sha256:{}", "d".repeat(64));
        let list = Value::Array(vec![
            release("v2.0.0-alpha.10", false, hash.clone()),
            release("v2.0.0-alpha.99", true, hash.clone()),
            release("v3.0.0", false, hash.clone()),
            release("v2.3.0", false, String::new()),
        ]);
        assert_eq!(
            candidate(&list, &Version::parse("2.0.0-alpha.9").unwrap())
                .unwrap()
                .0
                .to_string(),
            "2.0.0-alpha.10"
        );
        assert!(candidate(&list, &Version::new(2, 0, 0)).is_none());
    }
}

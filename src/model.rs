use anyhow::{Context, Result};
use lofty::{
    file::{AudioFile, TaggedFileExt},
    tag::Accessor,
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub const SESSIONS: [(&str, &str); 6] = [
    ("Marea azul", "Ambient"),
    ("Rojo lento", "Downtempo"),
    ("Bosque de niebla", "Piano"),
    ("Geometría", "Minimal"),
    ("Último tren", "Synthwave"),
    ("Dunas", "Acústica"),
];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Audio,
    Video,
    Photo,
    Text,
    Book,
    Archive,
    Folder,
    #[default]
    Other,
}
impl Kind {
    pub fn from(p: &Path) -> Self {
        match ext(p).as_str() {
            "wav" | "flac" | "mp3" | "aac" | "m4a" | "oga" | "ogg" | "opus" | "aiff" | "aero" => {
                Self::Audio
            }
            "mp4" | "mkv" | "avi" | "mpeg" | "webm" | "m4v" | "mov" | "mpg" | "wmv" => Self::Video,
            "jpg" | "jpeg" | "jpe" | "png" | "webp" | "gif" | "bmp" | "ico" | "tif" | "tiff" => {
                Self::Photo
            }
            "txt" | "md" | "rs" | "toml" | "html" | "py" | "css" | "js" | "xml" | "yaml"
            | "json" | "log" | "ass" | "srt" | "lrc" | "ini" | "cpp" | "h" | "docx" | "odt"
            | "rtf" | "pptx" => Self::Text,
            "csv" | "xls" | "xlsx" | "ods" | "xlsb" => Self::Book,
            "zip" | "tar" | "gz" | "tgz" => Self::Archive,
            _ => Self::Other,
        }
    }
    pub fn media(self) -> bool {
        matches!(self, Self::Audio | Self::Video)
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Audio => "music",
            Self::Video => "film",
            Self::Photo => "photo",
            Self::Folder => "folder",
            Self::Archive => "zip",
            Self::Book => "table",
            _ => "file",
        }
    }
}
pub fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
pub fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!(
            "{}…",
            s.chars().take(n.saturating_sub(1)).collect::<String>()
        )
    } else {
        s.into()
    }
}
pub fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}
pub fn time(t: f32) -> String {
    let t = t as u32;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{}:{:02}", t / 60, t % 60)
    }
}
pub fn bytes(n: u64) -> String {
    let mut v = n as f64;
    for u in ["B", "KB", "MB", "GB", "TB"] {
        if v < 1024. || u == "TB" {
            return format!("{v:.1} {u}");
        }
        v /= 1024.;
    }
    String::new()
}
pub fn session(i: usize) -> PathBuf {
    PathBuf::from(format!("aero-sessions/{i}.aero"))
}
pub fn demo(p: &Path) -> Option<usize> {
    (0..SESSIONS.len()).find(|&i| p == session(i))
}
pub fn title(p: &Path) -> String {
    demo(p).map_or_else(
        || {
            p.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        },
        |i| SESSIONS[i].0.into(),
    )
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Item {
    pub path: PathBuf,
    pub kind: Kind,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f32,
    pub size: u64,
    pub modified: u64,
}
impl Item {
    pub fn read(p: &Path, metadata: bool) -> Self {
        let mut s = Self {
            kind: Kind::from(p),
            title: title(p),
            path: p.into(),
            ..Default::default()
        };
        if let Some(i) = demo(p) {
            s.artist = SESSIONS[i].1.into();
            s.album = "Sesiones AERO".into();
            s.duration = crate::audio::length(i);
            return s;
        }
        if let Ok(m) = p.metadata() {
            s.size = m.len();
            s.modified = m
                .modified()
                .ok()
                .and_then(|d| d.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |t| t.as_secs());
            if m.is_dir() {
                s.kind = Kind::Folder;
                s.title = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
            }
        }
        if metadata
            && s.kind == Kind::Audio
            && let Ok(f) = lofty::read_from_path(p)
        {
            s.duration = f.properties().duration().as_secs_f32();
            if let Some(tag) = f.primary_tag().or_else(|| f.first_tag()) {
                if let Some(t) = tag.title() {
                    s.title = t.into_owned()
                }
                s.artist = tag.artist().unwrap_or_default().into_owned();
                s.album = tag.album().unwrap_or_default().into_owned();
            }
        }
        s
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub skin: usize,
    pub variant: usize,
    pub accent: String,
    pub expanded: bool,
    pub motion: bool,
    pub volume: f32,
    pub history: bool,
    pub remember: bool,
    pub recent: Vec<PathBuf>,
    pub favorites: Vec<PathBuf>,
    pub resume: BTreeMap<PathBuf, f32>,
    pub folders: Vec<PathBuf>,
    pub lists: BTreeMap<String, Vec<PathBuf>>,
    pub destination: Option<PathBuf>,
    pub sessions: bool,
    pub stats: bool,
    pub logs: Vec<String>,
    pub tutorial: bool,
    pub visual: usize,
    pub opacity: f32,
    pub speed: f32,
    pub show_art: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            skin: 0,
            variant: 0,
            accent: String::new(),
            expanded: false,
            motion: true,
            volume: 0.55,
            history: true,
            remember: true,
            recent: vec![],
            favorites: vec![],
            folders: vec![],
            resume: BTreeMap::new(),
            lists: BTreeMap::new(),
            destination: None,
            sessions: true,
            stats: true,
            logs: vec![],
            tutorial: true,
            visual: 0,
            opacity: 0.82,
            speed: 1.,
            show_art: true,
        }
    }
}
impl Settings {
    pub fn visit(&mut self, p: &Path) {
        if self.history && demo(p).is_none() {
            self.recent.retain(|v| v != p);
            self.recent.insert(0, p.into());
            self.recent.truncate(200)
        }
    }
    pub fn load(root: &Path) -> Result<Self> {
        let file = root.join("settings.json");
        if !file.exists() {
            return Ok(Self::default());
        }
        let mut s: Self = serde_json::from_slice(&fs::read(file)?)?;
        s.skin = s.skin.min(2);
        s.volume = s.volume.clamp(0., 1.);
        s.speed = s.speed.clamp(0.5, 2.);
        Ok(s)
    }
    pub fn save(&self, root: &Path) -> Result<()> {
        fs::create_dir_all(root)?;
        let tmp = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer_pretty(tmp.as_file(), self)?;
        tmp.as_file().sync_all()?;
        tmp.persist(root.join("settings.json"))?;
        Ok(())
    }
}
pub fn data_root(review: bool) -> PathBuf {
    if review {
        return PathBuf::from(".review");
    }
    if let Some(p) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        && p.join("portable.flag").is_file()
    {
        return p.join("AeroPlayer-data");
    }
    directories::BaseDirs::new().map_or_else(
        || PathBuf::from("AeroPlayer-2-data"),
        |d| d.config_dir().join("AeroPlayer").join("v2"),
    )
}
pub fn library(
    root: &Path,
    folders: &[PathBuf],
    scan: bool,
    query: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Vec<Item>> {
    use rayon::prelude::*;
    fs::create_dir_all(root)?;
    let mut db = Connection::open(root.join("library.db"))?;
    db.busy_timeout(std::time::Duration::from_secs(8))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS items (path TEXT PRIMARY KEY, data TEXT NOT NULL);
        CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(title,artist,album,path,tokenize='unicode61 remove_diacritics 2');")?;
    if scan {
        let old = {
            let mut st = db.prepare("SELECT data FROM items")?;
            st.query_map([], |r| r.get::<_, String>(0))?
                .flatten()
                .filter_map(|s| serde_json::from_str::<Item>(&s).ok())
                .map(|i| (i.path.clone(), i))
                .collect::<BTreeMap<_, _>>()
        };
        let stopped = || cancel.load(std::sync::atomic::Ordering::Relaxed);
        let files = folders
            .iter()
            .flat_map(|p| walkdir::WalkDir::new(p).follow_links(false))
            .take_while(|_| !stopped())
            .flatten()
            .filter(|e| e.file_type().is_file() && Kind::from(e.path()).media())
            .map(|e| e.into_path())
            .collect::<std::collections::BTreeSet<_>>();
        let items: Vec<_> = files
            .par_iter()
            .filter_map(|p| {
                if stopped() {
                    return None;
                }
                let i = Item::read(p, false);
                if let Some(prev) = old.get(p)
                    && prev.modified == i.modified
                    && prev.size == i.size
                {
                    return Some(prev.clone());
                }
                Some(Item::read(p, true))
            })
            .collect();
        anyhow::ensure!(!stopped(), "Escaneo cancelado");
        let tx = db.transaction()?;
        tx.execute_batch("DELETE FROM items;DELETE FROM search;")?;
        for i in items {
            anyhow::ensure!(!stopped(), "Escaneo cancelado");
            let path = i.path.to_string_lossy();
            tx.execute(
                "INSERT INTO items VALUES (?1,?2)",
                params![path, serde_json::to_string(&i)?],
            )?;
            tx.execute(
                "INSERT INTO search VALUES (?1,?2,?3,?4)",
                params![i.title, i.artist, i.album, path],
            )?;
        }
        tx.commit()?;
    }
    let expr = query
        .split_whitespace()
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ");
    let mut st=db.prepare("SELECT data FROM items WHERE ?1='' OR path IN (SELECT path FROM search WHERE search MATCH ?1) ORDER BY path COLLATE NOCASE")?;
    let rows = st.query_map([expr], |r| r.get::<_, String>(0))?;
    rows.map(|s| serde_json::from_str(&s?).context("Ficha de biblioteca dañada"))
        .collect()
}
pub fn list_dir(dir: &Path) -> Result<Vec<Item>> {
    let mut v: Vec<_> = fs::read_dir(dir)?
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| Item::read(&e.path(), false))
        .collect();
    v.sort_by_cached_key(|i| (i.kind != Kind::Folder, fold(&i.title)));
    Ok(v)
}

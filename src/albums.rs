use super::*;
use lofty::{file::TaggedFileExt, picture::PictureType};
use std::collections::{BTreeMap, HashMap};

const PER_PAGE: usize = 30;
impl App {
    pub fn rebuild_albums(&mut self) -> Work {
        self.albums = Shelf::build(&self.library);
        self.albums.filter(&self.library, &self.query);
        if self.review && std::env::args_os().any(|a| a == "--album-open") {
            self.albums.selected = self.albums.visible().first().copied();
        }
        self.albums.load(&self.library)
    }
}

#[derive(Default)]
pub struct Album {
    pub title: String,
    pub artist: String,
    pub tracks: Vec<usize>,
}
#[derive(Default)]
pub struct Shelf {
    pub albums: Vec<Album>,
    pub matches: Vec<usize>,
    pub selected: Option<usize>,
    pub page: usize,
    pub art: HashMap<usize, Option<Handle>>,
    batch: Arc<()>,
}
impl Shelf {
    pub fn build(items: &[Item]) -> Self {
        let mut groups = BTreeMap::new();
        for (index, t) in items
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == Kind::Audio)
        {
            let artist = if t.album_artist.trim().is_empty() {
                t.artist.trim()
            } else {
                t.album_artist.trim()
            };
            let dir = t.path.parent().unwrap_or(Path::new(""));
            let title = t.album.trim();
            let key = if title.is_empty() {
                (String::new(), dir.to_string_lossy().into_owned())
            } else {
                (title.to_lowercase(), artist.to_lowercase())
            };
            let album = groups.entry(key).or_insert_with(|| Album {
                title: if title.is_empty() {
                    dir.file_name()
                        .and_then(|v| v.to_str())
                        .unwrap_or("Sin álbum")
                        .to_owned()
                } else {
                    title.to_owned()
                },
                artist: artist.to_owned(),
                tracks: vec![],
            });
            if title.is_empty() && album.artist != artist {
                album.artist = "Varios artistas".to_owned()
            }
            album.tracks.push(index);
        }
        let mut albums = groups.into_values().collect::<Vec<_>>();
        for album in &mut albums {
            if album.artist.is_empty() {
                album.artist = "Artista desconocido".into()
            }
            album.tracks.sort_by_cached_key(|&idx| {
                let t = &items[idx];
                let number = t
                    .path
                    .file_stem()
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok());
                (
                    t.disc.unwrap_or(1),
                    t.track.or(number).unwrap_or(u32::MAX),
                    t.path.clone(),
                )
            });
        }
        albums.sort_by_cached_key(|a| (fold(&a.title), fold(&a.artist)));
        Self {
            albums,
            ..Self::default()
        }
    }
    pub fn filter(&mut self, items: &[Item], query: &str) {
        let q = fold(query.trim());
        self.matches = self
            .albums
            .iter()
            .enumerate()
            .filter_map(|(id, a)| {
                (q.is_empty()
                    || fold(&a.title).contains(&q)
                    || fold(&a.artist).contains(&q)
                    || a.tracks.iter().any(|&n| {
                        let t = &items[n];
                        fold(&t.title).contains(&q)
                            || fold(&t.artist).contains(&q)
                            || fold(&t.path.to_string_lossy()).contains(&q)
                    }))
                .then_some(id)
            })
            .collect();
        self.page = 0;
        self.selected = None;
    }
    pub fn pages(&self) -> usize {
        self.matches.len().div_ceil(PER_PAGE)
    }
    pub fn visible(&self) -> &[usize] {
        let start = (self.page * PER_PAGE).min(self.matches.len());
        &self.matches[start..(start + PER_PAGE).min(self.matches.len())]
    }
    pub fn load(&mut self, items: &[Item]) -> Work {
        self.batch = Arc::new(());
        let visible = self.visible().to_vec();
        self.art.retain(|n, _| visible.contains(n));
        self.next(items)
    }
    fn next(&self, items: &[Item]) -> Work {
        let Some(&id) = self.visible().iter().find(|id| !self.art.contains_key(id)) else {
            return Task::none();
        };
        let group = &self.albums[id];
        let folder = items[group.tracks[0]].path.parent().map(Path::to_owned);
        let tracks = group
            .tracks
            .iter()
            .map(|&idx| &items[idx])
            .filter(|t| t.embedded != Some(false))
            .take(4)
            .map(|t| t.path.clone())
            .collect::<Vec<_>>();
        let key = self.batch.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || cover(&tracks, folder.as_deref()))
                    .await
                    .ok()
                    .flatten()
            },
            move |handle| Msg::AlbumArt(key.clone(), id, handle),
        )
    }
    pub fn finish(
        &mut self,
        key: Arc<()>,
        id: usize,
        handle: Option<Handle>,
        items: &[Item],
    ) -> Work {
        if !Arc::ptr_eq(&self.batch, &key) {
            return Task::none();
        }
        self.art.insert(id, handle);
        self.next(items)
    }
}

fn thumbnail(data: &[u8]) -> Option<Handle> {
    if data.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let im = reader.decode().ok()?.thumbnail(264, 264).into_rgba8();
    Some(Handle::from_rgba(im.width(), im.height(), im.into_raw()))
}
fn cover(tracks: &[PathBuf], folder: Option<&Path>) -> Option<Handle> {
    for path in tracks {
        if let Ok(file) = lofty::read_from_path(path) {
            for tag in file.tags() {
                let pictures = tag.pictures();
                if let Some(pic) = pictures
                    .iter()
                    .find(|p| p.pic_type() == PictureType::CoverFront)
                    .or_else(|| pictures.first())
                    && let Some(im) = thumbnail(pic.data())
                {
                    return Some(im);
                }
            }
        }
    }
    let dir = folder?;
    for stem in [
        "cover", "folder", "front", "album", "Cover", "Folder", "Front",
    ] {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            let path = dir.join(format!("{stem}.{ext}"));
            if path
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 16 * 1024 * 1024)
                && let Ok(data) = std::fs::read(path)
                && let Some(im) = thumbnail(&data)
            {
                return Some(im);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(path: &str, album: &str, artist: &str, num: u32) -> Item {
        Item {
            kind: Kind::Audio,
            path: path.into(),
            title: title(Path::new(path)),
            album: album.into(),
            artist: artist.into(),
            track: Some(num),
            ..Default::default()
        }
    }
    #[test]
    fn one_tile_per_album_and_artist_with_full_tracks_after_search() {
        let mut songs = vec![
            track("a/Ambar.mp3", "Mar", "Ana", 2),
            track("a/Café.mp3", "MAR ", "Ana", 1),
            track("b/Otro.mp3", "Mar", "Luis", 1),
            track("a/Sol.mp3", "Mar", "Guest", 1),
        ];
        songs[3].album_artist = "Ana".into();
        songs[3].disc = Some(2);
        let mut shelf = Shelf::build(&songs);
        assert_eq!(shelf.albums.len(), 2);
        shelf.filter(&songs, "cafe");
        assert_eq!(shelf.matches, vec![0]);
        assert_eq!(shelf.albums[0].tracks, vec![1, 0, 3]);
    }
    #[test]
    fn missing_tags_use_directory_and_avoid_mixing_video() {
        let mut items = vec![
            track("one/1.mp3", "", "Ana", 1),
            track("one/2.mp3", "", "Ben", 2),
            track("two/1.mp3", "", "Ana", 1),
            Item::default(),
        ];
        items[3].kind = Kind::Video;
        let s = Shelf::build(&items);
        assert_eq!(s.albums.len(), 2);
        assert_eq!(s.albums[0].artist, "Varios artistas");
        assert_eq!(s.albums[0].tracks.len(), 2);
    }
    #[test]
    fn unreadable_cover_falls_back_to_folder() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("cover.jpg"), b"broken").unwrap();
        image::RgbImage::new(32, 32)
            .save(d.path().join("folder.png"))
            .unwrap();
        assert!(cover(&[], Some(d.path())).is_some());
    }
}

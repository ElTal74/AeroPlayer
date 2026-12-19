use super::*;
use lofty::{file::TaggedFileExt, picture::PictureType};
use std::collections::{BTreeMap, HashMap};

const PER_PAGE: usize = 30;
#[derive(Clone, Debug)]
pub enum Action {
    Menu(usize),
    Edit,
    Title(String),
    Artist(String),
    Pick,
    Picked(Arc<()>, Result<Option<PathBuf>, String>),
    Clear,
    Save,
    Cancel,
    Hide,
    Reset,
    Hidden,
    Play,
}
impl From<Action> for Msg {
    fn from(a: Action) -> Self {
        Msg::AlbumAction(a)
    }
}
pub struct Dialog {
    pub id: usize,
    pub draft: AlbumEdit,
    pub editing: bool,
    pub error: String,
    token: Arc<()>,
}
fn import_cover(path: &Path, root: &Path) -> anyhow::Result<PathBuf> {
    use sha2::{Digest, Sha256};
    anyhow::ensure!(
        path.metadata()?.len() <= 16 * 1024 * 1024,
        "La imagen supera 16 MB"
    );
    let data = std::fs::read(path)?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(&data)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode()?.thumbnail(720, 720);
    let dir = root.join("album-covers");
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(format!("{:x}.png", Sha256::digest(&data)));
    if !target.exists() {
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        img.write_to(tmp.as_file_mut(), image::ImageFormat::Png)?;
        tmp.persist(&target)?;
    }
    Ok(target)
}
impl App {
    pub fn album_action(&mut self, action: Action) -> Work {
        use Action::*;
        if self.page != Library || self.tab != 3 {
            return Task::none();
        }
        match action {
            Menu(id) => {
                if let Some(a) = self.albums.albums.get(id) {
                    self.albums.dialog = Some(Dialog {
                        id,
                        draft: AlbumEdit {
                            visibility_only: false,
                            title: a.title.clone(),
                            artist: a.artist.clone(),
                            cover: a.cover.clone(),
                            hidden: self.albums.hidden,
                        },
                        editing: false,
                        error: String::new(),
                        token: Arc::new(()),
                    })
                }
                return Task::none();
            }
            Hidden => {
                self.query.clear();
                self.albums.hidden = !self.albums.hidden;
                return self.rebuild_albums();
            }
            _ => {}
        }
        let Some(d) = self.albums.dialog.as_mut() else {
            return Task::none();
        };
        let id = d.id;
        match action {
            Edit => d.editing = true,
            Title(t) => d.draft.title = t,
            Artist(t) => d.draft.artist = t,
            Clear => d.draft.cover = None,
            Pick => {
                let root = self.root.clone();
                let token = d.token.clone();
                return Task::perform(
                    async move {
                        let Some(f) = rfd::AsyncFileDialog::new()
                            .add_filter("Imagen", &["jpg", "jpeg", "png", "webp", "bmp"])
                            .pick_file()
                            .await
                        else {
                            return Ok(None);
                        };
                        tokio::task::spawn_blocking(move || import_cover(f.path(), &root))
                            .await
                            .map_err(|e| e.to_string())?
                            .map(Some)
                            .map_err(|e| e.to_string())
                    },
                    move |r| Picked(token.clone(), r).into(),
                );
            }
            Picked(token, r) if Arc::ptr_eq(&token, &d.token) => match r {
                Ok(Some(p)) => {
                    d.draft.cover = Some(p);
                    d.error.clear()
                }
                Err(e) => d.error = e,
                _ => {}
            },
            Cancel => self.albums.dialog = None,
            Play => {
                self.albums.dialog = None;
                self.albums.selected = Some(id);
                return self.update(Msg::AlbumPlay(0));
            }
            Save | Hide | Reset => {
                let a = &self.albums.albums[id];
                let key = a.key.clone();
                let mut draft = d.draft.clone();
                if matches!(action, Hide) {
                    draft.hidden = !draft.hidden;
                    draft.visibility_only = self
                        .prefs
                        .album_edits
                        .get(&key)
                        .is_none_or(|v| v.visibility_only)
                }
                draft.title = draft.title.trim().to_owned();
                draft.artist = draft.artist.trim().to_owned();
                if draft.title.is_empty() {
                    d.error = "Escribe el nombre del álbum".into();
                    return Task::none();
                }
                if draft.artist.is_empty() {
                    draft.artist = "Artista desconocido".into()
                }
                let mut next = self.prefs.clone();
                if matches!(action, Reset) || (draft.visibility_only && !draft.hidden) {
                    next.album_edits.remove(&key);
                } else {
                    next.album_edits.insert(key, draft);
                }
                if !self.review
                    && let Err(e) = next.save(&self.root)
                {
                    d.error = e.to_string();
                    return Task::none();
                }
                self.prefs = next;
                self.albums.dialog = None;
                if self.albums.hidden && !self.prefs.album_edits.values().any(|e| e.hidden) {
                    self.albums.hidden = false
                }
                return self.rebuild_albums();
            }
            _ => {}
        }
        Task::none()
    }
    pub fn playback_edit(&self) -> Option<&AlbumEdit> {
        self.album_edit(self.current.as_ref()?)
    }
    pub fn album_edit(&self, t: &Item) -> Option<&AlbumEdit> {
        if t.kind != Kind::Audio || self.prefs.album_edits.is_empty() {
            return None;
        }
        self.prefs
            .album_edits
            .get(&t.album_key())
            .filter(|e| !e.visibility_only)
    }
    pub fn playback_art(&self) -> Option<Handle> {
        self.playback_edit()
            .and_then(|e| e.cover.as_ref())
            .map(Handle::from_path)
            .or_else(|| self.art.clone())
    }
}

impl App {
    pub fn rebuild_albums(&mut self) -> Work {
        let hidden = self.albums.hidden;
        self.albums = Shelf::build(&self.library);
        self.albums.hidden = hidden;
        self.albums.albums.retain_mut(|a| {
            if let Some(edit) = self.prefs.album_edits.get(&a.key) {
                if !edit.visibility_only {
                    a.title.clone_from(&edit.title);
                    a.artist.clone_from(&edit.artist);
                    a.cover.clone_from(&edit.cover);
                }
                return edit.hidden == hidden;
            }
            !hidden
        });
        if !self.prefs.album_edits.is_empty() {
            self.albums
                .albums
                .sort_by_cached_key(|a| (fold(&a.title), fold(&a.artist)));
        }
        self.albums.filter(&self.library, &self.query);
        if self.review && std::env::args_os().any(|a| a == "--album-open") {
            self.albums.selected = self.albums.visible().first().copied();
        }
        if self.review && std::env::args_os().any(|a| a == "--album-menu" || a == "--album-edit") {
            let _ = self.album_action(Action::Menu(0));
            if std::env::args_os().any(|a| a == "--album-edit") {
                let _ = self.album_action(Action::Edit);
            }
        }
        self.albums.load(&self.library)
    }
}

#[derive(Default)]
pub struct Album {
    pub key: String,
    pub cover: Option<PathBuf>,
    pub title: String,
    pub artist: String,
    pub tracks: Vec<usize>,
}
#[derive(Default)]
pub struct Shelf {
    pub hidden: bool,
    pub dialog: Option<Dialog>,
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
                key: t.album_key(),
                cover: None,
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
        let custom = group.cover.clone();
        let folder = items[group.tracks[0]].path.parent().map(Path::to_owned);
        let sidecars = group
            .tracks
            .iter()
            .take(4)
            .map(|&n| cover_path(&items[n].path))
            .collect::<Vec<_>>();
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
                tokio::task::spawn_blocking(move || {
                    custom
                        .as_deref()
                        .and_then(file_cover)
                        .or_else(|| sidecars.iter().find_map(|p| file_cover(p)))
                        .or_else(|| cover(&tracks, folder.as_deref()))
                })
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

fn file_cover(path: &Path) -> Option<Handle> {
    if path.metadata().ok()?.len() > 16 * 1024 * 1024 {
        return None;
    }
    thumbnail(&std::fs::read(path).ok()?)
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
    #[test]
    fn album_right_click_edit_and_restore() {
        use iced_runtime::{
            core::{Event, Point, clipboard, mouse},
            user_interface::{Cache, UserInterface},
        };
        let temp = tempfile::tempdir().unwrap();
        let (mut app, _) = App::new();
        app.root = temp.path().to_owned();
        app.prefs = model::Settings::default();
        app.prefs.tutorial = false;
        app.page = Library;
        app.tab = 3;
        app.library = vec![track("music/1.mp3", "Mar", "Ana", 1)];
        let _ = app.rebuild_albums();
        let mut ren =
            iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(FONT, iced::Pixels(16.)));
        let mut ui = UserInterface::build(app.view(), app.size, Cache::new(), &mut ren);
        let pos = Point::new(184., 357.);
        let mut msgs = vec![];
        let _ = ui.update(
            &[
                Event::Mouse(mouse::Event::CursorMoved { position: pos }),
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
            ],
            mouse::Cursor::Available(pos),
            &mut ren,
            &mut clipboard::Null,
            &mut msgs,
        );
        drop(ui);
        for msg in msgs {
            let _ = app.update(msg);
        }
        assert!(app.albums.dialog.is_some());
        let _ = app.album_action(Action::Edit);
        let _ = app.album_action(Action::Title("Nube".into()));
        let _ = app.album_action(Action::Artist("Luna".into()));
        let photo = temp.path().join("photo.png");
        image::RgbImage::new(32, 32).save(&photo).unwrap();
        let cover = import_cover(&photo, temp.path()).unwrap();
        let token = app.albums.dialog.as_ref().unwrap().token.clone();
        let _ = app.album_action(Action::Picked(token, Ok(Some(cover))));
        let _ = app.album_action(Action::Save);
        app.prefs = model::Settings::load(temp.path()).unwrap();
        let _ = app.rebuild_albums();
        let a = &app.albums.albums[0];
        assert_eq!(a.title, "Nube");
        assert_eq!(a.artist, "Luna");
        assert!(a.cover.as_deref().and_then(file_cover).is_some());
        for a in [Action::Menu(0), Action::Hide] {
            let _ = app.album_action(a);
        }
        assert!(app.albums.albums.is_empty());
        for a in [
            Action::Hidden,
            Action::Menu(0),
            Action::Hide,
            Action::Menu(0),
            Action::Reset,
        ] {
            let _ = app.album_action(a);
        }
        assert_eq!(app.albums.albums[0].title, "Mar");
        for a in [Action::Menu(0), Action::Hide, Action::Hidden] {
            let _ = app.album_action(a);
        }
        assert!(app.album_edit(&app.library[0]).is_none());
        assert!(app.albums.hidden);
        for a in [Action::Menu(0), Action::Hide] {
            let _ = app.album_action(a);
        }
        assert!(app.prefs.album_edits.is_empty());
        assert_eq!(app.library.len(), 1);
    }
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

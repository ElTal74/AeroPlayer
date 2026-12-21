use super::*;
use std::collections::BTreeSet;
use std::sync::atomic::AtomicUsize;
use std::time::SystemTime;
#[cfg(windows)]
mod bin;
mod cleanup;
#[cfg(windows)]
mod ntfs;
#[cfg(test)]
mod tests;
mod view;

const PAGE: usize = 36;
#[cfg(windows)]
fn unix_time(ticks: u64) -> i64 {
    (ticks / 10_000_000) as i64 - 11_644_473_600
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Key {
    #[cfg(windows)]
    Bin(std::ffi::OsString, u64),
    #[cfg(windows)]
    Disk(char, i64, u64, [u8; 32]),
    Cache(cleanup::Group, SystemTime, Option<SystemTime>),
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct Entry {
    key: Key,
    path: PathBuf,
    size: u64,
    stamp: i64,
}
#[derive(Debug, Default, Clone)]
pub(super) struct Batch {
    rows: Vec<Entry>,
    skipped: usize,
    partial: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Memory {
    before: u64,
    now: u64,
    total: u64,
    available: u64,
    trim: bool,
}
#[derive(Default)]
struct Job {
    cancel: AtomicBool,
    progress: AtomicUsize,
}
impl Job {
    fn stopped(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    fn count(&self, n: usize) {
        self.progress.store(n, Ordering::Relaxed)
    }
}
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub(super) enum Source {
    #[default]
    Bin,
    Disk,
    Caches,
}
#[derive(Debug, Clone)]
pub(super) enum Command {
    Scan,
    Restore(Option<PathBuf>),
    Purge,
    Clean,
    Memory(bool),
}
#[derive(Debug, Clone)]
pub(super) enum Outcome {
    List(Batch),
    Changes(usize, usize),
    Ram(Memory),
}
#[derive(Debug, Clone)]
pub(super) enum Action {
    Source(Source),
    Drive(String),
    Days(u64),
    Query(String),
    Sort,
    Page(usize),
    Select(usize),
    SelectPage,
    SelectGroup(usize),
    Clear,
    Run(Command),
    Browse,
    Folder(Option<PathBuf>),
    Confirm,
    Cancel,
    Forget,
    Done(Result<Arc<Outcome>, String>),
}
impl From<Action> for Msg {
    fn from(a: Action) -> Self {
        Self::Care(a)
    }
}
#[derive(Default)]
struct Report {
    batch: Option<Batch>,
    visible: Vec<usize>,
    total: u64,
    selection_bytes: u64,
    groups: Vec<(cleanup::Group, u64, Vec<usize>)>,
    chosen: BTreeSet<usize>,
    query: String,
    sort: usize,
    page: usize,
    notice: String,
}
impl Report {
    fn filter(&mut self) {
        self.chosen.clear();
        self.page = 0;
        self.visible.clear();
        let Some(batch) = &self.batch else { return };
        let q = self.query.to_lowercase();
        self.visible.extend(
            batch
                .rows
                .iter()
                .enumerate()
                .filter(|(_, r)| {
                    q.is_empty() || r.path.to_string_lossy().to_lowercase().contains(&q)
                })
                .map(|(i, _)| i),
        );
        self.groups.clear();
        self.total = 0;
        for &idx in &self.visible {
            let item = &batch.rows[idx];
            self.total = self.total.saturating_add(item.size);
            #[cfg(not(windows))]
            let Key::Cache(g, ..) = item.key;
            #[cfg(windows)]
            let g = match item.key {
                Key::Cache(g, ..) => g,
                #[cfg(windows)]
                _ => continue,
            };
            let pos = self
                .groups
                .iter()
                .position(|v| v.0 == g)
                .unwrap_or_else(|| {
                    self.groups.push((g, 0, vec![]));
                    self.groups.len() - 1
                });
            let (_, size, indices) = &mut self.groups[pos];
            *size = size.saturating_add(item.size);
            indices.push(idx);
        }
        self.order();
    }
    fn order(&mut self) {
        self.page = 0;
        let Some(rows) = self.batch.as_ref().map(|b| &b.rows) else {
            return;
        };
        self.visible.sort_unstable_by(|&a, &b| {
            match self.sort {
                1 => rows[a].stamp.cmp(&rows[b].stamp),
                2 => rows[b].size.cmp(&rows[a].size),
                _ => rows[b].stamp.cmp(&rows[a].stamp),
            }
            .then_with(|| a.cmp(&b))
        });
    }
    fn current(&self) -> &[usize] {
        let start = (self.page * PAGE).min(self.visible.len());
        &self.visible[start..(start + PAGE).min(self.visible.len())]
    }
    fn selected(&self) -> impl Iterator<Item = &Entry> {
        self.chosen
            .iter()
            .filter_map(|&i| self.batch.as_ref()?.rows.get(i))
    }
    fn size(&self) -> u64 {
        self.selected()
            .fold(0u64, |sum, e| sum.saturating_add(e.size))
    }
}
struct Running {
    job: Arc<Job>,
    source: Source,
    command: Command,
}
pub(super) struct State {
    reports: [Report; 3],
    source: Source,
    drive: String,
    days: u64,
    ram: Option<Memory>,
    active: Option<Running>,
    confirm: Option<(Source, Command)>,
    choosing: Option<Source>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            reports: Default::default(),
            source: Source::Bin,
            drive: "C:".into(),
            days: 30,
            ram: None,
            active: None,
            confirm: None,
            choosing: None,
        }
    }
}
impl State {
    pub(super) fn confirming(&self) -> bool {
        self.confirm.is_some()
    }
    pub(super) fn running(&self) -> bool {
        self.active.is_some()
    }
    fn source(&self, page: Page) -> Source {
        if page == Clean {
            Source::Caches
        } else {
            self.source
        }
    }
    fn letter(&self) -> Option<char> {
        let s = self.drive.trim().trim_end_matches(['\\', ':']);
        (s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic())
            .then(|| (s.as_bytes()[0] as char).to_ascii_uppercase())
    }
    fn finish(&mut self, result: Result<Arc<Outcome>, String>, en: bool) {
        let Some(active) = self.active.take() else {
            return;
        };
        let report = &mut self.reports[active.source as usize];
        let stopped = active.job.stopped();
        let mut msg = if en { "Cancelled" } else { "Cancelado" }.to_owned();
        match result.map(Arc::unwrap_or_clone) {
            Ok(Outcome::List(batch)) => {
                report.batch = Some(batch);
                report.filter();
                if !stopped {
                    msg.clear()
                }
            }
            Ok(Outcome::Changes(done, n)) => {
                msg = if en {
                    format!("Completed {done} of {n}.")
                } else {
                    format!("Completados {done} de {n}.")
                };
                if done < n {
                    msg.push_str(if en{" Skipped cancelled, busy, changed, existing or unavailable files."}
                        else{" Se omitieron archivos cancelados, en uso, modificados, ya existentes o no recuperables."});
                }
                if active.source == Source::Disk {
                    report.selection_bytes = 0;
                    report.chosen.clear()
                } else {
                    *report = Default::default()
                }
            }
            Ok(Outcome::Ram(m)) => {
                self.ram = Some(m);
                return;
            }
            Err(err) => {
                msg = if active.source == Source::Disk
                    && matches!(active.command, Command::Restore(_))
                {
                    if en{"Check the source and choose a writable destination on another drive."}else{"Comprueba el origen y elige una carpeta con permiso de escritura en otra unidad."}.to_owned()
                } else if active.source == Source::Disk && matches!(active.command, Command::Scan) {
                    if en{"Cannot read this volume. Run AERO as administrator and choose a local NTFS drive."}
                    else{"No se pudo leer la unidad. Abre AERO como administrador y elige una unidad NTFS local."}.to_owned()
                } else {
                    short(&err, 180)
                };
            }
        }
        report.notice = msg;
    }
}

fn perform(
    source: Source,
    cmd: Command,
    rows: Vec<Entry>,
    drive: Option<char>,
    days: u64,
    job: Arc<Job>,
) -> anyhow::Result<Outcome> {
    let total = rows.len();
    #[cfg(not(windows))]
    let _ = drive;
    let done = match (source, cmd) {
        (Source::Caches, Command::Memory(trim)) => return cleanup::memory(trim).map(Outcome::Ram),
        (Source::Caches, Command::Scan) => return Ok(Outcome::List(cleanup::scan(days, &job))),
        (Source::Caches, Command::Clean) => cleanup::remove(&rows, &job),
        #[cfg(windows)]
        (Source::Bin, Command::Scan) => return bin::scan(job).map(Outcome::List),
        #[cfg(windows)]
        (Source::Bin, c @ (Command::Purge | Command::Restore(_))) => bin::apply(rows, c, job)?,
        #[cfg(windows)]
        (Source::Disk, Command::Scan) => {
            return ntfs::scan(drive.ok_or_else(|| anyhow::anyhow!("NTFS"))?, &job)
                .map(Outcome::List);
        }
        #[cfg(windows)]
        (Source::Disk, Command::Restore(Some(dir))) => ntfs::recover(&rows, &dir, &job)?,
        _ => anyhow::bail!("Windows NTFS"),
    };
    Ok(Outcome::Changes(done, total))
}
impl App {
    pub(super) fn care_update(&mut self, a: Action) -> Work {
        use Action::*;
        let en = self.prefs.english;
        let state = &mut self.care;
        let source = state.source(self.page);
        if let Done(result) = a {
            state.finish(result, en);
            return Task::none();
        }
        if let Cancel = a {
            state.confirm = None;
            if let Some(active) = &state.active {
                active.job.cancel.store(true, Ordering::Relaxed)
            }
            return Task::none();
        }
        if let Folder(dir) = a {
            if state.choosing.take() == Some(source)
                && matches!(self.page, Recover | Clean)
                && let Some(dir) = dir
            {
                return self.care_update(Run(Command::Restore(Some(dir))));
            }
            return Task::none();
        }
        if !matches!(self.page, Recover | Clean) || state.running() || state.choosing.is_some() {
            return Task::none();
        }
        let letter = state.letter();
        let report = &mut state.reports[source as usize];
        let command = match a {
            Source(s) if self.page == Recover && s != self::Source::Caches => {
                state.source = s;
                state.confirm = None;
                None
            }
            Drive(s) => {
                state.drive = s.chars().take(3).collect();
                *report = Default::default();
                None
            }
            Days(d) if [7, 30, 90].contains(&d) => {
                state.days = d;
                *report = Default::default();
                None
            }
            Query(s) => {
                report.query = s;
                report.filter();
                None
            }
            Sort => {
                report.sort = (report.sort + 1) % 3;
                report.order();
                None
            }
            Page(p) => {
                report.page = p.min(report.visible.len().saturating_sub(1) / PAGE);
                None
            }
            Select(n) if report.current().contains(&n) => {
                if !report.chosen.remove(&n) {
                    report.chosen.insert(n);
                }
                None
            }
            SelectGroup(n) => {
                if let Some((_, _, indices)) = report.groups.get(n) {
                    if indices.iter().all(|i| report.chosen.contains(i)) {
                        for i in indices {
                            report.chosen.remove(i);
                        }
                    } else {
                        report.chosen.extend(indices)
                    }
                }
                None
            }
            SelectPage => {
                let page = report.current().to_vec();
                if page.iter().all(|n| report.chosen.contains(n)) {
                    for n in page {
                        report.chosen.remove(&n);
                    }
                } else {
                    report.chosen.extend(page)
                }
                None
            }
            Clear => {
                report.chosen.clear();
                None
            }
            Forget => {
                *report = Default::default();
                None
            }
            Browse if !report.chosen.is_empty() => {
                state.choosing = Some(source);
                return Task::perform(
                    async { rfd::AsyncFileDialog::new().pick_folder().await },
                    |f| Folder(f.map(|p| p.path().to_owned())).into(),
                );
            }
            Run(c @ (Command::Scan | Command::Memory(_))) => Some(c),
            Run(c) if !report.chosen.is_empty() => {
                state.confirm = Some((source, c));
                return Task::none();
            }
            Confirm => state
                .confirm
                .take()
                .filter(|(s, _)| *s == source && !report.chosen.is_empty())
                .map(|(_, c)| c),
            _ => None,
        };
        report.selection_bytes = report.size();
        state.confirm = None;
        let Some(cmd) = command else {
            return Task::none();
        };
        if source == self::Source::Disk && letter.is_none() {
            report.notice = if en {
                "Enter a drive letter."
            } else {
                "Indica la letra de la unidad."
            }
            .into();
            return Task::none();
        }
        if matches!(cmd, Command::Memory(true)) {
            self.hero.take();
            self.covers = Default::default();
            self.queue.shrink_to_fit();
            self.library.shrink_to_fit();
            self.files.shrink_to_fit();
        }
        let rows = if matches!(cmd, Command::Scan | Command::Memory(_)) {
            vec![]
        } else {
            report.selected().cloned().collect()
        };
        if matches!(cmd, Command::Scan) {
            *report = Default::default()
        }
        let job = Arc::new(Job::default());
        let days = state.days;
        state.active = Some(Running {
            job: job.clone(),
            source,
            command: cmd.clone(),
        });
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || perform(source, cmd, rows, letter, days, job))
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map(Arc::new).map_err(|e| e.to_string()))
            },
            |r| Done(r).into(),
        )
    }
}

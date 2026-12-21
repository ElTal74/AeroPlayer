use super::*;
use std::fs;
use std::time::SystemTime;

const DAY: u64 = 86400;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Group {
    #[cfg(any(windows, test))]
    Temp,
    #[cfg(windows)]
    Shaders,
    #[cfg(windows)]
    Dumps,
    #[cfg(windows)]
    Edge,
    #[cfg(windows)]
    Chrome,
    #[cfg(not(windows))]
    Thumbnails,
}
impl Group {
    pub(super) fn label(self, en: bool) -> &'static str {
        match self {
            #[cfg(any(windows, test))]
            Self::Temp => {
                if en {
                    "Temporary files"
                } else {
                    "Temporales"
                }
            }
            #[cfg(windows)]
            Self::Shaders => "DirectX",
            #[cfg(windows)]
            Self::Dumps => {
                if en {
                    "Crash dumps"
                } else {
                    "Informes de errores"
                }
            }
            #[cfg(windows)]
            Self::Edge => "Microsoft Edge",
            #[cfg(windows)]
            Self::Chrome => "Google Chrome",
            #[cfg(not(windows))]
            Self::Thumbnails => {
                if en {
                    "Thumbnails"
                } else {
                    "Miniaturas"
                }
            }
        }
    }
    fn accepts(self, path: &Path) -> bool {
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        match self {
            #[cfg(any(windows, test))]
            Self::Temp => matches!(ext.as_str(), "tmp" | "temp" | "etl" | "log" | "dmp"),
            #[cfg(windows)]
            Self::Dumps => ext == "dmp",
            #[cfg(windows)]
            Self::Edge | Self::Chrome | Self::Shaders => true,
            #[cfg(not(windows))]
            Self::Thumbnails => ext == "png",
        }
    }
}

fn roots() -> Vec<(Group, PathBuf)> {
    let Some(base) = directories::BaseDirs::new() else {
        return vec![];
    };
    #[cfg(windows)]
    let list = [
        (Group::Temp, "Temp"),
        (Group::Shaders, "D3DSCache"),
        (Group::Dumps, "CrashDumps"),
        (
            Group::Edge,
            r"Microsoft\Edge\User Data\Default\Cache\Cache_Data",
        ),
        (
            Group::Chrome,
            r"Google\Chrome\User Data\Default\Cache\Cache_Data",
        ),
    ]
    .map(|(g, path)| (g, base.data_local_dir().join(path)));
    #[cfg(not(windows))]
    let list = ["normal", "large", "x-large", "xx-large"].map(|s| {
        (
            Group::Thumbnails,
            base.cache_dir().join("thumbnails").join(s),
        )
    });
    list.into()
}

fn link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reparse points, offline files and placeholders are never candidates.
        meta.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) != 0
    }
    #[cfg(not(windows))]
    {
        meta.is_symlink()
    }
}
fn safe_tree(dir: &Path) -> bool {
    dir.is_absolute()
        && dir
            .ancestors()
            .all(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !link(&m)))
}

pub(super) fn scan(days: u64, job: &Job) -> Batch {
    scan_roots(
        &roots(),
        SystemTime::now() - Duration::from_secs(DAY * days.max(7)),
        job,
    )
}
fn scan_roots(roots: &[(Group, PathBuf)], before: SystemTime, job: &Job) -> Batch {
    let mut result = Batch::default();
    let mut visited = 0usize;
    for (group, root) in roots {
        if !safe_tree(root) {
            continue;
        }
        let walk = walkdir::WalkDir::new(root)
            .max_depth(16)
            .follow_links(false)
            .follow_root_links(false)
            .into_iter()
            .filter_entry(|e| {
                !e.file_type().is_symlink()
                    && (!e.file_type().is_dir() || e.metadata().is_ok_and(|m| !link(&m)))
            });
        for node in walk {
            if job.stopped() || visited >= 100_000 || result.rows.len() >= 25_000 {
                result.partial = true;
                return result;
            }
            visited += 1;
            job.count(visited);
            let Ok(e) = node else {
                result.skipped += 1;
                continue;
            };
            if !e.file_type().is_file() || !group.accepts(e.path()) {
                continue;
            }
            let Ok(meta) = e.metadata() else {
                result.skipped += 1;
                continue;
            };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            if link(&meta) || modified > before || meta.len() == 0 {
                continue;
            }
            result.rows.push(Entry {
                path: e.into_path(),
                size: meta.len(),
                stamp: modified
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64,
                key: Key::Cache(*group, modified, meta.created().ok()),
            });
        }
    }
    result
}

pub(super) fn remove(rows: &[Entry], job: &Job) -> usize {
    let roots = roots();
    let mut done = 0;
    for (i, item) in rows.iter().enumerate() {
        if job.stopped() {
            break;
        }
        if remove_one(item, &roots).is_ok() {
            done += 1
        }
        job.count(i + 1);
    }
    done
}

fn remove_one(item: &Entry, roots: &[(Group, PathBuf)]) -> anyhow::Result<()> {
    #[cfg(not(windows))]
    let Key::Cache(group, modified, created) = item.key;
    #[cfg(windows)]
    let (group, modified, created) = match item.key {
        Key::Cache(group, modified, created) => (group, modified, created),
        #[cfg(windows)]
        _ => anyhow::bail!("category"),
    };
    let path = &item.path;
    anyhow::ensure!(
        group.accepts(path)
            && roots
                .iter()
                .any(|(g, r)| *g == group && path.starts_with(r))
    );
    anyhow::ensure!(
        !path
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    );
    anyhow::ensure!(safe_tree(path.parent().unwrap_or(path)));
    let matches = |m: &fs::Metadata| {
        m.is_file()
            && !link(m)
            && m.len() == item.size
            && m.modified().ok() == Some(modified)
            && m.created().ok() == created
    };
    anyhow::ensure!(matches(&fs::symlink_metadata(path)?));
    #[cfg(windows)]
    {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};
        // Check and delete through the same exclusive handle. Never follow a final link.
        let f = fs::OpenOptions::new()
            .access_mode(0x10000 | 0x80)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)?;
        anyhow::ensure!(matches(&f.metadata()?));
        let handle = HANDLE(f.as_raw_handle());
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        let mut name = vec![0u16; 32768];
        // SAFETY: f owns handle for all calls, including the final disposition change.
        unsafe {
            GetFileInformationByHandle(handle, &mut info)?;
            anyhow::ensure!(info.nNumberOfLinks == 1);
            let len =
                GetFinalPathNameByHandleW(handle, &mut name, GETFINALPATHNAMEBYHANDLE_FLAGS(0))
                    as usize;
            anyhow::ensure!(len > 0 && len < name.len());
            let actual = String::from_utf16(&name[..len])?;
            let actual = actual.strip_prefix(r"\\?\").unwrap_or(&actual);
            let expected = path.to_str().ok_or_else(|| anyhow::anyhow!("path"))?;
            anyhow::ensure!(
                actual.eq_ignore_ascii_case(expected.strip_prefix(r"\\?\").unwrap_or(expected))
            );
            let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
            SetFileInformationByHandle(
                handle,
                FileDispositionInfo,
                (&raw const disposition).cast(),
                std::mem::size_of_val(&disposition) as u32,
            )?;
        }
    }
    #[cfg(not(windows))]
    {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            anyhow::ensure!(fs::symlink_metadata(path)?.nlink() == 1);
        }
        fs::remove_file(path)?;
    }
    Ok(())
}

pub(super) fn memory(trim: bool) -> anyhow::Result<Memory> {
    let mut system = sysinfo::System::new();
    let pid = sysinfo::get_current_pid().map_err(|e| anyhow::anyhow!(e))?;
    let mut read = || {
        system.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::Some(&[pid]),
            true,
            sysinfo::ProcessRefreshKind::nothing().with_memory(),
        );
        system.process(pid).map(|p| p.memory()).unwrap_or_default()
    };
    let before = read();
    #[cfg(windows)]
    if trim {
        use windows::Win32::System::{
            ProcessStatus::EmptyWorkingSet, Threading::GetCurrentProcess,
        };
        // SAFETY: only AERO's own process pseudo handle is used.
        unsafe { EmptyWorkingSet(GetCurrentProcess())? };
    }
    let now = if trim { read() } else { before };
    system.refresh_memory();
    Ok(Memory {
        before,
        now,
        total: system.total_memory(),
        available: system.available_memory(),
        trim,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_reviewed_unchanged_files_can_be_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap().join("sample");
        fs::create_dir(&root).unwrap();
        let roots = [(Group::Temp, root.clone())];
        let old = SystemTime::now() - Duration::from_secs(31 * DAY);
        let write = |name: &str| {
            let p = root.join(name);
            fs::write(&p, "example").unwrap();
            fs::File::options()
                .write(true)
                .open(p)
                .unwrap()
                .set_modified(old)
                .unwrap();
        };
        write("old.tmp");
        write("changed.log");
        write("keep.pdf");
        fs::write(root.join("recent.tmp"), "recent").unwrap();
        let report = scan_roots(
            &roots,
            SystemTime::now() - Duration::from_secs(7 * DAY),
            &Job::default(),
        );
        assert_eq!(report.rows.len(), 2);
        fs::write(root.join("changed.log"), "updated data").unwrap();
        for row in report.rows {
            assert!(remove_one(&row, &[]).is_err());
            assert_eq!(
                remove_one(&row, &roots).is_ok(),
                row.path.ends_with("old.tmp")
            );
        }
        assert!(!root.join("old.tmp").exists());
        for p in ["changed.log", "keep.pdf", "recent.tmp"] {
            assert!(root.join(p).is_file())
        }
    }
    #[test]
    fn links_and_cancelled_scans_do_not_remove_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.tmp");
        fs::write(&path, "test").unwrap();
        fs::hard_link(&path, dir.path().join("b.tmp")).unwrap();
        let roots = [(Group::Temp, dir.path().canonicalize().unwrap())];
        let job = Job::default();
        let rows = scan_roots(&roots, SystemTime::now() + Duration::from_secs(1), &job).rows;
        assert_eq!(rows.len(), 2);
        for row in rows {
            assert!(remove_one(&row, &roots).is_err())
        }
        job.cancel.store(true, Ordering::Relaxed);
        assert!(scan_roots(&roots, SystemTime::now(), &job).partial);
    }
}

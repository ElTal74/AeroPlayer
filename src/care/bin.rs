use super::*;
use std::{ffi::OsString, os::windows::ffi::OsStringExt};
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Storage::EnhancedStorage::{PKEY_FileName, PKEY_Size},
        System::Com::*,
        UI::Shell::*,
    },
    core::{HSTRING, Interface, PWSTR},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: created only after successful initialization on this worker.
        unsafe { CoUninitialize() }
    }
}
fn sta<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    std::thread::Builder::new()
        .name("aero-bin".into())
        .spawn(move || {
            // SAFETY: this dedicated thread has no other COM users.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
            let _apartment = Apartment;
            f()
        })?
        .join()
        .map_err(|_| anyhow::anyhow!("Recycle Bin"))?
}
unsafe fn take(p: PWSTR) -> OsString {
    // SAFETY: Shell allocates these NUL-terminated strings via CoTaskMemAlloc.
    unsafe {
        let text = OsString::from_wide(p.as_wide());
        CoTaskMemFree(Some(p.0.cast()));
        text
    }
}
fn describe(item: &IShellItem) -> anyhow::Result<Entry> {
    let s: IShellItem2 = item.cast()?;
    // SAFETY: all interfaces and returned strings stay on this apartment.
    unsafe {
        let id = take(item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?);
        let name = take(s.GetString(&PKEY_FileName)?);
        let from = take(s.GetString(&PROPERTYKEY {
            fmtid: PSGUID_DISPLACED,
            pid: PID_DISPLACED_FROM,
        })?);
        let time = s.GetFileTime(&PROPERTYKEY {
            fmtid: PSGUID_DISPLACED,
            pid: PID_DISPLACED_DATE,
        })?;
        let ticks = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        anyhow::ensure!(
            !id.is_empty()
                && Path::new(&name).file_name() == Some(&name)
                && Path::new(&from).is_absolute()
        );
        Ok(Entry {
            path: PathBuf::from(from).join(name),
            size: s.GetUInt64(&PKEY_Size).unwrap_or_default(),
            stamp: unix_time(ticks),
            key: Key::Bin(id, ticks),
        })
    }
}
fn visit(
    job: &Job,
    mut visit: impl FnMut(Entry, IShellItem) -> bool,
) -> anyhow::Result<(usize, bool)> {
    // SAFETY: the enumerator owns a reference to the folder and initializes one slot per call.
    unsafe {
        let bin: IShellItem =
            SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = bin.BindToHandler(None, &BHID_EnumItems)?;
        let mut skipped = 0;
        for i in 0..50_000 {
            job.count(i);
            if job.stopped() {
                break;
            }
            let mut slot = [None];
            let mut fetched = 0;
            items.Next(&mut slot, Some(&mut fetched))?;
            let Some(item) = slot[0].take() else {
                return Ok((skipped, false));
            };
            if let Ok(row) = describe(&item) {
                if !visit(row, item) {
                    return Ok((skipped, false));
                }
            } else {
                skipped += 1
            }
        }
        Ok((skipped, true))
    }
}
pub(super) fn scan(job: Arc<Job>) -> anyhow::Result<Batch> {
    sta(move || {
        let mut rows = Vec::new();
        let (skipped, partial) = visit(&job, |e, _| {
            rows.push(e);
            true
        })?;
        Ok(Batch {
            rows,
            skipped,
            partial,
        })
    })
}

fn change(item: &IShellItem, e: &Entry, action: &Command) -> anyhow::Result<()> {
    // SAFETY: every operation uses a re-enumerated item, never a path from the UI.
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        op.SetOperationFlags(FOF_NO_UI | FOFX_EARLYFAILURE | FOF_RENAMEONCOLLISION)?;
        match action {
            Command::Purge => op.DeleteItem(item, None)?,
            Command::Restore(dir) => {
                let parent = dir
                    .as_deref()
                    .or_else(|| e.path.parent())
                    .ok_or_else(|| anyhow::anyhow!("folder"))?;
                let name = e.path.file_name().ok_or_else(|| anyhow::anyhow!("file"))?;
                anyhow::ensure!(parent.is_dir() && !parent.join(name).try_exists()?);
                let target: IShellItem =
                    SHCreateItemFromParsingName(&HSTRING::from(parent.as_os_str()), None)?;
                op.MoveItem(item, &target, &HSTRING::from(name), None)?;
            }
            _ => anyhow::bail!("operation"),
        }
        op.PerformOperations()?;
        anyhow::ensure!(!op.GetAnyOperationsAborted()?.as_bool());
    }
    Ok(())
}
pub(super) fn apply(rows: Vec<Entry>, action: Command, job: Arc<Job>) -> anyhow::Result<usize> {
    sta(move || {
        let mut wanted = std::collections::HashMap::new();
        for row in &rows {
            if let Key::Bin(id, ..) = &row.key {
                wanted.insert(id, row);
            }
        }
        let mut found = Vec::new();
        visit(&job, |e, item| {
            if let Key::Bin(id, ..) = &e.key
                && wanted.get(id).is_some_and(|v| **v == e)
            {
                found.push((e, item))
            }
            found.len() < wanted.len()
        })?;
        let mut done = 0;
        for (i, (e, item)) in found.into_iter().enumerate() {
            if job.stopped() {
                break;
            }
            if change(&item, &e, &action).is_ok() {
                done += 1
            }
            job.count(i + 1);
        }
        Ok(done)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Uses only two generated disposable files and the Windows Recycle Bin"]
    fn recycle_round_trip() {
        let dir = tempfile::Builder::new()
            .prefix("aero-bin-fixture-")
            .tempdir_in(std::env::current_dir().unwrap())
            .unwrap();
        let root = dir.path().to_path_buf();
        let paths = [root.join("canción á.mp3"), root.join("example B.tmp")];
        let files = paths.clone();
        sta(move || {
            for p in files {
                std::fs::write(&p, "sample")?;
                unsafe {
                    let item: IShellItem =
                        SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None)?;
                    let op: IFileOperation =
                        CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
                    op.SetOperationFlags(FOF_NO_UI | FOFX_RECYCLEONDELETE | FOF_ALLOWUNDO)?;
                    op.DeleteItem(&item, None)?;
                    op.PerformOperations()?;
                }
                assert!(!p.exists());
            }
            Ok(())
        })
        .unwrap();
        let job = Arc::new(Job::default());
        let find = || {
            scan(job.clone())
                .unwrap()
                .rows
                .into_iter()
                .filter(|e| paths.contains(&e.path))
                .collect::<Vec<_>>()
        };
        let mut sample = find();
        assert_eq!(sample.len(), 2);
        let e = sample.pop().unwrap();
        std::fs::write(&e.path, "new").unwrap();
        assert_eq!(
            apply(vec![e.clone()], Command::Restore(None), job.clone()).unwrap(),
            0
        );
        assert_eq!(std::fs::read(&e.path).unwrap(), b"new");
        let target = root.join("restored");
        std::fs::create_dir(&target).unwrap();
        assert_eq!(
            apply(
                vec![e.clone()],
                Command::Restore(Some(target.clone())),
                job.clone()
            )
            .unwrap(),
            1
        );
        assert_eq!(
            std::fs::read(target.join(e.path.file_name().unwrap())).unwrap(),
            b"sample"
        );
        assert_eq!(apply(sample, Command::Purge, job.clone()).unwrap(), 1);
        assert!(find().is_empty());
    }
}

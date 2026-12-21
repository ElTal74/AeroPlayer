//! Read-only NTFS recovery. Never mount, lock, repair or write to the source.
//! A deleted record is a lead, not proof that the original bytes survived.
use super::*;
use anyhow::{Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use windows::Win32::{
    Foundation::{ERROR_MORE_DATA, HANDLE},
    System::{IO::DeviceIoControl, Ioctl::*},
};

const CHUNK: usize = 1024 * 1024;
const MAX_HITS: usize = 20_000;

fn number<const N: usize>(data: &[u8], pos: usize) -> Option<[u8; N]> {
    data.get(pos..pos.checked_add(N)?)?.try_into().ok()
}
fn word(data: &[u8], pos: usize) -> Option<usize> {
    Some(u16::from_le_bytes(number(data, pos)?) as usize)
}
fn dword(data: &[u8], pos: usize) -> Option<usize> {
    Some(u32::from_le_bytes(number(data, pos)?) as usize)
}
fn qword(data: &[u8], pos: usize) -> Option<u64> {
    Some(u64::from_le_bytes(number(data, pos)?))
}

#[derive(Debug, PartialEq)]
struct Extent {
    start: u64,
    len: u64,
}
fn runs(mut bytes: &[u8], clusters: u64) -> Option<Vec<Extent>> {
    let mut result = Vec::new();
    let mut last = 0i64;
    while *bytes.first()? != 0 {
        let n = (bytes[0] & 15) as usize;
        let m = (bytes[0] >> 4) as usize;
        if !(1..=8).contains(&n) || !(1..=8).contains(&m) || result.len() >= 4096 {
            return None;
        }
        let mut size = [0; 8];
        size[..n].copy_from_slice(bytes.get(1..=n)?);
        let len = u64::from_le_bytes(size);
        let mut delta = if bytes.get(n + m)? & 128 == 0 {
            [0; 8]
        } else {
            [255; 8]
        };
        delta[..m].copy_from_slice(bytes.get(n + 1..=n + m)?);
        last = last.checked_add(i64::from_le_bytes(delta))?;
        let start = u64::try_from(last).ok()?;
        if start == 0 || len == 0 || start.checked_add(len)? > clusters {
            return None;
        }
        result.push(Extent { start, len });
        bytes = bytes.get(n + m + 1..)?;
    }
    (!result.is_empty()).then_some(result)
}
struct Record {
    name: String,
    stamp: i64,
    size: u64,
    inline: Option<Vec<u8>>,
    extents: Vec<Extent>,
}
fn value(a: &[u8]) -> Option<&[u8]> {
    if *a.get(8)? != 0 {
        return None;
    }
    let start = word(a, 20)?;
    if start < 24 {
        return None;
    }
    a.get(start..start.checked_add(dword(a, 16)?)?)
}

fn parse(buf: &mut [u8], cluster: u64, clusters: u64, mft: bool) -> Option<Record> {
    if buf.get(..4)? != b"FILE" || word(buf, 22)? & 3 != usize::from(mft) || qword(buf, 32)? != 0 {
        return None;
    }
    // Check and undo NTFS multi-sector update sequence fixups before reading attributes.
    let usa = word(buf, 4)?;
    let count = word(buf, 6)?.checked_sub(1)?;
    if count == 0 || !buf.len().is_multiple_of(count) {
        return None;
    }
    let stride = buf.len() / count;
    if !(512..=4096).contains(&stride) || usa + 2 + count * 2 > stride - 2 {
        return None;
    }
    let tag = number::<2>(buf, usa)?;
    for n in 1..=count {
        let end = n * stride;
        if number::<2>(buf, end - 2)? != tag {
            return None;
        }
        let fix = number::<2>(buf, usa + n * 2)?;
        buf[end - 2..end].copy_from_slice(&fix);
    }
    let mut pos = word(buf, 20)?;
    if pos < 48 {
        return None;
    }
    let data = buf.get(..dword(buf, 24)?)?;
    let mut rec = Record {
        name: String::new(),
        stamp: 0,
        size: 0,
        inline: None,
        extents: vec![],
    };
    loop {
        let ty = dword(data, pos)?;
        if ty == 0xffff_ffff {
            break;
        }
        let len = dword(data, pos + 4)?;
        if len < 24 || !len.is_multiple_of(8) {
            return None;
        }
        let a = data.get(pos..pos.checked_add(len)?)?;
        pos += len;
        match ty {
            0x20 if !mft => return None, // Additional attribute segments are not supported.
            0x30 if !mft => {
                let name = value(a)?;
                if *name.get(65)? == 2 {
                    continue;
                } // DOS alias
                let n = *name.get(64)? as usize;
                let units = name
                    .get(66..66 + n * 2)?
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .collect::<Vec<_>>();
                rec.name = String::from_utf16(&units).ok()?;
                rec.stamp = unix_time(qword(name, 16)?);
            }
            0x80 if a[9] == 0 => {
                if word(a, 12)? != 0 || rec.size != 0 {
                    return None;
                }
                match a[8] {
                    0 => {
                        let inline = value(a)?;
                        rec.size = inline.len() as u64;
                        rec.inline = Some(inline.to_vec());
                    }
                    1 => {
                        if qword(a, 16)? != 0 || word(a, 32)? < 64 {
                            return None;
                        }
                        rec.size = qword(a, 48)?;
                        if !mft && qword(a, 56)? < rec.size {
                            return None;
                        }
                        rec.extents = runs(a.get(word(a, 32)?..)?, clusters)?;
                        let mapped = rec
                            .extents
                            .iter()
                            .try_fold(0u64, |acc, r| acc.checked_add(r.len))?;
                        if !mft && mapped != rec.size.div_ceil(cluster) {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
            _ => {}
        }
    }
    if rec.size == 0 || (!mft && !safe_name(&rec.name)) {
        return None;
    }
    Some(rec)
}
fn safe_name(s: &str) -> bool {
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    !s.is_empty()
        && !s.ends_with(['.', ' '])
        && !s.contains(['/', '\\', ':', '<', '>', '"', '?', '*', '|'])
        && !s.chars().any(|c| c.is_control())
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
        )
        && !((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.chars().count() == 4)
}

struct Volume {
    disk: File,
    letter: char,
    serial: i64,
    cluster: u64,
    clusters: u64,
    record: usize,
    sector: usize,
    table: Vec<Extent>,
    valid: u64,
}
fn aligned(buf: &mut [u8], len: usize) -> &mut [u8] {
    let start = buf.as_ptr().align_offset(4096);
    &mut buf[start..start + len]
}
impl Volume {
    fn open(letter: char) -> Result<Self> {
        ensure!(letter.is_ascii_uppercase());
        let disk = OpenOptions::new()
            .read(true)
            .share_mode(7)
            .open(format!(r"\\.\{letter}:"))?;
        let mut v = NTFS_VOLUME_DATA_BUFFER::default();
        let mut got = 0;
        // SAFETY: disk is open for read only. The output is a fixed-size struct.
        unsafe {
            DeviceIoControl(
                HANDLE(disk.as_raw_handle()),
                FSCTL_GET_NTFS_VOLUME_DATA,
                None,
                0,
                Some((&raw mut v).cast()),
                std::mem::size_of_val(&v) as u32,
                Some(&mut got),
                None,
            )?
        };
        ensure!(
            got as usize >= std::mem::size_of_val(&v)
                && v.TotalClusters > 0
                && v.MftStartLcn > 0
                && v.MftValidDataLength > 0
        );
        let mut out = Self {
            disk,
            letter,
            serial: v.VolumeSerialNumber,
            cluster: v.BytesPerCluster.into(),
            clusters: v.TotalClusters as u64,
            record: v.BytesPerFileRecordSegment as usize,
            sector: v.BytesPerSector as usize,
            table: vec![],
            valid: v.MftValidDataLength as u64,
        };
        ensure!(
            out.sector.is_power_of_two()
                && (512..=4096).contains(&out.sector)
                && out.record.is_power_of_two()
                && (out.sector..=65536).contains(&out.record)
                && out.cluster.is_power_of_two()
                && (out.record as u64..=CHUNK as u64).contains(&out.cluster)
                && out.clusters <= i64::MAX as u64 / out.cluster
                && (v.MftStartLcn as u64) < out.clusters
        );
        let mut buf = vec![0; out.record + 4096];
        let head = aligned(&mut buf, out.record);
        out.read_at(v.MftStartLcn as u64 * out.cluster, head)?;
        let mft =
            parse(head, out.cluster, out.clusters, true).ok_or_else(|| anyhow::anyhow!("MFT"))?;
        ensure!(
            mft.extents
                .first()
                .is_some_and(|r| r.start == v.MftStartLcn as u64)
        );
        out.table = mft.extents;
        out.valid = out.valid.min(mft.size);
        Ok(out)
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        ensure!(offset.is_multiple_of(self.sector as u64) && buf.len().is_multiple_of(self.sector));
        self.disk.seek(SeekFrom::Start(offset))?;
        self.disk.read_exact(buf)?;
        Ok(())
    }
    fn scan(&mut self, job: &Job) -> Result<Batch> {
        let mut out = Batch::default();
        let mut scratch = vec![0; CHUNK + 4096];
        let mut remaining = self.valid;
        let mut count = 0usize;
        for i in 0..self.table.len() {
            let mut off = self.table[i].start * self.cluster;
            let mut left = (self.table[i].len * self.cluster).min(remaining);
            while left >= self.record as u64 {
                if job.stopped() || out.rows.len() >= MAX_HITS {
                    out.partial = true;
                    return Ok(out);
                }
                let len = left.min(CHUNK as u64) as usize / self.record * self.record;
                let buf = aligned(&mut scratch, len);
                self.read_at(off, buf)?;
                for (j, slot) in buf.chunks_exact_mut(self.record).enumerate() {
                    if slot[22] & 1 != 0 || slot.get(..4) != Some(b"FILE") {
                        continue;
                    }
                    if let Some(record) = parse(slot, self.cluster, self.clusters, false) {
                        out.rows.push(Entry {
                            path: record.name.into(),
                            size: record.size,
                            stamp: record.stamp,
                            key: Key::Disk(
                                self.letter,
                                self.serial,
                                off + (j * self.record) as u64,
                                Sha256::digest(&*slot).into(),
                            ),
                        });
                        if out.rows.len() == MAX_HITS {
                            out.partial = true;
                            return Ok(out);
                        }
                    }
                }
                count += len / self.record;
                job.count(count);
                off += len as u64;
                remaining -= len as u64;
                left -= len as u64;
            }
        }
        out.partial = remaining != 0;
        Ok(out)
    }
    fn free(&self, start: u64, clusters: u64) -> Result<()> {
        let mut got = 0;
        let mut bitmap = [0u8; 8192];
        // SAFETY: bounded input and output buffers remain live for this synchronous query.
        let result = unsafe {
            DeviceIoControl(
                HANDLE(self.disk.as_raw_handle()),
                FSCTL_GET_VOLUME_BITMAP,
                Some((&raw const start).cast()),
                8,
                Some(bitmap.as_mut_ptr().cast()),
                bitmap.len() as u32,
                Some(&mut got),
                None,
            )
        };
        if let Err(e) = result
            && e.code() != ERROR_MORE_DATA.to_hresult()
        {
            return Err(e.into());
        }
        ensure!(
            got >= 16
                && (got as usize) <= bitmap.len()
                && free_bits(&bitmap[..got as usize], start, clusters)
        );
        Ok(())
    }
    fn recover(&mut self, row: &Entry, folder: &Path, job: &Job, buf: &mut [u8]) -> Result<()> {
        self.copy_checked(row, folder, job, buf, Self::free)
    }
    fn copy_checked(
        &mut self,
        row: &Entry,
        folder: &Path,
        job: &Job,
        buf: &mut [u8],
        mut check: impl FnMut(&Self, u64, u64) -> Result<()>,
    ) -> Result<()> {
        let Key::Disk(letter, serial, offset, hash) = row.key else {
            bail!("NTFS")
        };
        ensure!(self.letter == letter && self.serial == serial);
        let slot = aligned(buf, self.record);
        self.read_at(offset, slot)?;
        let rec = parse(slot, self.cluster, self.clusters, false)
            .ok_or_else(|| anyhow::anyhow!("MFT"))?;
        ensure!(
            <[u8; 32]>::from(Sha256::digest(&*slot)) == hash
                && Path::new(&rec.name) == row.path
                && rec.size == row.size
        );
        let target = folder.join(&rec.name);
        ensure!(!target.try_exists()?);
        let mut tmp = tempfile::Builder::new()
            .prefix("aero-")
            .tempfile_in(folder)?;
        if let Some(data) = rec.inline {
            tmp.write_all(&data)?;
        } else {
            let mut remaining = rec.size;
            let mut nonzero = false;
            for r in rec.extents {
                let mut start = r.start;
                let mut left = r.len;
                while left > 0 {
                    ensure!(!job.stopped());
                    let blocks = left.min(CHUNK as u64 / self.cluster);
                    let block = aligned(buf, (blocks * self.cluster) as usize);
                    check(self, start, blocks)?;
                    self.read_at(start * self.cluster, block)?;
                    check(self, start, blocks)?;
                    let n = remaining.min(block.len() as u64) as usize;
                    nonzero |= block[..n].iter().any(|&b| b != 0);
                    tmp.write_all(&block[..n])?;
                    remaining -= n as u64;
                    start += blocks;
                    left -= blocks;
                }
            }
            ensure!(remaining == 0 && nonzero);
        }
        ensure!(!job.stopped());
        tmp.flush()?;
        tmp.persist_noclobber(target)?;
        Ok(())
    }
}
fn free_bits(bytes: &[u8], start: u64, len: u64) -> bool {
    let Some(base) = qword(bytes, 0) else {
        return false;
    };
    let Some(bits) = qword(bytes, 8) else {
        return false;
    };
    let Some(offset) = start.checked_sub(base) else {
        return false;
    };
    let Some(end) = offset.checked_add(len) else {
        return false;
    };
    len > 0
        && end <= bits
        && end <= ((bytes.len() - 16) * 8) as u64
        && (offset..end).all(|n| bytes[16 + n as usize / 8] & (1 << (n % 8)) == 0)
}

pub(super) fn scan(letter: char, job: &Job) -> Result<Batch> {
    Volume::open(letter)?.scan(job)
}
pub(super) fn recover(rows: &[Entry], dir: &Path, job: &Job) -> Result<usize> {
    let Some(Entry {
        key: Key::Disk(letter, ..),
        ..
    }) = rows.first()
    else {
        bail!("NTFS")
    };
    let folder = std::fs::canonicalize(dir)?;
    let dest = folder.to_string_lossy();
    let dest = dest.strip_prefix(r"\\?\").unwrap_or(&dest);
    ensure!(dest.as_bytes().get(1..3) == Some(b":\\") && !dest.starts_with(*letter));
    let mut source = Volume::open(*letter)?;
    // Reject mounted directories and other paths that map back to the source.
    let h = OpenOptions::new()
        .access_mode(0x80)
        .custom_flags(0x02000000)
        .open(&folder)?;
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(h.as_raw_handle()), &mut info)? };
    ensure!(info.dwVolumeSerialNumber != source.serial as u32);
    let mut buf = vec![0; CHUNK + 4096];
    let mut done = 0;
    for (i, e) in rows.iter().enumerate() {
        if job.stopped() {
            break;
        }
        if source.recover(e, &folder, job, &mut buf).is_ok() {
            done += 1
        }
        job.count(i + 1);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn raw(name: &str) -> Vec<u8> {
        let mut b = vec![0; 1024];
        b[0..4].copy_from_slice(b"FILE");
        b[4] = 48;
        b[6] = 3;
        b[20] = 56;
        b[24] = 226;
        b[48] = 0x42;
        b[510] = 0x42;
        b[1022] = 0x42;
        let a = &mut b[56..184];
        a[0] = 0x30;
        a[4] = 128;
        a[16] = 104;
        a[20] = 24;
        a[24 + 64] = name.encode_utf16().count() as u8;
        let bytes: Vec<_> = name.encode_utf16().flat_map(|x| x.to_le_bytes()).collect();
        a[90..90 + bytes.len()].copy_from_slice(&bytes);
        let d = &mut b[184..216];
        d[0] = 0x80;
        d[4] = 32;
        d[16] = 5;
        d[20] = 24;
        d[24..29].copy_from_slice(b"aerop");
        b[216..220].fill(255);
        b
    }
    #[test]
    fn read_synthetic_volume_then_restore_resident_data_without_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("test.img");
        let mut data = vec![0; 4096];
        data.extend(raw("canción.txt"));
        data.extend(raw("busy.txt"));
        data[5120 + 22] = 1;
        data.extend(raw("torn.txt"));
        data[6144 + 510] = 0;
        data.extend(raw("changed.txt"));
        std::fs::write(&image, data).unwrap();
        let mut volume = Volume {
            disk: File::open(&image).unwrap(),
            letter: 'Z',
            serial: 1,
            cluster: 4096,
            clusters: 2,
            record: 1024,
            sector: 512,
            table: vec![Extent { start: 1, len: 1 }],
            valid: 4096,
        };
        let job = Job::default();
        let rows = volume.scan(&job).unwrap().rows;
        assert_eq!(rows.len(), 2);
        let mut buf = vec![0; CHUNK + 4096];
        let folder = dir.path();
        volume.recover(&rows[0], folder, &job, &mut buf).unwrap();
        assert_eq!(std::fs::read(folder.join("canción.txt")).unwrap(), b"aerop");
        assert!(volume.recover(&rows[0], folder, &job, &mut buf).is_err());
        let mut writer = OpenOptions::new().write(true).open(&image).unwrap();
        writer.seek(SeekFrom::Start(7168 + 208)).unwrap();
        writer.write_all(b"other").unwrap();
        assert!(volume.recover(&rows[1], folder, &job, &mut buf).is_err());
        assert!(!folder.join("changed.txt").exists());
    }
    #[test]
    fn fragmented_payload_is_checked_before_and_after_reading() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("test.img");
        let mut b = raw("data.wav");
        b[24..28].copy_from_slice(&264u32.to_le_bytes());
        let d = &mut b[184..256];
        d.fill(0);
        d[0] = 0x80;
        d[4] = 72;
        d[8] = 1;
        d[24] = 1;
        d[32] = 64;
        d[48..56].copy_from_slice(&4200u64.to_le_bytes());
        d[56..64].copy_from_slice(&4200u64.to_le_bytes());
        d[64..71].copy_from_slice(&[0x11, 1, 4, 0x11, 1, 254, 0]);
        b[256..260].fill(255);
        let mut image_bytes = vec![0; 5 * 4096];
        image_bytes[4096..5120].copy_from_slice(&b);
        image_bytes[8192..12288].fill(9);
        image_bytes[16384..].fill(7);
        std::fs::write(&image, image_bytes).unwrap();
        let mut volume = Volume {
            disk: File::open(&image).unwrap(),
            letter: 'Z',
            serial: 1,
            cluster: 4096,
            clusters: 5,
            record: 1024,
            sector: 512,
            table: vec![Extent { start: 1, len: 1 }],
            valid: 4096,
        };
        let job = Job::default();
        let row = volume.scan(&job).unwrap().rows.remove(0);
        let mut buf = vec![0; CHUNK + 4096];
        let folder = dir.path();
        let mut calls = 0;
        assert!(
            volume
                .copy_checked(&row, folder, &job, &mut buf, |_, _, _| {
                    calls += 1;
                    ensure!(calls < 4);
                    Ok(())
                })
                .is_err()
        );
        assert_eq!(calls, 4);
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
        let mut order = vec![];
        volume
            .copy_checked(&row, folder, &job, &mut buf, |_, start, len| {
                order.push((start, len));
                Ok(())
            })
            .unwrap();
        assert_eq!(order, [(4, 1), (4, 1), (2, 1), (2, 1)]);
        assert_eq!(
            std::fs::read(folder.join("data.wav")).unwrap(),
            [vec![7; 4096], vec![9; 104]].concat()
        );
    }
    #[test]
    fn rejects_bad_paths_and_incomplete_records() {
        for name in [
            r"..\file", "NUL.txt", "a:b", "LPT1", "COM1.jpg", "file.", "", "a/b",
        ] {
            assert!(parse(&mut raw(name), 4096, 500, false).is_none());
        }
        let source = raw("A.txt");
        for i in 0..source.len() {
            assert!(parse(&mut source[..i].to_vec(), 4096, 500, false).is_none())
        }
        let mut source = source;
        source[22] = 1;
        assert!(parse(&mut source, 4096, 500, false).is_none());
    }
    #[test]
    fn fragmented_runs_are_signed_bounded_and_not_sparse() {
        assert_eq!(
            runs(&[0x11, 2, 11, 0x11, 3, 252, 0], 100),
            Some(vec![
                Extent { start: 11, len: 2 },
                Extent { start: 7, len: 3 }
            ])
        );
        for a in [
            &[0x11, 9, 92, 0][..],
            &[0x10, 12, 0],
            &[0x01, 1, 0],
            &[0x99, 2, 1],
            &[0x11, 255],
        ] {
            assert!(runs(a, 100).is_none())
        }
    }
    #[test]
    fn bitmap_checks_rounded_start_and_reallocated_clusters() {
        let mut b = [0u8; 18];
        b[0] = 32;
        b[8] = 16;
        b[17] = 2;
        assert!(free_bits(&b, 34, 7));
        assert!(!free_bits(&b, 34, 8));
        assert!(!free_bits(&b, 31, 1));
        assert!(!free_bits(&b, 46, 3));
        assert!(!free_bits(&b[..17], 40, 1));
    }
}

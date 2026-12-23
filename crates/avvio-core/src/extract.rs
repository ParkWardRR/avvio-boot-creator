use crate::error::{Error, Result};
use crate::iso::IsoInfo;
use avvio_simd::copy::fast_copy;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const DD_BUF_SIZE: usize = 1024 * 1024; // 1 MB

pub fn dd_write<R, W, F>(
    source: &mut R,
    dest: &mut W,
    total_bytes: u64,
    mut progress: F,
) -> Result<u64>
where
    R: Read,
    W: Write,
    F: FnMut(u64, u64),
{
    dd_write_cancellable(source, dest, total_bytes, None, &mut progress)
}

pub fn dd_write_cancellable<R, W, F>(
    source: &mut R,
    dest: &mut W,
    total_bytes: u64,
    cancel: Option<&AtomicBool>,
    progress: &mut F,
) -> Result<u64>
where
    R: Read,
    W: Write,
    F: FnMut(u64, u64),
{
    let mut read_buf = vec![0u8; DD_BUF_SIZE];
    let mut write_buf = vec![0u8; DD_BUF_SIZE];
    let mut written: u64 = 0;

    loop {
        if let Some(c) = cancel {
            if c.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
        }
        let to_read = DD_BUF_SIZE.min((total_bytes - written) as usize);
        if to_read == 0 {
            break;
        }
        let n = source.read(&mut read_buf[..to_read]).map_err(Error::Io)?;
        if n == 0 {
            break;
        }
        fast_copy(&read_buf[..n], &mut write_buf[..n]);
        dest.write_all(&write_buf[..n]).map_err(Error::Io)?;
        written += n as u64;
        progress(written, total_bytes);
    }

    dest.flush().map_err(Error::Io)?;
    Ok(written)
}

pub fn extract_iso_files<R, F>(
    iso_reader: &mut R,
    info: &IsoInfo,
    dest_dir: &Path,
    mut progress: F,
) -> Result<u64>
where
    R: Read + Seek,
    F: FnMut(&str, u64, u64),
{
    let block_size = info.block_size as u64;
    if block_size == 0 {
        return Err(Error::InvalidIso("block size is zero".into()));
    }

    let total_bytes: u64 = info
        .files
        .iter()
        .filter(|f| !f.is_directory)
        .map(|f| f.size)
        .sum();
    let mut extracted: u64 = 0;

    for file in &info.files {
        let rel = file.path.trim_start_matches('/');
        let target = dest_dir.join(rel);

        if file.is_directory {
            fs::create_dir_all(&target).map_err(Error::Io)?;
            continue;
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(Error::Io)?;
        }

        let offset = file.extent_lba as u64 * block_size;
        iso_reader
            .seek(SeekFrom::Start(offset))
            .map_err(Error::Io)?;

        let mut out = fs::File::create(&target).map_err(Error::Io)?;
        let mut remaining = file.size;
        let mut buf = vec![0u8; DD_BUF_SIZE.min(remaining as usize)];

        while remaining > 0 {
            let to_read = buf.len().min(remaining as usize);
            iso_reader
                .read_exact(&mut buf[..to_read])
                .map_err(Error::Io)?;
            out.write_all(&buf[..to_read]).map_err(Error::Io)?;
            remaining -= to_read as u64;
            extracted += to_read as u64;
            progress(&file.path, extracted, total_bytes);
        }
    }

    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn dd_write_copies_exact_bytes() {
        let data = vec![0xABu8; 8192];
        let mut src = Cursor::new(data.clone());
        let mut dst = Vec::new();
        let mut last_progress = (0u64, 0u64);

        let written = dd_write(&mut src, &mut dst, 8192, |w, t| {
            last_progress = (w, t);
        })
        .unwrap();

        assert_eq!(written, 8192);
        assert_eq!(dst, data);
        assert_eq!(last_progress, (8192, 8192));
    }

    #[test]
    fn dd_write_handles_partial_read() {
        let data = vec![0x42u8; 500];
        let mut src = Cursor::new(data.clone());
        let mut dst = Vec::new();

        let written = dd_write(&mut src, &mut dst, 500, |_, _| {}).unwrap();
        assert_eq!(written, 500);
        assert_eq!(dst, data);
    }

    #[test]
    fn dd_write_respects_total_bytes_limit() {
        let data = vec![0xFFu8; 2000];
        let mut src = Cursor::new(data);
        let mut dst = Vec::new();

        let written = dd_write(&mut src, &mut dst, 1000, |_, _| {}).unwrap();
        assert_eq!(written, 1000);
        assert_eq!(dst.len(), 1000);
    }

    #[test]
    fn extract_creates_directory_structure() {
        use crate::iso::{BootType, IsoFile, OsDetect};

        let block_size: u16 = 2048;
        let file_data = b"hello world from ISO";
        let extent_lba: u32 = 20;
        let file_offset = extent_lba as usize * block_size as usize;

        let mut iso_data = vec![0u8; file_offset + file_data.len()];
        iso_data[file_offset..file_offset + file_data.len()].copy_from_slice(file_data);

        let info = IsoInfo {
            volume_id: "TEST".into(),
            system_id: "".into(),
            volume_size: iso_data.len() as u64,
            block_size,
            is_bootable: false,
            is_hybrid: false,
            has_efi: false,
            efi_arch: None,
            boot_type: BootType::None,
            os_detect: OsDetect::Unknown,
            has_4gb_file: false,
            install_wim_path: None,
            install_wim_size: 0,
            files: vec![
                IsoFile {
                    path: "/subdir".into(),
                    size: 0,
                    extent_lba: 0,
                    is_directory: true,
                },
                IsoFile {
                    path: "/subdir/data.txt".into(),
                    size: file_data.len() as u64,
                    extent_lba,
                    is_directory: false,
                },
            ],
        };

        let tmp = tempfile::tempdir().unwrap();
        let mut reader = Cursor::new(iso_data);
        let mut progress_calls = 0u32;

        let extracted =
            extract_iso_files(&mut reader, &info, tmp.path(), |_, _, _| progress_calls += 1)
                .unwrap();

        assert_eq!(extracted, file_data.len() as u64);
        assert!(tmp.path().join("subdir").is_dir());
        let content = fs::read(tmp.path().join("subdir/data.txt")).unwrap();
        assert_eq!(content, file_data);
        assert!(progress_calls > 0);
    }

    #[test]
    fn extract_multiple_files() {
        use crate::iso::{BootType, IsoFile, OsDetect};

        let block_size: u16 = 2048;
        let file_a = b"AAAA";
        let file_b = b"BBBBBBBB";
        let lba_a: u32 = 10;
        let lba_b: u32 = 11;

        let total_size = (lba_b as usize + 1) * block_size as usize + file_b.len();
        let mut iso_data = vec![0u8; total_size];
        iso_data[lba_a as usize * block_size as usize..][..file_a.len()]
            .copy_from_slice(file_a);
        iso_data[lba_b as usize * block_size as usize..][..file_b.len()]
            .copy_from_slice(file_b);

        let info = IsoInfo {
            volume_id: "MULTI".into(),
            system_id: "".into(),
            volume_size: iso_data.len() as u64,
            block_size,
            is_bootable: false,
            is_hybrid: false,
            has_efi: false,
            efi_arch: None,
            boot_type: BootType::None,
            os_detect: OsDetect::Unknown,
            has_4gb_file: false,
            install_wim_path: None,
            install_wim_size: 0,
            files: vec![
                IsoFile {
                    path: "/a.txt".into(),
                    size: file_a.len() as u64,
                    extent_lba: lba_a,
                    is_directory: false,
                },
                IsoFile {
                    path: "/b.txt".into(),
                    size: file_b.len() as u64,
                    extent_lba: lba_b,
                    is_directory: false,
                },
            ],
        };

        let tmp = tempfile::tempdir().unwrap();
        let mut reader = Cursor::new(iso_data);
        let extracted =
            extract_iso_files(&mut reader, &info, tmp.path(), |_, _, _| {}).unwrap();

        assert_eq!(extracted, (file_a.len() + file_b.len()) as u64);
        assert_eq!(fs::read(tmp.path().join("a.txt")).unwrap(), file_a);
        assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), file_b);
    }

    #[test]
    fn dd_write_zero_bytes() {
        let mut src = Cursor::new(Vec::<u8>::new());
        let mut dst = Vec::new();
        let written = dd_write(&mut src, &mut dst, 0, |_, _| {}).unwrap();
        assert_eq!(written, 0);
        assert!(dst.is_empty());
    }

    #[test]
    fn dd_write_exact_block_size() {
        let data = vec![0x77u8; DD_BUF_SIZE]; // exactly 1 MB
        let mut src = Cursor::new(data.clone());
        let mut dst = Vec::new();
        let written = dd_write(&mut src, &mut dst, DD_BUF_SIZE as u64, |_, _| {}).unwrap();
        assert_eq!(written, DD_BUF_SIZE as u64);
        assert_eq!(dst, data);
    }

    #[test]
    fn dd_write_unaligned_size() {
        let size = DD_BUF_SIZE + DD_BUF_SIZE / 2; // 1.5 MB
        let data = vec![0x33u8; size];
        let mut src = Cursor::new(data.clone());
        let mut dst = Vec::new();
        let written = dd_write(&mut src, &mut dst, size as u64, |_, _| {}).unwrap();
        assert_eq!(written, size as u64);
        assert_eq!(dst, data);
    }

    #[test]
    fn dd_write_progress_callback_values() {
        let data = vec![0xAAu8; 3000];
        let mut src = Cursor::new(data);
        let mut dst = Vec::new();
        let mut calls = Vec::new();
        dd_write(&mut src, &mut dst, 3000, |w, t| {
            calls.push((w, t));
        })
        .unwrap();
        assert!(!calls.is_empty());
        // Last call must report all bytes written
        let (last_w, last_t) = calls.last().unwrap();
        assert_eq!(*last_w, 3000);
        assert_eq!(*last_t, 3000);
        // Progress must be monotonically increasing
        for window in calls.windows(2) {
            assert!(window[1].0 >= window[0].0);
        }
    }

    #[test]
    fn dd_write_source_shorter_than_total() {
        // Source has 500 bytes but total_bytes says 1000
        let data = vec![0xBBu8; 500];
        let mut src = Cursor::new(data);
        let mut dst = Vec::new();
        let written = dd_write(&mut src, &mut dst, 1000, |_, _| {}).unwrap();
        assert_eq!(written, 500);
        assert_eq!(dst.len(), 500);
    }

    #[test]
    fn extract_empty_iso() {
        use crate::iso::{BootType, OsDetect};

        let info = IsoInfo {
            volume_id: "EMPTY".into(),
            system_id: "".into(),
            volume_size: 2048,
            block_size: 2048,
            is_bootable: false,
            is_hybrid: false,
            has_efi: false,
            efi_arch: None,
            boot_type: BootType::None,
            os_detect: OsDetect::Unknown,
            has_4gb_file: false,
            install_wim_path: None,
            install_wim_size: 0,
            files: vec![],
        };

        let tmp = tempfile::tempdir().unwrap();
        let mut reader = Cursor::new(vec![0u8; 2048]);
        let extracted =
            extract_iso_files(&mut reader, &info, tmp.path(), |_, _, _| {}).unwrap();
        assert_eq!(extracted, 0);
    }

    #[test]
    fn extract_deeply_nested() {
        use crate::iso::{BootType, IsoFile, OsDetect};

        let block_size: u16 = 2048;
        let file_data = b"deep";
        let extent_lba: u32 = 5;
        let file_offset = extent_lba as usize * block_size as usize;
        let mut iso_data = vec![0u8; file_offset + file_data.len()];
        iso_data[file_offset..file_offset + file_data.len()].copy_from_slice(file_data);

        let deep_path = "/a/b/c/d/e/f/g/h/i/j/deep.txt";
        let info = IsoInfo {
            volume_id: "DEEP".into(),
            system_id: "".into(),
            volume_size: iso_data.len() as u64,
            block_size,
            is_bootable: false,
            is_hybrid: false,
            has_efi: false,
            efi_arch: None,
            boot_type: BootType::None,
            os_detect: OsDetect::Unknown,
            has_4gb_file: false,
            install_wim_path: None,
            install_wim_size: 0,
            files: vec![IsoFile {
                path: deep_path.into(),
                size: file_data.len() as u64,
                extent_lba,
                is_directory: false,
            }],
        };

        let tmp = tempfile::tempdir().unwrap();
        let mut reader = Cursor::new(iso_data);
        let extracted =
            extract_iso_files(&mut reader, &info, tmp.path(), |_, _, _| {}).unwrap();
        assert_eq!(extracted, file_data.len() as u64);
        let content = fs::read(tmp.path().join("a/b/c/d/e/f/g/h/i/j/deep.txt")).unwrap();
        assert_eq!(content, file_data);
    }

    #[test]
    fn extract_progress_reports_cumulative() {
        use crate::iso::{BootType, IsoFile, OsDetect};

        let block_size: u16 = 2048;
        let file_a = vec![0xAAu8; 100];
        let file_b = vec![0xBBu8; 200];
        let lba_a: u32 = 5;
        let lba_b: u32 = 6;
        let total_size = (lba_b as usize + 1) * block_size as usize + file_b.len();
        let mut iso_data = vec![0u8; total_size];
        iso_data[lba_a as usize * block_size as usize..][..file_a.len()]
            .copy_from_slice(&file_a);
        iso_data[lba_b as usize * block_size as usize..][..file_b.len()]
            .copy_from_slice(&file_b);

        let info = IsoInfo {
            volume_id: "PROG".into(),
            system_id: "".into(),
            volume_size: iso_data.len() as u64,
            block_size,
            is_bootable: false,
            is_hybrid: false,
            has_efi: false,
            efi_arch: None,
            boot_type: BootType::None,
            os_detect: OsDetect::Unknown,
            has_4gb_file: false,
            install_wim_path: None,
            install_wim_size: 0,
            files: vec![
                IsoFile {
                    path: "/a.bin".into(),
                    size: 100,
                    extent_lba: lba_a,
                    is_directory: false,
                },
                IsoFile {
                    path: "/b.bin".into(),
                    size: 200,
                    extent_lba: lba_b,
                    is_directory: false,
                },
            ],
        };

        let tmp = tempfile::tempdir().unwrap();
        let mut reader = Cursor::new(iso_data);
        let mut progress_log = Vec::new();
        extract_iso_files(&mut reader, &info, tmp.path(), |path, done, total| {
            progress_log.push((path.to_string(), done, total));
        })
        .unwrap();

        assert!(!progress_log.is_empty());
        // Total must be consistent: 100 + 200 = 300
        for (_, _, total) in &progress_log {
            assert_eq!(*total, 300);
        }
        // Last cumulative done must equal total
        let (_, last_done, _) = progress_log.last().unwrap();
        assert_eq!(*last_done, 300);
    }

    #[test]
    fn extract_zero_block_size_errors() {
        use crate::iso::{BootType, OsDetect};

        let info = IsoInfo {
            volume_id: "BAD".into(),
            system_id: "".into(),
            volume_size: 0,
            block_size: 0,
            is_bootable: false,
            is_hybrid: false,
            has_efi: false,
            efi_arch: None,
            boot_type: BootType::None,
            os_detect: OsDetect::Unknown,
            has_4gb_file: false,
            install_wim_path: None,
            install_wim_size: 0,
            files: vec![],
        };

        let tmp = tempfile::tempdir().unwrap();
        let mut reader = Cursor::new(vec![]);
        let err = extract_iso_files(&mut reader, &info, tmp.path(), |_, _, _| {}).unwrap_err();
        assert!(err.to_string().contains("block size"), "{err}");
    }
}

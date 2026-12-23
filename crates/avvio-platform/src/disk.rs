use crate::device::BlockDevice;
use crate::error::{PlatformError, PlatformResult};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

#[derive(Debug)]
pub struct DiskWriter {
    file: std::fs::File,
    device: BlockDevice,
}

impl DiskWriter {
    pub fn sector_size(&self) -> u32 {
        self.device.sector_size
    }

    pub fn size(&self) -> u64 {
        self.device.size
    }

    pub fn device(&self) -> &BlockDevice {
        &self.device
    }
}

impl Write for DiskWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl DiskWriter {
    pub fn sync_all(&self) -> io::Result<()> {
        platform::sync_file(&self.file)
    }

    pub fn reread_partition_table(&self) -> io::Result<()> {
        if self.device.path.starts_with("/dev/") {
            platform::reread_partition_table(&self.file)
        } else {
            Ok(())
        }
    }
}

impl Seek for DiskWriter {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.file.seek(pos)
    }
}

impl Read for DiskWriter {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf)
    }
}

pub fn open_disk(device: &BlockDevice, force: bool) -> PlatformResult<DiskWriter> {
    if !device.removable && !force {
        return Err(PlatformError::SafetyCheck(format!(
            "{} is not a removable device (use --force to override)",
            device.path
        )));
    }

    if device.read_only {
        return Err(PlatformError::SafetyCheck(format!(
            "{} is read-only",
            device.path
        )));
    }

    platform::open_disk_platform(device)
}

pub fn open_file_as_disk(path: &Path, size: u64) -> PlatformResult<DiskWriter> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(PlatformError::Io)?;

    file.set_len(size).map_err(PlatformError::Io)?;

    let device = BlockDevice {
        path: path.to_string_lossy().to_string(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        size,
        removable: true,
        model: "File-backed test device".to_string(),
        vendor: "avvio".to_string(),
        sector_size: 512,
        read_only: false,
    };

    Ok(DiskWriter { file, device })
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;

    const BLKRRPART: libc::c_ulong = 0x125F;

    pub fn open_disk_platform(device: &BlockDevice) -> PlatformResult<DiskWriter> {
        unmount_partitions(&device.name)?;

        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_SYNC)
            .open(&device.path)
            .map_err(|e| {
                if e.kind() == io::ErrorKind::PermissionDenied {
                    PlatformError::PermissionDenied(format!(
                        "cannot open {} (try running as root)",
                        device.path
                    ))
                } else {
                    PlatformError::Io(e)
                }
            })?;

        Ok(DiskWriter {
            file,
            device: device.clone(),
        })
    }

    pub fn sync_file(file: &std::fs::File) -> io::Result<()> {
        file.sync_all()
    }

    pub fn reread_partition_table(file: &std::fs::File) -> io::Result<()> {
        let ret = unsafe { libc::ioctl(file.as_raw_fd(), BLKRRPART) };
        if ret == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    fn unmount_partitions(device_name: &str) -> PlatformResult<()> {
        let dev_prefix = format!("/dev/{device_name}");
        let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
        for line in mounts.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 && parts[0].starts_with(&dev_prefix) {
                let mountpoint = parts[1];
                let status = std::process::Command::new("umount")
                    .arg(mountpoint)
                    .status();
                match status {
                    Ok(s) if s.success() => {}
                    Ok(_) => {
                        return Err(PlatformError::Platform(format!(
                            "failed to unmount {mountpoint}"
                        )));
                    }
                    Err(e) => return Err(PlatformError::Io(e)),
                }
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::os::unix::io::AsRawFd;

    pub fn open_disk_platform(device: &BlockDevice) -> PlatformResult<DiskWriter> {
        let disk_name = &device.name;
        let status = std::process::Command::new("diskutil")
            .args(["unmountDisk", &format!("/dev/{disk_name}")])
            .status()
            .map_err(PlatformError::Io)?;

        if !status.success() {
            return Err(PlatformError::Platform(format!(
                "failed to unmount /dev/{disk_name}"
            )));
        }

        let raw_path = format!("/dev/r{disk_name}");

        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&raw_path)
            .map_err(|e| {
                if e.kind() == io::ErrorKind::PermissionDenied {
                    PlatformError::PermissionDenied(format!(
                        "cannot open {raw_path} (try running as root)"
                    ))
                } else {
                    PlatformError::Io(e)
                }
            })?;

        Ok(DiskWriter {
            file,
            device: device.clone(),
        })
    }

    pub fn sync_file(file: &std::fs::File) -> io::Result<()> {
        // F_FULLFSYNC flushes the USB controller's write-back cache, not just the kernel buffer
        let ret = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_FULLFSYNC) };
        if ret == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    pub fn reread_partition_table(_file: &std::fs::File) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod platform {
    use super::*;

    pub fn open_disk_platform(device: &BlockDevice) -> PlatformResult<DiskWriter> {
        Err(PlatformError::Platform(
            "disk writing not supported on this platform".to_string(),
        ))
    }

    pub fn sync_file(file: &std::fs::File) -> io::Result<()> {
        file.sync_all()
    }

    pub fn reread_partition_table(_file: &std::fs::File) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Seek, SeekFrom, Write};

    #[test]
    fn file_backed_write_seek_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.img");
        let mut writer = open_file_as_disk(&path, 1024 * 1024).unwrap();

        assert_eq!(writer.sector_size(), 512);
        assert_eq!(writer.size(), 1024 * 1024);

        let data = b"hello avvio disk";
        writer.write_all(data).unwrap();
        writer.flush().unwrap();

        writer.seek(SeekFrom::Start(0)).unwrap();
        let mut buf = vec![0u8; data.len()];
        writer.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, data);
    }

    #[test]
    fn file_backed_seek_to_offset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("seek.img");
        let mut writer = open_file_as_disk(&path, 4096).unwrap();

        writer.seek(SeekFrom::Start(512)).unwrap();
        writer.write_all(&[0xAA; 16]).unwrap();

        writer.seek(SeekFrom::Start(512)).unwrap();
        let mut buf = [0u8; 16];
        writer.read_exact(&mut buf).unwrap();
        assert_eq!(buf, [0xAA; 16]);
    }

    #[test]
    fn reject_non_removable_without_force() {
        let dev = BlockDevice {
            path: "/dev/sda".to_string(),
            name: "sda".to_string(),
            size: 500_000_000_000,
            removable: false,
            model: "Internal SSD".to_string(),
            vendor: "Samsung".to_string(),
            sector_size: 512,
            read_only: false,
        };

        let err = open_disk(&dev, false).unwrap_err();
        match err {
            PlatformError::SafetyCheck(msg) => {
                assert!(msg.contains("not a removable device"));
            }
            _ => panic!("expected SafetyCheck error"),
        }
    }

    #[test]
    fn reject_read_only() {
        let dev = BlockDevice {
            path: "/dev/sdb".to_string(),
            name: "sdb".to_string(),
            size: 8_000_000_000,
            removable: true,
            model: "ReadOnly USB".to_string(),
            vendor: "Test".to_string(),
            sector_size: 512,
            read_only: true,
        };

        let err = open_disk(&dev, false).unwrap_err();
        match err {
            PlatformError::SafetyCheck(msg) => {
                assert!(msg.contains("read-only"));
            }
            _ => panic!("expected SafetyCheck error"),
        }
    }

    #[test]
    fn file_backed_exact_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("exact.img");
        let size = 2 * 1024 * 1024; // 2 MB
        let writer = open_file_as_disk(&path, size).unwrap();
        assert_eq!(writer.size(), size);
        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.len(), size);
    }

    #[test]
    fn file_backed_zero_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("zero.img");
        let writer = open_file_as_disk(&path, 0).unwrap();
        assert_eq!(writer.size(), 0);
        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.len(), 0);
    }

    #[test]
    fn file_backed_write_at_end() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("end.img");
        let size: u64 = 8192;
        let mut writer = open_file_as_disk(&path, size).unwrap();

        let offset = size - 512;
        writer.seek(SeekFrom::Start(offset)).unwrap();
        let data = [0xBBu8; 512];
        writer.write_all(&data).unwrap();
        writer.flush().unwrap();

        writer.seek(SeekFrom::Start(offset)).unwrap();
        let mut buf = [0u8; 512];
        writer.read_exact(&mut buf).unwrap();
        assert_eq!(buf, data);
    }

    #[test]
    fn file_backed_device_info() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("info.img");
        let writer = open_file_as_disk(&path, 4096).unwrap();
        let dev = writer.device();
        assert!(dev.removable);
        assert_eq!(dev.sector_size, 512);
        assert_eq!(dev.vendor, "avvio");
        assert!(dev.model.contains("File-backed"));
    }

    #[test]
    fn file_backed_read_write_multiple_offsets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("multi.img");
        let mut writer = open_file_as_disk(&path, 16384).unwrap();

        for sector in [0u64, 512, 4096, 8192, 15872] {
            let pattern = (sector / 512) as u8;
            writer.seek(SeekFrom::Start(sector)).unwrap();
            writer.write_all(&[pattern; 512]).unwrap();
        }
        writer.flush().unwrap();

        for sector in [0u64, 512, 4096, 8192, 15872] {
            let pattern = (sector / 512) as u8;
            writer.seek(SeekFrom::Start(sector)).unwrap();
            let mut buf = [0u8; 512];
            writer.read_exact(&mut buf).unwrap();
            assert!(buf.iter().all(|&b| b == pattern), "mismatch at sector {sector}");
        }
    }
}

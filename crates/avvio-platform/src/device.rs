use crate::error::{PlatformError, PlatformResult};
use std::fmt;

#[derive(Debug, Clone, serde::Serialize)]
pub struct BlockDevice {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub removable: bool,
    pub model: String,
    pub vendor: String,
    pub sector_size: u32,
    pub read_only: bool,
}

impl fmt::Display for BlockDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let size_gb = self.size as f64 / (1024.0 * 1024.0 * 1024.0);
        write!(
            f,
            "{} \u{2014} {} {} ({:.1} GB)",
            self.path,
            self.vendor.trim(),
            self.model.trim(),
            size_gb
        )
    }
}

pub fn list_removable_devices() -> PlatformResult<Vec<BlockDevice>> {
    platform::list_removable_devices()
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn read_sysfs(path: &Path) -> String {
        fs::read_to_string(path)
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn read_sysfs_u64(path: &Path) -> u64 {
        read_sysfs(path).parse().unwrap_or(0)
    }

    fn read_sysfs_u32(path: &Path) -> u32 {
        read_sysfs(path).parse().unwrap_or(512)
    }

    fn is_usb_transport(dev_path: &Path) -> bool {
        let device_dir = dev_path.join("device");
        for ancestor in [
            device_dir.as_path(),
            device_dir.join("..").as_path(),
            device_dir.join("../..").as_path(),
            device_dir.join("../../..").as_path(),
        ] {
            if let Ok(resolved) = ancestor.canonicalize() {
                let driver_link = resolved.join("driver");
                if let Ok(driver_target) = fs::read_link(&driver_link) {
                    let driver_name = driver_target
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    if driver_name == "usb-storage" || driver_name == "uas" {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn list_removable_devices() -> PlatformResult<Vec<BlockDevice>> {
        let mut devices = Vec::new();
        let block_dir = Path::new("/sys/block");

        let entries = fs::read_dir(block_dir).map_err(PlatformError::Io)?;

        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();

            if name.starts_with("loop")
                || name.starts_with("ram")
                || name.starts_with("dm-")
                || name.starts_with("sr")
                || name.starts_with("zram")
                || name.starts_with("nbd")
                || name.starts_with("md")
                || name.starts_with("bcache")
            {
                continue;
            }

            let dev_path = block_dir.join(&name);

            let removable = read_sysfs(&dev_path.join("removable")) == "1";
            let usb_transport = is_usb_transport(&dev_path);
            if !removable && !usb_transport {
                continue;
            }

            let sectors = read_sysfs_u64(&dev_path.join("size"));
            let size = sectors * 512;
            if size == 0 {
                continue;
            }

            let model = read_sysfs(&dev_path.join("device/model"));
            let vendor = read_sysfs(&dev_path.join("device/vendor"));
            let sector_size = read_sysfs_u32(&dev_path.join("queue/logical_block_size"));
            let read_only = read_sysfs(&dev_path.join("ro")) == "1";

            devices.push(BlockDevice {
                path: format!("/dev/{name}"),
                name,
                size,
                removable: removable || usb_transport,
                model,
                vendor,
                sector_size,
                read_only,
            });
        }

        Ok(devices)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::process::Command;

    pub fn list_removable_devices() -> PlatformResult<Vec<BlockDevice>> {
        let output = Command::new("diskutil")
            .args(["list", "-plist"])
            .output()
            .map_err(PlatformError::Io)?;

        if !output.status.success() {
            return Err(PlatformError::Platform(
                "diskutil list failed".to_string(),
            ));
        }

        let plist = String::from_utf8_lossy(&output.stdout);
        let disk_names = parse_disk_names(&plist);

        let mut devices = Vec::new();
        for disk_name in disk_names {
            if let Ok(dev) = query_disk_info(&disk_name) {
                if dev.removable {
                    devices.push(dev);
                }
            }
        }

        Ok(devices)
    }

    fn parse_disk_names(plist: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut in_disks_array = false;

        for line in plist.lines() {
            let trimmed = line.trim();
            if trimmed == "<key>AllDisks</key>" || trimmed == "<key>WholeDisks</key>" {
                in_disks_array = true;
                continue;
            }
            if in_disks_array {
                if trimmed == "<array>" {
                    continue;
                }
                if trimmed == "</array>" {
                    in_disks_array = false;
                    continue;
                }
                if let Some(name) = extract_string_value(trimmed) {
                    if is_whole_disk(&name) {
                        names.push(name);
                    }
                }
            }
        }

        names.sort();
        names.dedup();
        names
    }

    fn is_whole_disk(name: &str) -> bool {
        let Some(rest) = name.strip_prefix("disk") else { return false };
        rest.chars().all(|c| c.is_ascii_digit()) && !rest.is_empty()
    }

    fn query_disk_info(disk_name: &str) -> PlatformResult<BlockDevice> {
        let output = Command::new("diskutil")
            .args(["info", "-plist", disk_name])
            .output()
            .map_err(PlatformError::Io)?;

        if !output.status.success() {
            return Err(PlatformError::DeviceNotFound(disk_name.to_string()));
        }

        let plist = String::from_utf8_lossy(&output.stdout);

        let is_virtual = plist_string(&plist, "VirtualOrPhysical").as_deref() == Some("Virtual");
        if is_virtual {
            return Err(PlatformError::DeviceNotFound(format!(
                "{disk_name} is a synthesized/virtual disk"
            )));
        }

        let protocol = plist_string(&plist, "Protocol");
        if protocol.as_deref() == Some("Disk Image") {
            return Err(PlatformError::DeviceNotFound(format!(
                "{disk_name} is a disk image"
            )));
        }

        let removable = plist_bool(&plist, "RemovableMedia")
            || plist_bool(&plist, "Removable")
            || plist_bool(&plist, "Ejectable")
            || protocol.as_deref() == Some("USB");
        let size = plist_integer(&plist, "TotalSize");
        let model = plist_string(&plist, "MediaName").unwrap_or_default();
        let sector_size = plist_integer(&plist, "DeviceBlockSize") as u32;
        let read_only = !plist_bool(&plist, "WritableMedia");

        Ok(BlockDevice {
            path: format!("/dev/{disk_name}"),
            name: disk_name.to_string(),
            size,
            removable,
            model,
            vendor: String::new(),
            sector_size: if sector_size == 0 { 512 } else { sector_size },
            read_only,
        })
    }

    fn extract_string_value(line: &str) -> Option<String> {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("<string>") {
            if let Some(val) = rest.strip_suffix("</string>") {
                return Some(val.to_string());
            }
        }
        None
    }

    fn plist_bool(plist: &str, key: &str) -> bool {
        let key_tag = format!("<key>{key}</key>");
        let mut found_key = false;
        for line in plist.lines() {
            let trimmed = line.trim();
            if trimmed == key_tag {
                found_key = true;
                continue;
            }
            if found_key {
                return trimmed == "<true/>";
            }
        }
        false
    }

    fn plist_string(plist: &str, key: &str) -> Option<String> {
        let key_tag = format!("<key>{key}</key>");
        let mut found_key = false;
        for line in plist.lines() {
            let trimmed = line.trim();
            if trimmed == key_tag {
                found_key = true;
                continue;
            }
            if found_key {
                return extract_string_value(trimmed);
            }
        }
        None
    }

    fn plist_integer(plist: &str, key: &str) -> u64 {
        let key_tag = format!("<key>{key}</key>");
        let mut found_key = false;
        for line in plist.lines() {
            let trimmed = line.trim();
            if trimmed == key_tag {
                found_key = true;
                continue;
            }
            if found_key {
                if let Some(rest) = trimmed.strip_prefix("<integer>") {
                    if let Some(val) = rest.strip_suffix("</integer>") {
                        return val.parse().unwrap_or(0);
                    }
                }
                return 0;
            }
        }
        0
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod platform {
    use super::*;

    pub fn list_removable_devices() -> PlatformResult<Vec<BlockDevice>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_does_not_panic() {
        let _ = list_removable_devices();
    }

    #[test]
    fn display_formatting() {
        let dev = BlockDevice {
            path: "/dev/sdb".to_string(),
            name: "sdb".to_string(),
            size: 16 * 1024 * 1024 * 1024,
            removable: true,
            model: "Ultra USB 3.0  ".to_string(),
            vendor: "SanDisk ".to_string(),
            sector_size: 512,
            read_only: false,
        };
        let s = format!("{dev}");
        assert!(s.contains("/dev/sdb"));
        assert!(s.contains("SanDisk"));
        assert!(s.contains("Ultra USB 3.0"));
        assert!(s.contains("16.0 GB"));
    }

    #[test]
    fn display_zero_size() {
        let dev = BlockDevice {
            path: "/dev/sdc".to_string(),
            name: "sdc".to_string(),
            size: 0,
            removable: true,
            model: "Empty".to_string(),
            vendor: "Test".to_string(),
            sector_size: 512,
            read_only: false,
        };
        let s = format!("{dev}");
        assert!(s.contains("0.0 GB"));
    }

    #[test]
    fn display_large_size() {
        let dev = BlockDevice {
            path: "/dev/sda".to_string(),
            name: "sda".to_string(),
            size: 2 * 1024 * 1024 * 1024 * 1024, // 2 TB
            removable: false,
            model: "Samsung 980 PRO".to_string(),
            vendor: "NVMe".to_string(),
            sector_size: 512,
            read_only: false,
        };
        let s = format!("{dev}");
        assert!(s.contains("2048.0 GB"));
        assert!(s.contains("NVMe"));
        assert!(s.contains("Samsung 980 PRO"));
    }

    #[test]
    fn display_empty_model() {
        let dev = BlockDevice {
            path: "/dev/sdd".to_string(),
            name: "sdd".to_string(),
            size: 8 * 1024 * 1024 * 1024,
            removable: true,
            model: "".to_string(),
            vendor: "".to_string(),
            sector_size: 512,
            read_only: false,
        };
        let s = format!("{dev}");
        assert!(s.contains("/dev/sdd"));
        assert!(s.contains("8.0 GB"));
    }

    #[test]
    fn display_whitespace_model_vendor() {
        let dev = BlockDevice {
            path: "/dev/sde".to_string(),
            name: "sde".to_string(),
            size: 32 * 1024 * 1024 * 1024,
            removable: true,
            model: "   Flash Drive   ".to_string(),
            vendor: "  Kingston  ".to_string(),
            sector_size: 512,
            read_only: false,
        };
        let s = format!("{dev}");
        assert!(s.contains("Kingston"));
        assert!(s.contains("Flash Drive"));
        assert!(!s.contains("   Kingston"));
    }

    #[test]
    fn block_device_clone() {
        let dev = BlockDevice {
            path: "/dev/sdb".to_string(),
            name: "sdb".to_string(),
            size: 16 * 1024 * 1024 * 1024,
            removable: true,
            model: "USB Drive".to_string(),
            vendor: "Generic".to_string(),
            sector_size: 512,
            read_only: false,
        };
        let clone = dev.clone();
        assert_eq!(clone.path, dev.path);
        assert_eq!(clone.size, dev.size);
        assert_eq!(clone.removable, dev.removable);
    }

    #[test]
    fn block_device_debug_format() {
        let dev = BlockDevice {
            path: "/dev/sdb".to_string(),
            name: "sdb".to_string(),
            size: 16 * 1024 * 1024 * 1024,
            removable: true,
            model: "USB".to_string(),
            vendor: "Test".to_string(),
            sector_size: 512,
            read_only: false,
        };
        let dbg = format!("{dev:?}");
        assert!(dbg.contains("sdb"));
        assert!(dbg.contains("removable: true"));
    }
}

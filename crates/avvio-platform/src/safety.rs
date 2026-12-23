use crate::device::BlockDevice;

const SYSTEM_DISK_THRESHOLD: u64 = 200 * 1024 * 1024 * 1024; // 200 GB
const TINY_DISK_THRESHOLD: u64 = 128 * 1024 * 1024; // 128 MB

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum RiskLevel {
    Safe,
    Caution,
    Dangerous,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DriveRisk {
    pub level: RiskLevel,
    pub warnings: Vec<String>,
    pub blocked: bool,
}

pub fn assess_drive(device: &BlockDevice, iso_size: u64) -> DriveRisk {
    let mut warnings = Vec::new();
    let mut level = RiskLevel::Safe;
    let mut blocked = false;

    if device.read_only {
        warnings.push("Device is read-only".into());
        blocked = true;
        level = RiskLevel::Dangerous;
    }

    if !device.removable {
        warnings.push(format!(
            "{} is not a removable device — this may be an internal disk",
            device.path,
        ));
        level = RiskLevel::Dangerous;
    }

    if device.size >= SYSTEM_DISK_THRESHOLD && !device.removable {
        warnings.push(format!(
            "Device is {:.0} GB — unusually large for a USB drive, may be a system disk",
            device.size as f64 / (1024.0 * 1024.0 * 1024.0),
        ));
        level = RiskLevel::Dangerous;
        blocked = true;
    }

    if device.size < TINY_DISK_THRESHOLD {
        warnings.push(format!(
            "Device is only {:.0} MB — too small for most ISOs",
            device.size as f64 / (1024.0 * 1024.0),
        ));
        if level == RiskLevel::Safe {
            level = RiskLevel::Caution;
        }
    }

    if iso_size > 0 && device.size > 0 && iso_size > device.size {
        warnings.push(format!(
            "ISO ({:.1} GB) is larger than the target device ({:.1} GB)",
            iso_size as f64 / (1024.0 * 1024.0 * 1024.0),
            device.size as f64 / (1024.0 * 1024.0 * 1024.0),
        ));
        blocked = true;
        level = RiskLevel::Dangerous;
    }

    let mount_points = if device.name.is_empty() { vec![] } else { find_mount_points(&device.name) };
    if !mount_points.is_empty() {
        let critical = mount_points.iter().any(|mp| matches!(mp.as_str(), "/" | "/boot" | "/home" | "/var" | "/usr"));
        if critical {
            warnings.push(format!(
                "{} has critical filesystem(s) mounted: {}",
                device.path,
                mount_points.join(", "),
            ));
            blocked = true;
            level = RiskLevel::Dangerous;
        } else {
            warnings.push(format!(
                "{} has mounted partition(s): {} — will be unmounted before writing",
                device.path,
                mount_points.join(", "),
            ));
            if level == RiskLevel::Safe {
                level = RiskLevel::Caution;
            }
        }
    }

    if is_likely_system_disk(device) {
        warnings.push(format!(
            "{} appears to be a system/boot disk — writing will destroy the OS",
            device.path,
        ));
        blocked = true;
        level = RiskLevel::Dangerous;
    }

    if device.size > 0 && iso_size > 0 {
        let ratio = device.size as f64 / iso_size as f64;
        if ratio > 20.0 && device.size > 128 * 1024 * 1024 * 1024 {
            warnings.push(format!(
                "Device ({:.0} GB) is much larger than the ISO ({:.1} GB) — verify this is the intended target",
                device.size as f64 / (1024.0 * 1024.0 * 1024.0),
                iso_size as f64 / (1024.0 * 1024.0 * 1024.0),
            ));
            if level == RiskLevel::Safe {
                level = RiskLevel::Caution;
            }
        }
    }

    DriveRisk {
        level,
        warnings,
        blocked,
    }
}

fn find_mount_points(device_name: &str) -> Vec<String> {
    let dev_prefix = format!("/dev/{device_name}");

    #[cfg(target_os = "linux")]
    let mounts_text = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    #[cfg(not(target_os = "linux"))]
    let mounts_text = std::process::Command::new("mount")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let mut points = Vec::new();
    for line in mounts_text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[0].starts_with(&dev_prefix) {
            points.push(parts[1].to_string());
        }
    }
    points
}

fn is_likely_system_disk(device: &BlockDevice) -> bool {
    let path_lower = device.path.to_ascii_lowercase();
    let name_lower = device.name.to_ascii_lowercase();

    if path_lower == "/dev/sda"
        || path_lower == "/dev/nvme0n1"
        || path_lower == "/dev/vda"
        || path_lower == "/dev/disk0"
    {
        return !device.removable;
    }

    if name_lower.starts_with("nvme") && !device.removable {
        return true;
    }

    let model_lower = device.model.to_ascii_lowercase();
    let vendor_lower = device.vendor.to_ascii_lowercase();
    let system_keywords = [
        "internal",
        "system",
        "apple ssd",
        "nvme ssd",
        "macos",
    ];
    for kw in &system_keywords {
        if model_lower.contains(kw) || vendor_lower.contains(kw) {
            return true;
        }
    }

    false
}

pub fn format_risk_report(risk: &DriveRisk) -> String {
    if risk.warnings.is_empty() {
        return String::new();
    }

    let icon = match risk.level {
        RiskLevel::Safe => "INFO",
        RiskLevel::Caution => "WARNING",
        RiskLevel::Dangerous => "DANGER",
    };

    let mut lines = Vec::new();
    for w in &risk.warnings {
        lines.push(format!("  [{icon}] {w}"));
    }
    if risk.blocked {
        lines.push("  Operation blocked — use --force to override".into());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_device(path: &str, size_gb: u64, removable: bool) -> BlockDevice {
        BlockDevice {
            path: path.to_string(),
            name: path
                .rsplit('/')
                .next()
                .unwrap_or(path)
                .to_string(),
            size: size_gb * 1024 * 1024 * 1024,
            removable,
            model: "Test Device".to_string(),
            vendor: "Test".to_string(),
            sector_size: 512,
            read_only: false,
        }
    }

    #[test]
    fn removable_usb_is_safe() {
        let dev = make_device("/dev/sdb", 16, true);
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        assert_eq!(risk.level, RiskLevel::Safe);
        assert!(!risk.blocked);
        assert!(risk.warnings.is_empty());
    }

    #[test]
    fn non_removable_is_dangerous() {
        let dev = make_device("/dev/sdb", 16, false);
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        assert_eq!(risk.level, RiskLevel::Dangerous);
        assert!(risk.warnings.iter().any(|w| w.contains("not a removable")));
    }

    #[test]
    fn system_disk_sda_blocked() {
        let dev = make_device("/dev/sda", 500, false);
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        assert_eq!(risk.level, RiskLevel::Dangerous);
        assert!(risk.blocked);
        assert!(risk.warnings.iter().any(|w| w.contains("system/boot disk")));
    }

    #[test]
    fn nvme_non_removable_is_system() {
        let dev = make_device("/dev/nvme0n1", 256, false);
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        assert!(risk.blocked);
        assert!(risk.warnings.iter().any(|w| w.contains("system/boot disk")));
    }

    #[test]
    fn read_only_device_blocked() {
        let mut dev = make_device("/dev/sdb", 16, true);
        dev.read_only = true;
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        assert!(risk.blocked);
        assert!(risk.warnings.iter().any(|w| w.contains("read-only")));
    }

    #[test]
    fn iso_larger_than_device_blocked() {
        let dev = make_device("/dev/sdb", 4, true);
        let risk = assess_drive(&dev, 8 * 1024 * 1024 * 1024);
        assert!(risk.blocked);
        assert!(risk.warnings.iter().any(|w| w.contains("larger than")));
    }

    #[test]
    fn tiny_device_caution() {
        let dev = make_device("/dev/sdb", 0, true);
        let mut dev = dev;
        dev.size = 64 * 1024 * 1024; // 64 MB
        let risk = assess_drive(&dev, 100 * 1024 * 1024);
        assert!(risk.warnings.iter().any(|w| w.contains("too small")));
    }

    #[test]
    fn huge_device_vs_small_iso_caution() {
        let dev = make_device("/dev/sdb", 256, true);
        let risk = assess_drive(&dev, 1 * 1024 * 1024 * 1024);
        assert_eq!(risk.level, RiskLevel::Caution);
        assert!(risk.warnings.iter().any(|w| w.contains("much larger")));
    }

    #[test]
    fn system_disk_macos() {
        let dev = make_device("/dev/disk0", 500, false);
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        assert!(risk.blocked);
    }

    #[test]
    fn model_keyword_detection() {
        let mut dev = make_device("/dev/sdc", 500, false);
        dev.model = "Apple SSD AP1024N".to_string();
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        assert!(risk.warnings.iter().any(|w| w.contains("system/boot disk")));
    }

    #[test]
    fn format_risk_empty_for_safe() {
        let risk = DriveRisk {
            level: RiskLevel::Safe,
            warnings: vec![],
            blocked: false,
        };
        assert!(format_risk_report(&risk).is_empty());
    }

    #[test]
    fn format_risk_shows_warnings() {
        let risk = DriveRisk {
            level: RiskLevel::Dangerous,
            warnings: vec!["bad thing".into()],
            blocked: true,
        };
        let report = format_risk_report(&risk);
        assert!(report.contains("[DANGER]"));
        assert!(report.contains("bad thing"));
        assert!(report.contains("--force"));
    }

    #[test]
    fn removable_sda_is_not_system() {
        let dev = make_device("/dev/sda", 16, true);
        assert!(!is_likely_system_disk(&dev));
    }

    #[test]
    fn safe_removable_various_sizes() {
        for gb in [8, 16, 32, 64, 128] {
            let dev = make_device("/dev/sdb", gb, true);
            let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
            assert_eq!(risk.level, RiskLevel::Safe, "should be safe at {gb} GB removable with 5 GB ISO");
            assert!(!risk.blocked, "should not be blocked at {gb} GB");
        }
    }

    #[test]
    fn safe_removable_iso_fits() {
        let dev = make_device("/dev/sdb", 4, true);
        let risk = assess_drive(&dev, 2 * 1024 * 1024 * 1024);
        assert_eq!(risk.level, RiskLevel::Safe);
        assert!(!risk.blocked);
    }

    #[test]
    fn caution_at_large_ratio() {
        // Device 256 GB, ISO 1 GB → ratio 256x > 20x AND device > 128 GB
        let dev = make_device("/dev/sdb", 256, true);
        let small_iso: u64 = 1 * 1024 * 1024 * 1024;
        let risk = assess_drive(&dev, small_iso);
        assert_eq!(risk.level, RiskLevel::Caution);
        assert!(risk.warnings.iter().any(|w| w.contains("much larger")));
    }

    #[test]
    fn no_caution_at_128gb_exact() {
        // 128 GB device: the caution check requires BOTH ratio > 20 AND size > 128 GB (strict >, not >=)
        let dev = make_device("/dev/sdb", 128, true);
        let small_iso: u64 = 1 * 1024 * 1024 * 1024;
        let risk = assess_drive(&dev, small_iso);
        // 128 GB is not > 128 GB, so no caution
        assert_eq!(risk.level, RiskLevel::Safe);
    }

    #[test]
    fn no_caution_when_ratio_low() {
        let dev = make_device("/dev/sdb", 32, true);
        let risk = assess_drive(&dev, 8 * 1024 * 1024 * 1024); // 32/8 = 4x ratio
        assert_eq!(risk.level, RiskLevel::Safe);
        assert!(risk.warnings.is_empty());
    }

    #[test]
    fn dangerous_sda_model_keywords() {
        let system_models = [
            "Apple SSD AP0256M",
            "Internal SSD 512GB",
            "SYSTEM DRIVE",
            "NVMe SSD Controller",
        ];
        for model in system_models {
            let mut dev = make_device("/dev/sdc", 256, false);
            dev.model = model.to_string();
            let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
            assert!(
                risk.warnings.iter().any(|w| w.contains("system/boot disk")),
                "model '{model}' should trigger system disk warning"
            );
        }
    }

    #[test]
    fn vendor_keyword_detection() {
        let mut dev = make_device("/dev/sdc", 256, true);
        dev.vendor = "Apple SSD".to_string();
        assert!(is_likely_system_disk(&dev));
    }

    #[test]
    fn format_risk_multiple_warnings() {
        let mut dev = make_device("/dev/nvme0n1", 500, false);
        dev.read_only = true;
        dev.model = "Internal NVMe SSD".to_string();
        let risk = assess_drive(&dev, 1000 * 1024 * 1024 * 1024); // ISO > device
        assert!(risk.blocked);
        assert_eq!(risk.level, RiskLevel::Dangerous);
        assert!(risk.warnings.len() >= 3, "expected 3+ warnings, got {}: {:?}", risk.warnings.len(), risk.warnings);
    }

    #[test]
    fn empty_device_path() {
        let dev = BlockDevice {
            path: "".to_string(),
            name: "".to_string(),
            size: 16 * 1024 * 1024 * 1024,
            removable: true,
            model: "Test".to_string(),
            vendor: "Test".to_string(),
            sector_size: 512,
            read_only: false,
        };
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        assert_eq!(risk.level, RiskLevel::Safe);
    }

    #[test]
    fn vda_non_removable_is_system() {
        let dev = make_device("/dev/vda", 50, false);
        assert!(is_likely_system_disk(&dev));
    }

    #[test]
    fn vda_removable_is_not_system() {
        let dev = make_device("/dev/vda", 50, true);
        assert!(!is_likely_system_disk(&dev));
    }

    #[test]
    fn zero_iso_size_no_comparison() {
        let dev = make_device("/dev/sdb", 16, true);
        let risk = assess_drive(&dev, 0);
        assert_eq!(risk.level, RiskLevel::Safe);
        assert!(risk.warnings.is_empty());
    }

    #[test]
    fn zero_device_size_with_iso() {
        let mut dev = make_device("/dev/sdb", 0, true);
        dev.size = 0;
        let risk = assess_drive(&dev, 5 * 1024 * 1024 * 1024);
        // 0-byte device is tiny
        assert!(risk.warnings.iter().any(|w| w.contains("too small")));
    }

    #[test]
    fn format_risk_report_caution_level() {
        let risk = DriveRisk {
            level: RiskLevel::Caution,
            warnings: vec!["check this".into()],
            blocked: false,
        };
        let report = format_risk_report(&risk);
        assert!(report.contains("[WARNING]"));
        assert!(!report.contains("--force"));
    }

    #[test]
    fn format_risk_report_safe_with_warning() {
        let risk = DriveRisk {
            level: RiskLevel::Safe,
            warnings: vec!["info only".into()],
            blocked: false,
        };
        let report = format_risk_report(&risk);
        assert!(report.contains("[INFO]"));
    }

    #[test]
    fn nvme1n1_non_removable_is_system() {
        let dev = make_device("/dev/nvme1n1", 256, false);
        assert!(is_likely_system_disk(&dev));
    }

    #[test]
    fn case_insensitive_model_match() {
        let mut dev = make_device("/dev/sdc", 256, true);
        dev.model = "APPLE SSD AP1024N".to_string();
        assert!(is_likely_system_disk(&dev));
    }

    #[test]
    fn find_mount_points_no_match() {
        let points = find_mount_points("zzz_nonexistent");
        assert!(points.is_empty());
    }
}

use crate::error::{PlatformError, PlatformResult};
use std::path::Path;
use std::process::Command;

pub fn has_mkfs_ntfs() -> bool {
    Command::new("mkfs.ntfs")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn format_ntfs(device_path: &Path, label: &str, cluster_size: u32) -> PlatformResult<()> {
    if !has_mkfs_ntfs() {
        return Err(PlatformError::Platform(
            "mkfs.ntfs not found (install ntfs-3g or ntfsprogs)".into(),
        ));
    }

    let label = sanitize_ntfs_label(label);

    let mut cmd = Command::new("mkfs.ntfs");
    cmd.arg("--quick");
    cmd.args(["--label", &label]);

    if cluster_size > 0 {
        cmd.args(["--cluster-size", &cluster_size.to_string()]);
    }

    cmd.arg(device_path.as_os_str());

    let output = cmd.output().map_err(PlatformError::Io)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(PlatformError::Platform(format!(
            "mkfs.ntfs failed: {stderr}"
        )));
    }

    Ok(())
}

pub fn mkfs_ntfs_args(device_path: &Path, label: &str, cluster_size: u32) -> Vec<String> {
    let label = sanitize_ntfs_label(label);
    let mut args = vec![
        "--quick".to_string(),
        "--label".to_string(),
        label,
    ];

    if cluster_size > 0 {
        args.push("--cluster-size".to_string());
        args.push(cluster_size.to_string());
    }

    args.push(device_path.to_string_lossy().to_string());
    args
}

fn sanitize_ntfs_label(label: &str) -> String {
    let truncated: String = label.chars().take(32).collect();
    truncated
        .chars()
        .filter(|c| !matches!(c, '"' | '*' | '/' | ':' | '<' | '>' | '?' | '\\' | '|'))
        .collect()
}

fn default_ntfs_cluster_size(volume_bytes: u64) -> u32 {
    const TB: u64 = 1024 * 1024 * 1024 * 1024;
    if volume_bytes < 16 * TB {
        4096
    } else if volume_bytes < 32 * TB {
        8192
    } else if volume_bytes < 64 * TB {
        16384
    } else if volume_bytes < 128 * TB {
        32768
    } else {
        65536
    }
}

pub fn recommended_ntfs_cluster_size(volume_bytes: u64) -> u32 {
    default_ntfs_cluster_size(volume_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_mkfs_ntfs_returns_bool() {
        let _ = has_mkfs_ntfs();
    }

    #[test]
    fn args_construction_basic() {
        let args = mkfs_ntfs_args(Path::new("/dev/sdb1"), "WINDOWS", 4096);
        assert_eq!(args[0], "--quick");
        assert_eq!(args[1], "--label");
        assert_eq!(args[2], "WINDOWS");
        assert_eq!(args[3], "--cluster-size");
        assert_eq!(args[4], "4096");
        assert_eq!(args[5], "/dev/sdb1");
    }

    #[test]
    fn args_construction_default_cluster() {
        let args = mkfs_ntfs_args(Path::new("/dev/sdb1"), "DATA", 0);
        assert!(!args.contains(&"--cluster-size".to_string()));
        assert_eq!(args.len(), 4);
    }

    #[test]
    fn sanitize_label_removes_forbidden_chars() {
        assert_eq!(sanitize_ntfs_label("WIN:11<>ISO"), "WIN11ISO");
        assert_eq!(sanitize_ntfs_label("NORMAL_LABEL"), "NORMAL_LABEL");
        assert_eq!(sanitize_ntfs_label("test/path"), "testpath");
    }

    #[test]
    fn sanitize_label_truncates_to_32() {
        let long = "A".repeat(50);
        assert_eq!(sanitize_ntfs_label(&long).len(), 32);
    }

    #[test]
    fn default_cluster_size_usb() {
        assert_eq!(default_ntfs_cluster_size(32 * 1024 * 1024 * 1024), 4096);
        assert_eq!(default_ntfs_cluster_size(256 * 1024 * 1024 * 1024), 4096);
    }

    #[test]
    fn default_cluster_size_large() {
        const TB: u64 = 1024 * 1024 * 1024 * 1024;
        assert_eq!(default_ntfs_cluster_size(16 * TB), 8192);
        assert_eq!(default_ntfs_cluster_size(32 * TB), 16384);
        assert_eq!(default_ntfs_cluster_size(64 * TB), 32768);
    }

    #[test]
    fn sanitize_label_unicode() {
        assert_eq!(sanitize_ntfs_label("Ünïcödé"), "Ünïcödé");
        assert_eq!(sanitize_ntfs_label("日本語ラベル"), "日本語ラベル");
        assert_eq!(sanitize_ntfs_label("café"), "café");
    }

    #[test]
    fn sanitize_label_all_forbidden() {
        assert_eq!(sanitize_ntfs_label("\"*/:?<>\\|"), "");
    }

    #[test]
    fn sanitize_label_empty() {
        assert_eq!(sanitize_ntfs_label(""), "");
    }

    #[test]
    fn sanitize_label_exactly_32() {
        let label = "A".repeat(32);
        assert_eq!(sanitize_ntfs_label(&label).len(), 32);
    }

    #[test]
    fn sanitize_label_mixed_forbidden_and_unicode() {
        assert_eq!(sanitize_ntfs_label("WIN:11/日本"), "WIN11日本");
    }

    #[test]
    fn default_cluster_size_boundaries() {
        const TB: u64 = 1024 * 1024 * 1024 * 1024;
        assert_eq!(default_ntfs_cluster_size(16 * TB - 1), 4096);
        assert_eq!(default_ntfs_cluster_size(16 * TB), 8192);
        assert_eq!(default_ntfs_cluster_size(32 * TB - 1), 8192);
        assert_eq!(default_ntfs_cluster_size(32 * TB), 16384);
        assert_eq!(default_ntfs_cluster_size(64 * TB - 1), 16384);
        assert_eq!(default_ntfs_cluster_size(64 * TB), 32768);
        assert_eq!(default_ntfs_cluster_size(128 * TB - 1), 32768);
        assert_eq!(default_ntfs_cluster_size(128 * TB), 65536);
    }

    #[test]
    fn default_cluster_size_zero() {
        assert_eq!(default_ntfs_cluster_size(0), 4096);
    }

    #[test]
    fn default_cluster_size_very_large() {
        const TB: u64 = 1024 * 1024 * 1024 * 1024;
        assert_eq!(default_ntfs_cluster_size(1024 * TB), 65536);
    }

    #[test]
    fn args_with_all_options() {
        let args = mkfs_ntfs_args(Path::new("/dev/sdb1"), "MY LABEL", 8192);
        assert_eq!(args[0], "--quick");
        assert_eq!(args[1], "--label");
        assert_eq!(args[2], "MY LABEL");
        assert_eq!(args[3], "--cluster-size");
        assert_eq!(args[4], "8192");
        assert_eq!(args[5], "/dev/sdb1");
        assert_eq!(args.len(), 6);
    }

    #[test]
    fn args_sanitizes_label() {
        let args = mkfs_ntfs_args(Path::new("/dev/sdb1"), "BAD:LABEL*HERE", 0);
        assert_eq!(args[2], "BADLABELHERE");
    }

    #[test]
    fn recommended_ntfs_cluster_size_matches_default() {
        let sizes = [1024 * 1024 * 1024, 16u64 * 1024 * 1024 * 1024 * 1024];
        for s in sizes {
            assert_eq!(recommended_ntfs_cluster_size(s), default_ntfs_cluster_size(s));
        }
    }
}

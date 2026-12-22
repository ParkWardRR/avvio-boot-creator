use crate::error::{Error, Result};
use std::fs;
use std::path::Path;

const UEFI_NTFS_SHIM_MIN: u64 = 2 * 1024 * 1024;

pub const NTFS_DRIVER_X64: &str = "ntfs_x64.efi";
pub const NTFS_DRIVER_IA32: &str = "ntfs_ia32.efi";
pub const NTFS_DRIVER_AA64: &str = "ntfs_aa64.efi";
pub const NTFS_DRIVER_ARM: &str = "ntfs_arm.efi";

pub fn uefi_ntfs_shim_size(driver_bytes: usize) -> u64 {
    let needed = driver_bytes as u64 + 512 * 1024;
    let aligned = (needed + (1024 * 1024 - 1)) & !(1024 * 1024 - 1);
    aligned.max(UEFI_NTFS_SHIM_MIN)
}

pub fn arch_suffix(efi_arch: &crate::iso::EfiArch) -> &'static str {
    match efi_arch {
        crate::iso::EfiArch::Amd64 => "x64",
        crate::iso::EfiArch::X86 => "ia32",
        crate::iso::EfiArch::Arm64 => "aa64",
        crate::iso::EfiArch::Arm => "arm",
    }
}

pub fn boot_efi_name(efi_arch: &crate::iso::EfiArch) -> &'static str {
    match efi_arch {
        crate::iso::EfiArch::Amd64 => "bootx64.efi",
        crate::iso::EfiArch::X86 => "bootia32.efi",
        crate::iso::EfiArch::Arm64 => "bootaa64.efi",
        crate::iso::EfiArch::Arm => "bootarm.efi",
    }
}

pub fn ntfs_driver_name(efi_arch: &crate::iso::EfiArch) -> &'static str {
    match efi_arch {
        crate::iso::EfiArch::Amd64 => NTFS_DRIVER_X64,
        crate::iso::EfiArch::X86 => NTFS_DRIVER_IA32,
        crate::iso::EfiArch::Arm64 => NTFS_DRIVER_AA64,
        crate::iso::EfiArch::Arm => NTFS_DRIVER_ARM,
    }
}

/// Populate the FAT32 UEFI:NTFS shim partition at `shim_root`.
///
/// Standard UEFI:NTFS layout:
///   /efi/boot/boot<arch>.efi    — the UEFI:NTFS loader
///   /efi/rufus/ntfs_<arch>.efi  — the NTFS filesystem driver
///
/// The caller must supply the EFI binaries. If `uefi_ntfs_dir` is `Some`,
/// the loader and driver are copied from that directory. Otherwise the
/// directory structure is created with placeholder files and an error
/// message explaining that the user needs to supply the binaries.
pub fn populate_shim_partition(
    shim_root: &Path,
    efi_arch: &crate::iso::EfiArch,
    uefi_ntfs_dir: Option<&Path>,
) -> Result<Vec<String>> {
    let mut actions = Vec::new();

    let efi_boot = shim_root.join("efi").join("boot");
    let efi_rufus = shim_root.join("efi").join("rufus");
    fs::create_dir_all(&efi_boot).map_err(Error::Io)?;
    fs::create_dir_all(&efi_rufus).map_err(Error::Io)?;
    actions.push("created EFI directory structure on UEFI:NTFS shim".into());

    let boot_name = boot_efi_name(efi_arch);
    let driver_name = ntfs_driver_name(efi_arch);

    if let Some(src_dir) = uefi_ntfs_dir {
        let loader_src = src_dir.join(boot_name);
        let driver_src = src_dir.join(driver_name);

        if loader_src.is_file() {
            fs::copy(&loader_src, efi_boot.join(boot_name)).map_err(Error::Io)?;
            actions.push(format!("installed UEFI:NTFS loader: efi/boot/{boot_name}"));
        } else {
            return Err(Error::Unsupported(format!(
                "UEFI:NTFS loader not found: {}",
                loader_src.display()
            )));
        }

        if driver_src.is_file() {
            fs::copy(&driver_src, efi_rufus.join(driver_name)).map_err(Error::Io)?;
            actions.push(format!(
                "installed NTFS driver: efi/rufus/{driver_name}"
            ));
        } else {
            return Err(Error::Unsupported(format!(
                "NTFS filesystem driver not found: {}",
                driver_src.display()
            )));
        }
    } else {
        return Err(Error::Unsupported(
            "UEFI:NTFS binaries not provided. Supply a directory containing \
             the UEFI:NTFS loader (boot<arch>.efi) and NTFS driver \
             (ntfs_<arch>.efi) from https://github.com/pbatard/uefi-ntfs"
                .into(),
        ));
    }

    Ok(actions)
}

/// Check whether UEFI:NTFS binaries are available in the given directory.
pub fn has_uefi_ntfs_binaries(dir: &Path, efi_arch: &crate::iso::EfiArch) -> bool {
    dir.join(boot_efi_name(efi_arch)).is_file()
        && dir.join(ntfs_driver_name(efi_arch)).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso::EfiArch;

    #[test]
    fn shim_size_minimum_2mb() {
        assert_eq!(uefi_ntfs_shim_size(0), 2 * 1024 * 1024);
    }

    #[test]
    fn shim_size_rounds_up_to_1mb_alignment() {
        let size = uefi_ntfs_shim_size(2 * 1024 * 1024);
        assert_eq!(size % (1024 * 1024), 0);
        assert!(size >= 2 * 1024 * 1024 + 512 * 1024);
    }

    #[test]
    fn arch_suffix_mapping() {
        assert_eq!(arch_suffix(&EfiArch::Amd64), "x64");
        assert_eq!(arch_suffix(&EfiArch::X86), "ia32");
        assert_eq!(arch_suffix(&EfiArch::Arm64), "aa64");
        assert_eq!(arch_suffix(&EfiArch::Arm), "arm");
    }

    #[test]
    fn boot_efi_name_mapping() {
        assert_eq!(boot_efi_name(&EfiArch::Amd64), "bootx64.efi");
        assert_eq!(boot_efi_name(&EfiArch::Arm64), "bootaa64.efi");
    }

    #[test]
    fn ntfs_driver_name_mapping() {
        assert_eq!(ntfs_driver_name(&EfiArch::Amd64), "ntfs_x64.efi");
        assert_eq!(ntfs_driver_name(&EfiArch::Arm64), "ntfs_aa64.efi");
    }

    #[test]
    fn populate_shim_with_binaries() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("bootx64.efi"), b"loader").unwrap();
        std::fs::write(src.join("ntfs_x64.efi"), b"driver").unwrap();

        let shim = tmp.path().join("shim");
        std::fs::create_dir_all(&shim).unwrap();

        let actions =
            populate_shim_partition(&shim, &EfiArch::Amd64, Some(&src)).unwrap();
        assert!(actions.len() >= 2);
        assert!(shim.join("efi/boot/bootx64.efi").is_file());
        assert!(shim.join("efi/rufus/ntfs_x64.efi").is_file());
        assert_eq!(
            std::fs::read(shim.join("efi/boot/bootx64.efi")).unwrap(),
            b"loader"
        );
    }

    #[test]
    fn populate_shim_without_binaries_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let shim = tmp.path().join("shim");
        std::fs::create_dir_all(&shim).unwrap();

        let err = populate_shim_partition(&shim, &EfiArch::Amd64, None).unwrap_err();
        assert!(err.to_string().contains("not provided"));
    }

    #[test]
    fn populate_shim_missing_loader_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("ntfs_x64.efi"), b"driver").unwrap();

        let shim = tmp.path().join("shim");
        std::fs::create_dir_all(&shim).unwrap();

        let err =
            populate_shim_partition(&shim, &EfiArch::Amd64, Some(&src)).unwrap_err();
        assert!(err.to_string().contains("loader not found"));
    }

    #[test]
    fn has_binaries_check() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!has_uefi_ntfs_binaries(tmp.path(), &EfiArch::Amd64));

        std::fs::write(tmp.path().join("bootx64.efi"), b"l").unwrap();
        assert!(!has_uefi_ntfs_binaries(tmp.path(), &EfiArch::Amd64));

        std::fs::write(tmp.path().join("ntfs_x64.efi"), b"d").unwrap();
        assert!(has_uefi_ntfs_binaries(tmp.path(), &EfiArch::Amd64));
    }

    #[test]
    fn populate_shim_x86() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("bootia32.efi"), b"loader-ia32").unwrap();
        std::fs::write(src.join("ntfs_ia32.efi"), b"driver-ia32").unwrap();

        let shim = tmp.path().join("shim");
        std::fs::create_dir_all(&shim).unwrap();

        let actions = populate_shim_partition(&shim, &EfiArch::X86, Some(&src)).unwrap();
        assert!(actions.len() >= 2);
        assert!(shim.join("efi/boot/bootia32.efi").is_file());
        assert!(shim.join("efi/rufus/ntfs_ia32.efi").is_file());
        assert_eq!(
            std::fs::read(shim.join("efi/boot/bootia32.efi")).unwrap(),
            b"loader-ia32"
        );
    }

    #[test]
    fn populate_shim_arm() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("bootarm.efi"), b"loader-arm").unwrap();
        std::fs::write(src.join("ntfs_arm.efi"), b"driver-arm").unwrap();

        let shim = tmp.path().join("shim");
        std::fs::create_dir_all(&shim).unwrap();

        let actions = populate_shim_partition(&shim, &EfiArch::Arm, Some(&src)).unwrap();
        assert!(actions.len() >= 2);
        assert!(shim.join("efi/boot/bootarm.efi").is_file());
        assert!(shim.join("efi/rufus/ntfs_arm.efi").is_file());
    }

    #[test]
    fn has_binaries_partial_loader_only() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("bootx64.efi"), b"loader").unwrap();
        // driver missing
        assert!(!has_uefi_ntfs_binaries(tmp.path(), &EfiArch::Amd64));
    }

    #[test]
    fn has_binaries_partial_driver_only() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("ntfs_x64.efi"), b"driver").unwrap();
        // loader missing
        assert!(!has_uefi_ntfs_binaries(tmp.path(), &EfiArch::Amd64));
    }

    #[test]
    fn has_binaries_aa64() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("bootaa64.efi"), b"l").unwrap();
        std::fs::write(tmp.path().join("ntfs_aa64.efi"), b"d").unwrap();
        assert!(has_uefi_ntfs_binaries(tmp.path(), &EfiArch::Arm64));
        // But not for a different arch
        assert!(!has_uefi_ntfs_binaries(tmp.path(), &EfiArch::Amd64));
    }

    #[test]
    fn shim_size_zero_bytes() {
        let size = uefi_ntfs_shim_size(0);
        assert_eq!(size, 2 * 1024 * 1024);
        assert_eq!(size % (1024 * 1024), 0);
    }

    #[test]
    fn shim_size_large_driver() {
        // 10 MB driver
        let size = uefi_ntfs_shim_size(10 * 1024 * 1024);
        assert!(size >= 10 * 1024 * 1024 + 512 * 1024);
        assert_eq!(size % (1024 * 1024), 0);
    }

    #[test]
    fn populate_shim_loader_exists_driver_missing_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("bootx64.efi"), b"loader").unwrap();
        // No driver

        let shim = tmp.path().join("shim");
        std::fs::create_dir_all(&shim).unwrap();

        let err = populate_shim_partition(&shim, &EfiArch::Amd64, Some(&src)).unwrap_err();
        assert!(err.to_string().contains("NTFS filesystem driver not found"));
    }

    #[test]
    fn boot_efi_all_arches() {
        assert_eq!(boot_efi_name(&EfiArch::Amd64), "bootx64.efi");
        assert_eq!(boot_efi_name(&EfiArch::X86), "bootia32.efi");
        assert_eq!(boot_efi_name(&EfiArch::Arm64), "bootaa64.efi");
        assert_eq!(boot_efi_name(&EfiArch::Arm), "bootarm.efi");
    }

    #[test]
    fn ntfs_driver_all_arches() {
        assert_eq!(ntfs_driver_name(&EfiArch::Amd64), "ntfs_x64.efi");
        assert_eq!(ntfs_driver_name(&EfiArch::X86), "ntfs_ia32.efi");
        assert_eq!(ntfs_driver_name(&EfiArch::Arm64), "ntfs_aa64.efi");
        assert_eq!(ntfs_driver_name(&EfiArch::Arm), "ntfs_arm.efi");
    }
}

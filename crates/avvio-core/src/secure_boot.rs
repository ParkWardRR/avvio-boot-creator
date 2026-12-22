use crate::error::{Error, Result};
use crate::iso::EfiArch;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecureBootMode {
    /// Microsoft-signed UEFI:NTFS — zero friction for Windows ISOs.
    /// The pbatard/uefi-ntfs binaries are already signed by Microsoft UEFI CA,
    /// so Secure Boot just works with no user interaction.
    MicrosoftSigned,
    /// Shim + MOK enrollment for multi-boot GRUB.
    /// First boot: firmware → shim → MokManager → user enrolls avvio.cer → reboot → GRUB.
    /// Subsequent boots: firmware → shim → GRUB (enrolled cert is remembered).
    ShimMok,
    /// Secure Boot disabled or not needed.
    Disabled,
}

#[derive(Debug, Clone)]
pub struct SecureBootConfig {
    pub mode: SecureBootMode,
    pub efi_arch: EfiArch,
    /// Directory containing shim, MokManager, signed GRUB, and cert.
    /// Required for ShimMok mode; ignored for MicrosoftSigned/Disabled.
    pub binaries_dir: Option<std::path::PathBuf>,
}

/// Shim binary name for the given architecture.
/// The shim is a first-stage bootloader signed by Microsoft's third-party UEFI CA.
pub fn shim_efi_name(arch: &EfiArch) -> &'static str {
    match arch {
        EfiArch::Amd64 => "shimx64.efi",
        EfiArch::X86 => "shimia32.efi",
        EfiArch::Arm64 => "shimaa64.efi",
        EfiArch::Arm => "shimarm.efi",
    }
}

/// MokManager binary name for the given architecture.
/// MokManager handles Machine Owner Key enrollment when a new signing cert is needed.
pub fn mok_manager_name(arch: &EfiArch) -> &'static str {
    match arch {
        EfiArch::Amd64 => "mmx64.efi",
        EfiArch::X86 => "mmia32.efi",
        EfiArch::Arm64 => "mmaa64.efi",
        EfiArch::Arm => "mmarm.efi",
    }
}

/// Signed GRUB binary name for the given architecture.
/// This GRUB is signed with avvio's key and verified by shim via the MOK database.
pub fn grub_signed_name(arch: &EfiArch) -> &'static str {
    match arch {
        EfiArch::Amd64 => "grubx64.efi",
        EfiArch::X86 => "grubia32.efi",
        EfiArch::Arm64 => "grubaa64.efi",
        EfiArch::Arm => "grubarm.efi",
    }
}

const ENROLLMENT_CERT: &str = "avvio.cer";

/// Architectures for which Microsoft signs UEFI:NTFS binaries.
/// ARM (32-bit) is excluded — Microsoft does not sign arm32 EFI binaries.
pub fn microsoft_signed_arches() -> &'static [EfiArch] {
    &[EfiArch::Amd64, EfiArch::X86, EfiArch::Arm64]
}

/// Whether the given architecture has Microsoft-signed UEFI:NTFS binaries.
pub fn is_microsoft_signable(arch: &EfiArch) -> bool {
    !matches!(arch, EfiArch::Arm)
}

/// Check whether `sbsign` (from sbsigntools) is available in PATH.
/// Used to sign GRUB with avvio's key for the shim+MOK boot chain.
pub fn has_signing_tools() -> bool {
    std::process::Command::new("sbsign")
        .arg("--help")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
}

/// Check whether the required Secure Boot binaries exist in `dir`.
/// For the shim+MOK flow: shim, MokManager, signed GRUB, and enrollment cert.
pub fn has_secure_boot_binaries(dir: &Path, arch: &EfiArch) -> bool {
    dir.join(shim_efi_name(arch)).is_file()
        && dir.join(mok_manager_name(arch)).is_file()
        && dir.join(grub_signed_name(arch)).is_file()
        && dir.join(ENROLLMENT_CERT).is_file()
}

/// Populate an ESP with the shim+MOK Secure Boot chain.
///
/// Layout on the ESP:
///   /efi/boot/boot<arch>.efi  — shim (renamed; firmware loads this first)
///   /efi/boot/grub<arch>.efi  — avvio-signed GRUB (shim verifies via MOK db)
///   /efi/boot/mm<arch>.efi    — MokManager (enrolls certs on first boot)
///   /efi/boot/avvio.cer       — enrollment certificate for avvio's signing key
pub fn populate_secure_boot_esp(
    esp_root: &Path,
    config: &SecureBootConfig,
) -> Result<Vec<String>> {
    match config.mode {
        SecureBootMode::Disabled => return Ok(Vec::new()),
        SecureBootMode::MicrosoftSigned => {
            return Ok(vec![
                "Secure Boot: Microsoft-signed UEFI:NTFS — no additional setup needed".into(),
            ]);
        }
        SecureBootMode::ShimMok => {}
    }

    let binaries_dir = config.binaries_dir.as_deref().ok_or_else(|| {
        Error::Unsupported(
            "Secure Boot shim+MOK mode requires a binaries directory containing \
             the shim, MokManager, signed GRUB, and enrollment certificate. \
             See https://github.com/pbatard/uefi-ntfs for the shim binaries."
                .into(),
        )
    })?;

    let arch = &config.efi_arch;
    let efi_boot = esp_root.join("efi").join("boot");
    fs::create_dir_all(&efi_boot).map_err(Error::Io)?;

    let mut actions = vec!["created EFI/BOOT directory for Secure Boot chain".to_string()];

    let boot_name = crate::uefi_ntfs::boot_efi_name(arch);

    // Shim → boot<arch>.efi (this is what UEFI firmware auto-discovers and loads)
    let shim_src = binaries_dir.join(shim_efi_name(arch));
    if !shim_src.is_file() {
        return Err(Error::Unsupported(format!(
            "Secure Boot shim not found: {}",
            shim_src.display()
        )));
    }
    fs::copy(&shim_src, efi_boot.join(boot_name)).map_err(Error::Io)?;
    actions.push(format!(
        "installed shim as efi/boot/{boot_name} (firmware entry point)"
    ));

    // Signed GRUB → grub<arch>.efi (shim loads this after MOK verification)
    let grub_src = binaries_dir.join(grub_signed_name(arch));
    if !grub_src.is_file() {
        return Err(Error::Unsupported(format!(
            "signed GRUB not found: {}",
            grub_src.display()
        )));
    }
    fs::copy(&grub_src, efi_boot.join(grub_signed_name(arch))).map_err(Error::Io)?;
    actions.push(format!(
        "installed signed GRUB: efi/boot/{}",
        grub_signed_name(arch)
    ));

    // MokManager → mm<arch>.efi (handles certificate enrollment UI)
    let mm_src = binaries_dir.join(mok_manager_name(arch));
    if !mm_src.is_file() {
        return Err(Error::Unsupported(format!(
            "MokManager not found: {}",
            mm_src.display()
        )));
    }
    fs::copy(&mm_src, efi_boot.join(mok_manager_name(arch))).map_err(Error::Io)?;
    actions.push(format!(
        "installed MokManager: efi/boot/{}",
        mok_manager_name(arch)
    ));

    // Enrollment certificate → avvio.cer
    let cert_src = binaries_dir.join(ENROLLMENT_CERT);
    if !cert_src.is_file() {
        return Err(Error::Unsupported(format!(
            "enrollment certificate not found: {}",
            cert_src.display()
        )));
    }
    fs::copy(&cert_src, efi_boot.join(ENROLLMENT_CERT)).map_err(Error::Io)?;
    actions.push(format!("installed enrollment certificate: efi/boot/{ENROLLMENT_CERT}"));

    Ok(actions)
}

/// User-facing instructions for the one-time MOK enrollment process.
pub fn enrollment_instructions(arch: &EfiArch) -> String {
    let boot_name = crate::uefi_ntfs::boot_efi_name(arch);
    format!(
        "\
Secure Boot — one-time MOK enrollment required

On first boot from this USB drive, the following will happen:

  1. UEFI firmware loads {boot_name} (the shim)
  2. Shim detects that avvio's signing certificate is not yet enrolled
  3. MokManager ({mm}) launches automatically
  4. Select 'Enroll key from disk' → navigate to avvio.cer → confirm
  5. Reboot — GRUB will now load on every subsequent boot

This enrollment is per-machine and persists across reboots. You only
need to do it once per computer.

Note: machines with MOK enrollment disabled in firmware settings cannot
use this Secure Boot method (same limitation as Ventoy).",
        mm = mok_manager_name(arch),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shim_name_mapping() {
        assert_eq!(shim_efi_name(&EfiArch::Amd64), "shimx64.efi");
        assert_eq!(shim_efi_name(&EfiArch::X86), "shimia32.efi");
        assert_eq!(shim_efi_name(&EfiArch::Arm64), "shimaa64.efi");
    }

    #[test]
    fn mok_manager_name_mapping() {
        assert_eq!(mok_manager_name(&EfiArch::Amd64), "mmx64.efi");
        assert_eq!(mok_manager_name(&EfiArch::X86), "mmia32.efi");
        assert_eq!(mok_manager_name(&EfiArch::Arm64), "mmaa64.efi");
    }

    #[test]
    fn grub_signed_name_mapping() {
        assert_eq!(grub_signed_name(&EfiArch::Amd64), "grubx64.efi");
        assert_eq!(grub_signed_name(&EfiArch::X86), "grubia32.efi");
        assert_eq!(grub_signed_name(&EfiArch::Arm64), "grubaa64.efi");
    }

    #[test]
    fn microsoft_signed_excludes_arm32() {
        assert!(is_microsoft_signable(&EfiArch::Amd64));
        assert!(is_microsoft_signable(&EfiArch::X86));
        assert!(is_microsoft_signable(&EfiArch::Arm64));
        assert!(!is_microsoft_signable(&EfiArch::Arm));
    }

    #[test]
    fn microsoft_signed_arches_count() {
        assert_eq!(microsoft_signed_arches().len(), 3);
        assert!(!microsoft_signed_arches().contains(&EfiArch::Arm));
    }

    #[test]
    fn disabled_mode_does_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let config = SecureBootConfig {
            mode: SecureBootMode::Disabled,
            efi_arch: EfiArch::Amd64,
            binaries_dir: None,
        };
        let actions = populate_secure_boot_esp(tmp.path(), &config).unwrap();
        assert!(actions.is_empty());
    }

    #[test]
    fn microsoft_signed_returns_info_message() {
        let tmp = tempfile::tempdir().unwrap();
        let config = SecureBootConfig {
            mode: SecureBootMode::MicrosoftSigned,
            efi_arch: EfiArch::Amd64,
            binaries_dir: None,
        };
        let actions = populate_secure_boot_esp(tmp.path(), &config).unwrap();
        assert_eq!(actions.len(), 1);
        assert!(actions[0].contains("Microsoft-signed"));
    }

    fn create_fake_binaries(dir: &Path, arch: &EfiArch) {
        fs::write(dir.join(shim_efi_name(arch)), b"shim-binary").unwrap();
        fs::write(dir.join(mok_manager_name(arch)), b"mm-binary").unwrap();
        fs::write(dir.join(grub_signed_name(arch)), b"grub-binary").unwrap();
        fs::write(dir.join(ENROLLMENT_CERT), b"cert-data").unwrap();
    }

    #[test]
    fn populate_esp_with_binaries() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(&src).unwrap();
        create_fake_binaries(&src, &EfiArch::Amd64);

        let esp = tmp.path().join("esp");
        fs::create_dir_all(&esp).unwrap();

        let config = SecureBootConfig {
            mode: SecureBootMode::ShimMok,
            efi_arch: EfiArch::Amd64,
            binaries_dir: Some(src),
        };
        let actions = populate_secure_boot_esp(&esp, &config).unwrap();
        assert!(actions.len() >= 4);

        // Shim installed as bootx64.efi (firmware entry point)
        assert!(esp.join("efi/boot/bootx64.efi").is_file());
        assert_eq!(
            fs::read(esp.join("efi/boot/bootx64.efi")).unwrap(),
            b"shim-binary"
        );
        // Signed GRUB
        assert!(esp.join("efi/boot/grubx64.efi").is_file());
        assert_eq!(
            fs::read(esp.join("efi/boot/grubx64.efi")).unwrap(),
            b"grub-binary"
        );
        // MokManager
        assert!(esp.join("efi/boot/mmx64.efi").is_file());
        // Enrollment cert
        assert!(esp.join("efi/boot/avvio.cer").is_file());
    }

    #[test]
    fn populate_esp_arm64_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(&src).unwrap();
        create_fake_binaries(&src, &EfiArch::Arm64);

        let esp = tmp.path().join("esp");
        fs::create_dir_all(&esp).unwrap();

        let config = SecureBootConfig {
            mode: SecureBootMode::ShimMok,
            efi_arch: EfiArch::Arm64,
            binaries_dir: Some(src),
        };
        let actions = populate_secure_boot_esp(&esp, &config).unwrap();
        assert!(actions.len() >= 4);
        assert!(esp.join("efi/boot/bootaa64.efi").is_file());
        assert!(esp.join("efi/boot/grubaa64.efi").is_file());
        assert!(esp.join("efi/boot/mmaa64.efi").is_file());
        assert!(esp.join("efi/boot/avvio.cer").is_file());
    }

    #[test]
    fn populate_esp_missing_shim_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(&src).unwrap();
        // Only write grub, mm, cert — no shim
        fs::write(src.join("grubx64.efi"), b"g").unwrap();
        fs::write(src.join("mmx64.efi"), b"m").unwrap();
        fs::write(src.join(ENROLLMENT_CERT), b"c").unwrap();

        let esp = tmp.path().join("esp");
        fs::create_dir_all(&esp).unwrap();

        let config = SecureBootConfig {
            mode: SecureBootMode::ShimMok,
            efi_arch: EfiArch::Amd64,
            binaries_dir: Some(src),
        };
        let err = populate_secure_boot_esp(&esp, &config).unwrap_err();
        assert!(err.to_string().contains("shim not found"));
    }

    #[test]
    fn populate_esp_missing_grub_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("shimx64.efi"), b"s").unwrap();
        fs::write(src.join("mmx64.efi"), b"m").unwrap();
        fs::write(src.join(ENROLLMENT_CERT), b"c").unwrap();

        let esp = tmp.path().join("esp");
        fs::create_dir_all(&esp).unwrap();

        let config = SecureBootConfig {
            mode: SecureBootMode::ShimMok,
            efi_arch: EfiArch::Amd64,
            binaries_dir: Some(src),
        };
        let err = populate_secure_boot_esp(&esp, &config).unwrap_err();
        assert!(err.to_string().contains("signed GRUB not found"));
    }

    #[test]
    fn populate_esp_missing_cert_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("shimx64.efi"), b"s").unwrap();
        fs::write(src.join("grubx64.efi"), b"g").unwrap();
        fs::write(src.join("mmx64.efi"), b"m").unwrap();
        // No cert

        let esp = tmp.path().join("esp");
        fs::create_dir_all(&esp).unwrap();

        let config = SecureBootConfig {
            mode: SecureBootMode::ShimMok,
            efi_arch: EfiArch::Amd64,
            binaries_dir: Some(src),
        };
        let err = populate_secure_boot_esp(&esp, &config).unwrap_err();
        assert!(err.to_string().contains("certificate not found"));
    }

    #[test]
    fn populate_esp_no_binaries_dir_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let config = SecureBootConfig {
            mode: SecureBootMode::ShimMok,
            efi_arch: EfiArch::Amd64,
            binaries_dir: None,
        };
        let err = populate_secure_boot_esp(tmp.path(), &config).unwrap_err();
        assert!(err.to_string().contains("binaries directory"));
    }

    #[test]
    fn has_binaries_check_true() {
        let tmp = tempfile::tempdir().unwrap();
        create_fake_binaries(tmp.path(), &EfiArch::Amd64);
        assert!(has_secure_boot_binaries(tmp.path(), &EfiArch::Amd64));
    }

    #[test]
    fn has_binaries_check_false() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!has_secure_boot_binaries(tmp.path(), &EfiArch::Amd64));

        // Partial — only shim
        fs::write(tmp.path().join("shimx64.efi"), b"s").unwrap();
        assert!(!has_secure_boot_binaries(tmp.path(), &EfiArch::Amd64));
    }

    #[test]
    fn enrollment_instructions_contains_arch() {
        let text = enrollment_instructions(&EfiArch::Amd64);
        assert!(text.contains("bootx64.efi"));
        assert!(text.contains("mmx64.efi"));
        assert!(text.contains("avvio.cer"));

        let text_aa64 = enrollment_instructions(&EfiArch::Arm64);
        assert!(text_aa64.contains("bootaa64.efi"));
        assert!(text_aa64.contains("mmaa64.efi"));
    }

    #[test]
    fn enrollment_instructions_mentions_mok() {
        let text = enrollment_instructions(&EfiArch::Amd64);
        assert!(text.contains("MOK"));
        assert!(text.contains("Enroll key from disk"));
    }

    #[test]
    fn populate_esp_x86_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(&src).unwrap();
        create_fake_binaries(&src, &EfiArch::X86);

        let esp = tmp.path().join("esp");
        fs::create_dir_all(&esp).unwrap();

        let config = SecureBootConfig {
            mode: SecureBootMode::ShimMok,
            efi_arch: EfiArch::X86,
            binaries_dir: Some(src),
        };
        let actions = populate_secure_boot_esp(&esp, &config).unwrap();
        assert!(actions.len() >= 4);
        assert!(esp.join("efi/boot/bootia32.efi").is_file());
        assert!(esp.join("efi/boot/grubia32.efi").is_file());
        assert!(esp.join("efi/boot/mmia32.efi").is_file());
        assert!(esp.join("efi/boot/avvio.cer").is_file());
        // Shim installed as the boot entry point
        assert_eq!(
            fs::read(esp.join("efi/boot/bootia32.efi")).unwrap(),
            b"shim-binary"
        );
    }

    #[test]
    fn is_microsoft_signable_each_arch() {
        assert!(is_microsoft_signable(&EfiArch::Amd64));
        assert!(is_microsoft_signable(&EfiArch::X86));
        assert!(is_microsoft_signable(&EfiArch::Arm64));
        assert!(!is_microsoft_signable(&EfiArch::Arm));
    }

    #[test]
    fn microsoft_signed_arches_contains_expected() {
        let arches = microsoft_signed_arches();
        assert!(arches.contains(&EfiArch::Amd64));
        assert!(arches.contains(&EfiArch::X86));
        assert!(arches.contains(&EfiArch::Arm64));
        assert!(!arches.contains(&EfiArch::Arm));
    }

    #[test]
    fn enrollment_instructions_all_arches() {
        for arch in &[EfiArch::Amd64, EfiArch::X86, EfiArch::Arm64, EfiArch::Arm] {
            let text = enrollment_instructions(arch);
            let boot = crate::uefi_ntfs::boot_efi_name(arch);
            let mm = mok_manager_name(arch);
            assert!(text.contains(boot), "missing boot name for {arch:?}");
            assert!(text.contains(mm), "missing mm name for {arch:?}");
            assert!(text.contains("avvio.cer"));
            assert!(text.contains("MOK enrollment"));
        }
    }

    #[test]
    fn shim_name_all_arches() {
        assert_eq!(shim_efi_name(&EfiArch::Amd64), "shimx64.efi");
        assert_eq!(shim_efi_name(&EfiArch::X86), "shimia32.efi");
        assert_eq!(shim_efi_name(&EfiArch::Arm64), "shimaa64.efi");
        assert_eq!(shim_efi_name(&EfiArch::Arm), "shimarm.efi");
    }

    #[test]
    fn mok_manager_all_arches() {
        assert_eq!(mok_manager_name(&EfiArch::Amd64), "mmx64.efi");
        assert_eq!(mok_manager_name(&EfiArch::X86), "mmia32.efi");
        assert_eq!(mok_manager_name(&EfiArch::Arm64), "mmaa64.efi");
        assert_eq!(mok_manager_name(&EfiArch::Arm), "mmarm.efi");
    }

    #[test]
    fn grub_signed_all_arches() {
        assert_eq!(grub_signed_name(&EfiArch::Amd64), "grubx64.efi");
        assert_eq!(grub_signed_name(&EfiArch::X86), "grubia32.efi");
        assert_eq!(grub_signed_name(&EfiArch::Arm64), "grubaa64.efi");
        assert_eq!(grub_signed_name(&EfiArch::Arm), "grubarm.efi");
    }

    #[test]
    fn has_binaries_partial_missing_cert() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("shimx64.efi"), b"s").unwrap();
        fs::write(tmp.path().join("mmx64.efi"), b"m").unwrap();
        fs::write(tmp.path().join("grubx64.efi"), b"g").unwrap();
        // Missing cert
        assert!(!has_secure_boot_binaries(tmp.path(), &EfiArch::Amd64));
    }

    #[test]
    fn has_binaries_partial_missing_mm() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("shimx64.efi"), b"s").unwrap();
        fs::write(tmp.path().join("grubx64.efi"), b"g").unwrap();
        fs::write(tmp.path().join(ENROLLMENT_CERT), b"c").unwrap();
        // Missing MokManager
        assert!(!has_secure_boot_binaries(tmp.path(), &EfiArch::Amd64));
    }

    #[test]
    fn has_binaries_wrong_arch() {
        let tmp = tempfile::tempdir().unwrap();
        // Create amd64 binaries
        create_fake_binaries(tmp.path(), &EfiArch::Amd64);
        // Check for arm64 — should be false
        assert!(!has_secure_boot_binaries(tmp.path(), &EfiArch::Arm64));
    }

    #[test]
    fn populate_esp_missing_mm_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("shimx64.efi"), b"s").unwrap();
        fs::write(src.join("grubx64.efi"), b"g").unwrap();
        fs::write(src.join(ENROLLMENT_CERT), b"c").unwrap();
        // No MokManager

        let esp = tmp.path().join("esp");
        fs::create_dir_all(&esp).unwrap();

        let config = SecureBootConfig {
            mode: SecureBootMode::ShimMok,
            efi_arch: EfiArch::Amd64,
            binaries_dir: Some(src),
        };
        let err = populate_secure_boot_esp(&esp, &config).unwrap_err();
        assert!(err.to_string().contains("MokManager not found"));
    }

    #[test]
    fn secure_boot_mode_debug() {
        let mode = SecureBootMode::ShimMok;
        let debug = format!("{mode:?}");
        assert_eq!(debug, "ShimMok");
    }

    #[test]
    fn secure_boot_config_debug() {
        let config = SecureBootConfig {
            mode: SecureBootMode::Disabled,
            efi_arch: EfiArch::Amd64,
            binaries_dir: None,
        };
        let debug = format!("{config:?}");
        assert!(debug.contains("Disabled"));
        assert!(debug.contains("Amd64"));
    }
}

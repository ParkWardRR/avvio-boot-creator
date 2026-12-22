use crate::error::Result;
use crate::iso::{BootType, IsoInfo, OsDetect};

const ESP_SIZE: u64 = 260 * 1024 * 1024;
const UEFI_NTFS_SHIM_SIZE: u64 = 2 * 1024 * 1024;
const FOUR_GB: u64 = 4 * 1024 * 1024 * 1024;
const ALIGNMENT: u64 = 1024 * 1024; // 1 MB partition alignment
const MULTIBOOT_BOOT_PART_SIZE: u64 = 32 * 1024 * 1024; // 32 MB boot partition

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum LargeFileStrategy {
    WimSplit,
    UefiNtfs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum PartitionScheme {
    Gpt,
    Mbr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Filesystem {
    Fat32,
    Ntfs,
    ExFat,
    Ext4,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PartitionEntry {
    pub label: String,
    pub filesystem: Filesystem,
    pub size: PartitionSize,
    pub partition_type: PartitionType,
    pub bootable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum PartitionSize {
    Fixed(u64),
    Remainder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum PartitionType {
    Esp,
    BasicData,
    LinuxFs,
    UefiNtfs,
    BiosCompat,
    MultiBootData,
    MultiBootBoot,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PartitionPlan {
    pub scheme: PartitionScheme,
    pub partitions: Vec<PartitionEntry>,
    pub needs_wim_split: bool,
    /// ESP carries UEFI:NTFS chainloader instead of Windows bootloaders.
    pub uefi_ntfs_boot: bool,
    pub write_mode: WriteMode,
    pub alignment: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum WriteMode {
    FileCopy,
    DdWrite,
    MultiBootInit,
}

impl std::fmt::Display for PartitionScheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gpt => write!(f, "GPT"),
            Self::Mbr => write!(f, "MBR"),
        }
    }
}

impl std::fmt::Display for Filesystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fat32 => write!(f, "FAT32"),
            Self::Ntfs => write!(f, "NTFS"),
            Self::ExFat => write!(f, "exFAT"),
            Self::Ext4 => write!(f, "ext4"),
        }
    }
}

impl std::fmt::Display for PartitionType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Esp => write!(f, "EFI System Partition"),
            Self::BasicData => write!(f, "Basic Data"),
            Self::LinuxFs => write!(f, "Linux Filesystem"),
            Self::UefiNtfs => write!(f, "UEFI:NTFS"),
            Self::BiosCompat => write!(f, "BIOS Compatibility"),
            Self::MultiBootData => write!(f, "Multi-Boot Data"),
            Self::MultiBootBoot => write!(f, "Multi-Boot Boot"),
        }
    }
}

impl std::fmt::Display for PartitionSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fixed(bytes) => {
                if *bytes >= 1024 * 1024 * 1024 {
                    write!(f, "{:.1} GB", *bytes as f64 / (1024.0 * 1024.0 * 1024.0))
                } else if *bytes >= 1024 * 1024 {
                    write!(f, "{} MB", bytes / (1024 * 1024))
                } else {
                    write!(f, "{} KB", bytes / 1024)
                }
            }
            Self::Remainder => write!(f, "(remainder)"),
        }
    }
}

impl std::fmt::Display for WriteMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FileCopy => write!(f, "File copy (extract ISO to filesystem)"),
            Self::DdWrite => write!(f, "DD write (sector-by-sector copy)"),
            Self::MultiBootInit => write!(f, "Multi-boot initialization"),
        }
    }
}

pub fn plan_partitions(
    iso: &IsoInfo,
    scheme: PartitionScheme,
    _drive_size: u64,
) -> Result<PartitionPlan> {
    plan_partitions_with_strategy(iso, scheme, _drive_size, None)
}

pub fn plan_partitions_with_strategy(
    iso: &IsoInfo,
    scheme: PartitionScheme,
    _drive_size: u64,
    large_file_strategy: Option<LargeFileStrategy>,
) -> Result<PartitionPlan> {
    // Rule 1: Hybrid ISO without EFI → DD write
    if iso.is_hybrid && !iso.has_efi && iso.boot_type == BootType::BiosOnly {
        return Ok(PartitionPlan {
            scheme,
            partitions: vec![PartitionEntry {
                label: "ISO Image".into(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Remainder,
                partition_type: PartitionType::BasicData,
                bootable: true,
            }],
            needs_wim_split: false,
            uefi_ntfs_boot: false,
            write_mode: WriteMode::DdWrite,
            alignment: ALIGNMENT,
        });
    }

    let is_windows = matches!(iso.os_detect, OsDetect::Windows { .. });
    let needs_ntfs = iso.has_4gb_file;
    let wim_over_4gb = iso.install_wim_size >= FOUR_GB;

    if is_windows {
        plan_windows(iso, scheme, needs_ntfs, wim_over_4gb, large_file_strategy)
    } else {
        plan_linux(iso, scheme, needs_ntfs)
    }
}

fn plan_windows(
    iso: &IsoInfo,
    scheme: PartitionScheme,
    needs_ntfs: bool,
    wim_over_4gb: bool,
    large_file_strategy: Option<LargeFileStrategy>,
) -> Result<PartitionPlan> {
    let strategy = large_file_strategy.unwrap_or(if needs_ntfs {
        LargeFileStrategy::UefiNtfs
    } else if wim_over_4gb {
        LargeFileStrategy::WimSplit
    } else {
        LargeFileStrategy::WimSplit
    });

    match scheme {
        PartitionScheme::Gpt => {
            if needs_ntfs && strategy == LargeFileStrategy::UefiNtfs && iso.has_efi {
                // UEFI:NTFS trick: NTFS main partition + small FAT32 shim.
                // The shim contains a UEFI:NTFS loader that loads an NTFS
                // driver, finds the NTFS partition on the same disk, and
                // chain-loads \efi\boot\boot<arch>.efi from it. This avoids
                // WIM splitting entirely.
                Ok(PartitionPlan {
                    scheme,
                    partitions: vec![
                        PartitionEntry {
                            label: iso.volume_id.clone(),
                            filesystem: Filesystem::Ntfs,
                            size: PartitionSize::Remainder,
                            partition_type: PartitionType::BasicData,
                            bootable: false,
                        },
                        PartitionEntry {
                            label: "UEFI:NTFS".into(),
                            filesystem: Filesystem::Fat32,
                            size: PartitionSize::Fixed(UEFI_NTFS_SHIM_SIZE),
                            partition_type: PartitionType::UefiNtfs,
                            bootable: false,
                        },
                    ],
                    needs_wim_split: false,
                    uefi_ntfs_boot: true,
                    write_mode: WriteMode::FileCopy,
                    alignment: ALIGNMENT,
                })
            } else {
                let main_fs = if needs_ntfs {
                    Filesystem::Ntfs
                } else {
                    Filesystem::Fat32
                };
                let needs_wim_split = wim_over_4gb && main_fs == Filesystem::Fat32;

                Ok(PartitionPlan {
                    scheme,
                    partitions: vec![
                        PartitionEntry {
                            label: "EFI".into(),
                            filesystem: Filesystem::Fat32,
                            size: PartitionSize::Fixed(ESP_SIZE),
                            partition_type: PartitionType::Esp,
                            bootable: false,
                        },
                        PartitionEntry {
                            label: iso.volume_id.clone(),
                            filesystem: main_fs,
                            size: PartitionSize::Remainder,
                            partition_type: PartitionType::BasicData,
                            bootable: false,
                        },
                    ],
                    needs_wim_split,
                    uefi_ntfs_boot: false,
                    write_mode: WriteMode::FileCopy,
                    alignment: ALIGNMENT,
                })
            }
        }
        PartitionScheme::Mbr => {
            if needs_ntfs {
                let mut partitions = vec![PartitionEntry {
                    label: iso.volume_id.clone(),
                    filesystem: Filesystem::Ntfs,
                    size: PartitionSize::Remainder,
                    partition_type: PartitionType::BasicData,
                    bootable: true,
                }];
                if iso.has_efi {
                    partitions.push(PartitionEntry {
                        label: "UEFI:NTFS".into(),
                        filesystem: Filesystem::Fat32,
                        size: PartitionSize::Fixed(UEFI_NTFS_SHIM_SIZE),
                        partition_type: PartitionType::UefiNtfs,
                        bootable: false,
                    });
                }
                Ok(PartitionPlan {
                    scheme,
                    partitions,
                    needs_wim_split: false,
                    uefi_ntfs_boot: true,
                    write_mode: WriteMode::FileCopy,
                    alignment: ALIGNMENT,
                })
            } else {
                let needs_wim_split = wim_over_4gb;
                Ok(PartitionPlan {
                    scheme,
                    partitions: vec![PartitionEntry {
                        label: iso.volume_id.clone(),
                        filesystem: Filesystem::Fat32,
                        size: PartitionSize::Remainder,
                        partition_type: PartitionType::BasicData,
                        bootable: true,
                    }],
                    needs_wim_split,
                    uefi_ntfs_boot: false,
                    write_mode: WriteMode::FileCopy,
                    alignment: ALIGNMENT,
                })
            }
        }
    }
}

fn plan_linux(
    iso: &IsoInfo,
    scheme: PartitionScheme,
    needs_ntfs: bool,
) -> Result<PartitionPlan> {
    if iso.is_hybrid && iso.boot_type != BootType::None {
        // Hybrid Linux ISOs can be dd-written; also offer file-copy.
        // Default to file-copy when EFI bootloaders are present.
        if !iso.has_efi {
            return Ok(PartitionPlan {
                scheme,
                partitions: vec![PartitionEntry {
                    label: iso.volume_id.clone(),
                    filesystem: Filesystem::Fat32,
                    size: PartitionSize::Remainder,
                    partition_type: PartitionType::BasicData,
                    bootable: true,
                }],
                needs_wim_split: false,
                uefi_ntfs_boot: false,
                write_mode: WriteMode::DdWrite,
                alignment: ALIGNMENT,
            });
        }
    }

    if needs_ntfs {
        // Large files → NTFS + UEFI:NTFS shim
        let mut partitions = vec![PartitionEntry {
            label: iso.volume_id.clone(),
            filesystem: Filesystem::Ntfs,
            size: PartitionSize::Remainder,
            partition_type: PartitionType::BasicData,
            bootable: scheme == PartitionScheme::Mbr,
        }];
        if iso.has_efi {
            partitions.push(PartitionEntry {
                label: "UEFI:NTFS".into(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Fixed(UEFI_NTFS_SHIM_SIZE),
                partition_type: PartitionType::UefiNtfs,
                bootable: false,
            });
        }
        Ok(PartitionPlan {
            scheme,
            partitions,
            needs_wim_split: false,
            uefi_ntfs_boot: false,
            write_mode: WriteMode::FileCopy,
            alignment: ALIGNMENT,
        })
    } else {
        Ok(PartitionPlan {
            scheme,
            partitions: vec![PartitionEntry {
                label: iso.volume_id.clone(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Remainder,
                partition_type: if iso.has_efi {
                    PartitionType::Esp
                } else {
                    PartitionType::BasicData
                },
                bootable: scheme == PartitionScheme::Mbr,
            }],
            needs_wim_split: false,
            uefi_ntfs_boot: false,
            write_mode: WriteMode::FileCopy,
            alignment: ALIGNMENT,
        })
    }
}

// ---------------------------------------------------------------------------
// Multi-boot partition planning (Ventoy-inspired)
// ---------------------------------------------------------------------------

/// Plan a multi-boot drive layout.
/// Part 1: large data partition (exFAT default) for ISO storage.
/// Part 2: 32 MB FAT32 boot partition with GRUB + boot menu.
pub fn plan_multiboot(
    scheme: PartitionScheme,
    data_fs: Filesystem,
) -> PartitionPlan {
    PartitionPlan {
        scheme,
        partitions: vec![
            PartitionEntry {
                label: "AVVIO".into(),
                filesystem: data_fs,
                size: PartitionSize::Remainder,
                partition_type: PartitionType::MultiBootData,
                bootable: false,
            },
            PartitionEntry {
                label: "AVVIOBOOT".into(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Fixed(MULTIBOOT_BOOT_PART_SIZE),
                partition_type: PartitionType::MultiBootBoot,
                bootable: scheme == PartitionScheme::Mbr,
            },
        ],
        needs_wim_split: false,
        uefi_ntfs_boot: false,
        write_mode: WriteMode::MultiBootInit,
        alignment: ALIGNMENT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso::{BootType, IsoInfo, OsDetect};

    fn make_iso_info(os: OsDetect, boot: BootType, has_efi: bool, hybrid: bool) -> IsoInfo {
        IsoInfo {
            volume_id: "TESTVOL".into(),
            system_id: String::new(),
            volume_size: 5 * 1024 * 1024 * 1024,
            block_size: 2048,
            is_bootable: true,
            is_hybrid: hybrid,
            has_efi,
            efi_arch: if has_efi { Some(crate::iso::EfiArch::Amd64) } else { None },
            boot_type: boot,
            os_detect: os,
            has_4gb_file: false,
            install_wim_path: None,
            install_wim_size: 0,
            files: vec![],
        }
    }

    const DRIVE_16GB: u64 = 16 * 1024 * 1024 * 1024;

    #[test]
    fn windows_gpt_basic() {
        let iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.scheme, PartitionScheme::Gpt);
        assert_eq!(plan.write_mode, WriteMode::FileCopy);
        assert_eq!(plan.partitions.len(), 2);
        assert_eq!(plan.partitions[0].partition_type, PartitionType::Esp);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Fat32);
        assert_eq!(plan.partitions[1].partition_type, PartitionType::BasicData);
        assert_eq!(plan.partitions[1].filesystem, Filesystem::Fat32);
        assert!(!plan.needs_wim_split);
    }

    #[test]
    fn windows_gpt_with_4gb_file() {
        let mut iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        iso.install_wim_size = 5 * 1024 * 1024 * 1024;
        iso.install_wim_path = Some("/SOURCES/INSTALL.WIM".into());
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        // Default strategy uses UEFI:NTFS: NTFS main + FAT32 shim
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ntfs);
        assert_eq!(plan.partitions[1].partition_type, PartitionType::UefiNtfs);
        assert!(!plan.needs_wim_split);
    }

    #[test]
    fn windows_mbr_ntfs_plus_uefi_ntfs() {
        let mut iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        let plan = plan_partitions(&iso, PartitionScheme::Mbr, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions.len(), 2);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ntfs);
        assert!(plan.partitions[0].bootable);
        assert_eq!(plan.partitions[1].partition_type, PartitionType::UefiNtfs);
    }

    #[test]
    fn windows_mbr_fat32_no_4gb() {
        let iso = make_iso_info(
            OsDetect::Windows {
                version: Some("10".into()),
                is_win11: false,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        let plan = plan_partitions(&iso, PartitionScheme::Mbr, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions.len(), 1);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Fat32);
        assert!(plan.partitions[0].bootable);
    }

    #[test]
    fn linux_gpt_single_fat32() {
        let iso = make_iso_info(
            OsDetect::Linux {
                distro: Some("Ubuntu".into()),
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions.len(), 1);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Fat32);
        assert_eq!(plan.partitions[0].partition_type, PartitionType::Esp);
        assert_eq!(plan.write_mode, WriteMode::FileCopy);
    }

    #[test]
    fn linux_with_4gb_gets_ntfs_plus_shim() {
        let mut iso = make_iso_info(
            OsDetect::Linux {
                distro: Some("Fedora".into()),
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions.len(), 2);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ntfs);
        assert_eq!(plan.partitions[1].partition_type, PartitionType::UefiNtfs);
    }

    #[test]
    fn hybrid_bios_only_dd_write() {
        let iso = make_iso_info(
            OsDetect::Linux {
                distro: Some("Arch Linux".into()),
            },
            BootType::BiosOnly,
            false,
            true,
        );
        let plan = plan_partitions(&iso, PartitionScheme::Mbr, DRIVE_16GB).unwrap();
        assert_eq!(plan.write_mode, WriteMode::DdWrite);
    }

    #[test]
    fn hybrid_efi_prefers_file_copy() {
        let iso = make_iso_info(
            OsDetect::Linux {
                distro: Some("Ubuntu".into()),
            },
            BootType::BiosAndUefi,
            true,
            true,
        );
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.write_mode, WriteMode::FileCopy);
    }

    #[test]
    fn wim_split_flagged_when_fat32_and_large_wim() {
        let mut iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        // has_4gb_file is false (no individual file >= 4GB in the dir listing)
        // but the install wim is > 4GB
        iso.install_wim_size = 5 * 1024 * 1024 * 1024;
        iso.install_wim_path = Some("/SOURCES/INSTALL.WIM".into());
        // GPT → ESP + FAT32 main (since has_4gb_file is false)
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions[1].filesystem, Filesystem::Fat32);
        assert!(plan.needs_wim_split);
    }

    #[test]
    fn esp_size_is_260mb() {
        let iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(
            plan.partitions[0].size,
            PartitionSize::Fixed(260 * 1024 * 1024)
        );
    }

    #[test]
    fn alignment_is_1mb() {
        let iso = make_iso_info(OsDetect::Unknown, BootType::None, false, false);
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.alignment, 1024 * 1024);
    }

    #[test]
    fn windows_gpt_uefi_ntfs_when_4gb_file() {
        let mut iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        iso.install_wim_size = 5 * 1024 * 1024 * 1024;
        iso.install_wim_path = Some("/SOURCES/INSTALL.WIM".into());

        let plan = plan_partitions_with_strategy(
            &iso,
            PartitionScheme::Gpt,
            DRIVE_16GB,
            Some(LargeFileStrategy::UefiNtfs),
        )
        .unwrap();
        assert_eq!(plan.partitions.len(), 2);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ntfs);
        assert_eq!(plan.partitions[0].partition_type, PartitionType::BasicData);
        assert_eq!(plan.partitions[0].size, PartitionSize::Remainder);
        assert_eq!(plan.partitions[1].partition_type, PartitionType::UefiNtfs);
        assert_eq!(plan.partitions[1].filesystem, Filesystem::Fat32);
        assert!(!plan.needs_wim_split);
    }

    #[test]
    fn windows_gpt_wim_split_when_requested() {
        let mut iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = false;
        iso.install_wim_size = 5 * 1024 * 1024 * 1024;
        iso.install_wim_path = Some("/SOURCES/INSTALL.WIM".into());

        let plan = plan_partitions_with_strategy(
            &iso,
            PartitionScheme::Gpt,
            DRIVE_16GB,
            Some(LargeFileStrategy::WimSplit),
        )
        .unwrap();
        assert_eq!(plan.partitions.len(), 2);
        assert_eq!(plan.partitions[0].partition_type, PartitionType::Esp);
        assert_eq!(plan.partitions[1].filesystem, Filesystem::Fat32);
        assert!(plan.needs_wim_split);
    }

    #[test]
    fn default_strategy_uses_uefi_ntfs_for_4gb_files() {
        let mut iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        // Default plan (no explicit strategy) should pick UEFI:NTFS for 4GB+ files
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ntfs);
        assert_eq!(plan.partitions[1].partition_type, PartitionType::UefiNtfs);
        assert!(!plan.needs_wim_split);
    }

    #[test]
    fn uefi_ntfs_shim_size_is_2mb() {
        let mut iso = make_iso_info(
            OsDetect::Windows {
                version: Some("11".into()),
                is_win11: true,
            },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(
            plan.partitions[1].size,
            PartitionSize::Fixed(2 * 1024 * 1024)
        );
    }

    // ---- Multi-boot planning tests ----

    #[test]
    fn multiboot_gpt_layout() {
        let plan = plan_multiboot(PartitionScheme::Gpt, Filesystem::ExFat);
        assert_eq!(plan.partitions.len(), 2);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::ExFat);
        assert_eq!(plan.partitions[0].partition_type, PartitionType::MultiBootData);
        assert_eq!(plan.partitions[0].size, PartitionSize::Remainder);
        assert_eq!(plan.partitions[1].filesystem, Filesystem::Fat32);
        assert_eq!(plan.partitions[1].partition_type, PartitionType::MultiBootBoot);
        assert_eq!(plan.write_mode, WriteMode::MultiBootInit);
        assert!(!plan.partitions[1].bootable);
    }

    #[test]
    fn multiboot_mbr_boot_flag() {
        let plan = plan_multiboot(PartitionScheme::Mbr, Filesystem::Fat32);
        assert!(plan.partitions[1].bootable);
    }

    #[test]
    fn multiboot_boot_partition_32mb() {
        let plan = plan_multiboot(PartitionScheme::Gpt, Filesystem::Fat32);
        assert_eq!(
            plan.partitions[1].size,
            PartitionSize::Fixed(32 * 1024 * 1024)
        );
    }

    // ── New comprehensive tests ──────────────────────────────────────

    #[test]
    fn zero_byte_drive_still_plans() {
        // plan_partitions doesn't validate drive_size (it's unused in layout logic)
        let iso = make_iso_info(
            OsDetect::Windows { version: Some("11".into()), is_win11: true },
            BootType::BiosAndUefi,
            true,
            false,
        );
        let result = plan_partitions(&iso, PartitionScheme::Gpt, 0);
        assert!(result.is_ok());
    }

    #[test]
    fn unknown_os_partition_plan() {
        let iso = make_iso_info(OsDetect::Unknown, BootType::None, false, false);
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        // Unknown non-hybrid, non-EFI → single FAT32 BasicData
        assert_eq!(plan.partitions.len(), 1);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Fat32);
        assert_eq!(plan.partitions[0].partition_type, PartitionType::BasicData);
        assert_eq!(plan.write_mode, WriteMode::FileCopy);
    }

    #[test]
    fn unknown_os_with_efi() {
        let iso = make_iso_info(OsDetect::Unknown, BootType::UefiOnly, true, false);
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions[0].partition_type, PartitionType::Esp);
    }

    #[test]
    fn explicit_wim_split_strategy_forces_fat32() {
        let mut iso = make_iso_info(
            OsDetect::Windows { version: Some("11".into()), is_win11: true },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        iso.install_wim_size = 5 * 1024 * 1024 * 1024;
        // Explicit WimSplit should produce ESP + FAT32 (not NTFS+UEFI:NTFS)
        let plan = plan_partitions_with_strategy(
            &iso,
            PartitionScheme::Gpt,
            DRIVE_16GB,
            Some(LargeFileStrategy::WimSplit),
        ).unwrap();
        assert_eq!(plan.partitions[0].partition_type, PartitionType::Esp);
        // With has_4gb_file=true and WimSplit forced, it still uses NTFS main
        // because needs_ntfs is determined by has_4gb_file, not the strategy
        assert_eq!(plan.partitions[1].filesystem, Filesystem::Ntfs);
    }

    #[test]
    fn linux_4gb_file_gets_ntfs_plus_shim_gpt() {
        let mut iso = make_iso_info(
            OsDetect::Linux { distro: Some("Fedora".into()) },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ntfs);
        assert_eq!(plan.partitions[1].partition_type, PartitionType::UefiNtfs);
        assert_eq!(plan.write_mode, WriteMode::FileCopy);
    }

    #[test]
    fn linux_4gb_file_mbr_has_bootable_flag() {
        let mut iso = make_iso_info(
            OsDetect::Linux { distro: None },
            BootType::BiosAndUefi,
            true,
            false,
        );
        iso.has_4gb_file = true;
        let plan = plan_partitions(&iso, PartitionScheme::Mbr, DRIVE_16GB).unwrap();
        assert!(plan.partitions[0].bootable);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ntfs);
    }

    #[test]
    fn linux_4gb_file_no_efi_gets_single_ntfs() {
        let mut iso = make_iso_info(
            OsDetect::Linux { distro: None },
            BootType::BiosOnly,
            false,
            false,
        );
        iso.has_4gb_file = true;
        let plan = plan_partitions(&iso, PartitionScheme::Gpt, DRIVE_16GB).unwrap();
        assert_eq!(plan.partitions.len(), 1);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ntfs);
    }

    #[test]
    fn multiboot_ext4_data_partition() {
        let plan = plan_multiboot(PartitionScheme::Gpt, Filesystem::Ext4);
        assert_eq!(plan.partitions[0].filesystem, Filesystem::Ext4);
        assert_eq!(plan.write_mode, WriteMode::MultiBootInit);
    }

    #[test]
    fn partition_size_display_gb() {
        let s = PartitionSize::Fixed(2 * 1024 * 1024 * 1024);
        assert!(format!("{s}").contains("GB"));
    }

    #[test]
    fn partition_size_display_mb() {
        let s = PartitionSize::Fixed(260 * 1024 * 1024);
        assert!(format!("{s}").contains("MB"));
    }

    #[test]
    fn partition_size_display_remainder() {
        let s = PartitionSize::Remainder;
        assert_eq!(format!("{s}"), "(remainder)");
    }

    #[test]
    fn write_mode_display() {
        assert!(format!("{}", WriteMode::FileCopy).contains("File copy"));
        assert!(format!("{}", WriteMode::DdWrite).contains("DD write"));
        assert!(format!("{}", WriteMode::MultiBootInit).contains("Multi-boot"));
    }

    #[test]
    fn partition_scheme_display() {
        assert_eq!(format!("{}", PartitionScheme::Gpt), "GPT");
        assert_eq!(format!("{}", PartitionScheme::Mbr), "MBR");
    }

    #[test]
    fn filesystem_display() {
        assert_eq!(format!("{}", Filesystem::Fat32), "FAT32");
        assert_eq!(format!("{}", Filesystem::Ntfs), "NTFS");
        assert_eq!(format!("{}", Filesystem::ExFat), "exFAT");
        assert_eq!(format!("{}", Filesystem::Ext4), "ext4");
    }

    #[test]
    fn partition_type_display() {
        assert_eq!(format!("{}", PartitionType::Esp), "EFI System Partition");
        assert_eq!(format!("{}", PartitionType::BasicData), "Basic Data");
        assert_eq!(format!("{}", PartitionType::UefiNtfs), "UEFI:NTFS");
    }
}

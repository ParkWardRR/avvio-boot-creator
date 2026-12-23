use crate::error::{Error, Result};
use crate::partition::{
    Filesystem, PartitionEntry, PartitionPlan, PartitionScheme, PartitionSize, PartitionType,
    WriteMode,
};
use std::fs;
use std::path::Path;

const BOOT_PARTITION_SIZE: u64 = 64 * 1024 * 1024;
const ESP_SIZE: u64 = 260 * 1024 * 1024;
const ALIGNMENT: u64 = 1024 * 1024;
const GRUB_DIR: &str = "boot/grub";
const ISO_DIR: &str = "isos";

#[derive(Debug, Clone, serde::Serialize)]
pub struct IsoEntry {
    pub filename: String,
    pub label: String,
    pub size: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MultiBootPlan {
    pub partition_plan: PartitionPlan,
    pub isos: Vec<IsoEntry>,
}

pub fn plan_multiboot(
    scheme: PartitionScheme,
    isos: &[IsoEntry],
) -> Result<MultiBootPlan> {
    let partitions = match scheme {
        PartitionScheme::Gpt => vec![
            PartitionEntry {
                label: "EFI".into(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Fixed(ESP_SIZE),
                partition_type: PartitionType::Esp,
                bootable: false,
            },
            PartitionEntry {
                label: "AVVIO_BOOT".into(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Fixed(BOOT_PARTITION_SIZE),
                partition_type: PartitionType::BasicData,
                bootable: false,
            },
            PartitionEntry {
                label: "AVVIO_DATA".into(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Remainder,
                partition_type: PartitionType::BasicData,
                bootable: false,
            },
        ],
        PartitionScheme::Mbr => vec![
            PartitionEntry {
                label: "AVVIO_BOOT".into(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Fixed(BOOT_PARTITION_SIZE + ESP_SIZE),
                partition_type: PartitionType::Esp,
                bootable: true,
            },
            PartitionEntry {
                label: "AVVIO_DATA".into(),
                filesystem: Filesystem::Fat32,
                size: PartitionSize::Remainder,
                partition_type: PartitionType::BasicData,
                bootable: false,
            },
        ],
    };

    Ok(MultiBootPlan {
        partition_plan: PartitionPlan {
            scheme,
            partitions,
            needs_wim_split: false,
            uefi_ntfs_boot: false,
            write_mode: WriteMode::FileCopy,
            alignment: ALIGNMENT,
        },
        isos: isos.to_vec(),
    })
}

fn grub_boot_params(lower_filename: &str) -> (Option<&'static str>, Option<&'static str>, &'static str) {
    if lower_filename.contains("ubuntu") || lower_filename.contains("pop")
        || lower_filename.contains("elementary") || lower_filename.contains("zorin")
    {
        (Some("/casper/vmlinuz"), Some("/casper/initrd"), "boot=casper quiet splash ---")
    } else if lower_filename.contains("mint") {
        (Some("/casper/vmlinuz"), Some("/casper/initrd"), "boot=casper quiet splash ---")
    } else if lower_filename.contains("debian") || lower_filename.contains("kali") {
        (Some("/live/vmlinuz"), Some("/live/initrd.img"), "boot=live components quiet splash")
    } else if lower_filename.contains("fedora") {
        (Some("/images/pxeboot/vmlinuz"), Some("/images/pxeboot/initrd.img"), "root=live:CDLABEL=Fedora rd.live.image")
    } else if lower_filename.contains("opensuse") {
        (Some("/boot/x86_64/loader/linux"), Some("/boot/x86_64/loader/initrd"), "splash=silent quiet")
    } else if lower_filename.contains("manjaro") {
        (Some("/boot/vmlinuz-x86_64"), Some("/boot/initramfs-x86_64.img"), "misobasedir=manjaro misolabel=MANJARO quiet splash")
    } else if lower_filename.contains("arch") {
        (Some("/arch/boot/x86_64/vmlinuz-linux"), Some("/arch/boot/x86_64/initramfs-linux.img"), "img_dev=/dev/disk/by-label/AVVIO_DATA img_loop=$isofile")
    } else if lower_filename.contains("nixos") {
        (Some("/boot/bzImage"), Some("/boot/initrd"), "init=/nix/store/*/init")
    } else {
        (None, None, "")
    }
}

pub fn generate_grub_config(isos: &[IsoEntry]) -> String {
    let mut cfg = String::new();
    cfg.push_str("set default=0\n");
    cfg.push_str("set timeout=10\n");
    cfg.push_str("set gfxmode=auto\n");
    cfg.push_str("insmod all_video\n");
    cfg.push_str("insmod gfxterm\n");
    cfg.push_str("terminal_output gfxterm\n");
    cfg.push_str("\n");
    cfg.push_str("set iso_dir=/isos\n");
    cfg.push_str("\n");

    for (i, iso) in isos.iter().enumerate() {
        let lower = iso.filename.to_ascii_lowercase();
        let label = iso.label.replace('"', "'");
        let (kernel, initrd, params) = grub_boot_params(&lower);

        cfg.push_str(&format!("menuentry \"{label}\" {{\n"));
        cfg.push_str(&format!("    set isofile=$iso_dir/{}\n", iso.filename));
        cfg.push_str("    loopback loop $isofile\n");
        if let (Some(k), Some(i_path)) = (kernel, initrd) {
            cfg.push_str(&format!("    linux (loop){k} {params} iso-scan/filename=$isofile quiet splash ---\n"));
            cfg.push_str(&format!("    initrd (loop){i_path}\n"));
        } else {
            cfg.push_str("    chainloader (loop)+1\n");
        }
        cfg.push_str("}\n");
        if i < isos.len() - 1 {
            cfg.push_str("\n");
        }
    }

    cfg
}

pub fn generate_grub_config_loopback(isos: &[IsoEntry]) -> String {
    let mut cfg = String::new();
    cfg.push_str("set default=0\n");
    cfg.push_str("set timeout=10\n");
    cfg.push_str("set gfxmode=auto\n");
    cfg.push_str("insmod all_video\n");
    cfg.push_str("insmod gfxterm\n");
    cfg.push_str("insmod loopback\n");
    cfg.push_str("insmod iso9660\n");
    cfg.push_str("insmod fat\n");
    cfg.push_str("insmod ntfs\n");
    cfg.push_str("insmod ext2\n");
    cfg.push_str("terminal_output gfxterm\n");
    cfg.push_str("\n");
    cfg.push_str("set iso_dir=/isos\n");
    cfg.push_str("\n");

    for (i, iso) in isos.iter().enumerate() {
        let filename = &iso.filename;
        let label = iso.label.replace('"', "'");
        let lower = filename.to_ascii_lowercase();

        let (kernel, initrd, params) = grub_boot_params(&lower);
        cfg.push_str(&format!("menuentry \"{label}\" {{\n"));
        cfg.push_str(&format!("    set isofile=$iso_dir/{filename}\n"));
        cfg.push_str("    loopback loop $isofile\n");
        if let (Some(k), Some(i)) = (kernel, initrd) {
            cfg.push_str(&format!("    linux (loop){k} {params} iso-scan/filename=$isofile\n"));
            cfg.push_str(&format!("    initrd (loop){i}\n"));
        } else {
            cfg.push_str("    chainloader (loop)+1\n");
        }
        cfg.push_str("}\n");

        if i < isos.len() - 1 {
            cfg.push_str("\n");
        }
    }

    cfg
}

pub fn setup_boot_partition(
    boot_root: &Path,
    isos: &[IsoEntry],
) -> Result<Vec<String>> {
    let mut actions = Vec::new();

    let grub_dir = boot_root.join(GRUB_DIR);
    fs::create_dir_all(&grub_dir).map_err(Error::Io)?;

    let iso_dir = boot_root.join(ISO_DIR);
    fs::create_dir_all(&iso_dir).map_err(Error::Io)?;

    let config = generate_grub_config_loopback(isos);
    let config_path = grub_dir.join("grub.cfg");
    fs::write(&config_path, config.as_bytes()).map_err(Error::Io)?;
    actions.push(format!(
        "wrote GRUB config with {} ISO entries",
        isos.len()
    ));

    Ok(actions)
}

/// Build an ISO catalog from files already present in an `isos/` directory.
pub fn scan_iso_directory(iso_dir: &Path) -> Result<Vec<IsoEntry>> {
    let mut entries = Vec::new();

    if !iso_dir.is_dir() {
        return Ok(entries);
    }

    let read = fs::read_dir(iso_dir).map_err(Error::Io)?;
    for entry in read {
        let entry = entry.map_err(Error::Io)?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".iso") && !lower.ends_with(".img") {
            continue;
        }
        let meta = entry.metadata().map_err(Error::Io)?;
        let label = name
            .rsplit('.')
            .last()
            .unwrap_or(&name)
            .replace(['_', '-'], " ");
        entries.push(IsoEntry {
            filename: name,
            label,
            size: meta.len(),
        });
    }

    entries.sort_by(|a, b| a.filename.cmp(&b.filename));
    Ok(entries)
}

pub fn total_iso_size(isos: &[IsoEntry]) -> u64 {
    isos.iter().map(|e| e.size).sum()
}

pub fn minimum_drive_size(isos: &[IsoEntry], scheme: PartitionScheme) -> u64 {
    let overhead = match scheme {
        PartitionScheme::Gpt => ESP_SIZE + BOOT_PARTITION_SIZE + 34 * 512 * 2,
        PartitionScheme::Mbr => BOOT_PARTITION_SIZE + ESP_SIZE + 512,
    };
    let iso_total = total_iso_size(isos);
    let extra = 64 * 1024 * 1024;
    overhead + iso_total + extra
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_isos() -> Vec<IsoEntry> {
        vec![
            IsoEntry {
                filename: "ubuntu-24.04-desktop-amd64.iso".into(),
                label: "Ubuntu 24.04".into(),
                size: 5 * 1024 * 1024 * 1024,
            },
            IsoEntry {
                filename: "fedora-41-workstation-x86_64.iso".into(),
                label: "Fedora 41".into(),
                size: 2 * 1024 * 1024 * 1024,
            },
        ]
    }

    #[test]
    fn plan_gpt_has_three_partitions() {
        let plan = plan_multiboot(PartitionScheme::Gpt, &sample_isos()).unwrap();
        assert_eq!(plan.partition_plan.partitions.len(), 3);
        assert_eq!(
            plan.partition_plan.partitions[0].partition_type,
            PartitionType::Esp,
        );
        assert_eq!(plan.partition_plan.partitions[1].label, "AVVIO_BOOT");
        assert_eq!(plan.partition_plan.partitions[2].label, "AVVIO_DATA");
        assert_eq!(
            plan.partition_plan.partitions[2].size,
            PartitionSize::Remainder,
        );
    }

    #[test]
    fn plan_mbr_has_two_partitions() {
        let plan = plan_multiboot(PartitionScheme::Mbr, &sample_isos()).unwrap();
        assert_eq!(plan.partition_plan.partitions.len(), 2);
        assert!(plan.partition_plan.partitions[0].bootable);
    }

    #[test]
    fn grub_config_has_menu_entries() {
        let isos = sample_isos();
        let cfg = generate_grub_config(&isos);
        assert!(cfg.contains("Ubuntu 24.04"));
        assert!(cfg.contains("Fedora 41"));
        assert!(cfg.contains("menuentry"));
        assert!(cfg.contains("loopback loop"));
    }

    #[test]
    fn grub_config_loopback_detects_distro() {
        let isos = sample_isos();
        let cfg = generate_grub_config_loopback(&isos);
        assert!(cfg.contains("casper/vmlinuz"));
        assert!(cfg.contains("pxeboot/vmlinuz"));
        assert!(cfg.contains("insmod loopback"));
    }

    #[test]
    fn grub_config_arch_linux() {
        let isos = vec![IsoEntry {
            filename: "archlinux-2024.12.01-x86_64.iso".into(),
            label: "Arch Linux".into(),
            size: 1024 * 1024 * 1024,
        }];
        let cfg = generate_grub_config_loopback(&isos);
        assert!(cfg.contains("arch/boot/x86_64"));
        assert!(cfg.contains("AVVIO_DATA"));
    }

    #[test]
    fn grub_config_generic_iso() {
        let isos = vec![IsoEntry {
            filename: "mystery-os.iso".into(),
            label: "Mystery OS".into(),
            size: 1024 * 1024 * 1024,
        }];
        let cfg = generate_grub_config_loopback(&isos);
        assert!(cfg.contains("chainloader"));
    }

    #[test]
    fn setup_boot_partition_creates_structure() {
        let tmp = tempfile::tempdir().unwrap();
        let isos = sample_isos();
        let actions = setup_boot_partition(tmp.path(), &isos).unwrap();
        assert!(!actions.is_empty());
        assert!(tmp.path().join("boot/grub/grub.cfg").is_file());
        assert!(tmp.path().join("isos").is_dir());

        let cfg = std::fs::read_to_string(tmp.path().join("boot/grub/grub.cfg")).unwrap();
        assert!(cfg.contains("Ubuntu 24.04"));
    }

    #[test]
    fn scan_iso_directory_finds_isos() {
        let tmp = tempfile::tempdir().unwrap();
        let iso_dir = tmp.path().join("isos");
        std::fs::create_dir_all(&iso_dir).unwrap();
        std::fs::write(iso_dir.join("test.iso"), vec![0u8; 1024]).unwrap();
        std::fs::write(iso_dir.join("test.txt"), "not an iso").unwrap();
        std::fs::write(iso_dir.join("disk.img"), vec![0u8; 512]).unwrap();

        let entries = scan_iso_directory(&iso_dir).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.filename == "test.iso"));
        assert!(entries.iter().any(|e| e.filename == "disk.img"));
        assert!(entries.iter().all(|e| e.filename != "test.txt"));
    }

    #[test]
    fn scan_missing_directory_returns_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let entries = scan_iso_directory(&tmp.path().join("nonexistent")).unwrap();
        assert!(entries.is_empty());
    }

    #[test]
    fn total_iso_size_sums() {
        let isos = sample_isos();
        let total = total_iso_size(&isos);
        assert_eq!(total, 7 * 1024 * 1024 * 1024);
    }

    #[test]
    fn minimum_drive_size_exceeds_isos() {
        let isos = sample_isos();
        let min = minimum_drive_size(&isos, PartitionScheme::Gpt);
        assert!(min > total_iso_size(&isos));
    }

    #[test]
    fn label_escapes_quotes_in_grub() {
        let isos = vec![IsoEntry {
            filename: "test.iso".into(),
            label: "My \"Test\" OS".into(),
            size: 1024,
        }];
        let cfg = generate_grub_config(&isos);
        assert!(!cfg.contains("\"Test\""));
        assert!(cfg.contains("'Test'"));
    }

    #[test]
    fn plan_multiboot_empty_list() {
        let plan = plan_multiboot(PartitionScheme::Gpt, &[]).unwrap();
        assert_eq!(plan.isos.len(), 0);
        assert_eq!(plan.partition_plan.partitions.len(), 3);
    }

    #[test]
    fn plan_multiboot_single_iso() {
        let isos = vec![IsoEntry {
            filename: "single.iso".into(),
            label: "Single".into(),
            size: 1024 * 1024 * 1024,
        }];
        let plan = plan_multiboot(PartitionScheme::Gpt, &isos).unwrap();
        assert_eq!(plan.isos.len(), 1);
        assert_eq!(plan.partition_plan.partitions.len(), 3);
    }

    #[test]
    fn plan_multiboot_mbr_single_iso() {
        let isos = vec![IsoEntry {
            filename: "single.iso".into(),
            label: "Single".into(),
            size: 1024 * 1024 * 1024,
        }];
        let plan = plan_multiboot(PartitionScheme::Mbr, &isos).unwrap();
        assert_eq!(plan.isos.len(), 1);
        assert_eq!(plan.partition_plan.partitions.len(), 2);
    }

    #[test]
    fn scan_mixed_extensions() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("mixed");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("linux.iso"), vec![0u8; 1024]).unwrap();
        std::fs::write(dir.join("disk.img"), vec![0u8; 2048]).unwrap();
        std::fs::write(dir.join("readme.txt"), "not an image").unwrap();
        std::fs::write(dir.join("notes.md"), "also not").unwrap();
        std::fs::create_dir_all(dir.join("subdir")).unwrap();

        let entries = scan_iso_directory(&dir).unwrap();
        assert_eq!(entries.len(), 2);
        let filenames: Vec<&str> = entries.iter().map(|e| e.filename.as_str()).collect();
        assert!(filenames.contains(&"linux.iso"));
        assert!(filenames.contains(&"disk.img"));
    }

    #[test]
    fn setup_on_existing_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let isos = sample_isos();

        // First setup
        setup_boot_partition(tmp.path(), &isos).unwrap();
        assert!(tmp.path().join("boot/grub/grub.cfg").is_file());

        // Second setup on same dir — should overwrite grub.cfg
        let more_isos = vec![IsoEntry {
            filename: "debian.iso".into(),
            label: "Debian".into(),
            size: 3 * 1024 * 1024 * 1024,
        }];
        setup_boot_partition(tmp.path(), &more_isos).unwrap();

        let cfg = std::fs::read_to_string(tmp.path().join("boot/grub/grub.cfg")).unwrap();
        assert!(cfg.contains("Debian"));
        // Old entries should be replaced
        assert!(!cfg.contains("Ubuntu 24.04"));
    }

    #[test]
    fn minimum_drive_size_zero_isos() {
        let min_gpt = minimum_drive_size(&[], PartitionScheme::Gpt);
        let min_mbr = minimum_drive_size(&[], PartitionScheme::Mbr);
        // Should still have overhead + 64MB extra
        assert!(min_gpt > 0);
        assert!(min_mbr > 0);
        assert!(min_gpt >= ESP_SIZE + BOOT_PARTITION_SIZE + 64 * 1024 * 1024);
    }

    #[test]
    fn total_iso_size_empty() {
        assert_eq!(total_iso_size(&[]), 0);
    }

    #[test]
    fn grub_config_many_isos() {
        let isos: Vec<IsoEntry> = (0..12)
            .map(|i| IsoEntry {
                filename: format!("distro-{i}.iso"),
                label: format!("Distro {i}"),
                size: 1024 * 1024 * 1024,
            })
            .collect();
        let cfg = generate_grub_config_loopback(&isos);
        for i in 0..12 {
            assert!(cfg.contains(&format!("Distro {i}")));
            assert!(cfg.contains(&format!("distro-{i}.iso")));
        }
        // Should have 12 menuentry blocks
        assert_eq!(cfg.matches("menuentry").count(), 12);
    }

    #[test]
    fn grub_config_special_chars_in_filename() {
        let isos = vec![IsoEntry {
            filename: "My Linux (2024).iso".into(),
            label: "My Linux (2024)".into(),
            size: 1024 * 1024 * 1024,
        }];
        let cfg = generate_grub_config_loopback(&isos);
        assert!(cfg.contains("My Linux (2024).iso"));
        assert!(cfg.contains("menuentry"));
    }

    #[test]
    fn grub_config_loopback_quotes_escape() {
        let isos = vec![IsoEntry {
            filename: "test.iso".into(),
            label: "Some \"Quoted\" Name".into(),
            size: 1024,
        }];
        let cfg = generate_grub_config_loopback(&isos);
        assert!(!cfg.contains("\"Quoted\""));
        assert!(cfg.contains("'Quoted'"));
    }

    #[test]
    fn generate_grub_config_basic_has_preamble() {
        let isos = sample_isos();
        let cfg = generate_grub_config(&isos);
        assert!(cfg.contains("set default=0"));
        assert!(cfg.contains("set timeout=10"));
        assert!(cfg.contains("set gfxmode=auto"));
        assert!(cfg.contains("set iso_dir=/isos"));
    }

    #[test]
    fn generate_grub_config_loopback_has_modules() {
        let isos = sample_isos();
        let cfg = generate_grub_config_loopback(&isos);
        assert!(cfg.contains("insmod loopback"));
        assert!(cfg.contains("insmod iso9660"));
        assert!(cfg.contains("insmod fat"));
        assert!(cfg.contains("insmod ntfs"));
        assert!(cfg.contains("insmod ext2"));
    }

    #[test]
    fn grub_config_pop_os() {
        let isos = vec![IsoEntry {
            filename: "pop-os_22.04_amd64.iso".into(),
            label: "Pop OS".into(),
            size: 2 * 1024 * 1024 * 1024,
        }];
        let cfg = generate_grub_config_loopback(&isos);
        // Pop OS should use casper path (same as Ubuntu)
        assert!(cfg.contains("casper/vmlinuz"));
    }

    #[test]
    fn grub_config_mint() {
        let isos = vec![IsoEntry {
            filename: "linuxmint-21.3-cinnamon-64bit.iso".into(),
            label: "Linux Mint".into(),
            size: 2 * 1024 * 1024 * 1024,
        }];
        let cfg = generate_grub_config_loopback(&isos);
        assert!(cfg.contains("casper/vmlinuz"));
    }

    #[test]
    fn iso_entry_label_from_filename() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("isos");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("my_cool-distro.iso"), vec![0u8; 512]).unwrap();

        let entries = scan_iso_directory(&dir).unwrap();
        assert_eq!(entries.len(), 1);
        // Underscores and hyphens in stem get replaced with spaces
        assert_eq!(entries[0].label, "my cool distro");
    }

    #[test]
    fn multiboot_plan_preserves_iso_order() {
        let isos = vec![
            IsoEntry { filename: "z-last.iso".into(), label: "Z".into(), size: 100 },
            IsoEntry { filename: "a-first.iso".into(), label: "A".into(), size: 200 },
        ];
        let plan = plan_multiboot(PartitionScheme::Gpt, &isos).unwrap();
        assert_eq!(plan.isos[0].label, "Z");
        assert_eq!(plan.isos[1].label, "A");
    }
}

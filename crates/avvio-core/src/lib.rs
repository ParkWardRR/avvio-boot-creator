pub mod download;
pub mod error;
pub mod extract;
pub mod fat32;
pub mod gpt;
pub mod iso;
pub mod linux_download;
pub mod mbr;
pub mod md5sum;
pub mod multiboot;
pub mod partition;
pub mod rpi;
pub mod secure_boot;
pub mod unattend;
pub mod uefi_ntfs;
pub mod vm_image;
pub mod win11;
pub mod wim;

pub use fat32::{Fat32Params, OffsetWriter, populate_fat32};
pub use gpt::{
    GptPartitionEntry, GptTable, ATTR_NO_DRIVE_LETTER, GUID_BASIC_DATA, GUID_ESP, GUID_LINUX_FS,
};
pub use mbr::{
    MbrPartitionEntry, MbrTable, PT_ESP, PT_FAT32_LBA, PT_LINUX, PT_NTFS, write_mbr,
};
pub use download::{
    Arch, DownloadLink, DownloadSession, LanguageOption, WindowsEdition, EDITIONS, download_iso,
    find_edition, verify_download,
};
pub use error::{Error, Result};
pub use linux_download::{LinuxDistro, ResolvedDownload, fetch_checksum, find_distro, list_distros, resolve_download};
pub use extract::{dd_write, dd_write_cancellable, extract_iso_files};
pub use iso::{BootType, EfiArch, IsoFile, IsoInfo, OsDetect, parse_iso};
pub use md5sum::update_md5sum_manifest;
pub use multiboot::{
    IsoEntry, MultiBootPlan, generate_grub_config_loopback, minimum_drive_size,
    plan_multiboot, scan_iso_directory, setup_boot_partition, total_iso_size,
};
pub use partition::{
    Filesystem, LargeFileStrategy, PartitionEntry, PartitionPlan, PartitionScheme, PartitionSize,
    PartitionType, WriteMode, plan_partitions, plan_partitions_with_strategy,
};
pub use secure_boot::{
    SecureBootConfig, SecureBootMode, enrollment_instructions, has_secure_boot_binaries,
    has_signing_tools, is_microsoft_signable, populate_secure_boot_esp,
};
pub use uefi_ntfs::{
    has_uefi_ntfs_binaries, populate_shim_partition, uefi_ntfs_shim_size,
};
pub use vm_image::{
    CHS, ImageFormat, VhdFooter, convert_raw_to_format, detect_format, finalize_vhd,
    finalize_vmdk, format_needs_qemu_img, generate_vmdk_descriptor, has_qemu_img,
};
pub use rpi::{RpiBootConfig, decompress_xz, generate_boot_config, generate_config_txt, is_rpi_image};
pub use unattend::{UnattendConfig, UnattendFormat, detect_format as detect_unattend_format, generate_unattend};
pub use wim::{WIM_SPLIT_SIZE, split_wim, split_wim_with_part_size};
pub use win11::{
    LocalAccount, Win11BypassOptions, apply_bypass_to_extracted_files, generate_unattend_xml,
    swap_ms2023_bootloaders,
};

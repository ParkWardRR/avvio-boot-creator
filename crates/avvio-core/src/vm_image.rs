use crate::error::{Error, Result};
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Raw,
    Vhd,
    Vmdk,
    Qcow2,
    Vhdx,
}

impl std::fmt::Display for ImageFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageFormat::Raw => write!(f, "raw"),
            ImageFormat::Vhd => write!(f, "vhd"),
            ImageFormat::Vmdk => write!(f, "vmdk"),
            ImageFormat::Qcow2 => write!(f, "qcow2"),
            ImageFormat::Vhdx => write!(f, "vhdx"),
        }
    }
}

pub fn detect_format(path: &Path) -> Option<ImageFormat> {
    path.extension()
        .and_then(|e| e.to_str())
        .and_then(|ext| match ext.to_ascii_lowercase().as_str() {
            "img" | "raw" => Some(ImageFormat::Raw),
            "vhd" => Some(ImageFormat::Vhd),
            "vmdk" => Some(ImageFormat::Vmdk),
            "qcow2" => Some(ImageFormat::Qcow2),
            "vhdx" => Some(ImageFormat::Vhdx),
            _ => None,
        })
}

pub fn format_needs_qemu_img(format: ImageFormat) -> bool {
    matches!(format, ImageFormat::Qcow2 | ImageFormat::Vhdx)
}

// ── CHS geometry ────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
pub struct CHS {
    pub cylinders: u16,
    pub heads: u8,
    pub sectors: u8,
}

fn compute_chs(disk_size: u64) -> CHS {
    let total_sectors = disk_size / 512;
    let max_sectors: u64 = 65535 * 16 * 255;

    if total_sectors > max_sectors {
        return CHS { cylinders: 65535, heads: 16, sectors: 255 };
    }

    if total_sectors >= 65535 * 16 * 63 {
        return CHS { cylinders: 65535, heads: 16, sectors: 255 };
    }

    let mut spt: u64 = 17;
    let mut cth = total_sectors / spt;
    let mut heads = (cth + 1023) / 1024;
    if heads < 4 {
        heads = 4;
    }

    if cth >= heads * 1024 || heads > 16 {
        spt = 31;
        heads = 16;
        cth = total_sectors / spt;
    }

    if cth >= heads * 1024 {
        spt = 63;
        heads = 16;
        cth = total_sectors / spt;
    }

    let cyls = cth / heads;

    CHS {
        cylinders: cyls.min(65535) as u16,
        heads: heads as u8,
        sectors: spt as u8,
    }
}

// ── VHD Fixed format ────────────────────────────────────────────────

const VHD_COOKIE: &[u8; 8] = b"conectix";
const VHD_FEATURES: u32 = 0x0000_0002;
const VHD_FORMAT_VERSION: u32 = 0x0001_0000;
const VHD_DATA_OFFSET_FIXED: u64 = 0xFFFF_FFFF_FFFF_FFFF;
const VHD_CREATOR_APP: &[u8; 4] = b"avvo";
const VHD_CREATOR_VERSION: u32 = 0x0001_0000;
const VHD_DISK_TYPE_FIXED: u32 = 2;
const VHD_FOOTER_SIZE: usize = 512;
const VHD_CHECKSUM_OFFSET: usize = 64;

pub struct VhdFooter {
    pub disk_size: u64,
    pub geometry: CHS,
    pub unique_id: [u8; 16],
    pub timestamp: u32,
}

impl VhdFooter {
    pub fn new(disk_size: u64) -> Self {
        let mut uuid = [0u8; 16];
        let _ = getrandom::fill(&mut uuid);
        // Set version 4 (random) UUID variant bits
        uuid[6] = (uuid[6] & 0x0F) | 0x40;
        uuid[8] = (uuid[8] & 0x3F) | 0x80;

        let epoch_2000 = 946_684_800u64;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let vhd_ts = now.saturating_sub(epoch_2000) as u32;

        Self {
            disk_size,
            geometry: compute_chs(disk_size),
            unique_id: uuid,
            timestamp: vhd_ts,
        }
    }

    pub fn to_bytes(&self) -> [u8; VHD_FOOTER_SIZE] {
        let mut buf = [0u8; VHD_FOOTER_SIZE];

        buf[0..8].copy_from_slice(VHD_COOKIE);
        buf[8..12].copy_from_slice(&VHD_FEATURES.to_be_bytes());
        buf[12..16].copy_from_slice(&VHD_FORMAT_VERSION.to_be_bytes());
        buf[16..24].copy_from_slice(&VHD_DATA_OFFSET_FIXED.to_be_bytes());
        buf[24..28].copy_from_slice(&self.timestamp.to_be_bytes());
        buf[28..32].copy_from_slice(VHD_CREATOR_APP);
        buf[32..36].copy_from_slice(&VHD_CREATOR_VERSION.to_be_bytes());

        #[cfg(target_os = "macos")]
        buf[36..40].copy_from_slice(b"Mac ");
        #[cfg(not(target_os = "macos"))]
        buf[36..40].copy_from_slice(b"Wi2k");

        buf[40..48].copy_from_slice(&self.disk_size.to_be_bytes());
        buf[48..56].copy_from_slice(&self.disk_size.to_be_bytes());

        buf[56..58].copy_from_slice(&self.geometry.cylinders.to_be_bytes());
        buf[58] = self.geometry.heads;
        buf[59] = self.geometry.sectors;

        buf[60..64].copy_from_slice(&VHD_DISK_TYPE_FIXED.to_be_bytes());

        // Checksum at offset 64..68 — computed after all other fields
        // Skip for now, fill with zero, then compute
        buf[64..68].copy_from_slice(&[0, 0, 0, 0]);

        buf[68..84].copy_from_slice(&self.unique_id);
        buf[84] = 0; // saved_state

        let checksum = Self::compute_checksum(&buf);
        buf[64..68].copy_from_slice(&checksum.to_be_bytes());

        buf
    }

    pub fn compute_checksum(bytes: &[u8; VHD_FOOTER_SIZE]) -> u32 {
        let mut sum: u32 = 0;
        for (i, &b) in bytes.iter().enumerate() {
            if i >= VHD_CHECKSUM_OFFSET && i < VHD_CHECKSUM_OFFSET + 4 {
                continue;
            }
            sum = sum.wrapping_add(b as u32);
        }
        !sum
    }
}

/// Append a VHD footer to an existing raw image file, converting it to fixed VHD.
pub fn finalize_vhd(raw_image_path: &Path) -> Result<()> {
    let meta = fs::metadata(raw_image_path).map_err(Error::Io)?;
    let disk_size = meta.len();

    let footer = VhdFooter::new(disk_size);
    let bytes = footer.to_bytes();

    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(raw_image_path)
        .map_err(Error::Io)?;
    std::io::Write::write_all(&mut file, &bytes).map_err(Error::Io)?;

    Ok(())
}

// ── VMDK monolithicFlat format ──────────────────────────────────────

pub fn generate_vmdk_descriptor(flat_filename: &str, disk_size: u64) -> String {
    let total_sectors = disk_size / 512;
    let cylinders = total_sectors / (16 * 63);

    format!(
        r#"# Disk DescriptorFile
version=1
CID=fffffffe
parentCID=ffffffff
createType="monolithicFlat"

# Extent description
RW {total_sectors} FLAT "{flat_filename}" 0

# The Disk Data Base
ddb.virtualHWVersion = "6"
ddb.geometry.cylinders = "{cylinders}"
ddb.geometry.heads = "16"
ddb.geometry.sectors = "63"
ddb.adapterType = "ide"
"#
    )
}

/// Create a VMDK descriptor file alongside an existing raw image.
/// Renames the raw image to `name-flat.vmdk` and writes `name.vmdk` descriptor.
pub fn finalize_vmdk(raw_image_path: &Path) -> Result<()> {
    let stem = raw_image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| Error::Unsupported("cannot determine file stem".into()))?;
    let parent = raw_image_path
        .parent()
        .ok_or_else(|| Error::Unsupported("cannot determine parent directory".into()))?;

    let flat_name = format!("{stem}-flat.vmdk");
    let flat_path = parent.join(&flat_name);
    let descriptor_path = parent.join(format!("{stem}.vmdk"));

    let meta = fs::metadata(raw_image_path).map_err(Error::Io)?;
    let disk_size = meta.len();

    fs::rename(raw_image_path, &flat_path).map_err(Error::Io)?;

    let descriptor = generate_vmdk_descriptor(&flat_name, disk_size);
    fs::write(&descriptor_path, descriptor).map_err(Error::Io)?;

    Ok(())
}

// ── qemu-img integration ────────────────────────────────────────────

pub fn has_qemu_img() -> bool {
    Command::new("qemu-img")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

pub fn convert_raw_to_format(
    raw_path: &Path,
    output_path: &Path,
    format: ImageFormat,
) -> Result<()> {
    let fmt_str = match format {
        ImageFormat::Qcow2 => "qcow2",
        ImageFormat::Vhdx => "vhdx",
        other => {
            return Err(Error::Unsupported(format!(
                "qemu-img conversion not needed for {other}"
            )));
        }
    };

    let same_path = raw_path == output_path;
    let tmp_output = if same_path {
        let mut t = output_path.to_path_buf();
        t.set_extension(format!("{fmt_str}.tmp"));
        t
    } else {
        output_path.to_path_buf()
    };

    let output = Command::new("qemu-img")
        .args([
            "convert",
            "-f",
            "raw",
            "-O",
            fmt_str,
            &raw_path.to_string_lossy(),
            &tmp_output.to_string_lossy(),
        ])
        .output()
        .map_err(|e| {
            Error::Unsupported(format!(
                "qemu-img not found or failed to execute: {e}. \
                 Install qemu-utils (Linux) or qemu (macOS via Homebrew)"
            ))
        })?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&tmp_output);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(Error::Unsupported(format!(
            "qemu-img convert failed: {stderr}"
        )));
    }

    if same_path {
        std::fs::rename(&tmp_output, output_path).map_err(|e| {
            Error::Unsupported(format!("failed to rename converted image: {e}"))
        })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vhd_footer_cookie() {
        let footer = VhdFooter::new(1024 * 1024 * 1024);
        let bytes = footer.to_bytes();
        assert_eq!(&bytes[0..8], b"conectix");
    }

    #[test]
    fn vhd_footer_size() {
        let footer = VhdFooter::new(1024 * 1024 * 1024);
        let bytes = footer.to_bytes();
        assert_eq!(bytes.len(), 512);
    }

    #[test]
    fn vhd_footer_checksum() {
        let footer = VhdFooter::new(16 * 1024 * 1024 * 1024);
        let bytes = footer.to_bytes();
        // Verify: zeroing the checksum field and recomputing gives the same value
        let mut zeroed = bytes;
        zeroed[VHD_CHECKSUM_OFFSET..VHD_CHECKSUM_OFFSET + 4].copy_from_slice(&[0, 0, 0, 0]);
        let recomputed = VhdFooter::compute_checksum(&zeroed);
        let stored = u32::from_be_bytes(
            bytes[VHD_CHECKSUM_OFFSET..VHD_CHECKSUM_OFFSET + 4]
                .try_into()
                .unwrap(),
        );
        assert_eq!(recomputed, stored);
    }

    #[test]
    fn vhd_chs_small_disk() {
        let chs = compute_chs(1024 * 1024 * 1024); // 1 GB
        assert!(chs.cylinders > 0);
        assert!(chs.heads > 0);
        assert!(chs.sectors > 0);
        let total = chs.cylinders as u64 * chs.heads as u64 * chs.sectors as u64;
        assert!(total > 0);
    }

    #[test]
    fn vhd_chs_large_disk() {
        let chs = compute_chs(127 * 1024 * 1024 * 1024); // 127 GB
        assert_eq!(chs.heads, 16);
        assert_eq!(chs.cylinders, 65535);
    }

    #[test]
    fn vhd_chs_very_large() {
        let chs = compute_chs(2 * 1024 * 1024 * 1024 * 1024); // 2 TB
        assert_eq!(chs.cylinders, 65535);
        assert_eq!(chs.heads, 16);
        assert_eq!(chs.sectors, 255);
    }

    #[test]
    fn vhd_footer_roundtrip() {
        let footer = VhdFooter::new(8 * 1024 * 1024 * 1024); // 8 GB
        let bytes = footer.to_bytes();

        assert_eq!(&bytes[0..8], b"conectix");
        assert_eq!(u32::from_be_bytes(bytes[8..12].try_into().unwrap()), 0x0000_0002);
        assert_eq!(u32::from_be_bytes(bytes[12..16].try_into().unwrap()), 0x0001_0000);
        assert_eq!(
            u64::from_be_bytes(bytes[16..24].try_into().unwrap()),
            0xFFFF_FFFF_FFFF_FFFF
        );
        assert_eq!(&bytes[28..32], b"avvo");
        let size = u64::from_be_bytes(bytes[40..48].try_into().unwrap());
        assert_eq!(size, 8 * 1024 * 1024 * 1024);
        assert_eq!(
            u64::from_be_bytes(bytes[48..56].try_into().unwrap()),
            size
        );
        assert_eq!(u32::from_be_bytes(bytes[60..64].try_into().unwrap()), 2);
    }

    #[test]
    fn vmdk_descriptor_contains_extent() {
        let desc = generate_vmdk_descriptor("test-flat.vmdk", 16 * 1024 * 1024 * 1024);
        let sectors = 16u64 * 1024 * 1024 * 1024 / 512;
        assert!(desc.contains(&format!("RW {sectors} FLAT")));
    }

    #[test]
    fn vmdk_descriptor_has_geometry() {
        let disk_size = 16 * 1024 * 1024 * 1024u64;
        let desc = generate_vmdk_descriptor("test-flat.vmdk", disk_size);
        let cyls = disk_size / 512 / (16 * 63);
        assert!(desc.contains(&format!("ddb.geometry.cylinders = \"{cyls}\"")));
        assert!(desc.contains("ddb.geometry.heads = \"16\""));
        assert!(desc.contains("ddb.geometry.sectors = \"63\""));
    }

    #[test]
    fn vmdk_descriptor_flat_filename() {
        let desc = generate_vmdk_descriptor("myimage-flat.vmdk", 1024 * 1024 * 1024);
        assert!(desc.contains("\"myimage-flat.vmdk\""));
    }

    #[test]
    fn detect_format_extensions() {
        assert_eq!(detect_format(Path::new("disk.img")), Some(ImageFormat::Raw));
        assert_eq!(detect_format(Path::new("disk.raw")), Some(ImageFormat::Raw));
        assert_eq!(detect_format(Path::new("disk.vhd")), Some(ImageFormat::Vhd));
        assert_eq!(detect_format(Path::new("disk.vmdk")), Some(ImageFormat::Vmdk));
        assert_eq!(detect_format(Path::new("disk.qcow2")), Some(ImageFormat::Qcow2));
        assert_eq!(detect_format(Path::new("disk.vhdx")), Some(ImageFormat::Vhdx));
        assert_eq!(detect_format(Path::new("disk.VHD")), Some(ImageFormat::Vhd));
    }

    #[test]
    fn detect_format_unknown() {
        assert_eq!(detect_format(Path::new("disk.txt")), None);
        assert_eq!(detect_format(Path::new("disk")), None);
    }

    #[test]
    fn format_needs_qemu_img_check() {
        assert!(!format_needs_qemu_img(ImageFormat::Raw));
        assert!(!format_needs_qemu_img(ImageFormat::Vhd));
        assert!(!format_needs_qemu_img(ImageFormat::Vmdk));
        assert!(format_needs_qemu_img(ImageFormat::Qcow2));
        assert!(format_needs_qemu_img(ImageFormat::Vhdx));
    }

    #[test]
    fn vhd_finalize_appends_footer() {
        let tmp = tempfile::tempdir().unwrap();
        let raw_path = tmp.path().join("test.vhd");
        let raw_data = vec![0u8; 4096];
        fs::write(&raw_path, &raw_data).unwrap();

        finalize_vhd(&raw_path).unwrap();

        let result = fs::read(&raw_path).unwrap();
        assert_eq!(result.len(), 4096 + 512);
        assert_eq!(&result[4096..4096 + 8], b"conectix");
    }

    #[test]
    fn vmdk_finalize_creates_descriptor() {
        let tmp = tempfile::tempdir().unwrap();
        let raw_path = tmp.path().join("test.raw");
        let raw_data = vec![0u8; 8192];
        fs::write(&raw_path, &raw_data).unwrap();

        finalize_vmdk(&raw_path).unwrap();

        assert!(!raw_path.exists());
        let flat = tmp.path().join("test-flat.vmdk");
        let desc = tmp.path().join("test.vmdk");
        assert!(flat.exists());
        assert!(desc.exists());
        assert_eq!(fs::read(&flat).unwrap().len(), 8192);

        let desc_text = fs::read_to_string(&desc).unwrap();
        assert!(desc_text.contains("test-flat.vmdk"));
        assert!(desc_text.contains("monolithicFlat"));
    }

    #[test]
    fn compute_chs_zero_bytes() {
        let chs = compute_chs(0);
        // 0 total sectors: heads should be minimum (4), cylinders 0
        assert_eq!(chs.heads, 4);
        assert_eq!(chs.cylinders, 0);
    }

    #[test]
    fn compute_chs_one_sector() {
        let chs = compute_chs(512);
        assert!(chs.cylinders <= 1);
        assert!(chs.heads >= 4);
        assert!(chs.sectors > 0);
    }

    #[test]
    fn compute_chs_exact_boundary() {
        // Exactly at the 65535*16*63 threshold
        let boundary = 65535u64 * 16 * 63 * 512;
        let chs = compute_chs(boundary);
        assert_eq!(chs.cylinders, 65535);
        assert_eq!(chs.heads, 16);
        assert_eq!(chs.sectors, 255);
    }

    #[test]
    fn vhd_footer_zero_disk() {
        let footer = VhdFooter::new(0);
        let bytes = footer.to_bytes();
        assert_eq!(&bytes[0..8], b"conectix");
        assert_eq!(bytes.len(), 512);
        let size = u64::from_be_bytes(bytes[40..48].try_into().unwrap());
        assert_eq!(size, 0);
    }

    #[test]
    fn finalize_vhd_nonexistent_file() {
        let result = finalize_vhd(Path::new("/nonexistent/path/disk.vhd"));
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("I/O error"));
    }

    #[test]
    fn finalize_vmdk_no_extension() {
        let tmp = tempfile::tempdir().unwrap();
        // File with no extension — file_stem still works, so this should succeed
        let path = tmp.path().join("noext");
        fs::write(&path, vec![0u8; 1024]).unwrap();
        let result = finalize_vmdk(&path);
        // This should actually succeed because file_stem("noext") = "noext"
        assert!(result.is_ok());
        assert!(tmp.path().join("noext-flat.vmdk").exists());
        assert!(tmp.path().join("noext.vmdk").exists());
    }

    #[test]
    fn finalize_vmdk_nonexistent_file() {
        let result = finalize_vmdk(Path::new("/nonexistent/path/disk.raw"));
        assert!(result.is_err());
    }

    #[test]
    fn convert_raw_non_qemu_format_vhd() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.raw");
        fs::write(&path, vec![0u8; 512]).unwrap();

        let result = convert_raw_to_format(&path, &path, ImageFormat::Vhd);
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("not needed for vhd"));
    }

    #[test]
    fn convert_raw_non_qemu_format_vmdk() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.raw");
        fs::write(&path, vec![0u8; 512]).unwrap();

        let result = convert_raw_to_format(&path, &path, ImageFormat::Vmdk);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not needed for vmdk"));
    }

    #[test]
    fn convert_raw_non_qemu_format_raw() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.raw");
        fs::write(&path, vec![0u8; 512]).unwrap();

        let result = convert_raw_to_format(&path, &path, ImageFormat::Raw);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not needed for raw"));
    }

    #[test]
    fn image_format_display_all() {
        assert_eq!(format!("{}", ImageFormat::Raw), "raw");
        assert_eq!(format!("{}", ImageFormat::Vhd), "vhd");
        assert_eq!(format!("{}", ImageFormat::Vmdk), "vmdk");
        assert_eq!(format!("{}", ImageFormat::Qcow2), "qcow2");
        assert_eq!(format!("{}", ImageFormat::Vhdx), "vhdx");
    }

    #[test]
    fn vhd_footer_uuid_v4() {
        let footer = VhdFooter::new(1024 * 1024 * 1024);
        let uuid = footer.unique_id;
        // Version bits: byte 6 high nibble should be 0x4 (version 4)
        assert_eq!(uuid[6] >> 4, 4, "UUID version should be 4");
        // Variant bits: byte 8 high 2 bits should be 10 (RFC 4122)
        assert_eq!(uuid[8] >> 6, 2, "UUID variant should be RFC 4122");
    }

    #[test]
    fn vhd_footer_host_os() {
        let footer = VhdFooter::new(1024 * 1024 * 1024);
        let bytes = footer.to_bytes();
        let host_os = &bytes[36..40];
        #[cfg(target_os = "macos")]
        assert_eq!(host_os, b"Mac ");
        #[cfg(not(target_os = "macos"))]
        assert_eq!(host_os, b"Wi2k");
    }

    #[test]
    fn vhd_footer_unique_ids_differ() {
        let f1 = VhdFooter::new(1024 * 1024 * 1024);
        let f2 = VhdFooter::new(1024 * 1024 * 1024);
        assert_ne!(f1.unique_id, f2.unique_id);
    }

    #[test]
    fn vhd_footer_creator_app() {
        let footer = VhdFooter::new(1024 * 1024 * 1024);
        let bytes = footer.to_bytes();
        assert_eq!(&bytes[28..32], b"avvo");
    }

    #[test]
    fn vhd_footer_disk_type_fixed() {
        let footer = VhdFooter::new(1024 * 1024 * 1024);
        let bytes = footer.to_bytes();
        let disk_type = u32::from_be_bytes(bytes[60..64].try_into().unwrap());
        assert_eq!(disk_type, 2); // Fixed disk
    }

    #[test]
    fn vhd_footer_data_offset_fixed() {
        let footer = VhdFooter::new(1024 * 1024 * 1024);
        let bytes = footer.to_bytes();
        let offset = u64::from_be_bytes(bytes[16..24].try_into().unwrap());
        assert_eq!(offset, 0xFFFF_FFFF_FFFF_FFFF);
    }

    #[test]
    fn vhd_finalize_checksum_valid() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("disk.vhd");
        fs::write(&path, vec![0u8; 1024 * 1024]).unwrap(); // 1MB raw

        finalize_vhd(&path).unwrap();

        let data = fs::read(&path).unwrap();
        let footer_start = data.len() - 512;
        let footer_bytes: [u8; 512] = data[footer_start..].try_into().unwrap();

        // Zero checksum field and recompute
        let mut zeroed = footer_bytes;
        zeroed[VHD_CHECKSUM_OFFSET..VHD_CHECKSUM_OFFSET + 4].copy_from_slice(&[0, 0, 0, 0]);
        let recomputed = VhdFooter::compute_checksum(&zeroed);
        let stored = u32::from_be_bytes(
            footer_bytes[VHD_CHECKSUM_OFFSET..VHD_CHECKSUM_OFFSET + 4]
                .try_into()
                .unwrap(),
        );
        assert_eq!(recomputed, stored);
    }

    #[test]
    fn vmdk_descriptor_version_and_type() {
        let desc = generate_vmdk_descriptor("test-flat.vmdk", 1024 * 1024 * 1024);
        assert!(desc.contains("version=1"));
        assert!(desc.contains("createType=\"monolithicFlat\""));
        assert!(desc.contains("ddb.adapterType = \"ide\""));
        assert!(desc.contains("ddb.virtualHWVersion = \"6\""));
    }

    #[test]
    fn vmdk_descriptor_zero_size() {
        let desc = generate_vmdk_descriptor("zero-flat.vmdk", 0);
        assert!(desc.contains("RW 0 FLAT"));
    }

    #[test]
    fn detect_format_case_insensitive() {
        assert_eq!(detect_format(Path::new("disk.VHD")), Some(ImageFormat::Vhd));
        assert_eq!(detect_format(Path::new("disk.Vmdk")), Some(ImageFormat::Vmdk));
        assert_eq!(detect_format(Path::new("disk.QCOW2")), Some(ImageFormat::Qcow2));
        assert_eq!(detect_format(Path::new("disk.IMG")), Some(ImageFormat::Raw));
    }

    #[test]
    fn image_format_eq() {
        assert_eq!(ImageFormat::Raw, ImageFormat::Raw);
        assert_ne!(ImageFormat::Vhd, ImageFormat::Vmdk);
        let fmt = ImageFormat::Qcow2;
        let clone = fmt;
        assert_eq!(fmt, clone);
    }
}

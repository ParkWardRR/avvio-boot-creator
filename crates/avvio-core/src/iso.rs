use crate::error::{Error, Result};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const SECTOR_SIZE: u64 = 2048;
const SYSTEM_AREA_SECTORS: u64 = 16;
const VD_TYPE_BOOT_RECORD: u8 = 0;
const VD_TYPE_PRIMARY: u8 = 1;
const VD_TYPE_SUPPLEMENTARY: u8 = 2;
const VD_TYPE_TERMINATOR: u8 = 255;
const JOLIET_ESCAPE_LEVEL1: &[u8; 3] = b"\x25\x2F\x40";
const JOLIET_ESCAPE_LEVEL2: &[u8; 3] = b"\x25\x2F\x43";
const JOLIET_ESCAPE_LEVEL3: &[u8; 3] = b"\x25\x2F\x45";
const CD001: &[u8; 5] = b"CD001";
const EL_TORITO_ID: &[u8] = b"EL TORITO SPECIFICATION";
const FOUR_GB: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, serde::Serialize)]
pub struct IsoInfo {
    pub volume_id: String,
    pub system_id: String,
    pub volume_size: u64,
    pub block_size: u16,
    pub is_bootable: bool,
    pub is_hybrid: bool,
    pub has_efi: bool,
    pub efi_arch: Option<EfiArch>,
    pub boot_type: BootType,
    pub os_detect: OsDetect,
    pub has_4gb_file: bool,
    pub install_wim_path: Option<String>,
    pub install_wim_size: u64,
    pub files: Vec<IsoFile>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct IsoFile {
    pub path: String,
    pub size: u64,
    pub extent_lba: u32,
    pub is_directory: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum BootType {
    None,
    BiosOnly,
    UefiOnly,
    BiosAndUefi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum EfiArch {
    X86,
    Amd64,
    Arm,
    Arm64,
}

impl EfiArch {
    pub fn unattend_name(&self) -> &'static str {
        match self {
            EfiArch::X86 => "x86",
            EfiArch::Amd64 => "amd64",
            EfiArch::Arm => "arm",
            EfiArch::Arm64 => "arm64",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum OsDetect {
    Unknown,
    Windows {
        version: Option<String>,
        is_win11: bool,
    },
    Linux {
        distro: Option<String>,
    },
}

struct PrimaryVolumeDescriptor {
    system_id: String,
    volume_id: String,
    volume_space_size: u32,
    logical_block_size: u16,
    root_dir_record: DirRecordRaw,
}

#[derive(Clone)]
struct DirRecordRaw {
    extent_location: u32,
    data_length: u32,
    file_flags: u8,
    file_id_len: u8,
    file_id: Vec<u8>,
}

pub fn parse_iso(path: &Path) -> Result<IsoInfo> {
    let mut file = std::fs::File::open(path).map_err(Error::Io)?;

    let is_hybrid = detect_hybrid(&mut file)?;
    let (pvd, has_eltorito, joliet) = parse_volume_descriptors(&mut file)?;
    let mut files = read_directory_tree(&mut file, &pvd, pvd.root_dir_record.clone(), "/")?;

    // Joliet gives proper long filenames; prefer over PVD's 8.3 names.
    if let Some(ref jvd) = joliet {
        if let Ok(joliet_files) = read_directory_tree_joliet(&mut file, jvd, jvd.root_dir_record.clone(), "/") {
            if joliet_files.len() >= files.len() {
                files = joliet_files;
            }
        }
    }

    // If the tree is still too sparse (e.g. UDF-only Windows ISOs with just
    // a README.TXT), try reading the UDF directory tree. UDF is the most
    // capable so it wins when present.
    let non_dir_files = files.iter().filter(|f| !f.is_directory).count();
    if non_dir_files <= 2 {
        if let Ok(udf_files) = read_udf_tree(&mut file) {
            if udf_files.len() > files.len() {
                files = udf_files;
            }
        }
    }

    let lower_files: Vec<(String, u64, bool)> = files
        .iter()
        .map(|f| (f.path.to_ascii_lowercase(), f.size, f.is_directory))
        .collect();

    let has_efi = lower_files.iter().any(|(p, _, _)| {
        p.starts_with("/efi/boot/boot") && p.ends_with(".efi")
    });

    let efi_arch = if lower_files.iter().any(|(p, _, _)| p == "/efi/boot/bootaa64.efi") {
        Some(EfiArch::Arm64)
    } else if lower_files.iter().any(|(p, _, _)| p == "/efi/boot/bootx64.efi") {
        Some(EfiArch::Amd64)
    } else if lower_files.iter().any(|(p, _, _)| p == "/efi/boot/bootarm.efi") {
        Some(EfiArch::Arm)
    } else if lower_files.iter().any(|(p, _, _)| p == "/efi/boot/bootia32.efi") {
        Some(EfiArch::X86)
    } else {
        None
    };

    let has_bootmgr = lower_files.iter().any(|(p, _, _)| p == "/bootmgr");
    let has_bootmgr_efi = lower_files.iter().any(|(p, _, _)| p == "/bootmgr.efi");
    let has_install_wim = lower_files
        .iter()
        .any(|(p, _, _)| p.ends_with("/sources/install.wim") || p.ends_with("/sources/install.esd"));
    let has_boot_wim = lower_files
        .iter()
        .any(|(p, _, _)| p.ends_with("/sources/boot.wim"));

    let has_isolinux = lower_files
        .iter()
        .any(|(p, _, _)| p.ends_with("/isolinux.bin") || p.ends_with("/isolinux/isolinux.bin"));
    let has_grub = lower_files.iter().any(|(p, _, _)| {
        p.contains("/boot/grub/") || p.contains("/boot/grub2/")
    });
    let has_syslinux = lower_files
        .iter()
        .any(|(p, _, _)| p.ends_with("/syslinux.cfg") || p.ends_with("/syslinux/syslinux.cfg"));
    let has_casper = lower_files.iter().any(|(p, _, d)| *d && p == "/casper");

    let has_bios_boot = has_bootmgr || has_isolinux || has_grub || has_syslinux;
    let boot_type = match (has_bios_boot, has_efi) {
        (true, true) => BootType::BiosAndUefi,
        (true, false) => BootType::BiosOnly,
        (false, true) => BootType::UefiOnly,
        (false, false) => {
            if has_eltorito {
                BootType::BiosOnly
            } else {
                BootType::None
            }
        }
    };

    let has_4gb_file = files.iter().any(|f| !f.is_directory && f.size >= FOUR_GB);

    let (install_wim_path, install_wim_size) = files
        .iter()
        .find(|f| {
            let lp = f.path.to_ascii_lowercase();
            lp.ends_with("/sources/install.wim") || lp.ends_with("/sources/install.esd")
        })
        .map(|f| (Some(f.path.clone()), f.size))
        .unwrap_or((None, 0));

    let is_windows = has_bootmgr || has_bootmgr_efi || has_install_wim || has_boot_wim;
    let volume_id_upper = pvd.volume_id.to_ascii_uppercase();

    let os_detect = if is_windows {
        let is_win11 = volume_id_upper.contains("WIN11")
            || volume_id_upper.contains("CCCOMA_X64")
            || volume_id_upper.contains("CCCOMA_X86");
        let version = if is_win11 {
            Some("11".to_string())
        } else if volume_id_upper.contains("WIN10") || volume_id_upper.contains("CPBA_A64") {
            Some("10".to_string())
        } else {
            None
        };
        OsDetect::Windows {
            version,
            is_win11,
        }
    } else if has_isolinux || has_grub || has_syslinux || has_casper {
        let distro = if has_casper {
            if lower_files.iter().any(|(p, _, _)| p.contains("pop-os")) {
                Some("Pop!_OS".to_string())
            } else if lower_files.iter().any(|(p, _, _)| p.contains("elementary")) {
                Some("elementary OS".to_string())
            } else if lower_files.iter().any(|(p, _, _)| p.contains("zorin")) {
                Some("Zorin OS".to_string())
            } else {
                Some("Ubuntu".to_string())
            }
        } else if lower_files.iter().any(|(p, _, _)| p.contains("linuxmint") || p.contains("mint")) {
            Some("Linux Mint".to_string())
        } else if lower_files.iter().any(|(p, _, _)| p.contains("/fedora")) {
            Some("Fedora".to_string())
        } else if lower_files.iter().any(|(p, _, d)| *d && p == "/arch") {
            Some("Arch Linux".to_string())
        } else if lower_files.iter().any(|(p, _, _)| p.contains("manjaro")) {
            Some("Manjaro".to_string())
        } else if volume_id_upper.contains("DEBIAN") || lower_files.iter().any(|(p, _, _)| p.contains(".debian")) {
            Some("Debian".to_string())
        } else if volume_id_upper.contains("OPENSUSE") || lower_files.iter().any(|(p, _, _)| p.contains("opensuse")) {
            Some("openSUSE".to_string())
        } else if lower_files.iter().any(|(p, _, _)| p.contains("kali")) {
            Some("Kali Linux".to_string())
        } else if volume_id_upper.contains("NIXOS") || lower_files.iter().any(|(p, _, _)| p.contains("nixos")) {
            Some("NixOS".to_string())
        } else {
            None
        };
        OsDetect::Linux { distro }
    } else {
        OsDetect::Unknown
    };

    Ok(IsoInfo {
        volume_id: pvd.volume_id,
        system_id: pvd.system_id,
        volume_size: pvd.volume_space_size as u64 * pvd.logical_block_size as u64,
        block_size: pvd.logical_block_size,
        is_bootable: has_eltorito || boot_type != BootType::None,
        is_hybrid,
        has_efi,
        efi_arch,
        boot_type,
        os_detect,
        has_4gb_file,
        install_wim_path,
        install_wim_size,
        files,
    })
}

// ── UDF (ECMA-167) minimal reader ──────────────────────────────────────
// Just enough to walk the directory tree of a UDF-only Windows ISO.
// Reads: AVDP (sector 256) → Main VDS → Partition Descriptor + Logical
// Volume Descriptor → FSD → root ICB → directory tree.

fn udf_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(b[off..off + 2].try_into().unwrap())
}
fn udf_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}
fn udf_u64(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(b[off..off + 8].try_into().unwrap())
}

fn read_udf_tree(file: &mut std::fs::File) -> Result<Vec<IsoFile>> {
    let file_len = file.seek(SeekFrom::End(0)).map_err(Error::Io)?;
    let sector_size: u64 = SECTOR_SIZE;

    // Read AVDP at sector 256
    let avdp_offset = 256 * sector_size;
    if avdp_offset + sector_size > file_len {
        return Err(Error::InvalidIso("file too small for UDF AVDP".into()));
    }
    file.seek(SeekFrom::Start(avdp_offset)).map_err(Error::Io)?;
    let mut avdp = vec![0u8; sector_size as usize];
    file.read_exact(&mut avdp).map_err(Error::Io)?;

    let tag_id = udf_u16(&avdp, 0);
    if tag_id != 2 {
        return Err(Error::InvalidIso("no UDF Anchor VDP".into()));
    }

    // Main VDS extent: location at offset 16, length at offset 20
    let mvds_location = udf_u32(&avdp, 20) as u64;
    let mvds_length = udf_u32(&avdp, 16) as u64;

    // Read the Main VDS and find Partition Descriptor (tag 5) and
    // Logical Volume Descriptor (tag 6)
    let mut part_start: u64 = 0; // partition start in sectors
    let mut fsd_location: u32 = 0;
    let mut _fsd_partition: u16 = 0;

    let mvds_sectors = (mvds_length + sector_size - 1) / sector_size;
    for i in 0..mvds_sectors.min(32) {
        let off = (mvds_location + i) * sector_size;
        file.seek(SeekFrom::Start(off)).map_err(Error::Io)?;
        let mut buf = vec![0u8; sector_size as usize];
        file.read_exact(&mut buf).map_err(Error::Io)?;

        let tid = udf_u16(&buf, 0);
        match tid {
            5 => {
                // Partition Descriptor: partition starting location at offset 188
                part_start = udf_u32(&buf, 188) as u64;
            }
            6 => {
                // Logical Volume Descriptor: FSD location is a long_ad at offset 248
                // long_ad: length(4) + location(6: lbn(4) + part(2)) + impl_use(6)
                fsd_location = udf_u32(&buf, 252); // lbn within the long_ad
                _fsd_partition = udf_u16(&buf, 256);
            }
            8 => break, // Terminating Descriptor
            _ => {}
        }
    }

    // Read File Set Descriptor
    let fsd_abs = (part_start + fsd_location as u64) * sector_size;
    file.seek(SeekFrom::Start(fsd_abs)).map_err(Error::Io)?;
    let mut fsd = vec![0u8; sector_size as usize];
    file.read_exact(&mut fsd).map_err(Error::Io)?;

    if udf_u16(&fsd, 0) != 256 {
        return Err(Error::InvalidIso("bad UDF FSD tag".into()));
    }

    // Root directory ICB: long_ad at offset 400 in FSD
    let root_lbn = udf_u32(&fsd, 404);

    // Walk the UDF directory tree
    let mut files = Vec::new();
    read_udf_dir(file, part_start, sector_size, root_lbn, "/", &mut files, 0)?;
    Ok(files)
}

fn read_udf_dir(
    file: &mut std::fs::File,
    part_start: u64,
    sector_size: u64,
    icb_lbn: u32,
    prefix: &str,
    out: &mut Vec<IsoFile>,
    depth: u32,
) -> Result<()> {
    if depth > 20 {
        return Ok(()); // prevent infinite recursion
    }

    // Read the File Entry (or Extended File Entry) at icb_lbn
    let fe_offset = (part_start + icb_lbn as u64) * sector_size;
    file.seek(SeekFrom::Start(fe_offset)).map_err(Error::Io)?;
    let mut fe = vec![0u8; sector_size as usize];
    file.read_exact(&mut fe).map_err(Error::Io)?;

    let fe_tag = udf_u16(&fe, 0);
    // tag 261 = File Entry, tag 266 = Extended File Entry
    let (l_ad_offset, ad_len_offset) = match fe_tag {
        261 => {
            // File Entry: L_EA at offset 168, L_AD at offset 172
            // Allocation descriptors start at 176 + L_EA
            let l_ea = udf_u32(&fe, 168) as usize;
            let l_ad = udf_u32(&fe, 172) as usize;
            (176 + l_ea, l_ad)
        }
        266 => {
            // Extended File Entry: L_EA at offset 208, L_AD at offset 212
            let l_ea = udf_u32(&fe, 208) as usize;
            let l_ad = udf_u32(&fe, 212) as usize;
            (216 + l_ea, l_ad)
        }
        _ => return Ok(()),
    };

    if l_ad_offset + ad_len_offset > fe.len() {
        return Ok(());
    }

    // Read inline allocation descriptors (short_ad: 8 bytes each)
    // For directories, the data is the directory's FID stream
    let _icb_type = fe[20];
    let _info_len = udf_u64(&fe, 56);

    // Parse the allocation descriptors to find the directory data
    let ad_data = &fe[l_ad_offset..l_ad_offset + ad_len_offset];
    // ICB flags (at FE+16+2 = FE+18) determine AD type: 0=short, 1=long, 3=embedded
    let icb_flags = udf_u16(&fe, 18) & 0x07;

    let dir_data = if icb_flags == 3 {
        // Embedded: directory data is in the allocation descriptor area itself
        ad_data.to_vec()
    } else {
        // Short or long allocation descriptors — read all extents
        let ad_entry_size: usize = if icb_flags == 0 { 8 } else if icb_flags == 1 { 16 } else { return Ok(()); };
        if ad_data.len() < ad_entry_size {
            return Ok(());
        }
        let mut combined = Vec::new();
        let mut off = 0;
        while off + ad_entry_size <= ad_data.len() {
            let ext_len = udf_u32(ad_data, off) & 0x3FFF_FFFF;
            let ext_pos = udf_u32(ad_data, off + 4);
            if ext_len == 0 {
                break;
            }
            let abs_offset = (part_start + ext_pos as u64) * sector_size;
            let read_len = (ext_len as usize).min(256 * sector_size as usize);
            file.seek(SeekFrom::Start(abs_offset)).map_err(Error::Io)?;
            let mut buf = vec![0u8; read_len];
            file.read_exact(&mut buf).map_err(Error::Io)?;
            combined.extend_from_slice(&buf);
            off += ad_entry_size;
        }
        combined
    };

    // Parse File Identifier Descriptors (FIDs) in the directory data
    let mut pos = 0;
    while pos + 38 <= dir_data.len() {
        let fid_tag = udf_u16(&dir_data, pos);
        if fid_tag != 257 {
            break;
        }

        let file_chars = dir_data[pos + 18];
        let l_fi = dir_data[pos + 19] as usize; // file identifier length
        let l_iu = udf_u16(&dir_data, pos + 36) as usize; // implementation use length
        let icb_lbn_child = udf_u32(&dir_data, pos + 20 + 4); // ICB location (lbn) in the long_ad at offset 20

        let fid_len = 38 + l_iu + l_fi;
        let fid_padded = (fid_len + 3) & !3; // 4-byte aligned

        let is_parent = file_chars & 0x08 != 0;
        let is_dir = file_chars & 0x02 != 0;
        let is_deleted = file_chars & 0x04 != 0;

        if !is_parent && !is_deleted && l_fi > 0 {
            let name_start = pos + 38 + l_iu;
            let name_end = name_start + l_fi;
            if name_end <= dir_data.len() {
                let name_bytes = &dir_data[name_start..name_end];
                let name = decode_udf_filename(name_bytes);

                if !name.is_empty() {
                    let full_path = if prefix == "/" {
                        format!("/{name}")
                    } else {
                        format!("{prefix}/{name}")
                    };

                    // Read the file entry for size info
                    let child_size = if !is_dir {
                        read_udf_file_size(file, part_start, sector_size, icb_lbn_child)
                            .unwrap_or(0)
                    } else {
                        0
                    };

                    out.push(IsoFile {
                        path: full_path.clone(),
                        size: child_size,
                        extent_lba: icb_lbn_child,
                        is_directory: is_dir,
                    });

                    if is_dir {
                        read_udf_dir(file, part_start, sector_size, icb_lbn_child, &full_path, out, depth + 1)?;
                    }
                }
            }
        }

        pos += fid_padded;
    }

    Ok(())
}

fn read_udf_file_size(
    file: &mut std::fs::File,
    part_start: u64,
    sector_size: u64,
    lbn: u32,
) -> Result<u64> {
    let offset = (part_start + lbn as u64) * sector_size;
    file.seek(SeekFrom::Start(offset)).map_err(Error::Io)?;
    let mut buf = vec![0u8; 256];
    file.read_exact(&mut buf).map_err(Error::Io)?;

    let tag_id = udf_u16(&buf, 0);
    match tag_id {
        261 | 266 => Ok(udf_u64(&buf, 56)), // information length
        _ => Ok(0),
    }
}

fn decode_udf_filename(data: &[u8]) -> String {
    if data.is_empty() {
        return String::new();
    }
    match data[0] {
        8 => {
            // CS0 / 8-bit encoding
            String::from_utf8_lossy(&data[1..]).to_string()
        }
        16 => {
            // CS0 / 16-bit encoding (UTF-16BE)
            let chars: Vec<u16> = data[1..]
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&chars)
        }
        _ => String::from_utf8_lossy(&data[1..]).to_string(),
    }
}

fn detect_hybrid(file: &mut std::fs::File) -> Result<bool> {
    file.seek(SeekFrom::Start(0)).map_err(Error::Io)?;
    let mut buf = [0u8; 512];
    match file.read_exact(&mut buf) {
        Ok(()) => Ok(buf[510] == 0x55 && buf[511] == 0xAA),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(Error::Io(e)),
    }
}

fn is_joliet_svd(buf: &[u8; SECTOR_SIZE as usize]) -> bool {
    let escape_sequences = &buf[88..120];
    for seq in [JOLIET_ESCAPE_LEVEL1, JOLIET_ESCAPE_LEVEL2, JOLIET_ESCAPE_LEVEL3] {
        if escape_sequences.windows(3).any(|w| w == seq.as_slice()) {
            return true;
        }
    }
    false
}

fn parse_volume_descriptors(
    file: &mut std::fs::File,
) -> Result<(PrimaryVolumeDescriptor, bool, Option<PrimaryVolumeDescriptor>)> {
    let mut pvd: Option<PrimaryVolumeDescriptor> = None;
    let mut joliet: Option<PrimaryVolumeDescriptor> = None;
    let mut has_eltorito = false;
    let mut sector = SYSTEM_AREA_SECTORS;

    loop {
        let offset = sector * SECTOR_SIZE;
        file.seek(SeekFrom::Start(offset)).map_err(Error::Io)?;
        let mut buf = [0u8; SECTOR_SIZE as usize];
        file.read_exact(&mut buf).map_err(Error::Io)?;

        let vd_type = buf[0];
        if &buf[1..6] != CD001 {
            return Err(Error::InvalidIso(format!(
                "bad standard identifier at sector {sector}"
            )));
        }

        match vd_type {
            VD_TYPE_BOOT_RECORD => {
                let boot_sys_id = &buf[7..39];
                if boot_sys_id.starts_with(EL_TORITO_ID) {
                    has_eltorito = true;
                }
            }
            VD_TYPE_PRIMARY => {
                pvd = Some(parse_pvd(&buf)?);
            }
            VD_TYPE_SUPPLEMENTARY => {
                if is_joliet_svd(&buf) {
                    joliet = Some(parse_pvd(&buf)?);
                }
            }
            VD_TYPE_TERMINATOR => break,
            _ => {}
        }

        sector += 1;
        if sector > 32 {
            break;
        }
    }

    let pvd = pvd.ok_or_else(|| {
        Error::InvalidIso("no Primary Volume Descriptor found".into())
    })?;
    Ok((pvd, has_eltorito, joliet))
}

fn parse_pvd(buf: &[u8; SECTOR_SIZE as usize]) -> Result<PrimaryVolumeDescriptor> {
    let system_id = decode_str_a(&buf[8..40]);
    let volume_id = decode_str_d(&buf[40..72]);
    let volume_space_size = u32::from_le_bytes(buf[80..84].try_into().unwrap());
    let logical_block_size = u16::from_le_bytes(buf[128..130].try_into().unwrap());

    if logical_block_size == 0 {
        return Err(Error::InvalidIso("logical block size is zero".into()));
    }

    let root_dir_record = parse_dir_record_raw(&buf[156..190])?;

    Ok(PrimaryVolumeDescriptor {
        system_id,
        volume_id,
        volume_space_size,
        logical_block_size,
        root_dir_record,
    })
}

fn parse_dir_record_raw(data: &[u8]) -> Result<DirRecordRaw> {
    if data.is_empty() {
        return Err(Error::InvalidIso("empty directory record".into()));
    }
    let record_len = data[0] as usize;
    if record_len < 34 || record_len > data.len() {
        return Err(Error::InvalidIso(format!(
            "invalid directory record length: {record_len}"
        )));
    }

    let extent_location = u32::from_le_bytes(data[2..6].try_into().unwrap());
    let data_length = u32::from_le_bytes(data[10..14].try_into().unwrap());
    let file_flags = data[25];
    let file_id_len = data[32];
    let file_id = data[33..33 + file_id_len as usize].to_vec();

    Ok(DirRecordRaw {
        extent_location,
        data_length,
        file_flags,
        file_id_len,
        file_id,
    })
}

fn read_directory_tree(
    file: &mut std::fs::File,
    pvd: &PrimaryVolumeDescriptor,
    dir_record: DirRecordRaw,
    prefix: &str,
) -> Result<Vec<IsoFile>> {
    let block_size = pvd.logical_block_size as u64;
    let extent_offset = dir_record.extent_location as u64 * block_size;
    let extent_len = dir_record.data_length as usize;

    file.seek(SeekFrom::Start(extent_offset))
        .map_err(Error::Io)?;
    let mut dir_data = vec![0u8; extent_len];
    file.read_exact(&mut dir_data).map_err(Error::Io)?;

    let mut entries = Vec::new();
    let mut pos = 0;

    while pos < extent_len {
        if dir_data[pos] == 0 {
            let next_sector = ((pos / block_size as usize) + 1) * block_size as usize;
            if next_sector >= extent_len {
                break;
            }
            pos = next_sector;
            continue;
        }

        let record_len = dir_data[pos] as usize;
        if record_len < 34 || pos + record_len > extent_len {
            break;
        }

        let rec = parse_dir_record_raw(&dir_data[pos..pos + record_len])?;
        pos += record_len;

        if rec.file_id_len == 1 && (rec.file_id[0] == 0x00 || rec.file_id[0] == 0x01) {
            continue;
        }

        let raw_name = String::from_utf8_lossy(&rec.file_id).to_string();
        let name = raw_name
            .split(';')
            .next()
            .unwrap_or(&raw_name)
            .trim_end_matches('.')
            .to_string();

        if name.is_empty() {
            continue;
        }

        let is_dir = rec.file_flags & 0x02 != 0;
        let full_path = if prefix == "/" {
            format!("/{name}")
        } else {
            format!("{prefix}/{name}")
        };

        entries.push(IsoFile {
            path: full_path.clone(),
            size: rec.data_length as u64,
            extent_lba: rec.extent_location,
            is_directory: is_dir,
        });

        if is_dir {
            let children = read_directory_tree(file, pvd, rec, &full_path)?;
            entries.extend(children);
        }
    }

    Ok(entries)
}

fn read_directory_tree_joliet(
    file: &mut std::fs::File,
    pvd: &PrimaryVolumeDescriptor,
    dir_record: DirRecordRaw,
    prefix: &str,
) -> Result<Vec<IsoFile>> {
    let block_size = pvd.logical_block_size as u64;
    let extent_offset = dir_record.extent_location as u64 * block_size;
    let extent_len = dir_record.data_length as usize;

    file.seek(SeekFrom::Start(extent_offset))
        .map_err(Error::Io)?;
    let mut dir_data = vec![0u8; extent_len];
    file.read_exact(&mut dir_data).map_err(Error::Io)?;

    let mut entries = Vec::new();
    let mut pos = 0;

    while pos < extent_len {
        if dir_data[pos] == 0 {
            let next_sector = ((pos / block_size as usize) + 1) * block_size as usize;
            if next_sector >= extent_len {
                break;
            }
            pos = next_sector;
            continue;
        }

        let record_len = dir_data[pos] as usize;
        if record_len < 34 || pos + record_len > extent_len {
            break;
        }

        let rec = parse_dir_record_raw(&dir_data[pos..pos + record_len])?;
        pos += record_len;

        if rec.file_id_len == 1 && (rec.file_id[0] == 0x00 || rec.file_id[0] == 0x01) {
            continue;
        }

        let name = decode_joliet_filename(&rec.file_id);
        if name.is_empty() {
            continue;
        }

        let is_dir = rec.file_flags & 0x02 != 0;
        let full_path = if prefix == "/" {
            format!("/{name}")
        } else {
            format!("{prefix}/{name}")
        };

        entries.push(IsoFile {
            path: full_path.clone(),
            size: rec.data_length as u64,
            extent_lba: rec.extent_location,
            is_directory: is_dir,
        });

        if is_dir {
            let children = read_directory_tree_joliet(file, pvd, rec, &full_path)?;
            entries.extend(children);
        }
    }

    Ok(entries)
}

fn decode_joliet_filename(data: &[u8]) -> String {
    let chars: Vec<u16> = data
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    let name = String::from_utf16_lossy(&chars);
    name.split(';').next().unwrap_or(&name).to_string()
}

fn decode_str_a(data: &[u8]) -> String {
    String::from_utf8_lossy(data)
        .trim_end_matches(|c: char| c == ' ' || c == '\0')
        .to_string()
}

fn decode_str_d(data: &[u8]) -> String {
    String::from_utf8_lossy(data)
        .trim_end_matches(|c: char| c == ' ' || c == '\0')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn build_minimal_iso(volume_id: &str, hybrid: bool) -> tempfile::NamedTempFile {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();

        // --- System area: sectors 0-15 (32 KB) ---
        let mut system_area = vec![0u8; 16 * SECTOR_SIZE as usize];
        if hybrid {
            system_area[510] = 0x55;
            system_area[511] = 0xAA;
        }
        tmp.write_all(&system_area).unwrap();

        // --- Sector 16: Primary Volume Descriptor ---
        let mut pvd_buf = [0u8; SECTOR_SIZE as usize];
        pvd_buf[0] = VD_TYPE_PRIMARY;
        pvd_buf[1..6].copy_from_slice(CD001);
        pvd_buf[6] = 1; // version

        // system identifier (bytes 8-39)
        let sys_id = b"AVVIO TEST";
        pvd_buf[8..8 + sys_id.len()].copy_from_slice(sys_id);

        // volume identifier (bytes 40-71)
        let vol_id = volume_id.as_bytes();
        let copy_len = vol_id.len().min(32);
        pvd_buf[40..40 + copy_len].copy_from_slice(&vol_id[..copy_len]);

        // We'll place the root directory at sector 19 with 1 sector of data.
        // volume space size (bytes 80-83 LE, 84-87 BE) — 20 sectors total
        let total_sectors: u32 = 20;
        pvd_buf[80..84].copy_from_slice(&total_sectors.to_le_bytes());
        pvd_buf[84..88].copy_from_slice(&total_sectors.to_be_bytes());

        // logical block size (bytes 128-129 LE, 130-131 BE) — 2048
        let lbs: u16 = 2048;
        pvd_buf[128..130].copy_from_slice(&lbs.to_le_bytes());
        pvd_buf[130..132].copy_from_slice(&lbs.to_be_bytes());

        // root directory record at bytes 156-189 (34 bytes)
        let root_dir = build_dir_record(19, SECTOR_SIZE as u32, 0x02, &[0x00]);
        pvd_buf[156..156 + root_dir.len()].copy_from_slice(&root_dir);

        tmp.write_all(&pvd_buf).unwrap();

        // --- Sector 17: Volume Descriptor Set Terminator ---
        let mut term = [0u8; SECTOR_SIZE as usize];
        term[0] = VD_TYPE_TERMINATOR;
        term[1..6].copy_from_slice(CD001);
        term[6] = 1;
        tmp.write_all(&term).unwrap();

        // --- Sector 18: padding (empty) ---
        tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();

        // --- Sector 19: Root directory extent ---
        let mut root_extent = vec![0u8; SECTOR_SIZE as usize];
        let mut off = 0;

        // "." entry
        let dot = build_dir_record(19, SECTOR_SIZE as u32, 0x02, &[0x00]);
        root_extent[off..off + dot.len()].copy_from_slice(&dot);
        off += dot.len();

        // ".." entry
        let dotdot = build_dir_record(19, SECTOR_SIZE as u32, 0x02, &[0x01]);
        root_extent[off..off + dotdot.len()].copy_from_slice(&dotdot);
        off += dotdot.len();

        // A regular file: "README.TXT" with size 1024
        let readme_name = b"README.TXT;1";
        let readme = build_dir_record(20, 1024, 0x00, readme_name);
        root_extent[off..off + readme.len()].copy_from_slice(&readme);

        tmp.write_all(&root_extent).unwrap();

        // Pad to sector 20 (the file's "extent")
        tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();

        tmp
    }

    fn build_dir_record(extent_lba: u32, data_len: u32, flags: u8, file_id: &[u8]) -> Vec<u8> {
        let id_len = file_id.len() as u8;
        let mut rec_len = 33 + id_len as usize;
        if rec_len % 2 != 0 {
            rec_len += 1; // padding byte
        }
        let mut rec = vec![0u8; rec_len];
        rec[0] = rec_len as u8;
        // extent location (LE at 2, BE at 6)
        rec[2..6].copy_from_slice(&extent_lba.to_le_bytes());
        rec[6..10].copy_from_slice(&extent_lba.to_be_bytes());
        // data length (LE at 10, BE at 14)
        rec[10..14].copy_from_slice(&data_len.to_le_bytes());
        rec[14..18].copy_from_slice(&data_len.to_be_bytes());
        // date/time (bytes 18-24): zeroes ok for test
        rec[25] = flags;
        // volume sequence number (bytes 28-31): 1
        rec[28..30].copy_from_slice(&1u16.to_le_bytes());
        rec[30..32].copy_from_slice(&1u16.to_be_bytes());
        rec[32] = id_len;
        rec[33..33 + id_len as usize].copy_from_slice(file_id);
        rec
    }

    #[test]
    fn parse_minimal_iso() {
        let tmp = build_minimal_iso("TEST_VOLUME", false);
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.volume_id, "TEST_VOLUME");
        assert_eq!(info.system_id, "AVVIO TEST");
        assert!(!info.is_hybrid);
        assert!(!info.is_bootable);
        assert_eq!(info.boot_type, BootType::None);
        assert_eq!(info.os_detect, OsDetect::Unknown);
    }

    #[test]
    fn parse_volume_id() {
        let tmp = build_minimal_iso("MY_CUSTOM_VOL", false);
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.volume_id, "MY_CUSTOM_VOL");
    }

    #[test]
    fn detect_hybrid_iso() {
        let tmp = build_minimal_iso("HYBRID", true);
        let info = parse_iso(tmp.path()).unwrap();
        assert!(info.is_hybrid);
    }

    #[test]
    fn detect_non_hybrid_iso() {
        let tmp = build_minimal_iso("NORMAL", false);
        let info = parse_iso(tmp.path()).unwrap();
        assert!(!info.is_hybrid);
    }

    #[test]
    fn root_directory_listing() {
        let tmp = build_minimal_iso("FILES", false);
        let info = parse_iso(tmp.path()).unwrap();
        let file_names: Vec<&str> = info.files.iter().map(|f| f.path.as_str()).collect();
        assert!(file_names.contains(&"/README.TXT"));
    }

    #[test]
    fn file_size_reported() {
        let tmp = build_minimal_iso("SIZES", false);
        let info = parse_iso(tmp.path()).unwrap();
        let readme = info.files.iter().find(|f| f.path == "/README.TXT").unwrap();
        assert_eq!(readme.size, 1024);
        assert!(!readme.is_directory);
    }

    #[test]
    fn volume_size_calculated() {
        let tmp = build_minimal_iso("VOLSIZE", false);
        let info = parse_iso(tmp.path()).unwrap();
        // 20 sectors * 2048 bytes
        assert_eq!(info.volume_size, 20 * 2048);
    }

    fn build_windows_iso(volume_id: &str) -> tempfile::NamedTempFile {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();

        // System area
        tmp.write_all(&vec![0u8; 16 * SECTOR_SIZE as usize]).unwrap();

        // PVD at sector 16 — root dir at sector 19
        let mut pvd_buf = [0u8; SECTOR_SIZE as usize];
        pvd_buf[0] = VD_TYPE_PRIMARY;
        pvd_buf[1..6].copy_from_slice(CD001);
        pvd_buf[6] = 1;
        let vol_id = volume_id.as_bytes();
        let copy_len = vol_id.len().min(32);
        pvd_buf[40..40 + copy_len].copy_from_slice(&vol_id[..copy_len]);
        let total_sectors: u32 = 30;
        pvd_buf[80..84].copy_from_slice(&total_sectors.to_le_bytes());
        pvd_buf[84..88].copy_from_slice(&total_sectors.to_be_bytes());
        let lbs: u16 = 2048;
        pvd_buf[128..130].copy_from_slice(&lbs.to_le_bytes());
        pvd_buf[130..132].copy_from_slice(&lbs.to_be_bytes());
        let root_dir = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x00]);
        pvd_buf[156..156 + root_dir.len()].copy_from_slice(&root_dir);
        tmp.write_all(&pvd_buf).unwrap();

        // Terminator at sector 17
        let mut term = [0u8; SECTOR_SIZE as usize];
        term[0] = VD_TYPE_TERMINATOR;
        term[1..6].copy_from_slice(CD001);
        term[6] = 1;
        tmp.write_all(&term).unwrap();

        // Sector 18: padding
        tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();

        // Sector 19-20: Root directory (2 sectors)
        let mut root_extent = vec![0u8; SECTOR_SIZE as usize * 2];
        let mut off = 0;

        let dot = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x00]);
        root_extent[off..off + dot.len()].copy_from_slice(&dot);
        off += dot.len();
        let dotdot = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x01]);
        root_extent[off..off + dotdot.len()].copy_from_slice(&dotdot);
        off += dotdot.len();

        // BOOTMGR file
        let bootmgr = build_dir_record(25, 400000, 0x00, b"BOOTMGR;1");
        root_extent[off..off + bootmgr.len()].copy_from_slice(&bootmgr);
        off += bootmgr.len();

        // BOOTMGR.EFI file
        let bootmgr_efi = build_dir_record(26, 300000, 0x00, b"BOOTMGR.EFI;1");
        root_extent[off..off + bootmgr_efi.len()].copy_from_slice(&bootmgr_efi);
        off += bootmgr_efi.len();

        // "EFI" directory at sector 22
        let efi_dir = build_dir_record(22, SECTOR_SIZE as u32, 0x02, b"EFI;1");
        root_extent[off..off + efi_dir.len()].copy_from_slice(&efi_dir);
        off += efi_dir.len();

        // "SOURCES" directory at sector 24
        let sources_dir = build_dir_record(24, SECTOR_SIZE as u32, 0x02, b"SOURCES;1");
        root_extent[off..off + sources_dir.len()].copy_from_slice(&sources_dir);
        tmp.write_all(&root_extent).unwrap();

        // Sector 21: padding
        tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();

        // Sector 22: EFI directory
        let mut efi_extent = vec![0u8; SECTOR_SIZE as usize];
        let mut off = 0;
        let dot = build_dir_record(22, SECTOR_SIZE as u32, 0x02, &[0x00]);
        efi_extent[off..off + dot.len()].copy_from_slice(&dot);
        off += dot.len();
        let dotdot = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x01]);
        efi_extent[off..off + dotdot.len()].copy_from_slice(&dotdot);
        off += dotdot.len();
        // "BOOT" subdirectory at sector 23
        let boot_dir = build_dir_record(23, SECTOR_SIZE as u32, 0x02, b"BOOT;1");
        efi_extent[off..off + boot_dir.len()].copy_from_slice(&boot_dir);
        tmp.write_all(&efi_extent).unwrap();

        // Sector 23: EFI/BOOT directory
        let mut efiboot_extent = vec![0u8; SECTOR_SIZE as usize];
        let mut off = 0;
        let dot = build_dir_record(23, SECTOR_SIZE as u32, 0x02, &[0x00]);
        efiboot_extent[off..off + dot.len()].copy_from_slice(&dot);
        off += dot.len();
        let dotdot = build_dir_record(22, SECTOR_SIZE as u32, 0x02, &[0x01]);
        efiboot_extent[off..off + dotdot.len()].copy_from_slice(&dotdot);
        off += dotdot.len();
        // BOOTX64.EFI
        let bootx64 = build_dir_record(27, 150000, 0x00, b"BOOTX64.EFI;1");
        efiboot_extent[off..off + bootx64.len()].copy_from_slice(&bootx64);
        tmp.write_all(&efiboot_extent).unwrap();

        // Sector 24: SOURCES directory
        let mut sources_extent = vec![0u8; SECTOR_SIZE as usize];
        let mut off = 0;
        let dot = build_dir_record(24, SECTOR_SIZE as u32, 0x02, &[0x00]);
        sources_extent[off..off + dot.len()].copy_from_slice(&dot);
        off += dot.len();
        let dotdot = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x01]);
        sources_extent[off..off + dotdot.len()].copy_from_slice(&dotdot);
        off += dotdot.len();
        // INSTALL.WIM (simulated 5 GB)
        let wim_size: u32 = 500_000_000; // 500 MB for test (u32 max is ~4 GB)
        let install_wim = build_dir_record(28, wim_size, 0x00, b"INSTALL.WIM;1");
        sources_extent[off..off + install_wim.len()].copy_from_slice(&install_wim);
        off += install_wim.len();
        // BOOT.WIM
        let boot_wim = build_dir_record(29, 300_000_000, 0x00, b"BOOT.WIM;1");
        sources_extent[off..off + boot_wim.len()].copy_from_slice(&boot_wim);
        tmp.write_all(&sources_extent).unwrap();

        // Pad remaining sectors
        for _ in 25..30 {
            tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();
        }

        tmp
    }

    #[test]
    fn detect_windows_iso() {
        let tmp = build_windows_iso("CCCOMA_X64FRE_EN-US");
        let info = parse_iso(tmp.path()).unwrap();
        assert!(matches!(
            info.os_detect,
            OsDetect::Windows {
                is_win11: true,
                ..
            }
        ));
        assert!(info.has_efi);
        assert_eq!(info.boot_type, BootType::BiosAndUefi);
        assert!(info.install_wim_path.is_some());
    }

    #[test]
    fn detect_windows10_iso() {
        let tmp = build_windows_iso("WIN10_22H2_ENGLISH");
        let info = parse_iso(tmp.path()).unwrap();
        assert!(matches!(
            info.os_detect,
            OsDetect::Windows {
                is_win11: false,
                version: Some(ref v),
                ..
            } if v == "10"
        ));
    }

    #[test]
    fn efi_boot_files_found() {
        let tmp = build_windows_iso("TESTWIN");
        let info = parse_iso(tmp.path()).unwrap();
        let efi_files: Vec<&str> = info
            .files
            .iter()
            .filter(|f| f.path.to_ascii_lowercase().contains("efi/boot"))
            .map(|f| f.path.as_str())
            .collect();
        assert!(!efi_files.is_empty());
    }

    #[test]
    fn reject_non_iso() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        tmp.write_all(b"this is not an ISO image at all, just random text").unwrap();
        // Pad to at least sector 16
        tmp.write_all(&vec![0u8; 40000]).unwrap();
        let result = parse_iso(tmp.path());
        assert!(result.is_err());
    }

    // ── New comprehensive tests ──────────────────────────────────────

    #[test]
    fn efi_arch_unattend_name() {
        assert_eq!(EfiArch::X86.unattend_name(), "x86");
        assert_eq!(EfiArch::Amd64.unattend_name(), "amd64");
        assert_eq!(EfiArch::Arm.unattend_name(), "arm");
        assert_eq!(EfiArch::Arm64.unattend_name(), "arm64");
    }

    fn build_linux_iso(volume_id: &str, hybrid: bool, add_efi: bool, add_isolinux: bool, add_grub: bool, add_casper: bool, pop_os: bool) -> tempfile::NamedTempFile {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();

        // System area
        let mut system_area = vec![0u8; 16 * SECTOR_SIZE as usize];
        if hybrid {
            system_area[510] = 0x55;
            system_area[511] = 0xAA;
        }
        tmp.write_all(&system_area).unwrap();

        // Count how many sectors we need for directory tree
        // Root at sector 19, up to 2 sectors. Subdirs after that.
        let total_sectors: u32 = 40;

        // PVD at sector 16
        let mut pvd_buf = [0u8; SECTOR_SIZE as usize];
        pvd_buf[0] = VD_TYPE_PRIMARY;
        pvd_buf[1..6].copy_from_slice(CD001);
        pvd_buf[6] = 1;
        let vol_id = volume_id.as_bytes();
        let copy_len = vol_id.len().min(32);
        pvd_buf[40..40 + copy_len].copy_from_slice(&vol_id[..copy_len]);
        pvd_buf[80..84].copy_from_slice(&total_sectors.to_le_bytes());
        pvd_buf[84..88].copy_from_slice(&total_sectors.to_be_bytes());
        let lbs: u16 = 2048;
        pvd_buf[128..130].copy_from_slice(&lbs.to_le_bytes());
        pvd_buf[130..132].copy_from_slice(&lbs.to_be_bytes());

        let root_dir = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x00]);
        pvd_buf[156..156 + root_dir.len()].copy_from_slice(&root_dir);
        tmp.write_all(&pvd_buf).unwrap();

        // Boot record (El Torito) at sector 17 if isolinux
        if add_isolinux {
            let mut boot_rec = [0u8; SECTOR_SIZE as usize];
            boot_rec[0] = VD_TYPE_BOOT_RECORD;
            boot_rec[1..6].copy_from_slice(CD001);
            boot_rec[6] = 1;
            boot_rec[7..7 + EL_TORITO_ID.len()].copy_from_slice(EL_TORITO_ID);
            tmp.write_all(&boot_rec).unwrap();
        } else {
            let mut term_pad = [0u8; SECTOR_SIZE as usize];
            // If no boot record, just write the terminator here
            term_pad[0] = VD_TYPE_TERMINATOR;
            term_pad[1..6].copy_from_slice(CD001);
            term_pad[6] = 1;
            tmp.write_all(&term_pad).unwrap();
        }

        // Terminator at sector 18 (or write another sector)
        if add_isolinux {
            let mut term = [0u8; SECTOR_SIZE as usize];
            term[0] = VD_TYPE_TERMINATOR;
            term[1..6].copy_from_slice(CD001);
            term[6] = 1;
            tmp.write_all(&term).unwrap();
        } else {
            tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();
        }

        // Sector 19-20: Root directory
        let mut root_extent = vec![0u8; SECTOR_SIZE as usize * 2];
        let mut off = 0;

        let dot = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x00]);
        root_extent[off..off + dot.len()].copy_from_slice(&dot);
        off += dot.len();
        let dotdot = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x01]);
        root_extent[off..off + dotdot.len()].copy_from_slice(&dotdot);
        off += dotdot.len();

        if add_isolinux {
            let isolinux = build_dir_record(30, 50000, 0x00, b"ISOLINUX.BIN;1");
            root_extent[off..off + isolinux.len()].copy_from_slice(&isolinux);
            off += isolinux.len();
        }

        if add_grub {
            let boot_dir = build_dir_record(25, SECTOR_SIZE as u32, 0x02, b"BOOT;1");
            root_extent[off..off + boot_dir.len()].copy_from_slice(&boot_dir);
            off += boot_dir.len();
        }

        if add_efi {
            let efi_dir = build_dir_record(22, SECTOR_SIZE as u32, 0x02, b"EFI;1");
            root_extent[off..off + efi_dir.len()].copy_from_slice(&efi_dir);
            off += efi_dir.len();
        }

        if add_casper {
            let casper_dir = build_dir_record(31, SECTOR_SIZE as u32, 0x02, b"CASPER;1");
            root_extent[off..off + casper_dir.len()].copy_from_slice(&casper_dir);
            off += casper_dir.len();
        }

        if pop_os {
            let pop_dir = build_dir_record(32, 1000, 0x00, b"POP-OS;1");
            root_extent[off..off + pop_dir.len()].copy_from_slice(&pop_dir);
            off += pop_dir.len();
        }

        let _ = off;
        tmp.write_all(&root_extent).unwrap();

        // Sector 21: padding
        tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();

        // Sector 22: EFI directory (if needed)
        if add_efi {
            let mut efi_extent = vec![0u8; SECTOR_SIZE as usize];
            let mut eoff = 0;
            let dot = build_dir_record(22, SECTOR_SIZE as u32, 0x02, &[0x00]);
            efi_extent[eoff..eoff + dot.len()].copy_from_slice(&dot);
            eoff += dot.len();
            let dotdot = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x01]);
            efi_extent[eoff..eoff + dotdot.len()].copy_from_slice(&dotdot);
            eoff += dotdot.len();
            let boot_sub = build_dir_record(23, SECTOR_SIZE as u32, 0x02, b"BOOT;1");
            efi_extent[eoff..eoff + boot_sub.len()].copy_from_slice(&boot_sub);
            tmp.write_all(&efi_extent).unwrap();
        } else {
            tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();
        }

        // Sector 23: EFI/BOOT directory (if needed)
        if add_efi {
            let mut efiboot = vec![0u8; SECTOR_SIZE as usize];
            let mut eoff = 0;
            let dot = build_dir_record(23, SECTOR_SIZE as u32, 0x02, &[0x00]);
            efiboot[eoff..eoff + dot.len()].copy_from_slice(&dot);
            eoff += dot.len();
            let dotdot = build_dir_record(22, SECTOR_SIZE as u32, 0x02, &[0x01]);
            efiboot[eoff..eoff + dotdot.len()].copy_from_slice(&dotdot);
            eoff += dotdot.len();
            let bootx64 = build_dir_record(27, 150000, 0x00, b"BOOTX64.EFI;1");
            efiboot[eoff..eoff + bootx64.len()].copy_from_slice(&bootx64);
            tmp.write_all(&efiboot).unwrap();
        } else {
            tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();
        }

        // Sector 24: padding
        tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();

        // Sector 25: BOOT directory (for GRUB)
        if add_grub {
            let mut boot_ext = vec![0u8; SECTOR_SIZE as usize];
            let mut boff = 0;
            let dot = build_dir_record(25, SECTOR_SIZE as u32, 0x02, &[0x00]);
            boot_ext[boff..boff + dot.len()].copy_from_slice(&dot);
            boff += dot.len();
            let dotdot = build_dir_record(19, SECTOR_SIZE as u32 * 2, 0x02, &[0x01]);
            boot_ext[boff..boff + dotdot.len()].copy_from_slice(&dotdot);
            boff += dotdot.len();
            let grub_dir = build_dir_record(26, SECTOR_SIZE as u32, 0x02, b"GRUB;1");
            boot_ext[boff..boff + grub_dir.len()].copy_from_slice(&grub_dir);
            tmp.write_all(&boot_ext).unwrap();
        } else {
            tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();
        }

        // Sector 26: BOOT/GRUB directory
        if add_grub {
            let mut grub_ext = vec![0u8; SECTOR_SIZE as usize];
            let mut goff = 0;
            let dot = build_dir_record(26, SECTOR_SIZE as u32, 0x02, &[0x00]);
            grub_ext[goff..goff + dot.len()].copy_from_slice(&dot);
            goff += dot.len();
            let dotdot = build_dir_record(25, SECTOR_SIZE as u32, 0x02, &[0x01]);
            grub_ext[goff..goff + dotdot.len()].copy_from_slice(&dotdot);
            goff += dotdot.len();
            let grub_cfg = build_dir_record(33, 500, 0x00, b"GRUB.CFG;1");
            grub_ext[goff..goff + grub_cfg.len()].copy_from_slice(&grub_cfg);
            tmp.write_all(&grub_ext).unwrap();
        } else {
            tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();
        }

        // Pad remaining sectors
        for _ in 27..total_sectors {
            tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();
        }

        tmp
    }

    #[test]
    fn boot_type_bios_only() {
        // isolinux + El Torito, no EFI → BiosOnly
        let tmp = build_linux_iso("ARCHLINUX", true, false, true, false, false, false);
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.boot_type, BootType::BiosOnly);
        assert!(info.is_bootable);
        assert!(!info.has_efi);
    }

    #[test]
    fn boot_type_bios_and_uefi() {
        // isolinux + El Torito + EFI bootloaders → BiosAndUefi
        let tmp = build_linux_iso("UBUNTU", true, true, true, false, false, false);
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.boot_type, BootType::BiosAndUefi);
        assert!(info.has_efi);
    }

    #[test]
    fn boot_type_uefi_only() {
        // EFI bootloaders, no isolinux, no GRUB, no El Torito → UefiOnly
        let tmp = build_linux_iso("EFISO", false, true, false, false, false, false);
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.boot_type, BootType::UefiOnly);
        assert!(info.has_efi);
    }

    #[test]
    fn linux_distro_detection_ubuntu() {
        let tmp = build_linux_iso("UBUNTU2404", true, true, true, false, true, false);
        let info = parse_iso(tmp.path()).unwrap();
        assert!(matches!(info.os_detect, OsDetect::Linux { distro: Some(ref d) } if d == "Ubuntu"));
    }

    #[test]
    fn linux_distro_detection_pop_os() {
        let tmp = build_linux_iso("POP_OS_2404", true, true, true, false, true, true);
        let info = parse_iso(tmp.path()).unwrap();
        assert!(matches!(info.os_detect, OsDetect::Linux { distro: Some(ref d) } if d == "Pop!_OS"));
    }

    #[test]
    fn linux_distro_detection_grub_generic() {
        // Has GRUB but no casper / fedora / arch markers → Linux with no distro
        let tmp = build_linux_iso("GENERIC", false, false, false, true, false, false);
        let info = parse_iso(tmp.path()).unwrap();
        assert!(matches!(info.os_detect, OsDetect::Linux { distro: None }));
    }

    #[test]
    fn truncated_iso_too_small() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        // Write less than 32KB (16 sectors * 2048 = 32768)
        tmp.write_all(&vec![0u8; 16000]).unwrap();
        let result = parse_iso(tmp.path());
        assert!(result.is_err());
    }

    #[test]
    fn system_id_extraction() {
        let tmp = build_minimal_iso("SYSIDTEST", false);
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.system_id, "AVVIO TEST");
    }

    #[test]
    fn os_detect_unknown_for_bare_iso() {
        // Minimal ISO with no bootloaders → Unknown
        let tmp = build_minimal_iso("BARE", false);
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.os_detect, OsDetect::Unknown);
    }

    #[test]
    fn efi_arch_detected_as_amd64() {
        let tmp = build_windows_iso("TESTWIN_X64");
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.efi_arch, Some(EfiArch::Amd64));
    }

    #[test]
    fn has_4gb_file_detection() {
        // Build a Windows ISO and check it doesn't have a 4GB+ file (our test fixture uses smaller sizes)
        let tmp = build_windows_iso("WIN11TEST");
        let info = parse_iso(tmp.path()).unwrap();
        assert!(!info.has_4gb_file);
    }

    #[test]
    fn install_wim_path_and_size() {
        let tmp = build_windows_iso("WIMTEST");
        let info = parse_iso(tmp.path()).unwrap();
        assert!(info.install_wim_path.is_some());
        let path = info.install_wim_path.unwrap();
        assert!(path.to_ascii_lowercase().ends_with("install.wim"));
        assert_eq!(info.install_wim_size, 500_000_000);
    }

    #[test]
    fn nonexistent_file_returns_error() {
        let result = parse_iso(std::path::Path::new("/nonexistent/path/fake.iso"));
        assert!(result.is_err());
    }

    // ── Joliet extension tests ──────────────────────────────────────

    fn encode_utf16be(s: &str) -> Vec<u8> {
        let mut out = Vec::new();
        for c in s.encode_utf16() {
            out.extend_from_slice(&c.to_be_bytes());
        }
        out
    }

    fn build_joliet_dir_record(extent_lba: u32, data_len: u32, flags: u8, file_id: &[u8]) -> Vec<u8> {
        let id_len = file_id.len() as u8;
        let mut rec_len = 33 + id_len as usize;
        if rec_len % 2 != 0 {
            rec_len += 1;
        }
        let mut rec = vec![0u8; rec_len];
        rec[0] = rec_len as u8;
        rec[2..6].copy_from_slice(&extent_lba.to_le_bytes());
        rec[6..10].copy_from_slice(&extent_lba.to_be_bytes());
        rec[10..14].copy_from_slice(&data_len.to_le_bytes());
        rec[14..18].copy_from_slice(&data_len.to_be_bytes());
        rec[25] = flags;
        rec[28..30].copy_from_slice(&1u16.to_le_bytes());
        rec[30..32].copy_from_slice(&1u16.to_be_bytes());
        rec[32] = id_len;
        rec[33..33 + id_len as usize].copy_from_slice(file_id);
        rec
    }

    fn build_joliet_iso(volume_id: &str) -> tempfile::NamedTempFile {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();

        // System area
        tmp.write_all(&vec![0u8; 16 * SECTOR_SIZE as usize]).unwrap();

        let total_sectors: u32 = 25;

        // Sector 16: PVD — root dir at sector 20 with 8.3 names
        let mut pvd_buf = [0u8; SECTOR_SIZE as usize];
        pvd_buf[0] = VD_TYPE_PRIMARY;
        pvd_buf[1..6].copy_from_slice(CD001);
        pvd_buf[6] = 1;
        let vol_id = volume_id.as_bytes();
        let copy_len = vol_id.len().min(32);
        pvd_buf[40..40 + copy_len].copy_from_slice(&vol_id[..copy_len]);
        pvd_buf[80..84].copy_from_slice(&total_sectors.to_le_bytes());
        pvd_buf[84..88].copy_from_slice(&total_sectors.to_be_bytes());
        let lbs: u16 = 2048;
        pvd_buf[128..130].copy_from_slice(&lbs.to_le_bytes());
        pvd_buf[130..132].copy_from_slice(&lbs.to_be_bytes());
        let root_dir = build_dir_record(20, SECTOR_SIZE as u32, 0x02, &[0x00]);
        pvd_buf[156..156 + root_dir.len()].copy_from_slice(&root_dir);
        tmp.write_all(&pvd_buf).unwrap();

        // Sector 17: Joliet SVD — root dir at sector 21 with UTF-16BE names
        let mut svd_buf = [0u8; SECTOR_SIZE as usize];
        svd_buf[0] = VD_TYPE_SUPPLEMENTARY;
        svd_buf[1..6].copy_from_slice(CD001);
        svd_buf[6] = 1;
        // Escape sequences at bytes 88-120 — Joliet Level 3
        svd_buf[88..91].copy_from_slice(JOLIET_ESCAPE_LEVEL3);
        // Volume ID as UTF-16BE
        let vol_utf16 = encode_utf16be(volume_id);
        let vol_copy = vol_utf16.len().min(32);
        svd_buf[40..40 + vol_copy].copy_from_slice(&vol_utf16[..vol_copy]);
        svd_buf[80..84].copy_from_slice(&total_sectors.to_le_bytes());
        svd_buf[84..88].copy_from_slice(&total_sectors.to_be_bytes());
        svd_buf[128..130].copy_from_slice(&lbs.to_le_bytes());
        svd_buf[130..132].copy_from_slice(&lbs.to_be_bytes());
        let joliet_root = build_joliet_dir_record(21, SECTOR_SIZE as u32 * 2, 0x02, &[0x00]);
        svd_buf[156..156 + joliet_root.len()].copy_from_slice(&joliet_root);
        tmp.write_all(&svd_buf).unwrap();

        // Sector 18: Terminator
        let mut term = [0u8; SECTOR_SIZE as usize];
        term[0] = VD_TYPE_TERMINATOR;
        term[1..6].copy_from_slice(CD001);
        term[6] = 1;
        tmp.write_all(&term).unwrap();

        // Sector 19: padding
        tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();

        // Sector 20: PVD root directory (8.3 names)
        let mut pvd_root = vec![0u8; SECTOR_SIZE as usize];
        let mut off = 0;
        let dot = build_dir_record(20, SECTOR_SIZE as u32, 0x02, &[0x00]);
        pvd_root[off..off + dot.len()].copy_from_slice(&dot);
        off += dot.len();
        let dotdot = build_dir_record(20, SECTOR_SIZE as u32, 0x02, &[0x01]);
        pvd_root[off..off + dotdot.len()].copy_from_slice(&dotdot);
        off += dotdot.len();
        // 8.3 name: "README.TXT;1"
        let readme_83 = build_dir_record(23, 1024, 0x00, b"README.TXT;1");
        pvd_root[off..off + readme_83.len()].copy_from_slice(&readme_83);
        off += readme_83.len();
        // 8.3 name: "LONGFI~1.TXT;1"
        let long_83 = build_dir_record(24, 2048, 0x00, b"LONGFI~1.TXT;1");
        pvd_root[off..off + long_83.len()].copy_from_slice(&long_83);
        tmp.write_all(&pvd_root).unwrap();

        // Sector 21-22: Joliet root directory (UTF-16BE names)
        let mut joliet_root_data = vec![0u8; SECTOR_SIZE as usize * 2];
        let mut off = 0;
        let dot = build_joliet_dir_record(21, SECTOR_SIZE as u32 * 2, 0x02, &[0x00]);
        joliet_root_data[off..off + dot.len()].copy_from_slice(&dot);
        off += dot.len();
        let dotdot = build_joliet_dir_record(21, SECTOR_SIZE as u32 * 2, 0x02, &[0x01]);
        joliet_root_data[off..off + dotdot.len()].copy_from_slice(&dotdot);
        off += dotdot.len();
        // UTF-16BE: "readme.txt;1"
        let readme_name = encode_utf16be("readme.txt;1");
        let readme_j = build_joliet_dir_record(23, 1024, 0x00, &readme_name);
        joliet_root_data[off..off + readme_j.len()].copy_from_slice(&readme_j);
        off += readme_j.len();
        // UTF-16BE: "Long Filename With Spaces.txt;1"
        let long_name = encode_utf16be("Long Filename With Spaces.txt;1");
        let long_j = build_joliet_dir_record(24, 2048, 0x00, &long_name);
        joliet_root_data[off..off + long_j.len()].copy_from_slice(&long_j);
        off += long_j.len();
        // UTF-16BE: "données café.txt;1" (with accented chars)
        let unicode_name = encode_utf16be("donn\u{00e9}es caf\u{00e9}.txt;1");
        let unicode_j = build_joliet_dir_record(24, 512, 0x00, &unicode_name);
        joliet_root_data[off..off + unicode_j.len()].copy_from_slice(&unicode_j);
        tmp.write_all(&joliet_root_data).unwrap();

        // Pad remaining sectors
        for _ in 23..total_sectors {
            tmp.write_all(&[0u8; SECTOR_SIZE as usize]).unwrap();
        }

        tmp
    }

    #[test]
    fn joliet_svd_detected() {
        let tmp = build_joliet_iso("JOLIET_TEST");
        let info = parse_iso(tmp.path()).unwrap();
        // Joliet gives 3 files vs PVD's 2, so Joliet should be used
        assert_eq!(info.files.iter().filter(|f| !f.is_directory).count(), 3);
    }

    #[test]
    fn joliet_long_filenames() {
        let tmp = build_joliet_iso("JOLIET_LONG");
        let info = parse_iso(tmp.path()).unwrap();
        let names: Vec<&str> = info.files.iter().map(|f| f.path.as_str()).collect();
        // Joliet gives the proper long name, not the 8.3 "LONGFI~1.TXT"
        assert!(names.contains(&"/Long Filename With Spaces.txt"));
        // Also has the readme
        assert!(names.contains(&"/readme.txt"));
    }

    #[test]
    fn joliet_unicode_filenames() {
        let tmp = build_joliet_iso("JOLIET_UNI");
        let info = parse_iso(tmp.path()).unwrap();
        let names: Vec<&str> = info.files.iter().map(|f| f.path.as_str()).collect();
        assert!(names.contains(&"/donn\u{00e9}es caf\u{00e9}.txt"));
    }

    #[test]
    fn joliet_pvd_fallback_when_no_svd() {
        // build_minimal_iso has no Joliet SVD — PVD should be used
        let tmp = build_minimal_iso("NO_JOLIET", false);
        let info = parse_iso(tmp.path()).unwrap();
        let names: Vec<&str> = info.files.iter().map(|f| f.path.as_str()).collect();
        assert!(names.contains(&"/README.TXT"));
    }

    #[test]
    fn decode_joliet_filename_strips_version() {
        let encoded = encode_utf16be("readme.txt;1");
        let decoded = decode_joliet_filename(&encoded);
        assert_eq!(decoded, "readme.txt");
    }

    #[test]
    fn decode_joliet_filename_no_version() {
        let encoded = encode_utf16be("hello.txt");
        let decoded = decode_joliet_filename(&encoded);
        assert_eq!(decoded, "hello.txt");
    }

    #[test]
    fn is_joliet_svd_level1() {
        let mut buf = [0u8; SECTOR_SIZE as usize];
        buf[88..91].copy_from_slice(JOLIET_ESCAPE_LEVEL1);
        assert!(is_joliet_svd(&buf));
    }

    #[test]
    fn is_joliet_svd_level3() {
        let mut buf = [0u8; SECTOR_SIZE as usize];
        buf[88..91].copy_from_slice(JOLIET_ESCAPE_LEVEL3);
        assert!(is_joliet_svd(&buf));
    }

    #[test]
    fn is_joliet_svd_negative() {
        let buf = [0u8; SECTOR_SIZE as usize];
        assert!(!is_joliet_svd(&buf));
    }

    #[test]
    fn joliet_preserves_pvd_metadata() {
        // Joliet only replaces the file listing, not the PVD's volume_id etc.
        let tmp = build_joliet_iso("MY_VOL_ID");
        let info = parse_iso(tmp.path()).unwrap();
        assert_eq!(info.volume_id, "MY_VOL_ID");
    }
}

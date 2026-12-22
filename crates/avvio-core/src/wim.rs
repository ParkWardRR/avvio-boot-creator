//! WIM container support: on-disk header/lookup-table parsing and `.swm` splitting.
//!
//! The on-disk layout is based on the WIM format specification and wimlib's
//! public documentation, verified byte-for-byte against wimlib-produced
//! fixtures. Nothing here is copied from wimlib (LGPL-3.0) — only the file
//! format is reimplemented.
//!
//! Key facts that make a dependency-free splitter possible:
//!
//! - The lookup table and XML data are stored **uncompressed** (wimlib writes
//!   them with only the `METADATA` reshdr flag set), so no compression codec is
//!   needed to read them.
//! - File data resources are copied **verbatim** — the compressed bytes,
//!   including any chunk table, are relocated as opaque blobs.
//! - Solid resources (`.esd`-style LZMS runs) cannot be split at all — wimlib
//!   itself refuses them (`"Splitting of WIM containing solid resources is not
//!   supported"`), so we refuse them too and the caller may fall back to
//!   `wimlib-imagex` or NTFS.
//!
//! Layouts (all little-endian):
//!
//! - Header: 208 bytes — `magic[8] "MSWIM\0\0\0"`, `hdr_size u32`,
//!   `version u32`, `flags u32`, `chunk_size u32`, `guid[16]`, `part_number u16`,
//!   `total_parts u16`, `image_count u32`, then four resource headers
//!   (blob table, XML, boot metadata, integrity) and `boot_idx u32`.
//! - Resource header (reshdr): 24 bytes — `size_in_wim` (7-byte LE) + `flags u8`
//!   + `offset_in_wim u64` + `uncompressed_size u64`.
//! - Lookup table entry: 50 bytes — reshdr + `part_number u16` + `refcnt u32`
//!   + SHA-1 of the uncompressed data `[20]`.
//!
//! Split set naming follows the convention: `install.swm`, `install2.swm`, …

use crate::error::{Error, Result};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Header size; wimlib only accepts this value.
pub const HEADER_LEN: usize = 208;
/// On-disk size of one resource header.
pub const RESHDR_LEN: usize = 24;
/// On-disk size of one lookup table entry.
pub const LOOKUP_ENTRY_LEN: usize = 50;
/// Split part size: 4094 MiB — just under the 4 GiB FAT32 per-file limit,
/// leaving room for the header/lookup table/XML overhead that wimlib's size
/// accounting (resources only) does not include.
pub const WIM_SPLIT_SIZE: u64 = 4094 * 1024 * 1024;

const WIM_MAGIC: &[u8; 8] = b"MSWIM\0\0\0";
const WIM_VERSION_DEFAULT: u32 = 0x10d00;
const WIM_VERSION_SOLID: u32 = 0xe00;

/// Reshdr flag: metadata resource (an image's directory tree, or the blob
/// table / XML data when it appears in a header reshdr).
pub const RESHDR_FLAG_METADATA: u8 = 0x02;
/// Reshdr flag: resource is compressed with the WIM's default codec.
pub const RESHDR_FLAG_COMPRESSED: u8 = 0x04;
/// Reshdr flag: solid resource (multiple blobs compressed together).
pub const RESHDR_FLAG_SOLID: u8 = 0x10;
/// `uncompressed_size` magic that marks the main entry of a solid run.
const SOLID_RESOURCE_MAGIC: u64 = 0x1_0000_0000;

/// 24-byte WIM resource header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResHdr {
    pub size_in_wim: u64,
    pub flags: u8,
    pub offset_in_wim: u64,
    pub uncompressed_size: u64,
}

impl ResHdr {
    fn parse(b: &[u8]) -> Result<Self> {
        let raw = b
            .get(..RESHDR_LEN)
            .ok_or_else(|| Error::Unsupported("truncated WIM resource header".into()))?;
        let mut size = [0u8; 8];
        size[..7].copy_from_slice(&raw[0..7]);
        Ok(Self {
            size_in_wim: u64::from_le_bytes(size),
            flags: raw[7],
            offset_in_wim: u64::from_le_bytes(raw[8..16].try_into().unwrap()),
            uncompressed_size: u64::from_le_bytes(raw[16..24].try_into().unwrap()),
        })
    }

    fn write(&self, out: &mut Vec<u8>) {
        let size = self.size_in_wim.to_le_bytes();
        out.extend_from_slice(&size[..7]);
        out.push(self.flags);
        out.extend_from_slice(&self.offset_in_wim.to_le_bytes());
        out.extend_from_slice(&self.uncompressed_size.to_le_bytes());
    }
}

/// One 50-byte lookup table entry (a "blob" — file data or an image metadata
/// resource).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookupEntry {
    pub reshdr: ResHdr,
    /// Which split part holds this resource (1-based).
    pub part_number: u16,
    pub refcnt: u32,
    pub sha1: [u8; 20],
}

impl LookupEntry {
    fn parse(b: &[u8]) -> Result<Self> {
        let raw = b
            .get(..LOOKUP_ENTRY_LEN)
            .ok_or_else(|| Error::Unsupported("truncated WIM lookup table entry".into()))?;
        Ok(Self {
            reshdr: ResHdr::parse(&raw[0..RESHDR_LEN])?,
            part_number: u16::from_le_bytes(raw[24..26].try_into().unwrap()),
            refcnt: u32::from_le_bytes(raw[26..30].try_into().unwrap()),
            sha1: raw[30..50].try_into().unwrap(),
        })
    }

    fn write(&self, out: &mut Vec<u8>) {
        self.reshdr.write(out);
        out.extend_from_slice(&self.part_number.to_le_bytes());
        out.extend_from_slice(&self.refcnt.to_le_bytes());
        out.extend_from_slice(&self.sha1);
    }

    /// Whether this is an image metadata resource (goes to part 1 when split).
    pub fn is_metadata(&self) -> bool {
        self.reshdr.flags & RESHDR_FLAG_METADATA != 0
    }
}

/// Parsed WIM header (the fields we need).
#[derive(Debug, Clone)]
pub struct WimHeader {
    pub version: u32,
    pub flags: u32,
    pub chunk_size: u32,
    pub guid: [u8; 16],
    pub part_number: u16,
    pub total_parts: u16,
    pub image_count: u32,
    pub blob_table: ResHdr,
    pub xml_data: ResHdr,
    pub boot_metadata: ResHdr,
    pub boot_idx: u32,
    pub integrity: ResHdr,
}

/// Everything a splitter needs from the source WIM.
#[derive(Debug)]
pub struct WimSummary {
    pub header: WimHeader,
    pub entries: Vec<LookupEntry>,
    pub xml: Vec<u8>,
}

impl WimHeader {
    fn parse(b: &[u8]) -> Result<Self> {
        let raw = b
            .get(..HEADER_LEN)
            .ok_or_else(|| Error::Unsupported("truncated WIM header".into()))?;
        if &raw[0..8] != WIM_MAGIC.as_slice() {
            return Err(Error::Unsupported("not a WIM file (bad magic)".into()));
        }
        let hdr_size = u32::from_le_bytes(raw[8..12].try_into().unwrap());
        if hdr_size as usize != HEADER_LEN {
            return Err(Error::Unsupported(format!(
                "unsupported WIM header size {hdr_size}"
            )));
        }
        let header = Self {
            version: u32::from_le_bytes(raw[12..16].try_into().unwrap()),
            flags: u32::from_le_bytes(raw[16..20].try_into().unwrap()),
            chunk_size: u32::from_le_bytes(raw[20..24].try_into().unwrap()),
            guid: raw[24..40].try_into().unwrap(),
            part_number: u16::from_le_bytes(raw[40..42].try_into().unwrap()),
            total_parts: u16::from_le_bytes(raw[42..44].try_into().unwrap()),
            image_count: u32::from_le_bytes(raw[44..48].try_into().unwrap()),
            blob_table: ResHdr::parse(&raw[48..72])?,
            xml_data: ResHdr::parse(&raw[72..96])?,
            boot_metadata: ResHdr::parse(&raw[96..120])?,
            boot_idx: u32::from_le_bytes(raw[120..124].try_into().unwrap()),
            integrity: ResHdr::parse(&raw[124..148])?,
        };
        if header.version != WIM_VERSION_DEFAULT && header.version != WIM_VERSION_SOLID {
            return Err(Error::Unsupported(format!(
                "unsupported WIM version 0x{:x}",
                header.version
            )));
        }
        if header.part_number == 0 || header.part_number > header.total_parts {
            return Err(Error::Unsupported(format!(
                "invalid WIM part numbering {}/{}",
                header.part_number, header.total_parts
            )));
        }
        Ok(header)
    }

    fn write(&self, out: &mut [u8; HEADER_LEN]) {
        out[0..8].copy_from_slice(WIM_MAGIC);
        out[8..12].copy_from_slice(&(HEADER_LEN as u32).to_le_bytes());
        out[12..16].copy_from_slice(&self.version.to_le_bytes());
        out[16..20].copy_from_slice(&self.flags.to_le_bytes());
        out[20..24].copy_from_slice(&self.chunk_size.to_le_bytes());
        out[24..40].copy_from_slice(&self.guid);
        out[40..42].copy_from_slice(&self.part_number.to_le_bytes());
        out[42..44].copy_from_slice(&self.total_parts.to_le_bytes());
        out[44..48].copy_from_slice(&self.image_count.to_le_bytes());
        let mut scratch = Vec::with_capacity(RESHDR_LEN);
        for (at, reshdr) in [
            (48, &self.blob_table),
            (72, &self.xml_data),
            (96, &self.boot_metadata),
            (124, &self.integrity),
        ] {
            scratch.clear();
            reshdr.write(&mut scratch);
            out[at..at + RESHDR_LEN].copy_from_slice(&scratch);
        }
        out[120..124].copy_from_slice(&self.boot_idx.to_le_bytes());
    }
}

fn read_at(file: &mut File, offset: u64, len: usize) -> Result<Vec<u8>> {
    let mut buf = vec![0u8; len];
    file.seek(SeekFrom::Start(offset)).map_err(Error::Io)?;
    file.read_exact(&mut buf).map_err(Error::Io)?;
    Ok(buf)
}

/// Parse the header, lookup table and XML data of a WIM.
///
/// The lookup table must be stored uncompressed (which is what wimlib and
/// `imagex` write). Solid WIMs parse here but are rejected by the splitter.
pub fn read_wim_summary(path: &Path) -> Result<WimSummary> {
    let mut file = File::open(path).map_err(Error::Io)?;
    let header = WimHeader::parse(&read_at(&mut file, 0, HEADER_LEN)?)?;

    if header.blob_table.size_in_wim % LOOKUP_ENTRY_LEN as u64 != 0 {
        return Err(Error::Unsupported(format!(
            "lookup table size {} is not a multiple of {LOOKUP_ENTRY_LEN}",
            header.blob_table.size_in_wim
        )));
    }
    if header.blob_table.size_in_wim > 64 * 1024 * 1024 {
        return Err(Error::Unsupported("lookup table exceeds 64 MiB".into()));
    }
    if header.blob_table.flags & RESHDR_FLAG_COMPRESSED != 0 {
        return Err(Error::Unsupported(
            "compressed lookup table: not supported by the built-in splitter \
             (use wimlib-imagex or NTFS)"
                .into(),
        ));
    }
    if header.xml_data.flags & RESHDR_FLAG_COMPRESSED != 0 {
        return Err(Error::Unsupported(
            "compressed XML data: not supported by the built-in splitter".into(),
        ));
    }

    let table = read_at(
        &mut file,
        header.blob_table.offset_in_wim,
        header.blob_table.size_in_wim as usize,
    )?;
    let entries = table
        .chunks_exact(LOOKUP_ENTRY_LEN)
        .map(LookupEntry::parse)
        .collect::<Result<Vec<_>>>()?;

    let xml = read_at(
        &mut file,
        header.xml_data.offset_in_wim,
        header.xml_data.size_in_wim as usize,
    )?;

    Ok(WimSummary {
        header,
        entries,
        xml,
    })
}

/// Whether the WIM contains solid resources (which cannot be split).
pub fn has_solid_resources(summary: &WimSummary) -> bool {
    if summary.header.version == WIM_VERSION_SOLID {
        return true;
    }
    summary.entries.iter().any(|e| {
        e.reshdr.flags & RESHDR_FLAG_SOLID != 0
            || e.reshdr.uncompressed_size == SOLID_RESOURCE_MAGIC
    })
}

/// One unique stored resource (source-order dedup by source offset).
#[derive(Debug, Clone, Copy)]
struct Resource {
    src_offset: u64,
    stored_size: u64,
    is_metadata: bool,
}

fn plan_parts(entries: &[LookupEntry], max_part_size: u64) -> Result<Vec<Vec<usize>>> {
    // Unique resources: metadata first (wimlib packs image metadata before
    // anything else), then data in sequential (offset) order.
    let mut resources: BTreeMap<u64, Resource> = BTreeMap::new();
    for e in entries {
        resources
            .entry(e.reshdr.offset_in_wim)
            .or_insert(Resource {
                src_offset: e.reshdr.offset_in_wim,
                stored_size: e.reshdr.size_in_wim,
                is_metadata: e.is_metadata(),
            });
    }
    let mut order: Vec<Resource> = Vec::with_capacity(resources.len());
    order.extend(resources.values().filter(|r| r.is_metadata).copied());
    order.extend(resources.values().filter(|r| !r.is_metadata).copied());

    // wimlib (split.c): a new part starts when the next resource would exceed
    // the limit, unless it is metadata or the part is still empty.
    let mut parts: Vec<Vec<u64>> = vec![Vec::new()];
    let mut part_size: u64 = 0;
    for res in &order {
        if part_size + res.stored_size >= max_part_size
            && !(res.is_metadata || part_size == 0)
        {
            parts.push(Vec::new());
            part_size = 0;
        }
        parts.last_mut().unwrap().push(res.src_offset);
        part_size += res.stored_size;
    }

    // Map back to entry indices per part (source entry order preserved).
    Ok(parts
        .into_iter()
        .map(|offsets| {
            let set: std::collections::HashSet<u64> = offsets.into_iter().collect();
            entries
                .iter()
                .enumerate()
                .filter(|(_, e)| set.contains(&e.reshdr.offset_in_wim))
                .map(|(i, _)| i)
                .collect()
        })
        .collect())
}

fn part_file_name(stem: &str, part_number: u16) -> String {
    if part_number == 1 {
        format!("{stem}.swm")
    } else {
        format!("{stem}{part_number}.swm")
    }
}

/// Split a non-solid WIM into a `.swm` set with 4094 MiB part size.
///
/// Replaces the source file with `install.swm` + `install2.swm` + … (the
/// original cannot live on a FAT32 target anyway). Returns the part file names.
pub fn split_wim(wim_path: &Path) -> Result<Vec<String>> {
    split_wim_with_part_size(wim_path, WIM_SPLIT_SIZE)
}

/// [`split_wim`] with an explicit part size in bytes (for tests and tooling).
///
/// `part_size` is the resource-data budget per part, matching wimlib's
/// accounting: header, lookup table and XML overhead are not counted.
pub fn split_wim_with_part_size(wim_path: &Path, part_size: u64) -> Result<Vec<String>> {
    if part_size == 0 {
        return Err(Error::Unsupported("part size must be non-zero".into()));
    }
    let summary = read_wim_summary(wim_path)?;
    if has_solid_resources(&summary) {
        return Err(Error::Unsupported(
            "WIM contains solid resources (typical of install.esd) — cannot be \
             split. Use NTFS, or convert to non-solid first."
                .into(),
        ));
    }

    let part_entries = plan_parts(&summary.entries, part_size)?;
    let total_parts = part_entries.len();
    if total_parts > u16::MAX as usize {
        return Err(Error::Unsupported("too many split parts".into()));
    }

    let mut source = File::open(wim_path).map_err(Error::Io)?;
    let mut guid = [0u8; 16];
    getrandom::fill(&mut guid).map_err(|e| {
        Error::Unsupported(format!("cannot generate WIM GUID: {e}"))
    })?;

    let stem = wim_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("install");
    let dir = wim_path.parent().unwrap_or_else(|| Path::new("."));
    let mut names = Vec::with_capacity(total_parts);
    let mut copy_buf = vec![0u8; 1024 * 1024];

    for (idx, entry_indices) in part_entries.iter().enumerate() {
        let part_number = (idx + 1) as u16;
        let name = part_file_name(stem, part_number);
        let out_path = dir.join(&name);
        let mut out = File::create(&out_path).map_err(Error::Io)?;
        // Leave room for the header; resources are written after it.
        out.seek(SeekFrom::Start(HEADER_LEN as u64))
            .map_err(Error::Io)?;

        // Layout: [header][resources][lookup table][xml]
        let mut cursor = HEADER_LEN as u64;
        let mut new_entries = Vec::with_capacity(entry_indices.len());
        let mut relocated: BTreeMap<u64, u64> = BTreeMap::new();

        for &ei in entry_indices {
            let entry = &summary.entries[ei];
            let src = entry.reshdr.offset_in_wim;
            let new_offset = match relocated.get(&src) {
                Some(off) => *off,
                None => {
                    source
                        .seek(SeekFrom::Start(src))
                        .map_err(Error::Io)?;
                    let mut remaining = entry.reshdr.size_in_wim;
                    while remaining > 0 {
                        let n = copy_buf.len().min(remaining as usize);
                        source
                            .read_exact(&mut copy_buf[..n])
                            .map_err(Error::Io)?;
                        out.write_all(&copy_buf[..n]).map_err(Error::Io)?;
                        remaining -= n as u64;
                    }
                    relocated.insert(src, cursor);
                    let at = cursor;
                    cursor += entry.reshdr.size_in_wim;
                    at
                }
            };
            new_entries.push(LookupEntry {
                reshdr: ResHdr {
                    offset_in_wim: new_offset,
                    ..entry.reshdr
                },
                part_number,
                refcnt: entry.refcnt,
                sha1: entry.sha1,
            });
        }

        // Lookup table.
        let mut table = Vec::with_capacity(new_entries.len() * LOOKUP_ENTRY_LEN);
        for e in &new_entries {
            e.write(&mut table);
        }
        let table_offset = cursor;
        cursor += table.len() as u64;

        // XML data (verbatim, in every part).
        let xml_offset = cursor;

        // Header.
        let boot_metadata = if part_number == 1 {
            ResHdr {
                offset_in_wim: relocated
                    .get(&summary.header.boot_metadata.offset_in_wim)
                    .copied()
                    .unwrap_or(0),
                ..summary.header.boot_metadata
            }
        } else {
            ResHdr {
                size_in_wim: 0,
                flags: 0,
                offset_in_wim: 0,
                uncompressed_size: 0,
            }
        };
        let header = WimHeader {
            guid,
            part_number,
            total_parts: total_parts as u16,
            boot_metadata,
            boot_idx: if part_number == 1 {
                summary.header.boot_idx
            } else {
                0
            },
            blob_table: ResHdr {
                size_in_wim: table.len() as u64,
                flags: RESHDR_FLAG_METADATA,
                offset_in_wim: table_offset,
                uncompressed_size: table.len() as u64,
            },
            xml_data: ResHdr {
                size_in_wim: summary.xml.len() as u64,
                flags: RESHDR_FLAG_METADATA,
                offset_in_wim: xml_offset,
                uncompressed_size: summary.xml.len() as u64,
            },
            integrity: ResHdr {
                size_in_wim: 0,
                flags: 0,
                offset_in_wim: 0,
                uncompressed_size: 0,
            },
            ..summary.header.clone()
        };
        let mut header_bytes = [0u8; HEADER_LEN];
        header.write(&mut header_bytes);

        out.seek(SeekFrom::Start(0)).map_err(Error::Io)?;
        out.write_all(&header_bytes).map_err(Error::Io)?;
        out.seek(SeekFrom::Start(table_offset)).map_err(Error::Io)?;
        out.write_all(&table).map_err(Error::Io)?;
        out.seek(SeekFrom::Start(xml_offset)).map_err(Error::Io)?;
        out.write_all(&summary.xml).map_err(Error::Io)?;
        out.flush().map_err(Error::Io)?;

        names.push(name);
    }

    // The oversized original cannot live on the FAT32 target.
    fs::remove_file(wim_path).map_err(Error::Io)?;
    Ok(names)
}

/// Extract WIM paths into `dest` using an external `wimlib-imagex` (optional).
///
/// Used for things the built-in container layer deliberately does not do
/// (decompression + directory-tree walking), such as pulling the `Windows CA
/// 2023` `_EX` bootloaders out of `boot.wim`. This shells out to a separate
/// program — avvio itself stays dependency-free, and when `wimlib-imagex` is
/// absent the error says so and names the alternative.
///
/// Tries `image` first and falls back to image 1 (unofficial ISOs don't always
/// have Windows Setup at index 2).
pub fn extract_paths(wim_path: &Path, image: u32, paths: &[&str], dest: &Path) -> Result<()> {
    let try_index = |index: u32| -> Result<()> {
        let mut cmd = std::process::Command::new("wimlib-imagex");
        cmd.arg("extract")
            .arg(wim_path)
            .arg(index.to_string())
            .args(paths)
            .arg(format!("--dest={}", dest.display()))
            .arg("--no-acls");
        let output = cmd.output().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::Unsupported(
                    "wimlib-imagex not found — install wimlib to extract files from WIMs"
                        .into(),
                )
            } else {
                Error::Io(e)
            }
        })?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::Unsupported(format!(
                "wimlib-imagex extract (image {index}) failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )))
        }
    };

    match try_index(image) {
        Ok(()) => Ok(()),
        Err(first) if image != 1 => try_index(1).map_err(|_| first),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    fn copy_fixture(name: &str, tmp: &Path) -> PathBuf {
        let dst = tmp.join("install.wim");
        fs::copy(fixture(name), &dst).unwrap();
        dst
    }

    #[test]
    fn parses_lzx_fixture() {
        let s = read_wim_summary(&fixture("lzx.wim")).unwrap();
        assert_eq!(s.header.version, WIM_VERSION_DEFAULT);
        assert_eq!(s.header.image_count, 1);
        assert_eq!(s.entries.len(), 3);
        assert!(s.entries[0].is_metadata());
        assert_eq!(s.entries[0].reshdr.flags, RESHDR_FLAG_METADATA | RESHDR_FLAG_COMPRESSED);
        assert!(!s.entries[1].is_metadata());
        assert_eq!(s.xml.len(), 766);
        assert!(!has_solid_resources(&s));
    }

    #[test]
    fn parses_all_compression_fixtures() {
        for name in ["lzx.wim", "xpress.wim", "none.wim"] {
            let s = read_wim_summary(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(s.entries.len(), 3, "{name}");
            assert_eq!(s.header.total_parts, 1, "{name}");
        }
    }

    #[test]
    fn rejects_bad_magic() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("bogus.wim");
        fs::write(&p, [0u8; 208]).unwrap();
        assert!(read_wim_summary(&p).is_err());
    }

    #[test]
    fn refuses_solid_resources() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("solid.wim");
        // Minimal synthetic WIM: header + one solid-flagged lookup entry + xml.
        let mut data = vec![0u8; 0];
        let mut header = [0u8; HEADER_LEN];
        let hdr = WimHeader {
            version: WIM_VERSION_DEFAULT,
            flags: 0,
            chunk_size: 32768,
            guid: [1; 16],
            part_number: 1,
            total_parts: 1,
            image_count: 1,
            blob_table: ResHdr {
                size_in_wim: LOOKUP_ENTRY_LEN as u64,
                flags: RESHDR_FLAG_METADATA,
                offset_in_wim: (HEADER_LEN + 8) as u64,
                uncompressed_size: LOOKUP_ENTRY_LEN as u64,
            },
            xml_data: ResHdr {
                size_in_wim: 8,
                flags: RESHDR_FLAG_METADATA,
                offset_in_wim: HEADER_LEN as u64,
                uncompressed_size: 8,
            },
            boot_metadata: ResHdr {
                size_in_wim: 0,
                flags: 0,
                offset_in_wim: 0,
                uncompressed_size: 0,
            },
            boot_idx: 0,
            integrity: ResHdr {
                size_in_wim: 0,
                flags: 0,
                offset_in_wim: 0,
                uncompressed_size: 0,
            },
        };
        hdr.write(&mut header);
        data.extend_from_slice(&header);
        data.extend_from_slice(b"<xml/>!!"); // 8 bytes of "xml"
        let entry = LookupEntry {
            reshdr: ResHdr {
                size_in_wim: 100,
                flags: RESHDR_FLAG_SOLID,
                offset_in_wim: 0,
                uncompressed_size: SOLID_RESOURCE_MAGIC,
            },
            part_number: 1,
            refcnt: 1,
            sha1: [0; 20],
        };
        let mut table = Vec::new();
        entry.write(&mut table);
        data.extend_from_slice(&table);
        fs::write(&p, &data).unwrap();

        let summary = read_wim_summary(&p).unwrap();
        assert!(has_solid_resources(&summary));
        let err = split_wim_with_part_size(&p, 4094 * 1024 * 1024).unwrap_err();
        assert!(err.to_string().contains("solid"), "{err}");
    }

    #[test]
    fn split_roundtrip_single_part() {
        let tmp = tempfile::tempdir().unwrap();
        let wim = copy_fixture("lzx.wim", tmp.path());
        let names = split_wim_with_part_size(&wim, 1024 * 1024).unwrap();
        assert_eq!(names, vec!["install.swm"]);
        assert!(!wim.exists(), "original must be removed");

        let part = tmp.path().join("install.swm");
        let s = read_wim_summary(&part).unwrap();
        assert_eq!(s.header.part_number, 1);
        assert_eq!(s.header.total_parts, 1);
        assert_eq!(s.entries.len(), 3);
        assert_eq!(s.xml, read_wim_summary(&fixture("lzx.wim")).unwrap().xml);
    }

    #[test]
    fn split_produces_valid_parts_and_keeps_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let wim = copy_fixture("lzx.wim", tmp.path());
        let original = fs::read(fixture("lzx.wim")).unwrap();
        let src_summary = read_wim_summary(&fixture("lzx.wim")).unwrap();

        // 254 bytes of resources total (242 + 6 + 6); a 250-byte budget forces
        // the second 6-byte blob into part 2 (wimlib rollover semantics).
        let names = split_wim_with_part_size(&wim, 250).unwrap();
        assert_eq!(names, vec!["install.swm", "install2.swm"]);

        let mut all_guid = Vec::new();
        let mut total_entries = 0;
        for (i, name) in names.iter().enumerate() {
            let s = read_wim_summary(&tmp.path().join(name)).unwrap();
            assert_eq!(s.header.part_number, (i + 1) as u16);
            assert_eq!(s.header.total_parts, 2);
            assert_eq!(s.header.image_count, 1);
            all_guid.push(s.header.guid);
            total_entries += s.entries.len();

            for e in &s.entries {
                assert_eq!(e.part_number, (i + 1) as u16);
                // Resource bytes must be verbatim copies of the source.
                let stored = read_at(
                    &mut File::open(tmp.path().join(name)).unwrap(),
                    e.reshdr.offset_in_wim,
                    e.reshdr.size_in_wim as usize,
                )
                .unwrap();
                let src = read_at(
                    &mut File::open(fixture("lzx.wim")).unwrap(),
                    // find the source entry with the same hash
                    src_summary
                        .entries
                        .iter()
                        .find(|x| x.sha1 == e.sha1)
                        .unwrap()
                        .reshdr
                        .offset_in_wim,
                    e.reshdr.size_in_wim as usize,
                )
                .unwrap();
                assert_eq!(stored, src);
            }

            // Only part 1 keeps boot metadata and the metadata resource.
            if i == 0 {
                assert!(s.entries.iter().any(|e| e.is_metadata()));
                assert_eq!(s.header.boot_idx, src_summary.header.boot_idx);
            } else {
                assert!(!s.entries.iter().any(|e| e.is_metadata()));
                assert_eq!(s.header.boot_idx, 0);
                assert_eq!(s.header.boot_metadata.offset_in_wim, 0);
            }
        }
        assert_eq!(all_guid[0], all_guid[1], "parts must share one GUID");
        assert_eq!(total_entries, 3);
        let _ = original;
    }

    #[test]
    fn split_esd_name_maps_to_swm() {
        assert_eq!(part_file_name("install", 1), "install.swm");
        assert_eq!(part_file_name("install", 2), "install2.swm");
        assert_eq!(part_file_name("install", 3), "install3.swm");
    }

    #[test]
    fn read_summary_empty_file() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("empty.wim");
        fs::write(&p, &[]).unwrap();
        let err = read_wim_summary(&p).unwrap_err();
        assert!(
            err.to_string().contains("truncated") || err.to_string().contains("failed"),
            "expected truncation/read error, got: {err}"
        );
    }

    #[test]
    fn read_summary_truncated_header() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("short.wim");
        let mut data = vec![0u8; 100];
        data[0..8].copy_from_slice(WIM_MAGIC);
        fs::write(&p, &data).unwrap();
        let err = read_wim_summary(&p).unwrap_err();
        assert!(
            err.to_string().contains("truncated") || err.to_string().contains("failed"),
            "expected truncation error, got: {err}"
        );
    }

    #[test]
    fn split_with_zero_part_size_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let wim = copy_fixture("lzx.wim", tmp.path());
        let err = split_wim_with_part_size(&wim, 0).unwrap_err();
        assert!(err.to_string().contains("non-zero"), "{err}");
    }

    #[test]
    fn split_with_tiny_part_size_still_works() {
        let tmp = tempfile::tempdir().unwrap();
        let wim = copy_fixture("lzx.wim", tmp.path());
        // 1 byte budget — each non-metadata resource goes to its own part
        let names = split_wim_with_part_size(&wim, 1).unwrap();
        assert!(names.len() >= 2, "expected multiple parts, got {}", names.len());
        for name in &names {
            let part = tmp.path().join(name);
            let s = read_wim_summary(&part).unwrap();
            assert!(s.header.total_parts as usize == names.len());
        }
    }

    #[test]
    fn has_solid_resources_false_for_normal_wim() {
        let s = read_wim_summary(&fixture("lzx.wim")).unwrap();
        assert!(!has_solid_resources(&s));
    }

    #[test]
    fn reshdr_roundtrip() {
        let original = ResHdr {
            size_in_wim: 12345,
            flags: RESHDR_FLAG_COMPRESSED | RESHDR_FLAG_METADATA,
            offset_in_wim: 0xDEAD_BEEF_CAFE,
            uncompressed_size: 99999,
        };
        let mut buf = Vec::new();
        original.write(&mut buf);
        assert_eq!(buf.len(), RESHDR_LEN);
        let parsed = ResHdr::parse(&buf).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn lookup_entry_roundtrip() {
        let entry = LookupEntry {
            reshdr: ResHdr {
                size_in_wim: 500,
                flags: RESHDR_FLAG_METADATA,
                offset_in_wim: 208,
                uncompressed_size: 500,
            },
            part_number: 1,
            refcnt: 3,
            sha1: [0xAB; 20],
        };
        let mut buf = Vec::new();
        entry.write(&mut buf);
        assert_eq!(buf.len(), LOOKUP_ENTRY_LEN);
        let parsed = LookupEntry::parse(&buf).unwrap();
        assert_eq!(parsed, entry);
    }

    #[test]
    fn header_rejects_wrong_hdr_size() {
        let mut data = vec![0u8; HEADER_LEN];
        data[0..8].copy_from_slice(WIM_MAGIC);
        data[8..12].copy_from_slice(&100u32.to_le_bytes()); // wrong hdr_size
        let err = WimHeader::parse(&data).unwrap_err();
        assert!(err.to_string().contains("header size"), "{err}");
    }

    #[test]
    fn header_rejects_unsupported_version() {
        let mut data = vec![0u8; HEADER_LEN];
        data[0..8].copy_from_slice(WIM_MAGIC);
        data[8..12].copy_from_slice(&(HEADER_LEN as u32).to_le_bytes());
        data[12..16].copy_from_slice(&0xFFFFu32.to_le_bytes()); // bad version
        let err = WimHeader::parse(&data).unwrap_err();
        assert!(err.to_string().contains("version"), "{err}");
    }

    #[test]
    fn header_rejects_invalid_part_numbering() {
        let mut data = vec![0u8; HEADER_LEN];
        data[0..8].copy_from_slice(WIM_MAGIC);
        data[8..12].copy_from_slice(&(HEADER_LEN as u32).to_le_bytes());
        data[12..16].copy_from_slice(&WIM_VERSION_DEFAULT.to_le_bytes());
        // part_number=0, total_parts=1 → invalid
        data[40..42].copy_from_slice(&0u16.to_le_bytes());
        data[42..44].copy_from_slice(&1u16.to_le_bytes());
        let err = WimHeader::parse(&data).unwrap_err();
        assert!(err.to_string().contains("part numbering"), "{err}");
    }
}

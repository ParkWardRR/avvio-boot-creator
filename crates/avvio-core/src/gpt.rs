use std::io::{self, Seek, SeekFrom, Write};

use crate::mbr::{MbrPartitionEntry, MbrTable, PT_GPT_PROTECTIVE};

const SECTOR_SIZE: u64 = 512;
const GPT_HEADER_SIZE: u32 = 92;
const GPT_SIGNATURE: &[u8; 8] = b"EFI PART";
const GPT_REVISION: u32 = 0x00010000;
const ENTRY_SIZE: u32 = 128;
const ENTRIES_PER_TABLE: u32 = 128;

pub const GUID_ESP: [u8; 16] = guid_mixed("C12A7328-F81F-11D2-BA4B-00A0C93EC93B");
pub const GUID_BASIC_DATA: [u8; 16] = guid_mixed("EBD0A0A2-B9E5-4433-87C0-68B6B72699C7");
pub const GUID_LINUX_FS: [u8; 16] = guid_mixed("0FC63DAF-8483-4772-8E79-3D69D8477DE4");
pub const GUID_MS_RESERVED: [u8; 16] = guid_mixed("E3C9E316-0B5C-4DB8-817D-F92DF00215AE");

/// Attribute: do not assign a drive letter (used by UEFI:NTFS shim partition).
pub const ATTR_NO_DRIVE_LETTER: u64 = 1 << 63;

const fn hex_digit(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'A'..=b'F' => b - b'A' + 10,
        b'a'..=b'f' => b - b'a' + 10,
        _ => panic!("invalid hex digit"),
    }
}

const fn hex_byte(hi: u8, lo: u8) -> u8 {
    (hex_digit(hi) << 4) | hex_digit(lo)
}

/// Parse a GUID string in mixed-endian format (first three groups little-endian, last two big-endian).
const fn guid_mixed(s: &str) -> [u8; 16] {
    let b = s.as_bytes();
    // Format: 8-4-4-4-12  (indices: 0..8 - 9..13 - 14..18 - 19..23 - 24..36)
    let mut out = [0u8; 16];
    // Group 1: 4 bytes, little-endian
    out[0] = hex_byte(b[6], b[7]);
    out[1] = hex_byte(b[4], b[5]);
    out[2] = hex_byte(b[2], b[3]);
    out[3] = hex_byte(b[0], b[1]);
    // Group 2: 2 bytes, little-endian
    out[4] = hex_byte(b[11], b[12]);
    out[5] = hex_byte(b[9], b[10]);
    // Group 3: 2 bytes, little-endian
    out[6] = hex_byte(b[16], b[17]);
    out[7] = hex_byte(b[14], b[15]);
    // Group 4: 2 bytes, big-endian
    out[8] = hex_byte(b[19], b[20]);
    out[9] = hex_byte(b[21], b[22]);
    // Group 5: 6 bytes, big-endian
    out[10] = hex_byte(b[24], b[25]);
    out[11] = hex_byte(b[26], b[27]);
    out[12] = hex_byte(b[28], b[29]);
    out[13] = hex_byte(b[30], b[31]);
    out[14] = hex_byte(b[32], b[33]);
    out[15] = hex_byte(b[34], b[35]);
    out
}

/// Inline CRC32 (IEEE/ISO 3309) — no external dependency.
fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

#[derive(Debug, Clone)]
pub struct GptPartitionEntry {
    pub type_guid: [u8; 16],
    pub unique_guid: [u8; 16],
    pub start_lba: u64,
    pub end_lba: u64,
    pub attributes: u64,
    pub name: String,
}

impl GptPartitionEntry {
    fn to_bytes(&self) -> [u8; ENTRY_SIZE as usize] {
        let mut buf = [0u8; ENTRY_SIZE as usize];
        buf[0..16].copy_from_slice(&self.type_guid);
        buf[16..32].copy_from_slice(&self.unique_guid);
        buf[32..40].copy_from_slice(&self.start_lba.to_le_bytes());
        buf[40..48].copy_from_slice(&self.end_lba.to_le_bytes());
        buf[48..56].copy_from_slice(&self.attributes.to_le_bytes());
        // Name: UTF-16LE, up to 36 code units (72 bytes at offset 56)
        let name_chars: Vec<u16> = self.name.encode_utf16().take(36).collect();
        for (i, &ch) in name_chars.iter().enumerate() {
            let off = 56 + i * 2;
            buf[off..off + 2].copy_from_slice(&ch.to_le_bytes());
        }
        buf
    }

    fn from_bytes(data: &[u8; ENTRY_SIZE as usize]) -> Self {
        let type_guid: [u8; 16] = data[0..16].try_into().unwrap();
        let unique_guid: [u8; 16] = data[16..32].try_into().unwrap();
        let start_lba = u64::from_le_bytes(data[32..40].try_into().unwrap());
        let end_lba = u64::from_le_bytes(data[40..48].try_into().unwrap());
        let attributes = u64::from_le_bytes(data[48..56].try_into().unwrap());
        let name_u16: Vec<u16> = (0..36)
            .map(|i| u16::from_le_bytes(data[56 + i * 2..58 + i * 2].try_into().unwrap()))
            .take_while(|&c| c != 0)
            .collect();
        let name = String::from_utf16_lossy(&name_u16);
        Self {
            type_guid,
            unique_guid,
            start_lba,
            end_lba,
            attributes,
            name,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GptTable {
    pub disk_guid: [u8; 16],
    pub partitions: Vec<GptPartitionEntry>,
}

impl GptTable {
    /// Serialize the full GPT layout (protective MBR + primary header + entries + backup).
    /// `disk_sectors` is the total number of 512-byte sectors on the disk.
    pub fn write_to(&self, writer: &mut (impl Write + Seek), disk_sectors: u64) -> io::Result<()> {
        let entry_array_sectors =
            (ENTRIES_PER_TABLE * ENTRY_SIZE + SECTOR_SIZE as u32 - 1) / SECTOR_SIZE as u32;
        let first_usable = 2 + entry_array_sectors as u64; // LBA 34
        let last_usable = disk_sectors - 1 - entry_array_sectors as u64 - 1; // last LBA before backup entries
        let backup_lba = disk_sectors - 1;
        let backup_entries_start = disk_sectors - 1 - entry_array_sectors as u64;

        // 1. Protective MBR
        let pmbr = MbrTable {
            disk_signature: 0,
            partitions: vec![MbrPartitionEntry {
                status: 0x00,
                partition_type: PT_GPT_PROTECTIVE,
                start_lba: 1,
                size_sectors: if disk_sectors - 1 > u32::MAX as u64 {
                    u32::MAX
                } else {
                    (disk_sectors - 1) as u32
                },
            }],
        };
        writer.seek(SeekFrom::Start(0))?;
        writer.write_all(&pmbr.to_bytes())?;

        // 2. Build entry array
        let entry_array = self.serialize_entries();
        let entries_crc = crc32(&entry_array);

        // 3. Primary header at LBA 1
        let primary_header = self.build_header(
            1,          // my_lba
            backup_lba, // alternate_lba
            first_usable,
            last_usable,
            2, // partition_entry_start_lba
            entries_crc,
        );
        writer.seek(SeekFrom::Start(SECTOR_SIZE))?;
        writer.write_all(&primary_header)?;

        // 4. Primary entry array at LBA 2
        writer.seek(SeekFrom::Start(2 * SECTOR_SIZE))?;
        writer.write_all(&entry_array)?;

        // 5. Backup entry array
        writer.seek(SeekFrom::Start(backup_entries_start * SECTOR_SIZE))?;
        writer.write_all(&entry_array)?;

        // 6. Backup header at last LBA
        let backup_header = self.build_header(
            backup_lba,
            1, // alternate_lba
            first_usable,
            last_usable,
            backup_entries_start,
            entries_crc,
        );
        writer.seek(SeekFrom::Start(backup_lba * SECTOR_SIZE))?;
        writer.write_all(&backup_header)?;

        Ok(())
    }

    fn serialize_entries(&self) -> Vec<u8> {
        let total_bytes = (ENTRIES_PER_TABLE * ENTRY_SIZE) as usize;
        let mut buf = vec![0u8; total_bytes];
        for (i, entry) in self.partitions.iter().enumerate() {
            let offset = i * ENTRY_SIZE as usize;
            buf[offset..offset + ENTRY_SIZE as usize].copy_from_slice(&entry.to_bytes());
        }
        buf
    }

    fn build_header(
        &self,
        my_lba: u64,
        alternate_lba: u64,
        first_usable: u64,
        last_usable: u64,
        entry_start_lba: u64,
        entries_crc: u32,
    ) -> Vec<u8> {
        let mut hdr = vec![0u8; SECTOR_SIZE as usize];
        hdr[0..8].copy_from_slice(GPT_SIGNATURE);
        hdr[8..12].copy_from_slice(&GPT_REVISION.to_le_bytes());
        hdr[12..16].copy_from_slice(&GPT_HEADER_SIZE.to_le_bytes());
        // hdr[16..20] = header CRC32 — filled below
        // hdr[20..24] = reserved (zero)
        hdr[24..32].copy_from_slice(&my_lba.to_le_bytes());
        hdr[32..40].copy_from_slice(&alternate_lba.to_le_bytes());
        hdr[40..48].copy_from_slice(&first_usable.to_le_bytes());
        hdr[48..56].copy_from_slice(&last_usable.to_le_bytes());
        hdr[56..72].copy_from_slice(&self.disk_guid);
        hdr[72..80].copy_from_slice(&entry_start_lba.to_le_bytes());
        hdr[80..84].copy_from_slice(&ENTRIES_PER_TABLE.to_le_bytes());
        hdr[84..88].copy_from_slice(&ENTRY_SIZE.to_le_bytes());
        hdr[88..92].copy_from_slice(&entries_crc.to_le_bytes());

        // Header CRC32 over the first 92 bytes, with the CRC field zeroed
        let header_crc = crc32(&hdr[..GPT_HEADER_SIZE as usize]);
        hdr[16..20].copy_from_slice(&header_crc.to_le_bytes());

        hdr
    }

    /// Parse a primary GPT header + entries from raw bytes.
    /// `data` must start at LBA 0 and contain at least 34 sectors.
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 34 * SECTOR_SIZE as usize {
            return None;
        }
        let hdr = &data[SECTOR_SIZE as usize..]; // LBA 1
        if &hdr[0..8] != GPT_SIGNATURE {
            return None;
        }

        // Verify header CRC
        let stored_crc = u32::from_le_bytes(hdr[16..20].try_into().ok()?);
        let header_size = u32::from_le_bytes(hdr[12..16].try_into().ok()?) as usize;
        let mut hdr_copy = hdr[..header_size].to_vec();
        hdr_copy[16..20].copy_from_slice(&[0, 0, 0, 0]);
        if crc32(&hdr_copy) != stored_crc {
            return None;
        }

        let disk_guid: [u8; 16] = hdr[56..72].try_into().ok()?;
        let entry_start_lba = u64::from_le_bytes(hdr[72..80].try_into().ok()?);
        let num_entries = u32::from_le_bytes(hdr[80..84].try_into().ok()?);
        let entry_size = u32::from_le_bytes(hdr[84..88].try_into().ok()?);

        if entry_size != ENTRY_SIZE {
            return None;
        }

        let entries_offset = (entry_start_lba * SECTOR_SIZE) as usize;
        let mut partitions = Vec::new();
        for i in 0..num_entries as usize {
            let off = entries_offset + i * ENTRY_SIZE as usize;
            if off + ENTRY_SIZE as usize > data.len() {
                break;
            }
            let entry_data: &[u8; ENTRY_SIZE as usize] =
                data[off..off + ENTRY_SIZE as usize].try_into().ok()?;
            if entry_data.iter().all(|&b| b == 0) {
                continue;
            }
            partitions.push(GptPartitionEntry::from_bytes(entry_data));
        }

        Some(Self {
            disk_guid,
            partitions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn test_disk_guid() -> [u8; 16] {
        guid_mixed("01020304-0506-0708-090A-0B0C0D0E0F10")
    }

    fn test_unique_guid() -> [u8; 16] {
        guid_mixed("A1A2A3A4-B1B2-C1C2-D1D2-E1E2E3E4E5E6")
    }

    #[test]
    fn guid_mixed_endian() {
        let g = guid_mixed("C12A7328-F81F-11D2-BA4B-00A0C93EC93B");
        // First group: C12A7328 → little-endian: 28 73 2A C1
        assert_eq!(g[0], 0x28);
        assert_eq!(g[1], 0x73);
        assert_eq!(g[2], 0x2A);
        assert_eq!(g[3], 0xC1);
        // Last two bytes: C9 3B (big-endian)
        assert_eq!(g[14], 0xC9);
        assert_eq!(g[15], 0x3B);
    }

    #[test]
    fn crc32_known_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF43926);
    }

    #[test]
    fn partition_entry_roundtrips() {
        let entry = GptPartitionEntry {
            type_guid: GUID_ESP,
            unique_guid: test_unique_guid(),
            start_lba: 2048,
            end_lba: 534527,
            attributes: 0,
            name: "EFI System".to_string(),
        };
        let bytes = entry.to_bytes();
        let parsed = GptPartitionEntry::from_bytes(&bytes);
        assert_eq!(parsed.type_guid, GUID_ESP);
        assert_eq!(parsed.start_lba, 2048);
        assert_eq!(parsed.end_lba, 534527);
        assert_eq!(parsed.name, "EFI System");
    }

    #[test]
    fn write_and_parse_single_partition() {
        let disk_sectors: u64 = 2 * 1024 * 1024; // 1 GiB disk
        let table = GptTable {
            disk_guid: test_disk_guid(),
            partitions: vec![GptPartitionEntry {
                type_guid: GUID_ESP,
                unique_guid: test_unique_guid(),
                start_lba: 2048,
                end_lba: 534527,
                attributes: 0,
                name: "EFI System".to_string(),
            }],
        };

        let total_bytes = disk_sectors as usize * 512;
        let mut buf = Cursor::new(vec![0u8; total_bytes]);
        table.write_to(&mut buf, disk_sectors).unwrap();

        let data = buf.into_inner();

        // Check protective MBR
        assert_eq!(data[510], 0x55);
        assert_eq!(data[511], 0xAA);
        let pmbr_type = data[446 + 4];
        assert_eq!(pmbr_type, PT_GPT_PROTECTIVE);

        // Check primary header signature
        assert_eq!(&data[512..520], GPT_SIGNATURE);

        // Parse back
        let parsed = GptTable::from_bytes(&data).unwrap();
        assert_eq!(parsed.disk_guid, test_disk_guid());
        assert_eq!(parsed.partitions.len(), 1);
        assert_eq!(parsed.partitions[0].start_lba, 2048);
        assert_eq!(parsed.partitions[0].name, "EFI System");
    }

    #[test]
    fn write_two_partitions_esp_plus_data() {
        let disk_sectors: u64 = 4 * 1024 * 1024; // 2 GiB
        let table = GptTable {
            disk_guid: test_disk_guid(),
            partitions: vec![
                GptPartitionEntry {
                    type_guid: GUID_ESP,
                    unique_guid: guid_mixed("11111111-2222-3333-4444-555555555555"),
                    start_lba: 2048,
                    end_lba: 534527,
                    attributes: 0,
                    name: "EFI System".to_string(),
                },
                GptPartitionEntry {
                    type_guid: GUID_BASIC_DATA,
                    unique_guid: guid_mixed("66666666-7777-8888-9999-AAAAAAAAAAAA"),
                    start_lba: 534528,
                    end_lba: disk_sectors - 34,
                    attributes: 0,
                    name: "Main Data".to_string(),
                },
            ],
        };

        let total_bytes = disk_sectors as usize * 512;
        let mut buf = Cursor::new(vec![0u8; total_bytes]);
        table.write_to(&mut buf, disk_sectors).unwrap();

        let data = buf.into_inner();
        let parsed = GptTable::from_bytes(&data).unwrap();
        assert_eq!(parsed.partitions.len(), 2);
        assert_eq!(parsed.partitions[0].type_guid, GUID_ESP);
        assert_eq!(parsed.partitions[1].type_guid, GUID_BASIC_DATA);
        assert_eq!(parsed.partitions[1].name, "Main Data");
    }

    #[test]
    fn backup_header_at_last_sector() {
        let disk_sectors: u64 = 2 * 1024 * 1024;
        let table = GptTable {
            disk_guid: test_disk_guid(),
            partitions: vec![],
        };

        let total_bytes = disk_sectors as usize * 512;
        let mut buf = Cursor::new(vec![0u8; total_bytes]);
        table.write_to(&mut buf, disk_sectors).unwrap();

        let data = buf.into_inner();
        let backup_offset = (disk_sectors - 1) as usize * 512;
        assert_eq!(&data[backup_offset..backup_offset + 8], GPT_SIGNATURE);

        // Backup header's my_lba should be the last sector
        let my_lba =
            u64::from_le_bytes(data[backup_offset + 24..backup_offset + 32].try_into().unwrap());
        assert_eq!(my_lba, disk_sectors - 1);

        // Backup header's alternate_lba should be 1 (primary)
        let alt_lba =
            u64::from_le_bytes(data[backup_offset + 32..backup_offset + 40].try_into().unwrap());
        assert_eq!(alt_lba, 1);
    }

    #[test]
    fn header_crc_validates() {
        let disk_sectors: u64 = 2 * 1024 * 1024;
        let table = GptTable {
            disk_guid: test_disk_guid(),
            partitions: vec![],
        };

        let total_bytes = disk_sectors as usize * 512;
        let mut buf = Cursor::new(vec![0u8; total_bytes]);
        table.write_to(&mut buf, disk_sectors).unwrap();

        let data = buf.into_inner();
        let hdr = &data[512..];
        let stored_crc = u32::from_le_bytes(hdr[16..20].try_into().unwrap());
        let mut hdr_copy = hdr[..92].to_vec();
        hdr_copy[16..20].copy_from_slice(&[0, 0, 0, 0]);
        assert_eq!(crc32(&hdr_copy), stored_crc);
    }

    #[test]
    fn linux_partition_guid() {
        let entry = GptPartitionEntry {
            type_guid: GUID_LINUX_FS,
            unique_guid: test_unique_guid(),
            start_lba: 2048,
            end_lba: 1_000_000,
            attributes: 0,
            name: "Linux filesystem".to_string(),
        };
        let bytes = entry.to_bytes();
        let parsed = GptPartitionEntry::from_bytes(&bytes);
        assert_eq!(parsed.type_guid, GUID_LINUX_FS);
        assert_eq!(parsed.name, "Linux filesystem");
    }

    // ── New comprehensive tests ──────────────────────────────────────

    #[test]
    fn from_bytes_corrupt_crc_returns_none() {
        let disk_sectors: u64 = 2 * 1024 * 1024;
        let table = GptTable {
            disk_guid: test_disk_guid(),
            partitions: vec![GptPartitionEntry {
                type_guid: GUID_ESP,
                unique_guid: test_unique_guid(),
                start_lba: 2048,
                end_lba: 534527,
                attributes: 0,
                name: "EFI System".to_string(),
            }],
        };

        let total_bytes = disk_sectors as usize * 512;
        let mut buf = Cursor::new(vec![0u8; total_bytes]);
        table.write_to(&mut buf, disk_sectors).unwrap();

        let mut data = buf.into_inner();
        // Corrupt the header CRC at offset 512+16..512+20
        data[512 + 16] ^= 0xFF;
        data[512 + 17] ^= 0xFF;

        let result = GptTable::from_bytes(&data);
        assert!(result.is_none());
    }

    #[test]
    fn from_bytes_too_small_returns_none() {
        let data = vec![0u8; 16 * 512]; // Only 16 sectors, need 34
        let result = GptTable::from_bytes(&data);
        assert!(result.is_none());
    }

    #[test]
    fn from_bytes_no_signature_returns_none() {
        let data = vec![0u8; 34 * 512];
        let result = GptTable::from_bytes(&data);
        assert!(result.is_none());
    }

    #[test]
    fn zero_partitions_roundtrip() {
        let disk_sectors: u64 = 2 * 1024 * 1024;
        let table = GptTable {
            disk_guid: test_disk_guid(),
            partitions: vec![],
        };

        let total_bytes = disk_sectors as usize * 512;
        let mut buf = Cursor::new(vec![0u8; total_bytes]);
        table.write_to(&mut buf, disk_sectors).unwrap();

        let data = buf.into_inner();
        let parsed = GptTable::from_bytes(&data).unwrap();
        assert_eq!(parsed.partitions.len(), 0);
        assert_eq!(parsed.disk_guid, test_disk_guid());
    }

    #[test]
    fn partition_name_unicode() {
        let entry = GptPartitionEntry {
            type_guid: GUID_BASIC_DATA,
            unique_guid: test_unique_guid(),
            start_lba: 2048,
            end_lba: 1_000_000,
            attributes: 0,
            name: "Données".to_string(),
        };
        let bytes = entry.to_bytes();
        let parsed = GptPartitionEntry::from_bytes(&bytes);
        assert_eq!(parsed.name, "Données");
    }

    #[test]
    fn partition_name_cjk() {
        let entry = GptPartitionEntry {
            type_guid: GUID_BASIC_DATA,
            unique_guid: test_unique_guid(),
            start_lba: 2048,
            end_lba: 1_000_000,
            attributes: 0,
            name: "データ".to_string(),
        };
        let bytes = entry.to_bytes();
        let parsed = GptPartitionEntry::from_bytes(&bytes);
        assert_eq!(parsed.name, "データ");
    }

    #[test]
    fn partition_name_long_truncated() {
        let long_name = "A".repeat(50); // 50 chars, but only 36 fit in GPT
        let entry = GptPartitionEntry {
            type_guid: GUID_BASIC_DATA,
            unique_guid: test_unique_guid(),
            start_lba: 2048,
            end_lba: 1_000_000,
            attributes: 0,
            name: long_name.clone(),
        };
        let bytes = entry.to_bytes();
        let parsed = GptPartitionEntry::from_bytes(&bytes);
        assert_eq!(parsed.name.len(), 36);
        assert_eq!(parsed.name, "A".repeat(36));
    }

    #[test]
    fn attr_no_drive_letter_roundtrip() {
        let entry = GptPartitionEntry {
            type_guid: GUID_BASIC_DATA,
            unique_guid: test_unique_guid(),
            start_lba: 2048,
            end_lba: 534527,
            attributes: ATTR_NO_DRIVE_LETTER,
            name: "Hidden".to_string(),
        };
        let bytes = entry.to_bytes();
        let parsed = GptPartitionEntry::from_bytes(&bytes);
        assert_eq!(parsed.attributes, ATTR_NO_DRIVE_LETTER);
        assert_ne!(parsed.attributes, 0);
    }

    #[test]
    fn protective_mbr_size_for_8gb_disk() {
        let disk_sectors: u64 = 8 * 1024 * 1024 * 1024 / 512; // 8 GiB = 16777216 sectors
        let table = GptTable {
            disk_guid: test_disk_guid(),
            partitions: vec![],
        };

        let mut buf = Cursor::new(vec![0u8; disk_sectors as usize * 512]);
        table.write_to(&mut buf, disk_sectors).unwrap();

        let data = buf.into_inner();
        let pmbr_offset = 446;
        let pmbr_size = u32::from_le_bytes(data[pmbr_offset + 12..pmbr_offset + 16].try_into().unwrap());
        // 8 GiB fits in u32, so size = disk_sectors - 1
        assert_eq!(pmbr_size, (disk_sectors - 1) as u32);
    }

    #[test]
    fn ms_reserved_guid_valid() {
        let entry = GptPartitionEntry {
            type_guid: GUID_MS_RESERVED,
            unique_guid: test_unique_guid(),
            start_lba: 34,
            end_lba: 2047,
            attributes: 0,
            name: "Microsoft reserved".to_string(),
        };
        let bytes = entry.to_bytes();
        let parsed = GptPartitionEntry::from_bytes(&bytes);
        assert_eq!(parsed.type_guid, GUID_MS_RESERVED);
    }

    #[test]
    fn entries_crc_matches_between_primary_and_backup() {
        let disk_sectors: u64 = 2 * 1024 * 1024;
        let table = GptTable {
            disk_guid: test_disk_guid(),
            partitions: vec![GptPartitionEntry {
                type_guid: GUID_ESP,
                unique_guid: test_unique_guid(),
                start_lba: 2048,
                end_lba: 534527,
                attributes: 0,
                name: "EFI".to_string(),
            }],
        };

        let total_bytes = disk_sectors as usize * 512;
        let mut buf = Cursor::new(vec![0u8; total_bytes]);
        table.write_to(&mut buf, disk_sectors).unwrap();

        let data = buf.into_inner();
        // Primary entries CRC from header at LBA 1 offset 88
        let primary_entries_crc = u32::from_le_bytes(data[512 + 88..512 + 92].try_into().unwrap());
        // Backup entries CRC from backup header at last sector offset 88
        let backup_offset = (disk_sectors - 1) as usize * 512;
        let backup_entries_crc = u32::from_le_bytes(data[backup_offset + 88..backup_offset + 92].try_into().unwrap());
        assert_eq!(primary_entries_crc, backup_entries_crc);
    }
}

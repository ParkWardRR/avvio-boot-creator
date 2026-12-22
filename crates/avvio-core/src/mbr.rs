use std::io::{self, Seek, SeekFrom, Write};

pub const MBR_SIZE: usize = 512;
pub const MBR_BOOT_SIG: [u8; 2] = [0x55, 0xAA];
const PARTITION_TABLE_OFFSET: usize = 446;
const ENTRY_SIZE: usize = 16;

pub const PT_EMPTY: u8 = 0x00;
pub const PT_FAT32_LBA: u8 = 0x0C;
pub const PT_FAT16_LBA: u8 = 0x0E;
pub const PT_NTFS: u8 = 0x07;
pub const PT_LINUX: u8 = 0x83;
pub const PT_ESP: u8 = 0xEF;
pub const PT_GPT_PROTECTIVE: u8 = 0xEE;

#[derive(Debug, Clone)]
pub struct MbrPartitionEntry {
    pub status: u8,
    pub partition_type: u8,
    pub start_lba: u32,
    pub size_sectors: u32,
}

impl MbrPartitionEntry {
    fn to_bytes(&self) -> [u8; ENTRY_SIZE] {
        let mut buf = [0u8; ENTRY_SIZE];
        buf[0] = self.status;
        // CHS start — use overflow values for any LBA (modern disks ignore CHS)
        buf[1] = 0xFE;
        buf[2] = 0xFF;
        buf[3] = 0xFF;
        buf[4] = self.partition_type;
        // CHS end — same overflow
        buf[5] = 0xFE;
        buf[6] = 0xFF;
        buf[7] = 0xFF;
        buf[8..12].copy_from_slice(&self.start_lba.to_le_bytes());
        buf[12..16].copy_from_slice(&self.size_sectors.to_le_bytes());
        buf
    }

    fn from_bytes(data: &[u8; ENTRY_SIZE]) -> Self {
        Self {
            status: data[0],
            partition_type: data[4],
            start_lba: u32::from_le_bytes(data[8..12].try_into().unwrap()),
            size_sectors: u32::from_le_bytes(data[12..16].try_into().unwrap()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MbrTable {
    pub disk_signature: u32,
    pub partitions: Vec<MbrPartitionEntry>,
}

impl MbrTable {
    pub fn to_bytes(&self) -> [u8; MBR_SIZE] {
        let mut buf = [0u8; MBR_SIZE];

        buf[440..444].copy_from_slice(&self.disk_signature.to_le_bytes());
        // bytes 444-445: reserved (zero)

        for (i, entry) in self.partitions.iter().take(4).enumerate() {
            let offset = PARTITION_TABLE_OFFSET + i * ENTRY_SIZE;
            buf[offset..offset + ENTRY_SIZE].copy_from_slice(&entry.to_bytes());
        }

        buf[510] = MBR_BOOT_SIG[0];
        buf[511] = MBR_BOOT_SIG[1];
        buf
    }

    pub fn from_bytes(data: &[u8; MBR_SIZE]) -> Self {
        let disk_signature = u32::from_le_bytes(data[440..444].try_into().unwrap());
        let mut partitions = Vec::new();
        for i in 0..4 {
            let offset = PARTITION_TABLE_OFFSET + i * ENTRY_SIZE;
            let entry_data: &[u8; ENTRY_SIZE] = data[offset..offset + ENTRY_SIZE]
                .try_into()
                .unwrap();
            let entry = MbrPartitionEntry::from_bytes(entry_data);
            if entry.partition_type != PT_EMPTY {
                partitions.push(entry);
            }
        }
        Self {
            disk_signature,
            partitions,
        }
    }
}

pub fn write_mbr(writer: &mut (impl Write + Seek), table: &MbrTable) -> io::Result<()> {
    writer.seek(SeekFrom::Start(0))?;
    writer.write_all(&table.to_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn empty_mbr_has_boot_signature() {
        let table = MbrTable {
            disk_signature: 0,
            partitions: vec![],
        };
        let bytes = table.to_bytes();
        assert_eq!(bytes[510], 0x55);
        assert_eq!(bytes[511], 0xAA);
    }

    #[test]
    fn single_fat32_partition_roundtrips() {
        let table = MbrTable {
            disk_signature: 0xDEADBEEF,
            partitions: vec![MbrPartitionEntry {
                status: 0x80,
                partition_type: PT_FAT32_LBA,
                start_lba: 2048,
                size_sectors: 1_000_000,
            }],
        };
        let bytes = table.to_bytes();
        let parsed = MbrTable::from_bytes(&bytes);
        assert_eq!(parsed.disk_signature, 0xDEADBEEF);
        assert_eq!(parsed.partitions.len(), 1);
        assert_eq!(parsed.partitions[0].status, 0x80);
        assert_eq!(parsed.partitions[0].partition_type, PT_FAT32_LBA);
        assert_eq!(parsed.partitions[0].start_lba, 2048);
        assert_eq!(parsed.partitions[0].size_sectors, 1_000_000);
    }

    #[test]
    fn two_partitions_main_plus_esp() {
        let table = MbrTable {
            disk_signature: 0x12345678,
            partitions: vec![
                MbrPartitionEntry {
                    status: 0x80,
                    partition_type: PT_NTFS,
                    start_lba: 2048,
                    size_sectors: 30_000_000,
                },
                MbrPartitionEntry {
                    status: 0x00,
                    partition_type: PT_ESP,
                    start_lba: 30_002_048,
                    size_sectors: 2048,
                },
            ],
        };
        let bytes = table.to_bytes();
        let parsed = MbrTable::from_bytes(&bytes);
        assert_eq!(parsed.partitions.len(), 2);
        assert_eq!(parsed.partitions[0].partition_type, PT_NTFS);
        assert_eq!(parsed.partitions[0].start_lba, 2048);
        assert_eq!(parsed.partitions[1].partition_type, PT_ESP);
        assert_eq!(parsed.partitions[1].start_lba, 30_002_048);
    }

    #[test]
    fn write_mbr_to_cursor() {
        let table = MbrTable {
            disk_signature: 0xCAFEBABE,
            partitions: vec![MbrPartitionEntry {
                status: 0x80,
                partition_type: PT_FAT32_LBA,
                start_lba: 2048,
                size_sectors: 500_000,
            }],
        };
        let mut buf = Cursor::new(vec![0u8; MBR_SIZE]);
        write_mbr(&mut buf, &table).unwrap();
        let data = buf.into_inner();
        assert_eq!(data[510], 0x55);
        assert_eq!(data[511], 0xAA);
        let sig = u32::from_le_bytes(data[440..444].try_into().unwrap());
        assert_eq!(sig, 0xCAFEBABE);
    }

    #[test]
    fn disk_signature_at_correct_offset() {
        let table = MbrTable {
            disk_signature: 0xAABBCCDD,
            partitions: vec![],
        };
        let bytes = table.to_bytes();
        assert_eq!(bytes[440], 0xDD);
        assert_eq!(bytes[441], 0xCC);
        assert_eq!(bytes[442], 0xBB);
        assert_eq!(bytes[443], 0xAA);
        assert_eq!(bytes[444], 0x00);
        assert_eq!(bytes[445], 0x00);
    }

    #[test]
    fn chs_overflow_values() {
        let table = MbrTable {
            disk_signature: 0,
            partitions: vec![MbrPartitionEntry {
                status: 0x80,
                partition_type: PT_FAT32_LBA,
                start_lba: 2048,
                size_sectors: 100,
            }],
        };
        let bytes = table.to_bytes();
        // CHS start at offset 447-449
        assert_eq!(bytes[447], 0xFE);
        assert_eq!(bytes[448], 0xFF);
        assert_eq!(bytes[449], 0xFF);
        // CHS end at offset 451-453
        assert_eq!(bytes[451], 0xFE);
        assert_eq!(bytes[452], 0xFF);
        assert_eq!(bytes[453], 0xFF);
    }

    // ── New comprehensive tests ──────────────────────────────────────

    #[test]
    fn from_bytes_empty_partitions_skipped() {
        // All-zero partition table → no partitions parsed
        let table = MbrTable {
            disk_signature: 0x11223344,
            partitions: vec![],
        };
        let bytes = table.to_bytes();
        let parsed = MbrTable::from_bytes(&bytes);
        assert_eq!(parsed.disk_signature, 0x11223344);
        assert_eq!(parsed.partitions.len(), 0);
    }

    #[test]
    fn four_partitions_maximum() {
        let table = MbrTable {
            disk_signature: 0x44332211,
            partitions: vec![
                MbrPartitionEntry { status: 0x80, partition_type: PT_FAT32_LBA, start_lba: 2048, size_sectors: 100_000 },
                MbrPartitionEntry { status: 0x00, partition_type: PT_NTFS, start_lba: 102_048, size_sectors: 200_000 },
                MbrPartitionEntry { status: 0x00, partition_type: PT_LINUX, start_lba: 302_048, size_sectors: 300_000 },
                MbrPartitionEntry { status: 0x00, partition_type: PT_ESP, start_lba: 602_048, size_sectors: 4096 },
            ],
        };
        let bytes = table.to_bytes();
        let parsed = MbrTable::from_bytes(&bytes);
        assert_eq!(parsed.partitions.len(), 4);
        assert_eq!(parsed.partitions[0].partition_type, PT_FAT32_LBA);
        assert_eq!(parsed.partitions[1].partition_type, PT_NTFS);
        assert_eq!(parsed.partitions[2].partition_type, PT_LINUX);
        assert_eq!(parsed.partitions[3].partition_type, PT_ESP);
    }

    #[test]
    fn max_lba_values() {
        let table = MbrTable {
            disk_signature: 0,
            partitions: vec![MbrPartitionEntry {
                status: 0x00,
                partition_type: PT_FAT32_LBA,
                start_lba: u32::MAX,
                size_sectors: u32::MAX,
            }],
        };
        let bytes = table.to_bytes();
        let parsed = MbrTable::from_bytes(&bytes);
        assert_eq!(parsed.partitions[0].start_lba, u32::MAX);
        assert_eq!(parsed.partitions[0].size_sectors, u32::MAX);
    }

    #[test]
    fn partition_type_roundtrip_all() {
        for &pt in &[PT_EMPTY, PT_FAT32_LBA, PT_FAT16_LBA, PT_NTFS, PT_LINUX, PT_ESP, PT_GPT_PROTECTIVE] {
            if pt == PT_EMPTY {
                continue; // empty entries are skipped by from_bytes
            }
            let table = MbrTable {
                disk_signature: 0,
                partitions: vec![MbrPartitionEntry {
                    status: 0x00,
                    partition_type: pt,
                    start_lba: 2048,
                    size_sectors: 1000,
                }],
            };
            let bytes = table.to_bytes();
            let parsed = MbrTable::from_bytes(&bytes);
            assert_eq!(parsed.partitions[0].partition_type, pt, "roundtrip failed for type 0x{pt:02X}");
        }
    }

    #[test]
    fn fifth_partition_ignored() {
        // MBR can only hold 4 entries; a 5th is silently dropped by to_bytes
        let table = MbrTable {
            disk_signature: 0,
            partitions: vec![
                MbrPartitionEntry { status: 0x80, partition_type: PT_FAT32_LBA, start_lba: 2048, size_sectors: 1000 },
                MbrPartitionEntry { status: 0x00, partition_type: PT_NTFS, start_lba: 3048, size_sectors: 1000 },
                MbrPartitionEntry { status: 0x00, partition_type: PT_LINUX, start_lba: 4048, size_sectors: 1000 },
                MbrPartitionEntry { status: 0x00, partition_type: PT_ESP, start_lba: 5048, size_sectors: 1000 },
                MbrPartitionEntry { status: 0x00, partition_type: PT_FAT16_LBA, start_lba: 6048, size_sectors: 1000 },
            ],
        };
        let bytes = table.to_bytes();
        let parsed = MbrTable::from_bytes(&bytes);
        // Only 4 should survive
        assert_eq!(parsed.partitions.len(), 4);
    }

    #[test]
    fn status_byte_preserved() {
        let table = MbrTable {
            disk_signature: 0,
            partitions: vec![
                MbrPartitionEntry { status: 0x80, partition_type: PT_FAT32_LBA, start_lba: 2048, size_sectors: 1000 },
                MbrPartitionEntry { status: 0x00, partition_type: PT_NTFS, start_lba: 3048, size_sectors: 1000 },
            ],
        };
        let bytes = table.to_bytes();
        let parsed = MbrTable::from_bytes(&bytes);
        assert_eq!(parsed.partitions[0].status, 0x80);
        assert_eq!(parsed.partitions[1].status, 0x00);
    }

    #[test]
    fn gpt_protective_mbr() {
        let table = MbrTable {
            disk_signature: 0,
            partitions: vec![MbrPartitionEntry {
                status: 0x00,
                partition_type: PT_GPT_PROTECTIVE,
                start_lba: 1,
                size_sectors: u32::MAX,
            }],
        };
        let bytes = table.to_bytes();
        let parsed = MbrTable::from_bytes(&bytes);
        assert_eq!(parsed.partitions[0].partition_type, PT_GPT_PROTECTIVE);
        assert_eq!(parsed.partitions[0].start_lba, 1);
    }
}

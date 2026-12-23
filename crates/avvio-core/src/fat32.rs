use std::collections::HashSet;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

const SECTOR_SIZE: u32 = 512;
const FSINFO_SIG1: u32 = 0x41615252;
const FSINFO_SIG2: u32 = 0x61417272;
const FSINFO_SIG3: u32 = 0xAA550000;
const FAT_ENTRY_SIZE: u32 = 4;
const DATA_ALIGNMENT_BYTES: u64 = 1024 * 1024; // 1 MiB

/// Cluster size selection per MS KB 140365 (modified for >32GB).
fn cluster_size(total_bytes: u64) -> u32 {
    match total_bytes {
        0..=0x1_0000_0000 => 4096,              // ≤ 4 GiB
        0x1_0000_0001..=0x2_0000_0000 => 4096,  // ≤ 8 GiB
        0x2_0000_0001..=0x4_0000_0000 => 8192,  // ≤ 16 GiB
        0x4_0000_0001..=0x8_0000_0000 => 16384, // ≤ 32 GiB
        _ => 32768,                              // > 32 GiB
    }
}

/// Syslinux-derived FAT size formula.
fn fat_size_sectors(total_sectors: u32, reserved: u32, sectors_per_cluster: u32) -> u32 {
    let num_fats: u32 = 2;
    let entries_per_sector = SECTOR_SIZE / FAT_ENTRY_SIZE; // 128

    let data_sectors = total_sectors - reserved;
    // (data_sectors + 2*SPC) / (SPC * entries_per_sector + num_fats)
    let numerator = data_sectors as u64 + 2 * sectors_per_cluster as u64;
    let denominator = sectors_per_cluster as u64 * entries_per_sector as u64 + num_fats as u64;
    // Round up
    ((numerator + denominator - 1) / denominator) as u32
}

#[derive(Debug, Clone)]
pub struct Fat32Params {
    pub volume_label: [u8; 11],
    pub total_sectors: u32,
    pub sectors_per_cluster: u32,
    pub reserved_sectors: u32,
    pub fat_size_sectors: u32,
    pub root_cluster: u32,
}

impl Fat32Params {
    /// Calculate formatting parameters for a partition of `size_bytes`.
    ///
    /// Panics if `size_bytes` exceeds the FAT32 maximum of ~2 TiB (u32 sector count).
    pub fn for_size(size_bytes: u64, label: &str) -> Self {
        let raw_sectors = size_bytes / SECTOR_SIZE as u64;
        assert!(
            raw_sectors <= u32::MAX as u64,
            "FAT32 partition too large: {size_bytes} bytes exceeds u32 sector limit"
        );
        let total_sectors = raw_sectors as u32;
        let cluster_bytes = cluster_size(size_bytes);
        let sectors_per_cluster = cluster_bytes / SECTOR_SIZE;

        // Align data start to 1 MiB boundary
        let alignment_sectors = (DATA_ALIGNMENT_BYTES / SECTOR_SIZE as u64) as u32;
        let min_reserved = 32u32; // BPB + FSInfo + backup + padding
        let reserved = if min_reserved < alignment_sectors {
            alignment_sectors
        } else {
            min_reserved
        };

        let fat_size = fat_size_sectors(total_sectors, reserved, sectors_per_cluster);

        let mut vol_label = [0x20u8; 11];
        let label_bytes = label.as_bytes();
        let copy_len = label_bytes.len().min(11);
        vol_label[..copy_len].copy_from_slice(&label_bytes[..copy_len]);

        Self {
            volume_label: vol_label,
            total_sectors,
            sectors_per_cluster,
            reserved_sectors: reserved,
            fat_size_sectors: fat_size,
            root_cluster: 2,
        }
    }

    fn data_start_sector(&self) -> u32 {
        self.reserved_sectors + 2 * self.fat_size_sectors
    }

    pub fn total_clusters(&self) -> u32 {
        (self.total_sectors - self.data_start_sector()) / self.sectors_per_cluster
    }

    fn build_bpb(&self) -> [u8; 512] {
        let mut bpb = [0u8; 512];
        // Jump boot code
        bpb[0] = 0xEB;
        bpb[1] = 0x58;
        bpb[2] = 0x90;
        // OEM name
        bpb[3..11].copy_from_slice(b"AVVIO   ");
        // Bytes per sector
        bpb[11..13].copy_from_slice(&(SECTOR_SIZE as u16).to_le_bytes());
        // Sectors per cluster
        bpb[13] = self.sectors_per_cluster as u8;
        // Reserved sectors
        bpb[14..16].copy_from_slice(&self.reserved_sectors.to_le_bytes()[..2]);
        // Number of FATs
        bpb[16] = 2;
        // Root entry count (0 for FAT32)
        bpb[17..19].copy_from_slice(&0u16.to_le_bytes());
        // Total sectors 16 (0 for FAT32)
        bpb[19..21].copy_from_slice(&0u16.to_le_bytes());
        // Media type (fixed disk)
        bpb[21] = 0xF8;
        // FAT size 16 (0 for FAT32)
        bpb[22..24].copy_from_slice(&0u16.to_le_bytes());
        // Sectors per track (dummy)
        bpb[24..26].copy_from_slice(&63u16.to_le_bytes());
        // Number of heads (dummy)
        bpb[26..28].copy_from_slice(&255u16.to_le_bytes());
        // Hidden sectors
        bpb[28..32].copy_from_slice(&0u32.to_le_bytes());
        // Total sectors 32
        bpb[32..36].copy_from_slice(&self.total_sectors.to_le_bytes());
        // FAT32-specific fields (offset 36+)
        // FAT size 32
        bpb[36..40].copy_from_slice(&self.fat_size_sectors.to_le_bytes());
        // Extended flags (mirror both FATs)
        bpb[40..42].copy_from_slice(&0u16.to_le_bytes());
        // FS version (0.0)
        bpb[42..44].copy_from_slice(&0u16.to_le_bytes());
        // Root cluster
        bpb[44..48].copy_from_slice(&self.root_cluster.to_le_bytes());
        // FSInfo sector
        bpb[48..50].copy_from_slice(&1u16.to_le_bytes());
        // Backup boot sector
        bpb[50..52].copy_from_slice(&6u16.to_le_bytes());
        // Reserved (12 bytes, zeroed)
        // Drive number
        bpb[64] = 0x80;
        // Reserved1
        bpb[65] = 0;
        // Boot signature
        bpb[66] = 0x29;
        let mut serial = [0u8; 4];
        getrandom::fill(&mut serial).expect("getrandom failed");
        bpb[67..71].copy_from_slice(&serial);
        // Volume label
        bpb[71..82].copy_from_slice(&self.volume_label);
        // FS type string
        bpb[82..90].copy_from_slice(b"FAT32   ");
        // Boot sector signature
        bpb[510] = 0x55;
        bpb[511] = 0xAA;
        bpb
    }

    fn build_fsinfo(&self) -> [u8; 512] {
        let mut fs = [0u8; 512];
        fs[0..4].copy_from_slice(&FSINFO_SIG1.to_le_bytes());
        // 480 bytes reserved (zeroed)
        fs[484..488].copy_from_slice(&FSINFO_SIG2.to_le_bytes());
        // Free cluster count (total minus root dir cluster)
        let free = self.total_clusters() - 1;
        fs[488..492].copy_from_slice(&free.to_le_bytes());
        // Next free cluster hint (after root dir)
        fs[492..496].copy_from_slice(&3u32.to_le_bytes());
        // Reserved (12 bytes)
        fs[508..512].copy_from_slice(&FSINFO_SIG3.to_le_bytes());
        fs
    }

    fn build_fat(&self) -> Vec<u8> {
        let fat_bytes = self.fat_size_sectors as usize * SECTOR_SIZE as usize;
        let mut fat = vec![0u8; fat_bytes];
        // Entry 0: media type marker
        fat[0..4].copy_from_slice(&0x0FFFFFF8u32.to_le_bytes());
        // Entry 1: end-of-chain marker / clean shutdown flags
        fat[4..8].copy_from_slice(&0x0FFFFFFFu32.to_le_bytes());
        // Entry 2: root directory cluster → end-of-chain
        fat[8..12].copy_from_slice(&0x0FFFFFFFu32.to_le_bytes());
        fat
    }

    /// Format a partition. Writes BPB, FSInfo, backup copies, and two FATs.
    /// `writer` should be seeked to the start of the partition.
    pub fn format(&self, writer: &mut (impl Write + Seek)) -> io::Result<()> {
        // Sector 0: BPB
        writer.seek(SeekFrom::Start(0))?;
        writer.write_all(&self.build_bpb())?;

        // Sector 1: FSInfo
        writer.write_all(&self.build_fsinfo())?;

        // Sectors 2-5: zeroed
        let zeros = [0u8; 512];
        for _ in 2..6 {
            writer.write_all(&zeros)?;
        }

        // Sector 6: backup BPB
        writer.write_all(&self.build_bpb())?;
        // Sector 7: backup FSInfo
        writer.write_all(&self.build_fsinfo())?;

        // Sectors 8 to reserved-1: zeroed (pad to data alignment)
        for _ in 8..self.reserved_sectors {
            writer.write_all(&zeros)?;
        }

        // FAT 1
        let fat = self.build_fat();
        writer.write_all(&fat)?;
        // FAT 2
        writer.write_all(&fat)?;

        // First cluster (root directory): one cluster of zeros
        let cluster_bytes = self.sectors_per_cluster as usize * SECTOR_SIZE as usize;
        let root_zeros = vec![0u8; cluster_bytes];
        writer.write_all(&root_zeros)?;

        Ok(())
    }
}

// ── FAT32 file population ──────────────────────────────────────

const DIR_ENTRY_SIZE: usize = 32;
const ATTR_DIRECTORY: u8 = 0x10;
const ATTR_ARCHIVE: u8 = 0x20;
const ATTR_LONG_NAME: u8 = 0x0F;
const FAT_EOC: u32 = 0x0FFF_FFFF;
// Fixed timestamp for reproducibility: 2026-12-22 12:00:00
const FAT_DATE: u16 = ((2026 - 1980) << 9) | (12 << 5) | 22;
const FAT_TIME: u16 = 12 << 11;

/// A wrapper around a `Read + Write + Seek` handle that offsets all
/// `SeekFrom::Start` operations by a fixed base.  Presents a partition
/// slice as if it starts at offset 0.
pub struct OffsetWriter<'a, D> {
    pub inner: &'a mut D,
    pub base: u64,
}

impl<D: Read> Read for OffsetWriter<'_, D> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl<D: Write> Write for OffsetWriter<'_, D> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl<D: Seek> Seek for OffsetWriter<'_, D> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match pos {
            SeekFrom::Start(offset) => self
                .inner
                .seek(SeekFrom::Start(self.base + offset))
                .map(|abs| abs.saturating_sub(self.base)),
            other => self
                .inner
                .seek(other)
                .map(|abs| abs.saturating_sub(self.base)),
        }
    }
}

// ── Short-name / LFN helpers ────────────────────────────────────

fn is_valid_83_char(c: char) -> bool {
    c.is_ascii_uppercase()
        || c.is_ascii_digit()
        || "!#$%&'()-@^_`{}~".contains(c)
}

/// Returns `true` when `name` already fits strict 8.3 uppercase format.
fn is_valid_83(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    let dot_count = name.chars().filter(|&c| c == '.').count();
    if dot_count > 1 {
        return false;
    }
    let (base, ext) = match name.find('.') {
        Some(pos) => (&name[..pos], &name[pos + 1..]),
        None => (name, ""),
    };
    if base.is_empty() || base.len() > 8 || ext.len() > 3 {
        return false;
    }
    base.chars().all(is_valid_83_char) && ext.chars().all(is_valid_83_char)
}

/// Build an 8.3 short name.  Returns `(short_name_11, needs_lfn)`.
fn make_short_name(name: &str, used: &mut HashSet<[u8; 11]>) -> ([u8; 11], bool) {
    // If the name is already valid strict 8.3 uppercase, use it directly.
    if is_valid_83(name) {
        let (base, ext) = match name.find('.') {
            Some(pos) => (&name[..pos], &name[pos + 1..]),
            None => (name, ""),
        };
        let mut sn = [0x20u8; 11];
        for (i, b) in base.bytes().enumerate() {
            sn[i] = b;
        }
        for (i, b) in ext.bytes().enumerate() {
            sn[8 + i] = b;
        }
        used.insert(sn);
        return (sn, false);
    }

    // LFN required — generate a sanitised uppercase short name.
    let upper = name.to_ascii_uppercase();
    let (base_src, ext_src) = match upper.rfind('.') {
        Some(pos) => (&upper[..pos], &upper[pos + 1..]),
        None => (upper.as_str(), ""),
    };
    let clean_base: String = base_src.chars().filter(|&c| is_valid_83_char(c)).collect();
    let clean_ext: String = ext_src
        .chars()
        .filter(|&c| is_valid_83_char(c))
        .take(3)
        .collect();

    // Try the cleaned name without ~N first (avoids ugly short names for
    // files that differ only in case, e.g. "setup.exe" → "SETUP   EXE").
    if clean_base.len() <= 8 {
        let mut sn = [0x20u8; 11];
        for (i, b) in clean_base.bytes().enumerate().take(8) {
            sn[i] = b;
        }
        for (i, b) in clean_ext.bytes().enumerate() {
            sn[8 + i] = b;
        }
        if !used.contains(&sn) {
            used.insert(sn);
            return (sn, true);
        }
    }

    // Fall back to ~N to guarantee uniqueness.
    for n in 1u32.. {
        let suffix = format!("~{n}");
        let max_base = 8 - suffix.len();
        let trunc: String = clean_base.chars().take(max_base).collect();
        let basis = format!("{trunc}{suffix}");
        let mut sn = [0x20u8; 11];
        for (i, b) in basis.bytes().enumerate().take(8) {
            sn[i] = b;
        }
        for (i, b) in clean_ext.bytes().enumerate() {
            sn[8 + i] = b;
        }
        if !used.contains(&sn) {
            used.insert(sn);
            return (sn, true);
        }
    }
    unreachable!()
}

fn lfn_checksum(short_name: &[u8; 11]) -> u8 {
    short_name
        .iter()
        .fold(0u8, |acc, &b| acc.rotate_right(1).wrapping_add(b))
}

/// Build LFN directory entries for `long_name`.
/// Returned in on-disk order (last fragment first, then earlier fragments).
fn build_lfn_entries(long_name: &str, checksum: u8) -> Vec<[u8; DIR_ENTRY_SIZE]> {
    let chars: Vec<u16> = long_name.encode_utf16().collect();
    let num_entries = (chars.len() + 12) / 13; // ceil(len / 13)

    let mut entries = Vec::with_capacity(num_entries);
    for i in 0..num_entries {
        let seq = (i + 1) as u8;
        let is_last = i == num_entries - 1;

        let mut ent = [0u8; DIR_ENTRY_SIZE];
        ent[0] = if is_last { 0x40 | seq } else { seq };
        ent[11] = ATTR_LONG_NAME;
        ent[13] = checksum;
        // ent[12] (type), ent[26..28] (first cluster) stay 0.

        let start = i * 13;
        // Char slots within an LFN entry: (byte_offset, char_count)
        let slots: [(usize, usize); 3] = [(1, 5), (14, 6), (28, 2)];
        let mut ci = start;
        for &(byte_off, count) in &slots {
            for j in 0..count {
                let ch = if ci < chars.len() {
                    chars[ci]
                } else if ci == chars.len() {
                    0x0000 // null terminator
                } else {
                    0xFFFF // padding
                };
                let off = byte_off + j * 2;
                ent[off..off + 2].copy_from_slice(&ch.to_le_bytes());
                ci += 1;
            }
        }
        entries.push(ent);
    }
    entries.reverse(); // last fragment stored first on disk
    entries
}

fn build_short_entry(
    short_name: &[u8; 11],
    attr: u8,
    first_cluster: u32,
    file_size: u32,
) -> [u8; DIR_ENTRY_SIZE] {
    let mut ent = [0u8; DIR_ENTRY_SIZE];
    ent[0..11].copy_from_slice(short_name);
    ent[11] = attr;
    ent[14..16].copy_from_slice(&FAT_TIME.to_le_bytes()); // create time
    ent[16..18].copy_from_slice(&FAT_DATE.to_le_bytes()); // create date
    ent[18..20].copy_from_slice(&FAT_DATE.to_le_bytes()); // last access date
    ent[20..22].copy_from_slice(&((first_cluster >> 16) as u16).to_le_bytes());
    ent[22..24].copy_from_slice(&FAT_TIME.to_le_bytes()); // write time
    ent[24..26].copy_from_slice(&FAT_DATE.to_le_bytes()); // write date
    ent[26..28].copy_from_slice(&(first_cluster as u16).to_le_bytes());
    ent[28..32].copy_from_slice(&file_size.to_le_bytes());
    ent
}

// ── Core populator ──────────────────────────────────────────────

struct Fat32Populator<'a, D> {
    dev: &'a mut D,
    spc: u32,            // sectors per cluster
    reserved: u32,       // reserved sectors
    fat_size: u32,       // sectors per FAT
    num_fats: u8,
    next_free: u32,
    total_clusters: u32, // usable data clusters (numbered 2 .. total_clusters+1)
    bytes_written: u64,
    allocated: u32,      // clusters allocated during this populate run
}

impl<'a, D: Read + Write + Seek> Fat32Populator<'a, D> {
    fn new(dev: &'a mut D) -> io::Result<Self> {
        dev.seek(SeekFrom::Start(0))?;
        let mut bpb = [0u8; 512];
        dev.read_exact(&mut bpb)?;

        let spc = bpb[13] as u32;
        let reserved = u16::from_le_bytes(bpb[14..16].try_into().unwrap()) as u32;
        let num_fats = bpb[16];
        let total_sectors = u32::from_le_bytes(bpb[32..36].try_into().unwrap());
        let fat_size = u32::from_le_bytes(bpb[36..40].try_into().unwrap());

        let data_start = reserved + num_fats as u32 * fat_size;
        let total_clusters = (total_sectors - data_start) / spc;

        // FSInfo next-free hint (sector 1, offset 492).
        dev.seek(SeekFrom::Start(512))?;
        let mut fsi = [0u8; 512];
        dev.read_exact(&mut fsi)?;
        let hint = u32::from_le_bytes(fsi[492..496].try_into().unwrap());

        Ok(Self {
            dev,
            spc,
            reserved,
            fat_size,
            num_fats,
            next_free: hint.max(3),
            total_clusters,
            bytes_written: 0,
            allocated: 0,
        })
    }

    #[inline]
    fn cluster_bytes(&self) -> u32 {
        self.spc * SECTOR_SIZE
    }

    fn cluster_offset(&self, cluster: u32) -> u64 {
        let data_start =
            (self.reserved + self.num_fats as u32 * self.fat_size) as u64 * SECTOR_SIZE as u64;
        data_start + (cluster as u64 - 2) * self.spc as u64 * SECTOR_SIZE as u64
    }

    fn fat_byte_offset(&self, cluster: u32, fat_idx: u8) -> u64 {
        (self.reserved as u64 + fat_idx as u64 * self.fat_size as u64) * SECTOR_SIZE as u64
            + cluster as u64 * 4
    }

    fn read_fat(&mut self, cluster: u32) -> io::Result<u32> {
        let off = self.fat_byte_offset(cluster, 0);
        self.dev.seek(SeekFrom::Start(off))?;
        let mut buf = [0u8; 4];
        self.dev.read_exact(&mut buf)?;
        Ok(u32::from_le_bytes(buf) & 0x0FFF_FFFF)
    }

    fn write_fat(&mut self, cluster: u32, value: u32) -> io::Result<()> {
        let val = value.to_le_bytes();
        for fi in 0..self.num_fats {
            let off = self.fat_byte_offset(cluster, fi);
            self.dev.seek(SeekFrom::Start(off))?;
            self.dev.write_all(&val)?;
        }
        Ok(())
    }

    fn alloc_cluster(&mut self) -> io::Result<u32> {
        let max = self.total_clusters + 2;
        for i in 0..self.total_clusters {
            let c = ((self.next_free - 2 + i) % self.total_clusters) + 2;
            if c >= max {
                continue;
            }
            if self.read_fat(c)? == 0 {
                self.write_fat(c, FAT_EOC)?;
                self.next_free = c + 1;
                self.allocated += 1;
                return Ok(c);
            }
        }
        Err(io::Error::new(
            io::ErrorKind::Other,
            "FAT32: filesystem full",
        ))
    }

    fn alloc_chain(&mut self, count: u32) -> io::Result<u32> {
        if count == 0 {
            return Ok(0);
        }
        let first = self.alloc_cluster()?;
        let mut prev = first;
        for _ in 1..count {
            let next = self.alloc_cluster()?;
            self.write_fat(prev, next)?;
            prev = next;
        }
        Ok(first)
    }

    fn write_cluster(&mut self, cluster: u32, data: &[u8]) -> io::Result<()> {
        let off = self.cluster_offset(cluster);
        self.dev.seek(SeekFrom::Start(off))?;
        self.dev.write_all(data)?;
        Ok(())
    }

    /// Write `data` into the directory cluster chain starting at
    /// `dir_cluster`, beginning at `byte_offset` bytes from the start of
    /// the chain.  Allocates additional clusters when needed.
    fn write_dir_data(
        &mut self,
        dir_cluster: u32,
        data: &[u8],
        byte_offset: usize,
    ) -> io::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let cb = self.cluster_bytes() as usize;
        let mut cluster = dir_cluster;
        let mut skip = byte_offset;

        // Advance to the cluster that contains byte_offset.
        while skip >= cb {
            let next = self.read_fat(cluster)?;
            if next >= 0x0FFF_FFF8 {
                let nc = self.alloc_cluster()?;
                self.write_fat(cluster, nc)?;
                let z = vec![0u8; cb];
                self.write_cluster(nc, &z)?;
                cluster = nc;
            } else {
                cluster = next;
            }
            skip -= cb;
        }

        let mut written = 0usize;
        while written < data.len() {
            // Read-modify-write the current cluster.
            let off = self.cluster_offset(cluster);
            self.dev.seek(SeekFrom::Start(off))?;
            let mut buf = vec![0u8; cb];
            self.dev.read_exact(&mut buf)?;

            let space = cb - skip;
            let n = space.min(data.len() - written);
            buf[skip..skip + n].copy_from_slice(&data[written..written + n]);
            self.write_cluster(cluster, &buf)?;

            written += n;
            skip = 0;

            if written < data.len() {
                let next = self.read_fat(cluster)?;
                if next >= 0x0FFF_FFF8 {
                    let nc = self.alloc_cluster()?;
                    self.write_fat(cluster, nc)?;
                    let z = vec![0u8; cb];
                    self.write_cluster(nc, &z)?;
                    cluster = nc;
                } else {
                    cluster = next;
                }
            }
        }
        Ok(())
    }

    /// Copy a host file into freshly-allocated clusters.
    /// Returns `(first_cluster, file_size)`.  Empty files return `(0, 0)`.
    fn write_file(&mut self, path: &Path) -> io::Result<(u32, u32)> {
        let meta = std::fs::metadata(path)?;
        let size = meta.len();
        if size == 0 {
            return Ok((0, 0));
        }
        if size > u32::MAX as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{}: too large for FAT32 ({size} bytes)", path.display()),
            ));
        }
        let cb = self.cluster_bytes() as u64;
        let n_clusters = ((size + cb - 1) / cb) as u32;
        let first = self.alloc_chain(n_clusters)?;

        let mut f = std::fs::File::open(path)?;
        let mut cluster = first;
        let mut remaining = size;
        let mut buf = vec![0u8; cb as usize];

        while remaining > 0 {
            buf.iter_mut().for_each(|b| *b = 0);
            let want = remaining.min(cb) as usize;
            let mut got = 0;
            while got < want {
                match f.read(&mut buf[got..want])? {
                    0 => break,
                    n => got += n,
                }
            }
            self.write_cluster(cluster, &buf)?;
            self.bytes_written += want as u64;
            remaining -= want as u64;
            if remaining > 0 {
                cluster = self.read_fat(cluster)?;
            }
        }
        Ok((first, size as u32))
    }

    /// Populate a directory cluster from a host directory.
    fn populate_dir(
        &mut self,
        host_dir: &Path,
        dir_cluster: u32,
        _parent_cluster: u32,
        is_root: bool,
    ) -> io::Result<()> {
        // Collect and sort directory contents.
        let mut items: Vec<std::fs::DirEntry> = std::fs::read_dir(host_dir)?
            .filter_map(|e| e.ok())
            .collect();
        items.sort_by_key(|e| e.file_name());

        // ── Phase 1: process every child item ──
        struct Rec {
            name: String,
            is_dir: bool,
            first_cluster: u32,
            size: u32,
            host_path: std::path::PathBuf,
        }
        let mut recs: Vec<Rec> = Vec::with_capacity(items.len());
        for item in &items {
            let name = item.file_name().to_string_lossy().into_owned();
            let meta = item.metadata()?;
            if meta.is_dir() {
                let c = self.alloc_cluster()?;
                let z = vec![0u8; self.cluster_bytes() as usize];
                self.write_cluster(c, &z)?;
                recs.push(Rec {
                    name,
                    is_dir: true,
                    first_cluster: c,
                    size: 0,
                    host_path: item.path(),
                });
            } else if meta.is_file() {
                let (fc, sz) = self.write_file(&item.path())?;
                recs.push(Rec {
                    name,
                    is_dir: false,
                    first_cluster: fc,
                    size: sz,
                    host_path: item.path(),
                });
            }
            // Symlinks / special files are silently skipped.
        }

        // ── Phase 2: build directory-entry bytes ──
        let mut used_names = HashSet::new();
        let mut entry_bytes: Vec<u8> = Vec::new();
        for rec in &recs {
            let (sn, needs_lfn) = make_short_name(&rec.name, &mut used_names);
            if needs_lfn {
                let cksum = lfn_checksum(&sn);
                for lfn in build_lfn_entries(&rec.name, cksum) {
                    entry_bytes.extend_from_slice(&lfn);
                }
            }
            let attr = if rec.is_dir {
                ATTR_DIRECTORY
            } else {
                ATTR_ARCHIVE
            };
            entry_bytes.extend_from_slice(&build_short_entry(
                &sn,
                attr,
                rec.first_cluster,
                rec.size,
            ));
        }

        // ── Phase 3: write entries into the directory cluster chain ──
        let start = if is_root { 0 } else { 64 }; // 64 = size of . and .. entries
        self.write_dir_data(dir_cluster, &entry_bytes, start)?;

        // ── Phase 4: recurse into subdirectories ──
        for rec in &recs {
            if !rec.is_dir {
                continue;
            }
            // Write . and .. at the start of the sub-directory cluster.
            let dot: [u8; 11] = *b".          ";
            let dotdot: [u8; 11] = *b"..         ";
            let dot_ent = build_short_entry(&dot, ATTR_DIRECTORY, rec.first_cluster, 0);
            // FAT spec: .. in a child of root uses cluster 0.
            let dd_cluster = if dir_cluster == 2 { 0 } else { dir_cluster };
            let dd_ent = build_short_entry(&dotdot, ATTR_DIRECTORY, dd_cluster, 0);
            let mut header = [0u8; 64];
            header[..32].copy_from_slice(&dot_ent);
            header[32..64].copy_from_slice(&dd_ent);
            self.write_dir_data(rec.first_cluster, &header, 0)?;

            self.populate_dir(&rec.host_path, rec.first_cluster, dir_cluster, false)?;
        }

        Ok(())
    }

    /// Rewrite FSInfo (primary sector 1 and backup sector 7) with
    /// updated free-cluster count and next-free hint.
    fn update_fsinfo(&mut self) -> io::Result<()> {
        let free = self.total_clusters.saturating_sub(1 + self.allocated);
        let nf = self.next_free;
        for sector in [1u64, 7] {
            let off = sector * SECTOR_SIZE as u64 + 488;
            self.dev.seek(SeekFrom::Start(off))?;
            self.dev.write_all(&free.to_le_bytes())?;
            self.dev.write_all(&nf.to_le_bytes())?;
        }
        Ok(())
    }
}

/// Populate a formatted FAT32 partition with the contents of `staging_dir`.
///
/// `device` must be seekable with `SeekFrom::Start(0)` pointing to the BPB
/// (the first byte of the partition).  Use [`OffsetWriter`] when the partition
/// does not start at byte 0 of the underlying handle.
///
/// Returns the number of file-data bytes written.
pub fn populate_fat32(
    device: &mut (impl Read + Write + Seek),
    staging_dir: &Path,
) -> io::Result<u64> {
    let mut pop = Fat32Populator::new(device)?;
    pop.populate_dir(staging_dir, 2, 0, true)?;
    pop.update_fsinfo()?;
    Ok(pop.bytes_written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn cluster_size_4gb() {
        assert_eq!(cluster_size(4 * 1024 * 1024 * 1024), 4096);
    }

    #[test]
    fn cluster_size_16gb() {
        assert_eq!(cluster_size(16 * 1024 * 1024 * 1024), 8192);
    }

    #[test]
    fn cluster_size_64gb() {
        assert_eq!(cluster_size(64 * 1024 * 1024 * 1024), 32768);
    }

    #[test]
    fn params_1gb() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "TEST");
        assert_eq!(params.sectors_per_cluster, 8); // 4096 bytes/cluster
        assert!(params.reserved_sectors >= 32);
        assert!(params.fat_size_sectors > 0);
        assert!(params.total_clusters() > 0);
    }

    #[test]
    fn params_volume_label() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "AVVIO USB");
        assert_eq!(&params.volume_label, b"AVVIO USB  ");
    }

    #[test]
    fn params_volume_label_padded() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "AB");
        assert_eq!(&params.volume_label, b"AB         ");
    }

    #[test]
    fn bpb_signature() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "TEST");
        let bpb = params.build_bpb();
        assert_eq!(bpb[510], 0x55);
        assert_eq!(bpb[511], 0xAA);
        assert_eq!(&bpb[82..90], b"FAT32   ");
        assert_eq!(&bpb[3..11], b"AVVIO   ");
    }

    #[test]
    fn bpb_fields() {
        let params = Fat32Params::for_size(2u64 * 1024 * 1024 * 1024, "DATA");
        let bpb = params.build_bpb();
        // Bytes per sector
        let bps = u16::from_le_bytes(bpb[11..13].try_into().unwrap());
        assert_eq!(bps, 512);
        // Media type
        assert_eq!(bpb[21], 0xF8);
        // Number of FATs
        assert_eq!(bpb[16], 2);
        // Root cluster
        let rc = u32::from_le_bytes(bpb[44..48].try_into().unwrap());
        assert_eq!(rc, 2);
        // FSInfo sector
        let fsi = u16::from_le_bytes(bpb[48..50].try_into().unwrap());
        assert_eq!(fsi, 1);
        // Backup boot sector
        let bk = u16::from_le_bytes(bpb[50..52].try_into().unwrap());
        assert_eq!(bk, 6);
    }

    #[test]
    fn fsinfo_signatures() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "TEST");
        let fsi = params.build_fsinfo();
        let sig1 = u32::from_le_bytes(fsi[0..4].try_into().unwrap());
        assert_eq!(sig1, 0x41615252);
        let sig2 = u32::from_le_bytes(fsi[484..488].try_into().unwrap());
        assert_eq!(sig2, 0x61417272);
        let sig3 = u32::from_le_bytes(fsi[508..512].try_into().unwrap());
        assert_eq!(sig3, 0xAA550000);
    }

    #[test]
    fn fat_initial_entries() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "TEST");
        let fat = params.build_fat();
        let e0 = u32::from_le_bytes(fat[0..4].try_into().unwrap());
        let e1 = u32::from_le_bytes(fat[4..8].try_into().unwrap());
        let e2 = u32::from_le_bytes(fat[8..12].try_into().unwrap());
        assert_eq!(e0, 0x0FFFFFF8);
        assert_eq!(e1, 0x0FFFFFFF);
        assert_eq!(e2, 0x0FFFFFFF); // root dir cluster
        // Entry 3 should be free
        let e3 = u32::from_le_bytes(fat[12..16].try_into().unwrap());
        assert_eq!(e3, 0);
    }

    #[test]
    fn format_writes_correct_structure() {
        let size = 64 * 1024 * 1024u64; // 64 MiB — small enough for in-memory test
        let params = Fat32Params::for_size(size, "SMALL");
        let total_bytes = size as usize;
        let mut buf = Cursor::new(vec![0u8; total_bytes]);
        params.format(&mut buf).unwrap();

        let data = buf.into_inner();

        // Check BPB at sector 0
        assert_eq!(data[510], 0x55);
        assert_eq!(data[511], 0xAA);
        assert_eq!(&data[82..90], b"FAT32   ");

        // Check FSInfo at sector 1
        let fsi_offset = 512;
        let sig1 = u32::from_le_bytes(data[fsi_offset..fsi_offset + 4].try_into().unwrap());
        assert_eq!(sig1, FSINFO_SIG1);

        // Check backup BPB at sector 6
        let bk_offset = 6 * 512;
        assert_eq!(data[bk_offset + 510], 0x55);
        assert_eq!(data[bk_offset + 511], 0xAA);
        assert_eq!(&data[bk_offset + 82..bk_offset + 90], b"FAT32   ");

        // Check backup FSInfo at sector 7
        let bk_fsi = 7 * 512;
        let sig1 = u32::from_le_bytes(data[bk_fsi..bk_fsi + 4].try_into().unwrap());
        assert_eq!(sig1, FSINFO_SIG1);

        // Check FAT1 starts at reserved_sectors
        let fat1_offset = params.reserved_sectors as usize * 512;
        let e0 = u32::from_le_bytes(data[fat1_offset..fat1_offset + 4].try_into().unwrap());
        assert_eq!(e0, 0x0FFFFFF8);

        // Check FAT2 follows FAT1
        let fat2_offset = fat1_offset + params.fat_size_sectors as usize * 512;
        let e0 = u32::from_le_bytes(data[fat2_offset..fat2_offset + 4].try_into().unwrap());
        assert_eq!(e0, 0x0FFFFFF8);
    }

    #[test]
    fn data_alignment_1mb() {
        let params = Fat32Params::for_size(8u64 * 1024 * 1024 * 1024, "BIG");
        let data_start_bytes = params.data_start_sector() as u64 * SECTOR_SIZE as u64;
        // Data should start at or after the first FAT end, but we mostly care that
        // reserved aligns to 1 MiB
        assert_eq!(params.reserved_sectors as u64 * SECTOR_SIZE as u64, DATA_ALIGNMENT_BYTES);
        assert!(data_start_bytes >= DATA_ALIGNMENT_BYTES);
    }

    #[test]
    fn fat_size_covers_all_clusters() {
        for &gb in &[1u64, 4, 8, 16, 32, 64, 128] {
            let size = gb * 1024 * 1024 * 1024;
            let params = Fat32Params::for_size(size, "TEST");
            let fat_entries = params.fat_size_sectors as u64 * SECTOR_SIZE as u64 / FAT_ENTRY_SIZE as u64;
            assert!(
                fat_entries >= params.total_clusters() as u64 + 2,
                "FAT too small for {gb}GB: {fat_entries} entries < {} needed",
                params.total_clusters() + 2
            );
        }
    }

    // ── New comprehensive tests ──────────────────────────────────────

    #[test]
    fn minimum_possible_size_33mb() {
        let size = 33 * 1024 * 1024u64; // 33 MB — smallest sensible FAT32
        let params = Fat32Params::for_size(size, "TINY");
        assert!(params.total_sectors > 0);
        assert!(params.sectors_per_cluster > 0);
        assert!(params.fat_size_sectors > 0);
        assert!(params.total_clusters() > 0);
        assert_eq!(params.root_cluster, 2);
    }

    #[test]
    fn very_large_disk_2tb_cluster_size() {
        let size = 2u64 * 1024 * 1024 * 1024 * 1024; // 2 TiB
        let cs = cluster_size(size);
        assert_eq!(cs, 32768);
    }

    #[test]
    #[should_panic(expected = "FAT32 partition too large")]
    fn for_size_rejects_2tb() {
        let size = 2u64 * 1024 * 1024 * 1024 * 1024;
        Fat32Params::for_size(size, "TOOBIG");
    }

    #[test]
    fn for_size_accepts_max_valid() {
        let size = u32::MAX as u64 * 512;
        let params = Fat32Params::for_size(size, "MAXFAT");
        assert!(params.total_sectors > 0);
    }

    #[test]
    fn volume_serial_is_random() {
        let p1 = Fat32Params::for_size(1024 * 1024 * 1024, "A");
        let p2 = Fat32Params::for_size(1024 * 1024 * 1024, "B");
        let bpb1 = p1.build_bpb();
        let bpb2 = p2.build_bpb();
        assert_ne!(&bpb1[67..71], &bpb2[67..71]);
    }

    #[test]
    fn empty_volume_label_all_spaces() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "");
        assert_eq!(&params.volume_label, b"           "); // 11 spaces
    }

    #[test]
    fn cluster_size_at_exact_boundaries() {
        // At exactly 4 GiB
        assert_eq!(cluster_size(4 * 1024 * 1024 * 1024), 4096);
        // At 4 GiB + 1
        assert_eq!(cluster_size(4 * 1024 * 1024 * 1024 + 1), 4096);
        // At exactly 8 GiB
        assert_eq!(cluster_size(8 * 1024 * 1024 * 1024), 4096);
        // At 8 GiB + 1
        assert_eq!(cluster_size(8 * 1024 * 1024 * 1024 + 1), 8192);
        // At exactly 16 GiB
        assert_eq!(cluster_size(16 * 1024 * 1024 * 1024), 8192);
        // At 16 GiB + 1
        assert_eq!(cluster_size(16 * 1024 * 1024 * 1024 + 1), 16384);
        // At exactly 32 GiB
        assert_eq!(cluster_size(32 * 1024 * 1024 * 1024), 16384);
        // At 32 GiB + 1
        assert_eq!(cluster_size(32 * 1024 * 1024 * 1024 + 1), 32768);
    }

    #[test]
    fn cluster_size_1mb() {
        assert_eq!(cluster_size(1024 * 1024), 4096);
    }

    #[test]
    fn cluster_size_zero_bytes() {
        assert_eq!(cluster_size(0), 4096);
    }

    #[test]
    fn total_clusters_calculation() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "CLU");
        let data_sectors = params.total_sectors - params.data_start_sector();
        let expected_clusters = data_sectors / params.sectors_per_cluster;
        assert_eq!(params.total_clusters(), expected_clusters);
    }

    #[test]
    fn format_small_partition_succeeds() {
        let size = 64 * 1024 * 1024u64;
        let params = Fat32Params::for_size(size, "FMT");
        let mut buf = Cursor::new(vec![0u8; size as usize]);
        let result = params.format(&mut buf);
        assert!(result.is_ok());
    }

    #[test]
    fn volume_label_longer_than_11_truncated() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "VERYLONGLABEL!");
        // Should truncate to 11 bytes
        assert_eq!(&params.volume_label, b"VERYLONGLAB");
    }

    #[test]
    fn sectors_per_cluster_power_of_two() {
        for &gb in &[1u64, 4, 8, 16, 32, 64, 128] {
            let size = gb * 1024 * 1024 * 1024;
            let params = Fat32Params::for_size(size, "POW2");
            assert!(
                params.sectors_per_cluster.is_power_of_two(),
                "sectors_per_cluster {} is not power of two for {gb}GB",
                params.sectors_per_cluster
            );
        }
    }

    #[test]
    fn reserved_sectors_at_least_32() {
        for &gb in &[1u64, 4, 8, 16] {
            let size = gb * 1024 * 1024 * 1024;
            let params = Fat32Params::for_size(size, "RES");
            assert!(
                params.reserved_sectors >= 32,
                "reserved_sectors {} < 32 for {gb}GB",
                params.reserved_sectors
            );
        }
    }

    #[test]
    fn bpb_oem_name() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "X");
        let bpb = params.build_bpb();
        assert_eq!(&bpb[3..11], b"AVVIO   ");
    }

    #[test]
    fn bpb_jump_boot() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "X");
        let bpb = params.build_bpb();
        assert_eq!(bpb[0], 0xEB);
        assert_eq!(bpb[2], 0x90);
    }

    #[test]
    fn fsinfo_free_cluster_count() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "FREE");
        let fsi = params.build_fsinfo();
        let free = u32::from_le_bytes(fsi[488..492].try_into().unwrap());
        // Should be total_clusters - 1 (root dir takes 1 cluster)
        assert_eq!(free, params.total_clusters() - 1);
    }

    #[test]
    fn fsinfo_next_free_cluster_hint() {
        let params = Fat32Params::for_size(1024 * 1024 * 1024, "HINT");
        let fsi = params.build_fsinfo();
        let next_free = u32::from_le_bytes(fsi[492..496].try_into().unwrap());
        assert_eq!(next_free, 3); // cluster 2 is root dir, so 3 is next free
    }

    // ── populate_fat32 tests ────────────────────────────────────

    #[test]
    fn populate_small_directory() {
        let size = 64 * 1024 * 1024u64;
        let params = Fat32Params::for_size(size, "POPTEST");
        let mut buf = Cursor::new(vec![0u8; size as usize]);
        params.format(&mut buf).unwrap();

        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("HELLO.TXT"), "Hello, World!").unwrap();
        std::fs::write(tmp.path().join("README"), "Test readme").unwrap();

        let written = populate_fat32(&mut buf, tmp.path()).unwrap();
        assert!(written > 0, "should write some file bytes");

        let data = buf.into_inner();

        // Root directory cluster (cluster 2) should have entries.
        let root_off = (params.reserved_sectors + 2 * params.fat_size_sectors) as usize
            * SECTOR_SIZE as usize;
        assert_ne!(data[root_off], 0x00, "root dir must not be empty");

        // At least cluster 3 should be allocated.
        let fat1 = params.reserved_sectors as usize * SECTOR_SIZE as usize;
        let e3 = u32::from_le_bytes(data[fat1 + 12..fat1 + 16].try_into().unwrap());
        assert_ne!(e3, 0, "cluster 3 should be allocated");

        // Both FAT copies should agree on cluster 3.
        let fat2 =
            (params.reserved_sectors + params.fat_size_sectors) as usize * SECTOR_SIZE as usize;
        let e3_fat2 = u32::from_le_bytes(data[fat2 + 12..fat2 + 16].try_into().unwrap());
        assert_eq!(e3, e3_fat2, "FAT1 and FAT2 should match for cluster 3");

        // FSInfo free count should be less than initial.
        let free = u32::from_le_bytes(data[512 + 488..512 + 492].try_into().unwrap());
        assert!(
            free < params.total_clusters() - 1,
            "FSInfo should show fewer free clusters after populate"
        );

        // Backup FSInfo (sector 7) should also be updated.
        let free_bk =
            u32::from_le_bytes(data[7 * 512 + 488..7 * 512 + 492].try_into().unwrap());
        assert_eq!(free, free_bk, "backup FSInfo should match primary");
    }

    #[test]
    fn populate_nested_dirs() {
        let size = 64 * 1024 * 1024u64;
        let params = Fat32Params::for_size(size, "NESTED");
        let mut buf = Cursor::new(vec![0u8; size as usize]);
        params.format(&mut buf).unwrap();

        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("subdir")).unwrap();
        std::fs::write(
            tmp.path().join("subdir").join("FILE.TXT"),
            "nested file",
        )
        .unwrap();
        std::fs::write(tmp.path().join("TOP.TXT"), "top level").unwrap();

        let written = populate_fat32(&mut buf, tmp.path()).unwrap();
        assert!(written > 0);

        let data = buf.into_inner();
        let root_off = (params.reserved_sectors + 2 * params.fat_size_sectors) as usize
            * SECTOR_SIZE as usize;
        let entries_per_cluster =
            params.sectors_per_cluster as usize * SECTOR_SIZE as usize / DIR_ENTRY_SIZE;

        // Scan root directory for a directory entry (attr & 0x10).
        let mut sub_cluster = 0u32;
        for i in 0..entries_per_cluster {
            let off = root_off + i * DIR_ENTRY_SIZE;
            if data[off] == 0x00 {
                break;
            }
            if data[off + 11] == ATTR_LONG_NAME {
                continue;
            }
            if data[off + 11] & ATTR_DIRECTORY != 0 {
                let hi =
                    u16::from_le_bytes(data[off + 20..off + 22].try_into().unwrap()) as u32;
                let lo =
                    u16::from_le_bytes(data[off + 26..off + 28].try_into().unwrap()) as u32;
                sub_cluster = (hi << 16) | lo;
                break;
            }
        }
        assert_ne!(sub_cluster, 0, "root should contain a subdirectory entry");

        // The subdirectory should have . and .. entries.
        let sub_off = (params.reserved_sectors + 2 * params.fat_size_sectors) as usize
            * SECTOR_SIZE as usize
            + (sub_cluster as usize - 2)
                * params.sectors_per_cluster as usize
                * SECTOR_SIZE as usize;
        assert_eq!(data[sub_off], b'.', "first entry in subdir should be '.'");
        assert_eq!(
            data[sub_off + 32], b'.',
            "second entry should start with '.'"
        );
        assert_eq!(
            data[sub_off + 33], b'.',
            "second entry should be '..'"
        );
    }

    #[test]
    fn populate_round_trip() {
        let size = 64 * 1024 * 1024u64;
        let params = Fat32Params::for_size(size, "ROUNDTRIP");
        let mut buf = Cursor::new(vec![0u8; size as usize]);
        params.format(&mut buf).unwrap();

        let tmp = tempfile::tempdir().unwrap();
        let test_content =
            b"The quick brown fox jumps over the lazy dog. 0123456789 ABCDEF";
        std::fs::write(tmp.path().join("TEST.DAT"), test_content).unwrap();

        populate_fat32(&mut buf, tmp.path()).unwrap();

        let data = buf.into_inner();
        let root_off = (params.reserved_sectors + 2 * params.fat_size_sectors) as usize
            * SECTOR_SIZE as usize;
        let entries_per_cluster =
            params.sectors_per_cluster as usize * SECTOR_SIZE as usize / DIR_ENTRY_SIZE;

        // Find the file entry (skip LFN, directory, deleted entries).
        let mut file_cluster = 0u32;
        let mut file_size = 0u32;
        for i in 0..entries_per_cluster {
            let off = root_off + i * DIR_ENTRY_SIZE;
            if data[off] == 0x00 {
                break;
            }
            if data[off] == 0xE5 || data[off + 11] == ATTR_LONG_NAME {
                continue;
            }
            if data[off + 11] & ATTR_DIRECTORY != 0 {
                continue;
            }
            let hi =
                u16::from_le_bytes(data[off + 20..off + 22].try_into().unwrap()) as u32;
            let lo =
                u16::from_le_bytes(data[off + 26..off + 28].try_into().unwrap()) as u32;
            file_cluster = (hi << 16) | lo;
            file_size =
                u32::from_le_bytes(data[off + 28..off + 32].try_into().unwrap());
            break;
        }

        assert_ne!(file_cluster, 0, "should find a file entry");
        assert_eq!(file_size as usize, test_content.len());

        // Read back the file data from its cluster.
        let cluster_off = (params.reserved_sectors + 2 * params.fat_size_sectors) as usize
            * SECTOR_SIZE as usize
            + (file_cluster as usize - 2)
                * params.sectors_per_cluster as usize
                * SECTOR_SIZE as usize;
        let read_back = &data[cluster_off..cluster_off + file_size as usize];
        assert_eq!(read_back, test_content, "file content should round-trip");
    }
}

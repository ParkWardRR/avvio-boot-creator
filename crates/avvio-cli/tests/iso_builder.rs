//! Test helper: builds synthetic ISO 9660 images for integration tests.
//! Used by both unit tests and CLI integration tests.

use std::io::Write;
use tempfile::NamedTempFile;

const SECTOR_SIZE: usize = 2048;

pub struct IsoBuilder {
    volume_id: String,
    system_id: String,
    hybrid: bool,
    eltorito: bool,
    dirs: Vec<DirEntry>,
}

struct DirEntry {
    path: Vec<String>,
    name: String,
    size: u32,
    is_dir: bool,
}

impl IsoBuilder {
    pub fn new(volume_id: &str) -> Self {
        Self {
            volume_id: volume_id.to_string(),
            system_id: String::new(),
            hybrid: false,
            eltorito: false,
            dirs: Vec::new(),
        }
    }

    pub fn system_id(mut self, id: &str) -> Self {
        self.system_id = id.to_string();
        self
    }

    pub fn hybrid(mut self) -> Self {
        self.hybrid = true;
        self
    }

    pub fn eltorito(mut self) -> Self {
        self.eltorito = true;
        self
    }

    pub fn file(mut self, path: &str, size: u32) -> Self {
        let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let name = parts.last().unwrap().to_string();
        let dir_path: Vec<String> = parts[..parts.len() - 1].iter().map(|s| s.to_string()).collect();

        // Auto-create parent directories
        for i in 0..dir_path.len() {
            let parent_path = dir_path[..i].to_vec();
            let dir_name = dir_path[i].clone();
            if !self.dirs.iter().any(|d| d.is_dir && d.name == dir_name && d.path == parent_path) {
                self.dirs.push(DirEntry {
                    path: parent_path,
                    name: dir_name,
                    size: 0,
                    is_dir: true,
                });
            }
        }

        self.dirs.push(DirEntry {
            path: dir_path,
            name,
            size,
            is_dir: false,
        });
        self
    }

    pub fn build(self) -> NamedTempFile {
        // We need a simple layout:
        // Sectors 0-15: system area
        // Sector 16: PVD (or boot record first if eltorito)
        // Sector 16/17: boot record (if eltorito) / PVD
        // Next sector: terminator
        // Then: directory extents for root and subdirectories
        // Then: file data placeholder sectors

        let mut tmp = NamedTempFile::new().unwrap();

        // --- System area ---
        let mut system_area = vec![0u8; 16 * SECTOR_SIZE];
        if self.hybrid {
            system_area[510] = 0x55;
            system_area[511] = 0xAA;
        }
        tmp.write_all(&system_area).unwrap();

        // Build the directory tree structure
        let subdirs = self.unique_subdirs();

        // Layout plan:
        // After volume descriptors, we place directory extents
        let vd_sectors = if self.eltorito { 3 } else { 2 }; // PVD + [boot] + terminator
        let first_dir_sector = 16 + vd_sectors;

        // Assign sectors to directories: root first, then each subdir
        let mut dir_sector_map: Vec<(Vec<String>, u32, usize)> = Vec::new(); // (path, start_sector, extent_size_bytes)
        let mut next_sector = first_dir_sector as u32;

        // Root directory
        let root_extent_size = self.calc_dir_extent_size(&[]);
        dir_sector_map.push((vec![], next_sector, root_extent_size));
        next_sector += (root_extent_size.div_ceil(SECTOR_SIZE)) as u32;

        // Subdirectories
        for subdir_path in &subdirs {
            let extent_size = self.calc_dir_extent_size(subdir_path);
            dir_sector_map.push((subdir_path.clone(), next_sector, extent_size));
            next_sector += (extent_size.div_ceil(SECTOR_SIZE)) as u32;
        }

        // Pre-compute file data LBAs to get correct total_sectors for the PVD
        let mut file_data_sectors: u32 = 0;
        for entry in &self.dirs {
            if !entry.is_dir {
                let sectors_needed = (entry.size as usize).div_ceil(SECTOR_SIZE) as u32;
                file_data_sectors += sectors_needed.max(1);
            }
        }
        let total_sectors = next_sector + file_data_sectors + 2;

        // --- Write PVD ---
        if self.eltorito {
            // Boot record first
            let mut boot_rec = [0u8; SECTOR_SIZE];
            boot_rec[0] = 0; // boot record type
            boot_rec[1..6].copy_from_slice(b"CD001");
            boot_rec[6] = 1;
            boot_rec[7..7 + 23].copy_from_slice(b"EL TORITO SPECIFICATION");
            // boot catalog location (we won't actually write one — just claim it)
            boot_rec[71..75].copy_from_slice(&(next_sector).to_le_bytes());
            tmp.write_all(&boot_rec).unwrap();
        }

        let mut pvd = [0u8; SECTOR_SIZE];
        pvd[0] = 1; // primary
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[6] = 1;

        // system id
        let sys_bytes = self.system_id.as_bytes();
        let sys_len = sys_bytes.len().min(32);
        pvd[8..8 + sys_len].copy_from_slice(&sys_bytes[..sys_len]);

        // volume id
        let vol_bytes = self.volume_id.as_bytes();
        let vol_len = vol_bytes.len().min(32);
        pvd[40..40 + vol_len].copy_from_slice(&vol_bytes[..vol_len]);

        // volume space size
        pvd[80..84].copy_from_slice(&total_sectors.to_le_bytes());
        pvd[84..88].copy_from_slice(&total_sectors.to_be_bytes());

        // logical block size
        let lbs: u16 = 2048;
        pvd[128..130].copy_from_slice(&lbs.to_le_bytes());
        pvd[130..132].copy_from_slice(&lbs.to_be_bytes());

        // root directory record
        let (root_sector, root_size) = dir_sector_map
            .iter()
            .find(|(p, _, _)| p.is_empty())
            .map(|(_, s, sz)| (*s, *sz as u32))
            .unwrap();
        let root_rec = build_dir_record(root_sector, root_size, 0x02, &[0x00]);
        pvd[156..156 + root_rec.len()].copy_from_slice(&root_rec);

        tmp.write_all(&pvd).unwrap();

        // --- Terminator ---
        let mut term = [0u8; SECTOR_SIZE];
        term[0] = 255;
        term[1..6].copy_from_slice(b"CD001");
        term[6] = 1;
        tmp.write_all(&term).unwrap();

        // Pad if eltorito used one extra sector for boot record
        if !self.eltorito {
            // We already wrote 2 sectors (PVD + term), need to pad to first_dir_sector
            // first_dir_sector = 18 (16 + 2), we're at sector 18 already
        }

        // Assign LBAs to file data (after all directory extents)
        let mut file_lba_map: Vec<(Vec<String>, String, u32, u32)> = Vec::new(); // (dir_path, name, lba, size)
        let mut data_sector = next_sector;
        for entry in &self.dirs {
            if !entry.is_dir {
                let sectors_needed = (entry.size as usize).div_ceil(SECTOR_SIZE) as u32;
                let sectors_needed = sectors_needed.max(1); // at least 1 sector for empty files
                file_lba_map.push((entry.path.clone(), entry.name.clone(), data_sector, entry.size));
                data_sector += sectors_needed;
            }
        }

        let total_sectors = data_sector + 2; // small pad after last file

        // Write directory extents
        for (dir_path, start_sector, extent_size) in &dir_sector_map {
            let current_pos = tmp.as_file().metadata().unwrap().len();
            let target_pos = *start_sector as u64 * SECTOR_SIZE as u64;
            if current_pos < target_pos {
                tmp.write_all(&vec![0u8; (target_pos - current_pos) as usize]).unwrap();
            }

            let mut extent = vec![0u8; *extent_size];
            let mut off = 0;

            // "." entry
            let dot = build_dir_record(*start_sector, *extent_size as u32, 0x02, &[0x00]);
            extent[off..off + dot.len()].copy_from_slice(&dot);
            off += dot.len();

            // ".." entry
            let parent_sector = if dir_path.is_empty() {
                *start_sector
            } else {
                let parent_path = &dir_path[..dir_path.len() - 1];
                dir_sector_map
                    .iter()
                    .find(|(p, _, _)| p.as_slice() == parent_path)
                    .map(|(_, s, _)| *s)
                    .unwrap_or(root_sector)
            };
            let parent_size = dir_sector_map
                .iter()
                .find(|(p, _, _)| {
                    if dir_path.is_empty() {
                        p.is_empty()
                    } else {
                        p.as_slice() == &dir_path[..dir_path.len() - 1]
                    }
                })
                .map(|(_, _, sz)| *sz as u32)
                .unwrap_or(root_size);
            let dotdot = build_dir_record(parent_sector, parent_size, 0x02, &[0x01]);
            extent[off..off + dotdot.len()].copy_from_slice(&dotdot);
            off += dotdot.len();

            // Child entries
            let entries = self.entries_at(dir_path);
            for entry in &entries {
                let iso_name = format!("{};1", entry.name.to_ascii_uppercase());
                let flags = if entry.is_dir { 0x02 } else { 0x00 };

                let child_sector = if entry.is_dir {
                    let mut child_path = dir_path.clone();
                    child_path.push(entry.name.clone());
                    dir_sector_map
                        .iter()
                        .find(|(p, _, _)| *p == child_path)
                        .map(|(_, s, _)| *s)
                        .unwrap_or(data_sector)
                } else {
                    // Look up the file's assigned LBA
                    file_lba_map
                        .iter()
                        .find(|(p, n, _, _)| p == dir_path && n == &entry.name)
                        .map(|(_, _, lba, _)| *lba)
                        .unwrap_or(data_sector)
                };

                let child_size = if entry.is_dir {
                    let mut child_path = dir_path.clone();
                    child_path.push(entry.name.clone());
                    dir_sector_map
                        .iter()
                        .find(|(p, _, _)| *p == child_path)
                        .map(|(_, _, sz)| *sz as u32)
                        .unwrap_or(SECTOR_SIZE as u32)
                } else {
                    entry.size
                };

                let rec = build_dir_record(child_sector, child_size, flags, iso_name.as_bytes());
                if off + rec.len() <= extent.len() {
                    extent[off..off + rec.len()].copy_from_slice(&rec);
                    off += rec.len();
                }
            }

            tmp.write_all(&extent).unwrap();
        }

        // Write file data — fill with a repeating pattern so extraction reads valid bytes
        for (_dir_path, _name, lba, size) in &file_lba_map {
            let current_pos = tmp.as_file().metadata().unwrap().len();
            let target_pos = *lba as u64 * SECTOR_SIZE as u64;
            if current_pos < target_pos {
                tmp.write_all(&vec![0u8; (target_pos - current_pos) as usize]).unwrap();
            }
            // Write file content (repeating 0xCD pattern)
            let sectors_needed = (*size as usize).div_ceil(SECTOR_SIZE).max(1);
            let total_bytes = sectors_needed * SECTOR_SIZE;
            let mut data = vec![0xCDu8; total_bytes];
            // Zero-pad beyond the declared size
            if (*size as usize) < total_bytes {
                for b in &mut data[*size as usize..] {
                    *b = 0;
                }
            }
            tmp.write_all(&data).unwrap();
        }

        // Pad to total_sectors
        let current = tmp.as_file().metadata().unwrap().len();
        let target = total_sectors as u64 * SECTOR_SIZE as u64;
        if current < target {
            tmp.write_all(&vec![0u8; (target - current) as usize]).unwrap();
        }

        tmp
    }

    fn entries_at(&self, path: &[String]) -> Vec<&DirEntry> {
        self.dirs.iter().filter(|d| d.path == path).collect()
    }

    fn unique_subdirs(&self) -> Vec<Vec<String>> {
        let mut result: Vec<Vec<String>> = Vec::new();
        for entry in &self.dirs {
            if entry.is_dir {
                let mut full_path = entry.path.clone();
                full_path.push(entry.name.clone());
                if !result.contains(&full_path) {
                    result.push(full_path);
                }
            }
        }
        result
    }

    fn calc_dir_extent_size(&self, path: &[String]) -> usize {
        let entries = self.entries_at(path);
        // dot + dotdot + entries, round up to sector boundary
        let mut size = 34 + 34; // "." and ".." (minimum)
        for e in &entries {
            let name_len = e.name.len() + 2; // ";1" suffix
            let rec_len = 33 + name_len;
            let rec_len = if rec_len % 2 != 0 { rec_len + 1 } else { rec_len };
            size += rec_len;
        }
        // Round up to sector boundary
        ((size + SECTOR_SIZE - 1) / SECTOR_SIZE) * SECTOR_SIZE
    }
}

fn build_dir_record(extent_lba: u32, data_len: u32, flags: u8, file_id: &[u8]) -> Vec<u8> {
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

/// Build a known-content file for SHA-256 verification tests
pub fn build_test_file(content: &[u8]) -> (NamedTempFile, String) {
    let mut tmp = NamedTempFile::new().unwrap();
    tmp.write_all(content).unwrap();
    let digest = avvio_simd::sha256_hex(content);
    (tmp, digest)
}

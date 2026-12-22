//! GNU `md5sum.txt` / `MD5SUMS` manifest consistency after on-media patches.
//!
//! For every file the write path modified, rehash it and overwrite the 32 hex
//! characters at the start of its manifest line in place. Files not listed in
//! the manifest (new ones, e.g. `autounattend.xml`) are skipped.
//!
//! The manifest format is GNU coreutils `md5sum`: `<32 hex><2 spaces><path>`
//! (a `*` after the separator marks binary mode and is tolerated).

use crate::error::{Error, Result};
use md5::{Digest, Md5};
use std::fs;
use std::path::Path;

const MANIFEST_NAMES: [&str; 2] = ["md5sum.txt", "MD5SUMS"];
const HASH_HEX_LEN: usize = 32;

/// Normalize a manifest/modified path for comparison: backslashes to slashes,
/// Windows drive prefix (`?:\`, `C:`) dropped, leading `./` and `/` dropped.
fn normalize_rel(path: &str) -> String {
    let p = path.replace('\\', "/");
    let p = if p.len() >= 2 && p.as_bytes()[1] == b':' {
        &p[2..]
    } else {
        &p[..]
    };
    let p = p.trim_start_matches("./").trim_start_matches('/');
    p.trim_end_matches('/').to_string()
}

fn md5_hex(data: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(data);
    let out = hasher.finalize();
    out.iter().map(|b| format!("{b:02x}")).collect()
}

fn split_manifest_line(line: &str) -> Option<(usize, String)> {
    let hash = line.get(..HASH_HEX_LEN)?;
    if !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let rest = line.get(HASH_HEX_LEN..)?;
    // Need a separator before the path: two spaces (GNU), one space, or " *".
    let path = rest
        .strip_prefix("  ")
        .or_else(|| rest.strip_prefix(" *"))
        .or_else(|| rest.strip_prefix(' '))?;
    Some((HASH_HEX_LEN, path.trim_end().to_string()))
}

/// Rehash every modified file that has a line in the on-media manifest.
///
/// `modified_files` entries may use backslashes and/or a `?:`-style drive
/// prefix; both are normalized. Returns human-readable action lines (empty if
/// there is no manifest or nothing to update).
pub fn update_md5sum_manifest(dest_dir: &Path, modified_files: &[String]) -> Result<Vec<String>> {
    let mut actions = Vec::new();

    let manifest_path = MANIFEST_NAMES
        .iter()
        .map(|name| dest_dir.join(name))
        .find(|p| p.is_file());
    let Some(manifest_path) = manifest_path else {
        return Ok(actions);
    };

    let manifest = fs::read_to_string(&manifest_path).map_err(Error::Io)?;
    if manifest.len() > 64 * 1024 * 1024 {
        return Err(Error::Unsupported(format!(
            "manifest {} exceeds 64 MiB",
            manifest_path.display()
        )));
    }

    let mut lines: Vec<String> = manifest.lines().map(str::to_string).collect();
    let mut updated = Vec::new();

    for modified in modified_files {
        let want = normalize_rel(modified);
        if want.is_empty() {
            continue;
        }
        let file_path = dest_dir.join(&want);
        let data = match fs::read(&file_path) {
            Ok(d) => d,
            Err(_) => continue,
        };
        let new_hash = md5_hex(&data);

        let mut found = false;
        for line in &mut lines {
            let Some((_hash_len, path)) = split_manifest_line(line) else {
                continue;
            };
            if normalize_rel(&path) != want {
                continue;
            }
            line.replace_range(..HASH_HEX_LEN, &new_hash);
            found = true;
            break;
        }
        if found {
            updated.push(want);
        }
    }

    if updated.is_empty() {
        return Ok(actions);
    }

    let mut out = lines.join("\n");
    if manifest.ends_with('\n') || !lines.is_empty() {
        out.push('\n');
    }
    fs::write(&manifest_path, out).map_err(Error::Io)?;

    let name = manifest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("md5sum.txt");
    for path in &updated {
        actions.push(format!("updated {name}: {path}"));
    }
    Ok(actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(dir: &Path, rel: &str, data: &[u8]) {
        let p = dir.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(p, data).unwrap();
    }

    #[test]
    fn empty_file_hash_is_known_value() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn no_manifest_is_a_noop() {
        let dir = tempfile::tempdir().unwrap();
        let actions =
            update_md5sum_manifest(dir.path(), &["sources/appraiserres.dll".into()]).unwrap();
        assert!(actions.is_empty());
    }

    #[test]
    fn rehashes_only_modified_listed_files() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "sources/appraiserres.dll", b"");
        write(dir.path(), "boot.wim", b"wim-bytes");
        write(dir.path(), "unlisted.bin", b"x");

        let manifest = format!(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  ./sources/appraiserres.dll\n\
             bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ./boot.wim\n\
             cccccccccccccccccccccccccccccccc  ./unlisted.bin\n"
        );
        write(dir.path(), "md5sum.txt", manifest.as_bytes());

        let actions = update_md5sum_manifest(
            dir.path(),
            &[
                "?:\\sources\\appraiserres.dll".into(),
                "autounattend.xml".into(),
            ],
        )
        .unwrap();

        assert_eq!(actions, vec!["updated md5sum.txt: sources/appraiserres.dll"]);
        let updated = fs::read_to_string(dir.path().join("md5sum.txt")).unwrap();
        assert!(updated.contains("d41d8cd98f00b204e9800998ecf8427e  ./sources/appraiserres.dll"));
        assert!(updated.contains("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ./boot.wim"));
        assert!(updated.contains("cccccccccccccccccccccccccccccccc  ./unlisted.bin"));
    }

    #[test]
    fn handles_binary_marker_and_backslash_paths() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "efi/boot/bootx64.efi", b"boot");
        let manifest = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa *efi\\boot\\bootx64.efi\n";
        write(dir.path(), "MD5SUMS", manifest.as_bytes());

        let actions = update_md5sum_manifest(
            dir.path(),
            &["C:\\efi\\boot\\bootx64.efi".into()],
        )
        .unwrap();
        assert_eq!(actions, vec!["updated MD5SUMS: efi/boot/bootx64.efi"]);
        let updated = fs::read_to_string(dir.path().join("MD5SUMS")).unwrap();
        assert!(updated.starts_with(&md5_hex(b"boot")));
    }

    #[test]
    fn manifest_with_missing_files_skips() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  ./missing_file.txt\n";
        write(dir.path(), "md5sum.txt", manifest.as_bytes());

        let actions = update_md5sum_manifest(
            dir.path(),
            &["missing_file.txt".into()],
        )
        .unwrap();
        // File doesn't exist on disk — should be skipped
        assert!(actions.is_empty());
        let content = fs::read_to_string(dir.path().join("md5sum.txt")).unwrap();
        assert!(content.contains("aaaaaaaaaaaaaaaa"), "manifest unchanged");
    }

    #[test]
    fn empty_manifest_is_noop() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "md5sum.txt", b"");
        write(dir.path(), "file.txt", b"data");

        let actions = update_md5sum_manifest(
            dir.path(),
            &["file.txt".into()],
        )
        .unwrap();
        assert!(actions.is_empty());
    }

    #[test]
    fn manifest_many_entries() {
        let dir = tempfile::tempdir().unwrap();
        let mut manifest = String::new();
        for i in 0..50 {
            let name = format!("file_{i:03}.bin");
            write(dir.path(), &name, format!("content-{i}").as_bytes());
            manifest.push_str(&format!("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  ./{name}\n"));
        }
        write(dir.path(), "md5sum.txt", manifest.as_bytes());

        // Update every 5th file
        let modified: Vec<String> = (0..50)
            .filter(|i| i % 5 == 0)
            .map(|i| format!("file_{i:03}.bin"))
            .collect();

        let actions = update_md5sum_manifest(dir.path(), &modified).unwrap();
        assert_eq!(actions.len(), 10, "should update 10 files (every 5th of 50)");

        let updated = fs::read_to_string(dir.path().join("md5sum.txt")).unwrap();
        // Verify that file_000.bin hash was updated
        let first_line = updated.lines().next().unwrap();
        let expected_hash = md5_hex(b"content-0");
        assert!(first_line.starts_with(&expected_hash));
    }

    #[test]
    fn manifest_duplicate_entries() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "dup.txt", b"new data");
        // Same file listed twice in manifest
        let manifest = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  ./dup.txt\n\
                         bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  ./dup.txt\n";
        write(dir.path(), "md5sum.txt", manifest.as_bytes());

        let actions = update_md5sum_manifest(
            dir.path(),
            &["dup.txt".into()],
        )
        .unwrap();
        assert_eq!(actions.len(), 1);

        let updated = fs::read_to_string(dir.path().join("md5sum.txt")).unwrap();
        let lines: Vec<&str> = updated.lines().collect();
        let expected = md5_hex(b"new data");
        // First match is updated, second stays original
        assert!(lines[0].starts_with(&expected));
        assert!(lines[1].starts_with("bbbbb"));
    }

    #[test]
    fn hash_correctness_known_values() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"The quick brown fox jumps over the lazy dog"),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
        assert_eq!(
            md5_hex(b"The quick brown fox jumps over the lazy dog."),
            "e4d909c290d0fb1ca068ffaddf22cbd0"
        );
    }

    #[test]
    fn normalize_rel_various_formats() {
        assert_eq!(normalize_rel("C:\\sources\\file.dll"), "sources/file.dll");
        assert_eq!(normalize_rel("?:\\efi\\boot.efi"), "efi/boot.efi");
        assert_eq!(normalize_rel("./relative/path"), "relative/path");
        assert_eq!(normalize_rel("/absolute/path"), "absolute/path");
        assert_eq!(normalize_rel("plain.txt"), "plain.txt");
        assert_eq!(normalize_rel(""), "");
    }

    #[test]
    fn split_manifest_line_various_formats() {
        // Standard GNU format: hash + two spaces + path
        let (_, path) = split_manifest_line("d41d8cd98f00b204e9800998ecf8427e  file.txt").unwrap();
        assert_eq!(path, "file.txt");

        // Binary marker: hash + space + asterisk + path
        let (_, path) = split_manifest_line("d41d8cd98f00b204e9800998ecf8427e *binary.bin").unwrap();
        assert_eq!(path, "binary.bin");

        // Not a valid line
        assert!(split_manifest_line("too short").is_none());
        assert!(split_manifest_line("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz  file.txt").is_none());
    }
}

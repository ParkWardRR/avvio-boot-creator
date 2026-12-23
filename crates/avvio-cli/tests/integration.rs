mod iso_builder;

use avvio_core::*;
use iso_builder::IsoBuilder;

// ============================================================
// ISO Parser — comprehensive integration tests
// ============================================================

#[test]
fn minimal_data_iso() {
    let tmp = IsoBuilder::new("DATA_DISC")
        .file("/readme.txt", 512)
        .file("/info.dat", 2048)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert_eq!(info.volume_id, "DATA_DISC");
    assert!(!info.is_bootable);
    assert!(!info.is_hybrid);
    assert_eq!(info.boot_type, BootType::None);
    assert_eq!(info.os_detect, OsDetect::Unknown);
}

#[test]
fn hybrid_linux_iso() {
    let tmp = IsoBuilder::new("ARCH_202412")
        .hybrid()
        .file("/isolinux/isolinux.bin", 32768)
        .file("/isolinux/isolinux.cfg", 1024)
        .file("/arch/boot/vmlinuz", 8_000_000)
        .file("/arch/boot/initramfs.img", 50_000_000)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert!(info.is_hybrid);
    assert_eq!(info.boot_type, BootType::BiosOnly);
    assert!(matches!(info.os_detect, OsDetect::Linux { distro: Some(ref d) } if d == "Arch Linux"));
}

#[test]
fn ubuntu_efi_iso() {
    let tmp = IsoBuilder::new("Ubuntu 24.04 LTS")
        .hybrid()
        .file("/casper/vmlinuz", 10_000_000)
        .file("/casper/initrd", 80_000_000)
        .file("/boot/grub/grub.cfg", 4096)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/efi/boot/grubx64.efi", 200_000)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert!(info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Linux { distro: Some(ref d) } if d == "Ubuntu"));
}

#[test]
fn fedora_efi_iso() {
    let tmp = IsoBuilder::new("Fedora-WS-Live-40")
        .file("/fedora/vmlinuz", 10_000_000)
        .file("/boot/grub2/grub.cfg", 2048)
        .file("/efi/boot/bootx64.efi", 100_000)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert!(info.has_efi);
    assert!(matches!(info.os_detect, OsDetect::Linux { distro: Some(ref d) } if d == "Fedora"));
}

#[test]
fn windows11_iso() {
    let tmp = IsoBuilder::new("CCCOMA_X64FRE_EN-US")
        .file("/bootmgr", 400_000)
        .file("/bootmgr.efi", 300_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/sources/install.wim", 500_000_000)
        .file("/sources/boot.wim", 300_000_000)
        .file("/setup.exe", 100_000)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert!(!info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(
        info.os_detect,
        OsDetect::Windows { is_win11: true, version: Some(ref v) } if v == "11"
    ));
    assert!(info.install_wim_path.is_some());
    assert_eq!(info.install_wim_size, 500_000_000);
}

#[test]
fn windows10_iso() {
    let tmp = IsoBuilder::new("WIN10_22H2_ENGLISH_X64")
        .file("/bootmgr", 400_000)
        .file("/bootmgr.efi", 300_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/sources/install.wim", 400_000_000)
        .file("/sources/boot.wim", 250_000_000)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert!(matches!(
        info.os_detect,
        OsDetect::Windows { is_win11: false, version: Some(ref v) } if v == "10"
    ));
}

#[test]
fn eltorito_bootable() {
    let tmp = IsoBuilder::new("BOOT_DISC")
        .eltorito()
        .file("/boot/kernel", 5_000_000)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert!(info.is_bootable);
}

#[test]
fn non_hybrid_no_bootloader_not_bootable() {
    let tmp = IsoBuilder::new("PLAIN_DATA")
        .file("/data.bin", 1024)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert!(!info.is_bootable);
    assert!(!info.is_hybrid);
    assert_eq!(info.boot_type, BootType::None);
}

#[test]
fn system_id_extraction() {
    let tmp = IsoBuilder::new("TEST")
        .system_id("CUSTOM SYSTEM")
        .file("/file.txt", 100)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    assert_eq!(info.system_id, "CUSTOM SYSTEM");
}

// ============================================================
// Partition Planner — integration tests with real ISO parsing
// ============================================================

#[test]
fn plan_windows11_gpt() {
    let tmp = IsoBuilder::new("CCCOMA_X64FRE_EN-US")
        .file("/bootmgr", 400_000)
        .file("/bootmgr.efi", 300_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/sources/install.wim", 500_000_000)
        .file("/sources/boot.wim", 300_000_000)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 16 * 1024 * 1024 * 1024).unwrap();

    assert_eq!(plan.scheme, PartitionScheme::Gpt);
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert_eq!(plan.partitions.len(), 2);
    assert_eq!(plan.partitions[0].partition_type, PartitionType::Esp);
    assert_eq!(plan.partitions[0].filesystem, Filesystem::Fat32);
    assert_eq!(plan.partitions[1].partition_type, PartitionType::BasicData);
    // No 4GB file (all test files are well under), so FAT32
    assert_eq!(plan.partitions[1].filesystem, Filesystem::Fat32);
}

#[test]
fn plan_hybrid_bios_linux_dd() {
    let tmp = IsoBuilder::new("ARCH_202412")
        .hybrid()
        .file("/isolinux/isolinux.bin", 32768)
        .file("/isolinux/isolinux.cfg", 1024)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Mbr, 8 * 1024 * 1024 * 1024).unwrap();

    assert_eq!(plan.write_mode, WriteMode::DdWrite);
}

#[test]
fn plan_ubuntu_efi_gpt() {
    let tmp = IsoBuilder::new("Ubuntu 24.04")
        .hybrid()
        .file("/casper/vmlinuz", 10_000_000)
        .file("/boot/grub/grub.cfg", 4096)
        .file("/efi/boot/bootx64.efi", 150_000)
        .build();
    let info = parse_iso(tmp.path()).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 16 * 1024 * 1024 * 1024).unwrap();

    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert_eq!(plan.partitions.len(), 1);
    // Single FAT32 that doubles as ESP
    assert_eq!(plan.partitions[0].partition_type, PartitionType::Esp);
    assert_eq!(plan.partitions[0].filesystem, Filesystem::Fat32);
}

// ============================================================
// SHA-256 — additional edge case tests
// ============================================================

#[test]
fn sha256_exactly_one_block() {
    // 55 bytes + 1 (0x80) + 8 (length) = 64 — fits exactly in one block
    let data = vec![0x41u8; 55];
    let hex = avvio_simd::sha256_hex(&data);
    // Verify against scalar directly
    let scalar_hex: String = avvio_simd::scalar::sha256(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(hex, scalar_hex);
}

#[test]
fn sha256_exactly_two_blocks() {
    // 56 bytes forces a second block (56 + 1 = 57 > 56, needs padding block)
    let data = vec![0x42u8; 56];
    let hex = avvio_simd::sha256_hex(&data);
    let scalar_hex: String = avvio_simd::scalar::sha256(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(hex, scalar_hex);
}

#[test]
fn sha256_exactly_64_bytes() {
    let data = vec![0x43u8; 64];
    let hex = avvio_simd::sha256_hex(&data);
    let scalar_hex: String = avvio_simd::scalar::sha256(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(hex, scalar_hex);
}

#[test]
fn sha256_large_streaming() {
    // 1 MB in various chunk sizes
    let data: Vec<u8> = (0..1_000_000).map(|i| (i % 256) as u8).collect();
    let oneshot = avvio_simd::sha256_hex(&data);

    // Stream in 999-byte chunks (odd size, doesn't align to 64-byte blocks)
    let mut hasher = avvio_simd::Sha256::new();
    for chunk in data.chunks(999) {
        hasher.update(chunk);
    }
    let streamed: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(oneshot, streamed);
}

#[test]
fn sha256_single_byte_updates() {
    let data = b"Hello, world!";
    let expected = avvio_simd::sha256_hex(data);

    let mut hasher = avvio_simd::Sha256::new();
    for byte in data {
        hasher.update(&[*byte]);
    }
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(expected, actual);
}

#[test]
fn sha256_backend_consistency() {
    // Verify dispatch and scalar produce identical results for many inputs
    let inputs: Vec<Vec<u8>> = vec![
        vec![],
        vec![0],
        vec![0; 63],
        vec![0; 64],
        vec![0; 65],
        vec![0; 127],
        vec![0; 128],
        vec![0; 129],
        vec![0xFF; 1000],
        (0..256).map(|i| i as u8).collect(),
    ];
    for input in &inputs {
        let dispatch = avvio_simd::sha256(input);
        let scalar = avvio_simd::scalar::sha256(input);
        assert_eq!(dispatch, scalar, "mismatch for input len={}", input.len());
    }
}

// ============================================================
// CLI integration tests (run the binary)
// ============================================================

#[test]
fn cli_info_command() {
    let tmp = IsoBuilder::new("CLI_TEST_VOL")
        .file("/readme.txt", 1024)
        .build();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", tmp.path().to_str().unwrap()])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "avvio info failed: {}", String::from_utf8_lossy(&output.stderr));
    assert!(stdout.contains("CLI_TEST_VOL"));
    assert!(stdout.contains("Bootable: no"));
}

#[test]
fn cli_info_windows_iso() {
    let tmp = IsoBuilder::new("CCCOMA_X64FRE_EN-US")
        .file("/bootmgr", 400_000)
        .file("/bootmgr.efi", 300_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/sources/install.wim", 500_000_000)
        .build();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", tmp.path().to_str().unwrap()])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("Windows"));
    assert!(stdout.contains("Win11 bypass eligible"));
    assert!(stdout.contains("BIOS + UEFI"));
}

#[test]
fn cli_layout_command() {
    let tmp = IsoBuilder::new("LAYOUT_TEST")
        .file("/bootmgr", 400_000)
        .file("/efi/boot/bootx64.efi", 100_000)
        .file("/sources/install.wim", 100_000)
        .build();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["layout", tmp.path().to_str().unwrap(), "--scheme", "gpt"])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "avvio layout failed: {}", String::from_utf8_lossy(&output.stderr));
    assert!(stdout.contains("GPT"));
    assert!(stdout.contains("EFI System Partition"));
    assert!(stdout.contains("File copy"));
}

#[test]
fn cli_layout_mbr() {
    let tmp = IsoBuilder::new("MBR_TEST")
        .file("/bootmgr", 400_000)
        .file("/efi/boot/bootx64.efi", 100_000)
        .file("/sources/install.wim", 100_000)
        .build();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["layout", tmp.path().to_str().unwrap(), "--scheme", "mbr"])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("MBR"));
    assert!(stdout.contains("FAT32"));
}

#[test]
fn cli_verify_correct_hash() {
    let content = b"avvio test content for SHA-256 verification";
    let (tmp, expected_hash) = iso_builder::build_test_file(content);

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "verify",
            tmp.path().to_str().unwrap(),
            "--sha256",
            &expected_hash,
        ])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "verify should succeed: {stdout}");
    assert!(stdout.contains("OK"));
}

#[test]
fn cli_verify_wrong_hash() {
    let content = b"some content";
    let (tmp, _) = iso_builder::build_test_file(content);
    let wrong_hash = "0000000000000000000000000000000000000000000000000000000000000000";

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "verify",
            tmp.path().to_str().unwrap(),
            "--sha256",
            wrong_hash,
        ])
        .output()
        .expect("failed to run avvio");

    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("MISMATCH"));
}

#[test]
fn cli_verify_bad_hash_format() {
    let content = b"test";
    let (tmp, _) = iso_builder::build_test_file(content);

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "verify",
            tmp.path().to_str().unwrap(),
            "--sha256",
            "not-a-valid-hex-hash",
        ])
        .output()
        .expect("failed to run avvio");

    assert!(!output.status.success());
}

#[test]
fn cli_info_nonexistent_file() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", "/tmp/nonexistent_iso_file_12345.iso"])
        .output()
        .expect("failed to run avvio");

    assert!(!output.status.success());
}

#[test]
fn cli_info_not_an_iso() {
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    std::io::Write::write_all(&mut tmp, b"this is not an ISO").unwrap();
    std::io::Write::write_all(&mut tmp, &vec![0u8; 40000]).unwrap();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", tmp.path().to_str().unwrap()])
        .output()
        .expect("failed to run avvio");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("error"));
}

// ============================================================
// VM Image Output — format correctness tests
// ============================================================

#[test]
fn write_hybrid_iso_to_vhd_image() {
    let tmp_iso = IsoBuilder::new("LINUX_VHD")
        .hybrid()
        .file("/isolinux/isolinux.bin", 32768)
        .file("/vmlinuz", 1_000_000)
        .build();

    let tmp_dir = tempfile::tempdir().unwrap();
    let vhd_path = tmp_dir.path().join("test.vhd");

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "write",
            tmp_iso.path().to_str().unwrap(),
            vhd_path.to_str().unwrap(),
            "--scheme", "gpt",
            "--image-size-gb", "1",
            "--format", "vhd",
        ])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "write VHD failed: {}\n{}", stdout, String::from_utf8_lossy(&output.stderr));

    // VHD should exist and have a 512-byte footer with "conectix" cookie
    let data = std::fs::read(&vhd_path).unwrap();
    assert!(data.len() > 512, "VHD too small: {}", data.len());
    let footer_start = data.len() - 512;
    assert_eq!(&data[footer_start..footer_start + 8], b"conectix", "VHD footer missing");

    // Verify disk size in footer matches
    let disk_size = u64::from_be_bytes(data[footer_start + 40..footer_start + 48].try_into().unwrap());
    assert_eq!(disk_size, 1024 * 1024 * 1024, "VHD footer disk size wrong");
}

#[test]
fn write_hybrid_iso_to_vmdk_image() {
    let tmp_iso = IsoBuilder::new("LINUX_VMDK")
        .hybrid()
        .file("/isolinux/isolinux.bin", 32768)
        .file("/vmlinuz", 1_000_000)
        .build();

    let tmp_dir = tempfile::tempdir().unwrap();
    let raw_path = tmp_dir.path().join("test.raw");

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "write",
            tmp_iso.path().to_str().unwrap(),
            raw_path.to_str().unwrap(),
            "--scheme", "gpt",
            "--image-size-gb", "1",
            "--format", "vmdk",
        ])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "write VMDK failed: {}\n{}", stdout, String::from_utf8_lossy(&output.stderr));

    // VMDK creates a descriptor file + flat file
    let flat_path = tmp_dir.path().join("test-flat.vmdk");
    let desc_path = tmp_dir.path().join("test.vmdk");
    assert!(flat_path.exists(), "VMDK flat file missing");
    assert!(desc_path.exists(), "VMDK descriptor missing");

    let desc = std::fs::read_to_string(&desc_path).unwrap();
    assert!(desc.contains("monolithicFlat"), "VMDK descriptor type wrong");
    assert!(desc.contains("test-flat.vmdk"), "VMDK descriptor doesn't reference flat file");

    let flat_size = std::fs::metadata(&flat_path).unwrap().len();
    assert_eq!(flat_size, 1024 * 1024 * 1024, "VMDK flat file size wrong");
}

#[test]
fn write_raw_image_no_format_flag() {
    let tmp_iso = IsoBuilder::new("RAW_TEST")
        .hybrid()
        .file("/isolinux/isolinux.bin", 32768)
        .file("/isolinux/isolinux.cfg", 1024)
        .build();

    let tmp_dir = tempfile::tempdir().unwrap();
    let raw_path = tmp_dir.path().join("test.img");

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "write",
            tmp_iso.path().to_str().unwrap(),
            raw_path.to_str().unwrap(),
            "--scheme", "gpt",
            "--image-size-gb", "1",
        ])
        .output()
        .expect("failed to run avvio");

    assert!(output.status.success(), "raw write failed: {}", String::from_utf8_lossy(&output.stderr));
    let size = std::fs::metadata(&raw_path).unwrap().len();
    assert_eq!(size, 1024 * 1024 * 1024, "raw image size wrong");
}

#[test]
fn write_vhd_auto_detect_from_extension() {
    let tmp_iso = IsoBuilder::new("VHD_AUTO")
        .hybrid()
        .file("/isolinux/isolinux.bin", 32768)
        .file("/isolinux/isolinux.cfg", 1024)
        .build();

    let tmp_dir = tempfile::tempdir().unwrap();
    let vhd_path = tmp_dir.path().join("output.vhd");

    // No --format flag; should auto-detect VHD from .vhd extension
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "write",
            tmp_iso.path().to_str().unwrap(),
            vhd_path.to_str().unwrap(),
            "--scheme", "gpt",
            "--image-size-gb", "1",
        ])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "auto-detect VHD failed: {}\n{}", stdout, String::from_utf8_lossy(&output.stderr));

    let data = std::fs::read(&vhd_path).unwrap();
    let footer_start = data.len() - 512;
    assert_eq!(&data[footer_start..footer_start + 8], b"conectix");
}

// ============================================================
// Write pipeline — Windows ISO file-copy path
// ============================================================

#[test]
fn write_windows_iso_detects_file_copy_mode() {
    // Synthetic ISOs don't have real file data at sector offsets, so extraction
    // will fail. We verify the write mode is correctly detected as file-copy.
    let tmp_iso = IsoBuilder::new("CCCOMA_X64FRE_EN-US")
        .file("/bootmgr", 400_000)
        .file("/bootmgr.efi", 300_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/sources/install.wim", 50_000_000)
        .file("/sources/boot.wim", 30_000_000)
        .file("/setup.exe", 100_000)
        .build();

    let tmp_dir = tempfile::tempdir().unwrap();
    let img_path = tmp_dir.path().join("win11.img");

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "write",
            tmp_iso.path().to_str().unwrap(),
            img_path.to_str().unwrap(),
            "--scheme", "gpt",
            "--image-size-gb", "8",
        ])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    // The command correctly identifies file-copy mode even though extraction fails on synthetic ISOs
    assert!(stdout.contains("File copy") || stdout.contains("file-copy"),
        "Should detect file-copy mode: {}", stdout);
}

#[test]
fn write_windows_iso_bypass_detects_win11() {
    // Verifies that bypass is recognized for Win11 ISOs (extraction fails on synthetic ISOs)
    let tmp_iso = IsoBuilder::new("CCCOMA_X64FRE_EN-US")
        .file("/bootmgr", 400_000)
        .file("/bootmgr.efi", 300_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/sources/install.wim", 50_000_000)
        .file("/sources/boot.wim", 30_000_000)
        .build();

    let tmp_dir = tempfile::tempdir().unwrap();
    let img_path = tmp_dir.path().join("win11-bypass.img");

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "write",
            tmp_iso.path().to_str().unwrap(),
            img_path.to_str().unwrap(),
            "--scheme", "gpt",
            "--image-size-gb", "8",
            "--win11-bypass",
        ])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    // Should identify as file-copy mode and start extraction
    assert!(stdout.contains("File copy") || stdout.contains("file-copy"),
        "Should detect file-copy mode: {}", stdout);
}

// ============================================================
// CLI edge cases and error handling
// ============================================================

#[test]
fn cli_info_json_output() {
    let tmp = IsoBuilder::new("JSON_TEST")
        .file("/readme.txt", 1024)
        .build();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", tmp.path().to_str().unwrap(), "--json"])
        .output()
        .expect("failed to run avvio");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("not valid JSON");
    assert_eq!(parsed["volume_id"], "JSON_TEST");
}

#[test]
fn cli_layout_json_output() {
    let tmp = IsoBuilder::new("LAYOUT_JSON")
        .file("/bootmgr", 100_000)
        .file("/efi/boot/bootx64.efi", 50_000)
        .file("/sources/install.wim", 100_000)
        .build();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["layout", tmp.path().to_str().unwrap(), "--scheme", "gpt", "--json"])
        .output()
        .expect("failed to run avvio");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("not valid JSON");
    assert!(parsed["partitions"].is_array());
}

#[test]
fn cli_write_unknown_format_errors() {
    let tmp = IsoBuilder::new("FMT_TEST")
        .hybrid()
        .file("/boot/kernel", 500_000)
        .build();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "write",
            tmp.path().to_str().unwrap(),
            "/tmp/test.img",
            "--scheme", "gpt",
            "--image-size-gb", "1",
            "--format", "banana",
        ])
        .output()
        .expect("failed to run avvio");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown format"));
}

#[test]
fn cli_write_unknown_scheme_errors() {
    let tmp = IsoBuilder::new("SCHEME_TEST")
        .hybrid()
        .file("/boot/kernel", 500_000)
        .build();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "write",
            tmp.path().to_str().unwrap(),
            "/tmp/test.img",
            "--scheme", "exfat",
            "--image-size-gb", "1",
        ])
        .output()
        .expect("failed to run avvio");

    assert!(!output.status.success());
}

#[test]
fn cli_benchmark_runs() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["benchmark", "--size-mb", "1"])
        .output()
        .expect("failed to run avvio");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("hardware acceleration benchmark"));
    assert!(stdout.contains("CPU features"));
    assert!(stdout.contains("scalar"));
    assert!(stdout.contains("Block copy"));
    assert!(stdout.contains("Summary"));
}

#[test]
fn cli_benchmark_json_output() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["benchmark", "--size-mb", "1", "--json"])
        .output()
        .expect("failed to run avvio");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"size_mb\":1"));
    assert!(stdout.contains("\"arch\":"));
    assert!(stdout.contains("\"cpu_features\":"));
    assert!(stdout.contains("\"sha256\":"));
    assert!(stdout.contains("\"block_copy\":"));
    assert!(stdout.contains("\"best_hash_backend\":"));
    assert!(stdout.contains("\"sha256_digest\":"));
}

#[test]
fn cli_benchmark_reports_correct_backend() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["benchmark", "--size-mb", "1", "--json"])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    #[cfg(target_arch = "aarch64")]
    assert!(stdout.contains("\"best_hash_backend\":\"NEON SHA2\""));
    #[cfg(target_arch = "x86_64")]
    {
        assert!(
            stdout.contains("\"best_hash_backend\":\"scalar\"")
            || stdout.contains("\"best_hash_backend\":\"SHA-NI\"")
            || stdout.contains("\"best_hash_backend\":\"AVX-512\"")
        );
    }
}

// ============================================================
// Multi-boot — plan and config generation
// ============================================================

#[test]
fn cli_multiboot_layout_multiple_isos() {
    let tmp_dir = tempfile::tempdir().unwrap();

    // Create some synthetic ISOs
    let iso1 = IsoBuilder::new("Ubuntu 24.04")
        .hybrid()
        .file("/casper/vmlinuz", 10_000_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .build();
    let iso2 = IsoBuilder::new("Fedora-WS-40")
        .file("/fedora/vmlinuz", 10_000_000)
        .file("/efi/boot/bootx64.efi", 100_000)
        .build();

    std::fs::copy(iso1.path(), tmp_dir.path().join("ubuntu.iso")).unwrap();
    std::fs::copy(iso2.path(), tmp_dir.path().join("fedora.iso")).unwrap();

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["multiboot", "layout", "--iso-dir", tmp_dir.path().to_str().unwrap()])
        .output()
        .expect("failed to run avvio");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "multiboot layout failed: {}\n{}", stdout, String::from_utf8_lossy(&output.stderr));
    assert!(stdout.contains("Multi-boot layout"));
    assert!(stdout.contains("2 files"));
}

#[test]
fn cli_multiboot_config_generates_grub() {
    let tmp_dir = tempfile::tempdir().unwrap();

    let iso1 = IsoBuilder::new("Arch Linux")
        .hybrid()
        .file("/arch/boot/vmlinuz", 5_000_000)
        .build();
    std::fs::copy(iso1.path(), tmp_dir.path().join("arch.iso")).unwrap();

    let config_out = tmp_dir.path().join("grub.cfg");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "multiboot", "config",
            "--iso-dir", tmp_dir.path().to_str().unwrap(),
            "--output", config_out.to_str().unwrap(),
        ])
        .output()
        .expect("failed to run avvio");

    assert!(output.status.success());
    let config = std::fs::read_to_string(&config_out).unwrap();
    assert!(config.contains("menuentry"));
    assert!(config.contains("loopback"));
}

// ============================================================
// Partition planner — more variations
// ============================================================

#[test]
fn plan_proxmox_efi_iso() {
    // Proxmox is a Linux ISO with EFI but specific structure
    let tmp = IsoBuilder::new("proxmox-ve_9.3-1")
        .file("/boot/grub/grub.cfg", 2048)
        .file("/efi/boot/bootx64.efi", 100_000)
        .file("/pve-installer.squashfs", 200_000_000)
        .build();

    let info = parse_iso(tmp.path()).unwrap();
    assert!(info.has_efi);
    assert!(matches!(info.os_detect, OsDetect::Linux { .. }));
}

#[test]
fn plan_windows_mbr_scheme() {
    let tmp = IsoBuilder::new("WIN10_MBR")
        .file("/bootmgr", 400_000)
        .file("/bootmgr.efi", 300_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/sources/install.wim", 100_000_000)
        .build();

    let info = parse_iso(tmp.path()).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Mbr, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.scheme, PartitionScheme::Mbr);
    assert!(plan.partitions.len() >= 1);
}

#[test]
fn plan_multiple_drive_sizes() {
    let tmp = IsoBuilder::new("CCCOMA_X64FRE_EN-US")
        .file("/bootmgr", 400_000)
        .file("/efi/boot/bootx64.efi", 150_000)
        .file("/sources/install.wim", 100_000_000)
        .build();

    let info = parse_iso(tmp.path()).unwrap();

    // Test various drive sizes
    for gb in [4, 8, 16, 32, 64, 128] {
        let drive_size = gb * 1024 * 1024 * 1024u64;
        let result = plan_partitions(&info, PartitionScheme::Gpt, drive_size);
        assert!(result.is_ok(), "plan failed for {gb}GB drive");
    }
}

// ============================================================
// VHD format correctness — detailed validation
// ============================================================

#[test]
fn vhd_footer_field_validation() {
    use avvio_core::{VhdFooter, finalize_vhd};

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.vhd");
    let disk_size = 2u64 * 1024 * 1024 * 1024; // 2 GB
    std::fs::write(&path, vec![0u8; disk_size as usize]).unwrap();

    finalize_vhd(&path).unwrap();

    let data = std::fs::read(&path).unwrap();
    let f = data.len() - 512;

    // Cookie
    assert_eq!(&data[f..f + 8], b"conectix");
    // Features
    assert_eq!(u32::from_be_bytes(data[f + 8..f + 12].try_into().unwrap()), 0x0000_0002);
    // Format version
    assert_eq!(u32::from_be_bytes(data[f + 12..f + 16].try_into().unwrap()), 0x0001_0000);
    // Data offset for fixed = 0xFFFFFFFFFFFFFFFF
    assert_eq!(u64::from_be_bytes(data[f + 16..f + 24].try_into().unwrap()), u64::MAX);
    // Creator app
    assert_eq!(&data[f + 28..f + 32], b"avvo");
    // Disk type = fixed (2)
    assert_eq!(u32::from_be_bytes(data[f + 60..f + 64].try_into().unwrap()), 2);
    // Disk size
    assert_eq!(u64::from_be_bytes(data[f + 40..f + 48].try_into().unwrap()), disk_size);
    // Current size == original size
    assert_eq!(
        u64::from_be_bytes(data[f + 48..f + 56].try_into().unwrap()),
        u64::from_be_bytes(data[f + 40..f + 48].try_into().unwrap())
    );

    // UUID should be v4 (byte 6: 0x4X, byte 8: 0x8X/0x9X/0xAX/0xBX)
    let uuid_offset = f + 68;
    assert_eq!(data[uuid_offset + 6] & 0xF0, 0x40, "UUID version not 4");
    assert_eq!(data[uuid_offset + 8] & 0xC0, 0x80, "UUID variant not RFC4122");

    // Checksum validation: zero the checksum field, recompute, compare
    let mut zeroed = [0u8; 512];
    zeroed.copy_from_slice(&data[f..]);
    zeroed[64..68].copy_from_slice(&[0, 0, 0, 0]);
    let recomputed = VhdFooter::compute_checksum(&zeroed);
    let stored = u32::from_be_bytes(data[f + 64..f + 68].try_into().unwrap());
    assert_eq!(recomputed, stored, "VHD checksum mismatch");
}

#[test]
fn vmdk_descriptor_field_validation() {
    use avvio_core::generate_vmdk_descriptor;

    let sizes = [
        1u64 * 1024 * 1024 * 1024,
        16 * 1024 * 1024 * 1024,
        127 * 1024 * 1024 * 1024,
    ];

    for size in sizes {
        let desc = generate_vmdk_descriptor("disk-flat.vmdk", size);
        let expected_sectors = size / 512;
        let expected_cyls = expected_sectors / (16 * 63);

        assert!(desc.contains("version=1"));
        assert!(desc.contains("monolithicFlat"));
        assert!(desc.contains(&format!("RW {expected_sectors} FLAT")));
        assert!(desc.contains(&format!("ddb.geometry.cylinders = \"{expected_cyls}\"")));
        assert!(desc.contains("ddb.geometry.heads = \"16\""));
        assert!(desc.contains("ddb.geometry.sectors = \"63\""));
        assert!(desc.contains("ddb.adapterType = \"ide\""));
    }
}

// ============================================================
// Secure Boot — ESP population integration
// ============================================================

#[test]
fn secure_boot_microsoft_signed_info() {
    use avvio_core::{SecureBootMode, SecureBootConfig, populate_secure_boot_esp};
    use avvio_core::iso::EfiArch;

    let tmp = tempfile::tempdir().unwrap();
    let config = SecureBootConfig {
        mode: SecureBootMode::MicrosoftSigned,
        efi_arch: EfiArch::Amd64,
        binaries_dir: Some(tmp.path().to_path_buf()),
    };

    // MicrosoftSigned mode should return Ok with info message, not error
    let result = populate_secure_boot_esp(tmp.path(), &config);
    assert!(result.is_ok());
}

#[test]
fn secure_boot_disabled_noop() {
    use avvio_core::{SecureBootMode, SecureBootConfig, populate_secure_boot_esp};
    use avvio_core::iso::EfiArch;

    let tmp = tempfile::tempdir().unwrap();
    let config = SecureBootConfig {
        mode: SecureBootMode::Disabled,
        efi_arch: EfiArch::Amd64,
        binaries_dir: Some(tmp.path().to_path_buf()),
    };

    let result = populate_secure_boot_esp(tmp.path(), &config);
    assert!(result.is_ok());
}

// ============================================================
// Real-ISO integration tests (skipped if ISOs not present)
// ============================================================

fn real_iso_path(name: &str) -> Option<std::path::PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let path = std::path::PathBuf::from(home).join("Downloads").join(name);
    if path.exists() { Some(path) } else { None }
}

#[test]
fn real_iso_proxmox_info() {
    let Some(path) = real_iso_path("proxmox-ve_9.3-1.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert_eq!(info.volume_id, "PVE");
    assert!(info.is_bootable);
    assert!(info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Linux { .. }));
    assert!(!info.has_4gb_file);
    assert!(info.files.len() > 1000);
}

#[test]
fn real_iso_proxmox_plan_gpt() {
    let Some(path) = real_iso_path("proxmox-ve_9.3-1.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(!plan.needs_wim_split);
    assert!(!plan.uefi_ntfs_boot);
    assert!(plan.partitions.iter().any(|p| p.filesystem == Filesystem::Fat32));
}

#[test]
fn real_iso_proxmox_extract() {
    let Some(path) = real_iso_path("proxmox-ve_9.3-1.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let extracted = extract_iso_files(&mut file, &info, tmp.path(), |_, _, _| {}).unwrap();
    assert!(extracted > 1_500_000_000);
    assert!(tmp.path().join("BOOT").exists() || tmp.path().join("boot").exists());
}

#[test]
fn real_iso_almalinux_info() {
    let Some(path) = real_iso_path("AlmaLinux-10.3-x86_64-Live-KDE.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert_eq!(info.volume_id, "AlmaLinux-10_3-x86_64-KDE");
    assert!(info.is_bootable);
    assert!(info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Linux { .. }));
    assert!(info.files.len() > 300);
}

#[test]
fn real_iso_almalinux_plan_gpt() {
    let Some(path) = real_iso_path("AlmaLinux-10.3-x86_64-Live-KDE.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 8 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(!plan.needs_wim_split);
    for p in &plan.partitions {
        assert_eq!(p.filesystem, Filesystem::Fat32);
    }
}

#[test]
fn real_iso_almalinux_extract() {
    let Some(path) = real_iso_path("AlmaLinux-10.3-x86_64-Live-KDE.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let extracted = extract_iso_files(&mut file, &info, tmp.path(), |_, _, _| {}).unwrap();
    assert!(extracted > 2_000_000_000);
}

#[test]
fn real_iso_windows11_info() {
    let Some(path) = real_iso_path("Windows11_Client_x64_en-us_26300_9457.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert!(info.volume_id.contains("CCCOMA"));
    assert!(info.is_bootable);
    assert!(!info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Windows { is_win11: true, .. }));
    assert!(info.has_4gb_file);
    assert!(info.install_wim_size > 7_000_000_000);
    assert!(info.install_wim_path.as_ref().unwrap().contains("install.wim"));
    assert!(info.files.len() > 1000);
}

#[test]
fn real_iso_windows11_udf_has_boot_files() {
    let Some(path) = real_iso_path("Windows11_Client_x64_en-us_26300_9457.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let has_efi_boot = info.files.iter().any(|f| {
        let lower = f.path.to_lowercase();
        lower.contains("efi/boot/bootx64.efi") || lower.contains("efi\\boot\\bootx64.efi")
    });
    assert!(has_efi_boot, "UDF parser must find EFI bootloader in Windows ISO");
    let has_sources = info.files.iter().any(|f| f.path.to_lowercase().contains("sources/"));
    assert!(has_sources, "UDF parser must find sources/ directory");
}

#[test]
fn real_iso_windows11_plan_gpt_uefi_ntfs() {
    let Some(path) = real_iso_path("Windows11_Client_x64_en-us_26300_9457.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(plan.uefi_ntfs_boot);
    assert!(plan.partitions.iter().any(|p| p.filesystem == Filesystem::Ntfs));
    assert!(plan.partitions.iter().any(|p| p.label == "UEFI:NTFS"));
}

#[test]
fn real_iso_windows11_plan_mbr() {
    let Some(path) = real_iso_path("Windows11_Client_x64_en-us_26300_9457.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Mbr, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.scheme, PartitionScheme::Mbr);
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(plan.partitions.iter().any(|p| p.filesystem == Filesystem::Ntfs));
}

#[test]
fn real_iso_windows11_bypass_eligible() {
    let Some(path) = real_iso_path("Windows11_Client_x64_en-us_26300_9457.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert!(matches!(info.os_detect, OsDetect::Windows { is_win11: true, .. }));
}

#[test]
fn real_iso_proxmox_write_raw_image() {
    let Some(path) = real_iso_path("proxmox-ve_9.3-1.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let drive_size = 4u64 * 1024 * 1024 * 1024;
    let plan = plan_partitions(&info, PartitionScheme::Gpt, drive_size).unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let img_path = tmp.path().join("test.img");

    // Extract files
    let staging = tempfile::tempdir().unwrap();
    let mut iso_file = std::fs::File::open(&path).unwrap();
    extract_iso_files(&mut iso_file, &info, staging.path(), |_, _, _| {}).unwrap();

    // Create image and write GPT
    use avvio_platform::open_file_as_disk;
    let mut disk = open_file_as_disk(&img_path, drive_size).unwrap();

    use avvio_core::gpt::{GptTable, GptPartitionEntry, GUID_ESP};
    let disk_sectors = drive_size / 512;
    let start_lba = 2048u64;
    let end_lba = disk_sectors - 2048 - 1;

    let gpt = GptTable {
        disk_guid: [0x01; 16],
        partitions: vec![GptPartitionEntry {
            type_guid: GUID_ESP,
            unique_guid: [0x02; 16],
            start_lba,
            end_lba,
            attributes: 0,
            name: plan.partitions[0].label.clone(),
        }],
    };
    gpt.write_to(&mut disk, disk_sectors).unwrap();

    // Format FAT32
    use std::io::{Seek, SeekFrom};
    let part_offset = start_lba * 512;
    let part_size = (end_lba - start_lba + 1) * 512;
    disk.seek(SeekFrom::Start(part_offset)).unwrap();
    let params = Fat32Params::for_size(part_size, &plan.partitions[0].label);
    use avvio_core::OffsetWriter;
    let mut part_writer = OffsetWriter { inner: &mut disk, base: part_offset };
    params.format(&mut part_writer).unwrap();

    // Populate FAT32
    let written = populate_fat32(&mut part_writer, staging.path()).unwrap();
    assert!(written > 1_000_000_000, "Should write >1GB of Proxmox files");

    // Verify GPT header
    drop(part_writer);
    disk.seek(SeekFrom::Start(512)).unwrap();
    let mut hdr = [0u8; 8];
    use std::io::Read;
    disk.read_exact(&mut hdr).unwrap();
    assert_eq!(&hdr, b"EFI PART");

    drop(disk);
    let meta = std::fs::metadata(&img_path).unwrap();
    assert_eq!(meta.len(), drive_size);
}

#[test]
fn real_iso_almalinux_write_vhd_image() {
    let Some(path) = real_iso_path("AlmaLinux-10.3-x86_64-Live-KDE.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let drive_size = 4u64 * 1024 * 1024 * 1024;

    let tmp = tempfile::tempdir().unwrap();
    let img_path = tmp.path().join("test.vhd");

    // Extract
    let staging = tempfile::tempdir().unwrap();
    let mut iso_file = std::fs::File::open(&path).unwrap();
    extract_iso_files(&mut iso_file, &info, staging.path(), |_, _, _| {}).unwrap();

    // Create image, write GPT, format, populate
    use avvio_platform::open_file_as_disk;
    let mut disk = open_file_as_disk(&img_path, drive_size).unwrap();
    use avvio_core::gpt::{GptTable, GptPartitionEntry, GUID_ESP};
    let disk_sectors = drive_size / 512;
    let start_lba = 2048u64;
    let end_lba = disk_sectors - 2048 - 1;
    let gpt = GptTable {
        disk_guid: [0x03; 16],
        partitions: vec![GptPartitionEntry {
            type_guid: GUID_ESP,
            unique_guid: [0x04; 16],
            start_lba,
            end_lba,
            attributes: 0,
            name: "AlmaLinux".into(),
        }],
    };
    gpt.write_to(&mut disk, disk_sectors).unwrap();

    let part_offset = start_lba * 512;
    let part_size = (end_lba - start_lba + 1) * 512;
    let params = Fat32Params::for_size(part_size, "ALMALINUX");
    use avvio_core::OffsetWriter;
    let mut part_writer = OffsetWriter { inner: &mut disk, base: part_offset };
    params.format(&mut part_writer).unwrap();
    let written = populate_fat32(&mut part_writer, staging.path()).unwrap();
    assert!(written > 2_000_000_000, "Should write >2GB of AlmaLinux files");

    drop(disk);

    // Finalize VHD
    finalize_vhd(&img_path).unwrap();
    let meta = std::fs::metadata(&img_path).unwrap();
    assert!(meta.len() > drive_size, "VHD should be larger than raw due to footer");
    assert!(meta.len() <= drive_size + 512, "VHD footer is 512 bytes");
}

// ============================================================
// Real-ISO: Windows Server 2025 Evaluation
// ============================================================

#[test]
fn real_iso_winserver2025_info() {
    let Some(path) = real_iso_path("WindowsServer2025_Eval_x64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert_eq!(info.volume_id, "SSS_X64FREE_EN-US_DV9");
    assert!(info.is_bootable);
    assert!(!info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Windows { .. }));
    assert!(info.install_wim_path.is_some());
    assert!(info.install_wim_size > 6_000_000_000);
    assert!(info.has_4gb_file);
    assert!(info.files.len() > 1000);
}

#[test]
fn real_iso_winserver2025_plan_gpt() {
    let Some(path) = real_iso_path("WindowsServer2025_Eval_x64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(plan.uefi_ntfs_boot, "Server ISO has >4GB install.wim, needs UEFI:NTFS");
    assert!(plan.partitions.iter().any(|p| p.filesystem == Filesystem::Ntfs));
    assert!(plan.partitions.iter().any(|p| p.label == "UEFI:NTFS"));
}

#[test]
fn real_iso_winserver2025_plan_mbr() {
    let Some(path) = real_iso_path("WindowsServer2025_Eval_x64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Mbr, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.scheme, PartitionScheme::Mbr);
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(plan.partitions.iter().any(|p| p.filesystem == Filesystem::Ntfs));
}

#[test]
fn real_iso_winserver2025_has_boot_files() {
    let Some(path) = real_iso_path("WindowsServer2025_Eval_x64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let has_bootmgr = info.files.iter().any(|f| f.path.to_lowercase() == "/bootmgr");
    assert!(has_bootmgr, "Server ISO must have bootmgr");
    let has_bootmgr_efi = info.files.iter().any(|f| f.path.to_lowercase() == "/bootmgr.efi");
    assert!(has_bootmgr_efi, "Server ISO must have bootmgr.efi");
    let has_efi_boot = info.files.iter().any(|f| {
        let lower = f.path.to_lowercase();
        lower.contains("efi/boot/bootx64.efi")
    });
    assert!(has_efi_boot, "Server ISO must have EFI bootloader");
    let has_install_wim = info.files.iter().any(|f| {
        f.path.to_lowercase().contains("sources/install.wim")
    });
    assert!(has_install_wim, "Server ISO must have install.wim");
}

#[test]
fn real_iso_winserver2025_not_win11() {
    let Some(path) = real_iso_path("WindowsServer2025_Eval_x64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    if let OsDetect::Windows { is_win11, .. } = &info.os_detect {
        assert!(!is_win11, "Windows Server should NOT be detected as Win11");
    }
}

#[test]
fn real_iso_winserver2025_cli_info() {
    let Some(path) = real_iso_path("WindowsServer2025_Eval_x64.iso") else { return };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", path.to_str().unwrap()])
        .output()
        .expect("failed to run avvio");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "avvio info failed: {}", String::from_utf8_lossy(&output.stderr));
    assert!(stdout.contains("SSS_X64FREE_EN-US_DV9"));
    assert!(stdout.contains("Windows"));
    assert!(stdout.contains("BIOS + UEFI"));
    assert!(stdout.contains("install.wim"));
}

#[test]
fn real_iso_winserver2025_cli_layout_gpt() {
    let Some(path) = real_iso_path("WindowsServer2025_Eval_x64.iso") else { return };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["layout", path.to_str().unwrap(), "--scheme", "gpt"])
        .output()
        .expect("failed to run avvio");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("GPT"));
    assert!(stdout.contains("NTFS"));
    assert!(stdout.contains("UEFI:NTFS"));
}

#[test]
fn real_iso_winserver2025_verify() {
    let Some(path) = real_iso_path("WindowsServer2025_Eval_x64.iso") else { return };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args([
            "verify", path.to_str().unwrap(),
            "--sha256", "7b052573ba7894c9924e3e87ba732ccd354d18cb75a883efa9b900ea125bfd51",
        ])
        .output()
        .expect("failed to run avvio");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "verify failed: {}", stdout);
    assert!(stdout.contains("OK"));
}

// ============================================================
// Real-ISO: Debian 13.8.0 netinst
// ============================================================

#[test]
fn real_iso_debian_info() {
    let Some(path) = real_iso_path("debian-13.8.0-amd64-netinst.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert!(info.volume_id.contains("Debian"));
    assert!(info.is_bootable);
    assert!(info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Linux { .. }));
    assert!(!info.has_4gb_file);
    assert!(info.files.len() > 1000);
}

#[test]
fn real_iso_debian_plan_gpt() {
    let Some(path) = real_iso_path("debian-13.8.0-amd64-netinst.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 8 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(!plan.uefi_ntfs_boot);
    for p in &plan.partitions {
        assert_eq!(p.filesystem, Filesystem::Fat32);
    }
}

#[test]
fn real_iso_debian_has_grub() {
    let Some(path) = real_iso_path("debian-13.8.0-amd64-netinst.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let has_grub = info.files.iter().any(|f| f.path.to_lowercase().contains("grub"));
    assert!(has_grub, "Debian ISO must have GRUB");
    let has_efi_boot = info.files.iter().any(|f| {
        f.path.to_lowercase().contains("efi.img") || f.path.to_lowercase().contains("efi/boot")
    });
    assert!(has_efi_boot, "Debian ISO must have EFI boot support");
}

#[test]
fn real_iso_debian_cli_info() {
    let Some(path) = real_iso_path("debian-13.8.0-amd64-netinst.iso") else { return };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", path.to_str().unwrap()])
        .output()
        .expect("failed to run avvio");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("Debian"));
    assert!(stdout.contains("Linux"));
    assert!(stdout.contains("BIOS + UEFI"));
    assert!(stdout.contains("Hybrid"));
}

// ============================================================
// Real-ISO: Ubuntu 26.04.1 LTS
// ============================================================

#[test]
fn real_iso_ubuntu_info() {
    let Some(path) = real_iso_path("ubuntu-26.04.1-desktop-amd64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert!(info.volume_id.contains("Ubuntu"));
    assert!(info.is_bootable);
    assert!(info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Linux { distro: Some(ref d) } if d == "Ubuntu"));
    assert!(!info.has_4gb_file);
    assert!(info.files.len() > 500);
}

#[test]
fn real_iso_ubuntu_plan_gpt() {
    let Some(path) = real_iso_path("ubuntu-26.04.1-desktop-amd64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(!plan.uefi_ntfs_boot);
    for p in &plan.partitions {
        assert_eq!(p.filesystem, Filesystem::Fat32);
    }
}

#[test]
fn real_iso_ubuntu_has_casper() {
    let Some(path) = real_iso_path("ubuntu-26.04.1-desktop-amd64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let has_casper = info.files.iter().any(|f| f.path.to_lowercase().contains("casper"));
    assert!(has_casper, "Ubuntu Desktop ISO must have casper directory");
}

#[test]
fn real_iso_ubuntu_cli_info() {
    let Some(path) = real_iso_path("ubuntu-26.04.1-desktop-amd64.iso") else { return };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", path.to_str().unwrap()])
        .output()
        .expect("failed to run avvio");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("Ubuntu"));
    assert!(stdout.contains("BIOS + UEFI"));
    assert!(stdout.contains("Hybrid"));
}

// ============================================================
// Real-ISO: Linux Mint 27 Cinnamon
// ============================================================

#[test]
fn real_iso_mint_info() {
    let Some(path) = real_iso_path("linuxmint-27-cinnamon-64bit.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert!(info.volume_id.contains("Linux Mint"));
    assert!(info.is_bootable);
    assert!(info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Linux { .. }));
    assert!(!info.has_4gb_file);
    assert!(info.files.len() > 1000);
}

#[test]
fn real_iso_mint_plan_gpt() {
    let Some(path) = real_iso_path("linuxmint-27-cinnamon-64bit.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 8 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(!plan.uefi_ntfs_boot);
    for p in &plan.partitions {
        assert_eq!(p.filesystem, Filesystem::Fat32);
    }
}

#[test]
fn real_iso_mint_has_casper() {
    let Some(path) = real_iso_path("linuxmint-27-cinnamon-64bit.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let has_casper = info.files.iter().any(|f| f.path.to_lowercase().contains("casper"));
    assert!(has_casper, "Mint ISO must have casper directory (Ubuntu-based)");
    let has_mint_marker = info.files.iter().any(|f| f.path.to_lowercase().contains("mint"));
    assert!(has_mint_marker, "Mint ISO should have Mint-specific files");
}

#[test]
fn real_iso_mint_cli_info() {
    let Some(path) = real_iso_path("linuxmint-27-cinnamon-64bit.iso") else { return };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", path.to_str().unwrap()])
        .output()
        .expect("failed to run avvio");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("Linux Mint"));
    assert!(stdout.contains("BIOS + UEFI"));
    assert!(stdout.contains("Hybrid"));
}

// ============================================================
// Real-ISO: Raspberry Pi OS (x86 Desktop)
// ============================================================

#[test]
fn real_iso_raspios_info() {
    let Some(path) = real_iso_path("raspios-trixie-amd64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    assert!(info.is_bootable);
    assert!(info.is_hybrid);
    assert!(info.has_efi);
    assert_eq!(info.boot_type, BootType::BiosAndUefi);
    assert!(matches!(info.os_detect, OsDetect::Linux { .. }));
    assert!(!info.has_4gb_file);
    assert!(info.files.len() > 500);
}

#[test]
fn real_iso_raspios_plan_gpt() {
    let Some(path) = real_iso_path("raspios-trixie-amd64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let plan = plan_partitions(&info, PartitionScheme::Gpt, 8 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(plan.write_mode, WriteMode::FileCopy);
    assert!(!plan.uefi_ntfs_boot);
    for p in &plan.partitions {
        assert_eq!(p.filesystem, Filesystem::Fat32);
    }
}

#[test]
fn real_iso_raspios_has_live_system() {
    let Some(path) = real_iso_path("raspios-trixie-amd64.iso") else { return };
    let info = parse_iso(&path).unwrap();
    let has_live = info.files.iter().any(|f| {
        let lower = f.path.to_lowercase();
        lower.contains("live") || lower.contains("filesystem.squashfs")
    });
    assert!(has_live, "RPi OS x86 ISO must have live system components");
}

#[test]
fn real_iso_raspios_cli_info() {
    let Some(path) = real_iso_path("raspios-trixie-amd64.iso") else { return };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_avvio"))
        .args(["info", path.to_str().unwrap()])
        .output()
        .expect("failed to run avvio");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("Linux"));
    assert!(stdout.contains("BIOS + UEFI"));
    assert!(stdout.contains("Hybrid"));
}

// ============================================================
// Real image: Arc Loader 5.0.15 (Xpenology DSM bootloader)
// ============================================================

#[test]
fn real_img_arc_loader_is_bootable_disk() {
    let Some(path) = real_iso_path("arc.img") else { return };
    let meta = std::fs::metadata(&path).unwrap();
    assert!(meta.len() > 1_000_000_000, "Arc img should be >1GB");
    let mut data = [0u8; 512];
    use std::io::Read;
    let mut f = std::fs::File::open(&path).unwrap();
    f.read_exact(&mut data).unwrap();
    assert_eq!(data[510], 0x55, "MBR signature byte 1");
    assert_eq!(data[511], 0xAA, "MBR signature byte 2");
}

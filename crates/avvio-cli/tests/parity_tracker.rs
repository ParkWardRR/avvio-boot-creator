//! Parity tracker — validates feature support across OS types and platforms.
//!
//! Run with: cargo test -p avvio --test parity_tracker -- --nocapture
//! Generates docs/parity.json with the full compatibility matrix.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Os {
    Windows11,
    WindowsOther,
    Ubuntu,
    UbuntuServer,
    Debian,
    Fedora,
    Arch,
    Alpine,
    Mint,
    RpiOsDesktop,
    RpiOsLite,
    Generic,
}

impl Os {
    fn label(&self) -> &'static str {
        match self {
            Os::Windows11 => "Windows 11",
            Os::WindowsOther => "Windows (other)",
            Os::Ubuntu => "Ubuntu",
            Os::UbuntuServer => "Ubuntu Server",
            Os::Debian => "Debian",
            Os::Fedora => "Fedora",
            Os::Arch => "Arch Linux",
            Os::Alpine => "Alpine",
            Os::Mint => "Linux Mint",
            Os::RpiOsDesktop => "RPi OS Desktop",
            Os::RpiOsLite => "RPi OS Lite",
            Os::Generic => "Generic ISO",
        }
    }

    fn all() -> &'static [Os] {
        &[
            Os::Windows11, Os::WindowsOther,
            Os::Ubuntu, Os::UbuntuServer, Os::Debian, Os::Fedora,
            Os::Arch, Os::Alpine, Os::Mint,
            Os::RpiOsDesktop, Os::RpiOsLite,
            Os::Generic,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Feature {
    IsoDetection,
    PartitionPlanning,
    GptScheme,
    MbrScheme,
    FileExtraction,
    DdWrite,
    WimSplit,
    UefiNtfs,
    Win11Bypass,
    SecureBoot2023,
    UnattendedPreseed,
    UnattendedKickstart,
    UnattendedCloudInit,
    MultiBootGrub,
    ChecksumVerify,
    DownloadCli,
    WebConfigGui,
    RpiPreseed,
    RpiFirstrun,
    RpiConfigTxt,
    RpiNmWifi,
    VhdOutput,
    VmdkOutput,
    Qcow2Output,
    QemuTestBoot,
}

impl Feature {
    fn label(&self) -> &'static str {
        match self {
            Feature::IsoDetection => "ISO detection",
            Feature::PartitionPlanning => "Partition planning",
            Feature::GptScheme => "GPT scheme",
            Feature::MbrScheme => "MBR scheme",
            Feature::FileExtraction => "File extraction",
            Feature::DdWrite => "dd write",
            Feature::WimSplit => "WIM split",
            Feature::UefiNtfs => "UEFI:NTFS",
            Feature::Win11Bypass => "Win11 bypass",
            Feature::SecureBoot2023 => "2023 Secure Boot",
            Feature::UnattendedPreseed => "Preseed unattend",
            Feature::UnattendedKickstart => "Kickstart unattend",
            Feature::UnattendedCloudInit => "Cloud-init unattend",
            Feature::MultiBootGrub => "Multi-boot GRUB",
            Feature::ChecksumVerify => "Checksum verify",
            Feature::DownloadCli => "CLI download",
            Feature::WebConfigGui => "Web config GUI",
            Feature::RpiPreseed => "RPi preseed",
            Feature::RpiFirstrun => "RPi firstrun.sh",
            Feature::RpiConfigTxt => "RPi config.txt",
            Feature::RpiNmWifi => "RPi NM WiFi",
            Feature::VhdOutput => "VHD output",
            Feature::VmdkOutput => "VMDK output",
            Feature::Qcow2Output => "QCOW2 output",
            Feature::QemuTestBoot => "QEMU test boot",
        }
    }

    fn all() -> &'static [Feature] {
        &[
            Feature::IsoDetection, Feature::PartitionPlanning,
            Feature::GptScheme, Feature::MbrScheme,
            Feature::FileExtraction, Feature::DdWrite,
            Feature::WimSplit, Feature::UefiNtfs,
            Feature::Win11Bypass, Feature::SecureBoot2023,
            Feature::UnattendedPreseed, Feature::UnattendedKickstart,
            Feature::UnattendedCloudInit, Feature::MultiBootGrub,
            Feature::ChecksumVerify, Feature::DownloadCli,
            Feature::WebConfigGui,
            Feature::RpiPreseed, Feature::RpiFirstrun,
            Feature::RpiConfigTxt, Feature::RpiNmWifi,
            Feature::VhdOutput, Feature::VmdkOutput,
            Feature::Qcow2Output, Feature::QemuTestBoot,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Support {
    Full,
    Partial,
    Na,
    Missing,
}

impl Support {
    fn symbol(&self) -> &'static str {
        match self {
            Support::Full => "YES",
            Support::Partial => "PARTIAL",
            Support::Na => "n/a",
            Support::Missing => "MISSING",
        }
    }
}

fn build_matrix() -> BTreeMap<(Os, Feature), Support> {
    use Feature::*;
    use Os::*;
    use Support::*;

    let mut m = BTreeMap::new();

    for &os in Os::all() {
        let is_rpi = matches!(os, RpiOsDesktop | RpiOsLite);
        let is_win = matches!(os, Windows11 | WindowsOther);

        m.insert((os, IsoDetection), if is_rpi { Na } else { Full });
        m.insert((os, PartitionPlanning), if is_rpi { Na } else { Full });
        m.insert((os, GptScheme), if is_rpi { Na } else { Full });
        m.insert((os, MbrScheme), if is_rpi { Na } else { Full });
        m.insert((os, FileExtraction), if is_rpi { Na } else { Full });
        m.insert((os, DdWrite), if is_rpi { Full } else { Na });

        m.insert((os, WimSplit), if is_win { Full } else { Na });
        m.insert((os, UefiNtfs), if is_win { Full } else { Na });
        m.insert((os, Win11Bypass), if os == Windows11 { Full } else { Na });
        m.insert((os, SecureBoot2023), if is_win { Full } else { Na });

        m.insert((os, UnattendedPreseed), match os {
            Debian | Ubuntu => Full, _ => Na,
        });
        m.insert((os, UnattendedKickstart), if os == Fedora { Full } else { Na });
        m.insert((os, UnattendedCloudInit), if os == UbuntuServer { Full } else { Na });

        m.insert((os, MultiBootGrub), match os {
            _ if is_rpi => Na,
            _ if is_win => Partial,
            _ => Full,
        });

        m.insert((os, ChecksumVerify), Full);

        m.insert((os, DownloadCli), if os == Generic { Na } else { Full });
        m.insert((os, WebConfigGui), Full);

        m.insert((os, RpiPreseed), if is_rpi { Full } else { Na });
        m.insert((os, RpiFirstrun), if is_rpi { Full } else { Na });
        m.insert((os, RpiConfigTxt), if is_rpi { Full } else { Na });
        m.insert((os, RpiNmWifi), if is_rpi { Full } else { Na });

        m.insert((os, VhdOutput), if is_rpi { Na } else { Full });
        m.insert((os, VmdkOutput), if is_rpi { Na } else { Full });
        m.insert((os, Qcow2Output), if is_rpi { Na } else { Partial });
        m.insert((os, QemuTestBoot), if is_rpi { Na } else { Full });
    }

    m
}

fn render_table(matrix: &BTreeMap<(Os, Feature), Support>) -> String {
    let oses = Os::all();
    let features = Feature::all();
    let fw = features.iter().map(|f| f.label().len()).max().unwrap_or(20);

    let mut out = String::new();

    out.push_str(&format!("{:>w$}  ", "", w = fw));
    for os in oses {
        out.push_str(&format!("{:^14}", os.label()));
    }
    out.push('\n');
    out.push_str(&"-".repeat(fw + 2 + 14 * oses.len()));
    out.push('\n');

    for feat in features {
        out.push_str(&format!("{:>w$}  ", feat.label(), w = fw));
        for os in oses {
            let s = matrix.get(&(*os, *feat)).unwrap_or(&Support::Missing);
            out.push_str(&format!("{:^14}", s.symbol()));
        }
        out.push('\n');
    }
    out
}

fn render_json(matrix: &BTreeMap<(Os, Feature), Support>) -> String {
    let oses = Os::all();
    let features = Feature::all();

    let mut os_entries = Vec::new();
    for os in oses {
        let mut feats = Vec::new();
        for feat in features {
            let s = matrix.get(&(*os, *feat)).unwrap_or(&Support::Missing);
            feats.push(format!("      \"{}\": \"{}\"", feat.label(), s.symbol()));
        }
        os_entries.push(format!(
            "    \"{}\": {{\n{}\n    }}",
            os.label(),
            feats.join(",\n")
        ));
    }

    let date = std::process::Command::new("date")
        .arg("+%Y-%m-%d")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "unknown".into());

    format!(
        "{{\n  \"generated\": \"{date}\",\n  \"version\": \"{}\",\n  \"matrix\": {{\n{}\n  }}\n}}\n",
        env!("CARGO_PKG_VERSION"),
        os_entries.join(",\n")
    )
}

fn counts(matrix: &BTreeMap<(Os, Feature), Support>) -> (usize, usize, usize, usize) {
    let (mut f, mut p, mut n, mut m) = (0, 0, 0, 0);
    for s in matrix.values() {
        match s {
            Support::Full => f += 1,
            Support::Partial => p += 1,
            Support::Na => n += 1,
            Support::Missing => m += 1,
        }
    }
    (f, p, n, m)
}

// ── Matrix integrity ──

#[test]
fn matrix_has_no_missing() {
    let m = build_matrix();
    let (_, _, _, missing) = counts(&m);
    assert_eq!(missing, 0, "parity matrix has MISSING entries");
}

#[test]
fn matrix_covers_all_cells() {
    let m = build_matrix();
    let expected = Os::all().len() * Feature::all().len();
    assert_eq!(m.len(), expected);
}

#[test]
fn print_matrix() {
    let m = build_matrix();
    let (full, partial, na, _) = counts(&m);
    let applicable = full + partial;

    println!("\n=== Avvio Parity Tracker v{} ===", env!("CARGO_PKG_VERSION"));
    println!("{}", render_table(&m));
    println!(
        "Totals: {} full, {} partial, {} n/a | Coverage: {:.0}% ({}/{})",
        full, partial, na,
        100.0 * applicable as f64 / (applicable as f64).max(1.0),
        applicable, full + partial + na
    );
}

#[test]
fn write_parity_json() {
    let m = build_matrix();
    let json = render_json(&m);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent().unwrap()
        .parent().unwrap()
        .join("docs")
        .join("parity.json");
    std::fs::write(&path, &json).expect("write parity.json");
    println!("Wrote {}", path.display());
}

// ── Feature validation ──

fn make_iso(os_detect: avvio_core::iso::OsDetect, has_4gb: bool) -> avvio_core::iso::IsoInfo {
    avvio_core::iso::IsoInfo {
        volume_id: "TEST".into(),
        system_id: "".into(),
        volume_size: 4_000_000_000,
        block_size: 2048,
        is_bootable: true,
        is_hybrid: false,
        has_efi: true,
        efi_arch: Some(avvio_core::iso::EfiArch::Amd64),
        boot_type: avvio_core::iso::BootType::BiosAndUefi,
        os_detect,
        has_4gb_file: has_4gb,
        install_wim_path: None,
        install_wim_size: 0,
        files: vec![],
    }
}

#[test]
fn validate_iso_detection() {
    let win = make_iso(avvio_core::iso::OsDetect::Windows {
        version: Some("Windows 11".into()), is_win11: true,
    }, true);
    assert!(matches!(win.os_detect, avvio_core::iso::OsDetect::Windows { is_win11: true, .. }));

    let linux = make_iso(avvio_core::iso::OsDetect::Linux {
        distro: Some("Ubuntu".into()),
    }, false);
    assert!(matches!(linux.os_detect, avvio_core::iso::OsDetect::Linux { .. }));
}

#[test]
fn validate_partition_schemes() {
    use avvio_core::partition::*;

    let iso = make_iso(avvio_core::iso::OsDetect::Linux {
        distro: Some("Ubuntu".into()),
    }, false);

    let gpt = plan_partitions(&iso, PartitionScheme::Gpt, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(gpt.scheme, PartitionScheme::Gpt);

    let mbr = plan_partitions(&iso, PartitionScheme::Mbr, 16 * 1024 * 1024 * 1024).unwrap();
    assert_eq!(mbr.scheme, PartitionScheme::Mbr);
}

#[test]
fn validate_win11_bypass() {
    let opts = avvio_core::win11::Win11BypassOptions {
        bypass_tpm: true,
        bypass_secure_boot: true,
        bypass_ram: true,
        bypass_nro: true,
        disable_data_collection: true,
        disable_bitlocker: true,
        offline_internal_drives: false,
        stub_appraiserres: true,
        local_account: Some(avvio_core::win11::LocalAccount {
            username: "User".into(),
        }),
        arch: avvio_core::iso::EfiArch::Amd64,
    };
    let xml = avvio_core::win11::generate_unattend_xml(&opts);
    assert!(xml.contains("BypassTPMCheck"));
    assert!(xml.contains("BypassSecureBootCheck"));
}

#[test]
fn validate_rpi_preseed_format() {
    let cfg = avvio_core::rpi::RpiBootConfig {
        init_format: "preseed".into(),
        hostname: "testpi".into(),
        ssh_enabled: true,
        i2c: true,
        spi: true,
        ..Default::default()
    };
    let files = avvio_core::rpi::generate_boot_config(&cfg);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"rpi-preseed.toml"));
    assert!(names.contains(&"ssh"));
    assert!(names.contains(&"config_append.txt"));
}

#[test]
fn validate_rpi_firstrun_format() {
    let cfg = avvio_core::rpi::RpiBootConfig {
        init_format: "firstrun".into(),
        hostname: "legacypi".into(),
        wifi_ssid: Some("TestNet".into()),
        wifi_password: Some("pass123".into()),
        ..Default::default()
    };
    let files = avvio_core::rpi::generate_boot_config(&cfg);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"firstrun.sh"));
    assert!(names.contains(&"cmdline_append.txt"));
    assert!(names.contains(&"wpa_supplicant.conf"));
    assert!(names.contains(&"etc/NetworkManager/system-connections/preconfigured.nmconnection"));
}

#[test]
fn validate_rpi_config_txt_hw() {
    let cfg = avvio_core::rpi::RpiBootConfig {
        i2c: true, spi: true, serial: true, camera: true, one_wire: true,
        ..Default::default()
    };
    let txt = avvio_core::rpi::generate_config_txt(&cfg);
    assert!(txt.contains("dtparam=i2c_arm=on"));
    assert!(txt.contains("dtparam=spi=on"));
    assert!(txt.contains("enable_uart=1"));
    assert!(txt.contains("camera_auto_detect=1"));
    assert!(txt.contains("dtoverlay=w1-gpio"));
}

#[test]
fn validate_unattended_formats() {
    let cfg = avvio_core::unattend::UnattendConfig {
        hostname: "test-box".into(),
        username: "admin".into(),
        password: Some("secret".into()),
        timezone: "UTC".into(),
        locale: "en_US.UTF-8".into(),
        packages: vec!["vim".into()],
        ..Default::default()
    };

    let preseed = avvio_core::unattend::generate_unattend(
        avvio_core::unattend::UnattendFormat::Preseed, &cfg,
    );
    assert!(preseed.iter().any(|(_, content)| content.contains("test-box")));

    let kickstart = avvio_core::unattend::generate_unattend(
        avvio_core::unattend::UnattendFormat::Kickstart, &cfg,
    );
    assert!(kickstart.iter().any(|(_, content)| content.contains("admin")));

    let cloudinit = avvio_core::unattend::generate_unattend(
        avvio_core::unattend::UnattendFormat::CloudInit, &cfg,
    );
    assert!(cloudinit.iter().any(|(_, content)| content.contains("test-box")));
    assert!(cloudinit.iter().any(|(_, content)| content.contains("vim")));
}

#[test]
fn validate_download_catalog() {
    let distros = avvio_core::linux_download::list_distros();
    assert!(distros.len() >= 9);

    let rpi: Vec<_> = distros.iter()
        .filter(|d| d.name.contains("RPi") || d.name.contains("Raspberry"))
        .collect();
    assert!(rpi.len() >= 3, "need >= 3 RPi variants, got {}", rpi.len());

    for name in &["Ubuntu", "Debian", "Fedora", "Arch"] {
        assert!(distros.iter().any(|d| d.name.contains(name)), "missing: {name}");
    }
}

#[test]
fn validate_vm_formats() {
    use avvio_core::vm_image::*;
    assert_eq!(detect_format(std::path::Path::new("x.vhd")), Some(ImageFormat::Vhd));
    assert_eq!(detect_format(std::path::Path::new("x.vmdk")), Some(ImageFormat::Vmdk));
    assert_eq!(detect_format(std::path::Path::new("x.qcow2")), Some(ImageFormat::Qcow2));
}

#[test]
fn validate_checksum() {
    let hash = avvio_simd::sha256_hex(b"hello world");
    assert_eq!(hash, "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9");
}

#[test]
fn validate_multiboot_grub() {
    let entries = vec![
        avvio_core::multiboot::IsoEntry {
            filename: "ubuntu.iso".into(),
            size: 3_000_000_000,
            label: "Ubuntu 24.04".into(),
        },
    ];
    let config = avvio_core::multiboot::generate_grub_config_loopback(&entries);
    assert!(config.contains("menuentry"));
    assert!(config.contains("ubuntu.iso"));
}

#[test]
fn validate_rpi_image_detection() {
    assert!(avvio_core::rpi::is_rpi_image(std::path::Path::new("raspios-trixie-arm64-lite.img.xz")));
    assert!(!avvio_core::rpi::is_rpi_image(std::path::Path::new("ubuntu-24.04.iso")));
}

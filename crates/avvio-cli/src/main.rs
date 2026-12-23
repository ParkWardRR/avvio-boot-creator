use avvio_core::{
    Arch, BootType, DownloadSession, EfiArch, OsDetect, PartitionScheme, RpiBootConfig,
    UnattendConfig, UnattendFormat, Win11BypassOptions, WriteMode,
    apply_bypass_to_extracted_files, dd_write_cancellable, decompress_xz,
    detect_unattend_format, download_iso, extract_iso_files, find_distro, find_edition,
    generate_boot_config, generate_grub_config_loopback, generate_unattend, is_rpi_image,
    list_distros, minimum_drive_size, parse_iso, plan_multiboot, plan_partitions,
    resolve_download, scan_iso_directory, setup_boot_partition, split_wim,
    swap_ms2023_bootloaders, total_iso_size, EDITIONS,
};
use avvio_platform::{assess_drive, format_risk_report, list_removable_devices, open_disk, open_file_as_disk};
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

// ── Config file types ──────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
struct AvvioConfig {
    source: SourceConfig,
    target: TargetConfig,
    #[serde(default)]
    options: OptionsConfig,
    #[serde(default)]
    rpi: Option<RpiBootConfig>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SourceConfig {
    path: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct TargetConfig {
    path: String,
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    size_gb: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
struct OptionsConfig {
    #[serde(default = "default_scheme")]
    scheme: String,
    #[serde(default)]
    win11_bypass: bool,
    #[serde(default)]
    ms2023_bootloaders: bool,
    #[serde(default)]
    force: bool,
}

impl Default for OptionsConfig {
    fn default() -> Self {
        Self {
            scheme: "gpt".into(),
            win11_bypass: false,
            ms2023_bootloaders: false,
            force: false,
        }
    }
}

fn default_scheme() -> String { "gpt".into() }

const CONFIG_TEMPLATE: &str = r#"# avvio configuration file
# Generate with: avvio config init
# Apply with:    avvio apply avvio.toml

[source]
path = "path/to/image.iso"

[target]
path = "/dev/sdX"              # Device path, or a filename for image output
# format = "raw"               # raw | vhd | vmdk | qcow2 | vhdx (auto-detected from extension)
# size_gb = 16                 # Required for image output

[options]
scheme = "gpt"                 # gpt | mbr
win11_bypass = false           # TPM, Secure Boot, RAM bypass for Windows 11
ms2023_bootloaders = false     # Use 2023 Secure Boot CA signed bootloaders
force = false                  # Allow writing to non-removable devices
"#;

static CONFIG_HTML: &str = include_str!("../web/dist/index.html");

#[derive(Parser)]
#[command(name = "avvio", about = "Cross-platform bootable USB creator")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Apply a TOML config file (validate, confirm, write)
    Apply {
        /// Path to avvio.toml config file
        config: PathBuf,
        /// Validate and show layout without writing
        #[arg(long)]
        dry_run: bool,
        /// Show detailed output during execution
        #[arg(long, short)]
        verbose: bool,
    },
    /// Generate or serve the config file tool
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Show ISO type, detected OS, and recommended partition scheme
    Info {
        /// Path to an ISO file
        iso: PathBuf,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show partition layout for an ISO (read-only, no disk changes)
    Layout {
        /// Path to an ISO file
        iso: PathBuf,
        /// Partition scheme (gpt or mbr)
        #[arg(long, default_value = "gpt")]
        scheme: String,
        /// Assumed drive size in GB (for layout calculation)
        #[arg(long, default_value = "16")]
        drive_size_gb: u64,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// List removable USB devices
    Devices {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Write an ISO to a target (device or image file)
    Write {
        /// Path to an ISO file
        iso: PathBuf,
        /// Target device path or image file path
        target: PathBuf,
        /// Partition scheme (gpt or mbr)
        #[arg(long, default_value = "gpt")]
        scheme: String,
        /// Apply Win11 TPM/SecureBoot/RAM bypass
        #[arg(long)]
        win11_bypass: bool,
        /// Replace media bootloaders with 'Windows UEFI CA 2023' signed versions
        #[arg(long)]
        ms2023_bootloaders: bool,
        /// Force write to non-removable device
        #[arg(long)]
        force: bool,
        /// Create image file of given size in GB instead of writing to a device
        #[arg(long)]
        image_size_gb: Option<u64>,
        /// Output format: raw, vhd, vmdk, qcow2, vhdx (auto-detected from extension if omitted)
        #[arg(long)]
        format: Option<String>,
        /// Path to unattended install config (TOML with [unattend] section)
        #[arg(long)]
        unattend: Option<PathBuf>,
    },
    /// Verify an ISO's SHA-256 checksum
    Verify {
        /// Path to an ISO file
        iso: PathBuf,
        /// Expected SHA-256 hex digest
        #[arg(long)]
        sha256: String,
    },
    /// Run SHA-256 and block-copy benchmarks across all hardware backends
    Benchmark {
        /// Data size in MB
        #[arg(long, default_value = "100")]
        size_mb: u64,
        /// Output results as JSON
        #[arg(long)]
        json: bool,
    },
    /// Download a Windows or Linux ISO
    Download {
        /// Windows edition (win11, win10) — ignored when --distro is set
        #[arg(long, default_value = "win11")]
        edition: String,
        /// Language (e.g., English, French, German)
        #[arg(long, default_value = "English")]
        lang: String,
        /// Architecture (x64 or arm64)
        #[arg(long, default_value = "x64")]
        arch: String,
        /// Output directory
        #[arg(long, default_value = ".")]
        output: PathBuf,
        /// List available languages and exit
        #[arg(long)]
        list_languages: bool,
        /// List available editions and exit
        #[arg(long)]
        list_editions: bool,
        /// Linux distribution to download (ubuntu, debian, fedora, arch, alpine, mint, raspios)
        #[arg(long)]
        distro: Option<String>,
        /// Specific version for --distro (e.g., "24.04.2", "12.9")
        #[arg(long)]
        version: Option<String>,
        /// List available Linux distros and exit
        #[arg(long)]
        list_distros: bool,
    },
    /// Manage a multi-boot USB drive (Ventoy-style)
    Multiboot {
        #[command(subcommand)]
        action: MultibootAction,
    },
    /// Assess drive safety before writing
    Safety {
        /// Target device path
        device: PathBuf,
        /// ISO file path (for size comparison)
        #[arg(long)]
        iso: Option<PathBuf>,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Run as an MCP (Model Context Protocol) server over stdio
    Mcp,
    /// Boot-test an ISO or disk image in QEMU/KVM (headless)
    TestBoot {
        /// Path to an ISO file or disk image (VHD, QCOW2, VMDK, raw)
        image: PathBuf,
        /// Boot mode: bios or uefi
        #[arg(long, default_value = "uefi")]
        mode: String,
        /// RAM in MB
        #[arg(long, default_value = "2048")]
        memory: u64,
        /// Timeout in seconds before killing the VM
        #[arg(long, default_value = "30")]
        timeout: u64,
        /// Inject keystrokes via QEMU monitor to bypass "Press any key to boot from CD or DVD" (Windows ISOs)
        #[arg(long)]
        auto_boot_key: bool,
        /// Delay in seconds before sending boot key (default: auto-detect)
        #[arg(long)]
        boot_key_delay: Option<u64>,
        /// Path to OVMF_CODE.fd for UEFI boot (auto-detected if not specified)
        #[arg(long)]
        ovmf_code: Option<PathBuf>,
        /// Path to OVMF_VARS.fd template (auto-detected if not specified)
        #[arg(long)]
        ovmf_vars: Option<PathBuf>,
        /// Path to qemu-system-x86_64 or qemu-kvm binary
        #[arg(long)]
        qemu: Option<PathBuf>,
    },
}

#[derive(clap::Subcommand)]
enum ConfigAction {
    /// Write a template avvio.toml to the current directory
    Init {
        /// Output path (default: avvio.toml)
        #[arg(long, default_value = "avvio.toml")]
        output: PathBuf,
    },
    /// Open the web config generator in your browser
    Open {
        /// Port for the local server
        #[arg(long, default_value = "7700")]
        port: u16,
    },
}

#[derive(clap::Subcommand)]
enum MultibootAction {
    /// Show multi-boot partition layout for the given ISOs
    Layout {
        /// Directory containing ISO files
        #[arg(long)]
        iso_dir: PathBuf,
        /// Partition scheme (gpt or mbr)
        #[arg(long, default_value = "gpt")]
        scheme: String,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Generate GRUB config for ISOs in a directory
    Config {
        /// Directory containing ISO files
        #[arg(long)]
        iso_dir: PathBuf,
        /// Output file (default: stdout)
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Set up the boot partition structure
    Setup {
        /// Directory to set up as boot partition root
        #[arg(long)]
        boot_dir: PathBuf,
        /// Directory containing ISO files
        #[arg(long)]
        iso_dir: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Apply { config, dry_run, verbose } => cmd_apply(&config, dry_run, verbose),
        Commands::Config { action } => cmd_config(action),
        Commands::Info { iso, json } => cmd_info(&iso, json),
        Commands::Layout {
            iso,
            scheme,
            drive_size_gb,
            json,
        } => cmd_layout(&iso, &scheme, drive_size_gb, json),
        Commands::Devices { json } => cmd_devices(json),
        Commands::Write {
            iso,
            target,
            scheme,
            win11_bypass,
            ms2023_bootloaders,
            force,
            image_size_gb,
            format,
            unattend,
        } => cmd_write(&iso, &target, &scheme, win11_bypass, ms2023_bootloaders, force, image_size_gb, format.as_deref(), unattend.as_deref()),
        Commands::Verify { iso, sha256 } => cmd_verify(&iso, &sha256),
        Commands::Benchmark { size_mb, json } => cmd_benchmark(size_mb, json),
        Commands::Download {
            edition,
            lang,
            arch,
            output,
            list_languages,
            list_editions,
            distro,
            version,
            list_distros: list_distros_flag,
        } => cmd_download(&edition, &lang, &arch, &output, list_languages, list_editions, distro.as_deref(), version.as_deref(), list_distros_flag),
        Commands::Mcp => cmd_mcp(),
        Commands::Multiboot { action } => cmd_multiboot(action),
        Commands::Safety { device, iso, json } => cmd_safety(&device, iso.as_deref(), json),
        Commands::TestBoot {
            image, mode, memory, timeout, auto_boot_key,
            boot_key_delay, ovmf_code, ovmf_vars, qemu,
        } => cmd_test_boot(&image, &mode, memory, timeout, auto_boot_key, boot_key_delay, ovmf_code, ovmf_vars, qemu),
    }
}

fn url_decode(s: &str) -> String {
    let mut result = Vec::with_capacity(s.len());
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hi = bytes.next().and_then(|c| (c as char).to_digit(16));
            let lo = bytes.next().and_then(|c| (c as char).to_digit(16));
            if let (Some(h), Some(l)) = (hi, lo) {
                result.push((h * 16 + l) as u8);
            }
        } else if b == b'+' {
            result.push(b' ');
        } else {
            result.push(b);
        }
    }
    String::from_utf8(result).unwrap_or_default()
}

// ── Config commands ───────────────────────────────────────────

fn cmd_config(action: ConfigAction) {
    match action {
        ConfigAction::Init { output } => {
            if output.exists() {
                eprintln!("error: {} already exists (use a different --output path)", output.display());
                std::process::exit(1);
            }
            std::fs::write(&output, CONFIG_TEMPLATE).unwrap_or_else(|e| {
                eprintln!("error writing {}: {e}", output.display());
                std::process::exit(1);
            });
            println!("Wrote {}", output.display());
            println!();
            println!("Next steps:");
            println!("  1. Edit {} with your ISO and target", output.display());
            println!("  2. avvio apply {} --dry-run   (validate)", output.display());
            println!("  3. sudo avvio apply {}        (write)", output.display());
        }
        ConfigAction::Open { port } => {
            use std::io::{Read as _, Write as _};
            use std::net::TcpListener;

            let addr = format!("127.0.0.1:{port}");
            let listener = TcpListener::bind(&addr).unwrap_or_else(|e| {
                eprintln!("error binding to {addr}: {e}");
                std::process::exit(1);
            });
            let bound = listener.local_addr().unwrap();
            let url = format!("http://{bound}");
            println!("Config generator running at {url}");
            println!("Press Ctrl-C to stop.");

            #[cfg(target_os = "macos")]
            { let _ = std::process::Command::new("open").arg(&url).spawn(); }
            #[cfg(target_os = "linux")]
            { let _ = std::process::Command::new("xdg-open").arg(&url).spawn(); }

            for stream in listener.incoming() {
                let mut stream = match stream {
                    Ok(s) => s,
                    Err(_) => continue,
                };
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);

                let request = String::from_utf8_lossy(&buf);
                let first_line = request.lines().next().unwrap_or("");
                let path = first_line.split_whitespace().nth(1).unwrap_or("/");

                let (status, content_type, body) = if path.starts_with("/api/devices") {
                    let json = match list_removable_devices() {
                        Ok(d) => serde_json::to_string(&d).unwrap_or_else(|_| "[]".into()),
                        Err(_) => "[]".into(),
                    };
                    ("200 OK", "application/json", json)
                } else if path.starts_with("/api/info?") {
                    let iso_path = path.split("path=").nth(1)
                        .map(|s| s.split('&').next().unwrap_or(s))
                        .map(url_decode)
                        .unwrap_or_default();
                    if iso_path.is_empty() {
                        ("400 Bad Request", "application/json", r#"{"error":"missing path"}"#.into())
                    } else {
                        match parse_iso(&PathBuf::from(&iso_path)) {
                            Ok(info) => {
                                let json = serde_json::to_string(&info).unwrap_or_else(|_| "{}".into());
                                ("200 OK", "application/json", json)
                            }
                            Err(e) => {
                                let json = format!(r#"{{"error":"{}"}}"#, e.to_string().replace('"', "'"));
                                ("500 Internal Server Error", "application/json", json)
                            }
                        }
                    }
                } else if path.starts_with("/api/scan") {
                    let scan_dir = path.split("dir=").nth(1)
                        .map(|s| s.split('&').next().unwrap_or(s))
                        .map(url_decode)
                        .unwrap_or_default();
                    let dirs: Vec<PathBuf> = if scan_dir.is_empty() {
                        let home = std::env::var("HOME").unwrap_or_default();
                        vec![
                            PathBuf::from(&home).join("Downloads"),
                            PathBuf::from(&home).join("Desktop"),
                        ]
                    } else {
                        vec![PathBuf::from(&scan_dir)]
                    };
                    let mut found: Vec<serde_json::Value> = Vec::new();
                    let extensions = ["iso", "img", "raw", "vhd", "vmdk", "qcow2"];
                    for dir in &dirs {
                        if let Ok(entries) = std::fs::read_dir(dir) {
                            for entry in entries.flatten() {
                                let p = entry.path();
                                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                                    if extensions.contains(&ext.to_ascii_lowercase().as_str()) {
                                        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                                        let size_str = if size > 1_073_741_824 {
                                            format!("{:.1} GB", size as f64 / 1_073_741_824.0)
                                        } else {
                                            format!("{:.0} MB", size as f64 / 1_048_576.0)
                                        };
                                        found.push(serde_json::json!({
                                            "path": p.to_string_lossy(),
                                            "name": p.file_name().unwrap_or_default().to_string_lossy(),
                                            "size": size_str,
                                            "bytes": size,
                                        }));
                                    }
                                }
                            }
                        }
                    }
                    found.sort_by(|a, b| b["bytes"].as_u64().cmp(&a["bytes"].as_u64()));
                    let json = serde_json::to_string(&found).unwrap_or_else(|_| "[]".into());
                    ("200 OK", "application/json", json)
                } else {
                    ("200 OK", "text/html; charset=utf-8", CONFIG_HTML.to_string())
                };

                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n{}",
                    body.len(), body
                );
                let _ = stream.write_all(response.as_bytes());
            }
        }
    }
}

fn cmd_apply(config_path: &Path, dry_run: bool, verbose: bool) {
    let raw = std::fs::read_to_string(config_path).unwrap_or_else(|e| {
        eprintln!("error reading {}: {e}", config_path.display());
        std::process::exit(1);
    });

    let cfg: AvvioConfig = match toml::from_str(&raw) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("TOML validation failed");
            eprintln!();
            for line in e.to_string().lines() {
                eprintln!("  {line}");
            }
            std::process::exit(1);
        }
    };

    // ── Validate fields ───────────────────────────────────────
    let mut errors: Vec<String> = Vec::new();

    if cfg.source.path.is_empty() || cfg.source.path == "path/to/image.iso" {
        errors.push("source.path: must be set to a real ISO/IMG file".into());
    }
    if cfg.target.path.is_empty() || cfg.target.path == "/dev/sdX" {
        errors.push("target.path: must be set to a real device or output filename".into());
    }

    let is_image = cfg.target.size_gb.is_some()
        || cfg.target.format.is_some()
        || (!cfg.target.path.starts_with("/dev/") && !cfg.target.path.starts_with("/dev/disk"));

    if is_image && cfg.target.size_gb.is_none() {
        errors.push("target.size_gb: required when target is an image file".into());
    }

    let scheme_str = cfg.options.scheme.to_ascii_lowercase();
    if scheme_str != "gpt" && scheme_str != "mbr" {
        errors.push(format!("options.scheme: expected 'gpt' or 'mbr', got '{}'", cfg.options.scheme));
    }

    if let Some(ref fmt) = cfg.target.format {
        let valid = ["raw", "img", "vhd", "vmdk", "qcow2", "vhdx"];
        if !valid.contains(&fmt.to_ascii_lowercase().as_str()) {
            errors.push(format!("target.format: expected one of {valid:?}, got '{fmt}'"));
        }
    }

    if !errors.is_empty() {
        eprintln!("Config validation failed ({} error{}):", errors.len(), if errors.len() == 1 { "" } else { "s" });
        eprintln!();
        for e in &errors {
            eprintln!("  ✗ {e}");
        }
        std::process::exit(1);
    }

    // ── Resolve and display layout ─────────────────────────────
    let iso_path = PathBuf::from(&cfg.source.path);
    let target_path = PathBuf::from(&cfg.target.path);

    println!("avvio apply — {}", config_path.display());
    println!("{}",  "─".repeat(50));

    if !iso_path.exists() {
        eprintln!("  ✗ source not found: {}", iso_path.display());
        std::process::exit(1);
    }

    // ── RPi image path ───────────────────────────────────────
    if is_rpi_image(&iso_path) {
        cmd_apply_rpi(&iso_path, &target_path, &cfg, dry_run, verbose);
        return;
    }

    let info = match parse_iso(&iso_path) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("  ✗ failed to parse ISO: {e}");
            std::process::exit(1);
        }
    };

    println!("  source:     {}", iso_path.display());
    println!("  volume ID:  {}", info.volume_id);
    println!("  OS:         {}", match &info.os_detect {
        OsDetect::Windows { version, is_win11 } => {
            let mut s = "Windows".to_string();
            if let Some(v) = version { s.push_str(&format!(" {v}")); }
            if *is_win11 { s.push_str(" (Win11)"); }
            s
        }
        OsDetect::Linux { distro } => {
            let mut s = "Linux".to_string();
            if let Some(d) = distro { s.push_str(&format!(" ({d})")); }
            s
        }
        OsDetect::Unknown => "Unknown".into(),
    });
    println!("  ISO size:   {:.1} MB", info.volume_size as f64 / (1024.0 * 1024.0));
    println!("  boot type:  {}", match info.boot_type {
        BootType::None => "none",
        BootType::BiosOnly => "BIOS only",
        BootType::UefiOnly => "UEFI only",
        BootType::BiosAndUefi => "BIOS + UEFI",
    });

    println!();
    println!("  target:     {}", target_path.display());
    if is_image {
        let size_gb = cfg.target.size_gb.unwrap_or(16);
        let fmt = cfg.target.format.as_deref().unwrap_or("raw");
        println!("  mode:       image file ({size_gb} GB {fmt})");
    } else {
        println!("  mode:       device write");
        // Show safety assessment
        match list_removable_devices() {
            Ok(devices) => {
                let target_str = target_path.to_string_lossy().to_string();
                if let Some(dev) = devices.iter().find(|d| d.path == target_str) {
                    let risk = assess_drive(dev, info.volume_size);
                    println!("  device:     {} {} ({:.1} GB)",
                        dev.vendor.trim(), dev.model.trim(),
                        dev.size as f64 / (1024.0 * 1024.0 * 1024.0));
                    println!("  safety:     {:?}", risk.level);
                    for w in &risk.warnings {
                        println!("              ⚠ {w}");
                    }
                } else {
                    println!("  device:     not found in device list");
                    if !cfg.options.force {
                        println!("              (use force = true to write to unrecognized devices)");
                    }
                }
            }
            Err(_) => { println!("  device:     unable to enumerate (need root?)"); }
        }
    }

    let scheme = if scheme_str == "mbr" { PartitionScheme::Mbr } else { PartitionScheme::Gpt };
    println!();
    println!("  scheme:     {}", scheme_str.to_uppercase());
    if cfg.options.win11_bypass {
        println!("  bypass:     enabled (TPM, Secure Boot, RAM)");
    }
    if cfg.options.ms2023_bootloaders {
        println!("  2023 CA:    enabled");
    }
    if cfg.options.force {
        println!("  force:      enabled (safety checks bypassed)");
    }

    // ── Verbose: show partition layout ─────────────────────────
    if verbose {
        let drive_size = if is_image {
            cfg.target.size_gb.unwrap_or(16) * 1024 * 1024 * 1024
        } else {
            16 * 1024 * 1024 * 1024
        };
        match plan_partitions(&info, scheme, drive_size) {
            Ok(plan) => {
                println!();
                println!("  partition layout:");
                println!("  write mode: {}", plan.write_mode);
                if plan.needs_wim_split {
                    println!("  WIM split:  required (install.wim > 4 GB on FAT32)");
                }
                for (i, p) in plan.partitions.iter().enumerate() {
                    println!("    #{i} \"{}\" — {} {} [{}]{}",
                        p.label, p.filesystem, p.size, p.partition_type,
                        if p.bootable { " (boot)" } else { "" });
                }
            }
            Err(e) => {
                eprintln!();
                eprintln!("  ✗ partition planning failed: {e}");
                std::process::exit(1);
            }
        }
    }

    println!();

    if dry_run {
        println!("  ✓ dry run complete — config is valid");
        return;
    }

    // ── Confirm ───────────────────────────────────────────────
    if !is_image {
        eprintln!("  ⚠ THIS WILL ERASE ALL DATA ON {}", target_path.display());
    }
    eprint!("  Continue? [y/N] ");
    use std::io::BufRead;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).ok();
    if !line.trim().eq_ignore_ascii_case("y") {
        println!("  Cancelled.");
        return;
    }

    // ── Execute ───────────────────────────────────────────────
    println!();
    cmd_write(
        &iso_path,
        &target_path,
        &scheme_str,
        cfg.options.win11_bypass,
        cfg.options.ms2023_bootloaders,
        cfg.options.force,
        cfg.target.size_gb,
        cfg.target.format.as_deref(),
        None,
    );
}

fn cmd_apply_rpi(
    img_path: &Path,
    target_path: &Path,
    cfg: &AvvioConfig,
    dry_run: bool,
    verbose: bool,
) {
    let file_size = std::fs::metadata(img_path).map(|m| m.len()).unwrap_or(0);

    println!("  source:     {} (RPi OS image)", img_path.display());
    println!("  size:       {:.1} MB (compressed)", file_size as f64 / (1024.0 * 1024.0));
    println!("  target:     {}", target_path.display());
    println!("  mode:       dd-write (decompress + raw write)");

    if let Some(ref rpi) = cfg.rpi {
        println!();
        println!("  RPi config:");
        println!("    hostname:  {}", rpi.hostname);
        println!("    username:  {}", rpi.username);
        if rpi.ssh_enabled { println!("    SSH:       enabled ({})", rpi.ssh_auth); }
        if rpi.wifi_ssid.is_some() { println!("    WiFi:      {}", rpi.wifi_ssid.as_deref().unwrap_or("n/a")); }
        println!("    timezone:  {}", rpi.timezone);

        if verbose {
            let files = generate_boot_config(rpi);
            println!();
            println!("  Boot config files ({}):", files.len());
            for (name, _) in &files {
                println!("    {name}");
            }
        }
    }

    println!();

    if dry_run {
        println!("  ✓ dry run complete — config is valid");
        return;
    }

    eprintln!("  ⚠ THIS WILL ERASE ALL DATA ON {}", target_path.display());
    eprint!("  Continue? [y/N] ");
    use std::io::BufRead;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).ok();
    if !line.trim().eq_ignore_ascii_case("y") {
        println!("  Cancelled.");
        return;
    }

    println!();
    println!("Decompressing and writing RPi OS image...");

    let source = match std::fs::File::open(img_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error opening source: {e}");
            std::process::exit(1);
        }
    };

    let is_block_device = target_path.starts_with("/dev/");
    let mut target: Box<dyn std::io::Write> = if is_block_device {
        let devices = list_removable_devices().unwrap_or_default();
        let target_str = target_path.to_string_lossy();
        let dev = devices.iter().find(|d| d.path == target_str.as_ref());
        match dev {
            Some(d) => match open_disk(d, cfg.options.force) {
                Ok(dw) => Box::new(dw),
                Err(e) => {
                    eprintln!("error opening device: {e}");
                    std::process::exit(1);
                }
            },
            None if cfg.options.force => {
                match std::fs::OpenOptions::new().write(true).open(target_path) {
                    Ok(f) => Box::new(f),
                    Err(e) => {
                        eprintln!("error opening device: {e}");
                        std::process::exit(1);
                    }
                }
            },
            None => {
                eprintln!("error: {} not found in removable devices list", target_path.display());
                std::process::exit(1);
            }
        }
    } else {
        match std::fs::File::create(target_path) {
            Ok(f) => Box::new(f),
            Err(e) => {
                eprintln!("error creating target: {e}");
                std::process::exit(1);
            }
        }
    };

    let reader = std::io::BufReader::new(source);
    match decompress_xz(reader, &mut target, |bytes_out| {
        eprint!("\r  {:.1} MB written", bytes_out as f64 / (1024.0 * 1024.0));
    }) {
        Ok(written) => {
            eprintln!();
            println!("Written {:.1} MB (decompressed).", written as f64 / (1024.0 * 1024.0));
        }
        Err(e) => {
            eprintln!("\nerror: {e}");
            std::process::exit(1);
        }
    }

    // ── Inject first-boot config ─────────────────────────────
    if let Some(ref rpi) = cfg.rpi {
        let files = generate_boot_config(rpi);
        if !files.is_empty() {
            println!("Injecting RPi first-boot config ({} files)...", files.len());
            for (name, _contents) in &files {
                println!("  {name}");
            }
            // Note: actual file injection requires mounting the boot partition.
            // On Linux, this can be done via losetup + mount.
            // For now, write the config files alongside the image for manual placement.
            let config_dir = target_path.parent().unwrap_or(Path::new(".")).join("rpi-boot-config");
            if std::fs::create_dir_all(&config_dir).is_ok() {
                for (name, contents) in &files {
                    let _ = std::fs::write(config_dir.join(name), contents);
                }
                println!("Config files written to: {}", config_dir.display());
                #[cfg(target_os = "linux")]
                {
                    inject_rpi_boot_config(target_path, &files);
                }
            }
        }
    }

    println!("Done.");
}

#[cfg(target_os = "linux")]
fn inject_rpi_boot_config(target: &Path, files: &[(String, String)]) {
    use std::process::Command;

    // Find the first FAT32 partition (boot partition) using fdisk
    let output = Command::new("fdisk")
        .args(["-l", "-o", "Start,Type"])
        .arg(target)
        .output();
    let start_sector = match output {
        Ok(ref out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            text.lines()
                .find(|l| l.contains("FAT") || l.contains("W95") || l.contains("EFI"))
                .and_then(|l| l.split_whitespace().next())
                .and_then(|s| s.parse::<u64>().ok())
        }
        _ => None,
    };

    let Some(start) = start_sector else {
        eprintln!("  Could not detect boot partition — config files saved alongside image");
        return;
    };

    let offset = start * 512;
    let lo_output = Command::new("losetup")
        .args(["--find", "--show", "--offset", &offset.to_string()])
        .arg(target)
        .output();
    let loop_dev = match lo_output {
        Ok(ref out) if out.status.success() => {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
        _ => {
            eprintln!("  Could not set up loop device — config files saved alongside image");
            return;
        }
    };

    let mount_dir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(_) => {
            let _ = Command::new("losetup").args(["--detach", &loop_dev]).status();
            return;
        }
    };

    let mount_ok = Command::new("mount")
        .args(["-t", "vfat"])
        .arg(&loop_dev)
        .arg(mount_dir.path())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if mount_ok {
        for (name, contents) in files {
            let path = mount_dir.path().join(name);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, contents);
        }

        // Append firstrun directive to cmdline.txt if firstrun.sh was generated
        if files.iter().any(|(name, _)| name == "firstrun.sh") {
            let cmdline_path = mount_dir.path().join("cmdline.txt");
            if cmdline_path.exists() {
                if let Ok(mut cmdline) = std::fs::read_to_string(&cmdline_path) {
                    if !cmdline.contains("firstrun.sh") {
                        cmdline = cmdline.trim_end().to_string();
                        cmdline.push_str(" systemd.run=/boot/firmware/firstrun.sh systemd.run_success_action=reboot systemd.unit=kernel-command-line.target");
                        let _ = std::fs::write(&cmdline_path, cmdline);
                    }
                }
            }
        }

        println!("  Boot config injected into boot partition.");
        let _ = Command::new("umount").arg(mount_dir.path()).status();
    }

    let _ = Command::new("losetup").args(["--detach", &loop_dev]).status();
}

fn cmd_devices(json: bool) {
    match list_removable_devices() {
        Ok(devices) => {
            if json {
                println!("{}", serde_json::to_string_pretty(&devices).unwrap());
                return;
            }
            if devices.is_empty() {
                println!("No removable devices found.");
            } else {
                println!("Removable devices:");
                for dev in &devices {
                    let rw = if dev.read_only { " [read-only]" } else { "" };
                    println!("  {dev}{rw}");
                }
            }
        }
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"error": e.to_string()}));
            } else {
                eprintln!("error: {e}");
            }
            std::process::exit(1);
        }
    }
}

fn check_cancel(cancelled: &AtomicBool) {
    if cancelled.load(Ordering::Relaxed) {
        eprintln!("\nCancelled by user. Drive may be partially written.");
        std::process::exit(130);
    }
}

#[cfg(target_os = "linux")]
fn format_and_populate_ntfs(
    target: &Path,
    offset: u64,
    size: u64,
    label: &str,
    source_dir: &Path,
    is_block_device: bool,
) -> std::result::Result<(), String> {
    use std::process::Command;

    if is_block_device {
        // For real devices, the partition is a numbered device (e.g., /dev/sdb1).
        // We can't easily determine the partition device name from offset alone,
        // so we use losetup to create a loop device for the partition region.
        let lo_output = Command::new("losetup")
            .args(["--find", "--show", "--offset", &offset.to_string(),
                   "--sizelimit", &size.to_string()])
            .arg(target)
            .output()
            .map_err(|e| format!("losetup failed: {e}"))?;
        if !lo_output.status.success() {
            return Err(format!("losetup failed: {}", String::from_utf8_lossy(&lo_output.stderr)));
        }
        let loop_dev = String::from_utf8_lossy(&lo_output.stdout).trim().to_string();
        let result = format_mount_copy_ntfs(Path::new(&loop_dev), label, source_dir);
        let _ = Command::new("losetup").args(["--detach", &loop_dev]).status();
        result
    } else {
        // For image files, use losetup to map the partition region.
        let lo_output = Command::new("losetup")
            .args(["--find", "--show", "--offset", &offset.to_string(),
                   "--sizelimit", &size.to_string()])
            .arg(target)
            .output()
            .map_err(|e| format!("losetup failed: {e}"))?;
        if !lo_output.status.success() {
            return Err(format!("losetup failed: {}", String::from_utf8_lossy(&lo_output.stderr)));
        }
        let loop_dev = String::from_utf8_lossy(&lo_output.stdout).trim().to_string();
        let result = format_mount_copy_ntfs(Path::new(&loop_dev), label, source_dir);
        let _ = Command::new("losetup").args(["--detach", &loop_dev]).status();
        result
    }
}

#[cfg(target_os = "linux")]
fn format_mount_copy_ntfs(
    device: &Path,
    label: &str,
    source_dir: &Path,
) -> std::result::Result<(), String> {
    use std::process::Command;

    let cluster_size = avvio_platform::recommended_ntfs_cluster_size(0);
    avvio_platform::format_ntfs(device, label, cluster_size)
        .map_err(|e| format!("NTFS format failed: {e}"))?;

    let mount_dir = tempfile::tempdir().map_err(|e| format!("tmpdir: {e}"))?;
    let status = Command::new("mount")
        .args(["-t", "ntfs3"])
        .arg(device)
        .arg(mount_dir.path())
        .status()
        .or_else(|_| {
            Command::new("mount")
                .args(["-t", "ntfs-3g"])
                .arg(device)
                .arg(mount_dir.path())
                .status()
        })
        .map_err(|e| format!("mount failed: {e}"))?;
    if !status.success() {
        return Err("failed to mount NTFS partition (need ntfs-3g or kernel ntfs3)".into());
    }

    let result = copy_dir_recursive(source_dir, mount_dir.path());

    let _ = Command::new("umount").arg(mount_dir.path()).status();
    result
}

#[cfg(target_os = "linux")]
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::result::Result<(), String> {
    use std::process::Command;
    let status = Command::new("cp")
        .args(["-a"])
        .arg(src.join("."))
        .arg(dst)
        .status()
        .map_err(|e| format!("cp failed: {e}"))?;
    if !status.success() {
        return Err("file copy to NTFS partition failed".into());
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn format_and_populate_ntfs(
    _target: &Path,
    _offset: u64,
    _size: u64,
    _label: &str,
    _source_dir: &Path,
    _is_block_device: bool,
) -> std::result::Result<(), String> {
    Err("NTFS partition formatting is only supported on Linux (requires mkfs.ntfs and ntfs-3g/ntfs3)".into())
}

fn cmd_write(
    iso_path: &PathBuf,
    target: &PathBuf,
    scheme_str: &str,
    win11_bypass: bool,
    ms2023_bootloaders: bool,
    force: bool,
    image_size_gb: Option<u64>,
    format_str: Option<&str>,
    unattend_path: Option<&Path>,
) {
    use avvio_core::{ImageFormat, detect_format, finalize_vhd, finalize_vmdk,
                      convert_raw_to_format, format_needs_qemu_img, has_qemu_img};

    // RPi .img.xz files bypass the ISO pipeline entirely
    if is_rpi_image(iso_path) {
        println!("Detected RPi OS image — using dd-write with XZ decompression");
        let source = match std::fs::File::open(iso_path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("error opening source: {e}");
                std::process::exit(1);
            }
        };
        let mut target_file = match std::fs::File::create(target) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("error creating target: {e}");
                std::process::exit(1);
            }
        };
        let reader = std::io::BufReader::new(source);
        match decompress_xz(reader, &mut target_file, |bytes_out| {
            eprint!("\r  {:.1} MB written", bytes_out as f64 / (1024.0 * 1024.0));
        }) {
            Ok(written) => {
                eprintln!();
                println!("Written {:.1} MB.", written as f64 / (1024.0 * 1024.0));
            }
            Err(e) => {
                eprintln!("\nerror: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let image_format = match format_str {
        Some(f) => match f.to_ascii_lowercase().as_str() {
            "raw" | "img" => Some(ImageFormat::Raw),
            "vhd" => Some(ImageFormat::Vhd),
            "vmdk" => Some(ImageFormat::Vmdk),
            "qcow2" => Some(ImageFormat::Qcow2),
            "vhdx" => Some(ImageFormat::Vhdx),
            other => {
                eprintln!("error: unknown format '{other}' (expected raw, vhd, vmdk, qcow2, vhdx)");
                std::process::exit(1);
            }
        },
        None => detect_format(target),
    };

    if let Some(fmt) = image_format {
        if format_needs_qemu_img(fmt) && !has_qemu_img() {
            eprintln!("warning: {fmt:?} format requires qemu-img, which is not installed.");
            eprintln!("         The raw image will be written; convert manually with:");
            eprintln!("         qemu-img convert -f raw -O {} <raw> <output>", match fmt {
                ImageFormat::Qcow2 => "qcow2",
                ImageFormat::Vhdx => "vhdx",
                _ => "raw",
            });
        }
    }

    let cancelled = Arc::new(AtomicBool::new(false));
    let c = Arc::clone(&cancelled);
    ctrlc::set_handler(move || {
        if c.load(Ordering::Relaxed) {
            eprintln!("\nForce quit.");
            std::process::exit(130);
        }
        c.store(true, Ordering::Relaxed);
        eprintln!("\nInterrupt received — cancelling after current phase...");
    })
    .expect("failed to set Ctrl-C handler");

    let scheme = match scheme_str.to_ascii_lowercase().as_str() {
        "gpt" => PartitionScheme::Gpt,
        "mbr" => PartitionScheme::Mbr,
        other => {
            eprintln!("error: unknown partition scheme '{other}' (expected 'gpt' or 'mbr')");
            std::process::exit(1);
        }
    };

    let info = match parse_iso(iso_path) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    let is_block_device = target.starts_with("/dev/");
    let drive_size = match (image_size_gb, is_block_device) {
        (Some(gb), _) => gb * 1024 * 1024 * 1024,
        (None, true) => {
            let devices = match list_removable_devices() {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("error enumerating devices: {e}");
                    std::process::exit(1);
                }
            };
            let target_str = target.to_string_lossy();
            match devices.iter().find(|d| d.path == target_str.as_ref()) {
                Some(dev) => {
                    let risk = assess_drive(dev, info.volume_size);
                    let report = format_risk_report(&risk);
                    if !report.is_empty() {
                        eprintln!("{report}");
                    }
                    if risk.blocked && !force {
                        eprintln!("Aborted.");
                        std::process::exit(1);
                    }
                    dev.size
                }
                None if force => {
                    let meta = std::fs::metadata(target).ok();
                    let dev_size = meta.map(|m| m.len()).unwrap_or(0);
                    if dev_size == 0 {
                        eprintln!("warning: cannot determine size of {}, using ISO size as minimum", target.display());
                        info.volume_size
                    } else {
                        dev_size
                    }
                }
                None => {
                    eprintln!("error: {} not found in removable devices list", target.display());
                    eprintln!("       Use --force to write to non-removable devices,");
                    eprintln!("       or --image-size-gb to create an image file instead.");
                    std::process::exit(1);
                }
            }
        }
        (None, false) => {
            eprintln!("error: target is not a device path.");
            eprintln!("       Use --image-size-gb to create an image file.");
            std::process::exit(1);
        }
    };

    let plan = match plan_partitions(&info, scheme, drive_size) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    println!("ISO: {}", iso_path.display());
    if is_block_device {
        println!("Target: {} ({:.1} GB device)", target.display(), drive_size as f64 / (1024.0 * 1024.0 * 1024.0));
    } else {
        println!("Target: {} ({:.1} GB image)", target.display(), drive_size as f64 / (1024.0 * 1024.0 * 1024.0));
    }
    println!("Write mode: {}", plan.write_mode);
    println!("Partitions: {}", plan.partitions.len());

    check_cancel(&cancelled);

    match plan.write_mode {
        WriteMode::DdWrite => {
            println!("\nPerforming dd-write (sector copy)...");
            let mut iso_file = match std::fs::File::open(iso_path) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("error opening ISO: {e}");
                    std::process::exit(1);
                }
            };
            let mut disk = if is_block_device {
                let devices = list_removable_devices().unwrap_or_default();
                let target_str = target.to_string_lossy();
                let dev = devices.iter().find(|d| d.path == target_str.as_ref());
                match dev {
                    Some(d) => match open_disk(d, force) {
                        Ok(dw) => dw,
                        Err(e) => {
                            eprintln!("error opening device: {e}");
                            std::process::exit(1);
                        }
                    },
                    None => {
                        eprintln!("error: device {} not found", target.display());
                        std::process::exit(1);
                    }
                }
            } else {
                match open_file_as_disk(target, drive_size) {
                    Ok(d) => d,
                    Err(e) => {
                        eprintln!("error creating image: {e}");
                        std::process::exit(1);
                    }
                }
            };
            match dd_write_cancellable(&mut iso_file, &mut disk, info.volume_size, Some(&cancelled), &mut |written, total| {
                let pct = if total > 0 {
                    (written as f64 / total as f64 * 100.0) as u64
                } else {
                    0
                };
                eprint!("\r  {pct}% ({:.1} MB / {:.1} MB)",
                    written as f64 / (1024.0 * 1024.0),
                    total as f64 / (1024.0 * 1024.0),
                );
            }) {
                Ok(written) => {
                    eprintln!();
                    println!("Written {:.1} MB via dd-write.", written as f64 / (1024.0 * 1024.0));
                }
                Err(e) => {
                    eprintln!("\nerror: {e}");
                    std::process::exit(1);
                }
            }

            // Post-write: finalize image format if needed
            if let Some(fmt) = image_format {
                match fmt {
                    ImageFormat::Vhd => {
                        println!("Finalizing VHD (appending footer)...");
                        if let Err(e) = finalize_vhd(target) {
                            eprintln!("error finalizing VHD: {e}");
                            std::process::exit(1);
                        }
                        println!("VHD image ready: {}", target.display());
                    }
                    ImageFormat::Vmdk => {
                        println!("Finalizing VMDK (creating descriptor)...");
                        if let Err(e) = finalize_vmdk(target) {
                            eprintln!("error finalizing VMDK: {e}");
                            std::process::exit(1);
                        }
                        let stem = target.file_stem().unwrap_or_default().to_string_lossy();
                        let dir = target.parent().unwrap_or(Path::new("."));
                        println!("VMDK image ready: {}", dir.join(format!("{stem}.vmdk")).display());
                    }
                    ImageFormat::Qcow2 | ImageFormat::Vhdx => {
                        if has_qemu_img() {
                            let fmt_name = if fmt == ImageFormat::Qcow2 { "qcow2" } else { "vhdx" };
                            println!("Converting to {fmt_name} via qemu-img...");
                            if let Err(e) = convert_raw_to_format(target, target, fmt) {
                                eprintln!("error converting: {e}");
                                std::process::exit(1);
                            }
                            println!("Image ready: {}", target.display());
                        }
                    }
                    ImageFormat::Raw => {}
                }
            }
        }
        WriteMode::FileCopy => {
            check_cancel(&cancelled);
            println!("\nPerforming file-copy extraction...");
            let tmp = match tempfile::tempdir() {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("error creating temp dir: {e}");
                    std::process::exit(1);
                }
            };

            let mut iso_file = match std::fs::File::open(iso_path) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("error opening ISO: {e}");
                    std::process::exit(1);
                }
            };

            let cancel_ref = Arc::clone(&cancelled);
            match extract_iso_files(&mut iso_file, &info, tmp.path(), |path, done, total| {
                if cancel_ref.load(Ordering::Relaxed) {
                    return;
                }
                let pct = if total > 0 {
                    (done as f64 / total as f64 * 100.0) as u64
                } else {
                    0
                };
                eprint!("\r  {pct}% {path}                    ");
            }) {
                Ok(extracted) => {
                    eprintln!();
                    println!("Extracted {:.1} MB to staging.", extracted as f64 / (1024.0 * 1024.0));
                }
                Err(e) => {
                    eprintln!("\nerror extracting: {e}");
                    std::process::exit(1);
                }
            }

            check_cancel(&cancelled);

            if plan.needs_wim_split {
                if let Some(ref wim_path) = info.install_wim_path {
                    let full_wim = tmp.path().join(wim_path.trim_start_matches('/'));
                    println!("Splitting {} for FAT32 (parts ≤ {} MiB)...", wim_path, 4094);
                    match split_wim(&full_wim) {
                        Ok(parts) => {
                            for part in &parts {
                                println!("  {part}");
                            }
                            println!("Split into {} parts.", parts.len());
                        }
                        Err(e) => {
                            eprintln!("error splitting WIM: {e}");
                            std::process::exit(1);
                        }
                    }
                }
            }

            check_cancel(&cancelled);

            if win11_bypass {
                let is_win11 = matches!(&info.os_detect, OsDetect::Windows { is_win11: true, .. });
                if is_win11 {
                    println!("Applying Win11 bypass patches...");
                    let opts = Win11BypassOptions {
                        arch: info.efi_arch.unwrap_or(EfiArch::Amd64),
                        ..Win11BypassOptions::default()
                    };
                    match apply_bypass_to_extracted_files(tmp.path(), &opts) {
                        Ok(actions) => {
                            for action in &actions {
                                println!("  {action}");
                            }
                        }
                        Err(e) => {
                            eprintln!("error applying bypass: {e}");
                            std::process::exit(1);
                        }
                    }
                } else {
                    println!("--win11-bypass specified but ISO is not Windows 11; skipping.");
                }
            }

            check_cancel(&cancelled);

            if ms2023_bootloaders {
                println!("Swapping in 'Windows UEFI CA 2023' signed bootloaders...");
                match swap_ms2023_bootloaders(tmp.path()) {
                    Ok(actions) => {
                        for action in &actions {
                            println!("  {action}");
                        }
                    }
                    Err(e) => {
                        eprintln!("error swapping 2023-CA bootloaders: {e}");
                        std::process::exit(1);
                    }
                }
            }

            // ── Unattended install injection ─────────────────────
            if let Some(upath) = unattend_path {
                let raw = std::fs::read_to_string(upath).unwrap_or_else(|e| {
                    eprintln!("error reading unattend config: {e}");
                    std::process::exit(1);
                });
                let ucfg: UnattendConfig = toml::from_str(&raw).unwrap_or_else(|e| {
                    eprintln!("error parsing unattend config: {e}");
                    std::process::exit(1);
                });
                let os_name = match &info.os_detect {
                    OsDetect::Linux { distro } => distro.as_deref().unwrap_or("Linux"),
                    OsDetect::Windows { .. } => "Windows",
                    OsDetect::Unknown => "Unknown",
                };
                let format = detect_unattend_format(os_name).unwrap_or(UnattendFormat::CloudInit);
                let files = generate_unattend(format, &ucfg);
                println!("Injecting unattended install config ({format:?})...");
                for (name, contents) in &files {
                    let dest = tmp.path().join(name);
                    if let Some(parent) = dest.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    std::fs::write(&dest, contents).unwrap_or_else(|e| {
                        eprintln!("error writing {name}: {e}");
                        std::process::exit(1);
                    });
                    println!("  {name}");
                }
            }

            check_cancel(&cancelled);

            println!("Staging complete. Building image...");

            // ── Create image and write partition table + FAT32 ──
            {
                use avvio_core::{
                    Fat32Params, Filesystem, GptPartitionEntry, GptTable, MbrPartitionEntry,
                    MbrTable, OffsetWriter, PartitionSize, PartitionType, populate_fat32,
                    write_mbr, ATTR_NO_DRIVE_LETTER, GUID_BASIC_DATA, GUID_ESP, GUID_LINUX_FS,
                    PT_ESP, PT_FAT32_LBA, PT_LINUX, PT_NTFS,
                };
                let mut disk = if is_block_device {
                    let devices = list_removable_devices().unwrap_or_default();
                    let target_str = target.to_string_lossy();
                    let dev = devices.iter().find(|d| d.path == target_str.as_ref());
                    match dev {
                        Some(d) => match open_disk(d, force) {
                            Ok(dw) => dw,
                            Err(e) => {
                                eprintln!("error opening device: {e}");
                                std::process::exit(1);
                            }
                        },
                        None => {
                            eprintln!("error: device {} not found", target.display());
                            std::process::exit(1);
                        }
                    }
                } else {
                    match open_file_as_disk(target, drive_size) {
                        Ok(d) => d,
                        Err(e) => {
                            eprintln!("error creating image: {e}");
                            std::process::exit(1);
                        }
                    }
                };

                check_cancel(&cancelled);

                // 2. Resolve partition geometry.
                let alignment_sectors = plan.alignment / 512;
                let disk_sectors = drive_size / 512;

                let mut part_ranges: Vec<(u64, u64)> = Vec::new(); // (start_lba, size_sectors)
                {
                    let mut cursor = alignment_sectors;
                    for part in &plan.partitions {
                        let start = ((cursor + alignment_sectors - 1) / alignment_sectors)
                            * alignment_sectors;
                        let size = match part.size {
                            PartitionSize::Fixed(bytes) => (bytes + 511) / 512,
                            PartitionSize::Remainder => {
                                let end_guard = if plan.scheme == PartitionScheme::Gpt {
                                    33
                                } else {
                                    0
                                };
                                disk_sectors.saturating_sub(start + end_guard)
                            }
                        };
                        part_ranges.push((start, size));
                        cursor = start + size;
                    }
                }

                // 3. Write partition table.
                match plan.scheme {
                    PartitionScheme::Gpt => {
                        let entries: Vec<GptPartitionEntry> = plan
                            .partitions
                            .iter()
                            .zip(part_ranges.iter())
                            .enumerate()
                            .map(|(i, (part, &(start, size)))| {
                                let type_guid = match part.partition_type {
                                    PartitionType::Esp => GUID_ESP,
                                    PartitionType::LinuxFs => GUID_LINUX_FS,
                                    PartitionType::UefiNtfs => GUID_BASIC_DATA,
                                    _ => GUID_BASIC_DATA,
                                };
                                let attributes =
                                    if part.partition_type == PartitionType::UefiNtfs {
                                        ATTR_NO_DRIVE_LETTER
                                    } else {
                                        0
                                    };
                                GptPartitionEntry {
                                    type_guid,
                                    unique_guid: deterministic_guid(i as u32 + 1),
                                    start_lba: start,
                                    end_lba: start + size - 1,
                                    attributes,
                                    name: part.label.clone(),
                                }
                            })
                            .collect();
                        let gpt = GptTable {
                            disk_guid: deterministic_guid(0),
                            partitions: entries,
                        };
                        if let Err(e) = gpt.write_to(&mut disk, disk_sectors) {
                            eprintln!("error writing GPT: {e}");
                            std::process::exit(1);
                        }
                        println!("GPT written ({} partitions).", plan.partitions.len());
                    }
                    PartitionScheme::Mbr => {
                        let entries: Vec<MbrPartitionEntry> = plan
                            .partitions
                            .iter()
                            .zip(part_ranges.iter())
                            .map(|(part, &(start, size))| {
                                let pt = match (part.partition_type, part.filesystem) {
                                    (PartitionType::Esp, _) => PT_ESP,
                                    (_, Filesystem::Ntfs) => PT_NTFS,
                                    (PartitionType::LinuxFs, _) => PT_LINUX,
                                    _ => PT_FAT32_LBA,
                                };
                                if start > u32::MAX as u64 || size > u32::MAX as u64 {
                                    eprintln!("error: partition exceeds MBR 2 TiB limit (start={start}, size={size})");
                                    std::process::exit(1);
                                }
                                MbrPartitionEntry {
                                    status: if part.bootable { 0x80 } else { 0x00 },
                                    partition_type: pt,
                                    start_lba: start as u32,
                                    size_sectors: size as u32,
                                }
                            })
                            .collect();
                        let mbr = MbrTable {
                            disk_signature: 0xABCD_1234,
                            partitions: entries,
                        };
                        if let Err(e) = write_mbr(&mut disk, &mbr) {
                            eprintln!("error writing MBR: {e}");
                            std::process::exit(1);
                        }
                        println!("MBR written ({} partitions).", plan.partitions.len());
                    }
                }

                check_cancel(&cancelled);

                // 4. Format and populate partitions.
                for (i, (part, &(start_lba, size_sectors))) in
                    plan.partitions.iter().zip(part_ranges.iter()).enumerate()
                {
                    let part_offset = start_lba * 512;
                    let part_bytes = size_sectors * 512;

                    match part.filesystem {
                        Filesystem::Fat32 => {
                            println!(
                                "  Partition #{i} \"{}\": {:.1} MB FAT32",
                                part.label,
                                part_bytes as f64 / (1024.0 * 1024.0)
                            );
                            let fat_params = Fat32Params::for_size(part_bytes, &part.label);
                            {
                                let mut pw =
                                    OffsetWriter { inner: &mut disk, base: part_offset };
                                if let Err(e) = fat_params.format(&mut pw) {
                                    eprintln!("error formatting partition #{i}: {e}");
                                    std::process::exit(1);
                                }
                                println!("    Formatted ({} clusters).", fat_params.total_clusters());
                            }

                            check_cancel(&cancelled);

                            {
                                let mut pw =
                                    OffsetWriter { inner: &mut disk, base: part_offset };
                                match populate_fat32(&mut pw, tmp.path()) {
                                    Ok(written) => {
                                        println!(
                                            "    Populated: {:.1} MB written.",
                                            written as f64 / (1024.0 * 1024.0)
                                        );
                                    }
                                    Err(e) => {
                                        eprintln!("error populating partition #{i}: {e}");
                                        std::process::exit(1);
                                    }
                                }
                            }
                        }
                        Filesystem::Ntfs => {
                            println!(
                                "  Partition #{i} \"{}\": {:.1} MB NTFS",
                                part.label,
                                part_bytes as f64 / (1024.0 * 1024.0)
                            );
                            if !avvio_platform::has_mkfs_ntfs() {
                                eprintln!("error: NTFS formatting requires mkfs.ntfs (install ntfs-3g or ntfsprogs)");
                                std::process::exit(1);
                            }
                            check_cancel(&cancelled);
                            if let Err(e) = format_and_populate_ntfs(
                                target, part_offset, part_bytes, &part.label, tmp.path(),
                                is_block_device,
                            ) {
                                eprintln!("error formatting/populating NTFS partition #{i}: {e}");
                                std::process::exit(1);
                            }
                            println!("    NTFS partition populated.");
                        }
                        _ => {
                            println!(
                                "  Partition #{i} \"{}\": {} — skipping",
                                part.label, part.filesystem
                            );
                        }
                    }
                }

                if let Err(e) = disk.sync_all() {
                    eprintln!("warning: sync failed: {e}");
                }
                if let Err(e) = disk.reread_partition_table() {
                    eprintln!("warning: partition table re-read failed: {e}");
                }
                drop(disk);
                println!("Image written: {}", target.display());

                // 5. Format conversion (VHD/VMDK/etc.)
                if let Some(fmt) = image_format {
                    match fmt {
                        ImageFormat::Vhd => {
                            println!("Finalizing VHD (appending footer)...");
                            if let Err(e) = finalize_vhd(target) {
                                eprintln!("error finalizing VHD: {e}");
                                std::process::exit(1);
                            }
                            println!("VHD image ready: {}", target.display());
                        }
                        ImageFormat::Vmdk => {
                            println!("Finalizing VMDK (creating descriptor)...");
                            if let Err(e) = finalize_vmdk(target) {
                                eprintln!("error finalizing VMDK: {e}");
                                std::process::exit(1);
                            }
                            let stem =
                                target.file_stem().unwrap_or_default().to_string_lossy();
                            let dir = target.parent().unwrap_or(Path::new("."));
                            println!(
                                "VMDK image ready: {}",
                                dir.join(format!("{stem}.vmdk")).display()
                            );
                        }
                        ImageFormat::Qcow2 | ImageFormat::Vhdx => {
                            if has_qemu_img() {
                                let fmt_name = if fmt == ImageFormat::Qcow2 {
                                    "qcow2"
                                } else {
                                    "vhdx"
                                };
                                println!("Converting to {fmt_name} via qemu-img...");
                                if let Err(e) =
                                    convert_raw_to_format(target, target, fmt)
                                {
                                    eprintln!("error converting: {e}");
                                    std::process::exit(1);
                                }
                                println!("Image ready: {}", target.display());
                            }
                        }
                        ImageFormat::Raw => {}
                    }
                }
            }
        }
        WriteMode::MultiBootInit => {
            println!("\nMulti-boot initialization mode.");
            println!("Use 'avvio multiboot setup' to configure a multi-boot drive.");
        }
    }
}

fn cmd_info(path: &PathBuf, json: bool) {
    let info = match parse_iso(path) {
        Ok(i) => i,
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"error": e.to_string()}));
            } else {
                eprintln!("error: {e}");
            }
            std::process::exit(1);
        }
    };

    if json {
        println!("{}", serde_json::to_string_pretty(&info).unwrap());
        return;
    }

    println!("ISO: {}", path.display());
    println!("Volume ID: {}", info.volume_id);
    if !info.system_id.is_empty() {
        println!("System ID: {}", info.system_id);
    }
    println!(
        "Volume size: {:.1} MB ({} bytes)",
        info.volume_size as f64 / (1024.0 * 1024.0),
        info.volume_size
    );
    println!("Bootable: {}", if info.is_bootable { "yes" } else { "no" });
    println!("Hybrid (dd-writable): {}", if info.is_hybrid { "yes" } else { "no" });
    println!("EFI bootloaders: {}", if info.has_efi { "yes" } else { "no" });
    println!("Boot type: {}", match info.boot_type {
        BootType::None => "none",
        BootType::BiosOnly => "BIOS only",
        BootType::UefiOnly => "UEFI only",
        BootType::BiosAndUefi => "BIOS + UEFI",
    });
    println!("Has 4GB+ file: {}", if info.has_4gb_file { "yes" } else { "no" });

    match &info.os_detect {
        OsDetect::Windows { version, is_win11 } => {
            print!("Detected OS: Windows");
            if let Some(v) = version {
                print!(" {v}");
            }
            if *is_win11 {
                print!(" (Win11 bypass eligible)");
            }
            println!();
        }
        OsDetect::Linux { distro } => {
            print!("Detected OS: Linux");
            if let Some(d) = distro {
                print!(" ({d})");
            }
            println!();
        }
        OsDetect::Unknown => {
            println!("Detected OS: unknown");
        }
    }

    if let Some(ref wim) = info.install_wim_path {
        println!(
            "Install image: {} ({:.1} MB)",
            wim,
            info.install_wim_size as f64 / (1024.0 * 1024.0)
        );
    }

    println!("\nFiles ({} total):", info.files.len());
    let max_show = 30;
    for (i, f) in info.files.iter().enumerate() {
        if i >= max_show {
            println!("  ... and {} more", info.files.len() - max_show);
            break;
        }
        if f.is_directory {
            println!("  {} [dir]", f.path);
        } else {
            println!("  {} ({} bytes)", f.path, f.size);
        }
    }
}

fn cmd_layout(path: &PathBuf, scheme_str: &str, drive_size_gb: u64, json: bool) {
    let scheme = match scheme_str.to_ascii_lowercase().as_str() {
        "gpt" => PartitionScheme::Gpt,
        "mbr" => PartitionScheme::Mbr,
        other => {
            if json {
                println!("{}", serde_json::json!({"error": format!("unknown partition scheme '{other}'")}));
            } else {
                eprintln!("error: unknown partition scheme '{other}' (expected 'gpt' or 'mbr')");
            }
            std::process::exit(1);
        }
    };

    let info = match parse_iso(path) {
        Ok(i) => i,
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"error": e.to_string()}));
            } else {
                eprintln!("error: {e}");
            }
            std::process::exit(1);
        }
    };

    let drive_size = drive_size_gb * 1024 * 1024 * 1024;
    let plan = match plan_partitions(&info, scheme, drive_size) {
        Ok(p) => p,
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"error": e.to_string()}));
            } else {
                eprintln!("error: {e}");
            }
            std::process::exit(1);
        }
    };

    if json {
        println!("{}", serde_json::to_string_pretty(&plan).unwrap());
        return;
    }

    println!("ISO: {}", path.display());
    println!("Partition scheme: {}", plan.scheme);
    println!("Write mode: {}", plan.write_mode);
    println!("Alignment: {} MB", plan.alignment / (1024 * 1024));
    if plan.needs_wim_split {
        println!("WIM split: required (install.wim > 4 GB on FAT32)");
    }

    println!("\nPartition layout:");
    for (i, p) in plan.partitions.iter().enumerate() {
        println!(
            "  #{} \"{}\" — {} {} [{}]{}",
            i,
            p.label,
            p.filesystem,
            p.size,
            p.partition_type,
            if p.bootable { " (boot)" } else { "" }
        );
    }
}

fn cmd_download(
    edition_name: &str,
    lang: &str,
    arch_str: &str,
    output_dir: &Path,
    list_languages: bool,
    list_editions: bool,
    distro: Option<&str>,
    version: Option<&str>,
    list_distros_flag: bool,
) {
    if list_distros_flag {
        println!("Available Linux distributions:");
        for d in list_distros() {
            let versions: Vec<&str> = d.versions.iter().map(|v| v.version).collect();
            println!("  {} ({}) — {}", d.name, d.id, versions.join(", "));
        }
        return;
    }

    if let Some(distro_name) = distro {
        cmd_download_linux(distro_name, version, arch_str, output_dir);
        return;
    }

    if list_editions {
        println!("Available editions:");
        println!();
        println!("Windows:");
        for ed in EDITIONS {
            let archs: Vec<&str> = ed.product_edition_ids.iter().map(|(a, _)| *a).collect();
            println!("  {} ({})", ed.name, archs.join(", "));
        }
        println!();
        println!("Linux (use --distro <name>):");
        for d in list_distros() {
            println!("  {} (--distro {})", d.name, d.id);
        }
        return;
    }

    let arch: Arch = match arch_str.parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    let edition = match find_edition(edition_name) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    let mut session = match DownloadSession::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error creating download session: {e}");
            std::process::exit(1);
        }
    };

    if list_languages {
        eprintln!("Fetching available languages for {} ({arch})...", edition.name);
        match session.list_languages(edition, arch) {
            Ok(langs) => {
                println!("Available languages:");
                for l in &langs {
                    println!("  {} — {}", l.language, l.localized_name);
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    eprintln!(
        "Resolving download URL for {} ({arch}, {lang})...",
        edition.name
    );
    let link = match session.get_download_url(edition, arch, lang) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    let out_path = output_dir.join(&link.file_name);
    println!("File: {}", link.file_name);
    if let Some(size) = link.size {
        println!("Size: {:.1} GB", size as f64 / (1024.0 * 1024.0 * 1024.0));
    }
    if let Some(ref hash) = link.sha256 {
        println!("SHA-256: {hash}");
    }
    println!("Downloading to: {}", out_path.display());

    match download_iso(&link.uri, &out_path, &mut |written, total| {
        if total > 0 {
            let pct = (written as f64 / total as f64 * 100.0) as u64;
            eprint!(
                "\r  {pct}% ({:.1} MB / {:.1} MB)",
                written as f64 / (1024.0 * 1024.0),
                total as f64 / (1024.0 * 1024.0),
            );
        } else {
            eprint!("\r  {:.1} MB downloaded", written as f64 / (1024.0 * 1024.0));
        }
    }) {
        Ok(()) => {
            eprintln!();
            println!("Download complete: {}", out_path.display());
        }
        Err(e) => {
            eprintln!("\nerror: {e}");
            std::process::exit(1);
        }
    }

    if let Some(ref expected_hash) = link.sha256 {
        eprintln!("Verifying SHA-256...");
        let file = match std::fs::File::open(&out_path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("error opening downloaded file: {e}");
                std::process::exit(1);
            }
        };
        let mut reader = std::io::BufReader::with_capacity(1024 * 1024, file);
        let mut hasher = avvio_simd::Sha256::new();
        loop {
            use std::io::Read;
            let mut buf = [0u8; 256 * 1024];
            let n = match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) => {
                    eprintln!("error reading file: {e}");
                    std::process::exit(1);
                }
            };
            hasher.update(&buf[..n]);
        }
        let digest = hasher.finalize();
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        if hex.eq_ignore_ascii_case(expected_hash) {
            println!("SHA-256 OK: {hex}");
        } else {
            println!("SHA-256 MISMATCH!");
            println!("  expected: {}", expected_hash.to_ascii_lowercase());
            println!("  actual:   {hex}");
            std::process::exit(1);
        }
    }
}

fn cmd_download_linux(distro_name: &str, version: Option<&str>, arch_str: &str, output_dir: &Path) {
    let resolved = match resolve_download(distro_name, version, arch_str) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            eprintln!();
            eprintln!("Available distros (use --list-distros to see all):");
            for d in list_distros().iter().take(5) {
                eprintln!("  --distro {}", d.id);
            }
            std::process::exit(1);
        }
    };

    let out_path = output_dir.join(&resolved.filename);
    println!("{} {} ({})", resolved.distro, resolved.version, resolved.arch);
    println!("URL: {}", resolved.url);
    println!("File: {}", resolved.filename);
    if let Some(ref hash) = resolved.sha256 {
        println!("SHA-256: {hash}");
    }
    println!("Downloading to: {}", out_path.display());

    match download_iso(&resolved.url, &out_path, &mut |written, total| {
        if total > 0 {
            let pct = (written as f64 / total as f64 * 100.0) as u64;
            eprint!(
                "\r  {pct}% ({:.1} MB / {:.1} MB)",
                written as f64 / (1024.0 * 1024.0),
                total as f64 / (1024.0 * 1024.0),
            );
        } else {
            eprint!("\r  {:.1} MB downloaded", written as f64 / (1024.0 * 1024.0));
        }
    }) {
        Ok(()) => {
            eprintln!();
            println!("Download complete: {}", out_path.display());
        }
        Err(e) => {
            eprintln!("\nerror: {e}");
            std::process::exit(1);
        }
    }

    if let Some(ref expected_hash) = resolved.sha256 {
        eprintln!("Verifying SHA-256...");
        match avvio_core::verify_download(&out_path, expected_hash) {
            Ok(true) => println!("SHA-256 OK"),
            Ok(false) => {
                eprintln!("SHA-256 MISMATCH!");
                std::process::exit(1);
            }
            Err(e) => {
                eprintln!("error verifying: {e}");
                std::process::exit(1);
            }
        }
    } else {
        eprintln!("No checksum available — fetching from mirror...");
        if let Some(distro) = find_distro(distro_name) {
            if let Some(ver) = distro.versions.first() {
                for dl in ver.urls {
                    if let Some(checksum_url) = dl.checksum_url {
                        match avvio_core::fetch_checksum(checksum_url, &resolved.filename) {
                            Ok(hash) => {
                                println!("Fetched SHA-256: {hash}");
                                match avvio_core::verify_download(&out_path, &hash) {
                                    Ok(true) => println!("SHA-256 OK"),
                                    Ok(false) => {
                                        eprintln!("SHA-256 MISMATCH!");
                                        std::process::exit(1);
                                    }
                                    Err(e) => eprintln!("warning: verification failed: {e}"),
                                }
                            }
                            Err(_) => eprintln!("Could not fetch checksum — skipping verification"),
                        }
                        break;
                    }
                }
            }
        }
    }
}

fn cmd_verify(path: &PathBuf, expected: &str) {
    let expected_lower = expected.to_ascii_lowercase();
    if expected_lower.len() != 64 || !expected_lower.chars().all(|c| c.is_ascii_hexdigit()) {
        eprintln!("error: expected a 64-character hex SHA-256 digest");
        std::process::exit(1);
    }

    let backend = avvio_simd::detect_backend();
    eprintln!(
        "Hashing {} (backend: {backend})...",
        path.display()
    );

    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    let file_size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut reader = std::io::BufReader::with_capacity(1024 * 1024, file);
    let mut hasher = avvio_simd::Sha256::new();
    let mut total_read: u64 = 0;
    let mut last_progress = 0u64;

    loop {
        use std::io::Read;
        let mut buf = [0u8; 256 * 1024];
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                eprintln!("error reading file: {e}");
                std::process::exit(1);
            }
        };
        hasher.update(&buf[..n]);
        total_read += n as u64;

        if file_size > 0 && total_read - last_progress >= 100 * 1024 * 1024 {
            let pct = (total_read as f64 / file_size as f64 * 100.0) as u64;
            eprint!("\r  {pct}% ({:.0} MB / {:.0} MB)",
                total_read as f64 / (1024.0 * 1024.0),
                file_size as f64 / (1024.0 * 1024.0),
            );
            last_progress = total_read;
        }
    }

    if file_size > 100 * 1024 * 1024 {
        eprintln!();
    }

    let digest = hasher.finalize();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();

    if hex == expected_lower {
        println!("OK: {hex}");
    } else {
        println!("MISMATCH!");
        println!("  expected: {expected_lower}");
        println!("  actual:   {hex}");
        std::process::exit(1);
    }
}

fn detect_cpu_features() -> Vec<(&'static str, bool)> {
    let mut feats = Vec::new();
    #[cfg(target_arch = "x86_64")]
    {
        feats.push(("SSE4.1", is_x86_feature_detected!("sse4.1")));
        feats.push(("SSE4.2", is_x86_feature_detected!("sse4.2")));
        feats.push(("AVX2", is_x86_feature_detected!("avx2")));
        feats.push(("AVX-512F", is_x86_feature_detected!("avx512f")));
        feats.push(("SHA-NI", is_x86_feature_detected!("sha")));
        feats.push(("AES-NI", is_x86_feature_detected!("aes")));
        feats.push(("BMI2", is_x86_feature_detected!("bmi2")));
    }
    #[cfg(target_arch = "aarch64")]
    {
        feats.push(("NEON", true));
        feats.push(("SHA2", std::arch::is_aarch64_feature_detected!("sha2")));
        feats.push(("AES", std::arch::is_aarch64_feature_detected!("aes")));
        feats.push(("CRC32", std::arch::is_aarch64_feature_detected!("crc")));
    }
    feats
}

fn cmd_benchmark(size_mb: u64, json: bool) {
    let size = size_mb as usize * 1024 * 1024;
    let data: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();

    let best_hash = avvio_simd::detect_backend();
    let best_copy = avvio_simd::copy::detect_copy_backend();
    let cpu_features = detect_cpu_features();

    // ── SHA-256 benchmarks ─────────────────────────────────────────
    #[allow(dead_code)]
    struct HashResult {
        name: String,
        ms: f64,
        mbps: f64,
        digest: [u8; 32],
        available: bool,
    }

    let mut hash_results: Vec<HashResult> = Vec::new();

    // Scalar (always available)
    let (ms, digest) = time_hash(|| avvio_simd::scalar::sha256(&data));
    hash_results.push(HashResult {
        name: "scalar".into(),
        ms,
        mbps: size_mb as f64 / (ms / 1000.0),
        digest,
        available: true,
    });
    let scalar_ms = ms;
    let scalar_digest = digest;

    #[cfg(target_arch = "x86_64")]
    {
        if avvio_simd::avx2_sha::is_available() {
            let (ms, digest) = time_hash(|| avvio_simd::avx2_sha::sha256(&data));
            assert_eq!(digest, scalar_digest, "AVX2 hash mismatch");
            hash_results.push(HashResult {
                name: "AVX2".into(), ms,
                mbps: size_mb as f64 / (ms / 1000.0), digest, available: true,
            });
        } else {
            hash_results.push(HashResult {
                name: "AVX2".into(), ms: 0.0, mbps: 0.0, digest: [0; 32], available: false,
            });
        }

        if avvio_simd::avx512::is_available() {
            let (ms, digest) = time_hash(|| avvio_simd::avx512::sha256(&data));
            assert_eq!(digest, scalar_digest, "AVX-512 hash mismatch");
            hash_results.push(HashResult {
                name: "AVX-512".into(), ms,
                mbps: size_mb as f64 / (ms / 1000.0), digest, available: true,
            });
        } else {
            hash_results.push(HashResult {
                name: "AVX-512".into(), ms: 0.0, mbps: 0.0, digest: [0; 32], available: false,
            });
        }

        if avvio_simd::avx2::is_available() {
            let (ms, digest) = time_hash(|| avvio_simd::avx2::sha256(&data));
            assert_eq!(digest, scalar_digest, "SHA-NI hash mismatch");
            hash_results.push(HashResult {
                name: "SHA-NI".into(), ms,
                mbps: size_mb as f64 / (ms / 1000.0), digest, available: true,
            });
        } else {
            hash_results.push(HashResult {
                name: "SHA-NI".into(), ms: 0.0, mbps: 0.0, digest: [0; 32], available: false,
            });
        }
    }

    #[cfg(target_arch = "aarch64")]
    {
        if avvio_simd::neon::is_available() {
            let (ms, digest) = time_hash(|| avvio_simd::neon::sha256(&data));
            assert_eq!(digest, scalar_digest, "NEON hash mismatch");
            hash_results.push(HashResult {
                name: "NEON SHA2".into(), ms,
                mbps: size_mb as f64 / (ms / 1000.0), digest, available: true,
            });
        } else {
            hash_results.push(HashResult {
                name: "NEON SHA2".into(), ms: 0.0, mbps: 0.0, digest: [0; 32], available: false,
            });
        }
    }

    // ── Block copy benchmarks ──────────────────────────────────────
    struct CopyResult {
        name: String,
        ms: f64,
        mbps: f64,
        available: bool,
    }

    let mut copy_results: Vec<CopyResult> = Vec::new();

    // Scalar memcpy
    let mut dst = vec![0u8; size];
    let ms = time_copy(|| dst[..size].copy_from_slice(&data));
    copy_results.push(CopyResult {
        name: "memcpy".into(), ms,
        mbps: size_mb as f64 / (ms / 1000.0), available: true,
    });
    let scalar_copy_ms = ms;

    // SIMD fast_copy (dispatched)
    let ms = time_copy(|| avvio_simd::copy::fast_copy(&data, &mut dst));
    copy_results.push(CopyResult {
        name: format!("{best_copy}"), ms,
        mbps: size_mb as f64 / (ms / 1000.0), available: true,
    });

    // ── Output ─────────────────────────────────────────────────────
    if json {
        print!("{{");
        print!("\"size_mb\":{size_mb},");
        print!("\"arch\":\"{}\",", std::env::consts::ARCH);
        print!("\"best_hash_backend\":\"{best_hash}\",");
        print!("\"best_copy_backend\":\"{best_copy}\",");
        print!("\"cpu_features\":{{");
        for (i, (name, available)) in cpu_features.iter().enumerate() {
            if i > 0 { print!(","); }
            print!("\"{name}\":{available}");
        }
        print!("}},");
        print!("\"sha256_digest\":\"{}\",", hex(&scalar_digest));
        print!("\"sha256\":[");
        for (i, r) in hash_results.iter().enumerate() {
            if i > 0 { print!(","); }
            print!("{{\"name\":\"{}\",\"available\":{},\"ms\":{:.1},\"mbps\":{:.1},\"speedup\":{:.2}}}",
                r.name, r.available,
                if r.available { r.ms } else { 0.0 },
                if r.available { r.mbps } else { 0.0 },
                if r.available && r.ms > 0.0 { scalar_ms / r.ms } else { 0.0 },
            );
        }
        print!("],\"block_copy\":[");
        for (i, r) in copy_results.iter().enumerate() {
            if i > 0 { print!(","); }
            print!("{{\"name\":\"{}\",\"available\":{},\"ms\":{:.1},\"mbps\":{:.1},\"speedup\":{:.2}}}",
                r.name, r.available,
                if r.available { r.ms } else { 0.0 },
                if r.available { r.mbps } else { 0.0 },
                if r.available && r.ms > 0.0 { scalar_copy_ms / r.ms } else { 0.0 },
            );
        }
        println!("]}}");
        return;
    }

    println!("avvio hardware acceleration benchmark");
    println!("=====================================");
    println!("  arch:         {}", std::env::consts::ARCH);
    println!("  data size:    {size_mb} MB");
    println!("  hash backend: {best_hash} (auto-detected best)");
    println!("  copy backend: {best_copy} (auto-detected best)");
    println!();

    println!("CPU features");
    println!("────────────");
    for (name, available) in &cpu_features {
        let mark = if *available { "+" } else { "-" };
        println!("  {mark} {name}");
    }
    println!();

    println!("SHA-256 hashing");
    println!("───────────────");
    for r in &hash_results {
        if r.available {
            let speedup = scalar_ms / r.ms;
            let marker = if r.name == best_hash.to_string() { " <-- active" } else { "" };
            println!(
                "  {:<12} {:>8.1} ms  {:>8.1} MB/s  {:>5.2}x{marker}",
                r.name, r.ms, r.mbps, speedup,
            );
        } else {
            println!("  {:<12} not available on this CPU", r.name);
        }
    }
    println!("  digest: {}", hex(&scalar_digest));
    println!();

    println!("Block copy");
    println!("──────────");
    println!("  (non-temporal stores bypass CPU cache — benefits appear on USB/disk writes)");
    for r in &copy_results {
        let speedup = scalar_copy_ms / r.ms;
        let marker = if r.name == best_copy.to_string() { " <-- active" } else { "" };
        println!(
            "  {:<24} {:>8.1} ms  {:>8.1} MB/s  {:>5.2}x{marker}",
            r.name, r.ms, r.mbps, speedup,
        );
    }
    println!();

    let best_hash_result = hash_results.iter().filter(|r| r.available).min_by(|a, b| a.ms.partial_cmp(&b.ms).unwrap());
    let best_copy_result = copy_results.iter().min_by(|a, b| a.ms.partial_cmp(&b.ms).unwrap());
    if let (Some(bh), Some(bc)) = (best_hash_result, best_copy_result) {
        let hash_speedup = scalar_ms / bh.ms;
        let copy_speedup = scalar_copy_ms / bc.ms;
        println!("Summary");
        println!("───────");
        println!("  hash:  {:.2}x faster than scalar ({} at {:.1} MB/s)", hash_speedup, bh.name, bh.mbps);
        println!("  copy:  {:.2}x faster than memcpy ({} at {:.1} MB/s)", copy_speedup, bc.name, bc.mbps);
    }
}

fn time_hash(f: impl Fn() -> [u8; 32]) -> (f64, [u8; 32]) {
    let _ = f();
    let iterations = 5;
    let start = std::time::Instant::now();
    let mut hash = [0u8; 32];
    for _ in 0..iterations {
        hash = f();
    }
    let elapsed = start.elapsed();
    (elapsed.as_secs_f64() * 1000.0 / iterations as f64, hash)
}

fn time_copy(mut f: impl FnMut()) -> f64 {
    f();
    let iterations = 5;
    let start = std::time::Instant::now();
    for _ in 0..iterations {
        f();
    }
    start.elapsed().as_secs_f64() * 1000.0 / iterations as f64
}

fn hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Deterministic UUID generator for reproducible image files.
fn deterministic_guid(seed: u32) -> [u8; 16] {
    let mut g = [0u8; 16];
    let mut v = seed.wrapping_add(0xABCD_1234);
    for b in g.iter_mut() {
        v = v.wrapping_mul(1_103_515_245).wrapping_add(12345);
        *b = (v >> 16) as u8;
    }
    g[6] = (g[6] & 0x0F) | 0x40; // version 4
    g[8] = (g[8] & 0x3F) | 0x80; // variant 1
    g
}

fn cmd_multiboot(action: MultibootAction) {
    match action {
        MultibootAction::Layout {
            iso_dir,
            scheme,
            json,
        } => {
            let scheme = match scheme.to_ascii_lowercase().as_str() {
                "gpt" => PartitionScheme::Gpt,
                "mbr" => PartitionScheme::Mbr,
                other => {
                    eprintln!("error: unknown scheme '{other}'");
                    std::process::exit(1);
                }
            };

            let isos = match scan_iso_directory(&iso_dir) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("error scanning ISO directory: {e}");
                    std::process::exit(1);
                }
            };

            if isos.is_empty() {
                eprintln!("No ISO or IMG files found in {}", iso_dir.display());
                std::process::exit(1);
            }

            let plan = match plan_multiboot(scheme, &isos) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            };

            if json {
                println!("{}", serde_json::to_string_pretty(&plan).unwrap());
                return;
            }

            println!("Multi-boot layout:");
            println!("  ISOs: {} files ({:.1} GB total)",
                isos.len(),
                total_iso_size(&isos) as f64 / (1024.0 * 1024.0 * 1024.0),
            );
            println!("  Minimum drive: {:.1} GB",
                minimum_drive_size(&isos, scheme) as f64 / (1024.0 * 1024.0 * 1024.0),
            );
            println!("\n  Partition layout:");
            for (i, p) in plan.partition_plan.partitions.iter().enumerate() {
                println!(
                    "    #{} \"{}\" — {} {} [{}]{}",
                    i, p.label, p.filesystem, p.size, p.partition_type,
                    if p.bootable { " (boot)" } else { "" }
                );
            }
            println!("\n  ISO entries:");
            for iso in &isos {
                println!(
                    "    {} — {} ({:.1} GB)",
                    iso.label,
                    iso.filename,
                    iso.size as f64 / (1024.0 * 1024.0 * 1024.0),
                );
            }
        }
        MultibootAction::Config { iso_dir, output } => {
            let isos = match scan_iso_directory(&iso_dir) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            };

            if isos.is_empty() {
                eprintln!("No ISO files found in {}", iso_dir.display());
                std::process::exit(1);
            }

            let config = generate_grub_config_loopback(&isos);

            if let Some(out_path) = output {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent).ok();
                }
                match std::fs::write(&out_path, &config) {
                    Ok(()) => println!("Wrote GRUB config to {}", out_path.display()),
                    Err(e) => {
                        eprintln!("error writing config: {e}");
                        std::process::exit(1);
                    }
                }
            } else {
                print!("{config}");
            }
        }
        MultibootAction::Setup { boot_dir, iso_dir } => {
            let isos = match scan_iso_directory(&iso_dir) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            };

            if isos.is_empty() {
                eprintln!("No ISO files found in {}", iso_dir.display());
                std::process::exit(1);
            }

            println!("Setting up multi-boot structure at {}...", boot_dir.display());
            match setup_boot_partition(&boot_dir, &isos) {
                Ok(actions) => {
                    for action in &actions {
                        println!("  {action}");
                    }
                    println!("Done. Copy your ISOs to {}/isos/", boot_dir.display());
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}

fn cmd_safety(device_path: &PathBuf, iso_path: Option<&Path>, json: bool) {
    let devices = match list_removable_devices() {
        Ok(d) => d,
        Err(_) => vec![],
    };

    let device_str = device_path.to_string_lossy().to_string();
    let device = devices
        .iter()
        .find(|d| d.path == device_str || d.name == device_str)
        .cloned()
        .unwrap_or_else(|| {
            avvio_platform::BlockDevice {
                path: device_str.clone(),
                name: device_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                size: 0,
                removable: false,
                model: "Unknown".to_string(),
                vendor: "Unknown".to_string(),
                sector_size: 512,
                read_only: false,
            }
        });

    let iso_size = iso_path
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(0);

    let risk = assess_drive(&device, iso_size);

    if json {
        println!("{}", serde_json::to_string_pretty(&risk).unwrap());
        return;
    }

    println!("Drive safety assessment: {}", device.path);
    println!("  Device: {} {} ({:.1} GB)",
        device.vendor.trim(),
        device.model.trim(),
        device.size as f64 / (1024.0 * 1024.0 * 1024.0),
    );
    println!("  Removable: {}", if device.removable { "yes" } else { "no" });

    if risk.warnings.is_empty() {
        println!("  Risk: SAFE — no issues detected");
    } else {
        let report = format_risk_report(&risk);
        println!("\n{report}");
    }
}

fn cmd_test_boot(
    image_path: &Path,
    mode: &str,
    memory: u64,
    timeout_secs: u64,
    auto_boot_key: bool,
    boot_key_delay: Option<u64>,
    ovmf_code: Option<PathBuf>,
    ovmf_vars: Option<PathBuf>,
    qemu_bin: Option<PathBuf>,
) {
    use std::process::{Command, Stdio};

    let ext = image_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let is_iso = ext == "iso";
    let is_uefi = mode == "uefi";

    let qemu = qemu_bin.unwrap_or_else(|| {
        for name in &["qemu-kvm", "/usr/libexec/qemu-kvm", "qemu-system-x86_64"] {
            if Command::new("which").arg(name).output().map(|o| o.status.success()).unwrap_or(false) {
                return PathBuf::from(name);
            }
        }
        PathBuf::from("qemu-system-x86_64")
    });

    let drive_format = match ext.as_str() {
        "vhd" => "vpc",
        "qcow2" => "qcow2",
        "vmdk" => "vmdk",
        "vhdx" => "qcow2",
        _ => "raw",
    };

    let ovmf_search_dirs = [
        "/usr/share/edk2/ovmf",
        "/usr/share/OVMF",
        "/usr/share/ovmf",
        "/opt/homebrew/share/qemu",
    ];

    println!("avvio test-boot");
    println!("===============");
    println!("  image:    {}", image_path.display());
    println!("  mode:     {mode}");
    println!("  memory:   {memory} MB");
    println!("  timeout:  {timeout_secs}s");
    println!("  auto-key: {auto_boot_key}");
    println!();

    let mut args: Vec<String> = vec![
        "-m".into(), memory.to_string(),
        "-smp".into(), "2".into(),
        "-display".into(), "none".into(),
        "-serial".into(), "mon:stdio".into(),
    ];

    if cfg!(target_os = "linux") {
        args.extend(["-cpu".into(), "host".into(), "-enable-kvm".into()]);
    }

    if is_uefi {
        let code = ovmf_code.unwrap_or_else(|| {
            for dir in &ovmf_search_dirs {
                let p = PathBuf::from(dir).join("OVMF_CODE.fd");
                if p.exists() { return p; }
            }
            eprintln!("error: OVMF_CODE.fd not found. Install edk2-ovmf or pass --ovmf-code.");
            std::process::exit(1);
        });

        let vars_template = ovmf_vars.unwrap_or_else(|| {
            for dir in &ovmf_search_dirs {
                let p = PathBuf::from(dir).join("OVMF_VARS.fd");
                if p.exists() { return p; }
            }
            eprintln!("error: OVMF_VARS.fd not found. Install edk2-ovmf or pass --ovmf-vars.");
            std::process::exit(1);
        });

        let vars_copy = std::env::temp_dir().join("avvio-test-boot-ovmf-vars.fd");
        std::fs::copy(&vars_template, &vars_copy).expect("failed to copy OVMF_VARS.fd");

        println!("  OVMF:     {}", code.display());

        args.extend([
            "-drive".into(), format!("if=pflash,format=raw,readonly=on,file={}", code.display()),
            "-drive".into(), format!("if=pflash,format=raw,file={}", vars_copy.display()),
        ]);
    }

    if is_iso {
        args.extend(["-cdrom".into(), image_path.display().to_string(), "-boot".into(), "d".into()]);
    } else {
        args.extend([
            "-drive".into(),
            format!("file={},format={},if=virtio", image_path.display(), drive_format),
            "-boot".into(), "c".into(),
        ]);
    }

    let monitor_sock = std::env::temp_dir().join("avvio-test-boot-monitor.sock");
    let _ = std::fs::remove_file(&monitor_sock);

    if auto_boot_key {
        args.extend([
            "-chardev".into(),
            format!("socket,id=mon0,path={},server=on,wait=off", monitor_sock.display()),
            "-mon".into(), "chardev=mon0,mode=readline".into(),
        ]);
    }

    println!("  qemu:     {} ...", qemu.display());
    println!();

    // Run QEMU via shell wrapper with timeout to capture all output cleanly
    let output_file = std::env::temp_dir().join("avvio-test-boot-output.log");
    let _ = std::fs::remove_file(&output_file);

    let mut shell_cmd = format!(
        "timeout {} {} {}",
        timeout_secs,
        qemu.display(),
        args.iter().map(|a| {
            if a.contains(' ') || a.contains(',') || a.contains('=') {
                format!("'{a}'")
            } else {
                a.clone()
            }
        }).collect::<Vec<_>>().join(" "),
    );

    if auto_boot_key {
        let sock = monitor_sock.display();
        let delay = boot_key_delay.unwrap_or(3);
        shell_cmd = format!(
            "( sleep {delay}; for i in $(seq 1 20); do \
               echo 'sendkey ret' | nc -U -w 1 {sock} 2>/dev/null; \
               sleep 0.5; \
             done ) >/dev/null 2>&1 & {shell_cmd}",
        );
    }

    shell_cmd = format!("{shell_cmd} > {} 2>&1", output_file.display());

    let status = Command::new("sh")
        .arg("-c")
        .arg(&shell_cmd)
        .stdin(Stdio::null())
        .status()
        .unwrap_or_else(|e| {
            eprintln!("error: failed to start QEMU: {e}");
            std::process::exit(1);
        });

    let raw_output = std::fs::read(&output_file).unwrap_or_default();
    let _ = std::fs::remove_file(&output_file);
    let _ = std::fs::remove_file(&monitor_sock);
    let _ = std::fs::remove_file(std::env::temp_dir().join("avvio-test-boot-ovmf-vars.fd"));

    // Strip VT100/ANSI escape sequences, then extract printable text
    let raw_str = String::from_utf8_lossy(&raw_output);
    let mut output = String::with_capacity(raw_str.len());
    let mut chars = raw_str.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // Skip ESC [ ... (letter) sequences
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(&nc) = chars.peek() {
                    chars.next();
                    if nc.is_ascii_alphabetic() || nc == 'H' || nc == 'J' || nc == 'K'
                        || nc == 'h' || nc == 'l' || nc == 'm' || nc == 't' {
                        break;
                    }
                }
            }
        } else if c == '\x01' || c == '\x08' || c == '\x0d' {
            // Skip control chars (Ctrl-A, backspace, CR) but keep newlines
        } else if c == '\n' || (c.is_ascii_graphic() || c == ' ') {
            output.push(c);
        }
    }

    let mut boot_success = false;
    let mut saw_press_key = false;
    let mut saw_grub = false;
    let mut saw_windows_boot = false;

    let keywords = [
        "BdsDxe:", "GRUB", "Boot Manager", "Windows", "AlmaLinux",
        "Proxmox", "loading Boot", "starting Boot", "Press any key",
        "Install", "Setup", "Live", "boot from",
    ];

    let mut printed = 0;
    let mut seen = std::collections::HashSet::new();
    for fragment in output.split('\n') {
        let clean = fragment.trim();
        if clean.len() < 5 { continue; }
        // Skip QEMU monitor noise
        if clean.starts_with("(qemu)") || clean.contains("sendkey") || clean.contains("QEMU 10") { continue; }
        if !keywords.iter().any(|kw| clean.contains(kw)) { continue; }

        // Extract just the meaningful part (first occurrence of keyword context)
        let display = if clean.len() > 120 {
            // Find the keyword and show surrounding context
            let mut best_start = 0;
            for kw in &keywords {
                if let Some(pos) = clean.find(kw) {
                    best_start = pos.saturating_sub(10);
                    break;
                }
            }
            &clean[best_start..clean.len().min(best_start + 100)]
        } else {
            clean
        };

        if clean.contains("Press any key to boot from CD or DVD") { saw_press_key = true; }
        if clean.contains("GRUB") { saw_grub = true; }
        if clean.contains("Boot Manager") || clean.contains("Windows Boot") { saw_windows_boot = true; }
        if clean.contains("BdsDxe:") || clean.contains("GRUB") || clean.contains("Boot Manager")
            || clean.contains("AlmaLinux") || clean.contains("Proxmox") || clean.contains("Live")
            || clean.contains("Install") || clean.contains("Setup")
        {
            boot_success = true;
        }
        // Dedup similar lines
        let key = display.chars().take(60).collect::<String>();
        if seen.insert(key) && printed < 15 {
            println!("  [boot] {display}");
            printed += 1;
        }
    }

    let _ = status;

    println!();
    println!("Results");
    println!("───────");
    println!("  boot loader found: {}", if boot_success { "yes" } else { "no" });
    if saw_press_key {
        println!("  press-any-key:     {} ({})", "yes",
            if auto_boot_key { "auto-key sent" } else { "timed out — use --auto-boot-key" });
    }
    if saw_grub { println!("  GRUB menu:         yes"); }
    if saw_windows_boot { println!("  Windows Boot Mgr:  yes"); }
    println!("  verdict:           {}", if boot_success { "PASS" } else { "FAIL" });

    if !boot_success {
        std::process::exit(1);
    }
}

// ── MCP (Model Context Protocol) server ──────────────────────

fn cmd_mcp() {
    use std::io::{self, BufRead, Write as IoWrite};

    let stdin = io::stdin();
    let stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }

        let request: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let err = mcp_error(serde_json::Value::Null, -32700, &format!("Parse error: {e}"));
                let mut out = stdout.lock();
                let _ = serde_json::to_writer(&mut out, &err);
                let _ = writeln!(out);
                let _ = out.flush();
                continue;
            }
        };

        let id = request.get("id").cloned().unwrap_or(serde_json::Value::Null);
        let method = request.get("method").and_then(|m| m.as_str()).unwrap_or("");

        let response = match method {
            "initialize" => mcp_initialize(id),
            "tools/list" => mcp_tools_list(id),
            "tools/call" => mcp_tools_call(id, &request),
            "notifications/initialized" | "notifications/cancelled" => continue,
            _ => mcp_error(id, -32601, &format!("Method not found: {method}")),
        };

        let mut out = stdout.lock();
        let _ = serde_json::to_writer(&mut out, &response);
        let _ = writeln!(out);
        let _ = out.flush();
    }
}

fn mcp_error(id: serde_json::Value, code: i64, message: &str) -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

fn mcp_initialize(id: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": "avvio",
                "version": env!("CARGO_PKG_VERSION")
            }
        }
    })
}

fn mcp_tools_list(id: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "tools": [
                {
                    "name": "info",
                    "description": "Analyze an ISO or image file — returns type, OS detection, boot mode, hybrid status, and file count",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "path": { "type": "string", "description": "Path to ISO or image file" }
                        },
                        "required": ["path"]
                    }
                },
                {
                    "name": "layout",
                    "description": "Show partition layout for an ISO — read-only preview, no disk changes",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "path": { "type": "string", "description": "Path to ISO file" },
                            "scheme": { "type": "string", "enum": ["gpt", "mbr"], "default": "gpt", "description": "Partition scheme" },
                            "drive_size_gb": { "type": "integer", "default": 16, "description": "Assumed drive size in GB" }
                        },
                        "required": ["path"]
                    }
                },
                {
                    "name": "devices",
                    "description": "List removable USB devices connected to this system",
                    "inputSchema": {
                        "type": "object",
                        "properties": {}
                    }
                },
                {
                    "name": "verify",
                    "description": "Verify an ISO's SHA-256 checksum using SIMD-accelerated hashing",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "path": { "type": "string", "description": "Path to ISO file" },
                            "sha256": { "type": "string", "description": "Expected SHA-256 hex digest" }
                        },
                        "required": ["path", "sha256"]
                    }
                },
                {
                    "name": "benchmark",
                    "description": "Run SHA-256 and block-copy benchmarks across all SIMD backends",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "size_mb": { "type": "integer", "default": 100, "description": "Data size in MB" }
                        }
                    }
                },
                {
                    "name": "safety",
                    "description": "Assess drive safety before writing — returns risk level (Safe/Caution/Dangerous)",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "device": { "type": "string", "description": "Target device path (e.g. /dev/sdb)" },
                            "iso": { "type": "string", "description": "Optional ISO path for size comparison" }
                        },
                        "required": ["device"]
                    }
                },
                {
                    "name": "list-distros",
                    "description": "List available Linux distributions for download with version and architecture info",
                    "inputSchema": {
                        "type": "object",
                        "properties": {}
                    }
                },
                {
                    "name": "resolve-download",
                    "description": "Resolve a download URL for a Linux distribution ISO",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "distro": { "type": "string", "description": "Distribution ID (ubuntu, debian, fedora, arch, alpine, mint, raspios)" },
                            "version": { "type": "string", "description": "Specific version (optional — defaults to latest)" },
                            "arch": { "type": "string", "description": "Architecture (amd64, arm64)", "default": "amd64" }
                        },
                        "required": ["distro"]
                    }
                }
            ]
        }
    })
}

fn mcp_tools_call(id: serde_json::Value, request: &serde_json::Value) -> serde_json::Value {
    let params = request.get("params").cloned().unwrap_or(serde_json::json!({}));
    let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(serde_json::json!({}));

    let result = match tool_name {
        "info" => mcp_tool_info(&args),
        "layout" => mcp_tool_layout(&args),
        "devices" => mcp_tool_devices(),
        "verify" => mcp_tool_verify(&args),
        "benchmark" => mcp_tool_benchmark(&args),
        "safety" => mcp_tool_safety(&args),
        "list-distros" => mcp_tool_list_distros(),
        "resolve-download" => mcp_tool_resolve_download(&args),
        _ => Err(format!("Unknown tool: {tool_name}")),
    };

    match result {
        Ok(content) => serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "content": [{ "type": "text", "text": content }]
            }
        }),
        Err(e) => serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "content": [{ "type": "text", "text": e }],
                "isError": true
            }
        }),
    }
}

fn mcp_tool_info(args: &serde_json::Value) -> Result<String, String> {
    let path = args.get("path").and_then(|p| p.as_str())
        .ok_or("Missing required argument: path")?;
    let path = Path::new(path);

    let parsed = parse_iso(path).map_err(|e| format!("Failed to parse ISO: {e}"))?;
    let total_bytes: u64 = parsed.files.iter().map(|f| f.size).sum();

    let info = serde_json::json!({
        "volume_id": parsed.volume_id.trim(),
        "is_hybrid": parsed.is_hybrid,
        "boot_type": format!("{:?}", parsed.boot_type),
        "efi_arch": parsed.efi_arch.as_ref().map(|a| format!("{a:?}")),
        "os_detect": format!("{:?}", parsed.os_detect),
        "total_files": parsed.files.len(),
        "total_size_bytes": total_bytes,
    });

    serde_json::to_string_pretty(&info).map_err(|e| format!("JSON error: {e}"))
}

fn mcp_tool_layout(args: &serde_json::Value) -> Result<String, String> {
    let path = args.get("path").and_then(|p| p.as_str())
        .ok_or("Missing required argument: path")?;
    let scheme_str = args.get("scheme").and_then(|s| s.as_str()).unwrap_or("gpt");
    let drive_size_gb = args.get("drive_size_gb").and_then(|d| d.as_u64()).unwrap_or(16);
    let path = Path::new(path);

    let scheme = match scheme_str {
        "mbr" => PartitionScheme::Mbr,
        _ => PartitionScheme::Gpt,
    };

    let parsed = parse_iso(path).map_err(|e| format!("Failed to parse ISO: {e}"))?;
    let drive_bytes = drive_size_gb * 1_073_741_824;
    let plan = plan_partitions(&parsed, scheme, drive_bytes)
        .map_err(|e| format!("Failed to plan partitions: {e}"))?;

    let parts_json: Vec<serde_json::Value> = plan.partitions.iter().enumerate().map(|(i, p)| {
        serde_json::json!({
            "index": i,
            "label": p.label,
            "filesystem": format!("{:?}", p.filesystem),
            "size": format!("{:?}", p.size),
            "partition_type": format!("{:?}", p.partition_type),
            "bootable": p.bootable,
        })
    }).collect();

    let layout = serde_json::json!({
        "scheme": scheme_str,
        "drive_size_gb": drive_size_gb,
        "write_mode": format!("{:?}", plan.write_mode),
        "partitions": parts_json,
    });

    serde_json::to_string_pretty(&layout).map_err(|e| format!("JSON error: {e}"))
}

fn mcp_tool_devices() -> Result<String, String> {
    let devices = list_removable_devices().map_err(|e| format!("Failed to list devices: {e}"))?;

    let devs_json: Vec<serde_json::Value> = devices.iter().map(|d| {
        serde_json::json!({
            "path": d.path,
            "vendor": d.vendor,
            "model": d.model,
            "size": d.size,
            "removable": d.removable,
        })
    }).collect();

    serde_json::to_string_pretty(&devs_json).map_err(|e| format!("JSON error: {e}"))
}

fn mcp_tool_verify(args: &serde_json::Value) -> Result<String, String> {
    let path = args.get("path").and_then(|p| p.as_str())
        .ok_or("Missing required argument: path")?;
    let expected = args.get("sha256").and_then(|s| s.as_str())
        .ok_or("Missing required argument: sha256")?;

    let mut file = std::fs::File::open(path).map_err(|e| format!("Cannot open {path}: {e}"))?;
    let mut hasher = avvio_simd::Sha256::new();
    let mut buf = vec![0u8; 1_048_576];
    loop {
        use std::io::Read;
        let n = file.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let hex = digest.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let matches = hex.eq_ignore_ascii_case(expected);

    let result = serde_json::json!({
        "path": path,
        "computed_sha256": hex,
        "expected_sha256": expected,
        "match": matches,
    });

    serde_json::to_string_pretty(&result).map_err(|e| format!("JSON error: {e}"))
}

fn mcp_tool_benchmark(args: &serde_json::Value) -> Result<String, String> {
    let size_mb = args.get("size_mb").and_then(|s| s.as_u64()).unwrap_or(100);

    let size_bytes = size_mb as usize * 1_048_576;
    let data = vec![0xABu8; size_bytes];

    let mut results = serde_json::Map::new();
    results.insert("size_mb".into(), serde_json::json!(size_mb));

    // SHA-256 scalar
    let start = std::time::Instant::now();
    let _ = avvio_simd::scalar::sha256(&data);
    let scalar_ms = start.elapsed().as_millis();
    let scalar_mbs = size_mb as f64 / (scalar_ms as f64 / 1000.0);

    results.insert("sha256_scalar_ms".into(), serde_json::json!(scalar_ms));
    results.insert("sha256_scalar_mbs".into(), serde_json::json!(scalar_mbs as u64));

    // Best backend
    let start = std::time::Instant::now();
    let _ = avvio_simd::sha256(&data);
    let auto_ms = start.elapsed().as_millis();
    let auto_mbs = size_mb as f64 / (auto_ms as f64 / 1000.0);
    let speedup = if auto_ms > 0 { scalar_ms as f64 / auto_ms as f64 } else { 1.0 };

    results.insert("sha256_auto_ms".into(), serde_json::json!(auto_ms));
    results.insert("sha256_auto_mbs".into(), serde_json::json!(auto_mbs as u64));
    results.insert("sha256_speedup".into(), serde_json::json!(format!("{speedup:.2}x")));
    results.insert("backend".into(), serde_json::json!(format!("{:?}", avvio_simd::detect_backend())));

    serde_json::to_string_pretty(&serde_json::Value::Object(results))
        .map_err(|e| format!("JSON error: {e}"))
}

fn mcp_tool_safety(args: &serde_json::Value) -> Result<String, String> {
    let device_path = args.get("device").and_then(|d| d.as_str())
        .ok_or("Missing required argument: device")?;

    let devices = list_removable_devices().map_err(|e| format!("Failed to list devices: {e}"))?;
    let device = devices.iter().find(|d| d.path == device_path)
        .ok_or_else(|| format!("Device not found: {device_path}"))?;

    let iso_size = args.get("iso").and_then(|i| i.as_str())
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(0);

    let risk = assess_drive(device, iso_size);
    Ok(format_risk_report(&risk))
}

fn mcp_tool_list_distros() -> Result<String, String> {
    let distros: Vec<serde_json::Value> = list_distros().iter().map(|d| {
        let versions: Vec<serde_json::Value> = d.versions.iter().map(|v| {
            let downloads: Vec<serde_json::Value> = v.urls.iter().map(|dl| {
                serde_json::json!({
                    "arch": dl.arch,
                    "url": dl.url,
                })
            }).collect();
            serde_json::json!({
                "version": v.version,
                "codename": v.codename,
                "downloads": downloads,
            })
        }).collect();
        serde_json::json!({
            "name": d.name,
            "id": d.id,
            "versions": versions,
        })
    }).collect();

    serde_json::to_string_pretty(&distros).map_err(|e| format!("JSON error: {e}"))
}

fn mcp_tool_resolve_download(args: &serde_json::Value) -> Result<String, String> {
    let distro = args.get("distro").and_then(|d| d.as_str())
        .ok_or("Missing required argument: distro")?;
    let version = args.get("version").and_then(|v| v.as_str());
    let arch = args.get("arch").and_then(|a| a.as_str()).unwrap_or("amd64");

    let resolved = resolve_download(distro, version, arch)
        .map_err(|e| format!("{e}"))?;

    let result = serde_json::json!({
        "distro": resolved.distro,
        "version": resolved.version,
        "arch": resolved.arch,
        "url": resolved.url,
        "filename": resolved.filename,
        "sha256": resolved.sha256,
    });

    serde_json::to_string_pretty(&result).map_err(|e| format!("JSON error: {e}"))
}

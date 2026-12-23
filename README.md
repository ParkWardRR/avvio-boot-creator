<div align="center">

# Avvio

**Cross-platform bootable USB creator for Linux and macOS**

[![License: Blue Oak 1.0.0](https://img.shields.io/badge/license-Blue%20Oak%201.0.0-4ba0f6)](LICENSE.md)
[![GitHub stars](https://img.shields.io/github/stars/ParkWardRR/avvio-boot-creator?style=flat)](https://github.com/ParkWardRR/avvio-boot-creator/stargazers)
[![GitHub last commit](https://img.shields.io/github/last-commit/ParkWardRR/avvio-boot-creator)](https://github.com/ParkWardRR/avvio-boot-creator/commits/main)
[![GitHub issues](https://img.shields.io/github/issues/ParkWardRR/avvio-boot-creator)](https://github.com/ParkWardRR/avvio-boot-creator/issues)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-brightgreen)](CONTRIBUTING.md)

[![Rust](https://img.shields.io/badge/rust-1.75%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Tests: 770+](https://img.shields.io/badge/tests-770%2B-brightgreen)]()
[![Platform: Linux | macOS](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)]()
[![Arch: x86_64 | aarch64](https://img.shields.io/badge/arch-x86__64%20%7C%20aarch64-blue)]()

[![SIMD: SHA-NI | AVX-512 | NEON](https://img.shields.io/badge/SIMD-SHA--NI%20%7C%20AVX--512%20%7C%20NEON-blueviolet)]()
[![ISO: Windows 11](https://img.shields.io/badge/ISO-Windows%2011%20bypass-0078D4?logo=windows)](docs/windows-11-support.md)
[![Web Config](https://img.shields.io/badge/config-Svelte%205%20%2B%20IBM%20Carbon-0f62fe?logo=svelte)](docs/hero-web.html)

One tool for single-ISO writes, multi-boot drives, and VM installer images.  
Windows 11 bypass, SIMD-accelerated SHA-256, native ISO download.  
49 download sources across 11 categories including Raspberry Pi OS.  
RPi OS write pipeline, Linux distro downloads, unattended installs.

**CLI** -- inspect, layout, verify, and write bootable images

![CLI — avvio info, layout, verify](docs/screenshots/hero-cli-screenshot.png)

[CLI Demo — animated terminal simulation](docs/hero-cli.html "width=760 height=480")

**Web Config Generator** -- Svelte 5 + IBM Carbon dark theme, live TOML preview

![Web Config Generator](docs/screenshots/web-config-default.png)

[Web Config Generator — interactive preview](docs/hero-web.html "width=760 height=560")

</div>

## Why Avvio?

Rufus is the gold standard for bootable USB creation, but it's Windows-only. Ventoy pioneered multi-boot, but doesn't do single-ISO writes or VM images. Etcher is cross-platform but limited.

Avvio brings all three models to Linux and macOS:
- **Single-ISO write** with full Windows support (Win11 bypass, WIM splitting, UEFI:NTFS)
- **Multi-boot USB** with GRUB loopback boot and distro-aware menu entries
- **VM image output** (VHD, VMDK, QCOW2, VHDX) for Hyper-V, VMware, Proxmox, and more
- **ISO download** for Windows and 9 Linux distros natively on Linux and macOS
- **RPi OS write pipeline** with streaming XZ decompression and first-boot config injection
- **Unattended installs** via preseed (Debian/Ubuntu), kickstart (Fedora/RHEL), cloud-init
- **SIMD-accelerated SHA-256** verification (6.5x speedup on Apple Silicon)
- **Web config generator** with 49 download sources, RPi OS boot config, and live TOML preview
- **TOML workflow** -- generate config in browser, validate with `--dry-run`, apply with `avvio apply`

## Feature Comparison

| Feature | Rufus | Ventoy | Etcher | Avvio |
|---|---|---|---|---|
| **Platform** | Windows only | Linux, Windows | Linux, macOS, Windows | Linux, macOS (x86_64 + ARM) |
| **Single ISO write** | Yes | -- | Yes | Yes |
| **Multi-boot** | -- | Yes (drop ISOs) | -- | Yes (GRUB + ISO scan) |
| **VM image output** | VHD only | -- | -- | VHD, VMDK, QCOW2, VHDX, raw |
| **ISO download** | Via Fido (PowerShell) | -- | -- | Windows + 9 Linux distros (native HTTP) |
| **Checksum verification** | SHA-256 (CryptoAPI) | md5sum only | -- | SHA-256 (SHA-NI, AVX2, AVX-512, NEON SHA2) |
| | | | | |
| **MBR** | Yes | Yes | Yes | Yes |
| **GPT** | Yes | Yes | Yes | Yes |
| **FAT32 (>32 GB)** | Yes | -- | -- | Yes (custom formatter) |
| **NTFS** | Yes | Yes | -- | Yes (via `mkfs.ntfs`) |
| **WIM splitting** | wimlib at 4094 MiB | -- | -- | Pure-Rust splitter at 4094 MiB |
| | | | | |
| **UEFI Secure Boot** | Microsoft-signed UEFI:NTFS | shim + MOK | -- | Both (UEFI:NTFS + shim+MOK) |
| **Legacy BIOS** | Yes | Yes | Yes | Yes |
| **Win11 bypass** | 4 mechanisms | -- | -- | LabConfig, appraiserres, BypassNRO, local account, BitLocker disable |
| **2023 Secure Boot CA** | Auto | -- | -- | `--ms2023-bootloaders` flag |
| | | | | |
| **SIMD hashing** | -- | -- | -- | SHA-NI, AVX2, AVX-512, NEON SHA2 (6.5x) |
| **Drive safety model** | Basic removable check | -- | Yes | Risk levels (Safe/Caution/Dangerous) + `--force` |
| **Ctrl-C safe** | Cooperative cancel | -- | -- | Cooperative signal at every phase boundary |
| | | | | |
| **GUI** | Yes | Yes (web) | Yes (Electron) | Web config generator (Svelte 5 + IBM Carbon) |
| **CLI** | `rufus -i` | Yes | -- | 14 subcommands, `--json` for scripting |
| **MCP server** | -- | -- | -- | Built-in Model Context Protocol for AI agents |
| **Config file** | -- | -- | -- | TOML (generate via web UI, apply via CLI) |
| **Download catalog** | -- | -- | -- | 49 sources (Windows, Linux, RPi OS) across 11 categories |

Rufus is Windows-only with the richest GUI. Ventoy pioneered multi-boot but doesn't do single-ISO writes or VM images. Etcher is the simplest cross-platform option but lacks Windows support features. Avvio brings all these capabilities to Linux and macOS in a single binary.

## Screenshots

### Web Config Generator

Generate TOML config files via a browser-based UI built with Svelte 5 + IBM Carbon design system.

**Default view** -- two-column layout with live TOML preview and CLI command output

![Web config generator](docs/screenshots/web-config-default.png)

**Download sources** -- one-click ISO source selection for Windows (auto-download via Microsoft API) and Linux distros

![Download sources panel](docs/screenshots/web-config-sources.png)

### CLI

**`avvio info`** -- ISO analysis (Alpine Linux 3.21.3)

![avvio info](docs/screenshots/cli-info.png)

**`avvio layout`** -- Partition layout preview (read-only, no disk changes)

![avvio layout](docs/screenshots/cli-plan.png)

**`avvio verify`** -- SHA-256 checksum (NEON SHA2 backend on Apple Silicon)

![avvio verify](docs/screenshots/cli-verify.png)

## Usage

### Quick Start

```sh
# Build from source
cargo build --release

# Or open the web config generator and let it build your config
avvio config open
```

### CLI

```sh
# Inspect an ISO
avvio info win11.iso
avvio info alpine.iso --json

# Show partition layout (read-only preview, no disk changes)
avvio layout win11.iso --scheme gpt --drive-size-gb 32

# List USB devices
avvio devices
avvio devices --json

# Write to USB (requires root)
sudo avvio write win11.iso /dev/sdX --scheme gpt --win11-bypass

# Write with 2023 Secure Boot CA bootloaders
sudo avvio write win11.iso /dev/sdX --scheme gpt --ms2023-bootloaders

# Force write to non-removable device (bypasses safety checks)
sudo avvio write win11.iso /dev/sda --scheme gpt --force

# Write to raw image file (no root needed)
avvio write win11.iso output.img --scheme gpt --image-size-gb 16

# VM images -- Hyper-V, VMware, Proxmox
avvio write win11.iso win11.vhd --format vhd --image-size-gb 16
avvio write win11.iso win11.vmdk --format vmdk --image-size-gb 16
avvio write ubuntu.iso ubuntu.qcow2 --format qcow2 --image-size-gb 16
avvio write win11.iso win11.vhdx --format vhdx --image-size-gb 16

# Verify ISO checksum
avvio verify alpine.iso --sha256 e5a5b9f57e9c258b...

# Download a Windows ISO
avvio download --edition win11 --lang English --arch x64 --output ./
avvio download --list-editions
avvio download --list-languages --edition win11 --arch x64

# Download a Linux ISO
avvio download --distro ubuntu --version 24.04 --arch x86_64
avvio download --list-distros

# Write RPi OS image (streaming XZ decompression + boot config)
sudo avvio write raspios.img.xz /dev/sdX

# Write with unattended install injection
avvio write ubuntu.iso output.img --scheme gpt --image-size-gb 8 --unattend

# SIMD performance benchmark
avvio benchmark --size-mb 100

# Drive safety assessment
avvio safety /dev/sdb --iso win11.iso
avvio safety /dev/sdb --json

# Multi-boot USB planning
avvio multiboot plan --iso-dir ./isos --scheme gpt
avvio multiboot config --iso-dir ./isos --output grub.cfg
avvio multiboot setup --boot-dir /mnt/usb --iso-dir ./isos

# Boot-test an ISO in QEMU/KVM (headless)
avvio test-boot ubuntu.iso --mode uefi --timeout 20
avvio test-boot win11.iso --mode uefi --auto-boot-key --timeout 30
```

### Web Config Generator

Generate TOML config files via a browser-based UI, then apply them with the CLI. No runtime dependencies — the web UI is a single HTML page embedded in the Rust binary.

```sh
# Open the web config generator in your browser
avvio config open

# Generate a template config file
avvio config init

# Validate a config (dry run — no writes)
avvio apply avvio.toml --dry-run --verbose

# Apply the config (write to disk)
sudo avvio apply avvio.toml
```

The web UI includes:
- **49 download sources** across 11 categories (Debian, Ubuntu, Fedora, Arch, openSUSE, NixOS, Alpine, RPi OS, Windows, and more)
- **Raspberry Pi OS boot config** with hostname, SSH, WiFi, timezone, keyboard, and locale settings for Pi 1–5 and Pi Zero
- **Auto-detection** of ISO type, OS, and boot mode (BIOS/UEFI)
- **USB device enumeration** with safety indicators
- **Live TOML preview** with syntax highlighting and one-click download
- **Target presets** for USB drives, SD cards, desktop/downloads, and VM image files (VHD, VMDK, QCOW2)

## Architecture

```
avvio/
├── crates/
│   ├── avvio-core/             ISO 9660 parser, partition planner, MBR/GPT/FAT32,
│   │                           WIM splitter, extraction, Win11 bypass, md5sum,
│   │                           Microsoft download API client, UEFI:NTFS layout,
│   │                           multi-boot config, Secure Boot (shim+MOK),
│   │                           VHD/VMDK image writers, RPi OS write pipeline,
│   │                           Linux distro downloads, unattended installs
│   ├── avvio-platform/         Device enumeration (sysfs/diskutil), raw disk I/O,
│   │                           NTFS formatting, drive safety model
│   ├── avvio-simd/             SHA-256 (SHA-NI, NEON SHA2, AVX2, scalar),
│   │                           SIMD block copy (non-temporal stores),
│   │                           criterion benchmarks
│   └── avvio-cli/              CLI: info, layout, devices, write, verify, download,
│                               apply, config, benchmark, multi-boot, safety,
│                               test-boot, mcp (Model Context Protocol server)
├── crates/avvio-cli/web/       Svelte 5 + IBM Carbon web config generator
│                               91 Playwright tests, embedded via include_str!
└── docs/
    ├── ROADMAP.md              Development roadmap
    ├── ARCHITECTURE.md         Crate breakdown and platform matrix
    ├── COMPARISON.md           Feature comparison vs Rufus, Ventoy, Etcher
    ├── TESTING.md              Test coverage and ISO compatibility
    ├── windows-11-support.md   Windows 11 technical reference
    ├── simd-acceleration.md    SIMD backends and benchmarking guide
    └── screenshots/            CLI + web config screenshots, VHS tape sources
```

### Crate breakdown

| Crate | Modules | Tests | Description |
|---|---|---|---|
| `avvio-core` | iso, partition, mbr, gpt, fat32, wim, extract, win11, md5sum, download, uefi_ntfs, multiboot, secure_boot, vm_image, rpi, linux_download, unattend, error | 460 | All platform-independent logic |
| `avvio-platform` | device, disk, format, safety, error | 74 | Linux sysfs + macOS diskutil enumeration, raw disk I/O, NTFS formatting, drive safety |
| `avvio-simd` | neon, avx2, avx512, avx2_sha, scalar, copy | 61 | SHA-256 backends (SHA-NI, AVX2, AVX-512, NEON SHA2), SIMD block copy, criterion benchmarks |
| `avvio-cli` | main, web/ | 87 + 91 Playwright | CLI binary with 14 subcommands, TOML config system, embedded web config generator, MCP server |

## ISO Compatibility

Tested with real ISOs on KVM/QEMU, Hyper-V, and bare metal. Every ISO was verified with `avvio info`, `avvio layout`, and `avvio verify`. Boot tests use OVMF + serial console in headless mode.

| ISO | Size | Type | Hybrid | Boot | Layout | UEFI boot | BIOS boot |
|---|---|---|---|---|---|---|---|
| Alpine Linux 3.21.3 | 245 MB | Linux | yes | BIOS+UEFI | FAT32 ESP | PASS | no serial |
| Debian 13.8.0 netinst | 758 MB | Linux | yes | BIOS+UEFI | FAT32 ESP | PASS | no serial |
| Fedora Server 41 | 823 MB | Linux | yes | BIOS+UEFI | FAT32 ESP | PASS | no serial |
| Ubuntu 26.04.1 LTS | 6.2 GB | Linux (Ubuntu) | yes | BIOS+UEFI | FAT32 ESP | PASS (GRUB 2.14) | no serial |
| Linux Mint 27 Cinnamon | 3.2 GB | Linux (Ubuntu) | yes | BIOS+UEFI | FAT32 ESP | PASS (GRUB 2.14) | no serial |
| Raspberry Pi OS x86 | 2.6 GB | Linux | yes | BIOS+UEFI | FAT32 ESP | PASS | no serial |
| AlmaLinux 10.3 KDE | 2.5 GB | Linux | yes | BIOS+UEFI | FAT32 ESP | PASS | no serial |
| Proxmox VE 9.3 | 1.7 GB | Linux (Proxmox) | yes | BIOS+UEFI | FAT32 ESP | PASS (GRUB + installer) | no serial |
| Windows 11 (26300) | 7.8 GB | Windows 11 | no | BIOS+UEFI | NTFS + UEFI:NTFS | PASS (auto-boot-key) | no serial |
| Windows Server 2025 | 7.6 GB | Windows Server | no | BIOS+UEFI | NTFS + UEFI:NTFS | PASS (auto-boot-key) | no serial |
| Arc Loader 5.0.15 | 3.7 GB | Xpenology (raw img) | n/a | MBR | n/a (raw disk) | PASS (GRUB + kernel) | PASS (GRUB + kernel) |

**Notes:**
- "no serial" in BIOS column means the boot loader doesn't redirect output to serial console -- the ISO boots fine on real hardware, but headless detection can't see it.
- Windows ISOs with >4 GB `install.wim` automatically get NTFS + UEFI:NTFS dual-partition layout.
- `--auto-boot-key` injects PS/2 scancodes via QEMU monitor to bypass the Windows "Press any key" prompt in headless mode.
- Arc Loader is a raw disk image (not an ISO) -- `avvio test-boot` handles both formats.

## Platform Support

| Platform | Arch | Disk access | Format | SHA-256 backend | Block copy |
|---|---|---|---|---|---|
| Linux | x86_64 | `/dev/sdX` via `O_SYNC` | Custom FAT32, `mkfs.ntfs` | SHA-NI or AVX2 | AVX2 non-temporal |
| Linux | aarch64 | Same | Same | NEON SHA2 | NEON `vld1q`/`vst1q` |
| macOS | x86_64 | `/dev/rdiskN` via raw device | Custom FAT32 | SHA-NI or AVX2 | AVX2 non-temporal |
| macOS | aarch64 | Same | Same | NEON SHA2 (6.5x vs scalar) | NEON `vld1q`/`vst1q` |

## SIMD Acceleration

Avvio uses hardware intrinsics for hashing and block copy:

- **SHA-256**: SHA-NI on x86_64, ARM SHA2 crypto extensions on aarch64, scalar fallback. Used for ISO verification and download integrity.
- **Block copy**: AVX2 non-temporal stores (`_mm256_stream_si256`) on x86_64, NEON `vld1q`/`vst1q` on aarch64. Bypasses CPU cache for large sequential writes.
- **Runtime detection**: `is_x86_feature_detected!` / `is_aarch64_feature_detected!`. Scalar fallback always available.
- **Performance**: NEON SHA2 achieves 2.7 GB/s vs 410 MB/s scalar (6.5x) on Apple Silicon. Run `avvio benchmark` to test your hardware.

See **[docs/simd-acceleration.md](docs/simd-acceleration.md)** for the full technical reference covering all backends, intrinsics, and benchmarking methodology.

### Benchmark examples

<details>
<summary>x86_64 -- Intel i5-8500T (Coffee Lake, no SHA-NI)</summary>

```
avvio hardware acceleration benchmark
=====================================
  arch:         x86_64
  data size:    256 MB
  hash backend: scalar (auto-detected best)
  copy backend: AVX2 non-temporal (auto-detected best)

CPU features
────────────
  + SSE4.1    + SSE4.2    + AVX2    + AES-NI    + BMI2
  - AVX-512F  - SHA-NI

SHA-256 hashing
───────────────
  scalar         1307 ms      196 MB/s   1.00x <-- active
  AVX2           1507 ms      170 MB/s   0.87x

Block copy
──────────
  memcpy                        17 ms   15514 MB/s   1.00x
  AVX2 non-temporal             19 ms   13184 MB/s   0.85x <-- active
```

</details>

<details>
<summary>aarch64 -- Apple M-series (ARM SHA2 crypto extensions)</summary>

```
avvio hardware acceleration benchmark
=====================================
  arch:         aarch64
  data size:    256 MB
  hash backend: NEON SHA2 (auto-detected best)
  copy backend: NEON (auto-detected best)

CPU features
────────────
  + NEON    + SHA2    + AES    + CRC32

SHA-256 hashing
───────────────
  scalar          620 ms      413 MB/s   1.00x
  NEON SHA2        95 ms     2695 MB/s   6.53x <-- active

Block copy
──────────
  memcpy                        12 ms   21333 MB/s   1.00x
  NEON                          14 ms   18286 MB/s   0.86x <-- active
```

</details>

## Windows 11 Support

Full Windows 11 USB creation pipeline on Linux and macOS:

- **ISO download** -- native HTTP client for the Microsoft catalog API (session handshake, SKU lookup, CDN download with resume)
- **Requirement bypass** -- five independent mechanisms: appraiserres.dll stub, LabConfig registry keys (TPM/Secure Boot/RAM), BypassNRO, local account creation, BitLocker disable
- **WIM splitting** -- pure-Rust splitter at 4094 MiB for FAT32 targets (no wimlib dependency)
- **UEFI:NTFS** -- dual-partition layout (FAT32 ESP + NTFS data) for unmodified Windows files on GPT
- **2023 Secure Boot CA** -- swap in `_EX` bootloaders for builds >= 26200
- **Checksum integrity** -- md5sum manifest rehash after all patches

See **[docs/windows-11-support.md](docs/windows-11-support.md)** for the full technical reference.

## VM Image Output

Create installer disk images for any hypervisor -- not just USB drives.

| Hypervisor | Format | Method | Notes |
|---|---|---|---|
| Hyper-V (Gen 1) | .vhd | Native | Fixed VHD, raw + 512-byte footer |
| Hyper-V (Gen 2) | .vhdx | qemu-img | Complex format |
| VMware ESXi/Workstation/Fusion | .vmdk | Native | monolithicFlat descriptor + raw |
| Proxmox / QEMU / KVM | .qcow2 | qemu-img | Also accepts raw directly |
| UTM (macOS) | .qcow2 | qemu-img | Apple Silicon Macs |
| VirtualBox | .vhd / .vmdk | Native | Accepts both |

VHD and VMDK are written natively in pure Rust (no external tools). QCOW2 and VHDX shell out to `qemu-img` when available; if not, avvio writes a raw image and prints the conversion command.

## MCP Server (AI Agent Integration)

Avvio includes a built-in [Model Context Protocol](https://modelcontextprotocol.io/) server, making it callable from AI agents like Claude Desktop, Cursor, and other MCP clients.

```sh
# Run as an MCP server over stdio
avvio mcp
```

**Available tools (8):** `info` (ISO analysis), `layout` (partition preview), `devices` (USB enumeration), `verify` (SHA-256 checksum), `benchmark` (SIMD performance), `safety` (drive risk assessment), `list-distros` (Linux distro catalog), `resolve-download` (distro download URL resolution).

**Claude Desktop config** (`claude_desktop_config.json`):
```json
{
  "mcpServers": {
    "avvio": {
      "command": "avvio",
      "args": ["mcp"]
    }
  }
}
```

This lets AI agents analyze ISOs, preview partition layouts, verify checksums, assess drive safety, and browse Linux distro downloads — all through natural language. Write operations are intentionally excluded from MCP for safety.

## Secure Boot

Two-tier approach:

- **Single-ISO Windows** (UEFI:NTFS path): ships Microsoft-signed [uefi-ntfs](https://github.com/pbatard/uefi-ntfs) EFI binaries. Secure Boot just works, zero user interaction.
- **Multi-boot GRUB**: ships a distro-signed shim (Microsoft third-party UEFI CA) + MokManager. First boot prompts the user to enroll avvio's signing certificate (one-time per machine).

## Testing

770+ tests across Rust and Playwright, verified on both x86_64 (Linux) and aarch64 (macOS Apple Silicon).

```sh
# Rust -- all crates (682 tests on Linux, 672 on macOS)
cargo test --workspace

# Web config generator -- Playwright (91 tests, Chromium headless)
cd crates/avvio-cli/web && npx playwright test

# Criterion benchmarks
cargo bench -p avvio-simd
```

The Playwright suite covers page load, source picker, target picker, workflow options, advanced options, TOML output, command flags, source browser, RPi workflow, full USB and VM write flows, and 15 edge case tests for state transitions.

Real ISO testing is done on a dedicated build server (x86_64, 6 cores, 30 GB RAM) against Alpine, Debian, Fedora, Ubuntu, Windows 11, and RPi OS images. Each ISO is verified through the full pipeline: `info` → `layout` → `verify` → `write` (raw, VHD, VMDK).

**Requirements:**
- Root/sudo for raw disk access
- On macOS: `com.apple.security.device.usb` entitlement for release builds
- NTFS formatting requires `mkfs.ntfs` (from ntfs-3g/ntfsprogs)
- Ctrl-C during a write operation is safe -- avvio catches the signal and exits cleanly

## License

[Blue Oak Model License 1.0.0](LICENSE.md)

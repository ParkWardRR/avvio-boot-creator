# Architecture

```
avvio/                          Pure Rust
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
│   └── avvio-cli/              CLI: 14 subcommands, TOML config, MCP server
│       └── web/                Svelte 5 + IBM Carbon web config generator
│                               (91 Playwright tests, embedded via include_str!)
├── docs/                       Feature docs, comparison, testing, roadmap
└── packaging/                  Homebrew, AUR, Deb, RPM specs
```

## Crate breakdown

| Crate | Modules | Tests | Description |
|---|---|---|---|
| `avvio-core` | iso, partition, mbr, gpt, fat32, wim, extract, win11, md5sum, download, uefi_ntfs, multiboot, secure_boot, vm_image, rpi, linux_download, unattend, error | 460 | All platform-independent logic |
| `avvio-platform` | device, disk, format, safety, error | 74 | Linux sysfs + macOS diskutil enumeration, raw disk I/O, NTFS formatting, drive safety |
| `avvio-simd` | neon, avx2, avx512, avx2_sha, scalar, copy | 61 | SHA-256 backends (SHA-NI, AVX2, AVX-512, NEON SHA2), SIMD block copy, criterion benchmarks |
| `avvio-cli` | main, web/ | 87 + 91 Playwright | CLI binary with 14 subcommands, TOML config, web config generator, MCP server |

## Platform matrix

| Platform | Arch | Disk access | Format | SHA-256 backend | Block copy |
|---|---|---|---|---|---|
| Linux | x86_64 | `/dev/sdX` via `O_SYNC` | Custom FAT32, `mkfs.ntfs` | SHA-NI or AVX2 | AVX2 non-temporal |
| Linux | aarch64 | Same | Same | NEON SHA2 | NEON `vld1q`/`vst1q` |
| macOS | x86_64 | `/dev/rdiskN` via raw device | Custom FAT32 | SHA-NI or AVX2 | AVX2 non-temporal |
| macOS | aarch64 | Same | Same | NEON SHA2 (6.5x vs scalar) | NEON `vld1q`/`vst1q` |

## SIMD usage

- **SHA-256**: SHA-NI on x86_64, ARM SHA2 crypto extensions on aarch64, scalar fallback. Used for ISO verification and download integrity.
- **Block copy**: AVX2 non-temporal stores (`_mm256_stream_si256`) on x86_64, NEON `vld1q`/`vst1q` on aarch64. Bypasses CPU cache for large sequential writes. 64 KB threshold below which regular copy is used.
- **Runtime detection**: `is_x86_feature_detected!` / `is_aarch64_feature_detected!`. Scalar fallback always available.
- **Performance**: NEON SHA2 achieves 2.7 GB/s vs 410 MB/s scalar (6.5x) on Apple Silicon. Run `avvio benchmark` to test your hardware.

## Backend dispatch logic

| CPU | SHA-256 backend | Why |
|-----|-----------------|-----|
| x86_64 with SHA-NI | SHA-NI intrinsics | Hardware SHA rounds (fastest x86 path) |
| x86_64 with AVX-512 | AVX-512 | Wider registers, single-block advantage |
| x86_64 (Haswell–Coffee Lake) | Scalar | AVX2 partial vectorization is slower than optimized scalar |
| aarch64 with SHA2 | NEON SHA2 | ARM crypto extensions (6.5x speedup) |
| aarch64 (no SHA2) | Scalar | Fallback |
| Any | Scalar | Always available, ~200 MB/s on modern x86, ~400 MB/s on Apple Silicon |

## RPi boot config formats

Avvio supports two first-boot configuration formats:

| Format | Images | Mechanism |
|---|---|---|
| **rpi-preseed** | Trixie (current) | Writes `rpi-preseed.toml` to boot partition, uses NetworkManager for WiFi |
| **firstrun.sh** | Bookworm (legacy) | Writes `firstrun.sh` + cmdline.txt trigger, uses both NM and wpa_supplicant |

Auto-detection selects the right format based on the image release. Both support:
hostname, user/password, SSH (key + password), WiFi, timezone, locale, keyboard,
hardware interfaces (I2C, SPI, serial, camera, 1-Wire), and passwordless sudo.

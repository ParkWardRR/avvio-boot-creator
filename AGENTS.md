# Avvio — Agent Instructions

Cross-platform bootable USB creator for Linux and macOS. Pure Rust with 4 crates, 14 CLI subcommands, and a Svelte 5 web config generator.

## Build

```sh
cargo build --release
```

The binary is `target/release/avvio`. No runtime dependencies beyond the Rust toolchain.

## Test

```sh
# Rust — 682 tests across 4 crates (Linux), 672 on macOS
cargo test --workspace

# Web config generator — 91 Playwright tests
cd crates/avvio-cli/web && npm ci && npx playwright test

# SIMD benchmarks
cargo bench -p avvio-simd
```

## Architecture

```
crates/
├── avvio-core       460 tests — ISO 9660 parser, partition planner, MBR/GPT/FAT32,
│                    WIM splitter, extraction, Win11 bypass, download API,
│                    UEFI:NTFS, multi-boot, Secure Boot, VHD/VMDK writers,
│                    RPi OS write pipeline, Linux distro downloads,
│                    unattended install injection (preseed/kickstart/cloud-init)
├── avvio-platform    74 tests — Device enumeration (Linux sysfs / macOS diskutil),
│                    raw disk I/O, NTFS formatting, drive safety model
├── avvio-simd        61 tests — SHA-256 (SHA-NI, AVX2, AVX-512, NEON SHA2),
│                    SIMD block copy, criterion benchmarks
└── avvio-cli         87 tests — CLI binary with 14 subcommands, TOML config
    └── web/          91 Playwright tests — Svelte 5 + IBM Carbon web config
                      generator with 49 download sources, embedded via include_str!
```

## CLI Commands

| Command | Purpose |
|---|---|
| `avvio info <iso>` | ISO analysis — type, OS, boot mode, file count |
| `avvio layout <iso>` | Partition layout preview (read-only, no disk changes) |
| `avvio devices` | List removable USB devices |
| `avvio write <iso> <target>` | Write ISO or RPi .img.xz to USB device or image file |
| `avvio verify <iso>` | SHA-256 checksum verification |
| `avvio download` | Download Windows or Linux ISO |
| `avvio benchmark` | SIMD SHA-256 and block copy performance |
| `avvio safety <device>` | Drive safety assessment |
| `avvio multiboot` | Multi-boot USB management |
| `avvio test-boot <iso>` | QEMU/KVM headless boot test |
| `avvio apply <toml>` | Execute a TOML config file (supports RPi .img.xz) |
| `avvio config open` | Open web config generator in browser |
| `avvio config init` | Generate template TOML config |
| `avvio mcp` | MCP server over stdio (AI agent integration) |

All inspection commands support `--json` for machine-readable output.

## TOML Config Workflow

The web config generator produces TOML files consumed by `avvio apply`:

```toml
[source]
path = "/path/to/image.iso"

[target]
path = "/dev/sdX"       # or image file path
# size_gb = 16          # required for image files

[options]
scheme = "gpt"          # or "mbr"
# force = true          # bypass safety checks
# win11_bypass = true
# ms2023_bootloaders = true

[rpi]                   # optional — Raspberry Pi OS config
hostname = "mypi"
ssh = true
ssh_auth = "password"
# wifi_ssid = "MyNetwork"
# wifi_password = "secret"
```

## Conventions

- Rust 1.75+ minimum, 2021 edition
- No `unsafe` outside avvio-simd (SIMD intrinsics require it)
- All public functions have unit tests in the same file
- Platform-specific code lives in avvio-platform, never in avvio-core
- SIMD backends have scalar fallbacks — the binary works on any CPU
- The web UI is a single HTML page; source is Svelte 5 in `crates/avvio-cli/web/src/`
- `npm run build` compiles to `crates/avvio-cli/web/dist/index.html`, which is `include_str!`'d into the Rust binary

## Key Design Decisions

- **File copy mode** for Linux ISOs (extract files to FAT32), **UEFI:NTFS** for Windows ISOs (FAT32 ESP + NTFS data partition)
- **Pure Rust** WIM splitter instead of depending on wimlib
- **Native VHD/VMDK** writers (no qemu-img dependency for these formats)
- **Cooperative Ctrl-C** — signal is checked at every phase boundary, never mid-write
- **Drive safety model** with risk levels, not just a "are you sure?" prompt
- **Streaming XZ decompression** for RPi OS .img.xz files (xz2 crate)
- **Static distro catalog** for Linux downloads — no scraping, real mirror URLs
- **Format auto-detection** for unattended installs — preseed/kickstart/cloud-init chosen by OS type

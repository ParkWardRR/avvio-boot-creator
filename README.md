<div align="center">

# Avvio

**Cross-platform bootable USB creator for Linux and macOS**

[![License: Blue Oak 1.0.0](https://img.shields.io/badge/license-Blue%20Oak%201.0.0-4ba0f6)](LICENSE.md)
[![Rust](https://img.shields.io/badge/rust-1.75%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Tests: 770+](https://img.shields.io/badge/tests-770%2B-brightgreen)]()
[![Platform: Linux | macOS](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)]()

One tool for single-ISO writes, multi-boot drives, and VM installer images.
Windows 11 bypass, SIMD-accelerated SHA-256, RPi OS pipeline, 49 download sources.

**CLI** -- inspect, layout, verify, and write bootable images

![CLI — avvio info, layout, verify](docs/screenshots/hero-cli-screenshot.png)

[CLI Demo — animated terminal simulation](docs/hero-cli.html "width=760 height=480")

**Web Config Generator** -- Svelte 5 + IBM Carbon dark theme, live TOML preview

![Web Config Generator](docs/screenshots/web-config-default.png)

[Web Config Generator — interactive preview](docs/hero-web.html "width=760 height=560")

</div>

## Why Avvio?

Rufus is the gold standard but Windows-only. Ventoy pioneered multi-boot but doesn't do single-ISO writes or VM images. Etcher is cross-platform but limited.

Avvio brings all three models to Linux and macOS in a single binary:

- **Single-ISO write** with full Windows 11 support (bypass, WIM splitting, UEFI:NTFS)
- **Multi-boot USB** with GRUB loopback boot and Secure Boot
- **VM image output** (VHD, VMDK, QCOW2, VHDX) for Hyper-V, VMware, Proxmox
- **RPi OS pipeline** with streaming XZ, first-boot config (rpi-preseed + firstrun.sh), hardware config
- **ISO download** for Windows and 9 Linux distros with checksum verification
- **Unattended installs** via preseed, kickstart, and cloud-init
- **SIMD SHA-256** verification (6.5x speedup on Apple Silicon)
- **Web config generator** with 49 download sources and live TOML preview

See **[docs/COMPARISON.md](docs/COMPARISON.md)** for a detailed feature comparison vs Rufus, Ventoy, and Etcher.

## Quick Start

```sh
# Build from source
cargo build --release

# Open the web config generator
avvio config open

# Or use the CLI directly
avvio info win11.iso
avvio layout win11.iso --scheme gpt
sudo avvio write win11.iso /dev/sdX --scheme gpt --win11-bypass
```

## CLI Commands

| Command | Purpose |
|---|---|
| `avvio info <iso>` | ISO analysis -- type, OS, boot mode |
| `avvio layout <iso>` | Partition layout preview (read-only) |
| `avvio devices` | List removable USB devices |
| `avvio write <iso> <target>` | Write ISO or RPi .img.xz to USB or image file |
| `avvio verify <iso>` | SHA-256 checksum verification |
| `avvio download` | Download Windows or Linux ISO |
| `avvio benchmark` | SIMD SHA-256 and block copy performance |
| `avvio safety <device>` | Drive safety assessment |
| `avvio multiboot` | Multi-boot USB management |
| `avvio test-boot <iso>` | QEMU/KVM headless boot test |
| `avvio apply <toml>` | Execute a TOML config file |
| `avvio config open` | Open web config generator in browser |
| `avvio config init` | Generate template TOML config |
| `avvio mcp` | MCP server over stdio (AI agent integration) |

All inspection commands support `--json` for machine-readable output.

## Usage Examples

```sh
# Windows 11 with bypass and 2023 Secure Boot CA
sudo avvio write win11.iso /dev/sdX --scheme gpt --win11-bypass --ms2023-bootloaders

# VM images -- Hyper-V, VMware, Proxmox
avvio write win11.iso win11.vhd --format vhd --image-size-gb 16
avvio write ubuntu.iso ubuntu.qcow2 --format qcow2 --image-size-gb 16

# Download and verify a Linux ISO
avvio download --distro ubuntu --version 24.04 --arch x86_64
avvio download --list-distros

# RPi OS with first-boot config
sudo avvio write raspios.img.xz /dev/sdX

# Unattended install injection
avvio write ubuntu.iso output.img --scheme gpt --image-size-gb 8 --unattend

# TOML workflow -- generate config in browser, apply with CLI
avvio config open
avvio apply avvio.toml --dry-run --verbose
sudo avvio apply avvio.toml
```

## Web Config Generator

Browser-based TOML config generator embedded in the binary. No runtime dependencies.

- **49 download sources** across 11 categories (Windows, Ubuntu, Debian, Fedora, Arch, RPi OS, and more)
- **RPi OS configuration** -- hostname, SSH, WiFi, hardware interfaces (I2C, SPI, serial, camera), timezone, locale
- **Windows configuration** -- Win11 bypass, Secure Boot CA, unattended install settings
- **Auto-detection** of ISO type, OS, and boot mode
- **Live TOML preview** with syntax highlighting and one-click download

![Download sources — 49 ISOs across 11 categories](docs/screenshots/web-config-sources.png)

## MCP Server

Built-in [Model Context Protocol](https://modelcontextprotocol.io/) server for AI agents (Claude Desktop, Cursor, etc.):

```json
{ "mcpServers": { "avvio": { "command": "avvio", "args": ["mcp"] } } }
```

8 tools: `info`, `layout`, `devices`, `verify`, `benchmark`, `safety`, `list-distros`, `resolve-download`.

## Documentation

| Document | Contents |
|---|---|
| **[COMPARISON.md](docs/COMPARISON.md)** | Feature comparison vs Rufus, Ventoy, Etcher |
| **[ARCHITECTURE.md](docs/ARCHITECTURE.md)** | Crate breakdown, platform matrix, SIMD dispatch |
| **[TESTING.md](docs/TESTING.md)** | Test coverage, ISO compatibility matrix |
| **[ROADMAP.md](docs/ROADMAP.md)** | Completed features and planned work |
| **[windows-11-support.md](docs/windows-11-support.md)** | Windows 11 technical reference |
| **[simd-acceleration.md](docs/simd-acceleration.md)** | SIMD backends and benchmarking guide |

## Testing

770+ tests across 4 Rust crates and 91 Playwright tests for the web config generator. Verified on x86_64 (Linux) and aarch64 (macOS Apple Silicon) against 11 real ISOs.

```sh
cargo test --workspace          # 682 tests on Linux, 672 on macOS
cd crates/avvio-cli/web && npx playwright test   # 91 Playwright tests
cargo bench -p avvio-simd       # Criterion benchmarks
```

## License

[Blue Oak Model License 1.0.0](LICENSE.md)

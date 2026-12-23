# Testing

## Running tests

```sh
# Rust — all crates (682 tests on Linux, 672 on macOS)
cargo test --workspace

# Web config generator — Playwright (91 tests)
cd crates/avvio-cli/web && npx playwright test

# Criterion benchmarks
cargo bench -p avvio-simd
```

## Test coverage

| Suite | Tests | Scope |
|---|---|---|
| avvio-core | 460 | ISO parsing, partition planning, MBR/GPT/FAT32, WIM, extraction, Win11 bypass, download API, VM images, RPi boot config, Linux downloads, unattended installs |
| avvio-cli | 87 | CLI argument parsing, TOML config validation, real-ISO integration tests |
| avvio-platform | 74 | Device enumeration, disk I/O, NTFS formatting, drive safety model |
| avvio-simd | 61 | SHA-256 backends (SHA-NI, AVX2, AVX-512, NEON), SIMD block copy |
| Playwright | 91 | Web config generator UI: source picker, target picker, RPi workflow, Windows config, download sources, edge cases |
| **Total** | **770+** | |

## ISO compatibility matrix

Tested with real ISOs on KVM/QEMU and Hyper-V. Every ISO was verified with `avvio info`, `avvio layout`, and `avvio test-boot` (UEFI headless boot via OVMF + serial console).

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
- "no serial" in BIOS column means the boot loader doesn't redirect output to serial console — the ISO boots fine on real hardware, but headless detection can't see it.
- Windows ISOs with >4 GB `install.wim` automatically get NTFS + UEFI:NTFS dual-partition layout.
- `--auto-boot-key` injects PS/2 scancodes via QEMU monitor to bypass the Windows "Press any key" prompt in headless mode.
- Arc Loader is a raw disk image (not an ISO) — `avvio test-boot` handles both formats.

## E2E test suite

The `tests/e2e-zagato.sh` script runs a full end-to-end pipeline on a dedicated build server:
- Write ISO to raw image, VHD, and VMDK formats
- QEMU boot test for each format
- Drive safety assessment
- Multi-boot configuration
- RPi OS write with boot config injection

## Requirements

- Root/sudo for raw disk access
- On macOS: `com.apple.security.device.usb` entitlement for release builds
- NTFS formatting requires `mkfs.ntfs` (from ntfs-3g/ntfsprogs)
- Ctrl-C during a write operation is safe — avvio catches the signal and exits cleanly

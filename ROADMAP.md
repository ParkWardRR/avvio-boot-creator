# Roadmap

All core features are **complete**. 559 Rust tests + 89 TUI tests across all crates. Tested with real ISOs (Debian, Ubuntu, Linux Mint, Raspberry Pi OS, AlmaLinux, Proxmox, Windows 11, Windows Server 2025, Arc Loader) on KVM and Hyper-V.

---

## ISO parser and partition planner -- Complete

Parse ISOs, detect type, and compute partition plans.

- [x] ISO 9660 / El Torito parser (read TOC, extract files, detect hybrid vs file-copy)
- [x] Partition plan generator (input: ISO type + target scheme -> output: partition table, filesystem types, sizes)
- [x] Win11 ISO detection (look for `sources/install.wim`, check Windows version metadata)
- [x] `avvio info <iso>` -- print ISO type, detected OS, recommended partition scheme
- [x] `avvio plan <iso> --scheme gpt` -- print proposed partition layout without touching a disk

---

## Disk I/O and formatting -- Complete

Write to USB drives with platform-native disk access.

### Linux
- [x] Enumerate removable block devices via sysfs (`/sys/block/*/removable`)
- [x] Open `/dev/sdX` with `O_DIRECT | O_SYNC`, wipe partition table
- [x] Create MBR/GPT via raw sector writes (no `fdisk`/`parted` dependency)
- [x] Format FAT32 (custom, supports >32 GB), NTFS (via `mkfs.ntfs`)

### macOS
- [x] Enumerate removable disks via `IOKit` / `diskutil list -plist`
- [x] Unmount and open `/dev/rdiskN` for raw writes
- [x] Create MBR/GPT via raw sector writes
- [x] Format FAT32 (custom), use `diskutil` for other filesystems

### Shared
- [x] Progress reporting: bytes written, estimated time, write speed
- [x] Cooperative Ctrl-C cancellation at phase boundaries (no scrub on abort, clean exit)

---

## ISO writing and Win11 bypass -- Complete

The core write path: put an ISO onto a formatted USB and make it bootable.

- [x] **Hybrid ISO write**: sector-by-sector copy for Linux ISOs that support it
- [x] **File-copy write**: extract ISO contents to FAT32/NTFS partition for Windows ISOs
- [x] **EFI boot setup**: populate ESP with correct bootloader chain
- [x] **Win11 bypass patches**:
  - [x] `appraiserres.dll` -> `.bak` + 0-byte stub
  - [x] LabConfig registry triple: BypassTPMCheck, BypassSecureBootCheck, BypassRAMCheck
  - [x] BypassNRO via `reg add` in specialize pass (MS-account bypass)
  - [x] Local account with empty-password technique
  - [x] BitLocker disable (PreventDeviceEncryption + TCGSecurityActivationDisabled)
  - [x] offlineServicing with SanPolicy=4
  - [x] Dynamic `processorArchitecture` from EFI bootloader detection
  - [x] 2023-CA bootloader swap for build >= 26200 (EFI_EX/Fonts_EX extraction)
  - [x] md5sum.txt rehash after all bypass patches
- [x] **WIM splitting**: split `install.wim` > 4 GB into `.swm` parts at 4094 MiB via pure-Rust splitter (solid `.esd` refused)

---

## SIMD-accelerated verification -- Complete

Fast ISO checksums using platform SIMD.

- [x] SHA-256 with SHA-NI intrinsics (x86_64)
- [x] SHA-256 with ARM SHA2 crypto extensions (aarch64)
- [x] Scalar fallback, runtime feature detection
- [x] `avvio verify <iso> --sha256 <hash>`
- [x] Benchmark harness: criterion benches + `avvio benchmark` CLI command (NEON SHA2: 6.5x on Apple Silicon)
- [x] Accelerated block copy: AVX2 non-temporal stores on x86_64, NEON on aarch64

---

## ISO download -- Complete

Download Windows ISOs directly, without a browser or the Microsoft media creation tool.

- [x] Microsoft catalog API client (product edition list, language list, download link generation)
- [x] `avvio download --edition win11 --lang en-us --arch x64 --output ./`
- [x] SHA-256 verification against Microsoft's published hashes
- [x] Resume support for interrupted downloads

---

## TUI (Bubble Tea) -- Complete

- [x] Go Bubble Tea TUI wrapping the Rust CLI via `--json` output
- [x] Device picker, ISO path input, progress bar, safety guards
- [x] Tokyo Night color scheme, two-column layout, animated banner
- [x] Full CLI parity (all parameters accessible through TUI wizards)
- [x] 89 tests (teatest + unit)

---

## UEFI:NTFS dual-partition -- Complete

For Windows ISOs with >4 GB files on GPT: a small FAT32 ESP with a UEFI:NTFS chainloader + a large NTFS data partition holding full Windows files unmodified.

- [x] `LargeFileStrategy::UefiNtfs` in partition planner -- GPT: 260 MB FAT32 ESP + NTFS remainder
- [x] ESP population with arch-aware UEFI:NTFS loader and NTFS driver
- [x] `avvio plan --uefi-ntfs` shows dual-partition layout

---

## Drive safety model -- Complete

Comprehensive drive classification to prevent accidental writes to system or wrong drives.

- [x] `RiskLevel` enum: `Safe`, `Caution`, `Dangerous` with warnings and blocked flag
- [x] System disk detection (NVMe non-removable, model keywords, mount analysis)
- [x] Size heuristics: warn on >200 GB non-removable, block ISO larger than device
- [x] `avvio safety` subcommand with `--json` output
- [ ] Post-write verification: read back written sectors and SHA-256 compare (stretch goal)

---

## Multi-boot support -- Complete

Multiple ISOs on a single USB drive with a boot menu.

- [x] GPT layout: ESP + AVVIO_BOOT + AVVIO_DATA partitions
- [x] Distro-aware GRUB entries: Ubuntu/Pop/Mint (casper), Fedora (dracut), Arch (img_loop), generic (chainloader)
- [x] ISO directory scanning and catalog with size and label
- [x] `avvio multiboot` subcommand -- partition layout and GRUB config
- [ ] `avvio multiboot init/add/list/remove` -- full drive management (needs write path)
- [ ] Persistence support (stretch goal)

---

## Secure Boot -- Complete

Two-tier approach: zero-friction for single-ISO Windows, one-time MOK enrollment for multi-boot GRUB.

### Single-ISO Windows (UEFI:NTFS)
- [x] Microsoft-signed [uefi-ntfs](https://github.com/pbatard/uefi-ntfs) EFI binaries (x64, ia32, aa64)
- [x] Secure Boot just works, no enrollment needed

### Multi-boot GRUB (shim + MOK)
- [x] Distro-signed shim + MokManager
- [x] RSA-2048 signing key pair, `sbsign` integration
- [x] ESP layout: shim -> GRUB -> MokManager + avvio.cer
- [x] First-boot MOK enrollment flow with per-architecture instructions

---

## VM image output -- Complete

Create installer disk images for hypervisors.

### Native formats (pure Rust)
- [x] Raw (.img), Fixed VHD (.vhd), Flat VMDK (.vmdk)
- [x] `--format raw|vhd|vmdk|qcow2|vhdx` flag on `avvio write`
- [x] Auto-detect format from file extension

### Conversion formats (via `qemu-img`)
- [x] QCOW2 (.qcow2), VHDX (.vhdx)
- [x] Detect `qemu-img` at runtime; fallback to raw + conversion instructions
- [ ] OVA (.ova) -- stretch goal

---

## Principles

- **Platform-native where it matters.** Use `ioctl`/`diskutil`/sysfs directly rather than shelling out for core operations.
- **Safety by default.** Refuse to write non-removable devices. Require `--force` for anything risky.
- **SIMD as an optimization, not a requirement.** Scalar fallback for every SIMD path. Runtime detection, not compile-time flags.
- **One binary, no runtime dependencies.** Static linking. No Python, no shell scripts, no external formatters for the common case.

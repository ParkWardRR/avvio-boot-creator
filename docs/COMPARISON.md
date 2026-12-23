# Rufus vs Ventoy vs Avvio

## Feature comparison

| Feature | Rufus | Ventoy | Avvio |
|---|---|---|---|
| **Platform** | Windows only | Linux, Windows | Linux, macOS (x86_64 + ARM) |
| **Single ISO write** | Yes | — | Yes |
| **Multi-boot** | — | Yes (drop ISOs onto partition) | Yes (Ventoy-style GRUB + ISO scan) |
| **VM image output** | VHD (Windows To Go) | — | VHD, VMDK, QCOW2, VHDX, raw |
| **ISO download** | Fido PowerShell script | — | Native HTTP (session handshake, SKU lookup, resume) |
| **Checksum verification** | SHA-256 (Windows CryptoAPI) | md5sum only | SHA-256 (SHA-NI, AVX2, AVX-512, NEON SHA2) |
| | | | |
| **MBR** | Yes | Yes | Yes |
| **GPT** | Yes | Yes | Yes |
| **FAT32 (>32 GB)** | Yes (custom formatter) | — (exFAT for data) | Yes (custom formatter) |
| **NTFS** | Yes | Yes | Yes (via `mkfs.ntfs`) |
| **exFAT** | Yes | Yes | — |
| **WIM splitting** | `wimlib_split` at 4094 MiB | — | Pure-Rust splitter at 4094 MiB |
| | | | |
| **UEFI Secure Boot** | Microsoft-signed UEFI:NTFS | shim + MOK enrollment | Both (UEFI:NTFS for Windows, shim+MOK for multi-boot) |
| **Legacy BIOS** | Yes | Yes | Yes |
| **Win11 bypass** | LabConfig, appraiserres.dll, unattend, setup.exe wrapper | — | LabConfig, appraiserres.dll, BypassNRO, local account, BitLocker disable |
| **2023 Secure Boot CA** | Auto for build >= 26200 | — | `--ms2023-bootloaders` flag |
| | | | |
| **SIMD hashing** | — (OS crypto API) | — | SHA-NI, AVX2, AVX-512, NEON SHA2 (6.5x on Apple Silicon) |
| **Drive safety model** | Basic removable-only check | — | Risk levels (Safe/Caution/Dangerous), warnings, `--force` override |
| **Ctrl-C safe** | Cooperative cancel macro | — | Cooperative signal at every write phase boundary |
| | | | |
| **GUI** | Yes | Yes (web-based) | Web config generator (Svelte 5 + IBM Carbon) |
| **CLI** | Yes (`rufus -i`) | Yes | Yes (14 subcommands, `--json` for scripting) |
| **Config system** | — | — | TOML configs + web config generator |
| **Download catalog** | — | — | 49 sources (Windows, Linux, RPi OS) across 11 categories |

## Summary

Rufus is Windows-only with the richest GUI and broadest filesystem support. Ventoy pioneered multi-boot (just drop ISOs onto a partition) but doesn't do single-ISO writes or VM images. Avvio brings both models to Linux and macOS with SIMD-accelerated hashing, native VM image output, a drive safety model, and a web config generator with 49 download sources.

## Secure Boot

Two-tier approach matching how Rufus and Ventoy handle it:

- **Single-ISO Windows** (UEFI:NTFS path): ships Microsoft-signed `uefi-ntfs` EFI binaries. Secure Boot just works, zero user interaction.
- **Multi-boot GRUB**: ships a distro-signed shim (Microsoft third-party UEFI CA) + MokManager. First boot prompts the user to enroll avvio's signing certificate (one-time per machine). Same approach as Ventoy.

## VM image support

| Hypervisor | Format | Writer | Notes |
|---|---|---|---|
| Hyper-V Gen 1 | `.vhd` | Native Rust | Fixed VHD, raw + 512-byte footer |
| Hyper-V Gen 2 | `.vhdx` | qemu-img | Complex format |
| VMware ESXi / Workstation / Fusion | `.vmdk` | Native Rust | monolithicFlat descriptor + raw |
| Proxmox / QEMU / KVM | `.qcow2` | qemu-img | Also accepts raw directly |
| UTM (macOS) | `.qcow2` | qemu-img | Apple Silicon Macs |
| VirtualBox | `.vhd` / `.vmdk` | Native Rust | Accepts both |

VHD and VMDK are written natively in pure Rust (no external tools). QCOW2 and VHDX shell out to `qemu-img` when available; if not, avvio writes a raw image and prints the conversion command.

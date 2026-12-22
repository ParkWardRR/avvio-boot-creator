# Roadmap

Core features are **complete** — 559 Rust tests across all crates, tested with 9 real ISOs on KVM and Hyper-V. The project is now focused on the web config generator, packaging, and community readiness.

---

## Complete

### ISO parser and partition planner

- [x] ISO 9660 / El Torito parser (read TOC, extract files, detect hybrid vs file-copy)
- [x] Partition plan generator (input: ISO type + target scheme -> output: partition table, filesystem types, sizes)
- [x] Win11 ISO detection (look for `sources/install.wim`, check Windows version metadata)
- [x] `avvio info <iso>` -- print ISO type, detected OS, recommended partition scheme
- [x] `avvio plan <iso> --scheme gpt` -- print proposed partition layout without touching a disk

### Disk I/O and formatting

- [x] Linux: sysfs enumeration, `/dev/sdX` with `O_DIRECT | O_SYNC`, MBR/GPT raw sector writes, FAT32 (custom >32 GB), NTFS (`mkfs.ntfs`)
- [x] macOS: IOKit / `diskutil` enumeration, `/dev/rdiskN` raw writes, MBR/GPT, FAT32 (custom)
- [x] Progress reporting, cooperative Ctrl-C cancellation at phase boundaries

### ISO writing and Win11 bypass

- [x] Hybrid ISO write (sector-by-sector), file-copy write (extract to FAT32/NTFS), EFI boot setup
- [x] Win11 bypass: appraiserres stub, LabConfig registry, BypassNRO, local account, BitLocker disable
- [x] 2023 Secure Boot CA bootloader swap for build >= 26200
- [x] WIM splitting: pure-Rust splitter at 4094 MiB (no wimlib dependency)
- [x] md5sum.txt rehash after all bypass patches

### SIMD-accelerated verification

- [x] SHA-256: SHA-NI (x86_64), AVX-512, AVX2, NEON SHA2 (aarch64), scalar fallback
- [x] Block copy: AVX-512 / AVX2 non-temporal stores (x86_64), NEON (aarch64)
- [x] Runtime feature detection, `avvio verify`, `avvio benchmark`

### ISO download

- [x] Microsoft catalog API client (session handshake, SKU lookup, CDN download with resume)
- [x] `avvio download --edition win11 --lang en-us --arch x64 --output ./`
- [x] SHA-256 verification against Microsoft's published hashes

### UEFI:NTFS dual-partition

- [x] FAT32 ESP + NTFS data partition for Windows ISOs with >4 GB files
- [x] Arch-aware UEFI:NTFS loader and NTFS driver

### Drive safety model

- [x] Risk levels (Safe / Caution / Dangerous), system disk detection, size heuristics
- [x] `avvio safety` subcommand with `--json` output

### Multi-boot support

- [x] GPT: ESP + AVVIO_BOOT + AVVIO_DATA partitions
- [x] Distro-aware GRUB entries (casper, dracut, img_loop, chainloader)
- [x] ISO directory scanning, `avvio multiboot` subcommand

### Secure Boot

- [x] Single-ISO Windows: Microsoft-signed UEFI:NTFS (zero friction)
- [x] Multi-boot GRUB: distro-signed shim + MokManager + RSA-2048 signing

### VM image output

- [x] Native: raw, VHD, VMDK (pure Rust)
- [x] Conversion: QCOW2, VHDX (via `qemu-img` with fallback)

---

## In Progress

### Web config generator — Svelte 5 + IBM Carbon

Replace the Go Bubble Tea TUI with a pure-Rust architecture: TOML config files + a lightweight web UI for config creation.

- [x] Delete Go TUI, remove Go dependency entirely
- [x] TOML config system: `avvio apply config.toml`, `avvio config init`
- [x] `avvio config open` — serves embedded Svelte 5 / IBM Carbon web UI on localhost:7700
- [x] Source picker with directory scanning and auto-detection
- [x] ISO auto-detection banner (OS, boot type, size, recommendations)
- [x] Target picker with USB device enumeration and destination presets
- [x] Workflow options (Win11 bypass, 2023 CA toggles) conditioned on detected ISO
- [x] Advanced options (image format, size, force mode) behind collapsible
- [x] Live TOML preview with syntax highlighting
- [x] Command preview with --dry-run and --verbose toggles
- [x] Prominent Download TOML CTA button
- [x] 58 Playwright tests passing
- [ ] Port web config generator and TOML system to public repo (scrub + merge)
- [ ] Update public repo README (remove Go TUI references, add web config docs)
- [ ] Update public repo badges and architecture diagram

---

## Next Up

### Packaging and distribution

- [ ] GitHub Actions CI pipeline (build + test on Linux x86_64, Linux aarch64, macOS x86_64, macOS aarch64)
- [ ] Release binaries — `cargo-dist` or cross-compiled tarballs for all 4 targets
- [ ] Homebrew formula (`brew install avvio`)
- [ ] AUR package
- [ ] `.deb` / `.rpm` packages via `cargo-deb` / `cargo-generate-rpm`
- [ ] Nix flake

### Post-write verification

- [ ] Read back written sectors and SHA-256 compare against source
- [ ] Verify boot sector and partition table integrity

### Multi-boot drive management

- [ ] `avvio multiboot init/add/list/remove` — full drive management with write path
- [ ] Persistence support (casper-rw, overlay)

### Web config generator polish

- [ ] Dark mode toggle (Carbon supports dark theme)
- [ ] Drag-and-drop ISO file selection
- [ ] Progress display during `avvio apply` via WebSocket or SSE
- [ ] Config file templates for common scenarios (Win11, Ubuntu, multi-boot)

### GPU hashing

- [ ] Metal SHA-256 for multi-buffer verification on macOS
- [ ] CUDA SHA-256 for NVIDIA GPUs (sm_50+ / Maxwell+)
- [ ] Benchmark integration for GPU backends

### Stretch goals

- [ ] OVA image output
- [ ] Windows support (Windows as a host, not just target ISOs)
- [ ] GUI (native or Tauri) alongside CLI + web config
- [ ] Ventoy compatibility mode (read existing Ventoy drives)

---

## Principles

- **Platform-native where it matters.** Use `ioctl`/`diskutil`/sysfs directly rather than shelling out for core operations.
- **Safety by default.** Refuse to write non-removable devices. Require `--force` for anything risky.
- **SIMD as an optimization, not a requirement.** Scalar fallback for every SIMD path. Runtime detection, not compile-time flags.
- **One binary, no runtime dependencies.** Static linking. No Python, no shell scripts, no external formatters for the common case.
- **Config-driven workflow.** TOML config files as the bridge between the web UI and the CLI — human-readable, version-controllable, scriptable.

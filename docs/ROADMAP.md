# Roadmap

Current state and planned development for avvio.

## Completed

### Core write pipeline
- [x] ISO 9660 parser with El Torito boot catalog detection
- [x] GPT and MBR partition table generation
- [x] Custom FAT32 formatter (supports >32 GB volumes)
- [x] File extraction from ISO to target filesystem
- [x] NTFS formatting via `mkfs.ntfs`
- [x] Raw disk I/O on Linux (`/dev/sdX`, `O_SYNC`) and macOS (`/dev/rdiskN`)
- [x] Cooperative Ctrl-C handling at every phase boundary

### Windows support
- [x] Windows 11 requirement bypass (LabConfig, appraiserres.dll, BypassNRO, local account, BitLocker disable)
- [x] WIM splitting at 4094 MiB (pure Rust, no wimlib dependency)
- [x] UEFI:NTFS dual-partition layout (FAT32 ESP + NTFS data)
- [x] 2023 Secure Boot CA bootloader swap (`--ms2023-bootloaders`)
- [x] md5sum manifest rehash after all patches
- [x] Native Windows ISO download (Microsoft catalog API, session handshake, SKU lookup, resume)

### VM image output
- [x] VHD (native Rust -- raw + 512-byte conectix footer)
- [x] VMDK (native Rust -- monolithicFlat descriptor + raw data)
- [x] QCOW2 (via `qemu-img`, with fallback to raw + conversion command)
- [x] VHDX (via `qemu-img`)
- [x] Raw image files

### SIMD acceleration
- [x] SHA-NI intrinsics on x86_64
- [x] AVX2 SHA-256 on x86_64
- [x] AVX-512 SHA-256 on x86_64
- [x] NEON SHA2 crypto extensions on aarch64 (6.5x speedup on Apple Silicon)
- [x] AVX2 non-temporal block copy on x86_64
- [x] NEON block copy on aarch64
- [x] Runtime CPU feature detection with scalar fallback
- [x] Criterion benchmarks

### Multi-boot
- [x] GRUB loopback boot with ISO scan
- [x] Distro-aware menu entry generation
- [x] Secure Boot via shim + MOK enrollment

### Drive safety
- [x] Risk level assessment (Safe / Caution / Dangerous)
- [x] Removable device detection (Linux sysfs, macOS diskutil)
- [x] `--force` override with explicit confirmation

### Web config generator
- [x] Svelte 5 + IBM Carbon design system (dark theme)
- [x] Single HTML page embedded in Rust binary via `include_str!`
- [x] 49 download sources across 11 categories
- [x] Raspberry Pi OS boot config (hostname, SSH, WiFi, timezone, keyboard, locale) for Pi 1--5 and Pi Zero
- [x] Auto-detection of ISO type, OS, and boot mode
- [x] USB device enumeration with safety indicators
- [x] Live TOML preview with syntax highlighting
- [x] Target presets (USB, SD card, desktop, downloads, /tmp, custom)
- [x] VM image format selection (VHD, VMDK, QCOW2, VHDX, raw)
- [x] One-click TOML download and CLI command copy

### TOML config workflow
- [x] `avvio config init` -- generate template config
- [x] `avvio config open` -- serve web UI on localhost
- [x] `avvio apply config.toml` -- validate and execute config
- [x] `--dry-run` and `--verbose` flags for safe validation

### CLI (14 subcommands)
- [x] `info` -- ISO analysis with OS detection
- [x] `layout` -- partition layout preview (read-only)
- [x] `devices` -- USB device enumeration
- [x] `write` -- write ISO to target
- [x] `verify` -- SHA-256 checksum verification
- [x] `download` -- Windows ISO download
- [x] `benchmark` -- SIMD performance benchmarks
- [x] `safety` -- drive safety assessment
- [x] `multiboot` -- multi-boot USB management
- [x] `test-boot` -- QEMU/KVM headless boot testing
- [x] `apply` -- TOML config execution
- [x] `config` -- config generation and web UI
- [x] `mcp` -- Model Context Protocol server for AI agents
- [x] `--json` output for all inspection commands

### AI agent integration
- [x] MCP server (`avvio mcp`) with 6 tools: info, layout, devices, verify, benchmark, safety
- [x] `AGENTS.md` -- instructions for AI coding agents (Claude Code, Cursor, Copilot, Gemini, Codex)
- [x] `llms.txt` -- project summary for LLM consumption
- [x] `.github/copilot-instructions.md` -- GitHub Copilot project context
- [x] `.cursor/rules/avvio.mdc` -- Cursor project rules

### Testing
- [x] 559 Rust unit and integration tests (avvio-core 338, avvio-cli 87, avvio-platform 73, avvio-simd 61)
- [x] 91 Playwright tests for web config generator
- [x] Real-ISO testing against Alpine, Debian, Fedora, Ubuntu, Windows 11, Windows Server, RPi OS, Proxmox, AlmaLinux, Arc Loader
- [x] VHD/VMDK/raw image format verification with real ISO data
- [x] Cross-platform CI on x86_64 (Linux) and aarch64 (macOS)

## In Progress

### Raspberry Pi OS write pipeline
- [ ] `.img.xz` decompression (xz streaming decoder)
- [ ] Direct `dd`-style image write for RPi OS images
- [ ] First-boot config injection (`userconf.txt`, `wpa_supplicant.conf`, `ssh`, `config.txt`)
- [ ] RPi-specific partition resizing

### Download automation
- [ ] `avvio download` for Linux ISOs (not just Windows)
- [ ] Checksum auto-fetch from distro mirrors
- [ ] Resume support for interrupted downloads

## Planned

### Distribution and packaging
- [ ] Pre-built binaries for Linux x86_64 and aarch64
- [ ] Pre-built binaries for macOS x86_64 and aarch64 (universal binary)
- [ ] Homebrew formula
- [ ] AUR package
- [ ] Deb/RPM packages
- [ ] Snap / Flatpak

### GUI
- [ ] Native desktop GUI (Tauri or similar)
- [ ] Drag-and-drop ISO selection
- [ ] Real-time write progress with speed graph

### Persistence and data
- [ ] Persistent partition support (Ventoy-style data partition alongside ISOs)
- [ ] Live USB with writable overlay

### Additional formats
- [ ] exFAT filesystem support
- [ ] Btrfs formatting for large Linux installations
- [ ] ISO creation (not just writing)

### Advanced features
- [ ] Network boot (PXE/iPXE) USB creation
- [ ] Automated unattended install injection (preseed, kickstart, cloud-init)
- [ ] Checksum database with known-good hash verification
- [ ] Plugin system for distro-specific customizations

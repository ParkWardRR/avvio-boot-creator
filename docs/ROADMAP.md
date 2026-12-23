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
- [x] RPi hardware config page (I2C, SPI, serial, camera, 1-Wire toggles, passwordless sudo)
- [x] Windows unattended install config page (locale, timezone, skip OOBE, auto-login)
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
- [x] MCP server (`avvio mcp`) with 8 tools: info, layout, devices, verify, benchmark, safety, list-distros, resolve-download
- [x] `AGENTS.md` -- instructions for AI coding agents (Claude Code, Cursor, Copilot, Gemini, Codex)
- [x] `llms.txt` -- project summary for LLM consumption
- [x] `.github/copilot-instructions.md` -- GitHub Copilot project context
- [x] `.cursor/rules/avvio.mdc` -- Cursor project rules

### Raspberry Pi OS write pipeline
- [x] `.img.xz` streaming decompression via `xz2` crate
- [x] Direct `dd`-style image write for RPi OS images
- [x] First-boot config injection (`firstrun.sh`, `ssh`, `wpa_supplicant.conf`, `userconf.txt`)
- [x] RPi boot config from TOML `[rpi]` section (hostname, SSH, Wi-Fi, locale, timezone, keyboard)
- [x] `rpi-preseed.toml` format for Trixie images (auto-detected by release)
- [x] `config.txt` hardware interface generation (I2C, SPI, serial, camera, 1-Wire)
- [x] NetworkManager WiFi connection files (NM replaces wpa_supplicant on modern RPi OS)
- [x] Passwordless sudo option
- [x] Expanded download catalog: 13 RPi OS URLs (Trixie + Bookworm, arm64 + armhf, desktop/lite/full/x86)

### Linux ISO download
- [x] `avvio download --distro` for 9 Linux distros (Ubuntu, Ubuntu Server, Debian, Fedora, Arch, Alpine, Mint, RPi OS, RPi OS Lite)
- [x] Static mirror catalog with real URLs and architecture variants
- [x] Checksum auto-fetch from distro mirrors (SHA-256)
- [x] `--list-distros` flag for catalog browsing
- [x] Expanded RPi OS catalog: 4 variants (desktop, lite, full, x86) × Trixie/Bookworm × arm64/armhf

### Unattended install injection
- [x] Preseed (Debian/Ubuntu) with partitioning, locale, user, package selection
- [x] Kickstart (Fedora/RHEL) with timezone, root password, partition layout
- [x] Cloud-init (Ubuntu Server, others) with users, packages, SSH keys, runcmd
- [x] Auto-detection of format from OS type
- [x] SHA-256 crypt ($5$) password hashing with random salt
- [x] `--unattend` flag on `avvio write`

### Distribution and packaging
- [x] Forgejo CI on fucina (build, test, Playwright, tag-triggered release)
- [x] Release build script (`ci/build-release.sh`) with tarball generation
- [x] Homebrew formula (`packaging/homebrew/avvio.rb`)
- [x] AUR PKGBUILD (`packaging/aur/PKGBUILD`)
- [x] Deb packaging (`packaging/deb/`)
- [x] RPM spec (`packaging/rpm/avvio.spec`)

### Testing
- [x] 682 Rust unit and integration tests on Linux (avvio-core 460, avvio-cli 87, avvio-platform 74, avvio-simd 61)
- [x] 672 Rust tests on macOS (avvio-simd has 51 on macOS vs 61 on Linux)
- [x] 91 Playwright tests for web config generator
- [x] Real-ISO testing against Alpine, Debian, Fedora, Ubuntu, Windows 11, Windows Server, RPi OS, Proxmox, AlmaLinux, Arc Loader
- [x] VHD/VMDK/raw image format verification with real ISO data
- [x] E2E test suite (`tests/e2e-zagato.sh`) covering write, QEMU boot, VHD/VMDK, edge cases
- [x] Forgejo CI on fucina (self-hosted x86_64)

## Planned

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
- [ ] Checksum database with known-good hash verification
- [ ] Plugin system for distro-specific customizations
- [ ] Resume support for interrupted downloads

### Packaging
- [ ] Pre-built binaries for Linux x86_64 and aarch64
- [ ] Pre-built binaries for macOS x86_64 and aarch64 (universal binary)
- [ ] Snap / Flatpak

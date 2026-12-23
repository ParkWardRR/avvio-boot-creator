# Windows 11 Support

Avvio provides comprehensive Windows 11 USB creation for Linux and macOS, covering the full pipeline: ISO download, partition layout, requirement bypass, WIM splitting, UEFI:NTFS boot, 2023 Secure Boot CA, and checksum integrity.

## Table of Contents

- [Quick Start](#quick-start)
- [ISO Download](#iso-download)
- [Partition Strategies](#partition-strategies)
- [Win11 Requirement Bypass](#win11-requirement-bypass)
- [WIM Splitting](#wim-splitting)
- [UEFI:NTFS Dual-Partition](#uefintfs-dual-partition)
- [2023 Secure Boot CA Bootloaders](#2023-secure-boot-ca-bootloaders)
- [Checksum Integrity](#checksum-integrity)
- [CLI Reference](#cli-reference)
- [Architecture Details](#architecture-details)

---

## Quick Start

```sh
# Download Windows 11 ISO
avvio download --edition win11 --lang English --arch x64 --output ./

# Write to USB with all bypasses enabled (default)
sudo avvio write Win11_English_x64.iso /dev/sdX --scheme gpt --win11-bypass

# Write to USB with 2023 Secure Boot CA (builds >= 26200)
sudo avvio write Win11_English_x64.iso /dev/sdX --scheme gpt --win11-bypass --ms2023-bootloaders

# Create a Hyper-V VM image instead of a USB
avvio write Win11_English_x64.iso win11.vhd --format vhd --image-size-gb 16

# Verify the ISO before writing
avvio verify Win11_English_x64.iso --sha256 <expected_hash>
```

---

## ISO Download

Avvio downloads Windows ISOs directly from Microsoft's CDN without needing a browser, the Media Creation Tool, or PowerShell.

### How it works

The download flow uses Microsoft's software-download-connector API:

1. **Session registration** -- generate a UUID, register with Microsoft's telemetry service (`vlscppe.microsoft.com`)
2. **Telemetry handshake** -- fetch `mdt.js`, extract the `w` token and `rticks` timestamp, echo them back
3. **SKU lookup** -- query available languages for the chosen edition (Win11/Win10) and architecture (x64/ARM64)
4. **Download link** -- request a time-limited CDN download URL for the selected SKU

### Supported editions

| Edition | Architectures |
|---|---|
| Windows 11 | x64, ARM64 |
| Windows 10 | x64 |

### Commands

```sh
# List available editions
avvio download --list-editions

# List available languages for an edition
avvio download --list-languages --edition win11 --arch x64

# Download with resume support (re-run the same command if interrupted)
avvio download --edition win11 --lang English --arch x64 --output ./
```

The download supports HTTP range requests -- if interrupted, re-running the same command resumes from where it left off.

---

## Partition Strategies

Windows 11 ISOs contain `sources/install.wim`, which is typically 5-7 GB. Since FAT32 has a 4 GB per-file limit, avvio must handle this. Two strategies are available:

### Strategy 1: WIM Splitting (default for MBR)

Split `install.wim` into `install.swm` + `install2.swm` + ... parts at 4094 MiB each. Everything stays on a single FAT32 partition. Windows Setup natively recognizes `.swm` split sets.

```
MBR:
  Partition 1: FAT32 (entire drive)
    /sources/install.swm      (part 1, ≤ 4094 MiB)
    /sources/install2.swm     (part 2, ≤ 4094 MiB)
    /sources/install3.swm     (part 3, remainder)
    /efi/boot/boot<arch>.efi  (Windows bootloader)
    ... (rest of ISO contents)
```

### Strategy 2: UEFI:NTFS Dual-Partition (default for GPT)

Use two partitions: a small FAT32 ESP with a UEFI:NTFS chainloader, and a large NTFS data partition that holds the full Windows files unmodified. No splitting needed.

```
GPT:
  Partition 1: FAT32 ESP (260 MB)
    /efi/boot/boot<arch>.efi       (UEFI:NTFS loader)
    /efi/rufus/ntfs_<arch>.efi     (NTFS filesystem driver)
  Partition 2: NTFS (remainder)
    /sources/install.wim           (full, unmodified)
    /efi/microsoft/boot/bcd        (Windows boot config)
    ... (rest of ISO contents)
```

The UEFI firmware boots from the FAT32 ESP, the UEFI:NTFS driver provides NTFS read access, and the firmware then chainloads the Windows bootloader from the NTFS partition.

### Preview a plan before writing

```sh
# See WIM split layout
avvio layout win11.iso --scheme mbr --drive-size-gb 16

# See UEFI:NTFS dual-partition layout
avvio layout win11.iso --scheme gpt --drive-size-gb 16
```

---

## Win11 Requirement Bypass

Windows 11 enforces hardware requirements (TPM 2.0, Secure Boot, 4 GB RAM, Microsoft account) that many machines don't meet. Avvio patches the installation media to bypass these checks using five independent mechanisms.

### Mechanisms

#### 1. appraiserres.dll stub

The Windows compatibility appraiser (`appraiserres.dll`) is the DLL that checks hardware requirements during setup. Avvio renames the original to `.bak` and replaces it with a 0-byte stub. Setup loads the stub, finds no rules to enforce, and skips all hardware checks.

The file is renamed rather than deleted because Setup re-extracts missing DLLs from `boot.wim` during the install -- a 0-byte file prevents that.

#### 2. LabConfig registry keys (windowsPE pass)

Three registry values under `HKLM\SYSTEM\Setup\LabConfig`, injected via `autounattend.xml` during the windowsPE phase:

| Value | Type | Data | Bypasses |
|---|---|---|---|
| `BypassTPMCheck` | REG_DWORD | 1 | TPM 2.0 requirement |
| `BypassSecureBootCheck` | REG_DWORD | 1 | Secure Boot requirement |
| `BypassRAMCheck` | REG_DWORD | 1 | 4 GB RAM minimum |

These are the same `LabConfig` keys Microsoft uses internally for testing on hardware that doesn't meet requirements.

#### 3. BypassNRO (specialize pass)

```
reg add "HKLM\Software\Microsoft\Windows\CurrentVersion\OOBE" /v BypassNRO /t REG_DWORD /d 1 /f
```

Injected during the `specialize` pass. Removes the mandatory Microsoft account / network requirement during OOBE, allowing offline local account creation.

#### 4. Local account creation (oobeSystem pass)

Creates a local administrator account with an empty-password seed. The password value `UABhAHMAcwB3AG8AcgBkAA==` is the Base64-encoded UTF-16LE string "Password" -- Microsoft's documented way to specify an empty initial password in unattend XML. A `FirstLogonCommands` entry forces a password change and disables password expiry:

```xml
<FirstLogonCommands>
    <SynchronousCommand wcm:action="add">
        <Order>1</Order>
        <CommandLine>net user "Username" /logonpasswordchg:yes</CommandLine>
    </SynchronousCommand>
    <SynchronousCommand wcm:action="add">
        <Order>2</Order>
        <CommandLine>net accounts /maxpwage:unlimited</CommandLine>
    </SynchronousCommand>
</FirstLogonCommands>
```

#### 5. BitLocker disable (oobeSystem pass)

Two components prevent automatic BitLocker encryption on new installs:

| Component | Setting | Effect |
|---|---|---|
| `Microsoft-Windows-SecureStartup-FilterDriver` | `PreventDeviceEncryption = true` | Prevents automatic device encryption |
| `Microsoft-Windows-EnhancedStorage-Adm` | `TCGSecurityActivationDisabled = 1` | Disables TPM-based storage encryption |

### Additional settings

| Setting | Pass | Effect |
|---|---|---|
| `SanPolicy = 4` | offlineServicing | Keeps internal drives offline during install (prevents accidental formatting) |
| `HideEULAPage = true` | oobeSystem | Skips the EULA acceptance screen |
| `HideOnlineAccountScreens = true` | oobeSystem | Hides Microsoft account prompts |
| `HideWirelessSetupInOOBE = true` | oobeSystem | Skips WiFi setup during OOBE |
| `ProtectYourPC = 3` | oobeSystem | Disables "send diagnostic data" prompt |

### Unattend XML placement

Avvio automatically chooses the correct placement:

- **With windowsPE pass** (LabConfig registry keys enabled): `autounattend.xml` at the media root. Windows Setup picks this up automatically during boot.
- **Without windowsPE pass** (only specialize/oobe/offlineServicing): `sources/$OEM$/$$/Panther/unattend.xml`. Setup won't carry a root-level file through to later passes without a windowsPE section, so the `$OEM$` directory structure handles handoff.

### Architecture detection

The `processorArchitecture` attribute in every unattend component must match the target system. Avvio detects the architecture from the EFI bootloader found in the ISO:

| Bootloader | Architecture |
|---|---|
| `bootx64.efi` | amd64 |
| `bootaa64.efi` | arm64 |
| `bootia32.efi` | x86 |
| `bootarm.efi` | arm |

---

## WIM Splitting

Windows Imaging Format (WIM) files over 4 GB can't live on FAT32. Avvio includes a pure-Rust WIM splitter that creates `.swm` split sets without depending on `wimlib` or any external tool.

### How it works

1. Parse the 208-byte WIM header to locate the blob lookup table and XML metadata
2. Walk the lookup table to build an inventory of every resource (file data blob) with its offset, size, and SHA-1
3. Distribute blobs across parts at 4094 MiB boundaries (just under the 4 GB FAT32 limit, leaving room for header/lookup/XML overhead)
4. Write each part: header (with updated `part_number` and `total_parts`), relocated blob data, relocated lookup table, and XML metadata
5. Name the parts `install.swm`, `install2.swm`, `install3.swm`, ...
6. Remove the original `install.wim` (it can't live on FAT32 anyway)

### Limitations

- **Solid resources** (`.esd`-style LZMS compressed runs) cannot be split -- the splitter refuses them and the caller falls back to NTFS (UEFI:NTFS strategy) or `wimlib-imagex split`.
- **Compressed blobs are relocated verbatim** -- no decompression or recompression. This means the splitter doesn't need LZX, XPRESS, or LZMS codecs.

### Standalone usage

```sh
cargo run -p avvio-core --example split_wim -- install.wim
```

---

## UEFI:NTFS Dual-Partition

When using GPT with a Windows ISO that has files > 4 GB, avvio creates a dual-partition layout with the [uefi-ntfs](https://github.com/pbatard/uefi-ntfs) chainloader.

### Boot chain

```
UEFI firmware
  → FAT32 ESP: /efi/boot/boot<arch>.efi (UEFI:NTFS loader)
    → Loads /efi/rufus/ntfs_<arch>.efi (NTFS filesystem driver)
      → Reads NTFS partition
        → Chainloads /efi/microsoft/boot/bootmgfw.efi (Windows Boot Manager)
```

### ESP layout

```
/efi/
  boot/
    boot<arch>.efi          UEFI:NTFS loader (Microsoft-signed)
  rufus/
    ntfs_<arch>.efi         NTFS filesystem driver (Microsoft-signed)
```

The UEFI:NTFS binaries are signed by Microsoft's UEFI CA, so Secure Boot works without any user enrollment.

### Architecture support

| Architecture | Loader | Driver | Secure Boot |
|---|---|---|---|
| x64 | `bootx64.efi` | `ntfs_x64.efi` | Yes |
| ia32 | `bootia32.efi` | `ntfs_ia32.efi` | Yes |
| aa64 | `bootaa64.efi` | `ntfs_aa64.efi` | Yes |
| arm | `bootarm.efi` | `ntfs_arm.efi` | No (Microsoft won't sign arm32) |

### Supplying the binaries

Avvio does not bundle the UEFI:NTFS binaries (they're separately licensed). Download them from [pbatard/uefi-ntfs](https://github.com/pbatard/uefi-ntfs/releases) and pass the directory:

```sh
sudo avvio write win11.iso /dev/sdX --scheme gpt --uefi-ntfs-dir ./uefi-ntfs-binaries/
```

---

## 2023 Secure Boot CA Bootloaders

Starting with Windows 11 build 26200 (24H2), Microsoft ships new bootloaders signed with the **Windows UEFI CA 2023** certificate. Older media still ships bootloaders signed with the 2011 CA, which is being phased out.

The `--ms2023-bootloaders` flag tells avvio to extract the `_EX` (extended/updated) bootloaders from `sources/boot.wim` and swap them onto the media.

### What gets swapped

| Source (in boot.wim, image 2) | Target (on media) |
|---|---|
| `Windows/Boot/EFI_EX/bootmgfw_EX.efi` | `efi/boot/boot<arch>.efi` (first existing arch only) |
| `Windows/Boot/EFI_EX/bootmgr_EX.efi` | `bootmgr.efi` (when the _EX version exists) |
| `Windows/Boot/Fonts_EX/*.ttf` | `efi/microsoft/boot/fonts/*.ttf` (with `_EX` stripped) |

### Arch priority

When multiple architectures exist on the media (e.g. both `bootia32.efi` and `bootx64.efi`), only the **first** one in priority order is replaced:

```
ia32 → x64 → arm → aa64
```

This matches the expected behavior for multi-arch media.

### Requirements

- `wimlib-imagex` must be installed (the built-in WIM layer parses headers and splits but doesn't decompress boot.wim resources)
- The ISO must be build >= 26200 to contain `EFI_EX`/`Fonts_EX` directories

### md5sum rehash

After swapping bootloaders, avvio rehashes every modified file in the media's `md5sum.txt` or `MD5SUMS` manifest (if present). The original hash is replaced in-place with the new MD5; files not in the manifest (or media without a manifest) are unaffected.

---

## Checksum Integrity

Avvio maintains media integrity after all patches:

1. **appraiserres.dll** -- renamed to `.bak`, stub created, rehashed in manifest
2. **autounattend.xml / unattend.xml** -- new file, skipped (not in original manifest)
3. **2023-CA bootloaders** -- replaced files rehashed in manifest
4. **WIM split parts** -- the split `.swm` files are new and not in the original manifest

The manifest format is GNU coreutils `md5sum`: `<32 hex chars>  <path>`. Only the first matching line for each path is updated; duplicates are left unchanged.

---

## CLI Reference

### Write with bypass

```sh
# All bypasses enabled (default when --win11-bypass is set)
sudo avvio write win11.iso /dev/sdX --scheme gpt --win11-bypass

# Selective bypasses via the TUI (--win11-bypass enables all by default)
# Use the TUI for fine-grained toggle control over individual mechanisms
```

### Plan preview

```sh
# Show what would happen without writing
avvio layout win11.iso --scheme gpt --drive-size-gb 32

# JSON output for scripting
avvio layout win11.iso --scheme gpt --drive-size-gb 32 --json
```

### Verify before writing

```sh
avvio verify win11.iso --sha256 <expected_hash>
```

### Download + write pipeline

```sh
avvio download --edition win11 --lang English --arch x64 --output ./
sudo avvio write Win11_English_x64.iso /dev/sdX --scheme gpt --win11-bypass
```

### VM images

```sh
# Hyper-V (Gen 1)
avvio write win11.iso win11.vhd --format vhd --image-size-gb 16

# Hyper-V (Gen 2)
avvio write win11.iso win11.vhdx --format vhdx --image-size-gb 16

# VMware
avvio write win11.iso win11.vmdk --format vmdk --image-size-gb 16

# Proxmox / QEMU
avvio write win11.iso win11.qcow2 --format qcow2 --image-size-gb 16
```

---

## Architecture Details

### Unattend XML generation

The `Win11BypassOptions` struct controls which mechanisms are enabled:

| Field | Default | Mechanism |
|---|---|---|
| `bypass_tpm` | true | LabConfig `BypassTPMCheck` |
| `bypass_secure_boot` | true | LabConfig `BypassSecureBootCheck` |
| `bypass_ram` | true | LabConfig `BypassRAMCheck` |
| `bypass_nro` | true | OOBE `BypassNRO` registry key |
| `stub_appraiserres` | true | 0-byte `appraiserres.dll` |
| `local_account` | None | Local admin account in oobeSystem |
| `disable_data_collection` | true | Hide EULA, online screens, telemetry |
| `disable_bitlocker` | true | Prevent automatic device encryption |
| `offline_internal_drives` | true | SanPolicy=4 (keep internal drives offline) |

### Unattend pass mapping

```
windowsPE     → LabConfig registry keys (TPM, Secure Boot, RAM)
specialize    → BypassNRO
oobeSystem    → Data collection, local account, BitLocker
offlineServicing → SanPolicy (internal drives offline)
```

### File layout after bypass

```
/autounattend.xml                           (when windowsPE pass is present)
  OR
/sources/$OEM$/$$/Panther/unattend.xml      (when no windowsPE pass)

/sources/appraiserres.dll                   (0-byte stub)
/sources/appraiserres.dll.bak               (original, renamed)
```

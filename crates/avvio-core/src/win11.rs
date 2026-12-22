use crate::error::{Error, Result};
use crate::iso::EfiArch;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Win11BypassOptions {
    pub bypass_tpm: bool,
    pub bypass_secure_boot: bool,
    pub bypass_ram: bool,
    pub bypass_nro: bool,
    pub local_account: Option<LocalAccount>,
    pub disable_data_collection: bool,
    pub disable_bitlocker: bool,
    pub offline_internal_drives: bool,
    pub stub_appraiserres: bool,
    pub arch: EfiArch,
}

#[derive(Debug, Clone)]
pub struct LocalAccount {
    pub username: String,
}

impl Default for Win11BypassOptions {
    fn default() -> Self {
        Self {
            bypass_tpm: true,
            bypass_secure_boot: true,
            bypass_ram: true,
            bypass_nro: true,
            local_account: None,
            disable_data_collection: true,
            disable_bitlocker: true,
            offline_internal_drives: true,
            stub_appraiserres: true,
            arch: EfiArch::Amd64,
        }
    }
}

pub fn generate_unattend_xml(opts: &Win11BypassOptions) -> String {
    let arch = opts.arch.unattend_name();
    let pkt = "31bf3856ad364e35";

    let mut settings_passes = String::new();

    let has_labconfig = opts.bypass_tpm || opts.bypass_secure_boot || opts.bypass_ram;
    if has_labconfig {
        let mut commands = Vec::new();
        let mut order = 1u32;

        if opts.bypass_tpm {
            commands.push(format!(
                "                    <RunSynchronousCommand wcm:action=\"add\">\
                \n                        <Order>{order}</Order>\
                \n                        <Path>reg add HKLM\\SYSTEM\\Setup\\LabConfig /v BypassTPMCheck /t REG_DWORD /d 1 /f</Path>\
                \n                    </RunSynchronousCommand>"
            ));
            order += 1;
        }
        if opts.bypass_secure_boot {
            commands.push(format!(
                "                    <RunSynchronousCommand wcm:action=\"add\">\
                \n                        <Order>{order}</Order>\
                \n                        <Path>reg add HKLM\\SYSTEM\\Setup\\LabConfig /v BypassSecureBootCheck /t REG_DWORD /d 1 /f</Path>\
                \n                    </RunSynchronousCommand>"
            ));
            order += 1;
        }
        if opts.bypass_ram {
            commands.push(format!(
                "                    <RunSynchronousCommand wcm:action=\"add\">\
                \n                        <Order>{order}</Order>\
                \n                        <Path>reg add HKLM\\SYSTEM\\Setup\\LabConfig /v BypassRAMCheck /t REG_DWORD /d 1 /f</Path>\
                \n                    </RunSynchronousCommand>"
            ));
            let _ = order;
        }

        let commands_joined = commands.join("\n");
        settings_passes.push_str(&format!(
            r#"
    <settings pass="windowsPE">
        <component name="Microsoft-Windows-Setup" processorArchitecture="{arch}" publicKeyToken="{pkt}" language="neutral" versionScope="nonSxS" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
            <RunSynchronous>
{commands_joined}
            </RunSynchronous>
        </component>
    </settings>"#
        ));
    }

    let has_specialize = opts.bypass_nro;
    if has_specialize {
        let mut commands = Vec::new();
        let order = 1u32;

        if opts.bypass_nro {
            commands.push(format!(
                "                    <RunSynchronousCommand wcm:action=\"add\">\
                \n                        <Order>{order}</Order>\
                \n                        <Path>reg add \"HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\OOBE\" /v BypassNRO /t REG_DWORD /d 1 /f</Path>\
                \n                    </RunSynchronousCommand>"
            ));
        }

        let commands_joined = commands.join("\n");
        settings_passes.push_str(&format!(
            r#"
    <settings pass="specialize">
        <component name="Microsoft-Windows-Deployment" processorArchitecture="{arch}" publicKeyToken="{pkt}" language="neutral" versionScope="nonSxS" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
            <RunSynchronous>
{commands_joined}
            </RunSynchronous>
        </component>
    </settings>"#
        ));
    }

    let has_oobe = opts.disable_data_collection
        || opts.local_account.is_some()
        || opts.disable_bitlocker;
    if has_oobe {
        let mut shell_parts = Vec::new();

        if opts.disable_data_collection {
            shell_parts.push(format!(
                r#"            <OOBE>
                <HideEULAPage>true</HideEULAPage>
                <HideOnlineAccountScreens>true</HideOnlineAccountScreens>
                <HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE>
                <ProtectYourPC>3</ProtectYourPC>
            </OOBE>"#
            ));
        }

        if let Some(ref acct) = opts.local_account {
            let name = &acct.username;
            // Base64 of UTF-16LE "Password" — Microsoft's way to get an empty password
            let password_b64 = "UABhAHMAcwB3AG8AcgBkAA==";
            shell_parts.push(format!(
                r#"            <UserAccounts>
                <LocalAccounts>
                    <LocalAccount wcm:action="add">
                        <Name>{name}</Name>
                        <Group>Administrators;Power Users</Group>
                        <Password>
                            <Value>{password_b64}</Value>
                            <PlainText>false</PlainText>
                        </Password>
                    </LocalAccount>
                </LocalAccounts>
            </UserAccounts>
            <FirstLogonCommands>
                <SynchronousCommand wcm:action="add">
                    <Order>1</Order>
                    <CommandLine>net user "{name}" /logonpasswordchg:yes</CommandLine>
                </SynchronousCommand>
                <SynchronousCommand wcm:action="add">
                    <Order>2</Order>
                    <CommandLine>net accounts /maxpwage:unlimited</CommandLine>
                </SynchronousCommand>
            </FirstLogonCommands>"#
            ));
        }

        let shell_content = shell_parts.join("\n");
        let mut oobe_components = format!(
            r#"
        <component name="Microsoft-Windows-Shell-Setup" processorArchitecture="{arch}" publicKeyToken="{pkt}" language="neutral" versionScope="nonSxS" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
{shell_content}
        </component>"#
        );

        if opts.disable_bitlocker {
            oobe_components.push_str(&format!(
                r#"
        <component name="Microsoft-Windows-SecureStartup-FilterDriver" processorArchitecture="{arch}" publicKeyToken="{pkt}" language="neutral" versionScope="nonSxS">
            <PreventDeviceEncryption>true</PreventDeviceEncryption>
        </component>
        <component name="Microsoft-Windows-EnhancedStorage-Adm" processorArchitecture="{arch}" publicKeyToken="{pkt}" language="neutral" versionScope="nonSxS">
            <TCGSecurityActivationDisabled>1</TCGSecurityActivationDisabled>
        </component>"#
            ));
        }

        settings_passes.push_str(&format!(
            r#"
    <settings pass="oobeSystem">{oobe_components}
    </settings>"#
        ));
    }

    if opts.offline_internal_drives {
        settings_passes.push_str(&format!(
            r#"
    <settings pass="offlineServicing">
        <component name="Microsoft-Windows-PartitionManager" processorArchitecture="{arch}" publicKeyToken="{pkt}" language="neutral" versionScope="nonSxS">
            <SanPolicy>4</SanPolicy>
        </component>
    </settings>"#
        ));
    }

    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend">{settings_passes}
</unattend>
"#
    )
}

pub fn apply_bypass_to_extracted_files(
    dest_dir: &Path,
    opts: &Win11BypassOptions,
) -> Result<Vec<String>> {
    let mut actions = Vec::new();
    let mut modified: Vec<String> = Vec::new();

    if opts.stub_appraiserres {
        let sources = dest_dir.join("sources");
        if !sources.exists() {
            fs::create_dir_all(&sources).map_err(Error::Io)?;
        }
        let dll_path = sources.join("appraiserres.dll");
        let bak_path = sources.join("appraiserres.dll.bak");
        if dll_path.exists() {
            fs::rename(&dll_path, &bak_path).map_err(Error::Io)?;
            actions.push("renamed sources/appraiserres.dll → .bak".into());
        }
        fs::write(&dll_path, &[]).map_err(Error::Io)?;
        actions.push("created sources/appraiserres.dll stub (0 bytes)".into());
        modified.push("sources/appraiserres.dll".into());
    }

    let any_bypass = opts.bypass_tpm
        || opts.bypass_secure_boot
        || opts.bypass_ram
        || opts.bypass_nro
        || opts.disable_data_collection
        || opts.local_account.is_some()
        || opts.disable_bitlocker
        || opts.offline_internal_drives;

    if any_bypass {
        let xml = generate_unattend_xml(opts);
        let has_windowspe = opts.bypass_tpm || opts.bypass_secure_boot || opts.bypass_ram;

        if has_windowspe {
            let autounattend = dest_dir.join("autounattend.xml");
            fs::write(&autounattend, xml.as_bytes()).map_err(Error::Io)?;
            actions.push("wrote autounattend.xml (windowsPE pass present)".into());
            modified.push("autounattend.xml".into());
        } else {
            // No windowsPE pass — Setup won't carry root Autounattend.xml into
            // Panther for specialize/oobe. Use $OEM$ placement instead.
            let panther = dest_dir.join("sources/$OEM$/$$/Panther");
            fs::create_dir_all(&panther).map_err(Error::Io)?;
            let unattend_path = panther.join("unattend.xml");
            fs::write(&unattend_path, xml.as_bytes()).map_err(Error::Io)?;
            actions.push("wrote sources/$OEM$/$$/Panther/unattend.xml (no windowsPE pass)".into());
            modified.push("sources/$OEM$/$$/Panther/unattend.xml".into());
        }
    }

    // Keep the media's md5sum.txt/MD5SUMS manifest consistent after our patches.
    actions.extend(crate::md5sum::update_md5sum_manifest(dest_dir, &modified)?);

    Ok(actions)
}

fn find_dir_by_name(root: &Path, name: &str) -> Option<std::path::PathBuf> {
    let mut queue = vec![root.to_path_buf()];
    while let Some(dir) = queue.pop() {
        let Ok(read) = fs::read_dir(&dir) else { continue };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(name)
                {
                    return Some(path);
                }
                queue.push(path);
            }
        }
    }
    None
}

/// Replace the media's UEFI bootloaders with the `Windows UEFI CA 2023` signed
/// `_EX` variants from `sources/boot.wim`.
///
/// The `_EX` files are extracted with an external `wimlib-imagex` (optional —
/// the built-in WIM layer does not decompress); the media-side swap is plain
/// file work. Returns human-readable action lines and rehashes the touched
/// files in any on-media md5sum manifest.
///
/// Swap rules:
/// - `Fonts_EX\*` → `efi\microsoft\boot\fonts\*` with `_EX` stripped from the
///   path (`fonts_EX` → `fonts`, lowercased to match the media layout);
/// - the **first** existing `efi\boot\boot{ia32,x64,arm,aa64}.efi` is
///   overwritten with `EFI_EX\bootmgfw_EX.efi`;
/// - `\bootmgr.efi` is overwritten with `EFI_EX\bootmgr_EX.efi` when the
///   latter exists (26H2 media ships no `bootmgr.efi` in `EFI_EX`).
pub fn swap_ms2023_bootloaders(dest_dir: &Path) -> Result<Vec<String>> {
    let boot_wim = dest_dir.join("sources").join("boot.wim");
    if !boot_wim.is_file() {
        return Err(Error::Unsupported(
            "sources/boot.wim not found — cannot extract 2023-CA bootloaders".into(),
        ));
    }

    let scratch = std::env::temp_dir().join(format!("avvio-ex-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).map_err(Error::Io)?;

    let extract = crate::wim::extract_paths(
        &boot_wim,
        2,
        &["Windows/Boot/EFI_EX", "Windows/Boot/Fonts_EX"],
        &scratch,
    );
    if let Err(e) = extract {
        let _ = fs::remove_dir_all(&scratch);
        return Err(e);
    }

    let efi_ex = find_dir_by_name(&scratch, "EFI_EX");
    let fonts_ex = find_dir_by_name(&scratch, "fonts_EX");
    if efi_ex.is_none() && fonts_ex.is_none() {
        let _ = fs::remove_dir_all(&scratch);
        return Err(Error::Unsupported(
            "boot.wim has no EFI_EX/Fonts_EX directories (build < 26200?)".into(),
        ));
    }

    let result = apply_ex_bootloaders(dest_dir, efi_ex.as_deref(), fonts_ex.as_deref());
    let _ = fs::remove_dir_all(&scratch);
    result
}

/// The media-side half of [`swap_ms2023_bootloaders`]: copy already-extracted
/// `EFI_EX`/`Fonts_EX` trees over the media bootloaders. Split out so tests can
/// drive it without `wimlib-imagex`.
fn apply_ex_bootloaders(
    dest_dir: &Path,
    efi_ex: Option<&Path>,
    fonts_ex: Option<&Path>,
) -> Result<Vec<String>> {
    let mut actions = Vec::new();
    let mut modified: Vec<String> = Vec::new();
    let mut replaced = 0u32;

    // Fonts: Fonts_EX\* → efi\microsoft\boot\fonts\*, "_EX" stripped.
    if let Some(fonts_ex) = fonts_ex {
        let dest_fonts = dest_dir.join("efi").join("microsoft").join("boot").join("fonts");
        fs::create_dir_all(&dest_fonts).map_err(Error::Io)?;
        for entry in fs::read_dir(&fonts_ex).map_err(Error::Io)? {
            let entry = entry.map_err(Error::Io)?;
            if !entry.path().is_file() {
                continue;
            }
            let stripped = entry.file_name().to_string_lossy().replace("_EX", "");
            let target = dest_fonts.join(&stripped);
            fs::copy(entry.path(), &target).map_err(Error::Io)?;
            let rel = format!("efi/microsoft/boot/fonts/{stripped}");
            modified.push(rel.clone());
            actions.push(format!("replaced {rel} with 2023-CA version"));
            replaced += 1;
        }
    }

    // /EFI/Boot/boot###.efi — only the first arch present on the media.
    if let Some(efi_ex) = efi_ex {
        let bootmgfw = efi_ex.join("bootmgfw_EX.efi");
        for arch in ["ia32", "x64", "arm", "aa64"] {
            let target = dest_dir
                .join("efi")
                .join("boot")
                .join(format!("boot{arch}.efi"));
            if target.is_file() && bootmgfw.is_file() {
                fs::copy(&bootmgfw, &target).map_err(Error::Io)?;
                let rel = format!("efi/boot/boot{arch}.efi");
                modified.push(rel.clone());
                actions.push(format!("replaced {rel} with 2023-CA version"));
                replaced += 1;
                break;
            }
        }

        // /bootmgr.efi — only if EFI_EX ships one (26H2 doesn't).
        let bootmgr_ex = efi_ex.join("bootmgr_EX.efi");
        if bootmgr_ex.is_file() {
            let target = dest_dir.join("bootmgr.efi");
            fs::copy(&bootmgr_ex, &target).map_err(Error::Io)?;
            modified.push("bootmgr.efi".into());
            actions.push("replaced bootmgr.efi with 2023-CA version".into());
            replaced += 1;
        }
    }

    if replaced == 0 {
        return Err(Error::Unsupported(
            "no media bootloaders found to replace with 2023-CA versions".into(),
        ));
    }

    actions.extend(crate::md5sum::update_md5sum_manifest(dest_dir, &modified)?);
    Ok(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_enable_core_bypasses() {
        let opts = Win11BypassOptions::default();
        assert!(opts.bypass_tpm);
        assert!(opts.bypass_secure_boot);
        assert!(opts.bypass_ram);
        assert!(opts.bypass_nro);
        assert!(opts.stub_appraiserres);
        assert!(opts.disable_data_collection);
        assert!(opts.disable_bitlocker);
        assert!(opts.offline_internal_drives);
        assert!(opts.local_account.is_none());
    }

    #[test]
    fn unattend_has_correct_passes() {
        let opts = Win11BypassOptions::default();
        let xml = generate_unattend_xml(&opts);

        assert!(xml.contains("windowsPE"));
        assert!(xml.contains("specialize"));
        assert!(xml.contains("oobeSystem"));
        assert!(xml.contains("offlineServicing"));
        assert!(xml.contains("BypassTPMCheck"));
        assert!(xml.contains("BypassSecureBootCheck"));
        assert!(xml.contains("BypassRAMCheck"));
        assert!(!xml.contains("BypassStorageCheck"));
        assert!(!xml.contains("BypassCPUCheck"));
        assert!(!xml.contains("AllowUpgradesWithUnsupportedTPMOrCPU"));
        assert!(xml.contains("BypassNRO"));
        assert!(xml.contains("HideOnlineAccountScreens"));
        assert!(xml.contains("ProtectYourPC"));
        assert!(xml.contains("PreventDeviceEncryption"));
        assert!(xml.contains("SanPolicy"));
    }

    #[test]
    fn unattend_xml_valid_structure() {
        let opts = Win11BypassOptions::default();
        let xml = generate_unattend_xml(&opts);

        assert!(xml.starts_with("<?xml version=\"1.0\""));
        assert!(xml.contains("<unattend xmlns="));
        assert!(xml.contains("</unattend>"));
    }

    #[test]
    fn labconfig_only() {
        let opts = Win11BypassOptions {
            bypass_tpm: true,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: false,
            local_account: None,
            disable_data_collection: false,
            disable_bitlocker: false,
            offline_internal_drives: false,
            stub_appraiserres: false,
            arch: EfiArch::Amd64,
        };
        let xml = generate_unattend_xml(&opts);

        assert!(xml.contains("BypassTPMCheck"));
        assert!(!xml.contains("BypassSecureBootCheck"));
        assert!(!xml.contains("BypassRAMCheck"));
        assert!(!xml.contains("specialize"));
        assert!(!xml.contains("oobeSystem"));
        assert!(!xml.contains("offlineServicing"));
    }

    #[test]
    fn nro_only_uses_specialize() {
        let opts = Win11BypassOptions {
            bypass_tpm: false,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: true,
            local_account: None,
            disable_data_collection: false,
            disable_bitlocker: false,
            offline_internal_drives: false,
            stub_appraiserres: false,
            arch: EfiArch::Amd64,
        };
        let xml = generate_unattend_xml(&opts);

        assert!(!xml.contains("windowsPE"));
        assert!(xml.contains("specialize"));
        assert!(xml.contains("BypassNRO"));
    }

    #[test]
    fn local_account_uses_empty_password_technique() {
        let opts = Win11BypassOptions {
            bypass_tpm: false,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: false,
            local_account: Some(LocalAccount {
                username: "User".into(),
            }),
            disable_data_collection: false,
            disable_bitlocker: false,
            offline_internal_drives: false,
            stub_appraiserres: false,
            arch: EfiArch::Amd64,
        };
        let xml = generate_unattend_xml(&opts);

        assert!(xml.contains("oobeSystem"));
        assert!(xml.contains("<Name>User</Name>"));
        assert!(xml.contains("UABhAHMAcwB3AG8AcgBkAA=="));
        assert!(xml.contains("PlainText>false</PlainText>"));
        assert!(xml.contains("/logonpasswordchg:yes"));
        assert!(xml.contains("/maxpwage:unlimited"));
    }

    #[test]
    fn arm64_arch_in_unattend() {
        let opts = Win11BypassOptions {
            arch: EfiArch::Arm64,
            ..Win11BypassOptions::default()
        };
        let xml = generate_unattend_xml(&opts);

        assert!(xml.contains("processorArchitecture=\"arm64\""));
        assert!(!xml.contains("processorArchitecture=\"amd64\""));
    }

    #[test]
    fn apply_bypass_renames_dll_to_bak() {
        let tmp = tempfile::tempdir().unwrap();
        let sources = tmp.path().join("sources");
        fs::create_dir_all(&sources).unwrap();
        let dll = sources.join("appraiserres.dll");
        fs::write(&dll, b"original content").unwrap();

        let opts = Win11BypassOptions {
            stub_appraiserres: true,
            bypass_tpm: false,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: false,
            local_account: None,
            disable_data_collection: false,
            disable_bitlocker: false,
            offline_internal_drives: false,
            arch: EfiArch::Amd64,
        };

        let actions = apply_bypass_to_extracted_files(tmp.path(), &opts).unwrap();
        assert!(actions.iter().any(|a| a.contains(".bak")));

        let bak = sources.join("appraiserres.dll.bak");
        assert!(bak.exists());
        assert_eq!(fs::read(&bak).unwrap(), b"original content");
        assert_eq!(fs::read(&dll).unwrap().len(), 0);
    }

    #[test]
    fn apply_bypass_writes_autounattend_with_windowspe() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = Win11BypassOptions::default();

        let actions = apply_bypass_to_extracted_files(tmp.path(), &opts).unwrap();
        assert!(actions.iter().any(|a| a.contains("autounattend.xml")));

        let xml_path = tmp.path().join("autounattend.xml");
        assert!(xml_path.exists());
        let content = fs::read_to_string(&xml_path).unwrap();
        assert!(content.contains("BypassTPMCheck"));
        assert!(content.contains("oobeSystem"));
    }

    #[test]
    fn apply_bypass_uses_oem_placement_without_windowspe() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = Win11BypassOptions {
            bypass_tpm: false,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: true,
            local_account: None,
            disable_data_collection: true,
            disable_bitlocker: false,
            offline_internal_drives: false,
            stub_appraiserres: false,
            arch: EfiArch::Amd64,
        };

        let actions = apply_bypass_to_extracted_files(tmp.path(), &opts).unwrap();
        assert!(actions.iter().any(|a| a.contains("$OEM$")));

        assert!(!tmp.path().join("autounattend.xml").exists());
        let oem_path = tmp
            .path()
            .join("sources/$OEM$/$$/Panther/unattend.xml");
        assert!(oem_path.exists());
        let content = fs::read_to_string(&oem_path).unwrap();
        assert!(content.contains("BypassNRO"));
    }

    #[test]
    fn apply_bypass_creates_sources_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = Win11BypassOptions {
            stub_appraiserres: true,
            bypass_tpm: true,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: false,
            local_account: None,
            disable_data_collection: false,
            disable_bitlocker: false,
            offline_internal_drives: false,
            arch: EfiArch::Amd64,
        };

        apply_bypass_to_extracted_files(tmp.path(), &opts).unwrap();
        assert!(tmp.path().join("sources").is_dir());
        assert!(tmp.path().join("sources/appraiserres.dll").exists());
        assert!(tmp.path().join("autounattend.xml").exists());
    }

    #[test]
    fn no_bypass_no_files() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = Win11BypassOptions {
            bypass_tpm: false,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: false,
            local_account: None,
            disable_data_collection: false,
            disable_bitlocker: false,
            offline_internal_drives: false,
            stub_appraiserres: false,
            arch: EfiArch::Amd64,
        };

        let actions = apply_bypass_to_extracted_files(tmp.path(), &opts).unwrap();
        assert!(actions.is_empty());
        assert!(!tmp.path().join("autounattend.xml").exists());
        assert!(!tmp.path().join("sources/appraiserres.dll").exists());
    }

    fn make_ex_tree(tmp: &Path, with_bootmgr: bool) -> (std::path::PathBuf, std::path::PathBuf) {
        let efi_ex = tmp.join("ex/EFI_EX");
        let fonts_ex = tmp.join("ex/fonts_EX");
        fs::create_dir_all(&efi_ex).unwrap();
        fs::create_dir_all(&fonts_ex).unwrap();
        fs::write(efi_ex.join("bootmgfw_EX.efi"), b"newmgfw").unwrap();
        if with_bootmgr {
            fs::write(efi_ex.join("bootmgr_EX.efi"), b"newmgr").unwrap();
        }
        fs::write(fonts_ex.join("segmono_boot_EX.ttf"), b"font").unwrap();
        (efi_ex, fonts_ex)
    }

    #[test]
    fn ex_swap_replaces_bootloaders_and_fonts() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("media");
        fs::create_dir_all(dest.join("efi/boot")).unwrap();
        fs::write(dest.join("efi/boot/bootx64.efi"), b"old").unwrap();
        fs::write(dest.join("bootmgr.efi"), b"oldmgr").unwrap();
        let (efi_ex, fonts_ex) = make_ex_tree(tmp.path(), true);

        let actions = apply_ex_bootloaders(&dest, Some(&efi_ex), Some(&fonts_ex)).unwrap();
        assert_eq!(
            fs::read(dest.join("efi/boot/bootx64.efi")).unwrap(),
            b"newmgfw"
        );
        assert_eq!(fs::read(dest.join("bootmgr.efi")).unwrap(), b"newmgr");
        assert_eq!(
            fs::read(dest.join("efi/microsoft/boot/fonts/segmono_boot.ttf")).unwrap(),
            b"font"
        );
        assert!(actions.iter().any(|a| a.contains("bootx64.efi")));
        assert!(actions.iter().any(|a| a.contains("segmono_boot.ttf")));
    }

    #[test]
    fn ex_swap_picks_first_arch_only() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("media");
        fs::create_dir_all(dest.join("efi/boot")).unwrap();
        fs::write(dest.join("efi/boot/bootia32.efi"), b"old-ia32").unwrap();
        fs::write(dest.join("efi/boot/bootx64.efi"), b"old-x64").unwrap();
        let (efi_ex, fonts_ex) = make_ex_tree(tmp.path(), false);

        apply_ex_bootloaders(&dest, Some(&efi_ex), Some(&fonts_ex)).unwrap();
        // ia32 first — only that one is replaced.
        assert_eq!(
            fs::read(dest.join("efi/boot/bootia32.efi")).unwrap(),
            b"newmgfw"
        );
        assert_eq!(fs::read(dest.join("efi/boot/bootx64.efi")).unwrap(), b"old-x64");
    }

    #[test]
    fn ex_swap_without_bootmgr_source_leaves_bootmgr() {
        // 26H2 media: EFI_EX has no bootmgr_EX.efi.
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("media");
        fs::create_dir_all(dest.join("efi/boot")).unwrap();
        fs::write(dest.join("efi/boot/bootx64.efi"), b"old").unwrap();
        fs::write(dest.join("bootmgr.efi"), b"oldmgr").unwrap();
        let (efi_ex, fonts_ex) = make_ex_tree(tmp.path(), false);

        apply_ex_bootloaders(&dest, Some(&efi_ex), Some(&fonts_ex)).unwrap();
        assert_eq!(fs::read(dest.join("bootmgr.efi")).unwrap(), b"oldmgr");
    }

    #[test]
    fn ex_swap_errors_when_nothing_to_replace() {
        let tmp = tempfile::tempdir().unwrap();
        // Empty _EX trees: nothing to copy onto the media.
        let efi_ex = tmp.path().join("ex/EFI_EX");
        let fonts_ex = tmp.path().join("ex/fonts_EX");
        fs::create_dir_all(&efi_ex).unwrap();
        fs::create_dir_all(&fonts_ex).unwrap();
        let err = apply_ex_bootloaders(tmp.path(), Some(&efi_ex), Some(&fonts_ex)).unwrap_err();
        assert!(err.to_string().contains("no media bootloaders"), "{err}");
    }

    #[test]
    fn find_dir_by_name_is_case_insensitive() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("a/b/FoNtS_eX")).unwrap();
        let found = find_dir_by_name(tmp.path(), "fonts_EX").unwrap();
        assert!(found.ends_with("FoNtS_eX"));
        assert!(find_dir_by_name(tmp.path(), "missing").is_none());
    }

    #[test]
    fn generate_unattend_all_disabled() {
        let opts = Win11BypassOptions {
            bypass_tpm: false,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: false,
            local_account: None,
            disable_data_collection: false,
            disable_bitlocker: false,
            offline_internal_drives: false,
            stub_appraiserres: false,
            arch: EfiArch::Amd64,
        };
        let xml = generate_unattend_xml(&opts);
        assert!(xml.contains("<unattend"));
        assert!(xml.contains("</unattend>"));
        // No settings passes when everything is disabled
        assert!(!xml.contains("windowsPE"));
        assert!(!xml.contains("specialize"));
        assert!(!xml.contains("oobeSystem"));
        assert!(!xml.contains("offlineServicing"));
    }

    #[test]
    fn bypass_x86_arch() {
        let opts = Win11BypassOptions {
            arch: EfiArch::X86,
            ..Win11BypassOptions::default()
        };
        let xml = generate_unattend_xml(&opts);
        assert!(xml.contains("processorArchitecture=\"x86\""));
        assert!(!xml.contains("processorArchitecture=\"amd64\""));
    }

    #[test]
    fn bypass_arm_arch() {
        let opts = Win11BypassOptions {
            arch: EfiArch::Arm,
            ..Win11BypassOptions::default()
        };
        let xml = generate_unattend_xml(&opts);
        assert!(xml.contains("processorArchitecture=\"arm\""));
        assert!(!xml.contains("processorArchitecture=\"amd64\""));
        assert!(!xml.contains("processorArchitecture=\"arm64\""));
    }

    #[test]
    fn ex_swap_multiple_arches_on_media() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("media");
        fs::create_dir_all(dest.join("efi/boot")).unwrap();
        // Both x64 and aa64 on the media
        fs::write(dest.join("efi/boot/bootx64.efi"), b"old-x64").unwrap();
        fs::write(dest.join("efi/boot/bootaa64.efi"), b"old-aa64").unwrap();
        let (efi_ex, fonts_ex) = make_ex_tree(tmp.path(), false);

        let actions = apply_ex_bootloaders(&dest, Some(&efi_ex), Some(&fonts_ex)).unwrap();
        // Only ia32→x64→arm→aa64 order, first existing match only
        // ia32 not present, so x64 is replaced
        assert_eq!(
            fs::read(dest.join("efi/boot/bootx64.efi")).unwrap(),
            b"newmgfw"
        );
        assert_eq!(
            fs::read(dest.join("efi/boot/bootaa64.efi")).unwrap(),
            b"old-aa64",
            "second arch must NOT be replaced"
        );
        assert!(actions.iter().any(|a| a.contains("bootx64.efi")));
        assert!(!actions.iter().any(|a| a.contains("bootaa64.efi")));
    }

    #[test]
    fn apply_bypass_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let sources = tmp.path().join("sources");
        fs::create_dir_all(&sources).unwrap();
        fs::write(sources.join("appraiserres.dll"), b"original").unwrap();

        let opts = Win11BypassOptions::default();

        // First application
        let actions1 = apply_bypass_to_extracted_files(tmp.path(), &opts).unwrap();
        assert!(!actions1.is_empty());
        let xml1 = fs::read_to_string(tmp.path().join("autounattend.xml")).unwrap();
        let dll1 = fs::read(sources.join("appraiserres.dll")).unwrap();

        // Second application — should not corrupt anything
        let _actions2 = apply_bypass_to_extracted_files(tmp.path(), &opts).unwrap();
        let xml2 = fs::read_to_string(tmp.path().join("autounattend.xml")).unwrap();
        let dll2 = fs::read(sources.join("appraiserres.dll")).unwrap();

        assert_eq!(xml1, xml2, "xml must be identical after re-apply");
        assert_eq!(dll1, dll2, "stub dll must stay 0 bytes after re-apply");
        assert_eq!(dll2.len(), 0);
    }

    #[test]
    fn unattend_bitlocker_only() {
        let opts = Win11BypassOptions {
            bypass_tpm: false,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: false,
            local_account: None,
            disable_data_collection: false,
            disable_bitlocker: true,
            offline_internal_drives: false,
            stub_appraiserres: false,
            arch: EfiArch::Amd64,
        };
        let xml = generate_unattend_xml(&opts);
        assert!(xml.contains("PreventDeviceEncryption"));
        assert!(xml.contains("TCGSecurityActivationDisabled"));
        assert!(xml.contains("oobeSystem"));
        assert!(!xml.contains("windowsPE"));
    }

    #[test]
    fn unattend_offline_servicing_only() {
        let opts = Win11BypassOptions {
            bypass_tpm: false,
            bypass_secure_boot: false,
            bypass_ram: false,
            bypass_nro: false,
            local_account: None,
            disable_data_collection: false,
            disable_bitlocker: false,
            offline_internal_drives: true,
            stub_appraiserres: false,
            arch: EfiArch::Amd64,
        };
        let xml = generate_unattend_xml(&opts);
        assert!(xml.contains("offlineServicing"));
        assert!(xml.contains("SanPolicy"));
        assert!(!xml.contains("windowsPE"));
        assert!(!xml.contains("oobeSystem"));
    }
}

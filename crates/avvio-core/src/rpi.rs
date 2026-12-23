use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;

const XZ_BUF_SIZE: usize = 1024 * 1024;

fn default_ssh_auth() -> String {
    "password".into()
}
fn default_wifi_country() -> String {
    "US".into()
}
fn default_timezone() -> String {
    "Etc/UTC".into()
}
fn default_keyboard() -> String {
    "us".into()
}
fn default_locale() -> String {
    "en_US.UTF-8".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpiBootConfig {
    pub hostname: String,
    pub username: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub ssh_enabled: bool,
    #[serde(default = "default_ssh_auth")]
    pub ssh_auth: String,
    #[serde(default)]
    pub ssh_key: Option<String>,
    #[serde(default)]
    pub wifi_ssid: Option<String>,
    #[serde(default)]
    pub wifi_password: Option<String>,
    #[serde(default = "default_wifi_country")]
    pub wifi_country: String,
    #[serde(default = "default_timezone")]
    pub timezone: String,
    #[serde(default = "default_keyboard")]
    pub keyboard_layout: String,
    #[serde(default = "default_locale")]
    pub locale: String,
}

impl Default for RpiBootConfig {
    fn default() -> Self {
        Self {
            hostname: "raspberrypi".into(),
            username: "pi".into(),
            password: None,
            ssh_enabled: false,
            ssh_auth: default_ssh_auth(),
            ssh_key: None,
            wifi_ssid: None,
            wifi_password: None,
            wifi_country: default_wifi_country(),
            timezone: default_timezone(),
            keyboard_layout: default_keyboard(),
            locale: default_locale(),
        }
    }
}

pub fn is_rpi_image(path: &Path) -> bool {
    let name = match path.file_name().and_then(|n| n.to_str()) {
        Some(n) => n.to_ascii_lowercase(),
        None => return false,
    };
    name.ends_with(".img.xz")
        || name.ends_with(".img.gz")
        || name.ends_with(".img.zip")
        || (name.ends_with(".img") && !name.ends_with(".vmdk.img"))
}

pub fn decompress_xz<R: Read, W: Write, F: FnMut(u64)>(
    reader: R,
    mut writer: W,
    mut progress: F,
) -> Result<u64> {
    let mut decoder = xz2::read::XzDecoder::new(reader);
    let mut buf = vec![0u8; XZ_BUF_SIZE];
    let mut written: u64 = 0;

    loop {
        let n = decoder.read(&mut buf).map_err(Error::Io)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n]).map_err(Error::Io)?;
        written += n as u64;
        progress(written);
    }
    writer.flush().map_err(Error::Io)?;
    Ok(written)
}

pub fn generate_boot_config(config: &RpiBootConfig) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = Vec::new();

    if config.ssh_enabled {
        files.push(("ssh".into(), String::new()));

        if config.ssh_auth == "key" {
            if let Some(ref key) = config.ssh_key {
                files.push(("authorized_keys".into(), format!("{key}\n")));
            }
        }
    }

    if let (Some(ref ssid), Some(ref psk)) = (&config.wifi_ssid, &config.wifi_password) {
        if !ssid.is_empty() {
            files.push((
                "wpa_supplicant.conf".into(),
                format!(
                    "country={country}\n\
                     ctrl_interface=DIR=/var/run/wpa_supplicant GROUP=netdev\n\
                     update_config=1\n\
                     \n\
                     network={{\n\
                     \tssid=\"{ssid}\"\n\
                     \tpsk=\"{psk}\"\n\
                     \tkey_mgmt=WPA-PSK\n\
                     }}\n",
                    country = config.wifi_country,
                ),
            ));
        }
    }

    files.push(("firstrun.sh".into(), generate_firstrun_script(config)));

    files.push((
        "cmdline_append.txt".into(),
        " systemd.run=/boot/firmware/firstrun.sh systemd.run_success_action=reboot systemd.unit=kernel-command-line.target".into(),
    ));

    files
}

fn generate_firstrun_script(config: &RpiBootConfig) -> String {
    let mut script = String::from("#!/bin/bash\nset -e\n\n");

    script.push_str(&format!(
        "HOSTNAME=\"{}\"\n\
         USERNAME=\"{}\"\n\
         TIMEZONE=\"{}\"\n\
         KEYMAP=\"{}\"\n\
         LOCALE=\"{}\"\n\n",
        shell_escape(&config.hostname),
        shell_escape(&config.username),
        shell_escape(&config.timezone),
        shell_escape(&config.keyboard_layout),
        shell_escape(&config.locale),
    ));

    script.push_str(
        "# Set hostname\n\
         echo \"$HOSTNAME\" > /etc/hostname\n\
         sed -i \"s/127.0.1.1.*$/127.0.1.1\\t$HOSTNAME/\" /etc/hosts\n\
         hostname \"$HOSTNAME\"\n\n",
    );

    script.push_str(
        "# Create user\n\
         if ! id -u \"$USERNAME\" >/dev/null 2>&1; then\n\
         \tuseradd -m -G sudo,adm,dialout,cdrom,audio,video,plugdev,games,users,input,render,spi,i2c,gpio,netdev \"$USERNAME\"\n\
         fi\n",
    );
    if let Some(ref pw) = config.password {
        script.push_str(&format!(
            "echo \"$USERNAME:{}\" | chpasswd\n",
            shell_escape(pw),
        ));
    }
    script.push('\n');

    if config.ssh_enabled {
        script.push_str(
            "# Enable SSH\n\
             systemctl enable ssh\n\
             systemctl start ssh\n",
        );
        if config.ssh_auth == "key" {
            if let Some(ref key) = config.ssh_key {
                script.push_str(&format!(
                    "SSH_DIR=\"/home/$USERNAME/.ssh\"\n\
                     mkdir -p \"$SSH_DIR\"\n\
                     echo '{}' >> \"$SSH_DIR/authorized_keys\"\n\
                     chmod 700 \"$SSH_DIR\"\n\
                     chmod 600 \"$SSH_DIR/authorized_keys\"\n\
                     chown -R \"$USERNAME:$USERNAME\" \"$SSH_DIR\"\n",
                    shell_escape(key),
                ));
            }
        }
        script.push('\n');
    }

    if let (Some(ref ssid), Some(ref psk)) = (&config.wifi_ssid, &config.wifi_password) {
        if !ssid.is_empty() {
            script.push_str(&format!(
                "# Configure WiFi\n\
                 if command -v nmcli >/dev/null 2>&1; then\n\
                 \tnmcli dev wifi connect '{}' password '{}'\n\
                 fi\n\n",
                shell_escape(ssid),
                shell_escape(psk),
            ));
        }
    }

    script.push_str(
        "# Set timezone\n\
         ln -sf \"/usr/share/zoneinfo/$TIMEZONE\" /etc/localtime\n\
         echo \"$TIMEZONE\" > /etc/timezone\n\
         dpkg-reconfigure -f noninteractive tzdata 2>/dev/null || true\n\n",
    );

    script.push_str(
        "# Set locale\n\
         sed -i \"s/^# *$LOCALE/$LOCALE/\" /etc/locale.gen 2>/dev/null || true\n\
         locale-gen 2>/dev/null || true\n\
         echo \"LANG=$LOCALE\" > /etc/default/locale\n\n",
    );

    script.push_str(
        "# Set keyboard layout\n\
         if [ -f /etc/default/keyboard ]; then\n\
         \tsed -i \"s/^XKBLAYOUT=.*/XKBLAYOUT=\\\"$KEYMAP\\\"/\" /etc/default/keyboard\n\
         fi\n\n",
    );

    script.push_str(
        "# Remove firstrun script from cmdline.txt\n\
         if [ -f /boot/firmware/cmdline.txt ]; then\n\
         \tsed -i 's| systemd.run=/boot/firmware/firstrun.sh systemd.run_success_action=reboot systemd.unit=kernel-command-line.target||' /boot/firmware/cmdline.txt\n\
         elif [ -f /boot/cmdline.txt ]; then\n\
         \tsed -i 's| systemd.run=/boot/firmware/firstrun.sh systemd.run_success_action=reboot systemd.unit=kernel-command-line.target||' /boot/cmdline.txt\n\
         fi\n\n",
    );

    script.push_str("rm -f /boot/firmware/firstrun.sh\n");
    script.push_str("exit 0\n");

    script
}

fn shell_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\'', "'\\''")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_rpi_img_xz() {
        assert!(is_rpi_image(Path::new("/tmp/2024-03-15-raspios-bookworm-arm64.img.xz")));
    }

    #[test]
    fn is_rpi_img_gz() {
        assert!(is_rpi_image(Path::new("/tmp/raspios.img.gz")));
    }

    #[test]
    fn is_rpi_img_zip() {
        assert!(is_rpi_image(Path::new("rpi-os.img.zip")));
    }

    #[test]
    fn is_rpi_bare_img() {
        assert!(is_rpi_image(Path::new("rpi.img")));
    }

    #[test]
    fn not_rpi_iso() {
        assert!(!is_rpi_image(Path::new("ubuntu-24.04.iso")));
    }

    #[test]
    fn not_rpi_raw() {
        assert!(!is_rpi_image(Path::new("disk.raw")));
    }

    #[test]
    fn not_rpi_vmdk_img() {
        assert!(!is_rpi_image(Path::new("disk.vmdk.img")));
    }

    #[test]
    fn not_rpi_no_extension() {
        assert!(!is_rpi_image(Path::new("somefile")));
    }

    #[test]
    fn not_rpi_empty_path() {
        assert!(!is_rpi_image(Path::new("")));
    }

    #[test]
    fn default_config() {
        let cfg = RpiBootConfig::default();
        assert_eq!(cfg.hostname, "raspberrypi");
        assert_eq!(cfg.username, "pi");
        assert!(cfg.password.is_none());
        assert!(!cfg.ssh_enabled);
        assert_eq!(cfg.ssh_auth, "password");
        assert!(cfg.ssh_key.is_none());
        assert!(cfg.wifi_ssid.is_none());
        assert!(cfg.wifi_password.is_none());
        assert_eq!(cfg.wifi_country, "US");
        assert_eq!(cfg.timezone, "Etc/UTC");
        assert_eq!(cfg.keyboard_layout, "us");
        assert_eq!(cfg.locale, "en_US.UTF-8");
    }

    #[test]
    fn config_serde_roundtrip() {
        let cfg = RpiBootConfig {
            hostname: "mypi".into(),
            username: "admin".into(),
            password: Some("secret123".into()),
            ssh_enabled: true,
            ssh_auth: "key".into(),
            ssh_key: Some("ssh-ed25519 AAAA... user@host".into()),
            wifi_ssid: Some("MyNetwork".into()),
            wifi_password: Some("wifipass".into()),
            wifi_country: "GB".into(),
            timezone: "Europe/London".into(),
            keyboard_layout: "gb".into(),
            locale: "en_GB.UTF-8".into(),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let restored: RpiBootConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.hostname, "mypi");
        assert_eq!(restored.username, "admin");
        assert_eq!(restored.password.as_deref(), Some("secret123"));
        assert!(restored.ssh_enabled);
        assert_eq!(restored.ssh_auth, "key");
        assert_eq!(restored.wifi_country, "GB");
    }

    #[test]
    fn config_deserialize_minimal() {
        let json = r#"{"hostname":"pi4","username":"me"}"#;
        let cfg: RpiBootConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.hostname, "pi4");
        assert_eq!(cfg.username, "me");
        assert!(!cfg.ssh_enabled);
        assert_eq!(cfg.ssh_auth, "password");
        assert_eq!(cfg.wifi_country, "US");
        assert_eq!(cfg.timezone, "Etc/UTC");
    }

    #[test]
    fn boot_config_minimal() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(!names.contains(&"ssh"));
        assert!(!names.contains(&"wpa_supplicant.conf"));
        assert!(names.contains(&"firstrun.sh"));
        assert!(names.contains(&"cmdline_append.txt"));
    }

    #[test]
    fn boot_config_ssh_enabled() {
        let cfg = RpiBootConfig {
            ssh_enabled: true,
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"ssh"));
        let ssh_file = files.iter().find(|(n, _)| n == "ssh").unwrap();
        assert!(ssh_file.1.is_empty());
    }

    #[test]
    fn boot_config_ssh_key_auth() {
        let cfg = RpiBootConfig {
            ssh_enabled: true,
            ssh_auth: "key".into(),
            ssh_key: Some("ssh-ed25519 AAAA testkey".into()),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"authorized_keys"));
        let ak = files.iter().find(|(n, _)| n == "authorized_keys").unwrap();
        assert!(ak.1.contains("ssh-ed25519"));

        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(firstrun.1.contains("authorized_keys"));
        assert!(firstrun.1.contains("chmod 600"));
    }

    #[test]
    fn boot_config_wifi() {
        let cfg = RpiBootConfig {
            wifi_ssid: Some("TestNet".into()),
            wifi_password: Some("pass1234".into()),
            wifi_country: "DE".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"wpa_supplicant.conf"));
        let wpa = files.iter().find(|(n, _)| n == "wpa_supplicant.conf").unwrap();
        assert!(wpa.1.contains("country=DE"));
        assert!(wpa.1.contains("ssid=\"TestNet\""));
        assert!(wpa.1.contains("psk=\"pass1234\""));
        assert!(wpa.1.contains("key_mgmt=WPA-PSK"));
    }

    #[test]
    fn boot_config_no_wifi_when_empty_ssid() {
        let cfg = RpiBootConfig {
            wifi_ssid: Some(String::new()),
            wifi_password: Some("pass".into()),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(!names.contains(&"wpa_supplicant.conf"));
    }

    #[test]
    fn firstrun_script_sets_hostname() {
        let cfg = RpiBootConfig {
            hostname: "testpi".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(firstrun.1.contains("HOSTNAME=\"testpi\""));
        assert!(firstrun.1.contains("echo \"$HOSTNAME\" > /etc/hostname"));
    }

    #[test]
    fn firstrun_script_creates_user_with_password() {
        let cfg = RpiBootConfig {
            username: "admin".into(),
            password: Some("s3cret".into()),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(firstrun.1.contains("USERNAME=\"admin\""));
        assert!(firstrun.1.contains("useradd"));
        assert!(firstrun.1.contains("chpasswd"));
    }

    #[test]
    fn firstrun_script_no_chpasswd_without_password() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(!firstrun.1.contains("chpasswd"));
    }

    #[test]
    fn firstrun_script_cleans_up_cmdline() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(firstrun.1.contains("sed -i"));
        assert!(firstrun.1.contains("cmdline.txt"));
        assert!(firstrun.1.contains("rm -f /boot/firmware/firstrun.sh"));
    }

    #[test]
    fn firstrun_script_configures_locale_and_timezone() {
        let cfg = RpiBootConfig {
            timezone: "America/New_York".into(),
            locale: "en_US.UTF-8".into(),
            keyboard_layout: "dvorak".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(firstrun.1.contains("TIMEZONE=\"America/New_York\""));
        assert!(firstrun.1.contains("LOCALE=\"en_US.UTF-8\""));
        assert!(firstrun.1.contains("KEYMAP=\"dvorak\""));
        assert!(firstrun.1.contains("/usr/share/zoneinfo/$TIMEZONE"));
        assert!(firstrun.1.contains("locale-gen"));
        assert!(firstrun.1.contains("XKBLAYOUT"));
    }

    #[test]
    fn cmdline_append_format() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let append = files.iter().find(|(n, _)| n == "cmdline_append.txt").unwrap();
        assert!(append.1.contains("systemd.run=/boot/firmware/firstrun.sh"));
        assert!(append.1.contains("systemd.run_success_action=reboot"));
    }

    #[test]
    fn shell_escape_special_chars() {
        assert_eq!(shell_escape("it's"), "it'\\''s");
        assert_eq!(shell_escape("a\"b"), "a\\\"b");
        assert_eq!(shell_escape("$HOME"), "\\$HOME");
        assert_eq!(shell_escape("plain"), "plain");
    }

    #[test]
    fn decompress_xz_roundtrip() {
        let original = b"Hello, Raspberry Pi! This is test data for XZ decompression roundtrip.";
        let mut compressed = Vec::new();
        {
            let mut encoder = xz2::write::XzEncoder::new(&mut compressed, 6);
            encoder.write_all(original).unwrap();
            encoder.finish().unwrap();
        }
        assert!(!compressed.is_empty());
        assert_ne!(&compressed[..], &original[..]);

        let mut decompressed = Vec::new();
        let mut total_reported: u64 = 0;
        let written = decompress_xz(
            &compressed[..],
            &mut decompressed,
            |n| { total_reported = n; },
        )
        .unwrap();

        assert_eq!(written, original.len() as u64);
        assert_eq!(total_reported, written);
        assert_eq!(&decompressed[..], &original[..]);
    }

    #[test]
    fn decompress_xz_empty() {
        let mut compressed = Vec::new();
        {
            let mut encoder = xz2::write::XzEncoder::new(&mut compressed, 6);
            encoder.write_all(b"").unwrap();
            encoder.finish().unwrap();
        }
        let mut out = Vec::new();
        let written = decompress_xz(&compressed[..], &mut out, |_| {}).unwrap();
        assert_eq!(written, 0);
        assert!(out.is_empty());
    }

    #[test]
    fn decompress_xz_invalid_data() {
        let garbage = b"this is not xz data at all";
        let mut out = Vec::new();
        let result = decompress_xz(&garbage[..], &mut out, |_| {});
        assert!(result.is_err());
    }

    #[test]
    fn decompress_xz_large_block() {
        let original: Vec<u8> = (0..2_000_000u32).map(|i| (i % 256) as u8).collect();
        let mut compressed = Vec::new();
        {
            let mut encoder = xz2::write::XzEncoder::new(&mut compressed, 1);
            encoder.write_all(&original).unwrap();
            encoder.finish().unwrap();
        }

        let mut decompressed = Vec::new();
        let mut last_progress: u64 = 0;
        let mut progress_calls = 0u32;
        let written = decompress_xz(&compressed[..], &mut decompressed, |n| {
            assert!(n >= last_progress);
            last_progress = n;
            progress_calls += 1;
        })
        .unwrap();

        assert_eq!(written, original.len() as u64);
        assert_eq!(decompressed, original);
        assert!(progress_calls > 0);
    }

    #[test]
    fn is_rpi_case_insensitive() {
        assert!(is_rpi_image(Path::new("RPI-OS.IMG.XZ")));
        assert!(is_rpi_image(Path::new("Image.IMG.GZ")));
        assert!(is_rpi_image(Path::new("disk.Img")));
    }

    #[test]
    fn full_config_generates_all_files() {
        let cfg = RpiBootConfig {
            hostname: "pi5".into(),
            username: "user".into(),
            password: Some("pass".into()),
            ssh_enabled: true,
            ssh_auth: "key".into(),
            ssh_key: Some("ssh-rsa AAAA key".into()),
            wifi_ssid: Some("Net".into()),
            wifi_password: Some("wpa2".into()),
            wifi_country: "JP".into(),
            timezone: "Asia/Tokyo".into(),
            keyboard_layout: "jp".into(),
            locale: "ja_JP.UTF-8".into(),
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"ssh"));
        assert!(names.contains(&"authorized_keys"));
        assert!(names.contains(&"wpa_supplicant.conf"));
        assert!(names.contains(&"firstrun.sh"));
        assert!(names.contains(&"cmdline_append.txt"));
        assert_eq!(files.len(), 5);
    }
}

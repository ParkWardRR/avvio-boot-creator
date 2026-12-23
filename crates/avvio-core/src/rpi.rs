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
fn default_init_format() -> String {
    "auto".into()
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
    #[serde(default)]
    pub passwordless_sudo: bool,
    #[serde(default)]
    pub i2c: bool,
    #[serde(default)]
    pub spi: bool,
    #[serde(default)]
    pub serial: bool,
    #[serde(default)]
    pub camera: bool,
    #[serde(default)]
    pub one_wire: bool,
    #[serde(default = "default_init_format")]
    pub init_format: String,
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
            passwordless_sudo: false,
            i2c: false,
            spi: false,
            serial: false,
            camera: false,
            one_wire: false,
            init_format: default_init_format(),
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

fn resolve_init_format(config: &RpiBootConfig) -> &str {
    match config.init_format.as_str() {
        "firstrun" => "firstrun",
        "preseed" => "preseed",
        _ => "preseed",
    }
}

pub fn generate_boot_config(config: &RpiBootConfig) -> Vec<(String, String)> {
    let format = resolve_init_format(config);

    match format {
        "preseed" => generate_preseed_boot_config(config),
        _ => generate_firstrun_boot_config(config),
    }
}

fn generate_preseed_boot_config(config: &RpiBootConfig) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = Vec::new();

    if config.ssh_enabled {
        files.push(("ssh".into(), String::new()));
    }

    files.push(("rpi-preseed.toml".into(), generate_preseed_toml(config)));

    if let (Some(ref ssid), Some(ref psk)) = (&config.wifi_ssid, &config.wifi_password) {
        if !ssid.is_empty() {
            files.push((
                "etc/NetworkManager/system-connections/preconfigured.nmconnection".into(),
                generate_nm_connection(ssid, psk),
            ));
        }
    }

    let hw_config = generate_config_txt(config);
    if !hw_config.is_empty() {
        files.push(("config_append.txt".into(), hw_config));
    }

    files
}

fn generate_firstrun_boot_config(config: &RpiBootConfig) -> Vec<(String, String)> {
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
            files.push((
                "etc/NetworkManager/system-connections/preconfigured.nmconnection".into(),
                generate_nm_connection(ssid, psk),
            ));
        }
    }

    files.push(("firstrun.sh".into(), generate_firstrun_script(config)));

    files.push((
        "cmdline_append.txt".into(),
        " systemd.run=/boot/firmware/firstrun.sh systemd.run_success_action=reboot systemd.unit=kernel-command-line.target".into(),
    ));

    let hw_config = generate_config_txt(config);
    if !hw_config.is_empty() {
        files.push(("config_append.txt".into(), hw_config));
    }

    files
}

fn generate_preseed_toml(config: &RpiBootConfig) -> String {
    let mut toml = String::new();

    toml.push_str("[system]\n");
    toml.push_str(&format!(
        "hostname = \"{}\"\n",
        toml_escape(&config.hostname)
    ));
    toml.push('\n');

    toml.push_str("[user]\n");
    toml.push_str(&format!(
        "name = \"{}\"\n",
        toml_escape(&config.username)
    ));
    if let Some(ref pw) = config.password {
        toml.push_str(&format!(
            "password = \"{}\"\n\
             password_encrypted = false\n",
            toml_escape(pw)
        ));
    }
    if config.passwordless_sudo {
        toml.push_str("passwordless_sudo = true\n");
    }
    toml.push('\n');

    toml.push_str("[ssh]\n");
    toml.push_str(&format!("enabled = {}\n", config.ssh_enabled));
    if config.ssh_enabled && config.ssh_auth == "key" {
        if let Some(ref key) = config.ssh_key {
            toml.push_str(&format!(
                "authorized_keys = [\"{}\"]\n",
                toml_escape(key)
            ));
        }
    }
    toml.push('\n');

    if let (Some(ref ssid), Some(ref psk)) = (&config.wifi_ssid, &config.wifi_password) {
        if !ssid.is_empty() {
            toml.push_str("[wifi]\n");
            toml.push_str(&format!("ssid = \"{}\"\n", toml_escape(ssid)));
            toml.push_str(&format!("passphrase = \"{}\"\n", toml_escape(psk)));
            toml.push_str(&format!("country = \"{}\"\n", config.wifi_country));
            toml.push('\n');
        }
    }

    toml.push_str("[locale]\n");
    toml.push_str(&format!(
        "timezone = \"{}\"\n",
        toml_escape(&config.timezone)
    ));
    toml.push_str(&format!(
        "keymap = \"{}\"\n",
        toml_escape(&config.keyboard_layout)
    ));

    toml
}

fn generate_nm_connection(ssid: &str, psk: &str) -> String {
    format!(
        "[connection]\n\
         id=preconfigured\n\
         type=wifi\n\
         autoconnect=true\n\
         \n\
         [wifi]\n\
         mode=infrastructure\n\
         ssid={ssid}\n\
         \n\
         [wifi-security]\n\
         key-mgmt=wpa-psk\n\
         psk={psk}\n\
         \n\
         [ipv4]\n\
         method=auto\n\
         \n\
         [ipv6]\n\
         method=auto\n",
    )
}

pub fn generate_config_txt(config: &RpiBootConfig) -> String {
    let mut lines = Vec::new();

    if config.i2c {
        lines.push("dtparam=i2c_arm=on");
    }
    if config.spi {
        lines.push("dtparam=spi=on");
    }
    if config.serial {
        lines.push("enable_uart=1");
    }
    if config.camera {
        lines.push("camera_auto_detect=1");
    }
    if config.one_wire {
        lines.push("dtoverlay=w1-gpio");
    }

    if lines.is_empty() {
        return String::new();
    }

    lines.join("\n") + "\n"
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

    if config.passwordless_sudo {
        script.push_str(
            "# Passwordless sudo\n\
             echo \"$USERNAME ALL=(ALL) NOPASSWD:ALL\" > \"/etc/sudoers.d/010_$USERNAME-nopasswd\"\n\
             chmod 0440 \"/etc/sudoers.d/010_$USERNAME-nopasswd\"\n\n",
        );
    }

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
                "# Configure WiFi via NetworkManager\n\
                 NM_DIR=\"/etc/NetworkManager/system-connections\"\n\
                 mkdir -p \"$NM_DIR\"\n\
                 cat > \"$NM_DIR/preconfigured.nmconnection\" <<'NMEOF'\n\
                 [connection]\n\
                 id=preconfigured\n\
                 type=wifi\n\
                 autoconnect=true\n\
                 \n\
                 [wifi]\n\
                 mode=infrastructure\n\
                 ssid={ssid}\n\
                 \n\
                 [wifi-security]\n\
                 key-mgmt=wpa-psk\n\
                 psk={psk}\n\
                 \n\
                 [ipv4]\n\
                 method=auto\n\
                 \n\
                 [ipv6]\n\
                 method=auto\n\
                 NMEOF\n\
                 chmod 600 \"$NM_DIR/preconfigured.nmconnection\"\n\
                 if command -v nmcli >/dev/null 2>&1; then\n\
                 \tnmcli connection reload 2>/dev/null || true\n\
                 fi\n\n",
                ssid = shell_escape(ssid),
                psk = shell_escape(psk),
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

fn toml_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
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
        assert!(!cfg.passwordless_sudo);
        assert!(!cfg.i2c);
        assert!(!cfg.spi);
        assert!(!cfg.serial);
        assert!(!cfg.camera);
        assert!(!cfg.one_wire);
        assert_eq!(cfg.init_format, "auto");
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
            passwordless_sudo: true,
            i2c: true,
            spi: false,
            serial: true,
            camera: false,
            one_wire: false,
            init_format: "preseed".into(),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let restored: RpiBootConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.hostname, "mypi");
        assert_eq!(restored.username, "admin");
        assert_eq!(restored.password.as_deref(), Some("secret123"));
        assert!(restored.ssh_enabled);
        assert_eq!(restored.ssh_auth, "key");
        assert_eq!(restored.wifi_country, "GB");
        assert!(restored.passwordless_sudo);
        assert!(restored.i2c);
        assert!(restored.serial);
        assert_eq!(restored.init_format, "preseed");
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
        assert!(!cfg.passwordless_sudo);
        assert!(!cfg.i2c);
        assert_eq!(cfg.init_format, "auto");
    }

    // ── firstrun format tests ──

    #[test]
    fn firstrun_boot_config_minimal() {
        let cfg = RpiBootConfig {
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(!names.contains(&"ssh"));
        assert!(!names.contains(&"wpa_supplicant.conf"));
        assert!(names.contains(&"firstrun.sh"));
        assert!(names.contains(&"cmdline_append.txt"));
        assert!(!names.contains(&"config_append.txt"));
    }

    #[test]
    fn firstrun_boot_config_ssh_enabled() {
        let cfg = RpiBootConfig {
            ssh_enabled: true,
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"ssh"));
        let ssh_file = files.iter().find(|(n, _)| n == "ssh").unwrap();
        assert!(ssh_file.1.is_empty());
    }

    #[test]
    fn firstrun_boot_config_ssh_key_auth() {
        let cfg = RpiBootConfig {
            ssh_enabled: true,
            ssh_auth: "key".into(),
            ssh_key: Some("ssh-ed25519 AAAA testkey".into()),
            init_format: "firstrun".into(),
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
    fn firstrun_boot_config_wifi() {
        let cfg = RpiBootConfig {
            wifi_ssid: Some("TestNet".into()),
            wifi_password: Some("pass1234".into()),
            wifi_country: "DE".into(),
            init_format: "firstrun".into(),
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
        assert!(names.contains(&"etc/NetworkManager/system-connections/preconfigured.nmconnection"));
    }

    #[test]
    fn firstrun_boot_config_no_wifi_when_empty_ssid() {
        let cfg = RpiBootConfig {
            wifi_ssid: Some(String::new()),
            wifi_password: Some("pass".into()),
            init_format: "firstrun".into(),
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
            init_format: "firstrun".into(),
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
            init_format: "firstrun".into(),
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
        let cfg = RpiBootConfig {
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(!firstrun.1.contains("chpasswd"));
    }

    #[test]
    fn firstrun_script_cleans_up_cmdline() {
        let cfg = RpiBootConfig {
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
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
            init_format: "firstrun".into(),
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
    fn firstrun_cmdline_append_format() {
        let cfg = RpiBootConfig {
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let append = files.iter().find(|(n, _)| n == "cmdline_append.txt").unwrap();
        assert!(append.1.contains("systemd.run=/boot/firmware/firstrun.sh"));
        assert!(append.1.contains("systemd.run_success_action=reboot"));
    }

    #[test]
    fn firstrun_passwordless_sudo() {
        let cfg = RpiBootConfig {
            passwordless_sudo: true,
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(firstrun.1.contains("NOPASSWD:ALL"));
        assert!(firstrun.1.contains("sudoers.d"));
        assert!(firstrun.1.contains("chmod 0440"));
    }

    #[test]
    fn firstrun_no_passwordless_sudo_by_default() {
        let cfg = RpiBootConfig {
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(!firstrun.1.contains("NOPASSWD"));
    }

    #[test]
    fn firstrun_wifi_writes_nm_connection() {
        let cfg = RpiBootConfig {
            wifi_ssid: Some("MyNet".into()),
            wifi_password: Some("pass123".into()),
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let nm = files.iter().find(|(n, _)| n.contains("nmconnection")).unwrap();
        assert!(nm.1.contains("ssid=MyNet"));
        assert!(nm.1.contains("psk=pass123"));
        assert!(nm.1.contains("key-mgmt=wpa-psk"));

        let firstrun = files.iter().find(|(n, _)| n == "firstrun.sh").unwrap();
        assert!(firstrun.1.contains("nmconnection"));
        assert!(firstrun.1.contains("NetworkManager"));
    }

    #[test]
    fn firstrun_full_config_generates_all_files() {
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
            passwordless_sudo: false,
            i2c: true,
            spi: false,
            serial: false,
            camera: false,
            one_wire: false,
            init_format: "firstrun".into(),
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"ssh"));
        assert!(names.contains(&"authorized_keys"));
        assert!(names.contains(&"wpa_supplicant.conf"));
        assert!(names.contains(&"etc/NetworkManager/system-connections/preconfigured.nmconnection"));
        assert!(names.contains(&"firstrun.sh"));
        assert!(names.contains(&"cmdline_append.txt"));
        assert!(names.contains(&"config_append.txt"));
        assert_eq!(files.len(), 7);
    }

    // ── preseed format tests ──

    #[test]
    fn preseed_minimal_config() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"rpi-preseed.toml"));
        assert!(!names.contains(&"firstrun.sh"));
        assert!(!names.contains(&"cmdline_append.txt"));
        assert!(!names.contains(&"wpa_supplicant.conf"));
    }

    #[test]
    fn preseed_toml_contains_system() {
        let cfg = RpiBootConfig {
            hostname: "mypi5".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(preseed.1.contains("[system]"));
        assert!(preseed.1.contains("hostname = \"mypi5\""));
    }

    #[test]
    fn preseed_toml_contains_user() {
        let cfg = RpiBootConfig {
            username: "alice".into(),
            password: Some("hunter2".into()),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(preseed.1.contains("[user]"));
        assert!(preseed.1.contains("name = \"alice\""));
        assert!(preseed.1.contains("password = \"hunter2\""));
        assert!(preseed.1.contains("password_encrypted = false"));
    }

    #[test]
    fn preseed_toml_contains_ssh() {
        let cfg = RpiBootConfig {
            ssh_enabled: true,
            ssh_auth: "key".into(),
            ssh_key: Some("ssh-ed25519 AAAA testkey".into()),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(preseed.1.contains("[ssh]"));
        assert!(preseed.1.contains("enabled = true"));
        assert!(preseed.1.contains("authorized_keys = [\"ssh-ed25519 AAAA testkey\"]"));
    }

    #[test]
    fn preseed_ssh_disabled() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(preseed.1.contains("enabled = false"));
        assert!(!preseed.1.contains("authorized_keys"));
    }

    #[test]
    fn preseed_toml_contains_wifi() {
        let cfg = RpiBootConfig {
            wifi_ssid: Some("TestNet".into()),
            wifi_password: Some("wifipass".into()),
            wifi_country: "DE".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(preseed.1.contains("[wifi]"));
        assert!(preseed.1.contains("ssid = \"TestNet\""));
        assert!(preseed.1.contains("passphrase = \"wifipass\""));
        assert!(preseed.1.contains("country = \"DE\""));
    }

    #[test]
    fn preseed_no_wifi_section_without_ssid() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(!preseed.1.contains("[wifi]"));
    }

    #[test]
    fn preseed_toml_contains_locale() {
        let cfg = RpiBootConfig {
            timezone: "Asia/Tokyo".into(),
            keyboard_layout: "jp".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(preseed.1.contains("[locale]"));
        assert!(preseed.1.contains("timezone = \"Asia/Tokyo\""));
        assert!(preseed.1.contains("keymap = \"jp\""));
    }

    #[test]
    fn preseed_passwordless_sudo() {
        let cfg = RpiBootConfig {
            passwordless_sudo: true,
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(preseed.1.contains("passwordless_sudo = true"));
    }

    #[test]
    fn preseed_no_passwordless_sudo_by_default() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let preseed = files.iter().find(|(n, _)| n == "rpi-preseed.toml").unwrap();
        assert!(!preseed.1.contains("passwordless_sudo"));
    }

    #[test]
    fn preseed_wifi_writes_nm_connection() {
        let cfg = RpiBootConfig {
            wifi_ssid: Some("PreseedNet".into()),
            wifi_password: Some("nmpass".into()),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"etc/NetworkManager/system-connections/preconfigured.nmconnection"));
        let nm = files.iter().find(|(n, _)| n.contains("nmconnection")).unwrap();
        assert!(nm.1.contains("ssid=PreseedNet"));
        assert!(nm.1.contains("psk=nmpass"));
    }

    #[test]
    fn preseed_no_nm_without_wifi() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(!names.iter().any(|n| n.contains("nmconnection")));
    }

    #[test]
    fn preseed_ssh_creates_sentinel() {
        let cfg = RpiBootConfig {
            ssh_enabled: true,
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"ssh"));
    }

    #[test]
    fn preseed_no_ssh_sentinel_when_disabled() {
        let cfg = RpiBootConfig::default();
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(!names.contains(&"ssh"));
    }

    #[test]
    fn preseed_full_config() {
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
            passwordless_sudo: true,
            i2c: true,
            spi: true,
            serial: false,
            camera: false,
            one_wire: false,
            init_format: "preseed".into(),
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"ssh"));
        assert!(names.contains(&"rpi-preseed.toml"));
        assert!(names.contains(&"etc/NetworkManager/system-connections/preconfigured.nmconnection"));
        assert!(names.contains(&"config_append.txt"));
        assert!(!names.contains(&"firstrun.sh"));
        assert!(!names.contains(&"wpa_supplicant.conf"));
        assert_eq!(files.len(), 4);
    }

    // ── config.txt tests ──

    #[test]
    fn config_txt_empty_when_no_hw_toggles() {
        let cfg = RpiBootConfig::default();
        assert!(generate_config_txt(&cfg).is_empty());
    }

    #[test]
    fn config_txt_i2c() {
        let cfg = RpiBootConfig {
            i2c: true,
            ..RpiBootConfig::default()
        };
        let txt = generate_config_txt(&cfg);
        assert!(txt.contains("dtparam=i2c_arm=on"));
    }

    #[test]
    fn config_txt_spi() {
        let cfg = RpiBootConfig {
            spi: true,
            ..RpiBootConfig::default()
        };
        let txt = generate_config_txt(&cfg);
        assert!(txt.contains("dtparam=spi=on"));
    }

    #[test]
    fn config_txt_serial() {
        let cfg = RpiBootConfig {
            serial: true,
            ..RpiBootConfig::default()
        };
        let txt = generate_config_txt(&cfg);
        assert!(txt.contains("enable_uart=1"));
    }

    #[test]
    fn config_txt_camera() {
        let cfg = RpiBootConfig {
            camera: true,
            ..RpiBootConfig::default()
        };
        let txt = generate_config_txt(&cfg);
        assert!(txt.contains("camera_auto_detect=1"));
    }

    #[test]
    fn config_txt_one_wire() {
        let cfg = RpiBootConfig {
            one_wire: true,
            ..RpiBootConfig::default()
        };
        let txt = generate_config_txt(&cfg);
        assert!(txt.contains("dtoverlay=w1-gpio"));
    }

    #[test]
    fn config_txt_multiple() {
        let cfg = RpiBootConfig {
            i2c: true,
            spi: true,
            serial: true,
            camera: true,
            one_wire: true,
            ..RpiBootConfig::default()
        };
        let txt = generate_config_txt(&cfg);
        assert!(txt.contains("dtparam=i2c_arm=on"));
        assert!(txt.contains("dtparam=spi=on"));
        assert!(txt.contains("enable_uart=1"));
        assert!(txt.contains("camera_auto_detect=1"));
        assert!(txt.contains("dtoverlay=w1-gpio"));
        assert_eq!(txt.lines().count(), 5);
    }

    #[test]
    fn config_txt_appended_to_firstrun_boot_config() {
        let cfg = RpiBootConfig {
            i2c: true,
            serial: true,
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"config_append.txt"));
        let hw = files.iter().find(|(n, _)| n == "config_append.txt").unwrap();
        assert!(hw.1.contains("dtparam=i2c_arm=on"));
        assert!(hw.1.contains("enable_uart=1"));
    }

    #[test]
    fn config_txt_appended_to_preseed_boot_config() {
        let cfg = RpiBootConfig {
            spi: true,
            camera: true,
            ..RpiBootConfig::default()
        };
        let files = generate_boot_config(&cfg);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"config_append.txt"));
        let hw = files.iter().find(|(n, _)| n == "config_append.txt").unwrap();
        assert!(hw.1.contains("dtparam=spi=on"));
        assert!(hw.1.contains("camera_auto_detect=1"));
    }

    // ── init format resolution tests ──

    #[test]
    fn auto_format_defaults_to_preseed() {
        let cfg = RpiBootConfig::default();
        assert_eq!(resolve_init_format(&cfg), "preseed");
    }

    #[test]
    fn explicit_firstrun_format() {
        let cfg = RpiBootConfig {
            init_format: "firstrun".into(),
            ..RpiBootConfig::default()
        };
        assert_eq!(resolve_init_format(&cfg), "firstrun");
    }

    #[test]
    fn explicit_preseed_format() {
        let cfg = RpiBootConfig {
            init_format: "preseed".into(),
            ..RpiBootConfig::default()
        };
        assert_eq!(resolve_init_format(&cfg), "preseed");
    }

    // ── nm connection tests ──

    #[test]
    fn nm_connection_format() {
        let nm = generate_nm_connection("TestNet", "mypassword");
        assert!(nm.contains("[connection]"));
        assert!(nm.contains("id=preconfigured"));
        assert!(nm.contains("type=wifi"));
        assert!(nm.contains("[wifi]"));
        assert!(nm.contains("mode=infrastructure"));
        assert!(nm.contains("ssid=TestNet"));
        assert!(nm.contains("[wifi-security]"));
        assert!(nm.contains("key-mgmt=wpa-psk"));
        assert!(nm.contains("psk=mypassword"));
        assert!(nm.contains("[ipv4]"));
        assert!(nm.contains("method=auto"));
        assert!(nm.contains("[ipv6]"));
    }

    // ── other tests ──

    #[test]
    fn shell_escape_special_chars() {
        assert_eq!(shell_escape("it's"), "it'\\''s");
        assert_eq!(shell_escape("a\"b"), "a\\\"b");
        assert_eq!(shell_escape("$HOME"), "\\$HOME");
        assert_eq!(shell_escape("plain"), "plain");
    }

    #[test]
    fn toml_escape_special_chars() {
        assert_eq!(toml_escape("plain"), "plain");
        assert_eq!(toml_escape("a\"b"), "a\\\"b");
        assert_eq!(toml_escape("a\\b"), "a\\\\b");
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
}

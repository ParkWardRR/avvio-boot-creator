use serde::{Deserialize, Serialize};

fn default_timezone() -> String { "Etc/UTC".into() }
fn default_locale() -> String { "en_US.UTF-8".into() }
fn default_keyboard() -> String { "us".into() }
fn default_disk() -> String { "auto".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnattendConfig {
    pub hostname: String,
    pub username: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub ssh_key: Option<String>,
    #[serde(default = "default_timezone")]
    pub timezone: String,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default = "default_keyboard")]
    pub keyboard: String,
    #[serde(default)]
    pub packages: Vec<String>,
    #[serde(default)]
    pub auto_updates: bool,
    #[serde(default = "default_disk")]
    pub disk: String,
}

impl Default for UnattendConfig {
    fn default() -> Self {
        Self {
            hostname: "avvio-host".into(),
            username: "user".into(),
            password: None,
            ssh_key: None,
            timezone: default_timezone(),
            locale: default_locale(),
            keyboard: default_keyboard(),
            packages: Vec::new(),
            auto_updates: false,
            disk: default_disk(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum UnattendFormat {
    Preseed,
    Kickstart,
    CloudInit,
}

pub fn detect_format(os: &str) -> Option<UnattendFormat> {
    let lower = os.to_ascii_lowercase();
    if lower.contains("ubuntu")
        || lower.contains("debian")
        || lower.contains("mint")
        || lower.contains("kali")
        || lower.contains("elementary")
        || lower.contains("pop!_os")
        || lower.contains("pop_os")
        || lower.contains("zorin")
    {
        Some(UnattendFormat::Preseed)
    } else if lower.contains("fedora")
        || lower.contains("centos")
        || lower.contains("rhel")
        || lower.contains("red hat")
        || lower.contains("almalinux")
        || lower.contains("rocky")
        || lower.contains("oracle linux")
    {
        Some(UnattendFormat::Kickstart)
    } else if lower.contains("cloud")
        || lower.contains("nixos")
        || lower.contains("arch")
        || lower.contains("opensuse")
        || lower.contains("alpine")
        || lower.contains("manjaro")
    {
        Some(UnattendFormat::CloudInit)
    } else {
        None
    }
}

/// SHA-256 crypt (`$5$`) password hash with random 16-char salt.
pub fn hash_password(password: &str) -> String {
    let mut salt_bytes = [0u8; 12];
    getrandom::fill(&mut salt_bytes).expect("getrandom failed");
    let salt: String = salt_bytes
        .iter()
        .map(|b| {
            const CHARS: &[u8] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
            CHARS[(*b as usize) % CHARS.len()] as char
        })
        .collect();
    hash_password_with_salt(password, &salt)
}

fn hash_password_with_salt(password: &str, salt: &str) -> String {
    // SHA-256 crypt ($5$) — simplified implementation per crypt(3).
    // Rounds fixed at 5000 (the default).
    let rounds: u32 = 5000;
    let p = password.as_bytes();
    let s = salt.as_bytes();

    // Step 1-3: digest B = sha256(password + salt + password)
    let digest_b = sha256_cat(&[p, s, p]);

    // Step 4-8: digest A
    let mut a_input: Vec<u8> = Vec::new();
    a_input.extend_from_slice(p);
    a_input.extend_from_slice(s);
    // Step 9-10: add bytes from digest_b for password length
    let plen = p.len();
    let mut remaining = plen;
    while remaining >= 32 {
        a_input.extend_from_slice(&digest_b);
        remaining -= 32;
    }
    if remaining > 0 {
        a_input.extend_from_slice(&digest_b[..remaining]);
    }
    // Step 11: bit-loop over password length
    let mut n = plen;
    while n > 0 {
        if n & 1 != 0 {
            a_input.extend_from_slice(&digest_b);
        } else {
            a_input.extend_from_slice(p);
        }
        n >>= 1;
    }
    let mut digest_a = sha256_raw(&a_input);

    // Step 12: digest P
    let mut p_input: Vec<u8> = Vec::new();
    for _ in 0..plen {
        p_input.extend_from_slice(p);
    }
    let digest_p_full = sha256_raw(&p_input);
    let mut p_bytes = Vec::with_capacity(plen);
    let mut rem = plen;
    while rem >= 32 {
        p_bytes.extend_from_slice(&digest_p_full);
        rem -= 32;
    }
    if rem > 0 {
        p_bytes.extend_from_slice(&digest_p_full[..rem]);
    }

    // Step 13: digest S
    let mut s_input: Vec<u8> = Vec::new();
    for _ in 0..(16 + digest_a[0] as usize) {
        s_input.extend_from_slice(s);
    }
    let digest_s_full = sha256_raw(&s_input);
    let slen = s.len();
    let mut s_bytes = Vec::with_capacity(slen);
    let mut rem = slen;
    while rem >= 32 {
        s_bytes.extend_from_slice(&digest_s_full);
        rem -= 32;
    }
    if rem > 0 {
        s_bytes.extend_from_slice(&digest_s_full[..rem]);
    }

    // Step 14: rounds
    for i in 0..rounds {
        let mut c_input: Vec<u8> = Vec::new();
        if i % 2 != 0 {
            c_input.extend_from_slice(&p_bytes);
        } else {
            c_input.extend_from_slice(&digest_a);
        }
        if i % 3 != 0 {
            c_input.extend_from_slice(&s_bytes);
        }
        if i % 7 != 0 {
            c_input.extend_from_slice(&p_bytes);
        }
        if i % 2 != 0 {
            c_input.extend_from_slice(&digest_a);
        } else {
            c_input.extend_from_slice(&p_bytes);
        }
        digest_a = sha256_raw(&c_input);
    }

    // Step 15: encode to base64-ish
    let hash_str = crypt_base64_encode(&digest_a);
    format!("$5${salt}${hash_str}")
}

fn sha256_raw(data: &[u8]) -> [u8; 32] {
    avvio_simd::sha256(data)
}

fn sha256_cat(slices: &[&[u8]]) -> [u8; 32] {
    let mut hasher = avvio_simd::Sha256::new();
    for s in slices {
        hasher.update(s);
    }
    hasher.finalize()
}

fn crypt_base64_encode(hash: &[u8; 32]) -> String {
    const CHARS: &[u8] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut out = String::with_capacity(43);

    // SHA-256 crypt base64 encoding order per crypt(3)
    let groups: &[(usize, usize, usize)] = &[
        (0, 10, 20),
        (21, 1, 11),
        (12, 22, 2),
        (3, 13, 23),
        (24, 4, 14),
        (15, 25, 5),
        (6, 16, 26),
        (27, 7, 17),
        (18, 28, 8),
        (9, 19, 29),
    ];

    for &(a, b, c) in groups {
        let v = (hash[a] as u32) << 16 | (hash[b] as u32) << 8 | hash[c] as u32;
        for shift in 0..4 {
            out.push(CHARS[((v >> (shift * 6)) & 0x3F) as usize] as char);
        }
    }

    // Last group: bytes 30, 31 (only 2 bytes → 3 chars)
    let v = (hash[30] as u32) << 8 | hash[31] as u32;
    for shift in 0..3 {
        out.push(CHARS[((v >> (shift * 6)) & 0x3F) as usize] as char);
    }

    out
}

pub fn generate_preseed(config: &UnattendConfig) -> String {
    let hashed = config
        .password
        .as_deref()
        .map(hash_password)
        .unwrap_or_else(|| "!".into());

    let mut lines = Vec::new();
    lines.push("# Avvio auto-generated preseed".into());
    lines.push(format!("d-i debian-installer/locale string {}", config.locale));
    lines.push(format!(
        "d-i keyboard-configuration/xkb-keymap select {}",
        config.keyboard
    ));
    lines.push(format!("d-i time/zone string {}", config.timezone));
    lines.push(format!(
        "d-i netcfg/get_hostname string {}",
        config.hostname
    ));
    lines.push("d-i netcfg/get_domain string local".into());

    lines.push(format!("d-i passwd/username string {}", config.username));
    lines.push(format!(
        "d-i passwd/user-password-crypted password {hashed}"
    ));

    if let Some(ref key) = config.ssh_key {
        lines.push(format!(
            "d-i preseed/late_command string \
             in-target mkdir -p /home/{}/.ssh; \
             in-target sh -c 'echo \"{}\" > /home/{}/.ssh/authorized_keys'; \
             in-target chown -R {}:{} /home/{}/.ssh; \
             in-target chmod 700 /home/{}/.ssh; \
             in-target chmod 600 /home/{}/.ssh/authorized_keys",
            config.username, key, config.username, config.username,
            config.username, config.username, config.username, config.username
        ));
    }

    lines.push("d-i partman-auto/method string regular".into());
    lines.push("d-i partman-auto/choose_recipe select atomic".into());
    lines.push("d-i partman-partitioning/confirm_write_new_label boolean true".into());
    lines.push("d-i partman/choose_partition select finish".into());
    lines.push("d-i partman/confirm boolean true".into());
    lines.push("d-i partman/confirm_nooverwrite boolean true".into());

    if config.disk != "auto" {
        lines.push(format!(
            "d-i partman-auto/disk string {}",
            config.disk
        ));
    }

    if !config.packages.is_empty() {
        lines.push(format!(
            "d-i pkgsel/include string {}",
            config.packages.join(" ")
        ));
    }

    if config.auto_updates {
        lines.push(
            "d-i pkgsel/update-policy select unattended-upgrades".into(),
        );
    }

    lines.push("d-i grub-installer/only_debian boolean true".into());
    lines.push("d-i finish-install/reboot_in_progress note".into());

    lines.join("\n") + "\n"
}

pub fn generate_kickstart(config: &UnattendConfig) -> String {
    let hashed = config
        .password
        .as_deref()
        .map(hash_password)
        .unwrap_or_else(|| "!".into());

    let mut lines = Vec::new();
    lines.push("# Avvio auto-generated kickstart".into());
    lines.push(format!("lang {}", config.locale));
    lines.push(format!("keyboard {}", config.keyboard));
    lines.push(format!("timezone {}", config.timezone));
    lines.push("rootpw --lock".into());
    lines.push(format!(
        "user --name={} --password={} --iscrypted --groups=wheel",
        config.username, hashed
    ));
    lines.push("network --bootproto=dhcp --activate".into());

    if config.disk == "auto" {
        lines.push("autopart".into());
        lines.push("clearpart --all --initlabel".into());
    } else {
        lines.push(format!(
            "ignoredisk --only-use={}",
            config.disk.trim_start_matches("/dev/")
        ));
        lines.push("autopart".into());
        lines.push("clearpart --all --initlabel".into());
    }

    if let Some(ref key) = config.ssh_key {
        lines.push(format!("sshkey --username={} \"{}\"", config.username, key));
    }

    lines.push("reboot".into());
    lines.push("%packages".into());
    lines.push("@core".into());
    for pkg in &config.packages {
        lines.push(pkg.clone());
    }
    lines.push("%end".into());

    if config.auto_updates {
        lines.push("%post".into());
        lines.push("dnf install -y dnf-automatic".into());
        lines.push("systemctl enable dnf-automatic-install.timer".into());
        lines.push("%end".into());
    }

    lines.join("\n") + "\n"
}

pub fn generate_cloud_init(config: &UnattendConfig) -> (String, String) {
    let hashed = config
        .password
        .as_deref()
        .map(hash_password)
        .unwrap_or_else(|| "!".into());

    let mut ud = Vec::new();
    ud.push("#cloud-config".into());
    ud.push(format!("hostname: {}", config.hostname));
    ud.push("users:".into());
    ud.push(format!("  - name: {}", config.username));
    ud.push("    groups: [sudo, adm]".into());
    ud.push("    shell: /bin/bash".into());
    ud.push("    sudo: ['ALL=(ALL) NOPASSWD:ALL']".into());

    if config.password.is_some() {
        ud.push("    lock_passwd: false".into());
        ud.push(format!("    passwd: {hashed}"));
    } else {
        ud.push("    lock_passwd: true".into());
    }

    if let Some(ref key) = config.ssh_key {
        ud.push("    ssh_authorized_keys:".into());
        ud.push(format!("      - {key}"));
    }

    ud.push(format!("timezone: {}", config.timezone));
    ud.push(format!("locale: {}", config.locale));
    ud.push("keyboard:".into());
    ud.push(format!("  layout: {}", config.keyboard));

    if !config.packages.is_empty() {
        let pkgs: Vec<String> = config.packages.iter().map(|p| format!("\"{p}\"")).collect();
        ud.push(format!("packages: [{}]", pkgs.join(", ")));
    }

    if config.auto_updates {
        ud.push("package_update: true".into());
        ud.push("package_upgrade: true".into());
    }

    let user_data = ud.join("\n") + "\n";

    let mut salt = [0u8; 8];
    getrandom::fill(&mut salt).expect("getrandom failed");
    let instance_id: String = salt.iter().map(|b| format!("{b:02x}")).collect();

    let meta_data = format!(
        "instance-id: avvio-{instance_id}\nlocal-hostname: {}\n",
        config.hostname
    );

    (user_data, meta_data)
}

pub fn generate_unattend(
    format: UnattendFormat,
    config: &UnattendConfig,
) -> Vec<(String, String)> {
    match format {
        UnattendFormat::Preseed => {
            vec![("preseed.cfg".into(), generate_preseed(config))]
        }
        UnattendFormat::Kickstart => {
            vec![("ks.cfg".into(), generate_kickstart(config))]
        }
        UnattendFormat::CloudInit => {
            let (user_data, meta_data) = generate_cloud_init(config);
            vec![
                ("user-data".into(), user_data),
                ("meta-data".into(), meta_data),
            ]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> UnattendConfig {
        UnattendConfig {
            hostname: "testhost".into(),
            username: "testuser".into(),
            password: Some("secret123".into()),
            ssh_key: Some("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAITest test@host".into()),
            timezone: "America/New_York".into(),
            locale: "en_US.UTF-8".into(),
            keyboard: "us".into(),
            packages: vec!["vim".into(), "git".into(), "curl".into()],
            auto_updates: true,
            disk: "/dev/sda".into(),
        }
    }

    #[test]
    fn detect_format_ubuntu() {
        assert_eq!(detect_format("Ubuntu"), Some(UnattendFormat::Preseed));
    }

    #[test]
    fn detect_format_debian() {
        assert_eq!(detect_format("Debian"), Some(UnattendFormat::Preseed));
    }

    #[test]
    fn detect_format_mint() {
        assert_eq!(detect_format("Linux Mint"), Some(UnattendFormat::Preseed));
    }

    #[test]
    fn detect_format_kali() {
        assert_eq!(detect_format("Kali Linux"), Some(UnattendFormat::Preseed));
    }

    #[test]
    fn detect_format_fedora() {
        assert_eq!(detect_format("Fedora"), Some(UnattendFormat::Kickstart));
    }

    #[test]
    fn detect_format_centos() {
        assert_eq!(detect_format("CentOS"), Some(UnattendFormat::Kickstart));
    }

    #[test]
    fn detect_format_almalinux() {
        assert_eq!(detect_format("AlmaLinux"), Some(UnattendFormat::Kickstart));
    }

    #[test]
    fn detect_format_rocky() {
        assert_eq!(detect_format("Rocky Linux"), Some(UnattendFormat::Kickstart));
    }

    #[test]
    fn detect_format_arch() {
        assert_eq!(detect_format("Arch Linux"), Some(UnattendFormat::CloudInit));
    }

    #[test]
    fn detect_format_alpine() {
        assert_eq!(detect_format("Alpine"), Some(UnattendFormat::CloudInit));
    }

    #[test]
    fn detect_format_opensuse() {
        assert_eq!(detect_format("openSUSE"), Some(UnattendFormat::CloudInit));
    }

    #[test]
    fn detect_format_unknown() {
        assert_eq!(detect_format("Windows 11"), None);
    }

    #[test]
    fn detect_format_case_insensitive() {
        assert_eq!(detect_format("UBUNTU"), Some(UnattendFormat::Preseed));
        assert_eq!(detect_format("fedora"), Some(UnattendFormat::Kickstart));
    }

    #[test]
    fn preseed_contains_locale() {
        let cfg = test_config();
        let out = generate_preseed(&cfg);
        assert!(out.contains("d-i debian-installer/locale string en_US.UTF-8"));
    }

    #[test]
    fn preseed_contains_hostname() {
        let cfg = test_config();
        let out = generate_preseed(&cfg);
        assert!(out.contains("d-i netcfg/get_hostname string testhost"));
    }

    #[test]
    fn preseed_contains_username() {
        let cfg = test_config();
        let out = generate_preseed(&cfg);
        assert!(out.contains("d-i passwd/username string testuser"));
    }

    #[test]
    fn preseed_contains_packages() {
        let cfg = test_config();
        let out = generate_preseed(&cfg);
        assert!(out.contains("d-i pkgsel/include string vim git curl"));
    }

    #[test]
    fn preseed_contains_hashed_password() {
        let cfg = test_config();
        let out = generate_preseed(&cfg);
        assert!(out.contains("d-i passwd/user-password-crypted password $5$"));
    }

    #[test]
    fn preseed_specific_disk() {
        let cfg = test_config();
        let out = generate_preseed(&cfg);
        assert!(out.contains("d-i partman-auto/disk string /dev/sda"));
    }

    #[test]
    fn preseed_auto_disk_omits_line() {
        let mut cfg = test_config();
        cfg.disk = "auto".into();
        let out = generate_preseed(&cfg);
        assert!(!out.contains("partman-auto/disk"));
    }

    #[test]
    fn preseed_auto_updates() {
        let cfg = test_config();
        let out = generate_preseed(&cfg);
        assert!(out.contains("unattended-upgrades"));
    }

    #[test]
    fn preseed_ssh_key() {
        let cfg = test_config();
        let out = generate_preseed(&cfg);
        assert!(out.contains("ssh-ed25519"));
        assert!(out.contains("authorized_keys"));
    }

    #[test]
    fn kickstart_contains_timezone() {
        let cfg = test_config();
        let out = generate_kickstart(&cfg);
        assert!(out.contains("timezone America/New_York"));
    }

    #[test]
    fn kickstart_contains_user() {
        let cfg = test_config();
        let out = generate_kickstart(&cfg);
        assert!(out.contains("user --name=testuser --password=$5$"));
    }

    #[test]
    fn kickstart_auto_disk() {
        let mut cfg = test_config();
        cfg.disk = "auto".into();
        let out = generate_kickstart(&cfg);
        assert!(out.contains("autopart"));
        assert!(!out.contains("ignoredisk"));
    }

    #[test]
    fn kickstart_specific_disk() {
        let cfg = test_config();
        let out = generate_kickstart(&cfg);
        assert!(out.contains("ignoredisk --only-use=sda"));
    }

    #[test]
    fn kickstart_packages() {
        let cfg = test_config();
        let out = generate_kickstart(&cfg);
        assert!(out.contains("%packages"));
        assert!(out.contains("vim"));
        assert!(out.contains("git"));
        assert!(out.contains("curl"));
        assert!(out.contains("%end"));
    }

    #[test]
    fn kickstart_ssh_key() {
        let cfg = test_config();
        let out = generate_kickstart(&cfg);
        assert!(out.contains("sshkey --username=testuser"));
    }

    #[test]
    fn kickstart_auto_updates() {
        let cfg = test_config();
        let out = generate_kickstart(&cfg);
        assert!(out.contains("dnf-automatic"));
    }

    #[test]
    fn cloud_init_hostname() {
        let cfg = test_config();
        let (ud, md) = generate_cloud_init(&cfg);
        assert!(ud.contains("hostname: testhost"));
        assert!(md.contains("local-hostname: testhost"));
    }

    #[test]
    fn cloud_init_user_data_header() {
        let cfg = test_config();
        let (ud, _) = generate_cloud_init(&cfg);
        assert!(ud.starts_with("#cloud-config\n"));
    }

    #[test]
    fn cloud_init_ssh_key() {
        let cfg = test_config();
        let (ud, _) = generate_cloud_init(&cfg);
        assert!(ud.contains("ssh_authorized_keys:"));
        assert!(ud.contains("ssh-ed25519"));
    }

    #[test]
    fn cloud_init_packages() {
        let cfg = test_config();
        let (ud, _) = generate_cloud_init(&cfg);
        assert!(ud.contains("packages: [\"vim\", \"git\", \"curl\"]"));
    }

    #[test]
    fn cloud_init_meta_data_instance_id() {
        let cfg = test_config();
        let (_, md) = generate_cloud_init(&cfg);
        assert!(md.starts_with("instance-id: avvio-"));
    }

    #[test]
    fn cloud_init_password_hash() {
        let cfg = test_config();
        let (ud, _) = generate_cloud_init(&cfg);
        assert!(ud.contains("passwd: $5$"));
        assert!(ud.contains("lock_passwd: false"));
    }

    #[test]
    fn cloud_init_no_password() {
        let mut cfg = test_config();
        cfg.password = None;
        let (ud, _) = generate_cloud_init(&cfg);
        assert!(ud.contains("lock_passwd: true"));
        assert!(!ud.contains("\n    passwd:"));
    }

    #[test]
    fn cloud_init_auto_updates() {
        let cfg = test_config();
        let (ud, _) = generate_cloud_init(&cfg);
        assert!(ud.contains("package_update: true"));
        assert!(ud.contains("package_upgrade: true"));
    }

    #[test]
    fn generate_unattend_preseed() {
        let cfg = test_config();
        let files = generate_unattend(UnattendFormat::Preseed, &cfg);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "preseed.cfg");
        assert!(files[0].1.contains("d-i"));
    }

    #[test]
    fn generate_unattend_kickstart() {
        let cfg = test_config();
        let files = generate_unattend(UnattendFormat::Kickstart, &cfg);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "ks.cfg");
        assert!(files[0].1.contains("%packages"));
    }

    #[test]
    fn generate_unattend_cloud_init() {
        let cfg = test_config();
        let files = generate_unattend(UnattendFormat::CloudInit, &cfg);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].0, "user-data");
        assert_eq!(files[1].0, "meta-data");
    }

    #[test]
    fn default_config_values() {
        let cfg = UnattendConfig::default();
        assert_eq!(cfg.timezone, "Etc/UTC");
        assert_eq!(cfg.locale, "en_US.UTF-8");
        assert_eq!(cfg.keyboard, "us");
        assert_eq!(cfg.disk, "auto");
        assert!(cfg.packages.is_empty());
        assert!(!cfg.auto_updates);
    }

    #[test]
    fn config_serde_roundtrip() {
        let cfg = test_config();
        let json = serde_json::to_string(&cfg).unwrap();
        let restored: UnattendConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.hostname, cfg.hostname);
        assert_eq!(restored.username, cfg.username);
        assert_eq!(restored.password, cfg.password);
        assert_eq!(restored.ssh_key, cfg.ssh_key);
        assert_eq!(restored.packages.len(), cfg.packages.len());
    }

    #[test]
    fn config_serde_defaults() {
        let json = r#"{"hostname":"h","username":"u"}"#;
        let cfg: UnattendConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.timezone, "Etc/UTC");
        assert_eq!(cfg.disk, "auto");
    }

    #[test]
    fn empty_packages_list() {
        let mut cfg = test_config();
        cfg.packages = Vec::new();
        let preseed = generate_preseed(&cfg);
        assert!(!preseed.contains("pkgsel/include"));
        let ks = generate_kickstart(&cfg);
        assert!(ks.contains("@core"));
        let (ud, _) = generate_cloud_init(&cfg);
        assert!(!ud.contains("packages:"));
    }

    #[test]
    fn hash_password_format() {
        let h = hash_password("test");
        assert!(h.starts_with("$5$"), "hash should start with $5$: {h}");
        let parts: Vec<&str> = h.splitn(4, '$').collect();
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[1], "5");
        assert_eq!(parts[2].len(), 12); // salt length
        assert_eq!(parts[3].len(), 43); // hash length
    }

    #[test]
    fn hash_password_deterministic_with_salt() {
        let a = hash_password_with_salt("hello", "testsalt1234");
        let b = hash_password_with_salt("hello", "testsalt1234");
        assert_eq!(a, b);
    }

    #[test]
    fn hash_password_different_passwords_differ() {
        let a = hash_password_with_salt("hello", "testsalt1234");
        let b = hash_password_with_salt("world", "testsalt1234");
        assert_ne!(a, b);
    }

    #[test]
    fn hash_password_different_salts_differ() {
        let a = hash_password_with_salt("hello", "salt00000001");
        let b = hash_password_with_salt("hello", "salt00000002");
        assert_ne!(a, b);
    }

    #[test]
    fn preseed_no_password() {
        let mut cfg = test_config();
        cfg.password = None;
        let out = generate_preseed(&cfg);
        assert!(out.contains("user-password-crypted password !"));
    }

    #[test]
    fn kickstart_no_password() {
        let mut cfg = test_config();
        cfg.password = None;
        let out = generate_kickstart(&cfg);
        assert!(out.contains("--password=! --iscrypted"));
    }
}

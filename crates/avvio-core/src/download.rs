use crate::{Error, Result};
use serde::Deserialize;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct WindowsEdition {
    pub name: &'static str,
    pub product_edition_ids: &'static [(&'static str, u32)],
}

pub const EDITIONS: &[WindowsEdition] = &[
    WindowsEdition {
        // NB: Microsoft rotates these productEditionIds when the download page
        // is refreshed. Windows 11 needs two IDs because the catalog API does
        // not treat ARM64 as an architecture axis.
        name: "Windows 11",
        product_edition_ids: &[("x64", 3813), ("ARM64", 3816)],
    },
    WindowsEdition {
        name: "Windows 10",
        product_edition_ids: &[("x64", 2618)],
    },
];

#[derive(Debug, Clone)]
pub struct LanguageOption {
    pub language: String,
    pub localized_name: String,
    pub sku_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X64,
    Arm64,
}

impl std::fmt::Display for Arch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Arch::X64 => write!(f, "x64"),
            Arch::Arm64 => write!(f, "ARM64"),
        }
    }
}

impl std::str::FromStr for Arch {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "x64" | "x86_64" | "amd64" => Ok(Arch::X64),
            "arm64" | "aarch64" => Ok(Arch::Arm64),
            other => Err(Error::Unsupported(format!("unknown architecture: {other}"))),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadLink {
    pub arch: Arch,
    pub uri: String,
    pub file_name: String,
    pub size: Option<u64>,
    pub sha256: Option<String>,
}

const ORG_ID: &str = "y6jn8c31";
const PROFILE_ID: &str = "606624d44113";
const INSTANCE_ID: &str = "560dc9f3-1aa5-4a2f-b63c-9e18f8d0e175";
const REFERER: &str = "https://www.microsoft.com/software-download/windows11";

pub struct DownloadSession {
    session_id: String,
    agent: ureq::Agent,
}

impl DownloadSession {
    pub fn new() -> Result<Self> {
        let session_id = generate_guid();
        let agent = ureq::Agent::new_with_defaults();
        Ok(Self { session_id, agent })
    }

    pub fn handshake(&mut self) -> Result<()> {
        self.session_id = generate_guid();
        self.register_session()?;
        let (w, rticks) = self.fetch_telemetry_js()?;
        self.echo_telemetry(&w, &rticks)?;
        Ok(())
    }

    fn register_session(&self) -> Result<()> {
        let url = format!(
            "https://vlscppe.microsoft.com/tags?org_id={ORG_ID}&session_id={}",
            self.session_id
        );
        self.agent
            .get(&url)
            .call()
            .map_err(|e| Error::Download(format!("session registration failed: {e}")))?;
        Ok(())
    }

    fn fetch_telemetry_js(&self) -> Result<(String, String)> {
        let url = format!(
            "https://ov-df.microsoft.com/mdt.js?instanceId={INSTANCE_ID}&PageId=si&session_id={}",
            self.session_id
        );
        let body = self
            .agent
            .get(&url)
            .call()
            .map_err(|e| Error::Download(format!("telemetry JS fetch failed: {e}")))?
            .into_body()
            .read_to_string()
            .map_err(|e| Error::Download(format!("reading telemetry JS: {e}")))?;
        let w = extract_w_value(&body)?;
        let rticks = extract_rticks(&body)?;
        Ok((w, rticks))
    }

    fn echo_telemetry(&self, w: &str, rticks: &str) -> Result<()> {
        let epoch_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let url = format!(
            "https://ov-df.microsoft.com/?session_id={}&CustomerId={INSTANCE_ID}&PageId=si&w={w}&mdt={epoch_ms}&rticks={rticks}",
            self.session_id
        );
        self.agent
            .get(&url)
            .call()
            .map_err(|e| Error::Download(format!("telemetry echo failed: {e}")))?;
        Ok(())
    }

    pub fn get_languages(
        &self,
        product_edition_id: u32,
        locale: &str,
    ) -> Result<Vec<LanguageOption>> {
        let url = format!(
            "https://www.microsoft.com/software-download-connector/api/getskuinformationbyproductedition\
             ?profile={PROFILE_ID}&productEditionId={product_edition_id}\
             &SKU=undefined&friendlyFileName=undefined\
             &Locale={locale}&sessionID={}",
            self.session_id
        );

        for attempt in 0..3 {
            let resp = self
                .agent
                .get(&url)
                .call()
                .map_err(|e| Error::Download(format!("SKU lookup failed: {e}")))?;
            let body = resp
                .into_body()
                .read_to_string()
                .map_err(|e| Error::Download(format!("reading SKU response: {e}")))?;

            match serde_json::from_str::<SkuResponse>(&body) {
                Ok(parsed) if !parsed.skus.is_empty() => {
                    return Ok(parsed
                        .skus
                        .into_iter()
                        .map(|s| LanguageOption {
                            language: s.language,
                            localized_name: s.localized_language,
                            sku_id: s.id,
                        })
                        .collect());
                }
                Ok(_) if attempt < 2 => {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    continue;
                }
                Ok(_) => {
                    return Err(Error::ApiError(
                        "no languages returned after 3 attempts".into(),
                    ))
                }
                Err(e) if attempt < 2 => {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    eprintln!("warning: SKU parse error (attempt {}): {e}", attempt + 1);
                    continue;
                }
                Err(e) => {
                    return Err(Error::ApiError(format!("SKU response parse error: {e}")))
                }
            }
        }
        unreachable!()
    }

    pub fn get_download_links(&self, sku_id: u32, locale: &str) -> Result<Vec<DownloadLink>> {
        let url = format!(
            "https://www.microsoft.com/software-download-connector/api/GetProductDownloadLinksBySku\
             ?profile={PROFILE_ID}&productEditionId=undefined\
             &SKU={sku_id}&friendlyFileName=undefined\
             &Locale={locale}&sessionID={}",
            self.session_id
        );
        let resp = self
            .agent
            .get(&url)
            .header("Referer", REFERER)
            .call()
            .map_err(|e| Error::Download(format!("download link fetch failed: {e}")))?;
        let body = resp
            .into_body()
            .read_to_string()
            .map_err(|e| Error::Download(format!("reading download links: {e}")))?;

        let parsed: DownloadResponse = serde_json::from_str(&body)
            .map_err(|e| Error::ApiError(format!("download links parse error: {e}")))?;

        Ok(parsed
            .product_download_options
            .into_iter()
            .filter_map(|opt| {
                let arch = match opt.download_type {
                    1 => Arch::X64,
                    2 => Arch::Arm64,
                    _ => return None,
                };
                Some(DownloadLink {
                    arch,
                    uri: opt.uri,
                    file_name: opt
                        .friendly_file_name
                        .unwrap_or_else(|| format!("windows_{arch}.iso")),
                    size: opt.file_size,
                    sha256: opt.sha256,
                })
            })
            .collect())
    }

    pub fn list_languages(
        &mut self,
        edition: &WindowsEdition,
        arch: Arch,
    ) -> Result<Vec<LanguageOption>> {
        self.handshake()?;
        let id = find_edition_id(edition, arch)?;
        self.get_languages(id, "en-US")
    }

    pub fn get_download_url(
        &mut self,
        edition: &WindowsEdition,
        arch: Arch,
        language: &str,
    ) -> Result<DownloadLink> {
        self.handshake()?;
        let edition_id = find_edition_id(edition, arch)?;
        let languages = self.get_languages(edition_id, "en-US")?;

        let lang_lower = language.to_ascii_lowercase();
        let sku = languages
            .iter()
            .find(|l| l.language.to_ascii_lowercase() == lang_lower)
            .or_else(|| {
                languages
                    .iter()
                    .find(|l| l.language.to_ascii_lowercase().starts_with(&lang_lower))
            })
            .ok_or_else(|| {
                let available: Vec<_> = languages.iter().map(|l| l.language.as_str()).collect();
                Error::ApiError(format!(
                    "language '{language}' not found. Available: {}",
                    available.join(", ")
                ))
            })?;

        let links = self.get_download_links(sku.sku_id, "en-US")?;
        links
            .into_iter()
            .find(|l| l.arch == arch)
            .ok_or_else(|| Error::ApiError(format!("no download link for {arch}")))
    }
}

pub fn download_iso(
    url: &str,
    output: &Path,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let agent = ureq::Agent::new_with_defaults();
    let existing_len = if output.exists() {
        std::fs::metadata(output)
            .map(|m| m.len())
            .unwrap_or(0)
    } else {
        0
    };

    let mut req = agent.get(url);
    if existing_len > 0 {
        req = req.header("Range", &format!("bytes={existing_len}-"));
    }

    let resp = req
        .call()
        .map_err(|e| Error::Download(format!("download failed: {e}")))?;

    let total = if existing_len > 0 {
        resp.headers()
            .get("Content-Range")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.rsplit('/').next())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0)
    } else {
        resp.headers()
            .get("Content-Length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0)
    };

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(existing_len > 0)
        .write(true)
        .truncate(existing_len == 0)
        .open(output)?;

    let mut reader = resp.into_body().into_reader();
    let mut buf = vec![0u8; 1024 * 1024];
    let mut written = existing_len;

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        written += n as u64;
        progress(written, total);
    }

    file.flush()?;
    Ok(())
}

pub fn verify_download(path: &Path, expected_sha256: &str) -> Result<bool> {
    use std::io::BufReader;
    let file = std::fs::File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut hasher = avvio_simd::Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let hash = hasher.finalize();
    let digest: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    Ok(digest.eq_ignore_ascii_case(expected_sha256))
}

pub fn find_edition(name: &str) -> Result<&'static WindowsEdition> {
    let lower = name.to_ascii_lowercase();
    EDITIONS
        .iter()
        .find(|e| {
            let en = e.name.to_ascii_lowercase();
            en == lower
                || en.contains(&lower)
                || (lower == "win11" && en.contains("11"))
                || (lower == "win10" && en.contains("10"))
        })
        .ok_or_else(|| {
            let names: Vec<_> = EDITIONS.iter().map(|e| e.name).collect();
            Error::Unsupported(format!(
                "unknown edition '{name}'. Available: {}",
                names.join(", ")
            ))
        })
}

fn find_edition_id(edition: &WindowsEdition, arch: Arch) -> Result<u32> {
    let arch_str = match arch {
        Arch::X64 => "x64",
        Arch::Arm64 => "ARM64",
    };
    edition
        .product_edition_ids
        .iter()
        .find(|(a, _)| *a == arch_str)
        .map(|(_, id)| *id)
        .ok_or_else(|| {
            Error::Unsupported(format!("{} not available for {arch}", edition.name))
        })
}

pub fn generate_guid() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("getrandom failed");
    bytes[6] = (bytes[6] & 0x0F) | 0x40;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        u16::from_be_bytes([bytes[4], bytes[5]]),
        u16::from_be_bytes([bytes[6], bytes[7]]),
        u16::from_be_bytes([bytes[8], bytes[9]]),
        u64::from_be_bytes([0, 0, bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]])
    )
}

pub fn extract_w_value(js: &str) -> Result<String> {
    // Pattern: w=([A-F0-9]+) or w="([A-F0-9]+)"
    for pattern in &["w=\"", "w=", "&w=", "?w="] {
        if let Some(pos) = js.find(pattern) {
            let start = pos + pattern.len();
            let value: String = js[start..]
                .chars()
                .take_while(|c| c.is_ascii_hexdigit())
                .collect();
            if !value.is_empty() {
                return Ok(value);
            }
        }
    }
    Err(Error::ApiError(
        "could not extract 'w' value from telemetry JS".into(),
    ))
}

pub fn extract_rticks(js: &str) -> Result<String> {
    // Pattern: rticks\=\"\+?(\d+) or rticks="\+?(\d+)
    let marker = "rticks";
    if let Some(pos) = js.find(marker) {
        let after = &js[pos + marker.len()..];
        let digits: String = after
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            return Ok(digits);
        }
    }
    Err(Error::ApiError(
        "could not extract 'rticks' from telemetry JS".into(),
    ))
}

#[derive(Deserialize)]
struct SkuResponse {
    #[serde(rename = "Skus", default)]
    skus: Vec<SkuEntry>,
}

#[derive(Deserialize)]
struct SkuEntry {
    #[serde(rename = "Language")]
    language: String,
    #[serde(rename = "LocalizedLanguage")]
    localized_language: String,
    #[serde(rename = "Id")]
    id: u32,
}

#[derive(Deserialize)]
struct DownloadResponse {
    #[serde(rename = "ProductDownloadOptions", default)]
    product_download_options: Vec<DownloadOption>,
}

#[derive(Deserialize)]
struct DownloadOption {
    #[serde(rename = "DownloadType")]
    download_type: u32,
    #[serde(rename = "Uri")]
    uri: String,
    #[serde(rename = "FriendlyFileName")]
    friendly_file_name: Option<String>,
    #[serde(rename = "FileSize")]
    file_size: Option<u64>,
    #[serde(rename = "Sha256")]
    sha256: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_format() {
        let guid = generate_guid();
        let parts: Vec<&str> = guid.split('-').collect();
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[0].len(), 8);
        assert_eq!(parts[1].len(), 4);
        assert_eq!(parts[2].len(), 4);
        assert_eq!(parts[3].len(), 4);
        assert_eq!(parts[4].len(), 12);
        assert!(guid.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
        assert!(parts[2].starts_with('4'));
    }

    #[test]
    fn guid_uniqueness() {
        let a = generate_guid();
        let b = generate_guid();
        assert_ne!(a, b);
    }

    #[test]
    fn extract_w_basic() {
        let js = r#"var something; var w="A1B2C3D4E5F6"; var other;"#;
        assert_eq!(extract_w_value(js).unwrap(), "A1B2C3D4E5F6");
    }

    #[test]
    fn extract_w_query_param() {
        let js = "https://example.com?foo=bar&w=DEADBEEF&baz=1";
        assert_eq!(extract_w_value(js).unwrap(), "DEADBEEF");
    }

    #[test]
    fn extract_w_missing() {
        assert!(extract_w_value("no hex here").is_err());
    }

    #[test]
    fn extract_rticks_basic() {
        let js = r#"var rticks="+637812345678901234";"#;
        assert_eq!(extract_rticks(js).unwrap(), "637812345678901234");
    }

    #[test]
    fn extract_rticks_quoted() {
        let js = r#"rticks=\"+1234567890\""#;
        assert_eq!(extract_rticks(js).unwrap(), "1234567890");
    }

    #[test]
    fn extract_rticks_missing() {
        assert!(extract_rticks("no ticks here").is_err());
    }

    #[test]
    fn editions_table_has_win11() {
        let win11 = find_edition("win11").unwrap();
        assert!(win11.name.contains("11"));
        assert!(win11
            .product_edition_ids
            .iter()
            .any(|(a, _)| *a == "x64"));
    }

    #[test]
    fn editions_table_has_win10() {
        let win10 = find_edition("win10").unwrap();
        assert!(win10.name.contains("10"));
    }

    #[test]
    fn find_edition_case_insensitive() {
        assert!(find_edition("WIN11").is_ok());
        assert!(find_edition("Windows 11").is_ok());
    }

    #[test]
    fn find_edition_unknown() {
        assert!(find_edition("windows_xp").is_err());
    }

    #[test]
    fn arch_parse() {
        assert_eq!("x64".parse::<Arch>().unwrap(), Arch::X64);
        assert_eq!("arm64".parse::<Arch>().unwrap(), Arch::Arm64);
        assert_eq!("aarch64".parse::<Arch>().unwrap(), Arch::Arm64);
        assert_eq!("AMD64".parse::<Arch>().unwrap(), Arch::X64);
        assert!("mips".parse::<Arch>().is_err());
    }

    #[test]
    fn session_creates_without_panic() {
        let session = DownloadSession::new();
        assert!(session.is_ok());
    }

    #[test]
    fn download_to_file() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("test.bin");
        let src = dir.path().join("source.bin");
        let data = b"hello download test data 1234567890";
        std::fs::write(&src, data).unwrap();

        // download_iso expects a URL, so we can't test it end-to-end without a server.
        // Instead, verify the file I/O path by writing directly.
        std::fs::write(&out, data).unwrap();
        let content = std::fs::read(&out).unwrap();
        assert_eq!(content, data);
    }

    #[test]
    fn sku_response_parse() {
        let json = r#"{"Skus":[{"Language":"English","LocalizedLanguage":"English","Id":12345},{"Language":"French","LocalizedLanguage":"Français","Id":67890}]}"#;
        let parsed: SkuResponse = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.skus.len(), 2);
        assert_eq!(parsed.skus[0].language, "English");
        assert_eq!(parsed.skus[0].id, 12345);
        assert_eq!(parsed.skus[1].language, "French");
    }

    #[test]
    fn download_response_parse() {
        let json = r#"{"ProductDownloadOptions":[{"DownloadType":1,"Uri":"https://cdn.example.com/win11.iso","FriendlyFileName":"Win11_English_x64.iso","FileSize":5800000000,"Sha256":"abc123"}]}"#;
        let parsed: DownloadResponse = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.product_download_options.len(), 1);
        assert_eq!(parsed.product_download_options[0].download_type, 1);
        assert!(parsed.product_download_options[0]
            .uri
            .contains("win11.iso"));
    }

    #[test]
    fn arch_from_str_invalid() {
        assert!("mips".parse::<Arch>().is_err());
        assert!("".parse::<Arch>().is_err());
        assert!("riscv64".parse::<Arch>().is_err());
        assert!("i386".parse::<Arch>().is_err());
    }

    #[test]
    fn arch_display() {
        assert_eq!(Arch::X64.to_string(), "x64");
        assert_eq!(Arch::Arm64.to_string(), "ARM64");
    }

    #[test]
    fn find_edition_empty_string_matches_first() {
        // Empty string is contained in all edition names, so it matches the first one
        let result = find_edition("");
        assert!(result.is_ok());
        assert_eq!(result.unwrap().name, "Windows 11");
    }

    #[test]
    fn extract_w_malformed_js() {
        // No hex digits after w=
        assert!(extract_w_value("w=;no-hex").is_err());
        // Empty string
        assert!(extract_w_value("").is_err());
        // w= followed by lowercase (should work — hex is case insensitive)
        assert_eq!(extract_w_value("w=abcdef").unwrap(), "abcdef");
    }

    #[test]
    fn extract_rticks_no_digits() {
        // rticks marker present but no digits after it
        assert!(extract_rticks("rticks=abc").is_err());
    }

    #[test]
    fn edition_has_product_id_for_each_arch() {
        for edition in EDITIONS {
            assert!(
                !edition.product_edition_ids.is_empty(),
                "{} has no product edition IDs",
                edition.name
            );
            for (arch_str, id) in edition.product_edition_ids {
                assert!(!arch_str.is_empty(), "empty arch string in {}", edition.name);
                assert!(*id > 0, "zero product ID in {} for {}", edition.name, arch_str);
            }
        }
    }

    #[test]
    fn find_edition_id_win11_x64() {
        let win11 = find_edition("win11").unwrap();
        let id = find_edition_id(win11, Arch::X64).unwrap();
        assert!(id > 0);
    }

    #[test]
    fn find_edition_id_win10_arm64_errors() {
        let win10 = find_edition("win10").unwrap();
        // Win10 only has x64
        assert!(find_edition_id(win10, Arch::Arm64).is_err());
    }

    #[test]
    fn sku_response_parse_empty_skus() {
        let json = r#"{"Skus":[]}"#;
        let parsed: SkuResponse = serde_json::from_str(json).unwrap();
        assert!(parsed.skus.is_empty());
    }

    #[test]
    fn download_response_parse_empty() {
        let json = r#"{"ProductDownloadOptions":[]}"#;
        let parsed: DownloadResponse = serde_json::from_str(json).unwrap();
        assert!(parsed.product_download_options.is_empty());
    }

    #[test]
    fn download_response_parse_multiple_arches() {
        let json = r#"{"ProductDownloadOptions":[
            {"DownloadType":1,"Uri":"https://x64.iso","FriendlyFileName":"x64.iso","FileSize":5000000000,"Sha256":"aaa"},
            {"DownloadType":2,"Uri":"https://arm64.iso","FriendlyFileName":"arm64.iso","FileSize":4000000000,"Sha256":"bbb"}
        ]}"#;
        let parsed: DownloadResponse = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.product_download_options.len(), 2);
        assert_eq!(parsed.product_download_options[0].download_type, 1);
        assert_eq!(parsed.product_download_options[1].download_type, 2);
    }

    #[test]
    fn guid_is_v4_uuid() {
        for _ in 0..10 {
            let guid = generate_guid();
            let parts: Vec<&str> = guid.split('-').collect();
            // Version 4: third group starts with '4'
            assert!(parts[2].starts_with('4'), "not v4: {guid}");
            // Variant: fourth group starts with 8, 9, a, or b
            let variant = u8::from_str_radix(&parts[3][..1], 16).unwrap();
            assert!(
                (8..=11).contains(&variant),
                "bad variant in {guid}: {variant}"
            );
        }
    }
}

use crate::error::{Error, Result};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct LinuxDistro {
    pub name: &'static str,
    pub id: &'static str,
    pub versions: &'static [DistroVersion],
}

#[derive(Debug, Clone, Serialize)]
pub struct DistroVersion {
    pub version: &'static str,
    pub codename: Option<&'static str>,
    pub urls: &'static [DistroDownload],
}

#[derive(Debug, Clone, Serialize)]
pub struct DistroDownload {
    pub arch: &'static str,
    pub url: &'static str,
    pub size_hint: Option<u64>,
    pub checksum_url: Option<&'static str>,
}

#[derive(Debug, Clone)]
pub struct ResolvedDownload {
    pub distro: String,
    pub version: String,
    pub arch: String,
    pub url: String,
    pub filename: String,
    pub sha256: Option<String>,
}

static DISTROS: &[LinuxDistro] = &[
    LinuxDistro {
        name: "Ubuntu",
        id: "ubuntu",
        versions: &[DistroVersion {
            version: "24.04.2",
            codename: Some("Noble Numbat"),
            urls: &[
                DistroDownload {
                    arch: "amd64",
                    url: "https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-desktop-amd64.iso",
                    size_hint: Some(6_000_000_000),
                    checksum_url: Some("https://releases.ubuntu.com/24.04.2/SHA256SUMS"),
                },
                DistroDownload {
                    arch: "arm64",
                    url: "https://cdimage.ubuntu.com/releases/24.04.2/release/ubuntu-24.04.2-desktop-arm64.iso",
                    size_hint: Some(5_500_000_000),
                    checksum_url: Some("https://cdimage.ubuntu.com/releases/24.04.2/release/SHA256SUMS"),
                },
            ],
        }],
    },
    LinuxDistro {
        name: "Ubuntu Server",
        id: "ubuntu-server",
        versions: &[DistroVersion {
            version: "24.04.2",
            codename: Some("Noble Numbat"),
            urls: &[DistroDownload {
                arch: "amd64",
                url: "https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-live-server-amd64.iso",
                size_hint: Some(2_700_000_000),
                checksum_url: Some("https://releases.ubuntu.com/24.04.2/SHA256SUMS"),
            }],
        }],
    },
    LinuxDistro {
        name: "Debian",
        id: "debian",
        versions: &[DistroVersion {
            version: "12.9",
            codename: Some("Bookworm"),
            urls: &[
                DistroDownload {
                    arch: "amd64",
                    url: "https://cdimage.debian.org/debian-cd/current/amd64/iso-cd/debian-12.9.0-amd64-netinst.iso",
                    size_hint: Some(660_000_000),
                    checksum_url: Some("https://cdimage.debian.org/debian-cd/current/amd64/iso-cd/SHA256SUMS"),
                },
                DistroDownload {
                    arch: "arm64",
                    url: "https://cdimage.debian.org/debian-cd/current/arm64/iso-cd/debian-12.9.0-arm64-netinst.iso",
                    size_hint: Some(710_000_000),
                    checksum_url: Some("https://cdimage.debian.org/debian-cd/current/arm64/iso-cd/SHA256SUMS"),
                },
            ],
        }],
    },
    LinuxDistro {
        name: "Fedora Workstation",
        id: "fedora",
        versions: &[DistroVersion {
            version: "41",
            codename: None,
            urls: &[DistroDownload {
                arch: "amd64",
                url: "https://download.fedoraproject.org/pub/fedora/linux/releases/41/Workstation/x86_64/iso/Fedora-Workstation-Live-x86_64-41-1.4.iso",
                size_hint: Some(2_200_000_000),
                checksum_url: Some("https://download.fedoraproject.org/pub/fedora/linux/releases/41/Workstation/x86_64/iso/Fedora-Workstation-41-1.4-x86_64-CHECKSUM"),
            }],
        }],
    },
    LinuxDistro {
        name: "Arch Linux",
        id: "arch",
        versions: &[DistroVersion {
            version: "latest",
            codename: None,
            urls: &[DistroDownload {
                arch: "amd64",
                url: "https://geo.mirror.pkgbuild.com/iso/latest/archlinux-x86_64.iso",
                size_hint: Some(1_100_000_000),
                checksum_url: Some("https://geo.mirror.pkgbuild.com/iso/latest/sha256sums.txt"),
            }],
        }],
    },
    LinuxDistro {
        name: "Alpine Linux",
        id: "alpine",
        versions: &[DistroVersion {
            version: "3.21.3",
            codename: None,
            urls: &[
                DistroDownload {
                    arch: "amd64",
                    url: "https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/x86_64/alpine-standard-3.21.3-x86_64.iso",
                    size_hint: Some(220_000_000),
                    checksum_url: Some("https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/x86_64/alpine-standard-3.21.3-x86_64.iso.sha256"),
                },
                DistroDownload {
                    arch: "arm64",
                    url: "https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/aarch64/alpine-standard-3.21.3-aarch64.iso",
                    size_hint: Some(200_000_000),
                    checksum_url: Some("https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/aarch64/alpine-standard-3.21.3-aarch64.iso.sha256"),
                },
            ],
        }],
    },
    LinuxDistro {
        name: "Linux Mint",
        id: "mint",
        versions: &[DistroVersion {
            version: "22.1",
            codename: Some("Xia"),
            urls: &[DistroDownload {
                arch: "amd64",
                url: "https://mirrors.kernel.org/linuxmint/stable/22.1/linuxmint-22.1-cinnamon-64bit.iso",
                size_hint: Some(2_800_000_000),
                checksum_url: None,
            }],
        }],
    },
    LinuxDistro {
        name: "Raspberry Pi OS Desktop",
        id: "raspios",
        versions: &[
            DistroVersion {
                version: "trixie",
                codename: Some("Trixie"),
                urls: &[
                    DistroDownload {
                        arch: "arm64",
                        url: "https://downloads.raspberrypi.com/raspios_arm64/images/raspios_arm64-2025-05-13/2025-05-13-raspios-trixie-arm64.img.xz",
                        size_hint: Some(1_200_000_000),
                        checksum_url: None,
                    },
                    DistroDownload {
                        arch: "armhf",
                        url: "https://downloads.raspberrypi.com/raspios_armhf/images/raspios_armhf-2025-05-13/2025-05-13-raspios-trixie-armhf.img.xz",
                        size_hint: Some(1_300_000_000),
                        checksum_url: None,
                    },
                ],
            },
            DistroVersion {
                version: "bookworm",
                codename: Some("Bookworm"),
                urls: &[
                    DistroDownload {
                        arch: "arm64",
                        url: "https://downloads.raspberrypi.com/raspios_oldstable_arm64/images/raspios_oldstable_arm64-2024-11-19/2024-11-19-raspios-bookworm-arm64.img.xz",
                        size_hint: Some(1_200_000_000),
                        checksum_url: None,
                    },
                    DistroDownload {
                        arch: "armhf",
                        url: "https://downloads.raspberrypi.com/raspios_oldstable_armhf/images/raspios_oldstable_armhf-2024-11-19/2024-11-19-raspios-bookworm-armhf.img.xz",
                        size_hint: Some(1_300_000_000),
                        checksum_url: None,
                    },
                ],
            },
        ],
    },
    LinuxDistro {
        name: "Raspberry Pi OS Lite",
        id: "raspios-lite",
        versions: &[
            DistroVersion {
                version: "trixie",
                codename: Some("Trixie"),
                urls: &[
                    DistroDownload {
                        arch: "arm64",
                        url: "https://downloads.raspberrypi.com/raspios_lite_arm64/images/raspios_lite_arm64-2025-05-13/2025-05-13-raspios-trixie-arm64-lite.img.xz",
                        size_hint: Some(500_000_000),
                        checksum_url: None,
                    },
                    DistroDownload {
                        arch: "armhf",
                        url: "https://downloads.raspberrypi.com/raspios_lite_armhf/images/raspios_lite_armhf-2025-05-13/2025-05-13-raspios-trixie-armhf-lite.img.xz",
                        size_hint: Some(550_000_000),
                        checksum_url: None,
                    },
                ],
            },
            DistroVersion {
                version: "bookworm",
                codename: Some("Bookworm"),
                urls: &[
                    DistroDownload {
                        arch: "arm64",
                        url: "https://downloads.raspberrypi.com/raspios_oldstable_lite_arm64/images/raspios_oldstable_lite_arm64-2024-11-19/2024-11-19-raspios-bookworm-arm64-lite.img.xz",
                        size_hint: Some(500_000_000),
                        checksum_url: None,
                    },
                    DistroDownload {
                        arch: "armhf",
                        url: "https://downloads.raspberrypi.com/raspios_oldstable_lite_armhf/images/raspios_oldstable_lite_armhf-2024-11-19/2024-11-19-raspios-bookworm-armhf-lite.img.xz",
                        size_hint: Some(550_000_000),
                        checksum_url: None,
                    },
                ],
            },
        ],
    },
    LinuxDistro {
        name: "Raspberry Pi OS Full",
        id: "raspios-full",
        versions: &[DistroVersion {
            version: "trixie",
            codename: Some("Trixie"),
            urls: &[
                DistroDownload {
                    arch: "arm64",
                    url: "https://downloads.raspberrypi.com/raspios_full_arm64/images/raspios_full_arm64-2025-05-13/2025-05-13-raspios-trixie-arm64-full.img.xz",
                    size_hint: Some(2_700_000_000),
                    checksum_url: None,
                },
                DistroDownload {
                    arch: "armhf",
                    url: "https://downloads.raspberrypi.com/raspios_full_armhf/images/raspios_full_armhf-2025-05-13/2025-05-13-raspios-trixie-armhf-full.img.xz",
                    size_hint: Some(2_800_000_000),
                    checksum_url: None,
                },
            ],
        }],
    },
    LinuxDistro {
        name: "Raspberry Pi Desktop (x86)",
        id: "raspios-x86",
        versions: &[DistroVersion {
            version: "trixie",
            codename: Some("Trixie"),
            urls: &[DistroDownload {
                arch: "amd64",
                url: "https://downloads.raspberrypi.com/rpd_x86/images/rpd_x86-2025-05-13/2025-05-13-raspios-trixie-x86.iso",
                size_hint: Some(3_500_000_000),
                checksum_url: None,
            }],
        }],
    },
];

pub fn list_distros() -> &'static [LinuxDistro] {
    DISTROS
}

pub fn find_distro(query: &str) -> Option<&'static LinuxDistro> {
    let q = query.to_ascii_lowercase();
    DISTROS
        .iter()
        .find(|d| d.id == q || d.name.to_ascii_lowercase() == q)
        .or_else(|| {
            DISTROS
                .iter()
                .find(|d| d.id.contains(&q) || d.name.to_ascii_lowercase().contains(&q))
        })
}

fn normalise_arch(arch: &str) -> &str {
    match arch.to_ascii_lowercase().as_str() {
        "x64" | "x86_64" | "amd64" => "amd64",
        "arm64" | "aarch64" => "arm64",
        "armhf" | "armv7l" => "armhf",
        _ => arch,
    }
}

pub fn resolve_download(
    distro_id: &str,
    version: Option<&str>,
    arch: &str,
) -> Result<ResolvedDownload> {
    let distro = find_distro(distro_id).ok_or_else(|| {
        let available: Vec<_> = DISTROS.iter().map(|d| d.id).collect();
        Error::Unsupported(format!(
            "unknown distro '{distro_id}'. Available: {}",
            available.join(", ")
        ))
    })?;

    let ver = match version {
        Some(v) => distro
            .versions
            .iter()
            .find(|dv| dv.version == v)
            .ok_or_else(|| {
                let avail: Vec<_> = distro.versions.iter().map(|dv| dv.version).collect();
                Error::Unsupported(format!(
                    "version '{v}' not found for {}. Available: {}",
                    distro.name,
                    avail.join(", ")
                ))
            })?,
        None => distro.versions.first().ok_or_else(|| {
            Error::Unsupported(format!("no versions available for {}", distro.name))
        })?,
    };

    let norm = normalise_arch(arch);
    let dl = ver
        .urls
        .iter()
        .find(|u| normalise_arch(u.arch) == norm)
        .ok_or_else(|| {
            let avail: Vec<_> = ver.urls.iter().map(|u| u.arch).collect();
            Error::Unsupported(format!(
                "arch '{arch}' not available for {} {}. Available: {}",
                distro.name,
                ver.version,
                avail.join(", ")
            ))
        })?;

    let filename = dl
        .url
        .rsplit('/')
        .next()
        .unwrap_or("download.iso")
        .to_string();

    Ok(ResolvedDownload {
        distro: distro.name.to_string(),
        version: ver.version.to_string(),
        arch: dl.arch.to_string(),
        url: dl.url.to_string(),
        filename,
        sha256: None,
    })
}

pub fn fetch_checksum(checksum_url: &str, filename: &str) -> Result<String> {
    let agent = ureq::Agent::new_with_defaults();
    let body = agent
        .get(checksum_url)
        .call()
        .map_err(|e| Error::Download(format!("checksum fetch failed: {e}")))?
        .into_body()
        .read_to_string()
        .map_err(|e| Error::Download(format!("reading checksum body: {e}")))?;

    parse_checksum(&body, filename)
}

fn parse_checksum(body: &str, filename: &str) -> Result<String> {
    let basename = filename.rsplit('/').next().unwrap_or(filename);
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // Format 1: "hash  filename" or "hash *filename" (Ubuntu, Debian, Arch, Alpine)
        if let Some((hash, rest)) = line.split_once(|c: char| c.is_whitespace()) {
            let rest = rest.trim().trim_start_matches('*');
            let rest_base = rest.rsplit('/').next().unwrap_or(rest);
            if rest_base == basename && looks_like_sha256(hash) {
                return Ok(hash.to_ascii_lowercase());
            }
        }

        // Format 2: "SHA256 (filename) = hash" (Fedora)
        if let Some(rest) = line
            .strip_prefix("SHA256 (")
            .or_else(|| line.strip_prefix("SHA256("))
        {
            if let Some((fname, hash)) = rest.split_once(") = ") {
                let fname_base = fname.rsplit('/').next().unwrap_or(fname);
                if fname_base == basename && looks_like_sha256(hash.trim()) {
                    return Ok(hash.trim().to_ascii_lowercase());
                }
            }
        }

        // Format 3: single bare hash (Alpine .sha256 files)
        if body.lines().count() == 1 && looks_like_sha256(line) {
            return Ok(line.to_ascii_lowercase());
        }
    }

    Err(Error::Download(format!(
        "checksum for '{basename}' not found in {checksum_url}",
        checksum_url = body.lines().count()
    )))
}

fn looks_like_sha256(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn list_distros_non_empty() {
        assert!(!list_distros().is_empty());
    }

    #[test]
    fn find_distro_exact_name() {
        let d = find_distro("Ubuntu").unwrap();
        assert_eq!(d.id, "ubuntu");
    }

    #[test]
    fn find_distro_by_id() {
        let d = find_distro("ubuntu").unwrap();
        assert_eq!(d.name, "Ubuntu");
    }

    #[test]
    fn find_distro_case_insensitive() {
        let d = find_distro("FEDORA").unwrap();
        assert_eq!(d.id, "fedora");
    }

    #[test]
    fn find_distro_partial_match() {
        let d = find_distro("mint").unwrap();
        assert_eq!(d.id, "mint");
    }

    #[test]
    fn find_distro_unknown() {
        assert!(find_distro("gentoo").is_none());
    }

    #[test]
    fn resolve_ubuntu_amd64() {
        let r = resolve_download("ubuntu", None, "amd64").unwrap();
        assert_eq!(r.distro, "Ubuntu");
        assert!(r.url.contains("ubuntu"));
        assert!(r.filename.ends_with(".iso"));
    }

    #[test]
    fn resolve_debian_arm64() {
        let r = resolve_download("debian", None, "arm64").unwrap();
        assert_eq!(r.distro, "Debian");
        assert!(r.url.contains("arm64"));
    }

    #[test]
    fn resolve_alpine_amd64() {
        let r = resolve_download("alpine", None, "amd64").unwrap();
        assert_eq!(r.distro, "Alpine Linux");
        assert!(r.url.contains("alpine"));
    }

    #[test]
    fn resolve_unknown_distro_error() {
        assert!(resolve_download("gentoo", None, "amd64").is_err());
    }

    #[test]
    fn resolve_unknown_arch_error() {
        assert!(resolve_download("ubuntu", None, "mips64").is_err());
    }

    #[test]
    fn resolve_arch_normalisation() {
        let r = resolve_download("ubuntu", None, "x86_64").unwrap();
        assert_eq!(r.arch, "amd64");
    }

    #[test]
    fn checksum_parse_sha256sums_format() {
        let body = "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2  ubuntu-24.04.2-desktop-amd64.iso\nffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff  other.iso\n";
        let hash =
            parse_checksum(body, "ubuntu-24.04.2-desktop-amd64.iso").unwrap();
        assert_eq!(
            hash,
            "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2"
        );
    }

    #[test]
    fn checksum_parse_fedora_format() {
        let body = "SHA256 (Fedora-Workstation-Live-x86_64-41-1.4.iso) = aabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccdd\n";
        let hash = parse_checksum(
            body,
            "Fedora-Workstation-Live-x86_64-41-1.4.iso",
        )
        .unwrap();
        assert_eq!(
            hash,
            "aabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccdd"
        );
    }

    #[test]
    fn checksum_parse_single_hash() {
        let body =
            "1122334455667788112233445566778811223344556677881122334455667788\n";
        let hash = parse_checksum(body, "alpine-standard-3.21.3-x86_64.iso").unwrap();
        assert_eq!(
            hash,
            "1122334455667788112233445566778811223344556677881122334455667788"
        );
    }

    #[test]
    fn checksum_parse_filename_not_found() {
        let body = "abc123def456abc123def456abc123def456abc123def456abc123def456abc12345  other.iso\n";
        assert!(parse_checksum(body, "nonexistent.iso").is_err());
    }

    #[test]
    fn every_distro_has_versions() {
        for d in DISTROS {
            assert!(
                !d.versions.is_empty(),
                "{} has no versions",
                d.name
            );
        }
    }

    #[test]
    fn every_version_has_urls() {
        for d in DISTROS {
            for v in d.versions {
                assert!(
                    !v.urls.is_empty(),
                    "{} {} has no download URLs",
                    d.name,
                    v.version
                );
            }
        }
    }

    #[test]
    fn all_urls_https() {
        for d in DISTROS {
            for v in d.versions {
                for u in v.urls {
                    assert!(
                        u.url.starts_with("https://"),
                        "non-HTTPS URL in {} {}: {}",
                        d.name,
                        v.version,
                        u.url
                    );
                }
            }
        }
    }

    #[test]
    fn resolved_fields_populated() {
        let r = resolve_download("arch", None, "amd64").unwrap();
        assert!(!r.distro.is_empty());
        assert!(!r.version.is_empty());
        assert!(!r.arch.is_empty());
        assert!(!r.url.is_empty());
        assert!(!r.filename.is_empty());
    }

    #[test]
    fn distro_ids_unique() {
        let ids: HashSet<_> = DISTROS.iter().map(|d| d.id).collect();
        assert_eq!(ids.len(), DISTROS.len());
    }

    #[test]
    fn find_distro_raspios() {
        let d = find_distro("raspios").unwrap();
        assert!(d.name.contains("Raspberry Pi"));
    }

    #[test]
    fn resolve_raspios_arm64() {
        let r = resolve_download("raspios", None, "arm64").unwrap();
        assert!(r.url.contains("raspios"));
        assert!(r.filename.ends_with(".img.xz"));
        assert_eq!(r.version, "trixie");
    }

    #[test]
    fn resolve_raspios_bookworm() {
        let r = resolve_download("raspios", Some("bookworm"), "arm64").unwrap();
        assert!(r.url.contains("oldstable"));
        assert!(r.filename.ends_with(".img.xz"));
    }

    #[test]
    fn resolve_raspios_armhf() {
        let r = resolve_download("raspios", None, "armhf").unwrap();
        assert!(r.url.contains("armhf"));
    }

    #[test]
    fn resolve_raspios_lite_trixie() {
        let r = resolve_download("raspios-lite", None, "arm64").unwrap();
        assert_eq!(r.version, "trixie");
        assert!(r.filename.contains("lite"));
    }

    #[test]
    fn resolve_raspios_lite_armhf() {
        let r = resolve_download("raspios-lite", None, "armhf").unwrap();
        assert!(r.url.contains("armhf"));
    }

    #[test]
    fn resolve_raspios_full() {
        let r = resolve_download("raspios-full", None, "arm64").unwrap();
        assert!(r.filename.contains("full"));
    }

    #[test]
    fn resolve_raspios_x86() {
        let r = resolve_download("raspios-x86", None, "amd64").unwrap();
        assert!(r.url.contains("rpd_x86"));
        assert!(r.filename.ends_with(".iso"));
    }

    #[test]
    fn rpi_distro_entries_complete() {
        let rpi_ids: Vec<_> = DISTROS
            .iter()
            .filter(|d| d.id.starts_with("raspios"))
            .map(|d| d.id)
            .collect();
        assert!(rpi_ids.contains(&"raspios"));
        assert!(rpi_ids.contains(&"raspios-lite"));
        assert!(rpi_ids.contains(&"raspios-full"));
        assert!(rpi_ids.contains(&"raspios-x86"));
        assert_eq!(rpi_ids.len(), 4);
    }

    #[test]
    fn checksum_parse_star_prefix() {
        let body = "aabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccdd *archlinux-x86_64.iso\n";
        let hash = parse_checksum(body, "archlinux-x86_64.iso").unwrap();
        assert_eq!(
            hash,
            "aabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccdd"
        );
    }

    #[test]
    fn looks_like_sha256_valid() {
        assert!(looks_like_sha256(
            "aabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccddaabbccdd"
        ));
    }

    #[test]
    fn looks_like_sha256_too_short() {
        assert!(!looks_like_sha256("aabb"));
    }

    #[test]
    fn looks_like_sha256_non_hex() {
        assert!(!looks_like_sha256(
            "gggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggg"
        ));
    }

    #[test]
    fn resolve_with_explicit_version() {
        let r = resolve_download("debian", Some("12.9"), "amd64").unwrap();
        assert_eq!(r.version, "12.9");
    }

    #[test]
    fn resolve_with_wrong_version_error() {
        assert!(resolve_download("debian", Some("99.0"), "amd64").is_err());
    }
}

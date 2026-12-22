//! SIMD-accelerated SHA-256 and block copy with scalar fallback.
//!
//! Runtime dispatch picks the fastest backend for the current CPU:
//!
//! **SHA-256 (x86_64):** SHA-NI > AVX-512 > AVX2 > scalar
//!   - SHA-NI: hardware SHA rounds (Zen, Ice Lake+, Goldmont+)
//!   - AVX-512: 512-bit message schedule (Skylake-X without SHA-NI)
//!   - AVX2: 256-bit message schedule (Haswell–Coffee Lake without SHA-NI)
//!
//! **SHA-256 (aarch64):** NEON SHA2 > scalar
//!
//! **Block copy (x86_64):** AVX-512 > AVX2 > scalar
//! **Block copy (aarch64):** NEON > scalar
//!
//! **GPU (feature-gated):** Metal (macOS) and CUDA (NVIDIA) multi-buffer SHA-256.

#[cfg(target_arch = "x86_64")]
pub mod avx2;

#[cfg(target_arch = "x86_64")]
pub mod avx2_sha;

#[cfg(target_arch = "x86_64")]
pub mod avx512;

#[cfg(target_arch = "aarch64")]
pub mod neon;

pub mod copy;
pub mod scalar;

#[cfg(any(feature = "metal", feature = "cuda"))]
pub mod gpu;

/// Which SHA-256 backend is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Scalar,
    #[cfg(target_arch = "x86_64")]
    Avx2,
    #[cfg(target_arch = "x86_64")]
    Avx512,
    #[cfg(target_arch = "x86_64")]
    ShaNi,
    #[cfg(target_arch = "aarch64")]
    Neon,
}

impl std::fmt::Display for Backend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Backend::Scalar => write!(f, "scalar"),
            #[cfg(target_arch = "x86_64")]
            Backend::Avx2 => write!(f, "AVX2"),
            #[cfg(target_arch = "x86_64")]
            Backend::Avx512 => write!(f, "AVX-512"),
            #[cfg(target_arch = "x86_64")]
            Backend::ShaNi => write!(f, "SHA-NI"),
            #[cfg(target_arch = "aarch64")]
            Backend::Neon => write!(f, "NEON SHA2"),
        }
    }
}

/// Returns the best available backend for the current CPU.
///
/// Only dispatches to backends that deliver real speedup over scalar:
/// - SHA-NI: hardware SHA rounds (Zen, Ice Lake+, Goldmont+) — huge win
/// - AVX-512: 512-bit message schedule (Skylake-X without SHA-NI)
/// - NEON SHA2: hardware SHA rounds on aarch64 — huge win
///
/// AVX2 message-schedule-only vectorization is omitted because on CPUs
/// without SHA-NI (Haswell–Coffee Lake), it doesn't beat the compiler's
/// optimized scalar code.
pub fn detect_backend() -> Backend {
    #[cfg(target_arch = "x86_64")]
    {
        if avx2::is_available() {
            return Backend::ShaNi;
        }
        if avx512::sha_preferred() {
            return Backend::Avx512;
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        if neon::is_available() {
            return Backend::Neon;
        }
    }
    Backend::Scalar
}

/// Streaming SHA-256 hasher with runtime backend dispatch.
pub struct Sha256 {
    inner: Sha256Inner,
}

enum Sha256Inner {
    Scalar(scalar::Sha256),
    #[cfg(target_arch = "x86_64")]
    Avx2(avx2_sha::Sha256),
    #[cfg(target_arch = "x86_64")]
    Avx512(avx512::Sha256),
    #[cfg(target_arch = "x86_64")]
    ShaNi(avx2::Sha256),
    #[cfg(target_arch = "aarch64")]
    Neon(neon::Sha256),
}

impl Sha256 {
    pub fn new() -> Self {
        match detect_backend() {
            Backend::Scalar => Self {
                inner: Sha256Inner::Scalar(scalar::Sha256::new()),
            },
            #[cfg(target_arch = "x86_64")]
            Backend::Avx2 => Self {
                inner: Sha256Inner::Avx2(avx2_sha::Sha256::new()),
            },
            #[cfg(target_arch = "x86_64")]
            Backend::Avx512 => Self {
                inner: Sha256Inner::Avx512(avx512::Sha256::new()),
            },
            #[cfg(target_arch = "x86_64")]
            Backend::ShaNi => Self {
                inner: Sha256Inner::ShaNi(avx2::Sha256::new()),
            },
            #[cfg(target_arch = "aarch64")]
            Backend::Neon => Self {
                inner: Sha256Inner::Neon(neon::Sha256::new()),
            },
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        match &mut self.inner {
            Sha256Inner::Scalar(h) => h.update(data),
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::Avx2(h) => h.update(data),
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::Avx512(h) => h.update(data),
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::ShaNi(h) => h.update(data),
            #[cfg(target_arch = "aarch64")]
            Sha256Inner::Neon(h) => h.update(data),
        }
    }

    pub fn finalize(self) -> [u8; 32] {
        match self.inner {
            Sha256Inner::Scalar(h) => h.finalize(),
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::Avx2(h) => h.finalize(),
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::Avx512(h) => h.finalize(),
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::ShaNi(h) => h.finalize(),
            #[cfg(target_arch = "aarch64")]
            Sha256Inner::Neon(h) => h.finalize(),
        }
    }

    pub fn backend(&self) -> Backend {
        match &self.inner {
            Sha256Inner::Scalar(_) => Backend::Scalar,
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::Avx2(_) => Backend::Avx2,
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::Avx512(_) => Backend::Avx512,
            #[cfg(target_arch = "x86_64")]
            Sha256Inner::ShaNi(_) => Backend::ShaNi,
            #[cfg(target_arch = "aarch64")]
            Sha256Inner::Neon(_) => Backend::Neon,
        }
    }
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

/// One-shot SHA-256 using the best available backend.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize()
}

/// One-shot SHA-256 returning a lowercase hex string.
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_matches_scalar() {
        let inputs: &[&[u8]] = &[
            b"",
            b"abc",
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            b"The quick brown fox jumps over the lazy dog",
        ];
        for input in inputs {
            assert_eq!(
                sha256(input),
                scalar::sha256(input),
                "dispatch != scalar for {:?}",
                String::from_utf8_lossy(input),
            );
        }
    }

    #[test]
    fn hex_format() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn detect_backend_reports() {
        let b = detect_backend();
        let s = b.to_string();
        assert!(!s.is_empty());
    }

    #[test]
    fn streaming_api() {
        let mut h = Sha256::new();
        h.update(b"abc");
        h.update(b"dbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq");
        let digest = h.finalize();
        assert_eq!(
            digest.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn all_backends_consistent() {
        let data = b"The quick brown fox jumps over the lazy dog";
        let expected = scalar::sha256(data);

        #[cfg(target_arch = "x86_64")]
        {
            if avx2::is_available() {
                assert_eq!(avx2::sha256(data), expected, "SHA-NI != scalar");
            }
            if avx512::is_available() {
                assert_eq!(avx512::sha256(data), expected, "AVX-512 != scalar");
            }
            if avx2_sha::is_available() {
                assert_eq!(avx2_sha::sha256(data), expected, "AVX2 != scalar");
            }
        }

        #[cfg(target_arch = "aarch64")]
        {
            if neon::is_available() {
                assert_eq!(neon::sha256(data), expected, "NEON != scalar");
            }
        }
    }

    #[test]
    fn sha256_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256_hex(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"),
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
        );
    }

    #[test]
    fn streaming_multiple_updates() {
        let mut h = Sha256::new();
        for i in 0..1000 {
            h.update(&[(i % 256) as u8]);
        }
        let streaming = h.finalize();

        let data: Vec<u8> = (0..1000).map(|i| (i % 256) as u8).collect();
        let oneshot = sha256(&data);
        assert_eq!(streaming, oneshot);
    }

    #[test]
    fn streaming_single_large_update() {
        let data: Vec<u8> = (0..100_000).map(|i| (i % 251) as u8).collect();
        let mut h = Sha256::new();
        h.update(&data);
        assert_eq!(h.finalize(), sha256(&data));
    }

    #[test]
    fn streaming_mixed_sizes() {
        let data: Vec<u8> = (0..10_000).map(|i| (i % 199) as u8).collect();
        let expected = sha256(&data);

        let mut h = Sha256::new();
        let mut offset = 0;
        let mut toggle = true;
        while offset < data.len() {
            let chunk_size = if toggle { 1 } else { 1024.min(data.len() - offset) };
            h.update(&data[offset..offset + chunk_size]);
            offset += chunk_size;
            toggle = !toggle;
        }
        assert_eq!(h.finalize(), expected);
    }

    #[test]
    fn all_backends_consistent_various_sizes() {
        for size in [0, 1, 55, 56, 63, 64, 65, 127, 128, 129, 1000, 10000] {
            let data: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
            let expected = scalar::sha256(&data);
            let dispatched = sha256(&data);
            assert_eq!(dispatched, expected, "dispatch != scalar at size {size}");
        }
    }

    #[test]
    fn backend_display_not_empty() {
        let b = detect_backend();
        let display = format!("{b}");
        let valid = ["scalar", "AVX2", "AVX-512", "SHA-NI", "NEON SHA2"];
        assert!(valid.iter().any(|v| display.contains(v)), "unexpected: {display}");
    }

    #[test]
    fn sha256_default_trait() {
        let h = Sha256::default();
        let digest = sha256(b"test");
        let mut h2 = h;
        h2.update(b"test");
        assert_eq!(h2.finalize(), digest);
    }

    #[test]
    fn sha256_backend_method() {
        let h = Sha256::new();
        let b = h.backend();
        assert_eq!(b, detect_backend());
    }
}

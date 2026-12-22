//! SIMD-accelerated block copy with non-temporal stores.
//!
//! Non-temporal writes bypass the CPU cache — ideal for large sequential
//! writes to USB devices where the data won't be re-read. Falls back to
//! `copy_from_slice` for small buffers or when SIMD isn't available.

const FAST_COPY_THRESHOLD: usize = 64 * 1024; // 64 KB

/// Which copy backend is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyBackend {
    Scalar,
    #[cfg(target_arch = "x86_64")]
    Avx512,
    #[cfg(target_arch = "x86_64")]
    Avx2,
    #[cfg(target_arch = "aarch64")]
    Neon,
}

impl std::fmt::Display for CopyBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CopyBackend::Scalar => write!(f, "scalar"),
            #[cfg(target_arch = "x86_64")]
            CopyBackend::Avx512 => write!(f, "AVX-512 non-temporal"),
            #[cfg(target_arch = "x86_64")]
            CopyBackend::Avx2 => write!(f, "AVX2 non-temporal"),
            #[cfg(target_arch = "aarch64")]
            CopyBackend::Neon => write!(f, "NEON"),
        }
    }
}

/// Returns the best available copy backend for the current CPU.
pub fn detect_copy_backend() -> CopyBackend {
    #[cfg(target_arch = "x86_64")]
    {
        if is_avx512f_available() {
            return CopyBackend::Avx512;
        }
        if is_avx2_available() {
            return CopyBackend::Avx2;
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        return CopyBackend::Neon;
    }
    #[allow(unreachable_code)]
    CopyBackend::Scalar
}

#[cfg(target_arch = "x86_64")]
fn is_avx512f_available() -> bool {
    is_x86_feature_detected!("avx512f")
}

#[cfg(target_arch = "x86_64")]
fn is_avx2_available() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Copy `src` into `dst` using the best available method.
///
/// Panics if `dst.len() < src.len()`.
pub fn fast_copy(src: &[u8], dst: &mut [u8]) {
    assert!(
        dst.len() >= src.len(),
        "fast_copy: dst ({}) shorter than src ({})",
        dst.len(),
        src.len()
    );

    let len = src.len();

    if len < FAST_COPY_THRESHOLD {
        dst[..len].copy_from_slice(src);
        return;
    }

    #[cfg(target_arch = "x86_64")]
    {
        if is_avx512f_available() {
            unsafe { avx512_nt_copy(src, dst) };
            return;
        }
        if is_avx2_available() {
            unsafe { avx2_nt_copy(src, dst) };
            return;
        }
    }

    #[cfg(target_arch = "aarch64")]
    {
        unsafe { neon_copy(src, dst) };
        return;
    }

    #[allow(unreachable_code)]
    dst[..len].copy_from_slice(src);
}

// ── x86_64 AVX-512 non-temporal stores ──────────────────────────────

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512f")]
unsafe fn avx512_nt_copy(src: &[u8], dst: &mut [u8]) {
    use std::arch::x86_64::*;

    let len = src.len();
    let mut offset = 0usize;

    let dst_ptr = dst.as_mut_ptr();
    let align_offset = (64 - (dst_ptr as usize % 64)) % 64;
    if align_offset > 0 && align_offset <= len {
        std::ptr::copy_nonoverlapping(src.as_ptr(), dst_ptr, align_offset);
        offset = align_offset;
    }

    let end_256 = len.saturating_sub(255);
    while offset < end_256 {
        let s = src.as_ptr().add(offset) as *const __m512i;
        let d = dst_ptr.add(offset) as *mut __m512i;

        let v0 = _mm512_loadu_si512(s);
        let v1 = _mm512_loadu_si512(s.add(1));
        let v2 = _mm512_loadu_si512(s.add(2));
        let v3 = _mm512_loadu_si512(s.add(3));

        _mm512_stream_si512(d, v0);
        _mm512_stream_si512(d.add(1), v1);
        _mm512_stream_si512(d.add(2), v2);
        _mm512_stream_si512(d.add(3), v3);

        offset += 256;
    }

    let end_64 = len.saturating_sub(63);
    while offset < end_64 {
        let s = src.as_ptr().add(offset) as *const __m512i;
        let d = dst_ptr.add(offset) as *mut __m512i;
        let v = _mm512_loadu_si512(s);
        _mm512_stream_si512(d, v);
        offset += 64;
    }

    if offset < len {
        std::ptr::copy_nonoverlapping(src.as_ptr().add(offset), dst_ptr.add(offset), len - offset);
    }

    _mm_sfence();
}

// ── x86_64 AVX2 non-temporal stores ──────────────────────────────────

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx2_nt_copy(src: &[u8], dst: &mut [u8]) {
    use std::arch::x86_64::*;

    let len = src.len();
    let mut offset = 0usize;

    // Align destination to 32 bytes
    let dst_ptr = dst.as_mut_ptr();
    let align_offset = (32 - (dst_ptr as usize % 32)) % 32;
    if align_offset > 0 && align_offset <= len {
        std::ptr::copy_nonoverlapping(src.as_ptr(), dst_ptr, align_offset);
        offset = align_offset;
    }

    // Main loop: 128 bytes per iteration (4x 256-bit stores)
    let end_128 = len.saturating_sub(127);
    while offset < end_128 {
        let s = src.as_ptr().add(offset);
        let d = dst_ptr.add(offset) as *mut __m256i;

        let v0 = _mm256_loadu_si256(s as *const __m256i);
        let v1 = _mm256_loadu_si256(s.add(32) as *const __m256i);
        let v2 = _mm256_loadu_si256(s.add(64) as *const __m256i);
        let v3 = _mm256_loadu_si256(s.add(96) as *const __m256i);

        _mm256_stream_si256(d, v0);
        _mm256_stream_si256(d.add(1), v1);
        _mm256_stream_si256(d.add(2), v2);
        _mm256_stream_si256(d.add(3), v3);

        offset += 128;
    }

    // 32-byte tail
    let end_32 = len.saturating_sub(31);
    while offset < end_32 {
        let s = src.as_ptr().add(offset);
        let d = dst_ptr.add(offset) as *mut __m256i;
        let v = _mm256_loadu_si256(s as *const __m256i);
        _mm256_stream_si256(d, v);
        offset += 32;
    }

    // Remainder
    if offset < len {
        std::ptr::copy_nonoverlapping(src.as_ptr().add(offset), dst_ptr.add(offset), len - offset);
    }

    _mm_sfence();
}

// ── aarch64 NEON copy ────────────────────────────────────────────────

#[cfg(target_arch = "aarch64")]
unsafe fn neon_copy(src: &[u8], dst: &mut [u8]) {
    use std::arch::aarch64::*;

    let len = src.len();
    let mut offset = 0usize;

    // Align destination to 16 bytes
    let dst_ptr = dst.as_mut_ptr();
    let align_offset = (16 - (dst_ptr as usize % 16)) % 16;
    if align_offset > 0 && align_offset <= len {
        std::ptr::copy_nonoverlapping(src.as_ptr(), dst_ptr, align_offset);
        offset = align_offset;
    }

    // Main loop: 64 bytes per iteration (4x 128-bit loads/stores)
    let end_64 = len.saturating_sub(63);
    while offset < end_64 {
        let s = src.as_ptr().add(offset);
        let d = dst_ptr.add(offset);

        let v0 = vld1q_u8(s);
        let v1 = vld1q_u8(s.add(16));
        let v2 = vld1q_u8(s.add(32));
        let v3 = vld1q_u8(s.add(48));

        vst1q_u8(d, v0);
        vst1q_u8(d.add(16), v1);
        vst1q_u8(d.add(32), v2);
        vst1q_u8(d.add(48), v3);

        offset += 64;
    }

    // 16-byte tail
    let end_16 = len.saturating_sub(15);
    while offset < end_16 {
        let v = vld1q_u8(src.as_ptr().add(offset));
        vst1q_u8(dst_ptr.add(offset), v);
        offset += 16;
    }

    // Remainder
    if offset < len {
        std::ptr::copy_nonoverlapping(src.as_ptr().add(offset), dst_ptr.add(offset), len - offset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_buffer_uses_scalar() {
        let src = vec![0xABu8; 1024];
        let mut dst = vec![0u8; 1024];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn large_aligned_copy_correct() {
        let size = 256 * 1024; // 256 KB
        let src: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
        let mut dst = vec![0u8; size];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn large_unaligned_copy_correct() {
        let size = 256 * 1024 + 37; // not aligned to anything
        let src: Vec<u8> = (0..size).map(|i| (i % 199) as u8).collect();
        let mut dst = vec![0u8; size];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn exact_threshold_copy() {
        let src: Vec<u8> = (0..FAST_COPY_THRESHOLD).map(|i| (i % 127) as u8).collect();
        let mut dst = vec![0u8; FAST_COPY_THRESHOLD];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn dst_larger_than_src() {
        let src = vec![0xCDu8; 128 * 1024];
        let mut dst = vec![0u8; 256 * 1024];
        fast_copy(&src, &mut dst);
        assert_eq!(&dst[..src.len()], &src[..]);
    }

    #[test]
    #[should_panic(expected = "fast_copy: dst")]
    fn dst_shorter_than_src_panics() {
        let src = vec![0u8; 100];
        let mut dst = vec![0u8; 50];
        fast_copy(&src, &mut dst);
    }

    #[test]
    fn detect_backend_reports_something() {
        let b = detect_copy_backend();
        let s = b.to_string();
        assert!(!s.is_empty());
    }

    #[test]
    fn one_mb_copy() {
        let size = 1024 * 1024;
        let src: Vec<u8> = (0..size).map(|i| (i % 256) as u8).collect();
        let mut dst = vec![0u8; size];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn copy_zero_length() {
        let src: Vec<u8> = vec![];
        let mut dst: Vec<u8> = vec![];
        fast_copy(&src, &mut dst);
        assert!(dst.is_empty());
    }

    #[test]
    fn copy_1_byte() {
        let src = vec![0x42u8];
        let mut dst = vec![0u8; 1];
        fast_copy(&src, &mut dst);
        assert_eq!(dst, vec![0x42]);
    }

    #[test]
    fn copy_63_bytes() {
        let src: Vec<u8> = (0..63).collect();
        let mut dst = vec![0u8; 63];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn copy_65kb() {
        let size = 65 * 1024; // just above 64 KB threshold
        let src: Vec<u8> = (0..size).map(|i| (i % 199) as u8).collect();
        let mut dst = vec![0u8; size];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn copy_just_below_threshold() {
        let size = FAST_COPY_THRESHOLD - 1;
        let src: Vec<u8> = (0..size).map(|i| (i % 173) as u8).collect();
        let mut dst = vec![0u8; size];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn copy_just_above_threshold() {
        let size = FAST_COPY_THRESHOLD + 1;
        let src: Vec<u8> = (0..size).map(|i| (i % 173) as u8).collect();
        let mut dst = vec![0u8; size];
        fast_copy(&src, &mut dst);
        assert_eq!(src, dst);
    }

    #[test]
    fn copy_various_odd_sizes() {
        for size in [1, 7, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 511, 512, 513] {
            let src: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
            let mut dst = vec![0u8; size];
            fast_copy(&src, &mut dst);
            assert_eq!(src, dst, "mismatch at size {size}");
        }
    }

    #[test]
    fn copy_all_zeros() {
        let size = 128 * 1024;
        let src = vec![0u8; size];
        let mut dst = vec![0xFFu8; size];
        fast_copy(&src, &mut dst);
        assert!(dst.iter().all(|&b| b == 0));
    }

    #[test]
    fn copy_all_ff() {
        let size = 128 * 1024;
        let src = vec![0xFFu8; size];
        let mut dst = vec![0u8; size];
        fast_copy(&src, &mut dst);
        assert!(dst.iter().all(|&b| b == 0xFF));
    }

    #[test]
    fn copy_backend_display() {
        let b = detect_copy_backend();
        let s = format!("{b}");
        assert!(!s.is_empty());
        // Should be one of the known backend names
        let valid = ["scalar", "AVX2 non-temporal", "AVX-512 non-temporal", "NEON"];
        assert!(valid.iter().any(|v| s.contains(v)), "unexpected backend: {s}");
    }
}

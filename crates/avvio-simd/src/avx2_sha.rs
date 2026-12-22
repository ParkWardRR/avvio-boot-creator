//! AVX2 software SHA-256 for x86_64 CPUs without SHA-NI.
//!
//! Uses AVX2 256-bit integer SIMD to accelerate the message schedule expansion
//! (W[16..63]) while compression rounds remain scalar. Targets Haswell through
//! Coffee Lake (~2013-2019) which have AVX2 but lack SHA-NI.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

#[cfg(target_arch = "x86_64")]
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5,
    0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
    0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
    0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
    0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
    0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5,
    0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[cfg(target_arch = "x86_64")]
const H_INIT: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
    0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

#[inline(always)]
#[cfg(target_arch = "x86_64")]
fn ch(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (!x & z)
}

#[inline(always)]
#[cfg(target_arch = "x86_64")]
fn maj(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (x & z) ^ (y & z)
}

#[inline(always)]
#[cfg(target_arch = "x86_64")]
fn big_sigma0(x: u32) -> u32 {
    x.rotate_right(2) ^ x.rotate_right(13) ^ x.rotate_right(22)
}

#[inline(always)]
#[cfg(target_arch = "x86_64")]
fn big_sigma1(x: u32) -> u32 {
    x.rotate_right(6) ^ x.rotate_right(11) ^ x.rotate_right(25)
}

/// sigma0(x) = ROTR(7,x) ^ ROTR(18,x) ^ SHR(3,x) — AVX2 vectorized over 8 lanes
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn sigma0_avx2(x: __m256i) -> __m256i {
    let rotr7 = _mm256_or_si256(_mm256_srli_epi32(x, 7), _mm256_slli_epi32(x, 25));
    let rotr18 = _mm256_or_si256(_mm256_srli_epi32(x, 18), _mm256_slli_epi32(x, 14));
    let shr3 = _mm256_srli_epi32(x, 3);
    _mm256_xor_si256(_mm256_xor_si256(rotr7, rotr18), shr3)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn compress_avx2(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];

    let shuf_mask = _mm256_set_epi8(
        12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3,
        12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3,
    );

    let raw0 = _mm256_loadu_si256(block.as_ptr() as *const __m256i);
    let raw1 = _mm256_loadu_si256(block.as_ptr().add(32) as *const __m256i);
    let swapped0 = _mm256_shuffle_epi8(raw0, shuf_mask);
    let swapped1 = _mm256_shuffle_epi8(raw1, shuf_mask);

    _mm256_storeu_si256(w.as_mut_ptr() as *mut __m256i, swapped0);
    _mm256_storeu_si256(w.as_mut_ptr().add(8) as *mut __m256i, swapped1);

    let mut s0_buf = [0u32; 8];
    let mut base = 16;
    while base < 64 {
        let count = (64 - base).min(8);

        if count == 8 {
            let s0_in = _mm256_loadu_si256(w.as_ptr().add(base - 15) as *const __m256i);
            let s0_out = sigma0_avx2(s0_in);
            _mm256_storeu_si256(s0_buf.as_mut_ptr() as *mut __m256i, s0_out);
        } else {
            for j in 0..count {
                s0_buf[j] = sigma0_scalar(w[base + j - 15]);
            }
        }

        for j in 0..count {
            let i = base + j;
            w[i] = sigma1_scalar(w[i - 2])
                .wrapping_add(w[i - 7])
                .wrapping_add(s0_buf[j])
                .wrapping_add(w[i - 16]);
        }

        base += 8;
    }

    let mut wk = [0u32; 64];
    let mut j = 0;
    while j < 64 {
        let wv = _mm256_loadu_si256(w.as_ptr().add(j) as *const __m256i);
        let kv = _mm256_loadu_si256(K.as_ptr().add(j) as *const __m256i);
        _mm256_storeu_si256(
            wk.as_mut_ptr().add(j) as *mut __m256i,
            _mm256_add_epi32(wv, kv),
        );
        j += 8;
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;

    for round in 0..64 {
        let t1 = h
            .wrapping_add(big_sigma1(e))
            .wrapping_add(ch(e, f, g))
            .wrapping_add(wk[round]);
        let t2 = big_sigma0(a).wrapping_add(maj(a, b, c));
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

#[inline(always)]
#[cfg(target_arch = "x86_64")]
fn sigma0_scalar(x: u32) -> u32 {
    x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3)
}

#[inline(always)]
#[cfg(target_arch = "x86_64")]
fn sigma1_scalar(x: u32) -> u32 {
    x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10)
}

#[cfg(target_arch = "x86_64")]
pub struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

#[cfg(target_arch = "x86_64")]
impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: H_INIT,
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        self.total_len += data.len() as u64;
        let mut offset = 0;

        if self.buf_len > 0 {
            let space = 64 - self.buf_len;
            let take = data.len().min(space);
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            offset = take;

            if self.buf_len == 64 {
                let block: [u8; 64] = self.buf;
                unsafe { compress_avx2(&mut self.state, &block) };
                self.buf_len = 0;
            }
        }

        while offset + 64 <= data.len() {
            let block: &[u8; 64] = data[offset..offset + 64].try_into().unwrap();
            unsafe { compress_avx2(&mut self.state, block) };
            offset += 64;
        }

        if offset < data.len() {
            let remaining = data.len() - offset;
            self.buf[..remaining].copy_from_slice(&data[offset..]);
            self.buf_len = remaining;
        }
    }

    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len * 8;

        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;

        if self.buf_len > 56 {
            for i in self.buf_len..64 {
                self.buf[i] = 0;
            }
            let block: [u8; 64] = self.buf;
            unsafe { compress_avx2(&mut self.state, &block) };
            self.buf_len = 0;
        }

        for i in self.buf_len..56 {
            self.buf[i] = 0;
        }
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());

        let block: [u8; 64] = self.buf;
        unsafe { compress_avx2(&mut self.state, &block) };

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

#[cfg(target_arch = "x86_64")]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize()
}

#[cfg(target_arch = "x86_64")]
pub fn is_available() -> bool {
    is_x86_feature_detected!("avx2") && !is_x86_feature_detected!("sha")
}

#[cfg(test)]
#[cfg(target_arch = "x86_64")]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn run_if_available(data: &[u8], expected: &str) {
        if !is_x86_feature_detected!("avx2") {
            eprintln!("AVX2 not available, skipping avx2_sha test");
            return;
        }
        assert_eq!(hex(&sha256(data)), expected);
    }

    #[test]
    fn empty() {
        run_if_available(
            b"",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        );
    }

    #[test]
    fn abc() {
        run_if_available(
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        );
    }

    #[test]
    fn two_blocks() {
        run_if_available(
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        );
    }

    #[test]
    fn incremental() {
        if !is_x86_feature_detected!("avx2") {
            return;
        }
        let data = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let mut h = Sha256::new();
        for chunk in data.chunks(7) {
            h.update(chunk);
        }
        assert_eq!(
            hex(&h.finalize()),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn matches_scalar() {
        if !is_x86_feature_detected!("avx2") {
            return;
        }
        let data = b"The quick brown fox jumps over the lazy dog";
        assert_eq!(sha256(data), crate::scalar::sha256(data));
    }
}

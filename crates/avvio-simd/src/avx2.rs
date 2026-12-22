//! SHA-NI accelerated SHA-256 for x86_64 (with SSE4.1).

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Round constants packed as four i32s per 128-bit load, in the order SHA-NI expects.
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

/// SHA-NI requires the state to be arranged as two __m128i values:
/// state0 = [A, B, E, F] and state1 = [C, D, G, H] in a specific lane order.
/// We shuffle after loading and before storing to match.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sha,sse2,ssse3,sse4.1")]
unsafe fn compress_shani(state: &mut [u32; 8], block: &[u8; 64]) {
    unsafe {
        let shuf_mask = _mm_set_epi64x(0x0c0d0e0f_08090a0b_u64 as i64, 0x04050607_00010203_u64 as i64);

        // Load state: ABCD and EFGH as big-endian u32 lanes
        let mut abef = _mm_set_epi32(
            state[0] as i32, state[1] as i32,
            state[4] as i32, state[5] as i32,
        );
        let mut cdgh = _mm_set_epi32(
            state[2] as i32, state[3] as i32,
            state[6] as i32, state[7] as i32,
        );

        let abef_save = abef;
        let cdgh_save = cdgh;

        // Load and byte-swap message words
        let mut msg: [__m128i; 4] = [_mm_setzero_si128(); 4];
        msg[0] = _mm_shuffle_epi8(_mm_loadu_si128(block.as_ptr().cast()), shuf_mask);
        msg[1] = _mm_shuffle_epi8(_mm_loadu_si128(block.as_ptr().add(16).cast()), shuf_mask);
        msg[2] = _mm_shuffle_epi8(_mm_loadu_si128(block.as_ptr().add(32).cast()), shuf_mask);
        msg[3] = _mm_shuffle_epi8(_mm_loadu_si128(block.as_ptr().add(48).cast()), shuf_mask);

        // Rounds 0-3
        let mut tmp = _mm_add_epi32(msg[0], _mm_set_epi32(K[3] as i32, K[2] as i32, K[1] as i32, K[0] as i32));
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, tmp);
        tmp = _mm_shuffle_epi32(tmp, 0x0E);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, tmp);

        // Rounds 4-7
        tmp = _mm_add_epi32(msg[1], _mm_set_epi32(K[7] as i32, K[6] as i32, K[5] as i32, K[4] as i32));
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, tmp);
        tmp = _mm_shuffle_epi32(tmp, 0x0E);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, tmp);
        msg[0] = _mm_sha256msg1_epu32(msg[0], msg[1]);

        // Rounds 8-11
        tmp = _mm_add_epi32(msg[2], _mm_set_epi32(K[11] as i32, K[10] as i32, K[9] as i32, K[8] as i32));
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, tmp);
        tmp = _mm_shuffle_epi32(tmp, 0x0E);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, tmp);
        msg[1] = _mm_sha256msg1_epu32(msg[1], msg[2]);

        // Rounds 12-15
        tmp = _mm_add_epi32(msg[3], _mm_set_epi32(K[15] as i32, K[14] as i32, K[13] as i32, K[12] as i32));
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, tmp);
        tmp = _mm_shuffle_epi32(tmp, 0x0E);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, tmp);
        msg[0] = _mm_add_epi32(msg[0], _mm_alignr_epi8(msg[3], msg[2], 4));
        msg[0] = _mm_sha256msg2_epu32(msg[0], msg[3]);
        msg[2] = _mm_sha256msg1_epu32(msg[2], msg[3]);

        // Rounds 16-51: repeating pattern
        macro_rules! sha_round4 {
            ($i:expr, $a:expr, $b:expr, $c:expr, $d:expr) => {{
                let ki = $i * 4;
                tmp = _mm_add_epi32(msg[$a], _mm_set_epi32(
                    K[ki + 3] as i32, K[ki + 2] as i32, K[ki + 1] as i32, K[ki] as i32,
                ));
                cdgh = _mm_sha256rnds2_epu32(cdgh, abef, tmp);
                tmp = _mm_shuffle_epi32(tmp, 0x0E);
                abef = _mm_sha256rnds2_epu32(abef, cdgh, tmp);
                msg[$b] = _mm_add_epi32(msg[$b], _mm_alignr_epi8(msg[$a], msg[$d], 4));
                msg[$b] = _mm_sha256msg2_epu32(msg[$b], msg[$a]);
                msg[$c] = _mm_sha256msg1_epu32(msg[$c], msg[$a]);
            }};
        }

        sha_round4!(4,  0, 1, 3, 3); // rounds 16-19, expand msg[1], msg1 of msg[3]
        sha_round4!(5,  1, 2, 0, 0); // rounds 20-23
        sha_round4!(6,  2, 3, 1, 1); // rounds 24-27
        sha_round4!(7,  3, 0, 2, 2); // rounds 28-31
        sha_round4!(8,  0, 1, 3, 3); // rounds 32-35
        sha_round4!(9,  1, 2, 0, 0); // rounds 36-39
        sha_round4!(10, 2, 3, 1, 1); // rounds 40-43
        sha_round4!(11, 3, 0, 2, 2); // rounds 44-47
        sha_round4!(12, 0, 1, 3, 3); // rounds 48-51

        // Rounds 52-55
        tmp = _mm_add_epi32(msg[1], _mm_set_epi32(K[55] as i32, K[54] as i32, K[53] as i32, K[52] as i32));
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, tmp);
        tmp = _mm_shuffle_epi32(tmp, 0x0E);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, tmp);
        msg[2] = _mm_add_epi32(msg[2], _mm_alignr_epi8(msg[1], msg[0], 4));
        msg[2] = _mm_sha256msg2_epu32(msg[2], msg[1]);

        // Rounds 56-59
        tmp = _mm_add_epi32(msg[2], _mm_set_epi32(K[59] as i32, K[58] as i32, K[57] as i32, K[56] as i32));
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, tmp);
        tmp = _mm_shuffle_epi32(tmp, 0x0E);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, tmp);
        msg[3] = _mm_add_epi32(msg[3], _mm_alignr_epi8(msg[2], msg[1], 4));
        msg[3] = _mm_sha256msg2_epu32(msg[3], msg[2]);

        // Rounds 60-63
        tmp = _mm_add_epi32(msg[3], _mm_set_epi32(K[63] as i32, K[62] as i32, K[61] as i32, K[60] as i32));
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, tmp);
        tmp = _mm_shuffle_epi32(tmp, 0x0E);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, tmp);

        // Add back saved state
        abef = _mm_add_epi32(abef, abef_save);
        cdgh = _mm_add_epi32(cdgh, cdgh_save);

        // Extract state words
        // abef = [A, B, E, F], cdgh = [C, D, G, H] (high to low)
        let a_arr: [i32; 4] = std::mem::transmute(abef);
        let c_arr: [i32; 4] = std::mem::transmute(cdgh);
        state[0] = a_arr[3] as u32;
        state[1] = a_arr[2] as u32;
        state[2] = c_arr[3] as u32;
        state[3] = c_arr[2] as u32;
        state[4] = a_arr[1] as u32;
        state[5] = a_arr[0] as u32;
        state[6] = c_arr[1] as u32;
        state[7] = c_arr[0] as u32;
    }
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
                unsafe { compress_shani(&mut self.state, &block) };
                self.buf_len = 0;
            }
        }

        while offset + 64 <= data.len() {
            let block: &[u8; 64] = data[offset..offset + 64].try_into().unwrap();
            unsafe { compress_shani(&mut self.state, block) };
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
            unsafe { compress_shani(&mut self.state, &block) };
            self.buf_len = 0;
        }

        for i in self.buf_len..56 {
            self.buf[i] = 0;
        }
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());

        let block: [u8; 64] = self.buf;
        unsafe { compress_shani(&mut self.state, &block) };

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

/// Returns true if the CPU supports SHA-NI + SSE4.1 + SSSE3.
#[cfg(target_arch = "x86_64")]
pub fn is_available() -> bool {
    is_x86_feature_detected!("sha")
        && is_x86_feature_detected!("sse4.1")
        && is_x86_feature_detected!("ssse3")
}

#[cfg(test)]
#[cfg(target_arch = "x86_64")]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn run_if_available(data: &[u8], expected: &str) {
        if !is_available() {
            eprintln!("SHA-NI not available, skipping avx2 test");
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
        if !is_available() {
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
        if !is_available() {
            return;
        }
        let data = b"The quick brown fox jumps over the lazy dog";
        assert_eq!(sha256(data), crate::scalar::sha256(data));
    }
}

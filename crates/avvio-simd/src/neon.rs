//! ARM Crypto Extensions SHA-256 for aarch64.

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;

#[cfg(target_arch = "aarch64")]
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

#[cfg(target_arch = "aarch64")]
const H_INIT: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
    0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "sha2,neon")]
unsafe fn compress_neon(state: &mut [u32; 8], block: &[u8; 64]) {
    unsafe {
        let mut abcd = vld1q_u32(state.as_ptr());
        let mut efgh = vld1q_u32(state.as_ptr().add(4));
        let abcd_save = abcd;
        let efgh_save = efgh;

        // Load and byte-swap message words from big-endian
        let mut w0 = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr())));
        let mut w1 = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr().add(16))));
        let mut w2 = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr().add(32))));
        let mut w3 = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr().add(48))));

        // 4 rounds of SHA-256 compression + optional message schedule
        // Schedule: target = su1(su0(target, cur), next_after_cur, next_next_after_cur)
        macro_rules! rounds {
            ($ki:expr, $cur:expr) => {{
                let wk = vaddq_u32($cur, vld1q_u32(K.as_ptr().add($ki)));
                let tmp = abcd;
                abcd = vsha256hq_u32(abcd, efgh, wk);
                efgh = vsha256h2q_u32(efgh, tmp, wk);
            }};
            ($ki:expr, $cur:expr, schedule $tgt:expr, $a:expr, $b:expr) => {{
                rounds!($ki, $cur);
                $tgt = vsha256su1q_u32(vsha256su0q_u32($tgt, $cur), $a, $b);
            }};
        }

        // Rounds 0-3: no scheduling yet
        rounds!(0, w0);
        // Rounds 4-7: schedule w0 → w[16..19] = su1(su0(w0, w1), w2, w3)
        rounds!(4, w1, schedule w0, w2, w3);
        // Rounds 8-11: schedule w1 → w[20..23] = su1(su0(w1, w2), w3, w0)
        rounds!(8, w2, schedule w1, w3, w0);
        // Rounds 12-15: schedule w2 → w[24..27] = su1(su0(w2, w3), w0, w1)
        rounds!(12, w3, schedule w2, w0, w1);
        // Rounds 16-19: schedule w3 → w[28..31] = su1(su0(w3, w0), w1, w2)
        rounds!(16, w0, schedule w3, w1, w2);
        // Rounds 20-23
        rounds!(20, w1, schedule w0, w2, w3);
        // Rounds 24-27
        rounds!(24, w2, schedule w1, w3, w0);
        // Rounds 28-31
        rounds!(28, w3, schedule w2, w0, w1);
        // Rounds 32-35
        rounds!(32, w0, schedule w3, w1, w2);
        // Rounds 36-39
        rounds!(36, w1, schedule w0, w2, w3);
        // Rounds 40-43
        rounds!(40, w2, schedule w1, w3, w0);
        // Rounds 44-47
        rounds!(44, w3, schedule w2, w0, w1);
        // Rounds 48-51 (last schedule)
        rounds!(48, w0, schedule w3, w1, w2);
        // Rounds 52-55: no more scheduling needed
        rounds!(52, w1);
        // Rounds 56-59
        rounds!(56, w2);
        // Rounds 60-63
        rounds!(60, w3);

        abcd = vaddq_u32(abcd, abcd_save);
        efgh = vaddq_u32(efgh, efgh_save);

        vst1q_u32(state.as_mut_ptr(), abcd);
        vst1q_u32(state.as_mut_ptr().add(4), efgh);
    }
}

#[cfg(target_arch = "aarch64")]
pub struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

#[cfg(target_arch = "aarch64")]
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
                unsafe { compress_neon(&mut self.state, &block) };
                self.buf_len = 0;
            }
        }

        while offset + 64 <= data.len() {
            let block: &[u8; 64] = data[offset..offset + 64].try_into().unwrap();
            unsafe { compress_neon(&mut self.state, block) };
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
            unsafe { compress_neon(&mut self.state, &block) };
            self.buf_len = 0;
        }

        for i in self.buf_len..56 {
            self.buf[i] = 0;
        }
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());

        let block: [u8; 64] = self.buf;
        unsafe { compress_neon(&mut self.state, &block) };

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

#[cfg(target_arch = "aarch64")]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize()
}

#[cfg(target_arch = "aarch64")]
pub fn is_available() -> bool {
    std::arch::is_aarch64_feature_detected!("sha2")
}

#[cfg(test)]
#[cfg(target_arch = "aarch64")]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn run_if_available(data: &[u8], expected: &str) {
        if !is_available() {
            eprintln!("SHA2 crypto extensions not available, skipping neon test");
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

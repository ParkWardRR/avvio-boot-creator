//! GPU-accelerated SHA-256 (Metal / CUDA) behind feature flags.
//!
//! Standard SHA-256 is sequential per-stream, so GPU hashing only outperforms
//! CPU for multi-buffer workloads (verifying many files at once). These backends
//! are behind feature flags and require platform-specific GPU drivers/frameworks.

/// GPU backend that was detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuBackend {
    #[cfg(feature = "metal")]
    Metal,
    #[cfg(feature = "cuda")]
    Cuda,
    None,
}

impl std::fmt::Display for GpuBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(feature = "metal")]
            GpuBackend::Metal => write!(f, "Metal GPU"),
            #[cfg(feature = "cuda")]
            GpuBackend::Cuda => write!(f, "CUDA GPU"),
            GpuBackend::None => write!(f, "none"),
        }
    }
}

/// Detect the best available GPU backend.
pub fn detect_gpu() -> GpuBackend {
    #[cfg(feature = "metal")]
    {
        if metal_available() {
            return GpuBackend::Metal;
        }
    }
    #[cfg(feature = "cuda")]
    {
        if cuda_available() {
            return GpuBackend::Cuda;
        }
    }
    GpuBackend::None
}

// ── Metal (macOS) ───────────────────────────────────────────────────────

#[cfg(feature = "metal")]
fn metal_available() -> bool {
    metal::Device::system_default().is_some()
}

#[cfg(feature = "metal")]
const METAL_SHA256_SHADER: &str = r#"
#include <metal_stdlib>
using namespace metal;

constant uint K[64] = {
    0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u,
    0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u,
    0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u,
    0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u,
    0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu,
    0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau,
    0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u,
    0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u,
    0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u,
    0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u,
    0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u,
    0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u,
    0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u,
    0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
    0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u,
    0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u
};

constant uint H_INIT[8] = {
    0x6a09e667u, 0xbb67ae85u, 0x3c6ef372u, 0xa54ff53au,
    0x510e527fu, 0x9b05688cu, 0x1f83d9abu, 0x5be0cd19u
};

inline uint rotr(uint x, uint n) { return (x >> n) | (x << (32u - n)); }
inline uint ch(uint x, uint y, uint z) { return (x & y) ^ (~x & z); }
inline uint maj(uint x, uint y, uint z) { return (x & y) ^ (x & z) ^ (y & z); }
inline uint big_sigma0(uint x) { return rotr(x, 2u) ^ rotr(x, 13u) ^ rotr(x, 22u); }
inline uint big_sigma1(uint x) { return rotr(x, 6u) ^ rotr(x, 11u) ^ rotr(x, 25u); }
inline uint small_sigma0(uint x) { return rotr(x, 7u) ^ rotr(x, 18u) ^ (x >> 3u); }
inline uint small_sigma1(uint x) { return rotr(x, 17u) ^ rotr(x, 19u) ^ (x >> 10u); }

inline uint load_be32(device const uint8_t* p) {
    return (uint(p[0]) << 24u) | (uint(p[1]) << 16u) |
           (uint(p[2]) << 8u)  |  uint(p[3]);
}

inline void store_be32(device uint8_t* p, uint v) {
    p[0] = uint8_t(v >> 24u);
    p[1] = uint8_t(v >> 16u);
    p[2] = uint8_t(v >> 8u);
    p[3] = uint8_t(v);
}

void compress(thread uint* state, thread const uint8_t* block) {
    uint w[64];
    for (uint i = 0u; i < 16u; i++) {
        w[i] = (uint(block[4u*i]) << 24u) | (uint(block[4u*i+1u]) << 16u) |
               (uint(block[4u*i+2u]) << 8u) | uint(block[4u*i+3u]);
    }
    for (uint i = 16u; i < 64u; i++) {
        w[i] = small_sigma1(w[i-2u]) + w[i-7u] + small_sigma0(w[i-15u]) + w[i-16u];
    }

    uint a = state[0], b = state[1], c = state[2], d = state[3];
    uint e = state[4], f = state[5], g = state[6], h = state[7];

    for (uint i = 0u; i < 64u; i++) {
        uint t1 = h + big_sigma1(e) + ch(e, f, g) + K[i] + w[i];
        uint t2 = big_sigma0(a) + maj(a, b, c);
        h = g; g = f; f = e; e = d + t1;
        d = c; c = b; b = a; a = t1 + t2;
    }

    state[0] += a; state[1] += b; state[2] += c; state[3] += d;
    state[4] += e; state[5] += f; state[6] += g; state[7] += h;
}

// Each thread hashes one independent message.
// messages: packed contiguous buffer, msg_len bytes per message.
// digests: 32 bytes per message output.
kernel void sha256_multi(
    device const uint8_t* messages [[buffer(0)]],
    device uint8_t* digests       [[buffer(1)]],
    constant uint& msg_len        [[buffer(2)]],
    uint tid [[thread_position_in_grid]])
{
    device const uint8_t* msg = messages + tid * msg_len;
    device uint8_t* out = digests + tid * 32u;

    uint state[8];
    for (uint i = 0u; i < 8u; i++) state[i] = H_INIT[i];

    uint64_t total = uint64_t(msg_len);

    // Process full 64-byte blocks
    uint full_blocks = msg_len / 64u;
    for (uint b = 0u; b < full_blocks; b++) {
        uint8_t block[64];
        for (uint i = 0u; i < 64u; i++) block[i] = msg[b * 64u + i];
        compress(state, block);
    }

    // Final block(s) with padding
    uint remaining = msg_len - full_blocks * 64u;
    uint8_t buf[128]; // worst case: 2 blocks for padding
    for (uint i = 0u; i < 128u; i++) buf[i] = 0u;

    for (uint i = 0u; i < remaining; i++) {
        buf[i] = msg[full_blocks * 64u + i];
    }
    buf[remaining] = 0x80u;

    uint pad_blocks;
    if (remaining < 56u) {
        // Length fits in this block
        pad_blocks = 1u;
    } else {
        // Need an extra block
        pad_blocks = 2u;
    }

    // Write bit length as big-endian uint64 at end of last pad block
    uint64_t bit_len = total * 8u;
    uint last_start = (pad_blocks - 1u) * 64u;
    buf[last_start + 56u] = uint8_t(bit_len >> 56u);
    buf[last_start + 57u] = uint8_t(bit_len >> 48u);
    buf[last_start + 58u] = uint8_t(bit_len >> 40u);
    buf[last_start + 59u] = uint8_t(bit_len >> 32u);
    buf[last_start + 60u] = uint8_t(bit_len >> 24u);
    buf[last_start + 61u] = uint8_t(bit_len >> 16u);
    buf[last_start + 62u] = uint8_t(bit_len >> 8u);
    buf[last_start + 63u] = uint8_t(bit_len);

    for (uint b = 0u; b < pad_blocks; b++) {
        uint8_t block[64];
        for (uint i = 0u; i < 64u; i++) block[i] = buf[b * 64u + i];
        compress(state, block);
    }

    // Write digest as big-endian
    for (uint i = 0u; i < 8u; i++) {
        store_be32(out + i * 4u, state[i]);
    }
}
"#;

/// Hash multiple equal-length messages on the GPU simultaneously.
/// Returns one 32-byte digest per input message.
#[cfg(feature = "metal")]
pub fn metal_sha256_multi(messages: &[&[u8]]) -> Result<Vec<[u8; 32]>, String> {
    if messages.is_empty() {
        return Ok(Vec::new());
    }
    let msg_len = messages[0].len();
    if messages.iter().any(|m| m.len() != msg_len) {
        return Err("all messages must have equal length".into());
    }

    let device = metal::Device::system_default().ok_or("no Metal device")?;
    let queue = device.new_command_queue();
    let library = device
        .new_library_with_source(METAL_SHA256_SHADER, &metal::CompileOptions::new())
        .map_err(|e| format!("shader compile: {e}"))?;
    let function = library
        .get_function("sha256_multi", None)
        .map_err(|e| format!("get function: {e}"))?;
    let pipeline = device
        .new_compute_pipeline_state_with_function(&function)
        .map_err(|e| format!("pipeline: {e}"))?;

    let count = messages.len();

    // Pack messages into contiguous buffer
    let mut packed = Vec::with_capacity(count * msg_len);
    for m in messages {
        packed.extend_from_slice(m);
    }

    let msg_buf = device.new_buffer_with_data(
        packed.as_ptr() as *const _,
        packed.len() as u64,
        metal::MTLResourceOptions::StorageModeShared,
    );
    let digest_buf = device.new_buffer(
        (count * 32) as u64,
        metal::MTLResourceOptions::StorageModeShared,
    );
    let len_val = msg_len as u32;
    let len_buf = device.new_buffer_with_data(
        &len_val as *const u32 as *const _,
        4,
        metal::MTLResourceOptions::StorageModeShared,
    );

    let cmd = queue.new_command_buffer();
    let encoder = cmd.new_compute_command_encoder();
    encoder.set_compute_pipeline_state(&pipeline);
    encoder.set_buffer(0, Some(&msg_buf), 0);
    encoder.set_buffer(1, Some(&digest_buf), 0);
    encoder.set_buffer(2, Some(&len_buf), 0);

    let thread_count = metal::MTLSize::new(count as u64, 1, 1);
    let threadgroup_size = metal::MTLSize::new(
        pipeline.max_total_threads_per_threadgroup().min(count as u64),
        1,
        1,
    );
    encoder.dispatch_threads(thread_count, threadgroup_size);
    encoder.end_encoding();
    cmd.commit();
    cmd.wait_until_completed();

    let ptr = digest_buf.contents() as *const u8;
    let mut results = Vec::with_capacity(count);
    for i in 0..count {
        let mut digest = [0u8; 32];
        unsafe {
            std::ptr::copy_nonoverlapping(ptr.add(i * 32), digest.as_mut_ptr(), 32);
        }
        results.push(digest);
    }
    Ok(results)
}

// ── CUDA (NVIDIA) ───────────────────────────────────────────────────────

#[cfg(feature = "cuda")]
fn cuda_available() -> bool {
    cust::init(cust::CudaFlags::empty()).is_ok()
        && cust::device::Device::num_devices().unwrap_or(0) > 0
}

// The CUDA SHA-256 kernel must be compiled from C source with nvcc:
//
//   nvcc --ptx -arch=sm_50 sha256_kernel.cu -o sha256_kernel.ptx
//
// Kernel signature (matches the Metal shader's interface):
//
//   extern "C" __global__ void sha256_multi(
//       const uint8_t* __restrict__ messages,
//       uint8_t* __restrict__ digests,
//       uint32_t msg_len,
//       uint32_t count)
//
// Each CUDA thread hashes messages[tid*msg_len .. (tid+1)*msg_len]
// and writes 32 bytes to digests[tid*32 .. (tid+1)*32].
//
// sm_50 (Maxwell) is the minimum — covers fucina's K1200 and everything newer.
// At runtime, load the PTX via cuModuleLoadData and launch with:
//   blocks = (count + 255) / 256, threads = 256
//
// For now we embed a placeholder; the full PTX is generated by the build script
// when the `cuda` feature is enabled and nvcc is on PATH.

#[cfg(feature = "cuda")]
static CUDA_PTX: &str = ""; // populated by build.rs when nvcc is available

/// Hash multiple equal-length messages on the GPU simultaneously.
#[cfg(feature = "cuda")]
pub fn cuda_sha256_multi(messages: &[&[u8]]) -> Result<Vec<[u8; 32]>, String> {
    use cust::prelude::*;

    if messages.is_empty() {
        return Ok(Vec::new());
    }
    let msg_len = messages[0].len();
    if messages.iter().any(|m| m.len() != msg_len) {
        return Err("all messages must have equal length".into());
    }
    if CUDA_PTX.is_empty() {
        return Err("CUDA PTX not compiled — rebuild with nvcc on PATH".into());
    }

    cust::init(CudaFlags::empty()).map_err(|e| format!("CUDA init: {e}"))?;
    let device = Device::get_device(0).map_err(|e| format!("CUDA device: {e}"))?;
    let ctx = Context::new(device).map_err(|e| format!("CUDA context: {e}"))?;
    let module = Module::from_ptx(CUDA_PTX, &[]).map_err(|e| format!("CUDA module: {e}"))?;
    let stream = Stream::new(StreamFlags::NON_BLOCKING, None)
        .map_err(|e| format!("CUDA stream: {e}"))?;
    let function = module
        .get_function("sha256_multi")
        .map_err(|e| format!("CUDA function: {e}"))?;

    let count = messages.len();
    let mut packed = Vec::with_capacity(count * msg_len);
    for m in messages {
        packed.extend_from_slice(m);
    }

    let d_messages = DeviceBuffer::from_slice(&packed).map_err(|e| format!("alloc: {e}"))?;
    let mut d_digests =
        unsafe { DeviceBuffer::<u8>::zeroed(count * 32) }.map_err(|e| format!("alloc: {e}"))?;

    let block_size = 256u32;
    let grid_size = ((count as u32) + block_size - 1) / block_size;

    unsafe {
        launch!(
            function<<<grid_size, block_size, 0, stream>>>(
                d_messages.as_device_ptr(),
                d_digests.as_device_ptr(),
                msg_len as u32,
                count as u32
            )
        )
        .map_err(|e| format!("launch: {e}"))?;
    }

    stream.synchronize().map_err(|e| format!("sync: {e}"))?;

    let mut host_digests = vec![0u8; count * 32];
    d_digests
        .copy_to(&mut host_digests)
        .map_err(|e| format!("copy: {e}"))?;

    let mut results = Vec::with_capacity(count);
    for i in 0..count {
        let mut digest = [0u8; 32];
        digest.copy_from_slice(&host_digests[i * 32..(i + 1) * 32]);
        results.push(digest);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_gpu_no_panic() {
        let gpu = detect_gpu();
        let _ = gpu.to_string();
    }

    #[test]
    fn gpu_backend_none_without_features() {
        // Without metal/cuda features, detect_gpu always returns None
        #[cfg(not(any(feature = "metal", feature = "cuda")))]
        assert_eq!(detect_gpu(), GpuBackend::None);
    }
}

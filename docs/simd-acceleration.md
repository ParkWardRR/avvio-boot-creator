# SIMD Acceleration

Avvio uses hardware intrinsics for SHA-256 hashing and block copy, with runtime dispatch that selects the fastest backend for the current CPU. No feature flags or recompilation needed -- the same binary adapts at startup.

## SHA-256 Backend Dispatch

The dispatcher in `avvio-simd/src/lib.rs` probes CPU features at runtime and selects the best available backend. Each backend produces identical FIPS 180-4 compliant output -- the `all_backends_consistent` test suite verifies this for every size from 0 to 10,000 bytes.

### x86_64 Priority Chain

```
SHA-NI > AVX-512 > AVX2 > scalar
```

| Backend | Requires | Available on | Strategy |
|---|---|---|---|
| SHA-NI | `sha` + `sse2` + `ssse3` + `sse4.1` | Zen (2017+), Ice Lake (2019+), Goldmont+ | Hardware SHA rounds via `_mm_sha256rnds2_epu32` |
| AVX-512 | `avx512f` and NOT `sha` | Skylake-X/SP (has AVX-512 but no SHA-NI) | 16-wide message schedule via `_mm512_*`, scalar compression |
| AVX2 | `avx2` and NOT `sha` | Haswell--Coffee Lake (has AVX2 but no SHA-NI) | 8-lane sigma0 message schedule via `_mm256_*`, scalar compression |
| Scalar | (always) | Everything | Pure-Rust FIPS 180-4, no unsafe, no dependencies |

**Why AVX2 is below AVX-512 but above scalar:** On CPUs without SHA-NI (Haswell through Coffee Lake), AVX2 vectorizes the message schedule expansion across 8 lanes using `_mm256_srlv_epi32` / `_mm256_or_si256` for sigma0, but the compression rounds remain scalar. This provides marginal improvement over the compiler's optimized scalar code -- the dispatch includes it for completeness but SHA-NI and AVX-512 are where the real gains are.

### aarch64 Priority Chain

```
NEON SHA2 > scalar
```

| Backend | Requires | Available on | Strategy |
|---|---|---|---|
| NEON SHA2 | `sha2` (ARM Crypto Extensions) | Apple Silicon, Cortex-A76+, Neoverse N1+ | Hardware SHA rounds via `vsha256hq_u32` |
| Scalar | (always) | Everything | Same pure-Rust implementation as x86_64 |

### GPU Backends (Feature-Gated)

Multi-buffer SHA-256 for hashing many files simultaneously. Behind `metal` and `cuda` feature flags.

| Backend | Feature flag | Target | Strategy |
|---|---|---|---|
| Metal | `--features metal` | macOS (Apple Silicon, AMD) | MSL compute shader, one thread per message |
| CUDA | `--features cuda` | NVIDIA (sm_50+ / Maxwell+) | PTX kernel compiled by build.rs via nvcc |

GPU hashing outperforms CPU only for multi-buffer workloads (e.g., verifying many files at once). Single-stream SHA-256 is inherently sequential and faster on the CPU's SHA-NI/NEON path.

## SHA-256 Backend Details

### SHA-NI (`avx2.rs`)

Uses Intel SHA Extensions introduced with Zen and Ice Lake. The file is named `avx2.rs` because it also requires SSE2/SSSE3/SSE4.1, but the actual work is done by the SHA-NI instructions.

**Intrinsics used:**
- `_mm_sha256rnds2_epu32` -- two SHA-256 compression rounds per call
- `_mm_sha256msg1_epu32` -- partial message schedule (sigma0)
- `_mm_sha256msg2_epu32` -- complete message schedule (sigma1)
- `_mm_shuffle_epi8` -- big-endian byte swap via SSSE3
- `_mm_shuffle_epi32` -- lane permutation for state vector layout

**How it works:** Each 64-byte block is processed in 16 round-pairs. The state vector is split across two 128-bit XMM registers (`abef` and `cdgh`). Each `_mm_sha256rnds2_epu32` call computes two rounds of the SHA-256 compression function in hardware. The message schedule is generated in parallel using `_mm_sha256msg1_epu32` (partial) and `_mm_sha256msg2_epu32` (complete), so the next round's message words are ready by the time the compression finishes.

**Target features:** `#[target_feature(enable = "sha,sse2,ssse3,sse4.1")]`

### AVX-512 (`avx512.rs`)

Targets Skylake-X/SP processors that have AVX-512F but lack SHA-NI. Uses 512-bit vectors for message schedule expansion, then falls back to scalar for the 64 compression rounds.

**Intrinsics used:**
- `_mm512_loadu_si512` / `_mm512_storeu_si512` -- 64-byte load/store
- `_mm512_srli_epi32` / `_mm512_slli_epi32` / `_mm512_or_si512` -- bitwise rotate emulation
- `_mm512_xor_si512` -- XOR for sigma functions
- `_mm512_add_epi32` -- wrapping addition for schedule words

**How it works:** The `expand_16` function processes 16 message schedule words at once. It loads `w[base-15..base+1]` into a 512-bit register, applies the sigma0 function across all 16 lanes simultaneously, adds `w[base-16..base]`, then completes each word with a scalar sigma1 step (which depends on `w[i-2]` -- a dependency that prevents full vectorization). Two calls to `expand_16` cover words 16-47; words 48-63 are computed purely scalar. Compression rounds are always scalar.

**When selected:** `avx512f` detected AND `sha` NOT detected. If a CPU has both (e.g., Zen 4, Sapphire Rapids), SHA-NI wins because hardware rounds beat vectorized software.

### AVX2 (`avx2_sha.rs`)

Software SHA-256 for Haswell through Coffee Lake -- CPUs with AVX2 but without SHA-NI.

**Intrinsics used:**
- `_mm256_loadu_si256` / `_mm256_storeu_si256` -- 32-byte load/store
- `_mm256_srli_epi32` / `_mm256_slli_epi32` / `_mm256_or_si256` -- sigma0 rotate-and-XOR
- `_mm256_srlv_epi32` -- variable right shift (AVX2-specific)
- `_mm256_xor_si256` / `_mm256_add_epi32` -- XOR and addition

**How it works:** Vectorizes the sigma0 component of the message schedule over 8 lanes. For each group of 8 words, loads `w[i-15..i-7]`, applies sigma0 across all lanes, adds `w[i-16..i-8]`, stores the partial results, then completes each word with scalar sigma1 and `w[i-7]`. Compression rounds are scalar. The 8-lane width means two passes cover 16 words.

**When selected:** `avx2` detected AND `sha` NOT detected. `is_available()` returns `false` on CPUs with SHA-NI to avoid pointless dispatch.

### NEON SHA2 (`neon.rs`)

Uses ARMv8 Crypto Extensions (SHA2 feature) available on Apple Silicon and modern Cortex-A cores. Delivers the largest speedup of any backend: **6.5x over scalar** on Apple Silicon.

**Intrinsics used:**
- `vsha256hq_u32` -- four SHA-256 compression rounds (upper state)
- `vsha256h2q_u32` -- four SHA-256 compression rounds (lower state)
- `vsha256su0q_u32` -- partial message schedule update
- `vsha256su1q_u32` -- complete message schedule update
- `vld1q_u8` -- load 16 bytes
- `vrev32q_u8` -- byte-reverse for big-endian conversion

**How it works:** Similar to SHA-NI but with 128-bit NEON registers holding four 32-bit state words each. The state is split into `abcd` and `efgh` vectors. Each `vsha256hq_u32` / `vsha256h2q_u32` pair computes 4 rounds. Message schedule words are prepared 4 at a time via `vsha256su0q_u32` (partial) and `vsha256su1q_u32` (complete). 16 round-groups process the full 64-round compression.

**Target features:** `#[target_feature(enable = "neon,sha2")]`

### Scalar (`scalar.rs`)

Pure-Rust FIPS 180-4 implementation. No `unsafe`, no SIMD, no dependencies. Serves as the universal fallback and the reference implementation that all other backends are tested against.

**Used when:** No SIMD features detected, or as the reference for correctness tests.

## Block Copy

Separate from SHA-256, the block copy system uses SIMD non-temporal stores for writing data to USB devices. Non-temporal writes bypass the CPU cache, which is ideal for large sequential writes where the data won't be re-read.

### Dispatch Priority

**x86_64:** AVX-512 > AVX2 > scalar  
**aarch64:** NEON > scalar

### Activation Threshold

Buffers smaller than **64 KB** (`FAST_COPY_THRESHOLD`) use `copy_from_slice`. SIMD non-temporal stores only engage for buffers at or above this threshold -- the cache-bypass overhead isn't worthwhile for small copies.

### AVX-512 Non-Temporal Copy

Aligns the destination pointer to 64 bytes, then copies 256 bytes per iteration (4x `_mm512_stream_si512`). Handles unaligned head and tail with `copy_nonoverlapping`. Issues `_mm_sfence()` after the loop to ensure stores are globally visible.

### AVX2 Non-Temporal Copy

Aligns the destination pointer to 32 bytes, then copies 128 bytes per iteration (4x `_mm256_stream_si256`). Same alignment/tail/fence pattern as AVX-512.

### NEON Copy

Aligns the destination pointer to 16 bytes, then copies 64 bytes per iteration (4x `vld1q_u8` / `vst1q_u8`). No non-temporal hint on ARM -- standard stores with alignment suffice for the write-only USB workload. No sfence needed (ARM's memory model is weaker but stores to device memory are already ordered).

### Why Non-Temporal?

Normal stores go through the CPU cache hierarchy: L1 -> L2 -> L3. When writing gigabytes to a USB device, caching the outgoing data evicts useful data (the ISO being read) from cache. Non-temporal stores (`_mm256_stream_si256`, `_mm512_stream_si512`) write directly to memory, keeping the cache free for reads.

The tradeoff: non-temporal stores are slower for data that will be re-read soon (the CPU would have to fetch it from memory instead of cache). That's why avvio only uses them for USB writes, not for general computation.

## Benchmarking

Run benchmarks with the CLI:

```sh
avvio benchmark --size-mb 256
```

Or use Criterion directly:

```sh
cargo bench -p avvio-simd
```

The benchmark suite (`benches/sha256_bench.rs`) tests:
- **SHA-256 scalar** at 1 MB, 10 MB, 100 MB
- **SHA-256 per-backend** (each detected backend individually)
- **SHA-256 dispatch** (the runtime-selected backend)
- **Block copy memcpy** (standard `copy_from_slice`)
- **Block copy fast_copy** (SIMD non-temporal)

Throughput is reported in bytes/second via Criterion.

### Representative Results

**Apple M-series (aarch64, NEON SHA2):**

| Backend | 256 MB | Throughput | Speedup |
|---|---|---|---|
| Scalar | 620 ms | 413 MB/s | 1.0x |
| NEON SHA2 | 95 ms | 2,695 MB/s | **6.5x** |

**Intel i5-8500T (x86_64 Coffee Lake, no SHA-NI):**

| Backend | 256 MB | Throughput | Speedup |
|---|---|---|---|
| Scalar | 1,307 ms | 196 MB/s | 1.0x |
| AVX2 | 1,507 ms | 170 MB/s | 0.87x |

The Coffee Lake result illustrates why AVX2 isn't always a win for SHA-256: without hardware SHA rounds, vectorizing only the message schedule doesn't overcome the cost of SIMD overhead. The scalar backend wins here because LLVM's optimizer aggressively unrolls and schedules the pure-Rust code.

On CPUs with SHA-NI (Zen, Ice Lake+), expect throughput in the 1.5--3+ GB/s range, comparable to NEON SHA2.

## Streaming API

All backends expose the same three-method interface through the unified `Sha256` hasher:

```rust
use avvio_simd::Sha256;

let mut hasher = Sha256::new();     // picks best backend
hasher.update(&chunk1);              // feed data incrementally
hasher.update(&chunk2);
let digest: [u8; 32] = hasher.finalize();  // FIPS 180-4 padding + final hash
```

For one-shot use:

```rust
let digest = avvio_simd::sha256(data);
let hex = avvio_simd::sha256_hex(data);
```

Query which backend was selected:

```rust
let backend = avvio_simd::detect_backend();
println!("Using: {backend}");  // "SHA-NI", "AVX-512", "AVX2", "NEON SHA2", or "scalar"
```

## Testing

Every backend is tested against the scalar reference implementation with NIST test vectors (FIPS 180-4) and fuzzing sizes:

```sh
cargo test -p avvio-simd
```

Key test properties:
- **NIST vectors**: empty, "abc", 448-bit, 896-bit, 1M x 'a'
- **Cross-backend consistency**: all detected backends produce identical output for every test input
- **Streaming consistency**: incremental `update()` calls produce the same digest as one-shot
- **Boundary sizes**: 55, 56, 63, 64, 65, 127, 128, 129 bytes (padding boundaries)
- **Block copy correctness**: various sizes from 0 bytes through 1 MB, aligned and unaligned, all-zeros and all-0xFF patterns

## File Map

| File | Purpose |
|---|---|
| `src/lib.rs` | Dispatch logic, `Backend` enum, unified `Sha256` hasher |
| `src/avx2.rs` | SHA-NI implementation (despite filename -- requires `sha` feature) |
| `src/avx2_sha.rs` | AVX2 software SHA-256 (Haswell--Coffee Lake without SHA-NI) |
| `src/avx512.rs` | AVX-512F SHA-256 (Skylake-X/SP without SHA-NI) |
| `src/neon.rs` | ARM Crypto Extensions SHA-256 (Apple Silicon, Cortex-A76+) |
| `src/scalar.rs` | Pure-Rust reference implementation (FIPS 180-4) |
| `src/copy.rs` | SIMD non-temporal block copy (AVX-512, AVX2, NEON) |
| `src/gpu.rs` | Metal and CUDA multi-buffer SHA-256 (feature-gated) |
| `benches/sha256_bench.rs` | Criterion benchmarks for all backends + block copy |

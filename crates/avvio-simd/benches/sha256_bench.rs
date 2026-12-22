use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};

fn make_data(size: usize) -> Vec<u8> {
    (0..size).map(|i| (i % 251) as u8).collect()
}

const SIZES: [usize; 3] = [1 << 20, 10 << 20, 100 << 20];

fn bench_sha256_scalar(c: &mut Criterion) {
    let mut group = c.benchmark_group("sha256/scalar");
    for size in SIZES {
        let data = make_data(size);
        let label = format!("{}MB", size >> 20);
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(&label), &data, |b, data| {
            b.iter(|| avvio_simd::scalar::sha256(data));
        });
    }
    group.finish();
}

fn bench_sha256_dispatch(c: &mut Criterion) {
    let backend = avvio_simd::detect_backend();
    let name = format!("sha256/dispatch({})", backend);
    let mut group = c.benchmark_group(&name);
    for size in SIZES {
        let data = make_data(size);
        let label = format!("{}MB", size >> 20);
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(&label), &data, |b, data| {
            b.iter(|| avvio_simd::sha256(data));
        });
    }
    group.finish();
}

#[cfg(target_arch = "x86_64")]
fn bench_sha256_backends(c: &mut Criterion) {
    if avvio_simd::avx2_sha::is_available() {
        let mut group = c.benchmark_group("sha256/AVX2");
        for size in SIZES {
            let data = make_data(size);
            let label = format!("{}MB", size >> 20);
            group.throughput(Throughput::Bytes(size as u64));
            group.bench_with_input(BenchmarkId::from_parameter(&label), &data, |b, data| {
                b.iter(|| avvio_simd::avx2_sha::sha256(data));
            });
        }
        group.finish();
    }

    if avvio_simd::avx512::is_available() {
        let mut group = c.benchmark_group("sha256/AVX-512");
        for size in SIZES {
            let data = make_data(size);
            let label = format!("{}MB", size >> 20);
            group.throughput(Throughput::Bytes(size as u64));
            group.bench_with_input(BenchmarkId::from_parameter(&label), &data, |b, data| {
                b.iter(|| avvio_simd::avx512::sha256(data));
            });
        }
        group.finish();
    }

    if avvio_simd::avx2::is_available() {
        let mut group = c.benchmark_group("sha256/SHA-NI");
        for size in SIZES {
            let data = make_data(size);
            let label = format!("{}MB", size >> 20);
            group.throughput(Throughput::Bytes(size as u64));
            group.bench_with_input(BenchmarkId::from_parameter(&label), &data, |b, data| {
                b.iter(|| avvio_simd::avx2::sha256(data));
            });
        }
        group.finish();
    }
}

#[cfg(target_arch = "aarch64")]
fn bench_sha256_backends(c: &mut Criterion) {
    if avvio_simd::neon::is_available() {
        let mut group = c.benchmark_group("sha256/NEON");
        for size in SIZES {
            let data = make_data(size);
            let label = format!("{}MB", size >> 20);
            group.throughput(Throughput::Bytes(size as u64));
            group.bench_with_input(BenchmarkId::from_parameter(&label), &data, |b, data| {
                b.iter(|| avvio_simd::neon::sha256(data));
            });
        }
        group.finish();
    }
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn bench_sha256_backends(_c: &mut Criterion) {}

fn bench_copy_memcpy(c: &mut Criterion) {
    let mut group = c.benchmark_group("copy/memcpy");
    for size in SIZES {
        let src = make_data(size);
        let mut dst = vec![0u8; size];
        let label = format!("{}MB", size >> 20);
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(&label), &src, |b, src| {
            b.iter(|| dst[..src.len()].copy_from_slice(src));
        });
    }
    group.finish();
}

fn bench_copy_fast(c: &mut Criterion) {
    let backend = avvio_simd::copy::detect_copy_backend();
    let name = format!("copy/fast_copy({})", backend);
    let mut group = c.benchmark_group(&name);
    for size in SIZES {
        let src = make_data(size);
        let mut dst = vec![0u8; size];
        let label = format!("{}MB", size >> 20);
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(&label), &src, |b, src| {
            b.iter(|| avvio_simd::copy::fast_copy(src, &mut dst));
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_sha256_scalar,
    bench_sha256_backends,
    bench_sha256_dispatch,
    bench_copy_memcpy,
    bench_copy_fast,
);
criterion_main!(benches);

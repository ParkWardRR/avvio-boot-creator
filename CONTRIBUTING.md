# Contributing to Avvio

## Building

### Rust CLI

```sh
cargo build --release
cargo test --workspace
```

Requires Rust 2021 edition (1.56+).

### Go TUI

```sh
cd tui
go build -o avvio-tui .
go test -v ./...
```

Requires Go 1.21+.

### Runtime dependencies

- `mkfs.ntfs` (from ntfs-3g/ntfsprogs) for NTFS formatting
- `qemu-img` (optional) for QCOW2 and VHDX image conversion
- `wimlib-imagex` (optional) for 2023-CA bootloader extraction from boot.wim
- Root/sudo for raw disk access

On macOS, the binary needs the `com.apple.security.device.usb` entitlement for release builds.

## Running tests

```sh
# All Rust tests
cargo test --workspace

# TUI tests (unit + teatest integration)
cd tui && go test -v ./...

# SIMD benchmarks
cargo bench -p avvio-simd
```

## Pull requests

- One feature or fix per PR
- Include tests for new functionality
- Run `cargo test --workspace` and `cd tui && go test ./...` before submitting
- Keep commit messages concise and descriptive

## Reporting issues

Use the GitHub issue templates for bug reports and feature requests.

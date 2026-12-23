#!/usr/bin/env bash
set -euo pipefail

# Extract version from workspace Cargo.toml — the [workspace.package] section has the actual version
VERSION="${1:-$(sed -n '/\[workspace.package\]/,/^\[/{ s/^version\s*=\s*"\(.*\)"/\1/p; }' Cargo.toml)}"
ARCH="$(uname -m)"
TARGET="avvio-${VERSION}-linux-${ARCH}"

echo "Building avvio ${VERSION} for linux-${ARCH}"

cargo build --release

strip target/release/avvio

mkdir -p "dist/${TARGET}"
cp target/release/avvio "dist/${TARGET}/"
cp README.md "dist/${TARGET}/"
cp AGENTS.md "dist/${TARGET}/"

tar -czf "dist/${TARGET}.tar.gz" -C dist "${TARGET}"

echo "dist/${TARGET}.tar.gz"

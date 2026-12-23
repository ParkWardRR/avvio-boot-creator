# Copilot Instructions for Avvio

This is a Rust workspace with 4 crates. See [AGENTS.md](../AGENTS.md) for the full project context.

## Build and test

```sh
cargo build --release
cargo test --workspace          # 682 Rust tests
cd crates/avvio-cli/web && npx playwright test  # 91 Playwright tests
```

## Crate structure

- `avvio-core` — platform-independent logic (ISO parser, partitioning, extraction, Win11 bypass, VM images, RPi OS write pipeline, Linux distro downloads, unattended installs). No `unsafe`.
- `avvio-platform` — Linux/macOS device enumeration, raw disk I/O, NTFS formatting, drive safety. Platform-specific code lives here.
- `avvio-simd` — SHA-256 and block copy backends with runtime CPU detection. Only crate with `unsafe` (SIMD intrinsics).
- `avvio-cli` — CLI binary (14 subcommands), TOML config system, embedded web config generator, MCP server.

## Conventions

- Rust 1.75+, 2021 edition
- All public functions have unit tests in the same file
- `--json` output on all inspection commands
- The web UI source is Svelte 5 in `crates/avvio-cli/web/src/`; `npm run build` compiles to a single HTML embedded via `include_str!`
- Cooperative Ctrl-C handling — check signal at phase boundaries, never mid-write
- Drive safety checks before writes: Safe / Caution / Dangerous risk levels

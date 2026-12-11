# Contributing to BatShift

Thank you for your interest in contributing to **BatShift**!

## Prerequisites

- **OS:** Windows 10 or Windows 11 (64-bit)
- **Rust:** Stable toolchain (`x86_64-pc-windows-msvc`) with MSVC C++ Build Tools
- **Node.js:** v20+ and **pnpm** (`npm install -g pnpm`)
- **WebView2 Runtime:** Included on Windows 11 and modern Windows 10

## Development Setup

```powershell
# Install frontend dependencies
pnpm install

# Build native stubs (required for integration tests and CLI builds)
cargo build --release -p batshift-stub

# Run the desktop app in development mode
pnpm tauri dev
```

## Verification Before Submitting a PR

Please ensure all checks pass locally:

```powershell
pnpm build
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Guidelines

- Keep `crates/batshift-stub` dependency-light and strictly static-CRT (`+crt-static`) with no external DLL dependencies beyond standard Windows system DLLs.
- Never store plaintext passwords or `.pfx` passphrases in `batshift.toml` or logs.
- Add unit or E2E integration tests in `crates/batshift-core/tests/` for any PE resource, payload, or stub runtime changes.

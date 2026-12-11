<div align="center">
  <img src="res/batshift_icon.svg" alt="BatShift Logo" width="112" height="112" />
  <h1>BatShift</h1>
  <p>
    <strong>A fast, modern, zero-dependency compiler for Windows Batch (<code>.bat</code>, <code>.cmd</code>) and PowerShell (<code>.ps1</code>) scripts.</strong>
  </p>
  <p>
    <a href="https://github.com/DoctorLestrange/"><img src="https://img.shields.io/badge/Developer-DoctorLestrange-3b82f6?style=flat-square&logo=github" alt="Developer" /></a>
    <img src="https://img.shields.io/badge/Version-v0.1.0-6366f1?style=flat-square" alt="Version v0.1.0" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D6?style=flat-square&logo=windows" alt="Windows 10/11" />
    <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20Tauri%20v2-f97316?style=flat-square&logo=rust" alt="Rust + Tauri v2" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square" alt="MIT License" /></a>
  </p>
</div>

---

**BatShift** packages Windows Batch and PowerShell scripts—together with embedded files, multi-resolution icons, version metadata, UAC manifests, and Authenticode signatures—into self-contained, zero-dependency Windows `.exe` binaries.

Unlike legacy converters that append data to the end of an executable (which breaks Authenticode signatures and triggers false-positive heuristics), BatShift stores payloads natively inside the Win32 PE resource table (`RT_RCDATA`).

## Features

- **Native PE Resource Packaging:** Embeds payloads under `RT_RCDATA` (`BATSHIFT_PAYLOAD`) using Win32 `BeginUpdateResourceW` / `UpdateResourceW` / `EndUpdateResourceW`—no EOF overlays.
- **Console & Zero-Flash GUI Stubs:**
  - **Console mode:** Inherits `stdin`/`stdout`/`stderr` cleanly for piping and propagates exact script exit codes (`%ERRORLEVEL%`).
  - **Invisible / GUI mode:** Launches the script host with `CREATE_NO_WINDOW` (`0x08000000`) for zero terminal window flash.
- **Zero External Runtime Dependencies:** Stubs are statically linked (`+crt-static`) on Windows MSVC and depend only on standard Windows system DLLs.
- **Crash-Proof Runtime & Cleanup:** Extracts into an owner-restricted `%TEMP%\batshift_<pid>_<hex>` directory, binds child processes to a `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` Windows Job Object, handles `Ctrl+C` / `Ctrl+Break` / `Ctrl+Close`, and deletes temporary files on exit.
- **Compression & Encryption:** Zstd compression (levels `1–22`) with optional AES-256-GCM encryption (obfuscated key or PBKDF2-HMAC-SHA256 runtime password prompt).
- **Automatic Multi-Res Icons:** Accepts `PNG`, `SVG`, `JPG`, `WEBP`, or `ICO` and generates `16`, `32`, `48`, `64`, `128`, and `256`px `RT_GROUP_ICON` / `RT_ICON` entries.
- **Manifest & Explorer Metadata:** Injects `RT_MANIFEST` (`asInvoker` or `requireAdministrator`, Per-Monitor V2 DPI, long-path awareness) and DWORD-aligned `VS_VERSIONINFO` (`RT_VERSION`) metadata.
- **Authenticode Code Signing:** Optional post-build signing via `signtool.exe` with SHA-256 and RFC 3161 timestamping.
- **Modern Desktop Studio & Headless CLI:** Tauri v2 + React 19 + Monaco Editor GUI alongside `batshift` (`init`, `build`, `inspect`) for CI/CD automation.

---

## Installation

Download the latest release from the **Releases** page:

- **`BatShift-v0.1.0-x64-setup.exe`** — Windows NSIS installer for the BatShift Desktop Studio.
- **`BatShift-v0.1.0-x64-portable.exe`** — Standalone single-file portable Desktop Studio executable.
- **`BatShift-CLI-v0.1.0-x64.zip`** — Headless `batshift.exe` CLI with bundled native stubs.

---

## Headless CLI Usage

```powershell
# 1. Initialize a new project (creates batshift.toml + starter script)
batshift init my-tool --name MyTool

# 2. Build an executable from batshift.toml
batshift build my-tool/batshift.toml -o dist/MyTool.exe

# 3. Inspect PE metadata, manifest, version info, and embedded BatShift header
batshift inspect dist/MyTool.exe
batshift inspect dist/MyTool.exe --json
```

For password-encrypted builds or `.pfx` signing in CI, pass `--password` / `--pfx-password` or set `BATSHIFT_PASSWORD` / `BATSHIFT_PFX_PASSWORD` environment variables (secrets are never written to `batshift.toml`).

---

## Runtime Environment Variables

Every compiled executable injects two environment variables for your script:

| Variable | Description |
| --- | --- |
| `BATSHIFT_DIR` | Absolute path to the isolated temporary directory containing extracted embedded files. |
| `BATSHIFT_EXE` | Full path to the running `.exe` executable itself. |

### Example Script (`main.bat`)

```bat
@echo off
setlocal
echo Running: %BATSHIFT_EXE%
echo Assets:  %BATSHIFT_DIR%
echo Args:    %*
type "%BATSHIFT_DIR%\config\settings.json"
```

---

## Architecture

```text
BatShift/
├── crates/
│   ├── batshift-core/   # Config schema, Zstd + AES-256-GCM payload, ICO/SVG, VS_VERSIONINFO, PE injector, signing
│   ├── batshift-stub/   # Static-CRT Windows Console & GUI stub binaries
│   └── batshift-cli/    # Headless CLI (`batshift init | build | inspect`)
├── src-tauri/           # Tauri v2 backend, Windows 11 Mica vibrancy, live test-runner streaming
├── src/                 # React 19 + TypeScript + Tailwind + Monaco Editor + Zustand UI
└── res/                 # Brand icon & logo assets (`batshift_icon.svg`)
```

---

## Building from Source

### Prerequisites

- **Windows 10 / 11** (64-bit)
- **Rust** (`rustup` stable with `x86_64-pc-windows-msvc` and MSVC C++ Build Tools)
- **Node.js** (v20+) & **pnpm** (`npm install -g pnpm`)
- **Windows SDK (`signtool.exe`)** *(optional, required only for Authenticode code signing)*

### Commands

```powershell
# Install frontend dependencies
pnpm install

# Build native stubs & run all unit + end-to-end tests
cargo build --release -p batshift-stub
cargo test --workspace

# Run desktop app in development mode
pnpm tauri dev

# Build production portable executable & NSIS installer
pnpm tauri build
```

## Keyboard Shortcuts (Desktop Studio)

| Shortcut | Action |
| --- | --- |
| `Ctrl+S` | Save project (`batshift.toml`) |
| `Ctrl+Shift+S` | Save project as... |
| `Ctrl+B` | Build Windows `.exe` |
| `F5` | Run script in live Test Run drawer |

---

## Author & License

Created by **[DoctorLestrange](https://github.com/DoctorLestrange/)** and licensed under the [MIT License](LICENSE).

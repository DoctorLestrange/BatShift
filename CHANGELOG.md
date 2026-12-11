# Changelog

All notable changes to **BatShift** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-12

### Added
- **Core PE Engine (`batshift-core`)**:
  - `batshift.toml` project schema and serializer.
  - Versioned `BATSHIFT_PAYLOAD` format stored in Win32 `RT_RCDATA` resources (no EOF appending).
  - Zstd compression and optional AES-256-GCM encryption (obfuscated key or PBKDF2-HMAC-SHA256 password protection).
  - Automatic multi-resolution `.ico` generator (`16`, `32`, `48`, `64`, `128`, `256`px) from PNG, SVG, JPG, WEBP, or ICO, with `RT_GROUP_ICON` / `RT_ICON` PE resource injection.
  - `RT_MANIFEST` (UAC `asInvoker` / `requireAdministrator`, Per-Monitor V2 DPI, long-path awareness) and DWORD-aligned `VS_VERSIONINFO` (`RT_VERSION`) serializer.
  - Post-build Authenticode signing via `signtool.exe` with SHA-256 and RFC 3161 timestamping.
- **Native Stubs (`batshift-stub`)**:
  - Zero-dependency static-CRT (`+crt-static`) Console and GUI (`CREATE_NO_WINDOW`) stubs.
  - Owner-restricted `%TEMP%\batshift_<pid>_<hex>` extraction, `BATSHIFT_DIR` / `BATSHIFT_EXE` env vars, faithful argument forwarding, Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`), and `SetConsoleCtrlHandler` cleanup.
- **Headless CLI (`batshift-cli`)**:
  - `batshift init`, `batshift build`, and `batshift inspect` (`--json`) commands.
- **Desktop Studio (`src-tauri` & `src`)**:
  - Tauri v2 + React 19 + Monaco Editor desktop studio with Windows 11 Mica vibrancy, dark/light theme toggle, drag-and-drop embedded files and icons, live streaming Test Run drawer, Build Log drawer, and About dialog.

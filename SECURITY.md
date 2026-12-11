# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.1.x` | Yes |

## Reporting a Vulnerability

If you discover a security vulnerability in BatShift (such as path traversal during extraction, command injection in stub argument forwarding, or cryptographic flaws), please report it privately via GitHub Security Advisories or by contacting **DoctorLestrange** at <https://github.com/DoctorLestrange/> before opening a public issue.

## Payload Protection Model

BatShift offers two encryption modes for `BATSHIFT_PAYLOAD`:

- **Obfuscated Key:** Encrypts the Zstd archive using AES-256-GCM with an embedded per-build derived key. This deters casual string extraction and static inspection, **not** reverse engineering by someone who holds the `.exe`.
- **Password Prompt:** Derives the AES-256-GCM key at runtime from a user-supplied passphrase via PBKDF2-HMAC-SHA256 (100,000 iterations). This provides cryptographic confidentiality when the passphrase is not distributed alongside the executable.

Secrets (encryption passwords and `.pfx` signing passphrases) are held in memory only for the build session and are never written to `batshift.toml`.

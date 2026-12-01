# Security Policy

Copperwick handles sensitive personal financial data and protects your ledger with SQLCipher (AES-256) encryption, Argon2id key derivation, read-only SQL sandboxing for Ask queries, and Ed25519-signed update manifests. Security reports are taken seriously.

## Supported versions

| Version | Supported |
| --- | --- |
| Latest release (`1.1.x`) | Yes |
| Older pre-releases (`1.0.x`) | Upgrade to `1.1.x` |

## Reporting a vulnerability privately

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report vulnerabilities privately through **GitHub Private Vulnerability Reporting**:

1. Go to [github.com/nearbycoder/copperwick/security/advisories/new](https://github.com/nearbycoder/copperwick/security/advisories/new).
2. Describe the issue, affected version(s), platform(s), and reproduction steps (or a proof of concept).

You will receive an acknowledgement as soon as the maintainer reviews the advisory, and we will coordinate a fix and disclosure timeline with you.

## Security areas of special interest

- **Ledger encryption and key management** (`crates/cw-core`, `app/src/keystore.rs`): SQLCipher configuration, Argon2id parameters, OS credential store handling, temporary files, and backups.
- **Ask query sandbox** (`crates/cw-ask`): any way a question, merchant name, or model output could cause SQL injection, write access, access outside `qa_*` views, or denial of service.
- **Bank file import parsers** (`crates/cw-import`): panics, excessive memory allocation, or path traversal from malformed CSV, OFX, QFX, or QIF files.
- **Update manifest verification and model downloads** (`crates/cw-update`, `crates/cw-llm`): Ed25519 signature verification, SHA-256 model verification, or path handling during downloads.

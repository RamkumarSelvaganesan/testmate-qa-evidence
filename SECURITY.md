# Security policy

Testmate handles screenshots, API traffic and Jira credentials, so we take security reports seriously.

## Reporting a vulnerability

Please **do not** open a public issue. Use GitHub's private reporting instead: **Security → Report a vulnerability** on this repository.

Include what you found, how to reproduce it, and the version and OS. We aim to acknowledge a report within 3 working days and to agree a fix and disclosure date with you.

## Supported versions

Until v1.0, only the latest release gets security fixes.

## Design rules we hold ourselves to

- Nothing leaves the machine unless the tester uploads, and every upload passes the privacy check first.
- Jira tokens live only in the OS keychain (macOS Keychain, Windows Credential Manager).
- API calls are masked before they are stored (see `crates/testmate-core/src/mask.rs`).
- Captured images are never modified; each is hashed with SHA-256 when it is taken.
- Installers and updates are signed; update checks are opt-in.

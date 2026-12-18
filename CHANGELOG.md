# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- PRD, clickable prototype and flow video.
- `testmate-core` crate: run model and event log (crash-safe replay), overall-result rule tested on all 3,125 status combinations, importers for plain text, CSV and Excel, file-name patterns and sanitising, API masking, and the first-run pre-check list.
- Developer pre-check scripts for macOS and Windows that install the latest stable toolchain.
- CI on macOS, Windows and Linux with a WebAssembly build and a dependency audit.
- Desktop app backend (Tauri 2): the commands in `docs/dev/ipc-contract.md`, screen capture with xcap (the window hides itself first), crash-safe `session.jsonl` storage, the capture bar and its global hotkeys, Word and PDF reports with a `manifest.json` of checksums, versioned re-export (`_v2`), Retest, and a `--selftest` mode that runs a full synthetic run with a fake capturer.
- Disk guard: capture and export refuse under 20 MB free and warn under 100 MB.

### Changed

- The free-disk pre-check now asks for 100 MB (was 500 MB) and stays Recommended.
- The browser connection and browser extension checks are Skipped until API evidence (S7) ships.

# Contributing to Testmate QA Evidence

Thanks for helping. Testers, designers and developers are all welcome.

## Set up

Run the developer pre-check. It finds missing tools and installs the latest stable version of each:

```sh
scripts/setup-dev.sh            # macOS
scripts\setup-dev.ps1           # Windows (PowerShell)
```

Add `--check` (macOS) or `-Check` (Windows) to only report.

## Build and test

```sh
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p testmate-core --target wasm32-unknown-unknown
```

UI and browser-extension tests:

```sh
cd ui-tests && npm install && npx playwright install chromium && npm test
cd extension && node --test
cargo run -p testmate-desktop -- --selftest
```

CI runs the same commands on macOS, Windows and Linux (the desktop app, UI and extension tests on macOS and Windows), plus a WebAssembly build and a dependency audit. Windows-only tests (such as the native-messaging pipe security) run only there; see `docs/dev/test-plan.md`.

Docs to keep in step with a change: `docs/dev/ipc-contract.md` for any command, event or notice; `docs/USER-GUIDE.md` for anything a tester sees; `CHANGELOG.md` for every release-worthy change.

## Code rules

- **The PRD is the source of truth.** `docs/PRD.md` holds every feature, rule and acceptance criterion. Cite the ID (for example `AC-M06.2`) in tests and PRs.
- **`testmate-core` makes no OS calls.** Time, storage, capture, secrets and notifications go through the traits in `crates/testmate-core/src/host.rs`, so the same core runs in the desktop app and the browser edition.
- **No `unsafe`** in the core (`unsafe_code = "forbid"`).
- **No `unwrap()` outside tests.** Return a typed error (`thiserror`) instead.
- **Every behaviour has a test** next to the code (`#[cfg(test)]`). Bug fixes start with a failing test.
- **Untrusted text stays text.** Anything from a test case file, a web page or Jira is escaped before it is shown or written to a report.
- **Public items get a one-line doc comment** that says what they do.
- Formatting is `rustfmt` with the repo's `rustfmt.toml`; lints are set in the workspace `Cargo.toml`.

## Commits and pull requests

- [Conventional Commits](https://www.conventionalcommits.org/): `feat(core): …`, `fix(import): …`, `docs: …`, `test: …`, `chore: …`.
- Sign off each commit to agree to the [Developer Certificate of Origin](https://developercertificate.org/): `git commit -s`.
- Keep a PR to one change, and fill in the PR template.
- Open an issue first for anything large, so we agree on the approach before you write it.

## Licence

By contributing you agree that your contribution is licensed under the [Apache License 2.0](LICENSE).

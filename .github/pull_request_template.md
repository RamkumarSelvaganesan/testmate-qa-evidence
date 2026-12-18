## What and why

<!-- One or two sentences. Link the issue: Closes #123 -->

## PRD reference

<!-- Feature and acceptance criteria this covers, for example M6 / AC-M06.2 -->

## Checklist

- [ ] `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings` pass
- [ ] Tests added or updated (`cargo test --workspace`)
- [ ] The core still builds for WebAssembly (`cargo build -p testmate-core --target wasm32-unknown-unknown`)
- [ ] No OS calls added to `testmate-core` (they go behind a trait in `host.rs`)
- [ ] Commits follow Conventional Commits and are signed off (`git commit -s`)

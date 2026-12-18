#!/usr/bin/env bash
# Developer pre-check for macOS: finds missing build tools and installs the
# latest stable version of each. Safe to run again at any time.
#
#   scripts/setup-dev.sh           check and install what is missing
#   scripts/setup-dev.sh --check   only report, install nothing
#
# Every tool comes from its evergreen channel (rustup stable, Node LTS from
# Homebrew, the latest Tauri CLI), never a version pinned here, so a fresh
# machine and an old one end up on the same current toolchain.

set -euo pipefail

CHECK_ONLY=false
[[ "${1:-}" == "--check" ]] && CHECK_ONLY=true

ok()   { printf '  \033[32m✓\033[0m %s\n' "$1"; }
miss() { printf '  \033[33m•\033[0m %s\n' "$1"; }
fail() { printf '  \033[31m✗\033[0m %s\n' "$1"; exit 1; }

install() { # $1 = description, rest = command
  local what=$1; shift
  if $CHECK_ONLY; then miss "$what: missing (run without --check to install)"; MISSING=1; return; fi
  printf '  → installing %s\n' "$what"
  "$@"
}

MISSING=0
[[ "$(uname -s)" == "Darwin" ]] || fail "This script is for macOS. On Windows run scripts\\setup-dev.ps1."

echo "Testmate QA Evidence developer pre-check (macOS)"

# 1. Xcode Command Line Tools (compiler and SDK)
if xcode-select -p >/dev/null 2>&1; then ok "Xcode Command Line Tools"; else
  install "Xcode Command Line Tools" xcode-select --install
  $CHECK_ONLY || echo "    Finish the Apple installer window, then run this script again."
fi

# 2. Homebrew (used to fetch the other tools)
if command -v brew >/dev/null 2>&1; then ok "Homebrew $(brew --version | head -1 | awk '{print $2}')"; else
  install "Homebrew" /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
fi

# 3. Rust (rustup, stable channel) + WebAssembly target
RUSTUP=$(command -v rustup || true)
[[ -z "$RUSTUP" && -x "$(brew --prefix 2>/dev/null)/opt/rustup/bin/rustup" ]] && RUSTUP="$(brew --prefix)/opt/rustup/bin/rustup"
if [[ -n "$RUSTUP" ]]; then
  if $CHECK_ONLY; then ok "rustup ($("$RUSTUP" --version 2>/dev/null | awk '{print $2}'))"; else
    "$RUSTUP" toolchain install stable --profile minimal -c rustfmt -c clippy >/dev/null
    "$RUSTUP" update stable >/dev/null
    ok "Rust $("$RUSTUP" run stable rustc --version | awk '{print $2}') (latest stable)"
  fi
else
  install "Rust (rustup, stable)" sh -c 'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable -c rustfmt -c clippy'
  RUSTUP="$HOME/.cargo/bin/rustup"
fi
if [[ -n "$RUSTUP" && -x "$RUSTUP" ]]; then
  if "$RUSTUP" target list --installed 2>/dev/null | grep -q wasm32-unknown-unknown; then ok "wasm32-unknown-unknown target"; else
    install "wasm32-unknown-unknown target" "$RUSTUP" target add wasm32-unknown-unknown
  fi
fi

# 4. Node.js LTS (UI build and extension)
if command -v node >/dev/null 2>&1; then ok "Node.js $(node --version)"; else
  install "Node.js LTS" brew install node@22
fi

# 5. Tauri CLI (latest)
if command -v cargo-tauri >/dev/null 2>&1 || cargo tauri --version >/dev/null 2>&1; then ok "Tauri CLI $(cargo tauri --version 2>/dev/null | awk '{print $2}')"; else
  install "Tauri CLI (latest)" cargo install tauri-cli --locked
fi

echo
if [[ $MISSING -eq 0 ]]; then echo "Ready. Run: cargo test --workspace"; else echo "Some tools are missing. Run scripts/setup-dev.sh to install them."; exit 2; fi

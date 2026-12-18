#!/usr/bin/env bash
# Build Testmate QA Evidence, check it, and install it to ~/Applications (macOS, for developers).
#
# If a code-signing identity named "Testmate Dev" (or $TESTMATE_SIGN_IDENTITY) is in the
# keychain, the app is signed with it. A stable signature lets macOS keep the Screen Recording
# permission across reinstalls; ad-hoc builds lose it on every build.
#
# Usage: scripts/install-local.sh [--no-launch]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Testmate QA Evidence"
IDENTITY="${TESTMATE_SIGN_IDENTITY:-Testmate Dev}"
DEST="$HOME/Applications"

if command -v brew >/dev/null 2>&1 && [ -d "$(brew --prefix rustup 2>/dev/null)/bin" ]; then
  export PATH="$(brew --prefix rustup)/bin:$PATH"
fi
export PATH="$HOME/.cargo/bin:$PATH"

cd "$ROOT/crates/testmate-desktop"
cargo tauri build --bundles app
BUILT="$ROOT/target/release/bundle/macos/$APP_NAME.app"

if security find-identity -p codesigning | grep -q "\"$IDENTITY\""; then
  codesign --force --deep --sign "$IDENTITY" "$BUILT"
  echo "Signed with \"$IDENTITY\"."
else
  echo "No \"$IDENTITY\" identity found: keeping the ad-hoc signature (Screen Recording must be granted after each install)."
fi

"$BUILT/Contents/MacOS/$APP_NAME" --selftest >/dev/null
echo "Self-test passed."

# Uninstall every older copy first: this name in ~/Applications and /Applications, and the
# pre-rename "Testmate DocGen" build with its cache and web-view data. Evidence folders with
# files in them are never deleted; an empty old results folder is.
for old in "$DEST/$APP_NAME.app" "/Applications/$APP_NAME.app" "$DEST/Testmate DocGen.app" "/Applications/Testmate DocGen.app"; do
  pkill -f "$old/Contents/MacOS/" 2>/dev/null || true
done
sleep 1
for old in "$DEST/$APP_NAME.app" "$DEST/Testmate DocGen.app"; do rm -rf "$old"; done
for old in "/Applications/$APP_NAME.app" "/Applications/Testmate DocGen.app"; do
  if [ -w "$(dirname "$old")" ]; then rm -rf "$old"; fi
done
rm -rf "$HOME/Library/Caches/io.github.testmate.docgen" "$HOME/Library/WebKit/io.github.testmate.docgen" \
  "$HOME/Library/Application Support/io.github.testmate.docgen"
rmdir "$HOME/Testmate DocGen Results" 2>/dev/null || true
mkdir -p "$DEST"
cp -R "$BUILT" "$DEST/"
echo "Installed $DEST/$APP_NAME.app"

if [ "${1:-}" != "--no-launch" ]; then
  open "$DEST/$APP_NAME.app"
fi

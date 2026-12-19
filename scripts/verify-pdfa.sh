#!/usr/bin/env bash
# Check exported PDFs against PDF/A-2b (spec K1).
#
#   scripts/verify-pdfa.sh <report.pdf | run folder>...
#
# Always runs printpdf's preflight through the app's selftest; when veraPDF
# (https://verapdf.org, free) is on PATH it also runs the full PDF/A-2b
# validation on each file. Exit 0 when every check passes.
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "Usage: $0 <report.pdf | run folder>..." >&2
  exit 3
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$(brew --prefix rustup 2>/dev/null || echo /usr/local)/bin:$HOME/.cargo/bin:$PATH"

# The app's own check: export a run with images, emoji and Arabic, then preflight.
cargo test --locked -q --manifest-path "$root/Cargo.toml" -p testmate-desktop pdf_a_2b

files=()
for arg in "$@"; do
  if [ -d "$arg" ]; then
    while IFS= read -r -d '' f; do files+=("$f"); done < <(find "$arg" -maxdepth 1 -name '*.pdf' -print0)
  else
    files+=("$arg")
  fi
done

if ! command -v verapdf >/dev/null 2>&1; then
  echo "veraPDF not found: only the built-in preflight ran. Install veraPDF for the full check."
  exit 0
fi

status=0
for f in "${files[@]}"; do
  if verapdf --flavour 2b --format text "$f" | grep -q '^PASS'; then
    echo "PASS  $f"
  else
    echo "FAIL  $f"
    verapdf --flavour 2b --format text "$f" || true
    status=1
  fi
done
exit "$status"

#!/bin/sh
# Rebuild the Tanglish walkthrough video. Needs ffmpeg, Node, and ui-tests installed (Playwright
# Chromium, channel 'chrome'). Footage: src/footage-v2 (current UI) when present, else docs/guide/videos
# and docs/review (mock UI).
# Voice (VOICE=parler, default when ~/.venvs/indic-tts exists): AI4Bharat Indic Parler-TTS, set up per
# requirements-tts.txt. Generated lines are cached in .build/voice-parler and reused; only changed
# lines are regenerated (TTS_SHARDS=3 workers, TTS_DEVICE=mps|cpu). VOICE=vani: macOS `say -v Vani`.
set -e
cd "$(dirname "$0")"
node src/render-cards.mjs
node src/build.mjs
# src/assets/report-page-*.png are pages of a real export (Word + PDF) of a sample run whose
# screenshots are the fictional Demo Store pages in src/demo-store.mjs, made with the app's
# own export code and a file-based capturer (no screen capture). Re-make them only if the report layout changes.

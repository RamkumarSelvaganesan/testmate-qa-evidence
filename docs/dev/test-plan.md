# Testmate QA Evidence: test plan (v0.9 build, current scope)

Owner: QA. Scope now: M1, M2, M5, M6, M7, M8, M13, M14 and the disk guard.
Layers:

- **Core unit:** `cargo test -p testmate-core`, pure Rust, no OS.
- **Desktop unit:** `cargo test -p testmate-desktop`, the session engine with the fake capturer and a temp folder.
- **Selftest:** the desktop binary with `--selftest`, a whole synthetic run to a real export, with every file and hash checked. It runs in CI and on each tester machine.
- **UI:** `cd ui-tests && npm test`, Playwright with Chromium on `ui/`, against the mocked IPC in `ui-tests/tests/mock-backend.js`.
- **Manual:** a human on a real Mac or PC.

## Coverage map

| AC / rule | What is checked | Core unit | Desktop unit | Selftest | UI | Manual |
| --- | --- | :-: | :-: | :-: | :-: | :-: |
| AC-M01.1/.2 | Import speed: 5,000 rows in under 3 s; 50,000 rows with cancel | | x (timed) | | | x (reference Mac) |
| AC-M01.3 | Cell text kept as shown (`=SUM`, `1-2`, `007`) | x | | | | |
| AC-M01.N1 | Bad rows listed with row number and reason; good rows load (`samples/TC-bad-rows.csv`) | x | | | x (bad-rows box) | |
| AC-M01.N2 | .xls is refused with a save-as message | x | | | | |
| M1 flow | Open test cases → Setup → case list | | | | x | |
| AC-M02.1 | Quick run title `untitled_<date>_<time>` | x | x | | | |
| AC-M02.2 | Capture with no current step creates a step | | x | | x | |
| AC-M02.N1 | Finish disabled with 0 captures | | x | | x | |
| AC-M05.1 | PNG flushed and renamed; SHA-256 taken first | | x | x | | |
| AC-M05.2 | Bar, toast and panel absent from the image | | | | | x |
| AC-M05.3/.4 | Multi-monitor, region reuse | | | | | x |
| AC-M05.5 | Toast "Saved Fig N.M" after a capture | | | | x | x (5 s, Undo) |
| AC-M05.N1 | Black-image warning | x | | | | |
| AC-M06.1 | Fail needs actual; Blocked needs category and actual; Skip needs reason | x | x | | x (mock and UI error text) | |
| AC-M06.2 | Overall result rule, all 5^5 combinations | x (exhaustive) | | x | x (Review/Done label) | |
| AC-M06.3 | Retry adds an attempt | x | x | | | |
| AC-M06.N1 | Override to Passed refused with a Fail | x | | | | |
| Stop run | From Fail: rest Blocked "Blocked by failure at step N"; from bar: Not run | x | x | | x (reaches Review) | |
| AC-M07.1 | Kill at random points: 0 committed events lost | x (truncation fuzz) | x | | | x (kill -9 soak) |
| AC-M07.2/.N1 | Resume restores everything; damaged last line dropped with notice | x | x | | | x |
| AC-M08.1 | DOCX + PDF + original images in report order | | x | x | | x (Word, Preview) |
| AC-M08.3 | Export needs no network | | x | x | | x (Wi-Fi off) |
| AC-M08.N1 | Export with Not run asks to confirm | | x | | x | |
| AC-M13.R1–R7 | Tokens, `NA`, sanitising, folder clash `_2`, path budget | x | x | | | |
| AC-M13.R8 | Captures are PNG; originals kept | | x | x | | |
| AC-M14.1 | First launch shows the pre-check; later launches show Home | | | x (prints report) | x | x |
| AC-M14.2 | One Fix per fixable item; Fix calls `precheck_fix` | x (catalogue) | | | x | x (opens Settings pane) |
| AC-M14.3 | Only Required items block; features-off banner | x (`summarize`) | | | x | |
| AC-M14.N1 | No network: Fix says so, capture still works | | | | | x |
| Disk guard | Under 100 MB free: warning (pre-check and capture `warning`); under 20 MB: capture refused with a clear message | x (`Space` verdicts) | x | | x (warning shown) | x (fill disk) |
| UI safety | Case text with HTML renders as text (XSS) | | | | x | |
| A11y | Every button has a name; one h1 per screen | | | | x | x (VoiceOver pass) |
| Spec A: bar layout | Finish in row 1 for both run types (Quick: disabled until a capture, tooltip); ⋯ order Retry, Add step after this, Review so far, separator, Stop run; no Finish in the menu; Esc and outside click close it | | | | x | x (icons only under 420 px) |
| Spec A: Stop run confirm | Keep testing does nothing; Stop run reaches Review with the rest Not run | x | x | | x | |
| Spec A: Review so far | Opens Review without ending the run; Back to run returns to the bar | | | | x | |
| Spec A: Quick-run step text | ＋ Step adds, moves and focuses the field; Enter saves with `step_edit`; Esc restores; empty falls back to "Step N" | x | x | | x | |
| Spec B: edit name | ✎ edit, empty refused, Esc cancels, "Edited in review" tag, report line "Name edited in review." | x | x | x (report text) | x | |
| Spec B: edit status | Dropdown is keyboard operable; Not run shown but disabled; Pass saves at once; Fail, Blocked and Skipped forms with the core's rules; overall result recalculates; attempts unchanged; "Changed in review: A → B, time" in report | x (`StatusCorrected` replay, old logs replay) | x | x | x | |
| Spec B: after export | Note "You changed this run after exporting. Export again to make version N+1." and "Export again" → `_v2` | | x | | x | |

## Manual checks on a real machine

1. **Screen Recording prompt (macOS):** first capture on a clean Mac shows the OS prompt. The pre-check Fix opens Privacy → Screen Recording, and after a restart of Testmate QA Evidence the item reads Ready.
2. **Capture excludes the Testmate window:** full-screen captures at 100% and 200% scaling contain no bar, toast or Fail panel (RK-06).
3. **Hotkeys with another app focused:** Cmd+Shift+F8 captures and Cmd+Shift+F10 opens the Result menu while Safari or Chrome has focus, and the other app keeps focus after each bar click (AC-M03.2).
4. **Bar stays on top:** the bar stays above a full-screen browser and over Mission Control or space switches, and it comes back on screen after a monitor is unplugged.
5. **Word opens the .docx:** no repair prompt, images in step order, captions "Fig N.M".
6. **PDF looks right:** Preview and Acrobat open it; pages, images and the overall result match the DOCX; veraPDF reports PDF/A-2b.
7. **Windows install:** the installer runs on clean Windows 10 22H2 and 11 with SmartScreen on; WebView2 pre-check passes; capture and export work as a standard user.
8. **Kill and resume:** force-quit mid-run, relaunch, Resume. Every image and status is back.
9. **Low disk:** with under 100 MB free, a warning shows; with under 20 MB free, capture is refused and nothing is half-written.

## How to run

```
cargo test --workspace
cargo run -p testmate-desktop -- --selftest
cd ui-tests && npm install && npx playwright install chromium && npm test
```

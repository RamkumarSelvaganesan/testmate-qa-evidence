# F01 review: First-run pre-check (PRD M14)

Review date: 19 Dec 2026. Build: section K working tree on top of `2de3510`. Captured from the mock UI (Playwright, Chrome, window 920 × 680, forced Mac and Windows platform). The pre-check report in the captures uses the real backend's 10 rows, titles and messages (copied from `crates/testmate-core/src/precheck.rs` and `crates/testmate-desktop/src/probes.rs`), not the 6-row test mock.

## What it is and why it matters

On first launch (and from Home → **Run the pre-check**) Testmate checks the computer: OS version, Screen Recording (Mac), WebView2 (Windows), the results folder, disk space, hotkeys, browser, browser connection and extension. Required rows block **Let’s go →**; each fixable row has one button.

For the tester this is the first impression of the app. If it blocks for no reason or leaves them stuck, they stop here. For a QA lead it decides whether a team can install Testmate without someone walking everyone through it.

## Videos

![Pre-check fix path: a new Mac fixes Screen Recording and the results folder, restarts, then Let's go](F01/precheck-fix-path.gif)

[Watch the full video (MP4)](F01/precheck-fix-path.mp4): fix path, 15 s, 124 KB (GIF preview 1.1 MB).

<video src="F01/precheck-fix-path.mp4" controls width="800"></video>

![Pre-check happy path: all set, show details, Let's go to Home](F01/precheck-happy-path.gif)

[Watch the full video (MP4)](F01/precheck-happy-path.mp4): happy path, 8 s, 62 KB (GIF preview 555 KB).

<video src="F01/precheck-happy-path.mp4" controls width="800"></video>

## Screenshot gallery

Rows 01–05 exist in four versions: `-mac-light`, `-mac-dark`, `-win-light`, `-win-dark`. All files are in `F01/`.

| # | State | File(s) |
| --- | --- | --- |
| 01 | Checking this computer (probe running) | `01-loading-{mac,win}-{light,dark}.png` |
| 02 | All Required pass: "You're all set" | `02-all-ok-*.png` |
| 03 | All set, **Show details** open (10 rows) | `03-all-ok-details-*.png` |
| 04 | Ready, API evidence off (extension not set up) | `04-features-off-*.png` |
| 05 | Realistic new install: Required rows failing | `05-first-launch-blocked-*.png` |
| 06 | Mac: after **Open Settings**: Restart + Reset permission, fix note | `06-screen-restart-pending-mac-light.png` |
| 07 | Folder fixed ("Created …"), Screen Recording still blocks | `07-folder-fixed-note-mac-light.png` |
| 08 | After restart: ready | `08-after-restart-ready-mac-light.png` |
| 09 | **Let’s go →** opens Home | `09-continue-home-mac-light.png` |
| 10 | Keyboard focus on the first Fix button | `10-keyboard-focus-fix-mac-light.png` |
| 11 | OS too old (Required, no button) | `11-os-too-old-mac-light.png` |
| 12 | Low disk + hotkey conflict: still "all set", no warning | `12-advice-hidden-mac-light.png` |
| 13 | Same, details open | `13-advice-details-mac-light.png` |
| 14 | Hotkey **Fix** only re-checks; error at the page bottom | `14-hotkey-fix-error-mac-light.png` |
| 15 | Folder not writable: Fix fails, no "choose another folder" | `15-folder-denied-fix-error-mac-light.png` |
| 16 | Could not check (probe error) | `16-probe-error-win-light.png` |
| 17 | The pre-check could not run (empty report) | `17-could-not-run-mac-light.png` |
| 18 | Windows: WebView2 missing, **Install latest** | `18-webview2-missing-win-light.png` |
| 19 | Install running: "Working…" only | `19-webview2-installing-win-light.png` |
| 20 | No network: error text, no Retry | `20-webview2-offline-win-light.png` |
| 21 | Extension Fix opens the Load unpacked guide | `21-extension-guide-mac-light.png` |
| 22 | Minimum window width (720 px) | `22-min-width-720-mac-light.png` |

37 PNGs (1.7 MB), 2 MP4s (186 KB) and 2 GIFs (1.6 MB): 3.4 MB in all.

Note: the OS label at the top right comes from a fixed mock string, so in shot 11 it says 15.2 while the row says 12.7. That mismatch comes from the mock, not the app.

## Persona findings

### Product owner (PM, team lead)

- **Works:** the all-set screen is calm and clear (02). Only Required rows block, as AC-M14.3 says. Features that are off are named in one line (04). The extension row reuses the Settings install guide (21).
- **Problems:** every new install is blocked by the results folder, which does not exist yet; the app could just create it (05, P1). Warnings that matter, such as low disk or a taken Capture key, are hidden behind "You're all set" (12, P4). AC-M14.N1 asks for a Retry when offline, and there is none (20, P5). PRD SCR-08 describes a longer first-launch flow (Welcome → grant → sample run) than the one built (P22, owner decision).
- **Ideas:** make "zero clicks on a normal machine" the target: a new Mac should need only the Screen Recording grant. Show warnings that don't block as one line on the all-set card.

### UI designer (visual, UX writer, accessibility WCAG 2.2 AA)

- **Works:** clear hierarchy, state chips with text (not colour only), a visible focus ring (10), and the layout holds in dark mode.
- **Problems:**
  - Dark-theme primary buttons have white text on `#6b8cff`, a contrast of 3.08:1. WCAG 1.4.3 needs 4.5:1 (02/05 dark, P7). The tick icon in dark mode is 1.92:1.
  - The Restart row says the same thing twice (detail plus fix note) in a cramped three-line column (06, P8).
  - The fix note disappears after 5 s while it still holds instructions (WCAG 2.2.1, P13).
  - At the 720 px minimum width the Required/Recommended label is hidden, because the breakpoint is 760 px (22, P9).
  - Labels: the folder button just says "Fix" (05). The Chrome download page is labelled "Open store". Low disk, which is only Recommended, shows a red "Missing" chip (13, P11/P14).
  - The OS label is a raw string ("Mac OS 15.2.0 [64-bit]"), while the row says "macOS 15.2" (P12).
  - The 120 px chip column wastes width.
- **Ideas:** errors go inside the row (P5). Use verb labels: "Create folder", "Get Chrome", "Change keys". Use an amber "Low" chip for Recommended rows.

### Engineer (frontend, backend, performance, security)

- **Works:** the core owns the check list and summary. Probes run in `spawn_blocking`. All text is set with `textContent`. The pre-check module loads lazily. The UI renders in about 28 ms after navigation with the mock.
- **Problems:**
  - The folder probe checks the default `~/Testmate QA Evidence Results` and ignores the output folder set in Settings (`probes.rs` `output_dir` vs `Engine::output_root`, P2).
  - The hotkey probe checks `DEFAULT_HOTKEYS`, not the tester's own keys, and its "Fix" (`openHotkeySettings`) opens nothing; it only re-checks (14, P3).
  - `app_state` runs the full report: 10 probes, a test file write, and registering and releasing 4 global shortcuts. On first launch `precheck_run` then runs it all again. On every launch, `app_state` runs it even when Home opens (P10).
  - Help fixes open `HELP_BASE`, the PRD in the private code repo, which gives outsiders a 404. The anchors `supported-systems` and `free-disk-space` don't exist (P6).
  - Windows `install_latest` uses blocking `reqwest` with no timeout. It puts the path into a single-quoted PowerShell string, so a user folder with an apostrophe breaks the signature check. It also uses a fixed temp file name (P17).
  - After a fix, re-rendering removes the focused button and focus falls to `<body>` (P24).
- **Ideas:** an `app_state` that probes only the Required rows; the probe reads `Engine::output_root`; a "Copy results" button that copies the report as text for support.

### QA (functional, exploratory, basics checklist)

- **Works:** the 8 UI tests cover first launch, ready, blocking, features off, fix and restart, plus a selftest on the backend.
- **Problems:**
  - The mock has drifted from the backend: 6 rows instead of 10 (no hotkeys, browser connection, Jira or update rows), the action `createFolder` instead of `createOutputFolder`, and no Windows report. So nothing tests rows 5 and 7 (P15).
  - Basics checklist misses:
    - An error message for every failure: the hotkey and folder fixes put their errors far from the row (14, 15).
    - Every input or setting honoured: the custom folder and custom keys are ignored (P2, P3).
    - Recovery: "folder not writable" has no path forward. The PRD says the app "asks for another one" (15, P18).
    - Keyboard: focus is lost after a fix (P24).
  - The OS-too-old row says "Fix these to continue" with nothing to click (11).
- **Ideas:** a mock scenario with all 10 rows for each platform. Negative tests: custom folder, custom key conflict, offline retry, focus after a fix.

### Real users

- **New tester, day one:** sees two red "Fix these" rows on a clean Mac (05). One of them, the folder, should never appear. The Screen Recording → Restart steps are well explained (06, video). The fix note vanishes before a slow reader finishes it.
- **Senior tester:** changed hotkeys or the output folder in Settings, then reran the pre-check and got checks of the defaults (P2, P3). A "Fix" on hotkeys that does nothing feels broken (14).
- **QA lead rolling out to a team:** can't tell at a glance which machines are ready. There is no copyable summary or CLI pass/fail apart from `--selftest` (P19). The help links 404 for testers outside the code repo (P6).
- **IT admin on a locked-down Mac or Windows PC:** Screen Recording can be granted by MDM (PPPC), but the guide says nothing about it. PowerShell constrained mode can block the WebView2 signature check, and the result reads as "not signed" (P17). If Developer mode is blocked, the extension guide's "For IT" note helps (21).

## Ranked list

Impact: H/M/L. Effort: S (under half a day), M (1–2 days), L (more). Fix now = high value, small or medium effort, and no product decision needed.

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P1 | A new install is always blocked by "Results folder … does not exist yet" (05) | PO, new tester, QA | H | S | Probe passes when the folder is missing but its parent is writable, or create it at startup. Exports already `create_dir_all` | Fix now |
| P2 | Folder probe ignores the output folder set in Settings | Eng, senior, QA | H | S | `Context::output_dir` reads `Engine::output_root()`. Detail shows the real path | Fix now |
| P3 | Hotkey probe checks default keys, not the tester's own. "Fix" only re-checks (14) | Eng, senior, QA | H | S–M | Probe the configured keys. The button becomes "Change keys" and opens Settings → Hotkeys | Fix now |
| P4 | Recommended problems hidden behind "You're all set" (12) | PO, new tester | H | S | All-set card adds one amber line, e.g. "1 thing to look at: Low disk space (64 MB free)". It opens the details | Fix now |
| P5 | Fix errors show at the page bottom. Offline has no Retry, which AC-M14.N1 needs (14, 15, 20) | UI, QA, PO | H | S | Render the error inside the row (`role=alert`). The button becomes **Retry** after a failure | Fix now |
| P6 | Help links go to the PRD in the private repo (404) with anchors that don't exist. OS-too-old and low-disk rows have no link (11) | PO, lead, new tester | M | S | `HELP_BASE` → public USER-GUIDE / releases README anchors. Show a "How to fix" link for help-kind rows | Fix now |
| P7 | Dark-theme primary buttons: white on `#6b8cff` = 3.08:1, fails WCAG 1.4.3 (02/05 dark) | UI | M | S | Dark theme: `#15171b` text on `#6b8cff` (5.83:1), app-wide token | Fix now |
| P8 | Restart row repeats the same instruction twice, three cramped lines (06) | UI | M | S | Drop the fix note when it repeats the detail, or shorten the detail | Fix now |
| P9 | At 720 px (min window) the Required/Recommended label is hidden (22) | UI | M | S | Breakpoint under 720, or show the need inside the chip line | Fix now |
| P10 | Full probe runs twice on first launch, and on every launch inside `app_state` (shortcut register/unregister, file write) | Eng | M | S | `app_state` probes Required rows only. Reuse that report for the first `precheck_run` | Fix now |
| P11 | Vague labels: "Fix" (folder), "Open store" (Chrome download page) | UI writer | L | S | "Create folder", "Get Chrome" | Fix now |
| P12 | OS label raw "Mac OS 15.2.0 [64-bit]" vs row "macOS 15.2" | UI writer | L | S | Format as "macOS 15.2 · Apple silicon" | Fix now |
| P13 | Fix note disappears after 5 s (WCAG 2.2.1) | UI, new tester | M | S | Keep it until the next fix or Check again | Fix now |
| P14 | "Everything Testmate needs is in place" while API evidence is off. Red "Missing" for Recommended disk (04, 13) | UI writer | L | S | "Ready to capture." Amber "Low" chip for Recommended rows | Fix now |
| P15 | Mock drift: 6 rows vs 10, wrong action name, no Windows report. Rows untested | QA | M | S | Mock builds the 10-row report per platform. Tests for each row state | Fix now |
| P18 | Folder not writable: Fix fails with no way forward. PRD says it "asks for another one" (15) | QA, IT admin | H | M | Second button "Choose folder…" → picker → saves `outputDir` → re-check | Fix now |
| P24 | Focus drops to `<body>` after a fix re-renders the rows | UI (a11y), QA | M | S | Re-focus the same row's button by `data-id`, or the next failing row | Fix now |
| P16 | WebView2 row can't be reached in practice (no WebView2 means no UI). Install shows only "Working…" (19) | Eng, PO | L | M | Rely on the installer bootstrapper. Show "Downloading…" / "Installing…" steps and add a timeout | Later |
| P17 | WebView2 signature check: path in a single-quoted PowerShell string, PowerShell may be blocked, fixed temp name, no timeout | Eng (security), IT admin | M | M | Use `WinVerifyTrust` via the `windows` crate, a unique temp file, and a request timeout | Later |
| P19 | No team view: a lead can't collect pre-check results | QA lead | M | M | "Copy results" (text) button, and document `--selftest` for IT scripts | Later |
| P20 | Dark tick icon 1.92:1 (WCAG 1.4.11) | UI | L | S | Darker green fill or a dark tick | Later |
| P21 | 120 px chip column wastes width, and the long detail wraps early (06) | UI | L | S | Column `max-content` | Later |
| P22 | PRD SCR-08 first-launch flow (Welcome → grant → Quit & Reopen → Capture check → sample run) vs built (pre-check + Capture key card) | PO | M | L | **Owner decision:** keep the built flow and update SCR-08, or build the guided flow | Owner |
| P23 | PRD says "Help → Run pre-check". The app has Home → **Run the pre-check** and Settings → About | PO | L | S | Docs only: align PRD wording | Fix now |

## Owner decisions needed

1. **P22:** is the first launch the built pre-check plus the Capture key card (update PRD SCR-08), or the guided Welcome → sample run flow?
2. **P6:** which public page is the help target? Suggested: the releases repo README or a published USER-GUIDE, since the code repo is private.
3. **P4 (confirm):** should Recommended warnings show on the all-set card without blocking? Recommended yes; it follows AC-M14.3.

## Docs impact

When a Fix-now item is fixed, these docs must change in the same change:

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| P1 | §2 The pre-check: drop the folder row as a common blocker; retake `guide/images/precheck.png` if it shows it | M14 table: "Results folder" → "created automatically" | Fixed | – | AC-M14.1/.3 rows: new test "fresh install, no folder → not blocked" | – |
| P2 | §2 The pre-check table + §11 Settings → Output folder note "the pre-check checks this folder" | M14 table row "Results folder" | Fixed | – | New negative test: custom folder | – |
| P3 | §2 table "Capture hotkeys are free" + §4 hotkeys (Change keys from the pre-check) | M14 table "Opens hotkey settings" (now true) | Fixed | `precheck_fix` hotkeysFree result (opens Settings) / UI event | New tests: custom key conflict | – |
| P4 | §2 The pre-check: "You're all set" can show one thing to look at | AC-M14.1 wording (warnings visible) | Changed | – | New test: advice line | – |
| P5 | §2 The pre-check: errors show on the row; **Retry** | AC-M14.N1 (now met) | Fixed | – | AC-M14.N1 row: UI test offline → Retry | – |
| P6 | Add anchors `#supported-systems`, `#free-disk-space` (or the targets chosen) | M14 table "Help article" target | Fixed | – | – | – |
| P7 | Retake dark screenshots if any | – | Fixed (accessibility) | – | Accessibility row (contrast) | – |
| P8 | §2 Allow screen recording: match the new text | – | – | – | Update `precheck.spec.js` restart text | – |
| P9 | – | – | Fixed | – | Layout check at 720 px | – |
| P10 | – | – | Changed (faster start) | `app_state.requiredFailing` computed from Required rows only | – | – |
| P11 | §2 table and steps: button names "Create folder", "Get Chrome" | M14 table "One-click fix" names | Changed | – | Update locators using `/Fix/`, `/Open store/` | §10 extension section if it names the button |
| P12 | Retake `guide/images/precheck.png` | – | – | `Report.os` format note | – | – |
| P13 | – | – | Fixed | – | Test: note persists until the next action | – |
| P14 | §2 state list (add "Low" if a new chip) | M14 state names in AC-M14.1 | Changed | Status label mapping if a state is added | – | – |
| P15 | – | – | – | Pre-check row list (10 rows per platform) if documented | Section for M14: mock covers 10 rows, both platforms | – |
| P18 | §2 table "Results folder" + §12 Troubleshooting "folder cannot be written" | M14 table (already says "asks for another one") | Added | `precheck_fix { id, secondary: true }` for outputFolderWritable → `secondaryFix` "Choose folder…" | New tests: denied → choose folder | – |
| P24 | – | – | Fixed (accessibility) | – | Keyboard test: focus after a fix | – |
| P23 | – | "Help → Run pre-check" → Home → Run the pre-check / Settings → About | – | – | – | – |

## Metrics

Mock UI, Chrome, Apple silicon Mac, window 920 × 680. Probe time is 0 in the mock: real probes add the backend's time, which was not measured here.

| Measure | Value |
| --- | --- |
| DOMContentLoaded | 14–17 ms |
| Pre-check rendered (rows done, Continue decided) after navigation start | 28–31 ms (all 4 platform/state runs) |
| Invokes to render the pre-check (any state) | `app_state` 1, `settings_get` 1, `precheck_run` 1, event `listen` 3 |
| Invokes, full fix path (open settings → create folder → restart → Let's go → Home) | `precheck_run` 4, `precheck_fix` 3, `precheck_passed` 1, `app_state` 2, `settings_get` 2 |
| Real backend probe work per launch (code) | 2 full reports on first launch (`app_state` + `precheck_run`), 1 on later launches. Each report does 10 probes, 1 file write and delete, and 4 shortcut register/unregister pairs |
| Keyboard | 1st Fix button reached with Tab (focus ring visible, 10) |
| Contrast (dark) | Primary button 3.08:1 (fail), tick icon 1.92:1 (fail). Muted text 6.84:1, links 5.83:1 (pass) |
| Contrast (light) | Muted 5.79:1, warn chip 5.87:1, error text 6.08:1 (pass) |

Capture script: `/private/tmp/claude-501/s/013641708248/scratchpad/review/f01.js` (port 4491).

## Pass 2 (independent)

Review date: 19 Dec 2026, 11:45–12:30 IST. This pass reviewed the working tree while a fix agent was still changing it (`ui/precheck.js`, `ui/styles.css`, `crates/testmate-desktop/src/probes.rs`, `crates/testmate-core/src/precheck.rs`, `crates/testmate-desktop/src/commands/mod.rs`). It used the mock UI on port 4501, forced Mac and Windows platforms, and a real-backend-shaped report that includes the new `secondaryFix` "Choose folder…". Script: `/private/tmp/claude-501/s/013641708248/scratchpad/review/p2f01.js`.

Tests run on this tree:
- `precheck.spec.js` + `precheck-f01.spec.js`: 27/27 pass.
- `cargo test -p testmate-core precheck`: 8/8 pass.
- `cargo test -p testmate-desktop probes`: 9/9 pass.

What pass 2 tried beyond pass 1:
- a denied folder with Choose folder… (cancel, then pick);
- a long Tamil + Arabic + emoji path at 720 px;
- Tab order on the all-set card;
- the accessibility tree;
- zoom 200% (460 × 340 CSS px, Windows);
- forced colours (dark);
- reduced motion;
- a double click on a fix;
- Check again while a fix is running;
- a re-check that fails after "all set".

What held up:
- Long and right-to-left paths wrap inside the row, with no sideways scroll (`unicode-bidi: isolate`, pass2-04).
- Zoom 200% has no horizontal overflow (pass2-06).
- In forced colours, the chips stay readable as text and the focus ring is visible (pass2-07).
- Reduced motion turns off the tick animation.
- A double click on a fix sends one `precheck_fix`.
- First focus lands on the `h1`.

### Verification of pass 1

Status = state in the current working tree.

| ID | Verdict | Status now | Evidence |
| --- | --- | --- | --- |
| P1 | Confirmed (H) | Fixed | `probes.rs` `folder_status` creates the folder and then test-writes it. Test `a_missing_results_folder_is_created_and_passes` |
| P2 | Confirmed (H) | Fixed | `Context::new` reads `output_root()`. Test `the_folder_set_in_settings_is_checked` |
| P3 | Confirmed (H) | Fixed | `hotkeys_status` probes the configured keys and start-up `conflicts`. UI "Change keys" opens Settings → Capture, and Back returns (UI test) |
| P4 | Confirmed, but **overrated** H→M | Fixed | Advice line on the all-set card (`pc-advice`). It is a warning only; nothing is blocked or lost |
| P5 | Confirmed (H) | Fixed | `.fixerr` `role=alert` on the row. The button becomes **Retry** (UI test, AC-M14.N1) |
| P6 | Confirmed | **Partly fixed** | `HELP_BASE` is now the public releases repo. `free-disk-space` maps to the generic `#help-and-feedback`, not disk help. Neither anchor can be checked from this repo (the README lives in the releases repo) |
| P7 | Confirmed | Fixed | `--on-accent: #15171b` in dark (UI test ≥ 4.5:1) |
| P8 | Confirmed | Fixed | The fix now answers only "Opened System Settings."; the row detail carries the steps |
| P9 | Confirmed | Fixed | 720 px shows Required (pass2-03) |
| P10 | Confirmed | **Partly fixed** | `app_state` probes only the Required rows (`required_ready`). But **Let's go** calls `goHomeScreen`, which runs `app_state` again: one more folder write and OS/screen probe straight after a full report |
| P11 | Confirmed | Fixed | Create folder, Get Chrome, Change keys, Register, Set up extension |
| P12 | Confirmed | Fixed | `os_label_for` gives "macOS 15.2 · Apple silicon" |
| P13 | Confirmed | Fixed | The note stays until the next action (UI test, 6 s) |
| P14 | Confirmed | Fixed | Amber "Low" chip for Recommended rows |
| P15 | Confirmed | Fixed | The mock has 10 rows per platform (UI test P15) |
| P16 | Confirmed (L) | Open (Later) | `install_latest` unchanged |
| P17 | Confirmed (M) | Open (Later) | Same code: single-quoted path, fixed temp name, no timeout. It fails closed (refuses to install), so it is not a security hole, but a user called O'Brien cannot install |
| P18 | Confirmed (H) | Fixed, with a gap | Choose folder… works; Cancel is silent (pass2-01/02). Gap: see N1 |
| P19 | Confirmed | Open (Later) | – |
| P20 | Confirmed | **Still open** | White ✓ on dark `--ok #5bd18a` is still about 1.9:1 (`styles.css` `.pc-check`) |
| P21 | Confirmed | Open (Later) | – |
| P22 | Confirmed | Owner | – |
| P23 | Confirmed | **Still open** | `docs/PRD.md` AC-M14.1 and the M14 intro still say "Help → Run pre-check" |
| P24 | Confirmed | Fixed for the simple path | `restoreFocus` (UI tests). Edge cases: see N4 |

Counts: 24 checked. 23 confirmed, 0 wrong, 1 re-rated (P4 overrated, H→M). Of the confirmed items, 3 are only partly fixed or still open although tagged Fix now (P6, P20 Later-tagged, P23), and P10 is partly fixed.

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| N1 | When the folder row fails, the primary button is still **Create folder** (pass2-01/03/06). The probe has already tried `create_dir_all` and failed, so Create folder always fails again with the same error. The useful action, Choose folder…, is the quiet second button | New tester, UI, QA | M | S | When `outputFolderWritable` fails, make **Choose folder…** the primary button and drop Create folder (or keep it only as Retry after a transient error) | Fix now |
| N2 | Tab order differs from what the screen shows on the all-set card. CSS `order` shows Let's go and Check again *above* Show details and the rows, but the DOM order is toggle → rows → footer. With details open, Tab goes Show details → row buttons (y 859) → back up to Check again / Let's go (y 350). This fails WCAG 2.4.3 / 1.3.2 | UI (a11y), keyboard user | M | S | Move the nodes in the DOM for the all-set layout (footer after the head), not with CSS `order` | Fix now |
| N3 | A re-check that fails after "all set" leaves a contradiction: the green "You're all set to capture" card stays, **Let's go** is disabled, and a raw error ("The pre-check could not run: probe thread panicked") appears below it (pass2-08). `runPrecheck`'s catch never re-renders | New tester, QA | M | S | On failure, keep the last good report active (Let's go enabled, if it was ready) and show a plain "Couldn't check again. Try again." with Retry. Never show internal panic text | Fix now |
| N4 | **Check again**, the other fix buttons and Let's go stay enabled while a fix is running. Clicking Check again during a slow fix starts a second, overlapping `precheck_run` (3 runs seen). There is no sequence guard, so an older report can render last. That run also uses `focusId`, so after the fix's own re-render focus falls to `<body>`. After **Choose folder…**, focus goes back to the *main* button, not the one pressed | QA, keyboard user | M | S | Keep a pending flag: disable Check again, Let's go and the other fix buttons while a fix runs. Number the runs and drop stale results. Restore focus to the pressed button (`fix-main` or `fix-second`) | Fix now |
| N5 | A custom output folder on an unplugged drive or a missing network share reads as "…cannot be created: Permission denied (os error 13)" (macOS `/Volumes` is root-owned) or "path not found" (Windows), and it blocks Start. The probe also runs in `app_state` at every launch with no timeout, so a stale SMB/NFS mount can stall start-up before any screen shows | Senior tester, IT admin | M | S (message) / M (timeout) | When the nearest existing ancestor is `/Volumes` or a drive root that is missing, say "The drive for <path> is not connected. Connect it or Choose folder…". Later: run the folder probe with a time limit | Fix now (message) / Later (timeout) |
| N6 | The probe creates the results folder with `create_dir_all` (mode 0755). The PRD (Security → Data at rest) says output folders are created owner-only (0700). Exports already do the same (`session.rs` export root), so this is not new behaviour, but the pre-check now creates the folder on every first launch | Eng (security) | L | S | Create the root with `DirBuilder` mode 0700 on Unix in both places, or relax the PRD wording to the per-run folders | Later |

Pass 2 found 5 new Medium items (N1–N5) and no new High.

### Updated top 5

1. **N1**: Choose folder… is the primary action when the folder fails. Today the main button always fails again.
2. **N3**: a failed re-check must not leave a disabled Let's go under "You're all set". Drop the raw panic text.
3. **N2**: fix the Tab order on the all-set card (WCAG 2.4.3).
4. **N4**: block overlapping runs and fixes, and drop stale reports.
5. **P6 / P23**: finish the help targets (a real disk-space anchor) and the PRD "Help → Run pre-check" wording.

### Docs impact for the new Fix-now items

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan |
| --- | --- | --- | --- | --- | --- |
| N1 | §2 Results folder row: "Choose folder…" is the button when it cannot be written | M14 table "Creates the folder, or asks for another one" (now literal) | Changed | – | Test: denied folder → primary is Choose folder… |
| N2 | – | – | Fixed (accessibility) | – | Keyboard test: Tab order on the all-set card matches the visual order |
| N3 | §12 Troubleshooting: "Couldn't check again" | – | Fixed | – | Test: second `precheck_run` rejects → Let's go state kept, no raw text |
| N4 | – | – | Fixed | – | Tests: Check again disabled during a fix; stale run ignored; focus back on the pressed button |
| N5 | §12 Troubleshooting: output folder on an external or network drive | M14 table Results folder: "drive not connected" message | Fixed | – | Backend test: missing-volume path gives the drive message |

### Final ranked Fix-now list (for the fixers)

Pass 2 is the final review pass (owner, 19 Dec), so this list replaces the Fix-now tags above. Items already fixed in the working tree are left out.

| Rank | ID | Item | Impact | Effort |
| --- | --- | --- | --- | --- |
| 1 | N1 | Folder failing: Choose folder… is primary; drop the futile Create folder | M | S |
| 2 | N3 | A failed re-check keeps the last good state; plain message plus Retry | M | S |
| 3 | N2 | All-set card: DOM order = visual order (no CSS `order` for focusable items) | M | S |
| 4 | N4 | One action at a time: disable the other actions during a fix, sequence guard on runs, focus to the pressed button | M | S |
| 5 | N5 | "Drive not connected" message for a missing volume or share | M | S |
| 6 | P6 | Real help anchors (disk space has its own section); check them on the releases README | M | S |
| 7 | P10 | Let's go reuses the last report instead of calling `app_state` again | L | S |
| 8 | P20 | Dark ✓ icon contrast (dark tick on `--ok`, or a darker fill) | L | S |
| 9 | P23 | PRD wording: "Help → Run pre-check" → Home → Run the pre-check / Settings → About | L | S |

Still Later: P16, P17, P19, P21, N5 timeout, N6. Owner: P22.

New screenshots (8 PNG, 500 KB), all in `F01/`:

| File | Shows |
| --- | --- |
| `pass2-01-folder-choose-mac-920.png` | Denied folder: Create folder + Choose folder… |
| `pass2-02-folder-picked-allset-mac.png` | After Choose folder…: all set, note kept |
| `pass2-03-folder-choose-720.png` | The same at 720 px |
| `pass2-04-long-nonlatin-path-720.png` | Tamil/Arabic/emoji long path |
| `pass2-05-allset-details-taborder.png` | All set with details open (Tab order, N2) |
| `pass2-06-zoom200-win-blocked.png` | Windows blocked state at 200% zoom |
| `pass2-07-forced-colors-dark.png` | Forced colours, dark |
| `pass2-08-recheck-fails-allset.png` | N3 contradiction |

## Fix status (fix batch, 19 Dec 2026)

Every Fix-now item from pass 1 and the pass 2 final list. Tests are listed in `docs/dev/test-plan.md` → "F01 pre-check review fixes".

| ID | Status | Why / how |
| --- | --- | --- |
| P1 | Fixed | `folder_status` creates a missing folder, then test-writes it. A new Mac now only needs Screen Recording |
| P2 | Fixed | `Context::new` checks `Engine::output_root()`; disk space reads the same folder's drive |
| P3 | Fixed | `hotkeys_status` probes the configured keys plus start-up conflicts. **Change keys** opens Settings → Capture (Hotkeys); Back returns to the pre-check |
| P4 | Fixed | Amber "⚠ N thing(s) to look at: …" line on the all-set card; click opens the details (owner decision: show, don't block) |
| P5 | Fixed | Error on the row (`role=alert`), button becomes **Retry** (AC-M14.N1) |
| P6 | Fixed | OS row: **How to fix** → public releases page `#download` (lists supported systems). Low disk: **Free up space** opens the OS storage settings, so no help article is needed. Nothing was published to the releases repo |
| P7 | Fixed | `--on-accent` token: dark text on the dark accent, 5.83:1 |
| P8 | Fixed | Fix answers "Opened System Settings."; the row detail has the steps |
| P9 | Fixed | Under 760 px the need label shares the chip line instead of hiding |
| P10 | Fixed | `app_state` probes Required rows only (`required_ready`); **Let's go** reuses the start-up state, no second `app_state` |
| P11 | Fixed | Choose folder…, Change keys, Free up space, Get Chrome, Register, Set up extension, How to fix |
| P12 | Fixed | `os_label_for`: "macOS 15.2 · Apple silicon", "Windows 11 (build 22631) · 64-bit"; the OS row uses the same name |
| P13 | Fixed | Note kept until the next fix or Check again |
| P14 | Fixed | Recommended rows amber ("Low" for disk); card text "Capture is ready on this computer" when something is off |
| P15 | Fixed | Mock builds the real 10-row report per platform (`platform: 'win'`), real action names, plus `precheckStatus`, `precheckFixError`, `precheckRunFailAfter`, delays |
| P18 | Fixed | **Choose folder…** (folder picker → saves `outputDir` → re-check); Cancel is silent |
| P20 | Fixed | `--on-ok` token: dark tick on the dark green fill |
| P22 | Owner: done | Built flow kept; PRD SCR-08 now describes it |
| P23 | Fixed | PRD says Home → Run the pre-check / Settings → About |
| P24 | Fixed | Focus returns to the same row's button (the one pressed), else the next one, else Let's go |
| N1 | Fixed | A failing folder row has one button, **Choose folder…** (primary); the futile Create folder is gone |
| N2 | Fixed | The footer moves in the DOM on the all-set card; CSS `order` removed, so Tab = screen order |
| N3 | Fixed | A failed or empty re-check keeps the last good report and shows "Couldn’t check again. Try Check again."; no internal text |
| N4 | Fixed | One action at a time (others disabled, pressed button `aria-busy`, keeps focus); runs are numbered and stale ones dropped |
| N5 | Fixed (message) | Missing `/Volumes/<drive>` or missing drive/share root: "The drive for … is not connected. Connect it, or choose another folder." The probe time limit stays Later |
| N6 | Fixed | `storage::create_private_dir_all` (0700 on Unix) for the pre-check and the export root |
| P16, P17, P19, P21 | Skipped (Later) | Tagged Later by both passes |

After-fix media in `F01/`: `after-A01…A10-*.png` (new Mac, dark, advice line, details, offline Retry, Choose folder, folder chosen, OS too old, 720 px, restart pending) and clips `after-precheck-fix-path.mp4/.gif` (12 s) and `after-precheck-happy-path.mp4/.gif` (8 s). The guide's `precheck.png` and `guide/videos/precheck-fix-path.*` were retaken with the same recipe (script: `/private/tmp/claude-501/s/013641708248/scratchpad/f01fix/shots.js`, port 4471).

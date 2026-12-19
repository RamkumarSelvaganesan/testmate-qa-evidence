# F21 review: Screenshot protection ("Hide Testmate from screenshots and screen sharing")

**Feature:** the `captureProtection` setting (Settings → Capture), **on by default** (owner decision, final; not re-opened here). It is user-only: a team `testmate.yml` or a `--config` file can't change it. While it is on, every Testmate window stays on the tester's screen but is left out of screenshots, screen shares and recordings (macOS `NSWindow.sharingType = .none`, Windows `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, through Tauri `set_content_protected`). While it is off, the bar is hidden for a moment at each Testmate capture, and system screenshots and shares show the app. PRD: Settings tabs → "Capture and hotkeys"; user-only keys (PRD "User-only keys"); ipc-contract `captureProtection`.

**Reviewed:** 19 Dec 2026. Mock UI in Chrome through Playwright on port 4526 (capture script: scratchpad `review/f21.js`). I read these paths:
- `ui/index.html` (`#pane-capture`) and `ui/settings.js` (`save`, `showSaveError`, `saved`);
- `crates/testmate-desktop/src/commands/capture.rs`: `keep_out`, `protect_cached`, `protect_main`, `apply_protection`, `hide_main`, `show_main`;
- `crates/testmate-desktop/src/main.rs` (setup);
- `crates/testmate-desktop/src/prefs.rs`: `protect`, `settings_set`, `settings_reset`;
- `crates/testmate-desktop/src/config.rs`: `USER_ONLY`, `user_only_label`;
- `crates/testmate-desktop/src/commands/region.rs`: `open_overlay`;
- `crates/testmate-desktop/tauri.conf.json`;
- the upstream crates: `tauri-2.13.1/src/app.rs` (setup order), `tao-0.38.0` (macOS and Windows `set_content_protection`) and `xcap-0.10.1` (macOS capture = `CGWindowListCreateImage`).

The mock can't show real protection: the two clips are an honest *illustration* (labelled as such) plus the real Settings flow. Every real-screen check is listed as an owner hands-on item.

**Why it matters:** this setting keeps the bar out of every piece of evidence and keeps Testmate out of the tester's calls. If it fails silently, every report carries the tool's own UI, or an "invisible" app turns up in a customer-facing share. If it works but the tester doesn't know about it, they lose time in a triage call asking "why can't you see my bar?".

## Video

![Illustration (not a real capture): with the setting on, the bar is on your screen but not in the screenshot or share; with it off, the share shows the bar and the bar hides only at each Capture](F21/F21-what-viewers-see.gif)

[Watch the full video (MP4)](F21/F21-what-viewers-see.mp4) · Settings: [untick, ✓ Saved, Back, reopen, tick again (MP4)](F21/F21-setting.mp4) ([GIF](F21/F21-setting.gif))

<video controls width="800" src="F21/F21-what-viewers-see.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Default: ticked with its "On by default" hint (Mac light / dark, Windows light / dark; same on both) | [01-on-default-mac-light](F21/01-on-default-mac-light.png), [01-…-mac-dark](F21/01-on-default-mac-dark.png), [01-…-win-light](F21/01-on-default-win-light.png), [01-…-win-dark](F21/01-on-default-win-dark.png) |
| Unticked: "✓ Saved" is shown at the top of Settings, scrolled out of view (light / dark) | [02-off-saved-light](F21/02-off-saved-light.png), [02-…-dark](F21/02-off-saved-dark.png) |
| Settings reopened: still off | [03-off-reopened-light](F21/03-off-reopened-light.png), [03-…-dark](F21/03-off-reopened-dark.png) |
| Home while protection is off: no cue anywhere | [04-home-while-off-light](F21/04-home-while-off-light.png) |
| Keyboard: Tab from Which screen lands on the box, focus ring shown (light / dark) | [05-focus-ring-light](F21/05-focus-ring-light.png), [05-…-dark](F21/05-focus-ring-dark.png) |
| Save fails (disk full): the box shows **off** while the backend is still **on** | [06-save-refused-light](F21/06-save-refused-light.png), [06b-save-refused-top-light](F21/06b-save-refused-top-light.png) |
| `--config` tried `captureProtection`: the notice says "Hide Testmate from screenshots", a shorter label than Settings uses (light / dark) | [07-cli-user-only-notice-light](F21/07-cli-user-only-notice-light.png), [07-…-dark](F21/07-cli-user-only-notice-dark.png) |
| 200% zoom (460×360): wraps, no sideways scroll | [08-zoom-200-light](F21/08-zoom-200-light.png) |
| Windows High Contrast (forced colours) | [09-forced-colors](F21/09-forced-colors.png) |
| Bar ⋯ menu during a run: Retry, Region, Review, Stop; no way to show Testmate in a share | [10-bar-more-menu-mac-light](F21/10-bar-more-menu-mac-light.png) |
| Illustration: on / off | [11-illustration-on](F21/11-illustration-on.png), [12-illustration-off](F21/12-illustration-off.png) |

## When protection is applied (code trace)

| Window | How it gets protection | Gap |
| --- | --- | --- |
| Main window (Home, Settings, Review, **the bar**, Fail panel, every in-app dialog and toast: they are all views in this one webview) | `main.rs` setup → `apply_protection(on)`. Settings change → `prefs::protect`. Each capture → `hide_main` (cached, so there's no call and no 50 ms wait when it is already on) | **Not before first paint.** Tauri builds the config window, visible, in `app.rs::setup` *before* the user `setup` closure runs (`tauri-2.13.1/src/app.rs:2932-2939`). Testmate then loads prefs, starts the engine, the browser bridge, hotkeys and the Jira loop, and only after that protects the window. On Windows the DWM can show it unprotected for that time (a few to tens of ms). `tauri.conf.json` has no `"contentProtected": true` |
| Region overlay (`region-*`, one per display) | None: `open_overlay` builds it without `.content_protected`. The comment says "screen sharing (demos) shows it", which predates the setting | With the setting on, the overlay (a frozen copy of the whole screen plus the selection box) **is visible in screen shares**. It does pick up protection if Settings changes while it is open (`apply_protection` walks all windows), so it behaves differently depending on timing. ipc-contract says "every Testmate window is left out of all captures" |
| OS file and folder pickers (`blocking_pick_file`, `pick_folder`) | Owned by the OS, so they can't be protected | Shown in shares. A known limit for the docs, not a bug |
| Testmate's own captures | Protected windows are left out by `CGWindowListCreateImage` (xcap, macOS) and by GDI/WGC (Windows) | Fine on supported OSes. **Windows 10 1903/1909** pass the pre-check (`MIN_WINDOWS_BUILD = 18362`), but `WDA_EXCLUDEFROMCAPTURE` needs build 19041 (2004). tao ignores the failed call (`let _ = SetWindowDisplayAffinity`), so `keep_out` picks Protect, skips hiding, and **the bar can land in every evidence image** |

Mac vs Windows: tao sets `NSWindowSharingType::None` / `ReadOnly` on macOS and `WDA_EXCLUDEFROMCAPTURE` / `WDA_NONE` on Windows. Neither reports failure, and Tauri's `set_content_protected` is a message to the event loop, so `is_ok()` only means "sent". The 50 ms settle covers that delay.

## Persona findings

**Product owner (PM, team lead).**
- *Works:* the default matches the owner decision. The guide covers it in three places (Settings → Capture, Troubleshooting, FAQ) plus a Known limits line. User-only is enforced and tested (`config.rs` ★ test).
- *Problems:* the promise "left out of your screen shares" is broken for the region overlay (code trace) and on Win10 1903/1909. Nothing in the app shows the state, so a tester in a triage call has to know the guide ([04](F21/04-home-while-off-light.png), [10](F21/10-bar-more-menu-mac-light.png)).
- *Value ideas:* a one-tap "Show Testmate in screen shares" toggle in the bar ⋯ menu that stays on until the run ends (owner decision). Also a line about it on the first launch.

**UI designer (visual, UX writer, accessibility).**
- *Works:* real `<label>` plus `aria-describedby` on the hint. Hint contrast is 6.27:1 (light) and 6.84:1 (dark), so it passes AA. The focus ring is visible ([05](F21/05-focus-ring-dark.png)). 200% zoom wraps cleanly ([08](F21/08-zoom-200-light.png)). Forced colours keep the box and label ([09](F21/09-forced-colors.png)).
- *Problems:*
  - The confirmation "✓ Saved" sits in the Settings header. When the box is in view, that header is 83 px above the viewport, so the tester gets no visible confirmation for a privacy toggle ([02](F21/02-off-saved-light.png); generic, see F20).
  - The hint starts at the checkbox edge, not under the label text, and the gap below it is as large as the gap to the next option, so it reads as a separate item ([01](F21/01-on-default-mac-light.png); same pattern as "Move to the next step").
  - The `--config` notice calls it "Hide Testmate from screenshots" while Settings says "…and screen sharing" ([07](F21/07-cli-user-only-notice-light.png)).
  - The hint always starts "On by default:", which is fine, but it never says what *off* still does for evidence ("the bar hides for a moment at each Capture"); only the guide says that.

**Engineer (frontend, backend, performance, security).**
- *Works:*
  - `protect_cached` makes the usual capture free: no window call and no 50 ms wait.
  - The setting is read at each capture, so a change applies at once.
  - Reset sets it back to on (safe direction).
  - The Off flow sets protection only around Testmate's own capture and clears it in `show_main`.
- *Problems:*
  - Not protected before first paint (code trace).
  - The overlay is unprotected.
  - The Win10 < 2004 fallback is missing.
  - The UI doesn't revert the box when `settings_set` fails ([06](F21/06-save-refused-light.png): box off, backend on). In the opposite direction it shows "on" while the app is visible in shares.
  - `protect_cached` does load → set → store without a lock: a settings change racing a capture in Hide mode can leave the cache saying "on" while the window is off. That needs a capture during Settings, which the UI makes unlikely (L).
  - PRD "Key technical choices" says macOS capture is ScreenCaptureKit with a content filter, but the code uses xcap `CGWindowListCreateImage` plus `sharingType`. If xcap moves to SCK, own-window exclusion relies on `sharingType`, which SCK may not honour (see the owner checks).
- *Performance:* On costs about 0 ms per capture after the first (one 50 ms settle on the first). Off costs ≥150 ms plus up to 500 ms of hide polling per capture, and the bar flickers. In the mock, the toggle saves in about 35 ms with one `settings_set`.

**QA (functional, exploratory, basics).**
- *Works:*
  - On by default on both platforms (all four `checkedByDefault` true).
  - Off persists across reopening Settings.
  - Space toggles the box, and Tab order is right (Which screen → box).
  - `--config` false is ignored and gets the `cliUserOnly` notice.
- *Problems (basics):*
  - The UI can show a state the backend doesn't have ([06](F21/06-save-refused-light.png)).
  - test-plan.md has **no rows** for captureProtection (default, user-only, overlay, first paint, fallback, Off flicker). Only the `keep_out` and `protect_cached` unit tests exist.
  - The mock ignores the setting completely (it can't simulate it), so no UI test proves Off → hide flow.

**Real users.**
- *New tester, day one:* never sees the setting. When they first share their screen to ask for help, Testmate is "gone". The FAQ answers it, but only if they look.
- *Senior tester in a bug triage call:* must stop the run, go Home, open Settings, untick, go back and resume. There's no in-run route ([10](F21/10-bar-more-menu-mac-light.png)).
- *QA lead demoing to a team:* the region overlay shows in the share even with protection on (inconsistent). They also have to remember to turn protection back on afterwards; nothing reminds them.
- *IT admin:* can't enforce "always on" through `testmate.yml`, because user-only blocks both directions. Allowing `true` but never `false` would let an admin lock it on (owner decision).
- *Auditor:* evidence images never contain the tool, in either mode. Good. Nothing in the report needs to record the mode.

## Ranked list

| Id | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F21-1 | Windows 10 1903/1909 pass the pre-check, but `WDA_EXCLUDEFROMCAPTURE` needs build 19041; tao drops the error, so with protection on the bar is never hidden and can appear in **every evidence image** | Eng, QA, Auditor | H | S | `keep_out` → `Hide` when the Windows build is < 19041 (probes already read the build), or raise `MIN_WINDOWS_BUILD` to 19041 to match PRD "Windows 10 22H2 / 11". Add a unit test on the build switch | Fix now |
| F21-2 | Region overlay never protected: visible in screen shares while "Hide Testmate from … screen sharing" is on; protected only if Settings changes while it is open | PO, QA lead, Eng | M | S | `open_overlay`: `.content_protected(setting)` on the builder (displays are frozen first, so capture is unaffected); fix the stale comment | Fix now |
| F21-3 | Main window not protected before first paint (built visible from config before `setup` protects it) | Eng | M | S | `"contentProtected": true` on the `main` window in `tauri.conf.json` (fail-safe, matches the default); setup still clears it when the user turned it off | Fix now |
| F21-4 | Failed `settings_set` leaves the box showing the new state while the backend keeps the old one ([06](F21/06-save-refused-light.png)) | QA, Eng, Designer | M | S | `save()` catch: `render()` from the last good `settings` so the control reverts (all settings benefit) | Fix now |
| F21-5 | `--config` notice label "Hide Testmate from screenshots" ≠ Settings label | Designer | L | S | `config::user_only_label("captureProtection")` → "Hide Testmate from screenshots and screen sharing"; mock and guide line updated | Fix now |
| F21-6 | No test-plan coverage for the feature | QA | M | S | Add rows: default on (R ★), `--config`/project false ignored (R ★), overlay protected when on (R), first paint (M), Win build fallback (R ★), Off flow hides the bar (M), real-share matrix (M, owner) | Fix now |
| F21-7 | "✓ Saved" out of view when the box is scrolled into view ([02](F21/02-off-saved-light.png)) | Designer | M | S | Shared with F20: sticky Settings header or an inline "Saved" next to the changed control | Fix now (with F20) |
| F21-8 | PRD says macOS capture uses ScreenCaptureKit + content filter; the code uses xcap `CGWindowListCreateImage` + `sharingType` | Eng, PO | L | S | PRD "Key technical choices" and SP-01: say what is built now and note that a move to SCK must keep own windows out through the content filter | Fix now (docs) |
| F21-9 | No in-run way to show Testmate in a share, and no cue that it is hidden | PO, senior tester, QA lead | M | M | Bar ⋯ menu item "Show in screen shares" (session-only, reverts at run end) plus a small "Hidden from shares" hint in ⋯ | Owner decision |
| F21-10 | Admin can't force protection on for a team | IT admin | L | S | Allow `captureProtection: true` from a trusted project / `--config`, never `false` | Owner decision |
| F21-11 | Hint/label layout: hint not indented under the label and spaced like a separate item ([01](F21/01-on-default-mac-light.png)) | Designer | L | S | `.check + .hint` margin-left 24 px, top margin −6 px, across Settings | Later |
| F21-12 | OS file and folder pickers are visible in shares | PO | L | – | Not fixable (OS windows): add to the guide Known limits | Later (docs) |
| F21-13 | `protect_cached` check-then-set is not atomic across the capture and settings threads | Eng | L | S | `compare_exchange` or a small mutex around set + store | Later |

### Owner hands-on checks (real screens; can't be done in the mock)

1. **Zoom, Microsoft Teams and Google Meet** full-screen share, and window share of the app under test, on macOS and Windows: the bar must be absent with the setting on and present with it off.
2. **QuickTime screen recording** and **⌘⇧4 / ⌘⇧5** (macOS); **Snipping Tool / Win+Shift+S** and **Xbox Game Bar** recording (Windows).
3. **macOS 15+ ScreenCaptureKit:** other apps (Electron `setContentProtection`) report that SCK-based capture on macOS 15 and later may ignore `NSWindowSharingType.none`. Check whether Zoom, Teams, Meet in Chrome and QuickTime (all SCK on 15+) still show the bar. If they do, update the guide's Known limits and the hint text.
4. **Windows 10 22H2 vs Windows 11 23H2/24H2:** `WDA_EXCLUDEFROMCAPTURE` should leave the bar out (not a black box). Also check RDP and Citrix sessions.
5. **First launch with a share running** (Windows): does the main window flash into the share before setup? This confirms F21-3.
6. **Region overlay during a share** with the setting on (confirms F21-2), on two displays with mixed scaling.
7. **Testmate's own capture** with protection on, on each OS: the evidence image has no bar and no black box where the bar is.

## Metrics

| Metric | Value |
| --- | --- |
| Screenshots | 20 (4 platform/theme defaults, off, reopened, Home, focus ×2, save error ×2, notice ×2, zoom, forced colours, bar menu, illustration ×2) |
| Videos | 2: `F21-setting` 13.7 s (MP4 136 KB, GIF 1.57 MB), `F21-what-viewers-see` 11.8 s (MP4 89 KB, GIF 1.20 MB) |
| Home → Settings → Capture pane | 55–124 ms (mock) |
| Toggle → "✓ Saved" | 35 ms, 1 × `settings_set` (mock) |
| "✓ Saved" position when the box is in view | 83 px above the viewport (box at y = 247) |
| Hint contrast | 6.27:1 light (#5b6070 on #fff), 6.84:1 dark (#a3a9b6 on #1e2127) |
| Capture overhead, protection on | 0 ms after the first capture (cache); first capture +50 ms settle |
| Capture overhead, protection off | ≥150 ms + up to 500 ms hide polling, plus a visible bar flicker (`hide_main`) |
| Windows with protection | main window: yes (after setup); region overlay: no; OS pickers: can't be protected |

## Docs impact

| Fix-now item | Docs to change when fixed |
| --- | --- |
| F21-1 Windows build fallback | USER-GUIDE §2 pre-check (if the OS floor changes) and §12 Known limits (old Windows 10 hides the bar instead); PRD pre-check OS row (line ~712 "Windows 10 1903+" vs platforms "22H2") and EC table if a new EC is added; CHANGELOG; test-plan (new ★ row); ipc-contract `captureProtection` line (fallback) |
| F21-2 Overlay protected | USER-GUIDE §4 "What gets captured" / region note and §11 Capture paragraph ("the region overlay is hidden too"); ipc-contract `captureProtection` ("every Testmate window" becomes true); CHANGELOG; test-plan row; region.rs comment |
| F21-3 First paint | CHANGELOG; test-plan manual row; ipc-contract (applied at window creation) |
| F21-4 Revert on failed save | CHANGELOG; test-plan row (Settings save failure reverts the control); USER-GUIDE §11 only if the error wording changes |
| F21-5 Notice label | USER-GUIDE §11 "Team settings file" table row quoting "…Hide Testmate from screenshots, Fixed region…"; ipc-contract (if labels are listed); `ui-tests` mock `cliUserOnly` sample; CHANGELOG |
| F21-6 Test plan | docs/dev/test-plan.md (new F21 section) |
| F21-7 Saved cue (with F20) | USER-GUIDE §11 intro ("Changes save as you go", where Saved shows); CHANGELOG |
| F21-8 PRD capture tech | PRD "Key technical choices: Capture on macOS" and SP-01 row |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass (owner rule: 2 passes). Mock UI in Chrome through Playwright on port 4532 (scratchpad `review/p2f21.js`, `review/p2f21b.js`; results in `review/p2f21.json`). I re-read the code before the pass-1 doc:
- `crates/testmate-desktop/src/commands/capture.rs` (`keep_out`, `protect_cached`, `apply_protection`, `hide_main`, `show_main`, `HidingCapturer`, `do_capture`);
- `commands/region.rs` (`fixed_region_capture`, `region_capture`, `open_overlay`);
- `main.rs` setup, `prefs.rs` (`protect`, `update_user`, `settings_set`, `settings_reset`), `config.rs` `USER_ONLY`, `probes.rs` `os_version`, `hotkeys.rs:620-630`;
- `tauri.conf.json`, `ui/settings.js` `save`;
- upstream: `tauri-2.13.1/src/app.rs:2928-2939`, `tauri-utils-2.11.1` config `content_protected` (default false), `tao-0.38.0` `set_content_protection` (macOS + Windows) and Windows `window_state.rs:461-464`, `xcap-0.10.1` Windows monitor capture (DXGI / WGC);
- `docs/dev/spec-mcp.md` (FD-16, FD-17, lines 290-300, 660-680, 1015-1030), PRD Appendix D (EC-4.04, EC-4.14).

No fix agent has marked an F21 item Fixed yet (the working tree still has no `content_protected` in `region.rs`, no `contentProtected` in `tauri.conf.json`, and `save()` still has no revert), so there were no fixes to re-check.

### Every window and when it is protected (re-traced)

| Surface | Created | Protection | Pass 2 note |
| --- | --- | --- | --- |
| `main` (Home, Settings, Review, bar, Fail panel, every dialog, toast and agent prompt: all views in one webview) | `tauri.conf.json` `app.windows[0]`, built by Tauri `setup()` **before** the user setup closure | `main.rs:179-183` after prefs, engine, browser bridge, hotkeys and Jira loop; `prefs::protect` after `settings_set` / `settings_reset`; `hide_main` / `show_main` around each capture | Same as pass 1 (F21-3). `update_user` (fixed-region save) doesn't re-apply, which is fine today |
| `region-N` overlays | `region.rs:296` `open_overlay`, hidden, shown by `region_ready` | None at build; only if `apply_protection` runs while open | Same as pass 1 (F21-2). Stale comment at `region.rs:312-313` |
| OS file / folder pickers | `run.rs:26`, `settings.rs:11`, `verify.rs:132`, `probes.rs:199` | Can't be protected | Same as pass 1 (F21-12) |
| MCP marker overlay (planned) | spec-mcp FD-16, "made once at allow-on with the `commands/region.rs:162` builder" (line now 296) | Always protected (planned) | Fine. Stale line reference |
| MCP consent prompt (planned) | A bar row or a modal **inside `main`** | Follows `main` | No new window, so no new unprotected surface |
| MCP agent capture with protection off (planned) | FD-17 | `set_content_protected(true)` → shot → `false`, "never hides" | **New gap, P2-1** |

**Does the capture path rely on protection to keep the bar out?** Yes, completely, when the setting is on: `keep_out(true)` = `Protect`, and `hide_main` returns without hiding (`capture.rs:70-77`). This holds for full screen (`HidingCapturer`), Same region (`fixed_region_capture`) and drawn region (`region_capture`, whose frozen frame is also what the overlay shows). When the setting is **off**, the bar *is* hidden: `protect_main(true)` + `w.hide()` + up to 500 ms polling + 150 ms (`capture.rs:80-93`), and `show_main` clears protection again. Off mode is belt and braces; On mode has no fallback. So if protection silently fails (Windows < 19041 today; macOS if capture moves to ScreenCaptureKit and SCK ignores `sharingType`), the bar is in every image, and EC-4.04 ("Region drawn over the bar: bar excluded anyway") breaks too, because the frozen frame already has the bar in it.

### Verification of pass 1

| Id | Verdict | Evidence |
| --- | --- | --- |
| F21-1 Win 1903/1909 | **Confirmed** (H). The PO chose the hide fallback, not a higher OS floor | `precheck.rs:121` = 18362; `probes.rs:422` uses it; `tao windows/window.rs:1068-1078` `let _ = SetWindowDisplayAffinity(..)`; Tauri `set_content_protected` returns `Ok` once the message is sent, so `protect_cached` stores "on". Also breaks EC-4.04. The fallback needs P2-3 and P2-4 to be complete |
| F21-2 Overlay unprotected | **Confirmed** | `region.rs:296-315`: no `.content_protected(..)`; `apply_protection` covers it only if Settings changes while it is open |
| F21-3 First paint | **Confirmed** | `tauri app.rs:2932-2934` builds config windows before `(setup)(app)`; `tauri.conf.json` has no `contentProtected` (default `false`, `tauri-utils config.rs:2834`) |
| F21-4 Failed save leaves the wrong state | **Confirmed**, and a bit worse than stated | `settings.js:473-475` catch has no `render()`. Probe: after the failed save, the UI shows off while the backend is on; switching tabs and back **still** shows off ([pass2-01](F21/pass2-01-save-failed-box-off-backend-on.png)). A tester who clicks again to "retry" sends `true`, the opposite of what they meant (`__SETS__` = false, true) |
| F21-5 Notice label | **Confirmed** | `config.rs:82`; Windows dark probe shows "…personal settings: Hide Testmate from screenshots." |
| F21-6 No test-plan rows | **Confirmed**, and Appendix D has none either (see P2-5) | `grep -i protect docs/dev/test-plan.md` finds only unrelated rows (xlsx password, DRM black image) |
| F21-7 Saved cue out of view | **Confirmed** by code (`saved()` writes `#settings-saved` in the header); position not re-measured | Shared with F20 |
| F21-8 PRD says SCK | **Confirmed** | PRD:1106, 1186, 1271 vs `Cargo.toml` `xcap = "0.10"` (macOS `CGWindowListCreateImage`) |
| F21-9 In-run "Show in shares" | **Re-rated: Owner decision → Fix now** (PO decided: a temporary ⋯ item that resets when the run ends) | Windows ⋯ menu matches Mac: Retry, Region, Review, Stop ([pass2-03](F21/pass2-03-bar-menu-windows.png)). There are build traps in the design: see P2-2 |
| F21-10 Admin force-on | **Closed** (PO: stays strictly user-only, no force-on) | `config.rs:445-446` test already proves a project file can't change it |
| F21-11 Hint layout | Confirmed (Later) | [pass2-01](F21/pass2-01-save-failed-box-off-backend-on.png): the hint sits at the checkbox edge with a large gap |
| F21-12 OS pickers | Confirmed (Later, docs) | — |
| F21-13 Cache race | **Confirmed, L.** Captures now run on one FIFO worker (`commands/queue.rs`), but `apply_protection` runs on the settings command thread, so the load → set → store race is still possible | — |

Counts: 11 confirmed (F21-4 slightly underrated), 1 re-rated (F21-9 → Fix now), 1 closed by the PO decision (F21-10), 0 wrong.

### Probed with no problem found

- Double click with a 300 ms slow save: the saves are queued (`saving` chain), and both the UI and the backend end on **on**.
- Space toggles the box; Esc leaves Settings for Home with focus on `#home-title`.
- Reset to defaults turns protection back on (from off).
- Accessibility tree: `checkbox "Hide Testmate from screenshots and screen sharing" [checked]`, and the hint is its description.
- 320 px wide: no sideways scroll ([pass2-02](F21/pass2-02-narrow-320.png)).
- Mac and Windows labels are the same.
- Tamil, Arabic and emoji: not applicable (the feature has no text input).
- State after restart: user file only. Reset and user-only are covered by `config.rs` / `prefs.rs` tests.

### New findings

| Id | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | MCP spec FD-17 (`spec-mcp.md:670`, `:1021`): with protection off, an agent capture calls `set_content_protected(true)` and shoots straight away. That skips the 50 ms settle and the `MAIN_PROTECTED` cache that `hide_main` uses, so the first agent image can contain the bar (the call is only *sent* to the event loop). "Never hides" also contradicts the PO's Windows < 19041 fallback, so on old Windows **every agent capture would contain the bar**. FD-16 cites `commands/region.rs:162`; the builder is now at `:296` | Eng | M (planned surface) | S (spec) | FD-17: "an agent capture keeps the bar out through the same `keep_out` / `hide_main` path as a human capture (settle wait, cache). On a build without `WDA_EXCLUDEFROMCAPTURE` it hides and re-shows **without activation** (P2-4), so focus is never taken". Fix the line reference | Fix now (spec) |
| P2-2 | Build traps in the PO-decided "Show Testmate in screen shares (this run)" item. (a) `keep_out` reads the **saved** setting (`capture.rs:62`), so the first capture after choosing the item goes down the Protect branch, `protect_main(true)` turns protection back on, and `show_main` keeps it on: **the override is silently undone at the next capture**. (b) `prefs::protect` re-applies the saved value after every `settings_set` / `settings_reset`. (c) A new region overlay must follow the override too | PO, Eng, QA lead | M | S | One `effective_protection(app)` = setting && !run override. The override is an in-memory `AtomicBool` in `AppState`, never written to a file, and cleared on Finish, Stop, run switch and app start. Use it in `keep_out`/`hide_main`/`show_main`/`apply_protection`/`prefs::protect`/`open_overlay`. ⋯ item as `role="menuitemcheckbox"` with `aria-checked`. ★ R test: override on → capture → the window stays unprotected **and** the capture took the Hide path; run end → protected again | Fix now |
| P2-3 | On Windows builds < 19041 the setting **can't** hide Testmate from shares at all. The PO fallback only keeps it out of Testmate's own captures (by hiding). Settings would still promise "left out of your screenshots and screen shares" | Designer, Real user, Auditor | M | S | Backend exposes `protectionSupported` (build ≥ 19041, or macOS) in the settings view. On unsupported builds the hint reads "On this Windows version Testmate is hidden only while it captures; it still shows in screen shares." Add a guide Known-limits line. Unit test on the build switch (`keep_out(on, build)`) | Fix now (with F21-1) |
| P2-4 | Off mode (and, after F21-1, **every** capture on old Windows) re-shows the bar with `w.show()` (`capture.rs:99`). On Windows that is `SW_SHOW`, which activates the window (`tao window_state.rs:461-464`; `MARKER_DONT_FOCUS` is only set at creation). A hotkey capture then pulls the keyboard focus out of the app under test. `hotkeys.rs:627-629` already re-shows without focus (`set_focusable(false)` → `show()` → `set_focusable(true)`) | Real user, Eng | M | S | Use the same no-focus re-show in `show_main` (and in the region path's `show_main`). Add an owner hands-on row: Windows, protection off, type in Notepad → hotkey capture → keep typing (the text must stay in Notepad). Cross-ref F06 non-activating bar | Fix now |
| P2-5 | PRD Appendix D has no edge cases for protection, and EC-4.04 is silently false on Windows < 19041 | QA, PO | L | S | Add EC rows: overlay in a share with protection on; first paint; old Windows build (hide fallback, the share still shows the app); setting changed during a capture; run override reset at run end and after a crash. Link them from the F21-6 test-plan rows | Fix now (docs, with F21-6) |

### Updated top 5

1. **F21-1 + P2-3 + P2-4**: Windows < 19041 hide fallback (PO), honest Settings copy on those builds, and a no-focus re-show so the fallback doesn't steal focus.
2. **F21-2**: protect the region overlay at build time.
3. **F21-9 + P2-2**: the run-only "Show Testmate in screen shares" ⋯ item, built on one `effective_protection` so the next capture or a Settings save can't undo it.
4. **F21-3**: `"contentProtected": true` on `main` in `tauri.conf.json`.
5. **F21-4**: revert the control when `settings_set` fails.

### Docs impact (new Fix-now items)

| Item | Docs to change when fixed |
| --- | --- |
| P2-1 | `docs/dev/spec-mcp.md` FD-17 (lines ~670 and ~1021) and FD-16 line reference (~1024); the L-section test list if a row covers agent capture with protection off |
| P2-2 | USER-GUIDE §5 bar ⋯ menu (new item, screenshot) and §11 / FAQ "Testmate doesn't show in my screen share" (mention the ⋯ item); ipc-contract (new command, e.g. `protection_override {on}`, plus a field in `run_view`); PRD bar ⋯ menu row and the Settings "Capture and hotkeys" note; test-plan ★ row; CHANGELOG; guide video of the ⋯ toggle |
| P2-3 | USER-GUIDE §11 hint text and §12 Known limits (old Windows 10 shows Testmate in shares); ipc-contract `captureProtection` line + `protectionSupported`; PRD pre-check OS row (~714) note; CHANGELOG |
| P2-4 | CHANGELOG; test-plan manual row (Windows focus after an Off-mode capture); ipc-contract note on `hide_main` / `show_main` not taking focus |
| P2-5 | PRD Appendix D (new EC rows; EC-4.04 note); test-plan rows link to them |

### Final ranked Fix-now list (for the fixers)

| Rank | Item(s) | Where |
| --- | --- | --- |
| 1 | F21-1 + P2-3: `keep_out` → Hide on Windows build < 19041 (reuse `probes::windows_build`), `protectionSupported` in the settings view, honest hint on those builds, unit test | `commands/capture.rs`, `probes.rs`, `prefs.rs` view, `ui/settings.js` / `index.html` |
| 2 | P2-4: no-focus re-show in `show_main` | `commands/capture.rs` (pattern from `hotkeys.rs:627-629`) |
| 3 | F21-2: `.content_protected(effective)` on the overlay builder; fix the comment | `commands/region.rs:296-313` |
| 4 | F21-9 + P2-2: the run-only ⋯ "Show Testmate in screen shares" built on `effective_protection`, cleared at run end, plus a ★ test | `commands/capture.rs`, `prefs.rs`, `AppState`, `ui/bar`, mock |
| 5 | F21-3: `"contentProtected": true` on `main` | `tauri.conf.json` |
| 6 | F21-4: `render()` in the `save()` catch | `ui/settings.js:473` |
| 7 | F21-5: notice label | `config.rs:82`, mock sample, guide |
| 8 | F21-6 + P2-5: test-plan F21 section and Appendix D EC rows | `docs/dev/test-plan.md`, `docs/PRD.md` |
| 9 | P2-1: spec-mcp FD-17 / FD-16 | `docs/dev/spec-mcp.md` |
| 10 | F21-8: PRD capture tech (xcap now; SCK must keep own windows out) | `docs/PRD.md` |
| 11 | F21-7 (with F20): Saved cue in view | `ui/settings.js`, CSS |

Later: F21-11, F21-12 (docs), F21-13. Closed: F21-10 (PO).

## Fix status (19 Dec 2026, F06/F21 fixer)

| Item | Status | Where |
| --- | --- | --- |
| F21-1 + P2-3 | **Fixed** | `commands/capture.rs`: `protection_supported_on(windows, build)` (19041), `keep_out(effective, supported)` → Hide on old builds, with the 50 ms settle; `protectionSupported` in the Settings view (`prefs.rs`); honest hint in `ui/settings.js`; guide Known limits, PRD EC-4.27 and pre-check row |
| P2-4 | **Fixed** | `show_main` re-shows through `bar_window::reshow` (macOS panel `orderFrontRegardless`, Windows `SW_SHOWNOACTIVATE`), never `w.show()` in Bar mode |
| F21-2 | **Fixed** | `open_overlay` builder `.content_protected(effective)`; comment fixed |
| F21-9 + P2-2 | **Fixed** | ⋯ "◐ Show in shares" (`menuitemcheckbox`), command `protection_override`, run-bound memory override; one `effective()` used by `keep_out`, `hide_main`/`show_main`, `apply_effective` (window mode, setup, Settings saves) and the overlay |
| F21-3 | **Fixed** | `"contentProtected": true` on `main`; setup clears it when the user turned protection off |
| F21-4 | **Fixed** | `settings.js` `save()` catch reverts the checkbox (`revertCheckbox`) |
| F21-6 + P2-5 | **Fixed** (docs) | test-plan "F06 capture bar window + F21" section; PRD AC-M05.P1 and EC-4.25 to EC-4.31, EC-4.04 note |
| P2-1 | **Fixed** (spec) | `spec-mcp.md` FD-17 (both places), FD-16 line reference, FD-13 / FE-4 placement references |
| F21-8 | **Fixed** (docs) | PRD "Capture on macOS" says xcap + `NSWindowSharingNone` as built |
| F21-5 | **Fixed** (final sweep) | `config::user_only_label("captureProtection")` = "Hide Testmate from screenshots and screen sharing", so the `cliUserOnly` notice and `config check` match Settings; Rust tests in `prefs.rs`, `commands/cli/tests.rs`, `tests/cli.rs`; mock spec `section-k-notices.spec.js`; guide §11 and ipc-contract |
| F21-7 | **Fixed** (final sweep) | The Settings header ("✓ Saved", Back) is sticky (`#settings > .head`, `ui/styles.css`); ★ test `f20-settings.spec.js` "F21-7 ★ …" scrolls the Capture tab at 900×320 and checks the cue is in the viewport |
| F21-11, F21-12 (docs added to Known limits), F21-13 | Later | — |
| F21-10 | Closed (PO) | — |

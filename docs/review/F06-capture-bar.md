# F06 review: Capture bar

**Feature:** PRD M3 / SCR-03: the always-on-top two-row bar a tester lives in during a run. Row 1: step N/M with a progress line, status chip, step text and expected result, image count, linked bug, Finish ✓. Row 2: Capture, Pass, Fail, Blocked, Skip, ‹ ›, ⋯ (Retry, Add step, Region, Review, Stop). Also the capture toast, the Result menu and Focus bar hotkeys, Show/hide, the "Ask each time" chooser, error banners and the layout at small sizes. Quick-run parts of the bar (step field, ＋ Step) are in [F04](F04/) and not repeated here.
**Reviewed:** 19 Dec 2026, mock UI (`ui-tests/tests/mock-backend.js`) in Chrome through Playwright at the real bar size (480 × 120 CSS px), plus a read of `ui/app.js` (`renderBar`, `toast`, `barCapture`, `focusBar`, `enterResultMode`, `refresh`, panel submit), `ui/index.html`, `ui/styles.css` and the backend (`crates/testmate-desktop/src/commands/mod.rs` `set_window_mode` / `toggle_bar` / `focus_bar`, `hotkeys.rs` `focus::release`). All data is demo data.

**Why it matters:** the tester spends almost the whole run in this bar. If it steals focus, hides what step you are on, or covers its own buttons, every step costs an extra click back into the app under test, and evidence gets attached to the wrong step.

## Video

![The capture bar: Capture, the Saved toast, Pass, two captures on step 2, the Result menu with arrow keys, the ⋯ menu and the Stop confirm](F06/F06-capture-bar.gif)

[Watch the full video (MP4)](F06/F06-capture-bar.mp4) · Error flow: [Screen Recording off, then Open pre-check (MP4)](F06/F06-capture-bar-error.mp4) ([GIF](F06/F06-capture-bar-error.gif))

<video controls width="800" src="F06/F06-capture-bar.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Start of a planned run (step 1/5, no screenshot), light / dark | [01-bar-start-light](F06/01-bar-start-light.png), [01-…-dark](F06/01-bar-start-dark.png) |
| After Capture: "Saved Fig 1.1" toast with thumbnail and Undo | [02-bar-saved-toast-light](F06/02-bar-saved-toast-light.png), [02-…-dark](F06/02-bar-saved-toast-dark.png) |
| After Pass: step 2/5, progress 20% | [03-bar-after-pass-light](F06/03-bar-after-pass-light.png), [03-…-dark](F06/03-bar-after-pass-dark.png) |
| Status chips: Pass / Fail / Blocked / Skipped | [04-bar-pass-chip-light](F06/04-bar-pass-chip-light.png), [09-bar-fail-chip-light](F06/09-bar-fail-chip-light.png), [10-bar-blocked-chip-dark](F06/10-bar-blocked-chip-dark.png), [11-bar-skipped-chip-dark](F06/11-bar-skipped-chip-dark.png) |
| ⋯ menu (Retry, Add step, Region, Review, Stop) | [05-bar-more-menu-light](F06/05-bar-more-menu-light.png), [05-…-dark](F06/05-bar-more-menu-dark.png) |
| Stop confirm | [06-bar-stop-confirm-light](F06/06-bar-stop-confirm-light.png), [06-…-dark](F06/06-bar-stop-confirm-dark.png) |
| Add step form | [07-bar-add-step-light](F06/07-bar-add-step-light.png), [07-…-dark](F06/07-bar-add-step-dark.png) |
| Result menu (hotkey), Mac / Windows | [08-bar-result-menu-light](F06/08-bar-result-menu-light.png), [08-…-dark](F06/08-bar-result-menu-dark.png), [25-bar-result-menu-win-light](F06/25-bar-result-menu-win-light.png) |
| Long step text and expected result (clipped) | [12-bar-long-step-text-light](F06/12-bar-long-step-text-light.png) |
| 400 px wide (icon-only buttons) | [13-bar-narrow-400-light](F06/13-bar-narrow-400-light.png) |
| 90 px high (expected + progress hidden) | [14-bar-short-90-light](F06/14-bar-short-90-light.png) |
| At the PRD maximum 480 × 112 (everything fits) | [15-bar-prd-size-480x112-light](F06/15-bar-prd-size-480x112-light.png) |
| 200% text zoom (240 × 60 CSS px) | [16-bar-zoom-200-light](F06/16-bar-zoom-200-light.png) |
| Keyboard focus after the Focus bar hotkey | [17-bar-focus-bar-light](F06/17-bar-focus-bar-light.png) |
| Capture mode "Ask each time" | [18-bar-ask-each-time-light](F06/18-bar-ask-each-time-light.png) |
| Error: Screen Recording off | [19-bar-permission-error-light](F06/19-bar-permission-error-light.png) |
| Warning: low disk, stacked with the Saved toast | [20-bar-low-disk-warning-light](F06/20-bar-low-disk-warning-light.png) |
| Error: disk full | [21-bar-disk-full-error-light](F06/21-bar-disk-full-error-light.png) |
| Duplicate screenshot warning | [22-bar-duplicate-toast-dark](F06/22-bar-duplicate-toast-dark.png) |
| Almost-black screenshot warning | [23-bar-black-toast-light](F06/23-bar-black-toast-light.png) |
| Step with a linked bug "Bug QA-123" | [24-bar-bug-link-light](F06/24-bar-bug-link-light.png) |
| Last step 5/5: Next disabled | [26-bar-last-step-light](F06/26-bar-last-step-light.png) |

The bar itself is always dark in both themes. Only the status chips and the toast follow the theme. Windows looks the same as Mac (25): the bar shows no key labels.

## Persona findings

### Product owner (PM, team lead)
- **Works:** everything for a step sits on one 480 px strip: capture, four results, navigation and Finish (01). The Result menu lets a tester mark steps with no mouse (08, video). Errors appear on the bar where the tester is looking, not in a dialog (19, 21). Capture to updated count is about 25 ms in the mock.
- **Problems:**
  - PRD build status says "M3 Capture bar: Done", but several M3 promises are not in the code: Collapsed pill, fade near the pointer, a remembered position per monitor setup, snapping, back-on-screen after a monitor is unplugged (AC-M03.N1), the image-count pulse, toast pause on hover, and the "More" view of the full step. The PRD layout text is also stale: spec A moved Finish to row 1, and ⋯ no longer holds Finish or Collapse.
  - AC-M03.2 ("the other app keeps focus after 50 bar clicks") is probably not met. The bar is an ordinary Tauri window that can take focus: `set_window_mode` (`testmate-qa-evidence/crates/testmate-desktop/src/commands/mod.rs:279`) uses no non-activating panel on macOS and no `WS_EX_NOACTIVATE` on Windows. Only hotkeys avoid focus. **Owner hands-on check below.**
  - The window is 480 × **120**, while AC-M03.1 and `ipc-contract.md` say at most 480 × 112. The layout fits at 112 (15).
- **Ideas:** a one-line "next step" preview under the current step for planned runs; a per-run "steps left" count in the title ("Step 2/5 · 3 left").

### UI designer (visual, UX writer, accessibility)
- **Works:** icon + word on every status button and chip, so status is never shown by colour alone (04, 09, 10, 11). Strong contrast on dark: button text 12.4:1, muted text 8.5:1, chips 4.8–7.8:1, error banner 9.7:1. A clear focus ring, 8.7:1 (17). Targets are at least 30 × 32 px at 100%. The Result menu gives a visible key line and outlines the toolbar (08).
- **Problems:**
  - **Finish ✓** has white 12 px bold text on #1f8a4c, which is **4.38:1** and fails AA 1.4.3 (01). It is also the brightest control on the bar from step 1. In a planned run, one click ends the run early (Review offers Continue testing, so nothing is lost).
  - The capture toast sits over the right half of row 1 for 5 s. It hides the step text end, the image count and Finish (02, 20). It does not pause on hover (`testmate-qa-evidence/ui/app.js:159` sets one fixed timer), so the PRD's 5 s + hover pause for WCAG 2.2.1 is not met. The almost-black warning covers all of row 1 for 10 s (23).
  - Long step text and expected result end in "…" with no way to read them except a `title` tooltip (12: 1,055 px of text in 231 px). Tooltips are often not shown for an inactive window, and the bar is always inactive.
  - Under 420 px, buttons become icon-only (13). The status words go, and ■ / ↷ are not self-explanatory. At 200% zoom, Capture, ‹, › and ⋯ are **17 px wide**, under the 24 px of WCAG 2.5.8, and the step text shows as "O…" (16).
  - The empty state lacks "Press Capture or ⌘⇧F8" (PRD screen-states table) in a planned run (01). That is the one place to teach the Capture hotkey.
  - The Screen Recording banner covers row 1, including the step number (19), and has no **Try again** (the PRD states table says "with Retry").
  - Button fill vs bar background is 1.21:1. The text carries meaning, so this is a Low item.
- **Ideas:** the toast as a thin strip under row 2, or over the step text only, so Finish and the count stay visible; click the step text to open a two-line "full step" view (the PRD's More); a short label set at narrow widths ("Pass", "Fail", "Block", "Skip") rather than icons only.

### Engineer (frontend, backend, performance, security)
- **Works:** one invoke per Capture (`run_capture` + 1 `evidence_thumb`); the `act()` wrapper blocks double-clicks; errors are mapped to banners; the Screen Recording error is detected and routed to the pre-check; the region and ask modes share one capture path; the bar and panel windows set content protection.
- **Problems:**
  - **Focus is not given back after the Fail/Blocked/Skip panel closes.** Panel Save and Cancel call `mode('bar')` and `showBar()` only (`testmate-qa-evidence/ui/app.js:1277-1290`), and Rust `set_window_mode(Panel)` calls `set_focus()` without remembering the previous window. After every Fail the tester must click back into the app under test. The PRD focus rule says focus returns "to the window that had it".
  - **Esc after Focus bar does nothing.** The Focus bar hotkey focuses Capture (`ui/app.js:986`), but the Esc handler (`ui/app.js:964`) only closes menus. Measured: 0 `bar_release_focus` calls, and focus stays on Capture. The Result menu's Esc does release (1 call). The PRD says "Esc returns focus".
  - `refresh()` polls `run_view` **every second** while the bar is shown (`ui/app.js:1064`): 10 calls in 10 s idle. Each call carries the whole run (2.2 KB for 5 steps, growing with steps and images) and rebuilds row 1. The backend already emits events; a `run-changed` event would remove the poll.
  - Pass is two round-trips (`run_set_status` + `run_go`). That is fine at 30 ms, but it can show the Pass chip on the old step for a frame. Low.
  - On macOS, `focus::release` hides the whole app, sleeps 150 ms and shows the bar again (`crates/testmate-desktop/src/hotkeys.rs:553`). The bar may flicker on every Result-menu Esc. **Owner hands-on check.**
  - `show('bar')` focuses `#bar-title` in the webview each time the bar appears. That is harmless while the window is inactive, but on Windows `w.show()` itself may activate the window. **Hands-on check.**
  - Security: none found. Step text is rendered with `textContent`, and the window has no shell or file capability.
- **Ideas:** a single `run_set_status { advance: true }` command; build the bar as an NSPanel (`tauri-nspanel`, or `macOSPrivateApi` is already on) and `WS_EX_NOACTIVATE` on Windows; save the bar position per monitor layout in prefs.

### QA (functional, exploratory, basics checklist)
- **Works:** all four statuses and their chips (04, 09, 10, 11); Next is disabled on the last step and Previous on the first (26, 01); the ⋯ menu closes on Esc, Tab and an outside click; the Stop confirm defaults to Keep testing; the duplicate and black warnings (22, 23); disk full refuses with "nothing was lost" (21).
- **Basics checklist:**
  - Focus returned after every prompt: **fails** for the panel and Focus bar (Eng above).
  - Every error has a next step: the permission banner has one; low disk has none (20).
  - Long input: clipped with no way to read it (12).
  - Limits: the window is over the AC size.
  - Undo: present (toast, U key).
  - Restart: not testable in the mock.
- **Gaps in tests:** HE-07 checks only that Focus bar puts focus in the bar. No test covers Esc after Focus bar, focus after the panel closes, the toast hover pause, or the bar height. Spec A tests icon-only under 420 px but not the 24 px target size.
- **Exploratory:** low disk + toast stack as two overlays, and the toast covers half of the warning (20). The almost-black warning hides the step number while the tester decides (23).

### Real users
- **New tester (day one):** "Which key captures?" The bar never shows the hotkey (01, 25). The PRD's "Press Capture or ⌘⇧F8" would teach it. Green **Finish ✓** looks like "done with this step", so a mis-click ends the run.
- **Senior tester:** lives on hotkeys. After each Fail, the panel leaves focus in Testmate, so the next keystroke goes to the wrong app. This is the biggest daily cost. They want the bar to stay where they put it.
- **QA lead:** needs the step text to be readable to be sure evidence lands on the right step (12). Also wants a smaller, collapsible bar for screen-share sessions.
- **IT admin:** nothing new beyond F01 (Screen Recording). The banner wording is good.
- **Developer reading the report / auditor:** not affected directly. Their trust depends on the step a capture lands on, which the clipped text and the covered step number (23) make harder to confirm.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F06-1 | Focus is not returned to the app under test after the Fail/Blocked/Skip panel closes (`ui/app.js:1277-1290`; Rust Panel mode doesn't remember the previous window) | Eng, Senior tester, QA | H | S | Remember the foreground window when entering Panel mode, and call `bar_release_focus` after Save, Cancel and Log/Link bug close | Fix now |
| F06-2 | Esc after the Focus bar hotkey does not give focus back (0 `bar_release_focus` calls) | Eng, QA, UI (a11y) | H | S | Track a "bar focused by hotkey" flag like `resultMode`; Esc blurs and calls `bar_release_focus` | Fix now |
| F06-3 | The bar may take focus on every click (no non-activating window); AC-M03.2 probably unmet | PO, Eng | H | M | Owner hands-on check first; then NSPanel (macOS) + `WS_EX_NOACTIVATE` (Windows) | Owner decision |
| F06-4 | Toast does not pause on hover; it covers the image count, step text end and Finish (02, 20, 23) | UI (a11y), Users | M | S | Pause on `pointerenter`/`focusin`, resume on leave; place the toast over the step-text area only so the count and Finish stay visible | Fix now |
| F06-5 | Finish ✓ white text 4.38:1 fails AA (01) | UI (a11y) | M | S | Darken to #1a7a43 (5.37:1) or use dark text; consider a neutral style in planned runs | Fix now |
| F06-6 | Bar window is 480 × 120, over AC-M03.1 / ipc-contract 480 × 112 (15 shows 112 fits) | PO, Eng | M | S | `BAR_H = 112.0` in `commands/mod.rs`; re-check the 90 px media query | Fix now |
| F06-7 | No "Press Capture or {captureKey}" empty hint in a planned run (01) | PO, New tester, UI writer | M | S | When the step has 0 images, show the hint in the expected-result line (or the image-count tooltip) with the platform label from settings | Fix now |
| F06-8 | Long step text and expected result are cut with no way to read them (12) | UI, QA lead, QA | M | M | Click or Enter on the step text toggles a two-line full view (PRD "More"); also a Focus-bar stop | Fix now |
| F06-9 | Screen Recording banner has no Try again and hides the step number (19) | UI writer, QA | M | S | Add **Try again** next to Open pre-check; keep "Step N/M" visible (banner over row 1's text area only) | Fix now |
| F06-10 | Icon-only buttons under 420 px; 17 px targets and "O…" step text at 200% zoom (13, 16) | UI (a11y) | M | M | Short words instead of icons; at 200% move ‹ › into ⋯ and keep 24 px minimum; let the window grow in height with text size | Later |
| F06-11 | `run_view` polled every 1 s while the bar is open (10 calls / 10 s, whole run each time) | Eng (perf) | L | M | Emit a `run-changed` event from the backend; poll only as a 10 s fallback | Later |
| F06-12 | Not built though M3 is marked Done: Collapsed pill, idle fade, position memory, snapping, back-on-screen after unplug (AC-M03.N1), count pulse | PO | M | L | Decide: build for v0.9 (AC-M03.N1 is a Must AC) or set M3 to "Partial" and move the rest to v1.0 | Owner decision |
| F06-13 | PRD SCR-03 layout text is stale (Finish in ⋯, Collapse in ⋯) vs spec A (Finish in row 1) | PO | L | S | Update PRD "Capture bar: Layout" to match spec A | Fix now |
| F06-14 | Low-disk warning has no next step and stacks with the toast (20) | UI writer, QA | L | S | "Only 80 MB free. Free some space; capture stops under 20 MB." Show the warning after the toast ends, not under it | Later |
| F06-15 | Pass = 2 invokes (`run_set_status` + `run_go`) | Eng | L | S | Optional `advance` flag on `run_set_status` | Later |
| F06-16 | No UI tests for focus return (panel close, Focus bar Esc), toast hover pause, bar size | QA | M | S | Add specs: count `bar_release_focus` after panel Save/Cancel and Focus bar → Esc; toast still visible after 6 s of hover; `window_mode` size | Fix now |

## Owner hands-on checks (real app only)

The mock runs in a browser tab, so it cannot show these. Please try them on a real Mac and, if possible, Windows:

1. **Focus on click (AC-M03.2):** type in a TextEdit or browser field, click **Pass** on the bar, then keep typing. Does the text still go to the app? Repeat about 10 times.
2. **Focus after the Fail panel:** Fail a step, Save, then type. Does the text go to the app under test or to Testmate? (Code says Testmate; F06-1.)
3. **Result menu Esc flicker (macOS):** ⌘⇧F10, then Esc. Does the bar blink or disappear for a moment?
4. **Bar over other apps:** a full-screen Chrome window, a Space switch, Mission Control, and Stage Manager. Does the bar stay on top and visible?
5. **Show/hide (⌘⇧F7):** hide during a run, capture with ⌘⇧F8 while hidden, then show again. Is the count right? Is there any feedback while hidden?
6. **Monitor unplug / resolution change:** does the bar come back on a visible screen (AC-M03.N1, not built)?
7. **Windows:** when the bar appears at run start, does the app under test lose focus (`w.show()` may activate)?
8. **Bar position:** drag the bar, finish, start a new run. Where does it open? (It always opens bottom-centre today.)

## Metrics

| Measure | Value |
| --- | --- |
| Capture click → image count updated (mock, Chrome, 3 runs) | 25 / 25 / 27 ms |
| Pass click → bar on next step | 33 / 32 / 30 ms |
| Calls for one Capture | `run_capture` 1, `evidence_thumb` 1 |
| Calls for one Pass | `run_set_status` 1, `run_go` 1 |
| Idle polling | `run_view` 10 calls in 10 s; payload 2,167 B (5 steps, 1 image) |
| Window size | 480 × 120 (code) vs ≤ 480 × 112 (AC-M03.1); layout fits at 112 |
| Contrast (dark bar) | buttons 12.4:1, muted 8.5:1, Capture 5.2:1, **Finish 4.38:1 (fail)**, chips 4.8–7.8:1, focus ring 8.7:1, button fill vs bar 1.21:1 |
| Targets | ≥ 30 × 32 px at 100%; 17 × 28 px (Capture, ‹, ›, ⋯) at 200% zoom |
| Focus | opening the bar focuses `#bar-title` (webview); Focus bar → Tab order Capture, Pass, Fail, Blocked, Skip, Next, ⋯, Finish; Esc after Focus bar: 0 release calls; Esc in Result menu: 1 |
| Long text | step text 1,055 px of content in 231 px, tooltip only |
| Media | 34 screenshots (572 KB); F06-capture-bar.mp4 62 KB (20 s), .gif 534 KB; F06-capture-bar-error.mp4 24 KB (7 s), .gif 242 KB |

Capture script: `scratchpad/review/f06.js` (port 4496; ONLY=shots|metrics|videos). Long text and the Screen Recording error are injected by wrapping `__TAURI_INTERNALS__.invoke` in a second init script.

## Docs impact

When each Fix-now item is fixed, change these docs:

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F06-1 | §5 "The Fail panel": add "When you save or cancel, the keyboard goes back to the app you are testing." | Capture bar focus rule: note that it applies to the panel return (already stated; mark it verified) | Fixed: focus returns to the app under test after the Fail panel | `bar_release_focus`: also called after the panel closes; `window_mode panel` remembers the previous window | Add case: panel Save/Cancel → `bar_release_focus`; manual check 3 extended to the panel | – |
| F06-2 | §4 "Set your own keys": Focus bar line, add "Press Esc to go back to your app." | Hotkeys: Focus bar + Esc (already stated) | Fixed: Esc after Focus bar returns focus | `bar_release_focus`: also on Esc after Focus bar | HE-07: add the Esc step | – |
| F06-4 | §4 "After each screenshot": "It stays while your pointer is over it." | Capture bar Feedback (already stated: pause on hover) | Fixed: capture toast pauses on hover and no longer covers Finish | – | Add a toast hover case | – |
| F06-5 | Retake `guide/images/capture-bar.png` and `quick-run-bar.png` if the colour changes | Accessibility: list the Finish colour | Changed: Finish button contrast | – | – | – |
| F06-6 | – | AC-M03.1 (already 112) | Fixed: bar window is 480 × 112 | `window_mode` row already says ≤ 480×112: now true | Add a bar-size check (manual check 4 or a Rust unit test on `BAR_H`) | – |
| F06-7 | §4 top: "Before the first screenshot, the bar says Press Capture or ⌘⇧F8." Retake `capture-bar.png` | Screen states table, Capture bar "Empty" (already stated) | Added: Capture key hint on an empty step | – | Add a case: planned step with 0 images shows the hint with the platform label | – |
| F06-8 | §4 "Top row": "Click the step text to read all of it." | Capture bar Layout: describe the full-step view | Added: full step text in the bar | – | Add a case: click the step text → full text visible; Esc closes | – |
| F06-9 | §12 "Capture says Screen Recording is off (Mac)": mention **Try again** | Screen states table: Capture bar "Error" (already says Retry) | Added: Try again on the permission banner | – | Add a case: permission error → Try again calls `run_capture` again | – |
| F06-13 | – | SCR-03 "Capture bar: Layout": Finish in row 1, ⋯ = Retry, Add step, Region, Review, Stop; Collapse not built; build status M3 → Partial if F06-12 is deferred | – | – | – | – |
| F06-16 | – | – | – | – | New rows in the Coverage map / Section K: focus return, toast hover, bar size | – |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass. Mock UI on a private port (4506) in Chrome through Playwright at 480 × 120. Probes: Tamil, Arabic (RTL) and emoji step text, double clicks, a slow backend, Tab and Esc paths, the accessibility tree, forced colours (Windows High Contrast), reduced motion, Mac vs Windows labels, Ask each time, error timeouts. Code read: `ui/app.js` (bar, toast, `act`, focus and Result menu, panel, `refresh`), `ui/index.html`, `ui/styles.css`, `crates/testmate-desktop/src/commands/mod.rs` (`set_window_mode`, `place_bottom`, `toggle_bar`, `focus_bar`), `commands/capture.rs` (`hide_main` / `show_main`), `hotkeys.rs` (`focus::release`), `tauri.conf.json`, and the tao 0.38 / wry 0.58 / tauri 2.13 sources in the Cargo registry. Probe script: `scratchpad/review/p2f06.js` and `p2f06b.js`. No fix agent had marked an F06 item Fixed yet, so there were no fixes to re-check.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F06-1 | Confirmed | Fail → Esc (Cancel): `window_mode` ×2, `bar_release_focus` ×0. Focus lands on `#bar-title` inside Testmate. Rust Panel mode calls `set_focus()` and stores no previous window. |
| F06-2 | Confirmed | Focus bar → Esc: focus stays on Capture, 0 release calls. The Ask chooser opened from the hotkey does release (1 call), so the pattern already exists in `endAsk`. |
| F06-3 | **Underrated** (not "probably": it is certain, and worse) | The window is a plain tao `NSWindow` / Win32 window: nothing sets a non-activating style. Also see N1 and N2: on macOS the first click is swallowed, and on Windows every `show()` activates. Now an owner decision: build it (see the implementation note). |
| F06-4 | Confirmed | Toast still hides after 5.6 s with the pointer on it. It sits at x 277–472, y 6–38, over the count and Finish ([02](F06/02-bar-saved-toast-light.png)). |
| F06-5 | Confirmed | White on #1f8a4c = 4.38:1; #1a7a43 = 5.37:1 (recomputed). Text is 12 px, so AA needs 4.5:1. |
| F06-6 | Confirmed | `BAR_H: f64 = 120.0` (`testmate-qa-evidence/crates/testmate-desktop/src/commands/mod.rs:283`). |
| F06-7 | Confirmed | A planned step shows no hint. The only "Press Capture" text is the Quick-run placeholder, and it has no key. Mac and Windows show the same bar with no key labels. |
| F06-8 | Confirmed | Tamil text: 387 px of content in 231 px ([pass2-01](F06/pass2-01-tamil.png)). |
| F06-9 | Confirmed | `#bar-perm` has only "Open pre-check". |
| F06-10 | Confirmed (not re-measured) | Keep as Later. |
| F06-11 | Confirmed, Low | 1 s poll while the bar is shown. It stops while `document.hidden` (0 calls in 3 s). |
| F06-12 | Re-rated by PO decision | Remembered position and back-on-screen after unplug are now **Fix now**. Collapsed pill, idle fade, snapping and count pulse stay **Later**. M3 build status → "Partial" until they ship. |
| F06-13 | Confirmed | PRD SCR-03 still says ⋯ holds "Stop run, Finish run and Collapse". |
| F06-14 | Confirmed | Later. |
| F06-15 | Confirmed | Low. |
| F06-16 | Confirmed | Extend it with the new N-items below. |
| Eng "Works: `act()` blocks double-clicks" | **Wrong** | A Playwright `dblclick` on Pass gave `run_set_status` ×2 + `run_go` ×2 and left the bar on 3/5 (steps 1 and 2 both Pass). A double-click on Capture saved 2 images. `act()` frees the button as soon as the first call returns (a few ms). Already ranked as F09-2; Capture belongs under the same guard. |
| Metrics "focus ring 8.7:1 (17)" | **Partly wrong** | The ring shows only if the tester's last input in the webview was the keyboard. After clicking Start run or any bar button, the Focus bar and Result menu hotkeys focus Capture or Pass with `:focus-visible` false and no outline ([pass2-08](F06/pass2-08-focusbar-after-mouse-no-ring.png)). See N5. |

Totals: 14 confirmed, 1 underrated (F06-3), 1 re-rated by the PO decision (F06-12), and 2 wrong pass-1 claims outside the ranked list.

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F06-N1 | **macOS: the first click on the bar is swallowed** while another app is active. The main window has no `acceptFirstMouse` (`tauri.conf.json`, default false). wry's `WryWebView acceptsFirstMouse:` returns that flag, so a click on an inactive window only activates Testmate and does not press the button. Pass costs 2 clicks and moves focus out of the app under test. | Senior tester, Eng | H | S | `"acceptFirstMouse": true` on the `main` window. It is required for the non-activating panel too, which is never key when clicked. | Fix now |
| F06-N2 | **Windows: every `w.show()` activates the bar.** tao uses `SW_SHOW` unless `MARKER_DONT_FOCUS` is set, and that marker is cleared after creation (`tao-0.38.0/src/platform_impl/windows/window.rs:1431`). It hits run start (`set_window_mode(Bar)`), Show/hide, and **every capture while `captureProtection` is off** (`hide_main` hides, then `show_main` calls `w.show()`). Off is the demo and sharing setting. | Senior tester, Eng | H | S | In Bar mode, show with `ShowWindow(hwnd, SW_SHOWNOACTIVATE)` and `SetWindowPos(HWND_TOPMOST, …, SWP_NOACTIVATE \| SWP_NOMOVE \| SWP_NOSIZE)` through the existing `user32` FFI pattern in `hotkeys.rs`. Never call `w.show()` for the bar. | Fix now |
| F06-N3 | **macOS: the bar is not shown over full-screen apps or on other Spaces.** `set_always_on_top` only sets the floating level, and no collection behaviour is set (`canJoinAllSpaces` / `fullScreenAuxiliary`). A tester with Chrome in full screen cannot see the bar. Owner hands-on check 4 is expected to fail. | Senior tester, QA lead | H | S | Part of the panel work: collection behaviour `CanJoinAllSpaces \| FullScreenAuxiliary \| Stationary \| IgnoresCycle`. | Fix now |
| F06-N4 | **The bar jumps back to bottom-centre on every Fail/Blocked/Skip.** `set_window_mode` calls `place_bottom` for both Panel and Bar, so a position the tester dragged to is lost twice per panel. The panel also opens bottom-centre, not "upward from the bar" (PRD Fail panel). | Senior tester, UI | M | S | When building remembered position, place only on entering a run. Panel: grow upward from the bar's current top-left, clamped to the monitor work area. Bar after panel: go back to the saved bar position. | Fix now |
| F06-N5 | **No visible focus ring after the Focus bar or Result menu hotkey** when the last input was the mouse (the usual case). The global hotkey never reaches the webview, so `:focus-visible` stays false ([pass2-08](F06/pass2-08-focusbar-after-mouse-no-ring.png)). A keyboard user cannot see where focus is. Fails WCAG 2.4.7. | UI (a11y), keyboard user | M | S | Add a class on `#bar` while focus mode or the Result menu is on (`#bar.kbd button:focus { outline: 2px solid #a9b9ff }`) and remove it on release. Or `el.focus({ focusVisible: true })` where the webview supports it. The class works in both WKWebView and WebView2. | Fix now |
| F06-N6 | **Bar errors vanish after 6 s** (`showError` sets `barErrTimer`), including "Disk almost full … nothing was lost" and any capture failure ([pass2-04](F06/pass2-04-generic-capture-error.png)). The tester is looking at the app under test and misses them. There is no dismiss and no log line. Fails WCAG 2.2.1 for a role=alert message. | QA, UI writer, Eng | M | S | Keep the error until the next successful capture or status, or until ✕ is clicked. Keep the 6 s fade only for info toasts. | Fix now |
| F06-N7 | **Screen reader: step changes are silent.** After Pass, Next or ‹, nothing is announced, because `#bar-title` is not live. The image count is a `<span>` with `aria-label`, which is ignored on a generic element, so it reads "black square 0". The progress line is `aria-hidden`. The accessibility tree flattens chip, step, expected and count into one text run. | UI (a11y) | M | S | Add a visually hidden `role="status"` that says "Step 2 of 5, Not run" on step change. Give the count real text: a visually hidden "0 images" with `aria-hidden` on the "▣ 0" glyph. | Fix now |
| F06-N8 | **Forced colours (Windows High Contrast): the buttons lose every outline**, so they look like plain text. Chips have no border, and Finish blends in ([pass2-05](F06/pass2-05-forced-colors.png)). `styles.css` has no `forced-colors` rule (reduced motion is handled). | UI (a11y), Windows users | M | S | `@media (forced-colors: active) { #bar button, #bar .chip { border: 1px solid ButtonText } #bar-prog { background: Highlight } #bar button:disabled { border-color: GrayText } }` | Fix now |
| F06-N9 | A Capture click while Pass is still running is not blocked. The image lands on the step that was shown, which is correct, but the bar then jumps to the next step showing ▣ 0 with no cue. A double-click on Capture saves 2 images. | Eng, QA | L | S | Disable all bar actions (not only the clicked button) while any bar call is running. Ignore `click.detail > 1` on Capture, as F09-2 does for results. | Later |
| F06-N10 | Arabic expected result: "Expected: " plus RTL text with numbers is reordered ("%… 10") because `dir="auto"` picks LTR from the English prefix ([pass2-02](F06/pass2-02-arabic-rtl.png)). The step text itself is correct. | UI, international testers | L | S | Render the label as its own span and the value in `<bdi>`. | Later |
| F06-N11 | Tab order leaves the bar: after ⋯, focus goes to `BODY`, then Finish, which is visually first in row 1. | UI (a11y) | L | S | Put Finish in the toolbar's tab sequence, or keep Tab inside the bar while focus mode is on. | Later |

Cross-feature items seen here but owned elsewhere: Cmd/Ctrl+Enter does nothing in the panel (F10-5); the double-click marks two steps (F09-2).

### Implementation note for the non-activating bar (PO decision)

The bar is the **same `main` window** as Home and Review. It switches with `set_window_mode`. So the native change must be switched on when entering Bar/Panel and off again for Full.

**macOS (free: `tauri-nspanel` 2.1.1, MIT OR Apache-2.0, on crates.io; it depends on `objc2 0.6`, `objc2-app-kit 0.3` and `tauri ^2.8.5`, the same versions already in `Cargo.lock`):**
1. `[target.'cfg(target_os = "macos")'.dependencies] tauri-nspanel = "2.1"`. Register `tauri_nspanel::init()` on the builder.
2. Declare the class once:
   `tauri_panel! { panel!(BarPanel { config: { can_become_key_window: true, can_become_main_window: false, is_floating_panel: true, becomes_key_only_if_needed: true } }) }`.
   `becomes_key_only_if_needed` means a button click never makes the panel key, while a click in a text field (Quick-run step, Add step) does.
3. On entering Bar mode (on the main thread, `app.run_on_main_thread`): `let p = main.to_panel::<BarPanel<_>>()?;` then `p.add_style_mask(NSWindowStyleMask::NonactivatingPanel)` (2.1.1 also sets `_setPreventsActivation`), `p.set_level(NSFloatingWindowLevel /* or NSStatusWindowLevel to sit over full-screen menus */)`, `p.set_hides_on_deactivate(false)`, `p.set_collection_behavior(CanJoinAllSpaces | FullScreenAuxiliary | Stationary | IgnoresCycle)` (fixes N3), and `p.set_works_when_modal(true)`.
4. Show the bar with `p.show()` (`orderFrontRegardless`), **not** `w.show()`. tao's `set_visible(true)` is `makeKeyAndOrderFront`, which would make the panel key and take keystrokes from the app under test. The same applies to `show_main` after a capture and to `toggle_bar`.
5. Panel mode and the Focus bar / Result menu hotkeys: `p.make_key_window()`. The app does not activate, so the app under test stays frontmost. To give focus back (F06-1, F06-2): `p.resign_key_window()`. That should let the other app's key window take keys again, which would remove the hide-app + 150 ms sleep in `hotkeys.rs` `focus::release` and the flicker pass 1 asked about. Check this on a real Mac before deleting the old path.
6. Leaving the run (Full mode for Review or Home): `p.to_window()` restores the original tao class. Call `to_panel` / `to_window` once per run, not on every Bar ↔ Panel switch.
7. Also `"acceptFirstMouse": true` on the `main` window in `tauri.conf.json` (N1). Without it, the first click on an inactive panel still only focuses it.
8. Risk: `to_panel` swaps the object's class (`object_setClass`), and tao's `TaoWindow` overrides (`canBecomeKeyWindow` from `focusable`) are replaced by the panel config while it is a panel. Keep `set_focusable` calls out of the macOS bar path. `macOSPrivateApi` is already on, but the plugin does not need it.

**Windows (no new crate: tao already maps `set_focusable(false)` to `WS_EX_NOACTIVATE`, see `tao-0.38.0/src/platform_impl/windows/window_state.rs:293`):**
1. Bar mode: `w.set_focusable(false)`. Panel mode and the Focus bar / Result menu hotkeys: `w.set_focusable(true)`, then `set_focus()`. On release: `SetForegroundWindow(previous)` (as now), then `set_focusable(false)`.
2. Show without activating (N2): `ShowWindow(hwnd, SW_SHOWNOACTIVATE)` plus `SetWindowPos(hwnd, HWND_TOPMOST, 0,0,0,0, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE)`. Get the handle from `w.hwnd()`, and add the two functions to the existing `#[link(name = "user32")]` block. Do not use `w.show()` in Bar mode.
3. Must check on real Windows: WebView2 hosts its content in child HWNDs. If a click still activates the bar, subclass the top-level HWND (`SetWindowSubclass`, comctl32) and answer `WM_MOUSEACTIVATE` with `MA_NOACTIVATE` while in Bar mode.
4. Remembered position + back on screen (F06-12 part, N4): save the bar's outer position per monitor-layout key (the sorted list of monitor name + size + scale) in user prefs on `WindowEvent::Moved` (debounced). On `ScaleFactorChanged` / `Resized`, and on a 1 s check of `available_monitors()` during a run, move the bar to bottom-centre of the primary work area if its rect no longer meets any monitor (AC-M03.N1, ≤ 1 s). Log `displayChanged`.

Tests: Rust unit tests for the layout key and the "rect off every monitor → move" clamp. A `--selftest` row that the bar config is non-activating (macOS: style mask contains NonactivatingPanel; Windows: `GWL_EXSTYLE & WS_EX_NOACTIVATE`). The owner hands-on checks 1, 2, 4, 6 and 7 stay manual.

### Updated top 5

1. **F06-3 + N1 + N2 + N3**: the non-activating bar (panel / `WS_EX_NOACTIVATE`, `acceptFirstMouse`, show without activating, full-screen Spaces). Without these, every bar click and, on Windows, every capture in demo mode takes the keyboard away from the app under test.
2. **F06-1**: focus is given back after the Fail/Blocked/Skip panel.
3. **F06-2 + N5**: Esc after Focus bar releases focus, and a focus ring is visible in focus mode.
4. **F06-12 (position part) + N4**: remembered position, back on screen after an unplug, and no snap-back on every panel.
5. **F06-4**: the toast pauses on hover and no longer covers the count and Finish.

### Docs impact for the new Fix-now items

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan |
| --- | --- | --- | --- | --- | --- |
| F06-3/N1/N2/N3 | §4 "The capture bar": "Clicking the bar never takes the keyboard from your app. The bar stays on top of full-screen apps." | Capture bar Behaviour: mark non-activating as built. EC-4.16 and AC-M03.2 verified manually. | Fixed: the bar no longer takes focus; one click is enough on macOS; it shows over full-screen apps | `window_mode`: bar is non-activating; panel takes focus and gives it back | Manual: AC-M03.2 50-click check on Mac and Windows, capture with protection off, full-screen Chrome; selftest row |
| N4 + F06-12 (position) | §4: "Drag the bar where you want it; it opens there next time on the same screens." | Build status M3 → Partial (pill, fade, snap, pulse Later); EC-4.09 | Added: the bar remembers its position and comes back after a monitor is unplugged | `window_mode`: position kept across panel; new prefs key for bar positions | Rust unit tests (layout key, clamp); manual EC-4.09 |
| N5 | – | Accessibility: focus visible in bar focus mode | Fixed: focus ring after Focus bar / Result menu | – | UI test: click a button, Focus bar hotkey, focused element has a visible outline |
| N6 | §12 Troubleshooting: "Errors stay on the bar until you capture again or close them." | Screen states: Capture bar Error stays until dismissed | Fixed: bar errors no longer disappear after 6 s | – | UI test: disk full error still shown after 7 s; ✕ clears it |
| N7 | – | Accessibility: step change announced | Added: screen readers hear the step number and status | – | UI test: `role=status` text after Pass is "Step 2 of 5, Not run"; count has a text name |
| N8 | – | Accessibility: forced colours | Fixed: bar buttons visible in High Contrast | – | UI test with `forcedColors: 'active'`: buttons have a non-none border |

### Final ranked Fix-now list (for the fixers)

1. **F06-3 + N1 + N2 + N3**: non-activating bar per the implementation note (macOS `tauri-nspanel` panel + `acceptFirstMouse`; Windows `set_focusable(false)` + `SW_SHOWNOACTIVATE`; Spaces and full-screen collection behaviour).
2. **F06-1**: release focus after panel Save, Cancel and Esc, and after Log/Link bug close. On macOS with the panel: `resign_key_window`.
3. **F06-2**: Esc after Focus bar calls `bar_release_focus`.
4. **N5**: visible focus ring in bar focus mode and the Result menu.
5. **N4 + F06-12 (position, AC-M03.N1)**: remembered position per monitor layout, back on screen within 1 s, no snap-back around panels.
6. **F06-4**: toast pauses on hover and focus, and no longer covers the count and Finish.
7. **N6**: bar errors stay until the next success or a ✕.
8. **F06-6**: `BAR_H = 112.0`.
9. **F06-5**: Finish colour #1a7a43 (5.37:1).
10. **N7**: live step announcement and a text name for the image count.
11. **N8**: forced-colours rules for the bar.
12. **F06-7**: "Press Capture or {captureKey}" on an empty planned step.
13. **F06-9**: Try again on the Screen Recording banner, with the step number kept visible.
14. **F06-8**: click or Enter on the step text shows the full step.
15. **F06-13**: PRD SCR-03 layout text matches the code.
16. **F06-16**: tests for all of the above (focus release counts, focus ring, error persistence, live region, forced colours, toast hover, bar size).

Later: F06-10, F06-11, F06-14, F06-15, N9, N10, N11, and the rest of F06-12 (Collapsed pill, idle fade, snapping, count pulse).

## Fix status (19 Dec 2026, F06/F21 fixer)

| Item | Status | Where |
| --- | --- | --- |
| F06-3 + N1 + N2 + N3 | **Fixed** (owner hands-on check still needed) | New `crates/testmate-desktop/src/bar_window.rs`: macOS `tauri-nspanel` 2.1.1 panel (`to_panel` at run start, `to_window` for Full; NonactivatingPanel, level 3 to sit with the region overlay, CanJoinAllSpaces \| FullScreenAuxiliary \| Stationary \| IgnoresCycle; shown with `orderFrontRegardless`; key only when Testmate asks); Windows `set_focusable(false)` + `ShowWindow(SW_SHOWNOACTIVATE)` + `SetWindowPos(HWND_TOPMOST, NOACTIVATE)`. `acceptFirstMouse: true` in `tauri.conf.json`. The selftest row from the implementation note was not added: `--selftest` opens no window; a Rust test reads the window config instead |
| F06-1 | **Fixed** | `bar_release_focus` after panel Save, Cancel/Esc, Log/Link bug close; Panel mode remembers the previous app (`bar_window::remember_previous`); macOS release = `resign_key_window`, with the old hide-app path only as a fallback when the panel stays key |
| F06-2 | **Fixed** | Esc in Focus bar mode calls `bar_release_focus` |
| N5 | **Fixed** | `#bar.kbd` focus ring in Focus bar and Result menu mode |
| N4 + F06-12 (position, AC-M03.N1) | **Fixed** | Position per monitor layout in `bar-position.json` (config folder, max 16 layouts, saved 600 ms after a move); 1 s on-screen check during a run → bottom-centre of the main screen + `displayChanged`; panel grows upward from the bar and the bar returns to its place. Pill, fade, snapping, pulse stay **Later**; PRD M3 → Partial |
| F06-4 | **Fixed** | Toast placed over the step text (stops left of the count), pauses on hover/focus |
| N6 | **Fixed** | Bar errors stay until the next action or a click (✕ cue) |
| F06-6 | **Fixed** | `BAR_H = 112` |
| F06-5 | **Fixed** | Finish #1a7a43 |
| N7 | **Fixed** | `#bar-live` status "Step N of M, status"; count has hidden text "N images for this step" |
| N8 | **Fixed** | `forced-colors` rules for bar buttons, chips, progress |
| F06-7 | **Fixed** | "Press Capture or {captureKey}" in the expected line of an empty planned step |
| F06-9 | **Fixed** | Try again on the permission banner; banner starts right of "Step N/M" |
| F06-8 | **Fixed** | Click / Enter on the step text toggles the full view; Esc and step change close it |
| F06-13 | **Fixed** (docs) | PRD Capture bar Layout, States, Behaviour, Feedback, Focus rule |
| F06-16 | **Fixed** | `ui-tests/tests/f06-f21-bar-window.spec.js` (17 tests, all ★ checked against the HEAD `ui/`), Rust tests in `bar_window.rs` |
| F06-10, F06-11, F06-14, F06-15, N9, N10, N11 | Later | — |
| F06-4 follow-up (owner, 19 Dec) | **Fixed** | The toast over the step text still hid the step and its notes. Toasts and the restore notice now show in a status line under row 2 (rows top-aligned, bar stays 480 × 112); they never cover the step text, count, Finish or row 2. `ui/app.js` placeToast, `ui/styles.css` bar status line, `ui-tests/tests/bar-status-line.spec.js` (12 tests, ★ checked against the earlier `ui/`) |

Screenshots `guide/images/capture-bar.png` and `quick-run-bar.png`: **retaken** in the final sweep at the 480 × 112 bar size (mock UI).

# F08 Capture: full screen, region, Ask each time: feature review

**Feature:** PRD M5 Capture: full screen and region. AC-M05.1 flush within 1 s, AC-M05.2 Testmate absent from the image, AC-M05.3 all screens, AC-M05.4 region reuse rule, AC-M05.5 5 s toast with Undo, AC-M05.N1 black-image warning. Also covers the built extras: Ask each time, Same region every time, ⋯ Region, Which screen, and the "Hide Testmate from screenshots" protection.
**Reviewed:** 19 Dec 2026. The mock UI (ui-tests/tests/mock-backend.js) and the region overlay (ui/region.html with a mocked invoke over a "Demo Store" backdrop) were run in Chrome via Playwright. The Rust capture path was read and benchmarked in a scratch copy of the workspace. Real screens were not used: see [Owner hands-on checks](#owner-hands-on-checks-real-app-only).

## Summary

Capture is the core action: one key per step and the evidence is saved. The capture path is fast. The Rust part (encode, black check, hash, write, fsync, log) takes about 18–22 ms per Retina or 4K screen, far inside the 1 s budget. The overlay, the Ask chooser and the warnings all work from the bar buttons.

The two biggest problems are on paths that the mock does not exercise:
- **A Capture hotkey gives no feedback at all.** The backend emits `capture-result`, but the UI never listens for it (shot 18). After the most common action in the product, the tester gets no "Saved" toast, no Undo, no black or duplicate warning, and no error when the capture failed (Screen Recording off, disk full).
- **"Capture now" in the Fail panel breaks with Ask each time.** It shows "Cannot read properties of null (reading 'run')" (shot 29).

![Region capture after the F08 fixes: the overlay shows the frozen Demo Store picture (cart menu still open), a dragged box, then a box placed and moved with the arrow keys and Enter](F08/region.gif)

[Watch the full video (MP4)](F08/region.mp4)

<video controls width="800" src="F08/region.mp4"></video>

Other clips:
- **Bar capture**: Capture, "Saved Fig 1.1", a second capture, Undo, then ⋯ → Region. [capture-bar.mp4](F08/capture-bar.mp4) · ![Bar capture](F08/capture-bar.gif)
- **Ask each time**: F captures the full screen, Esc cancels, the hotkey (`capture-ask`) opens the chooser, and R picks a region. [ask.mp4](F08/ask.mp4) · ![Ask each time](F08/ask.gif)

<video controls width="520" src="F08/capture-bar.mp4"></video>

<video controls width="520" src="F08/ask.mp4"></video>

## Screenshots

All shots are in `docs/review/F08/` and use Mac labels unless noted.
- Bar shots are 520x150; shot 12b is the real bar size, 480x112.
- Settings shots are 920x900.
- Overlay shots are 920x680, with a Demo Store backdrop because the real overlay is transparent.
- The bar is dark in both themes (`--bar`), so its light and dark shots look alike.

| # | State | Light | Dark |
| --- | --- | --- | --- |
| 01 | Settings → Capture, default: Full screen, protection on | 01-settings-full-default-light.png | 01-settings-full-default-dark.png |
| 02 | Selected region: Draw the region every time | 02-settings-region-draw-light.png | 02-settings-region-draw-dark.png |
| 03 | Same region every time, none drawn yet ("No region yet: …") | 03-settings-region-fixed-none-light.png | 03-settings-region-fixed-none-dark.png |
| 04 | Same region saved: "Saved region: 1440 × 900 px" + Draw again | 04-settings-region-fixed-saved-light.png | |
| 05 | Ask each time chosen | 05-settings-ask-light.png | 05-settings-ask-dark.png |
| 06 | Bar before the first capture | 06-bar-before-capture-light.png | 06-bar-before-capture-dark.png |
| 07 | After Capture: "Saved Fig 1.1", thumbnail, Undo | 07-bar-saved-toast-light.png | 07-bar-saved-toast-dark.png |
| 08 | Ask chooser: "Capture: Full screen [F] · Region [R] · Cancel" | 08-bar-ask-chooser-light.png | 08-bar-ask-chooser-dark.png |
| 09 | Ask chooser, Tab → focus ring on Region | 09-bar-ask-tab-region-light.png | |
| 10 | ⋯ menu with ⌗ Region | 10-bar-menu-region-light.png | |
| 11 | Duplicate: "Same as the previous screenshot" + Remove | 11-bar-duplicate-warning-light.png | |
| 12 | Almost-black warning with Remove and Keep | 12-bar-black-warning-light.png | 12-bar-black-warning-dark.png |
| 12b | Same warning at the real 480x112 bar: it covers the whole top row | 12b-bar-black-warning-480x112-light.png | |
| 13 | Disk full: red banner over the step row | 13-bar-disk-full-light.png, 13b-bar-disk-full-520x300-light.png | |
| 14 | Saved, low disk: the warning is hidden under the Saved toast | 14-bar-low-disk-warning-light.png | |
| 15 | Screen Recording off: inline row + Open pre-check (focus moved there) | 15-bar-screen-recording-off-light.png | |
| 16 | OS capture error: banner says "run the pre-check from Home", no Retry | 16-bar-os-error-light.png | |
| 17 | Region cancelled with Esc: no change, focus lost to the page body | 17-bar-region-cancelled-light.png | |
| 18 | Hotkey capture failed (`capture-result` ok:false): nothing shown | 18-bar-hotkey-capture-error-ignored-light.png | |
| 19 | Windows: bar before the first capture | 19-bar-before-capture-win-light.png | |
| 20 | Keyboard focus on Capture | 20-bar-focus-capture-light.png | |
| 21 | Region overlay: dimmed screen, help pill | 21-region-overlay-start.png | |
| 22 | Dragging: box with size label "560 × 340" | 22-region-overlay-drawing.png | |
| 23 | Last box reusable: "Enter reuses the last box" | 23-region-overlay-enter-hint.png | |
| 24 | Enter: last box drawn and sent | 24-region-overlay-enter-reused.png | |
| 25 | Box at the top edge: size label flips below | 25-region-overlay-box-at-top.png | |
| 26 | 4 px wide drag: ignored without a word | 26-region-overlay-too-small.png | |
| 27 | `region_select` refused: error replaces the help pill | 27-region-overlay-select-error.png | |
| 29 | Fail panel "Capture now" with Ask each time: "Cannot read properties of null (reading 'run')" | 29-fail-panel-capture-ask-light.png | |

## Persona findings

### Product owner (PM, team lead)

**Works:**
- Three capture modes, a one-off ⋯ Region, and a saved box for repeated shots. This covers what Snagit and ShareX users expect, without a separate tool.
- The black and duplicate warnings protect report quality with one click (11, 12).
- Protection is on by default, so the bar never shows in evidence, and Settings says how to turn it off for demos (01).

**Problems:**
- US-01 ("capture each step with one hotkey") is the headline story, and its feedback loop is broken: hotkey captures show nothing (F08-1). Testers will press the key twice "to be sure" and get duplicates.
- AC-M05.4 asks for a `displayChanged` event. The event kind exists (`testmate-core/src/eventlog.rs:107`) but nothing emits it. A changed screen silently re-asks for the region, or redraws the saved one.
- The PRD capture bar still describes a "Capture ▾" menu with Full, Window and Region. The built product has ⋯ → Region and the Ask each time setting, and the PRD M5 row does not mention Ask each time at all.

**Value ideas:**
- After F08-1, the toast is the trust signal. Show it the same way for every path (button, hotkey, panel).
- Annotate or blur at capture time (a Could). It would answer EC-4.20 better than leaving the image out at upload.

### UI designer (visual, UX writing, accessibility)

**Works:**
- The Saved toast is clear: thumbnail, "Saved Fig 1.1", Undo (07).
- The overlay is minimal: a dim layer, a 2 px blue box, and a size label in physical pixels that flips below at the top edge (22, 25).
- The Ask chooser takes focus on Full screen, F and R work, and Esc puts focus back on Capture (08, 09).
- The Screen Recording row moves focus to "Open pre-check" (15).

**Problems:**
- At the real 480x112 size, a warning toast covers the step text, the count and Finish for 10 s (12b). The PRD says the toast shows *beside* the bar.
- The low-disk warning and the Saved toast share the top edge, so the warning is unreadable (14).
- Error banners cover the step row, vanish after 6 s and offer no Retry (13, 16). EC-4.21 asks for "offer retry". The OS-error text says "run the pre-check from Home", but Home is not reachable without stopping the run.
- The overlay help pill sits on top of the content being selected (22). It should fade while dragging.
- Too-small drags (under 8 px) are ignored silently (26).
- The Ask chooser's Cancel has no "[Esc]" hint, unlike F and R (08).
- "Saved region: 1440 × 900 px" does not name the screen (04).

**Accessibility:**
- The overlay has no keyboard way to make or adjust a box. The PRD says arrow keys nudge 1 px and Shift+arrow 10 px, but arrow keys do nothing (metric below, WCAG 2.1.1).
- The overlay has 0 focusable elements. Its status pill is `role=status`, which is good.
- After Esc on a region, focus lands on `BODY` (17).
- Toast contrast passes AA:

  | Toast | Light | Dark |
  | --- | --- | --- |
  | OK | 5.38:1 | 8.4:1 |
  | Warning | 6.45:1 | 8.74:1 |

- The overlay box border (#5b8cff) against the dimmed area is only about 1.1:1 on a light page. The box reads through the un-dimmed cut-out rather than the line, which works, but a dark or blue page could hide it. Real-screen check.

### Engineer (frontend, backend, performance, security)

**Works:**
- The capture is split well: `decide()` is pure and tested, the engine lock is held only to check and save, and the screen read is off the lock (`commands/capture.rs:168`).
- Opaque shots are written as RGB PNG.
- The black check samples about 200k pixels and takes 0.25 ms on 4K.
- `protect_cached` skips the 50 ms settle wait when protection is already on, so the default path has no sleep.

**Problems:**
- **No `capture-result` listener.** `on_shortcut` → `capture_in_background` emits `capture-result` (`testmate-desktop/src/commands/mod.rs:362-377`), and `docs/dev/ipc-contract.md:105` documents it, but `ui/app.js` only listens to `capture-ask`, `hotkey` and `verify-progress`. The only reason the image count updates after a hotkey capture is the 1 s `run_view` poll (`ui/app.js:1063`).
- **Fail panel Capture crashes on a null outcome.** `ui/app.js:1251` does `run = r.run` without the null check that `barCapture` has. The outcome is null with Ask each time (the backend emits `capture-ask` and the UI ignores it, because `barReady()` is false in the panel) and when a region is cancelled with Esc.
- **No single-capture guard.**
  - Each hotkey press spawns a thread (`commands/mod.rs:363`), so held or repeated keys run captures in parallel (EC-4.18).
  - Overlay windows get no content protection (`commands/region.rs:182`, deliberately, for demos). So pressing Capture while the region overlay is open can put the dim overlay into a full-screen shot.
  - A second Region press fails with "The region overlay could not be opened." (duplicate window label). This needs a real-app check, but the code allows it.
- The region overlay is transparent over the **live** screen, while the saved pixels come from the frozen images taken before it opened. A hover menu, tooltip or animation can differ between what the tester boxes and what is saved (EC-4.16 hover states).
- The region wait times out after 120 s (`REGION_TIMEOUT`) and returns `None`, the same as Esc, so the tester gets no message. With protection off, the bar is hidden for that whole time.
- **Mock drift:**
  - `regionCancel` applies only to an explicit `mode: 'region'`, not to captureMode region;
  - the mock never emits `capture-result`.

  So neither F08-1 nor F08-2 can be caught by the suite.

**Performance (Rust, release, scratch bench, 20 captures each):**

| Screen | PNG size | Encode | Save (hash, write, fsync, event) | Encode + check + save |
| --- | --- | --- | --- | --- |
| 2880x1800 | 688 KB | 7.9 ms | 10.1 ms (p95 13.6) | 18.0 ms (p95 23.0) |
| 3024x1964 | 720 KB | 7.8 ms | 10.1 ms | 18.2 ms (p95 19.2) |
| 3840x2160 | 974 KB | 10.9 ms | 10.5 ms | 21.9 ms (p95 23.9) |

- A 1200x800 region crop, encode and check takes 1.9 ms.
- These times leave out the screen grab (xcap). They also leave out the hide wait, which is at least 150 ms when protection is off and 0 ms when it is on.
- The test image is a tiled UI screenshot, so real PNGs will be somewhat larger and slower to encode.
- AC-M05.1 (1 s p95) has wide headroom on the Rust side.

**Performance (mock UI):**
- Click → toast: 0.6–1.1 ms. `capture-ask` → chooser: 0.6–0.8 ms.
- One capture costs 2 invokes (`run_capture`, `evidence_thumb`).
- The bar polls `run_view` once a second (5 calls in 5 s idle). Once F08-1 lands, the poll can slow down.

**Security:** nothing new.
- Overlay windows load only `region.html`.
- `region_select` and `region_cancel` check that the caller is a live overlay window (`with_overlay`).
- Rects are clamped in `css_rect_to_pixels` and `crop`.

### QA (functional, exploratory, basics checklist)

**Basics checklist:**

| Check | Result |
| --- | --- |
| Empty state | Yes: "Press Capture or ⌘⇧F8" (06); "No region yet" (03) |
| Error for every failure | **No**. Hotkey failures are silent (18); the region timeout is silent; Fail panel + Ask shows a JS error (29) |
| Undo | Yes from the toast (video), **not** for hotkey captures (no toast) |
| Limits | Regions under 8 px are ignored silently (26); the timeout is 120 s |
| Keyboard | Bar and Ask chooser: yes (09, 20). Overlay: Esc and Enter only, no arrows |
| No silent data loss | Yes: an Esc'd region saves nothing, as designed (EC-4.03) |
| One key = one action | Not enforced at run time: repeated Capture presses run in parallel |
| Restart | The saved fixed region survives (user prefs); the last region for Enter does not (memory only), which is fine |

**Exploratory findings:**
- The Ask chooser works from the button and from the `capture-ask` event; F → `{mode:'full'}`, R → `{mode:'region'}`, Esc → 0 captures.
- The Fail panel "Capture now" does not honour Ask each time (29).
- Test-plan rows AC-M05.5 (toast) and spec H2 cover the bar button only; nothing covers the hotkey toast or the panel with Ask.

### Real users

| User | Finding |
| --- | --- |
| New tester, day one | Presses ⌘⇧F8 in the app under test, sees nothing happen, presses again: two identical images, and no duplicate warning, because the warning travels in the ignored event (F08-1). |
| Senior tester | Wants arrow-key nudging and a frozen overlay for hover menus. Wants one Region key that never stacks overlays. |
| QA lead | Needs proof that the bar is never in evidence (AC-M05.2). This can be checked only on real screens; see the hands-on list. |
| IT admin | Remote Desktop and Citrix black frames are flagged (EC-4.11), but the warning does not reach the tester on the hotkey path. |
| Developer reading the report | Region shots keep full physical resolution (1.9 ms crop), so text stays sharp. |
| Auditor | The mode ("region") is recorded per image. A changed display is not logged (`displayChanged` missing), so a re-drawn fixed region leaves no trace. |

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F08-1 | Hotkey captures show no toast, Undo, warning or error: the UI never listens to `capture-result` (18) | PO, QA, all users | H | S | `listen('capture-result')` in app.js. On ok, run the same code as `barCapture` (set `run`, `renderBar`, `captureToast`, `warning`). On error, run the same Screen Recording row / `showError` path. Mock: emit `capture-result` from a test helper; add UI tests | Fix now |
| F08-2 | Fail panel "Capture now" with Ask each time (or a cancelled region) throws "Cannot read properties of null" (29) | QA, new tester | H | S | Null-check like `barCapture`. With Ask each time, show the F/R/Cancel chooser in the panel's nudge row, or pass the bar's choice | Fix now |
| F08-3 | No one-capture-at-a-time guard: repeated keys capture in parallel, Capture during the overlay can save the dim overlay, a 2nd Region fails | Eng, QA, senior tester | M | S | An `AtomicBool` "capturing" in `AppState`, checked in `capture_in_background` and `run_capture`. Ignore (or queue one) press while busy | Fix now |
| F08-4 | Region overlay has no keyboard: PRD arrows (1 px / Shift 10 px) not built; 0 focusable elements | A11y, senior tester | M | M | In region.js: arrows move or resize the current or last box, Enter confirms, Esc cancels; add the hint to the pill | Fix now |
| F08-5 | `displayChanged` never logged (AC-M05.4, EC-4.05); a fixed region is silently redrawn | Auditor, PO | M | S | Emit `DisplayChanged` when the last or fixed box no longer fits; the overlay pill says "The screen changed. Draw the region again." | Fix now |
| F08-6 | Error banner covers the step row, clears after 6 s, has no Retry; the OS-error text points to Home (13, 16) | UI, QA | M | S | Keep the banner until the next action; add Retry (re-run the same mode); text: "The screen could not be captured: … Try again, or open the pre-check." with an Open pre-check button | Fix now |
| F08-7 | Low-disk warning hidden under the Saved toast (14) | UI, QA | M | S | Put the warning in the toast ("Saved Fig 1.1 · Disk almost full") or show the toast below the warning | Fix now |
| F08-8 | Warning toast covers the whole top row of the 480x112 bar for 10 s (12b) | UI | M | S | Shorter visible text ("Almost all black: protected content?") with the full sentence in `aria-label`/title; keep Remove and Keep | Fix now |
| F08-9 | Mock drift: `regionCancel` ignores captureMode region; no `capture-result` emit | QA, Eng | M | S | Align the mock with `decide()` and `on_shortcut`; add specs for F08-1 and F08-2 | Fix now |
| F08-10 | Region timeout (120 s) and Esc give no feedback; focus lands on BODY after Esc (17) | UI, QA | L | S | Timeout: toast "Region timed out. Nothing was captured." Esc: focus back to Capture (button path) | Fix now |
| F08-11 | PRD bar text describes "Capture ▾ (Full, Window, Region)"; M5 omits Ask each time and Same region | PO | L | S | Update PRD "Capture bar" and the M5 row to match what was built | Fix now |
| F08-12 | Overlay shows the live screen, but the saved image is the frozen one (hover menus can differ) | Eng, senior tester | M | M | Paint the frozen image into each overlay (as Snagit and ShareX do) | Owner decision |
| F08-13 | Overlay help pill covers the area being boxed; tiny drags ignored silently (22, 26) | UI | L | S | Fade the pill while dragging; on a tiny drag, pill says "Drag a larger box" | Later |
| F08-14 | Ask chooser: Cancel has no "[Esc]" hint; no default emphasis (08) | UX writer | L | S | "Cancel [Esc]"; style Full screen as the default | Later |
| F08-15 | "Saved region: W × H px" does not name the screen (04) | UX writer | L | S | "Saved region: 1440 × 900 px on Built-in Retina Display" | Later |
| F08-16 | 1 s `run_view` poll on the bar (60 IPC/min) only papers over missing events | Eng (perf) | L | S | After F08-1, poll every 5 s or only on window focus | Later |
| F08-17 | All screens: one toast for several images; which Fig numbers? | QA lead | L | S | Toast "Saved Fig 1.1–1.2 (2 screens)" | Later |

## Docs impact

These docs must change when each Fix-now item lands.

| ID | Docs to update |
| --- | --- |
| F08-1 | USER-GUIDE §4 "After each screenshot" (say the toast also follows a hotkey capture; no text change if it already reads generally) and §12 "A hotkey does nothing" (a failed hotkey capture now shows its error); PRD AC-M05.5 note "button, hotkey and panel"; CHANGELOG; ipc-contract line 105 (`capture-result` payload `{ok, outcome}` / `{ok:false, error}` is now consumed by the UI); test-plan AC-M05.5 row (add hotkey path) |
| F08-2 | USER-GUIDE §5 "The Fail panel" (Capture now follows Ask each time); CHANGELOG; test-plan (new row: Fail panel Capture with Ask each time and with a cancelled region) |
| F08-3 | PRD EC-4.18 (presses while a capture runs are ignored); CHANGELOG; test-plan EC-4.18 row (integration); USER-GUIDE §12 "Known limits" if presses are dropped rather than queued |
| F08-4 | USER-GUIDE §4 "What gets captured" (arrow keys nudge the box, Shift+arrow 10 px); PRD "Capture bar → Region" (status: built); CHANGELOG; test-plan (overlay keyboard row) |
| F08-5 | PRD AC-M05.4 / EC-4.05 status; CHANGELOG; ipc-contract (event log `displayChanged`); test-plan EC-4.05; USER-GUIDE §11 Capture "Same region every time" (what happens when the screen changes) |
| F08-6 | USER-GUIDE §12 Troubleshooting (capture error with Retry); PRD EC-4.21 status; CHANGELOG; test-plan EC-4.21 |
| F08-7 | USER-GUIDE §12 "Disk almost full" (warning shown with the Saved message); CHANGELOG; test-plan (low-disk warning visible) |
| F08-8 | USER-GUIDE §4 "After each screenshot" (quoted black-image text changes) and §12 "My screenshot is black"; CHANGELOG; test-plan AC-M05.N1 UI row |
| F08-9 | test-plan (mock-alignment note); none user-facing |
| F08-10 | USER-GUIDE §4 "What gets captured" (Esc and the 2-minute timeout capture nothing); CHANGELOG; test-plan EC-4.03 |
| F08-11 | PRD "Capture bar" bullets and M5 row only |

No item changes the extension docs.

## Owner hands-on checks (real app only)

The mock cannot show any of these. Each needs the installed app on real screens.

1. **Retina:** region on a 2x display. The size label shows physical px, and the saved PNG matches the box exactly (no 1 px offset, no half-scale).
2. **Multi-monitor with mixed scaling (100% + 150%):** a region on the secondary screen, and a monitor left of or above the main one (negative origins) (EC-4.06, EC-4.07).
3. **All screens:** one image per monitor at native scale (AC-M05.3). Note what the toast says.
4. **AC-M05.2 with protection on and off:** the bar, toast and overlay are absent from the image. With protection off, the bar's hide/show flicker is acceptable.
5. **Concurrency (F08-3):** hold ⌘⇧F8; press Capture while the region overlay is open; press Region twice.
6. **Hotkey feedback (F08-1):** press ⌘⇧F8 in another app and confirm that no toast appears today.
7. **Display change:** with Same region every time, change resolution or unplug a monitor, then press Capture (EC-4.05, EC-4.09).
8. **macOS full-screen app / Spaces / Stage Manager** (EC-4.10); DRM video → black warning (EC-4.14).
9. **Key → saved timing on a real 4K or Retina screen:** check the 1 s p95 in AC-M05.1, including the xcap grab.

## Metrics

| Measure | Value |
| --- | --- |
| Screenshots | 38 (8 states in light and dark, plus 22 extra states) |
| Videos | 3: capture-bar 12.0 s, ask 11.9 s, region (draw + Enter) 9.6 s |
| Rust capture path (encode + black check + save), median | 18.0 ms (2880x1800), 18.2 ms (3024x1964), 21.9 ms (3840x2160); p95 ≤ 24 ms |
| Rust save alone (hash, write, 3 fsyncs, event) | 10.1–10.5 ms median |
| Region crop + encode + check (1200x800) | 1.9 ms |
| Black check (4K, sampled) | 0.23–0.25 ms |
| Click Capture → toast visible (mock) | 0.6–1.1 ms (5 runs) |
| `capture-ask` → chooser visible (mock) | 0.6–0.8 ms |
| Invokes per capture | `run_capture` 1, `evidence_thumb` 1 |
| `run_view` polls on an idle bar | 1 per second |
| Event listeners registered by the UI | 3 (`capture-ask`, `hotkey`, `verify-progress`); `capture-result` missing |
| Toast contrast | OK 5.38 (light) / 8.4 (dark); warning 6.45 / 8.74 |
| Media sizes | capture-bar.mp4 39 KB, .gif 309 KB; ask.mp4 48 KB, .gif 396 KB; region.mp4 49 KB, .gif 267 KB; folder total 2.7 MB |
| Guide clips | docs/guide/videos/F08-region.mp4/.gif, F08-ask.mp4/.gif |
| Capture scripts | scratchpad review/f08.js (port 4498), f08probe.js (Fail panel), f08/bench.rs (Rust bench in a workspace copy) |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass. Mock UI on port 4509 (script `scratchpad/review/p2f08.js`, plus `p2f08d.js` for a slow-capture double-click check). Code traced in `crates/testmate-desktop/src/commands/{mod,capture,region}.rs` and `ui/app.js`, `ui/region.js`. No fixes had landed for F08 when this pass ran (`capture-result` still has no listener).

New shots, all in `docs/review/F08/`:

| Shot | What it shows |
| --- | --- |
| pass2-01-hotkey-capture-toast-still-fig1-light.png | A hotkey capture saved Fig 1.2, but the toast still says "Saved Fig 1.1" |
| pass2-02-undo-hotkey-removed-wrong-image-light.png | The Undo hotkey then removed **Fig 1.1** (`evidence_remove {evidenceId: ev-7}`), not the new Fig 1.2 (ev-8) |
| pass2-03-panel-hotkey-ask-dropped-light.png | Fail panel open, Ask each time, Capture hotkey (`capture-ask`): nothing happens |
| pass2-04-ask-chooser-zoom200-dark.png | 200% zoom (240x56): "Full sc…", "Regio…": the [F]/[R] hints are cut off |
| pass2-05-saved-toast-zoom200-dark.png | 200% zoom: the Saved toast covers the whole top row, Finish included |
| pass2-06-ask-forced-colors-light.png | Forced colors + reduced motion: the focus ring stays visible (2 px solid); Esc returns focus to Capture |

### F08-1 traced end to end

1. `on_shortcut` (`testmate-desktop/src/commands/mod.rs:404`) gets the key. For `capture` / `region` during a recording run it calls `capture_in_background(app, region)` (`mod.rs:417-418`).
2. `capture_in_background` (`mod.rs:384-399`) spawns a thread and runs `do_capture(&app, None)` (`commands/capture.rs:168`) or `region_by_setting` (`commands/region.rs:247`).
3. It emits `capture-result` (`CAPTURE_EVENT`, `mod.rs:35`) with one of:
   - `{ ok: true, outcome: CaptureOutcome }`. `CaptureOutcome` (`session.rs:583`, camelCase) = `{ run: RunView, toast: "Saved Fig 1.2", warning: string|null, duplicateOf: uuid|null, mostlyBlack: bool, evidenceId: uuid }`. This is the same object `run_capture` returns to `barCapture`.
   - `{ ok: false, error: string }`. `error` is `AppError::to_string()`, the same text the UI gets from a failed `invoke` (`AppError` serializes as `to_string()`, `session.rs:160`), so the `/screen recording/i` test in `barCapture` works on it unchanged.
   - Nothing when a region was cancelled or timed out (`Ok(None)`), and nothing when the mode is Ask each time: `do_capture` emits `capture-ask` instead (`capture.rs:176`).
4. The UI registers only `verify-progress` (`ui/app.js:43`), `capture-ask` (`ui/app.js:791`), `hotkey` (`ui/app.js:1026`), `hotkey-check` (`ui/hotkeys.js:274`) and `jira-progress` (`ui/jira.js:360`). **No `capture-result` listener.** Confirmed.
5. The only trace of the capture in the UI is the 1 s `run_view` poll (`ui/app.js:1051-1078`). It runs only when `current === 'bar'` and the bar row is `main`. So with the Fail panel, the ⋯ menu or the Ask row open, even the image count does not update.

**Where the UI should subscribe:** in `ui/app.js` next to `listen('capture-ask', …)` (line 791), as `listen('capture-result', onCaptureResult)`.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F08-1 | **Confirmed, underrated in scope** | Trace above. It also breaks the Undo hotkey, which removes the wrong image (new F08-18), and leaves the Fail panel's "no image yet" nudge stale (new F08-20). Line refs: `mod.rs:383-399` (not 362-377); ipc-contract line 110 (not 105) |
| F08-2 | Confirmed | Probe C: Ask → `run_capture {}` → null → "Cannot read properties of null (reading 'run')". The region-Esc path is confirmed by code only: `region()` maps `Cancelled` to `Ok(None)` (`region.rs:262`), so `run_capture` returns null; the mock cannot show it (F08-9). Line ref is `ui/app.js:1258-1264` now |
| F08-3 | **Confirmed, underrated (M → H)** | AC-M05.1 says the PNG is saved "before the next capture is accepted", and EC-4.18 says "separate presses are all saved, in order". Each hotkey press spawns its own thread (`mod.rs:385`), so Fig order follows who wins the engine lock, not the press order. The overlay is in a parallel full shot: `open_overlay` sets no content protection and is always on top (`region.rs:163-189`). A 2nd Region press fails on the duplicate `region-0` label and returns "The region overlay could not be opened.", which today is silent (F08-1). The **bar button itself is guarded**: `act()` plus `disabled` gave 1 `run_capture` for a triple click + Enter + Space with a 300 ms capture (`p2f08d.js`). So the risk is hotkeys, and hotkey plus button |
| F08-4 | Confirmed | `ui/region.js` handles only Esc and Enter; PRD line 375 promises arrows |
| F08-5 | Confirmed | `DisplayChanged` exists only as an enum value (`testmate-core/src/eventlog.rs:107`) and a no-op match arm (`run.rs:945`) |
| F08-6 | Confirmed | `showError` clears bar errors after 6 s (`ui/app.js:91`); no Retry |
| F08-7 | Confirmed (shot 14) | Not re-measured |
| F08-8 | Confirmed | It is worse at 200% zoom: the toast also covers Finish (pass2-05) |
| F08-9 | Confirmed | Probe C: `captureMode: region` + `regionCancel: true` still saves "Fig 1.1" in the mock |
| F08-10 | Confirmed (code) | Esc and the 120 s timeout both end in `Ok(None)` (`region.rs:8`, `:131`, `:139`) |
| F08-11 | Confirmed | PRD line 373 still says "Capture ▾" |
| F08-12 | Confirmed, **now Fix now** | The PO decided that the overlay shows the frozen image |
| F08-13 | Confirmed | No change |
| F08-14 | **Overrated** | `#ask-cancel` already has `aria-keyshortcuts="Escape"` (`ui/index.html:450`), so screen readers get it. The gap is visual only |
| F08-15 | Confirmed | No change |
| F08-16 | Confirmed | The poll does not even cover the panel, menu or Ask rows (see trace step 5) |
| F08-17 | Not re-checked | Needs several real screens |

**Counts:** 14 confirmed, 2 underrated (F08-1 scope, F08-3 M → H), 1 overrated (F08-14), 0 wrong, 1 not re-checked. F08-12 moved to Fix now on the PO decision.

### New findings

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F08-18 | **The Undo hotkey removes the wrong image.** `undoLast()` (`ui/app.js:987`) clicks the Undo button of whatever capture toast is showing. A hotkey capture shows no toast, so within 5 s of a button capture the Undo hotkey removes that earlier image and keeps the new one (pass2-01, pass2-02: Fig 1.1 removed, Fig 1.2 kept). Otherwise it says "Nothing to undo". This is silent loss of the wrong evidence | QA, all users | H | S (comes with F08-1) | F08-1 replaces the toast with the new capture's, so Undo targets it. Add a spec: button capture → hotkey `capture-result` → Undo hotkey → `evidence_remove` gets the new ID | Fix now |
| F08-19 | The Capture hotkey with Ask each time while the Fail/Blocked panel is open: `capture-ask` is dropped (`askCapture` returns when `!barReady()`, `ui/app.js:761`), so nothing happens (pass2-03) | QA, new tester | M | S | Fold into F08-2: the panel shows the same Full screen / Region chooser for `capture-ask` | Fix now |
| F08-20 | After a hotkey capture with the panel open, the "No image yet" nudge stays, because `refresh()` runs only on the bar | QA | M | S | Fold into F08-1: the handler calls `renderPanelNudge()` when `current === 'panel'` | Fix now |
| F08-21 | With protection off, a full capture and a region capture can overlap. The full capture's `show_main` can run before the region's `freeze_all`, so the bar lands in the region image (AC-M05.2). The region's `hide_main` also returns `was_visible=false`, so the bar can stay hidden | Eng | M | S (comes with F08-3) | The serial capture worker in F08-3 removes the overlap | Fix now |
| F08-22 | Capture and Region hotkeys with no recording run do nothing, with no message (`mod.rs:415`) | New tester | L | S | A system notification "Start a run first", or show Home | Later |
| F08-23 | At 200% zoom the Ask chooser cuts "Full screen [F]" to "Full sc…", and the [F]/[R] hints are lost (pass2-04) | A11y | L | S | Short labels at narrow widths ("Full [F]", "Region [R]"); keep `aria-keyshortcuts` | Later |
| F08-24 | The disk limits disagree: PRD EC-1.08 says warn under 200 MB and block under 50 MB; `ipc-contract.md:111` says 100 MB and 20 MB | PO | L | S | Make the PRD match the built limits | Later (docs) |

### Implementation notes for the High items

**F08-1 (+F08-18, F08-20): listen to `capture-result`**
- `ui/app.js`: take the tail of `barCapture` (from `run = r.run` to `showNotice()`) into `applyCapture(r)`:
  - set `run = r.run`;
  - `renderBar()` when on the bar, `renderPanelNudge()` when on the panel;
  - `captureToast(r)`, then `if (r.warning) showError(r.warning)`, then `showNotice()`.
- Add `listen('capture-result', (p) => …)` next to line 791:
  - Ignore it unless `run` is set and `p.outcome?.run?.runId === run.runId`.
  - On `p.ok`, call `applyCapture(p.outcome)`.
  - On `!p.ok`, if `/screen recording/i` matches `p.error` and the bar is showing, use the same `#bar-perm` row as `barCapture`. Do **not** move focus on a hotkey path, because the tester is in another app. Otherwise call `showError(p.error)`.
- Do not take focus and do not call `bar_release_focus`; the toast is `role=status` and is enough.
- The `#toast` element is global (`ui/index.html:624`), so it works on the panel too.
- Mock: add a test helper that does what Rust does: `run_capture` and then `__MOCK_EMIT__('capture-result', {ok:true, outcome})`, plus an `{ok:false, error}` variant.
- Specs:
  - the hotkey toast shows Fig 1.2;
  - the Undo hotkey removes the new ID;
  - a Screen Recording error shows the perm row without taking focus;
  - another error shows `.error`;
  - a `runId` mismatch is ignored;
  - with the panel open, the nudge hides.
- Once this lands, the 1 s poll can slow down (F08-16).

**F08-2 (+F08-19): Fail panel "Capture now"**
- `ui/app.js:1258`: after `invoke`, add `if (!r) { $('panel-capture').focus(); return; }`.
- With `captureMode === 'ask'`, the button must not call `run_capture` with no mode. Show an inline chooser in `#panel-noimg`: "Full screen [F] · Region [R] · Cancel [Esc]". It calls `run_capture {mode}`. You can reuse the bar's `askChose` logic with a `target` of panel.
- `listen('capture-ask')`: when `current === 'panel'`, open that panel chooser instead of returning.
- Specs:
  - panel + ask: the chooser appears and F captures `{mode:'full'}`;
  - panel + region + Esc: no error, focus back on Capture now;
  - panel + `capture-ask` event: the chooser appears.
- Mock fix (F08-9): `regionCancel` must also apply when `mode` is undefined and `captureMode === 'region'`.

**F08-3 (+F08-21): one capture at a time, presses kept in order**
- The PRD asks for order, not dropping (EC-4.18), so a plain `AtomicBool` that ignores presses is not enough.
- Add **one capture worker thread** that owns an `mpsc` channel, in `AppState` or a `OnceLock`:
  - `capture_in_background` sends `Job::Hotkey{region}`;
  - `run_capture` sends `Job::Ui{mode, reply: oneshot}` and waits on the reply in `spawn_blocking`.
  - The worker runs the jobs one by one, so they run in FIFO press order, and the bar hide/show and freeze never overlap.
- **Auto-repeat:** keep a `down` flag for each shortcut. Set it on `Pressed` and clear it on `Released`, and ignore a `Pressed` while it is down. `on_shortcut` drops `Released` today (`mod.rs:405`), so handle that state too.
- **A Region press while a region session is open** (`state.region` is `Some`): drop it, and focus the existing overlay (`region-0`) rather than queueing a second overlay.
- **A Full press during the overlay** waits in the queue until the overlay closes. That is correct, because the dim layer is then gone. It may wait up to 120 s.
- Tests: a Rust unit test with a fake capturer:
  - 3 queued jobs give Figs in send order;
  - a repeat `Pressed` without `Released` is ignored;
  - a Region press with an open session is dropped.

**F08-12 (PO decision: the overlay shows the frozen image)**
- `region_capture` (`region.rs:96`) already holds `frozen` before it opens the overlays.
- Encode each frozen display once into a fast format, in parallel threads per display: JPEG q≈85, or PNG with fast compression. A 4K PNG encode is about 11 ms, from the pass-1 bench.
- Keep the bytes in `Overlay` (add `frame: Arc<Vec<u8>>`).
- Add a `region_frame` command that checks the caller with `with_overlay` and returns `tauri::ipc::Response::new(bytes)` (raw bytes, no base64).
- `ui/region.js`:
  - before the first paint, fetch the frame;
  - make a Blob URL and set it as the body background with `background-size: 100% 100%`, so CSS px map to display points and the existing dim layer and box sit on top;
  - show the box and pill only after the image has loaded.
- Open the window `visible(false)` as now, and call `show()` only after region.js tells the backend the frame is painted (a `region_ready` command), so the live screen never flashes.
- `transparent(true)` can become false.
- Memory note: one 4K RGBA frame is about 33 MB, and it is already held today.
- Retake `docs/review/F08/region.*` and `docs/guide/videos/F08-region.*`. They show a live backdrop, which is no longer how it looks.

### Updated top 5

1. **F08-1 + F08-18 + F08-20**: hotkey captures give no feedback, and the Undo hotkey removes the wrong image.
2. **F08-3 + F08-21**: parallel hotkey captures are out of order, can put the overlay or bar in the image, and a 2nd Region fails.
3. **F08-2 + F08-19**: the Fail panel's Capture now crashes with Ask each time or Esc, and the hotkey Ask is dropped in the panel.
4. **F08-12**: the overlay shows the live screen, not the frozen image that is saved (PO decided: frozen).
5. **F08-4**: the overlay has no keyboard nudge (WCAG 2.1.1, PRD line 375).

### Docs impact for new Fix-now items

| ID | Docs to update |
| --- | --- |
| F08-18 | USER-GUIDE hotkeys section ("Undo removes the last capture, from the button or the hotkey"); test-plan, new row "Undo hotkey after a hotkey capture"; CHANGELOG |
| F08-19 | Same as F08-2: USER-GUIDE §5 "The Fail panel" (Capture now and the Capture key ask Full screen / Region in the panel too); test-plan row |
| F08-20 | None user-facing; test-plan row under AC-M05.5 |
| F08-21 | None beyond F08-3 (PRD EC-4.18, test-plan EC-4.18, CHANGELOG) |
| F08-12 | USER-GUIDE §4 "What gets captured" (the overlay shows a still picture of the screen from the moment you pressed the key; that picture is what gets saved); PRD "Capture bar → Region" bullet; CHANGELOG; retake region.mp4/.gif in docs/review/F08 and docs/guide/videos |

### Final ranked Fix-now list (for the fixers)

| Rank | ID(s) | Impact | Effort | Owner area |
| --- | --- | --- | --- | --- |
| 1 | F08-1 + F08-18 + F08-20 | H | S | UI + mock + specs |
| 2 | F08-2 + F08-19 | H | S | UI + mock + specs |
| 3 | F08-3 + F08-21 | H | M | Backend (`commands/mod.rs`, `capture.rs`, `region.rs`) |
| 4 | F08-12 | M-H | M | Backend `region.rs` + `ui/region.js` |
| 5 | F08-9 | M | S | Mock (needed so 1 and 2 stay fixed) |
| 6 | F08-4 | M | M | `ui/region.js` |
| 7 | F08-5 | M | S | Backend + overlay pill |
| 8 | F08-6 | M | S | UI |
| 9 | F08-7 | M | S | UI |
| 10 | F08-8 | M | S | UI |
| 11 | F08-10 | L | S | UI + backend (timeout message) |
| 12 | F08-11 | L | S | PRD |

Later: F08-13, F08-14 (visual only), F08-15, F08-16 (after F08-1), F08-17, F08-22, F08-23, F08-24.

## Fixes (19 Dec 2026)

All Fix-now items are done. Tests: `ui-tests/tests/capture-f08.spec.js` (21 tests; all 19 ★ fail on the old `ui/` with the new mock), `run.spec.js` (low disk, disk full), Rust `commands/queue.rs`, `commands/region.rs`, `session/tests.rs`. New shot: `F08/fix-region-keyboard-frozen.png`. The region clips (`F08/region.*`, `docs/guide/videos/F08-region.*`) were retaken: frozen frame with a cart menu still open, a drag, then a box placed and moved with the arrow keys.

| ID | Status | What changed |
| --- | --- | --- |
| F08-1 | Fixed | `listen('capture-result')` → `applyCapture` (same toast, Undo, warnings as the button); errors go to the capture banner without taking focus; a different `runId` is ignored |
| F08-18 | Fixed | The hotkey capture's own toast replaces the old one, so the Undo hotkey removes the new image |
| F08-20 | Fixed | `applyCapture` calls `renderPanelNudge()` on the panel |
| F08-2 | Fixed | `panelCapture`: null (cancelled region) is no error and focus returns to Capture now; Ask each time shows a Full screen / Region / Cancel chooser in the panel |
| F08-19 | Fixed | `capture-ask` with the panel open opens the panel chooser; Esc closes only the chooser |
| F08-3 | Fixed | `commands/queue.rs`: one capture worker (FIFO) for keys, bar and panel; `KeyGate` ignores auto-repeat until Released (or 1.5 s without a repeat); a Region key with an overlay open focuses it |
| F08-21 | Fixed | Comes with F08-3: captures never overlap |
| F08-12 | Fixed | Frozen displays are encoded to JPEG in parallel (about 45 ms for 4K, release); `region_frame` serves the bytes, `region.js` paints them under the dim layer and calls `region_ready`, which shows the window (fallback show after 1.5 s). CSP `img-src` gains `blob:` |
| F08-9 | Fixed | Mock: `regionCancel` with Selected region and no mode; `captureError`; `__MOCK_HOTKEY__` mirrors `on_shortcut` (capture-result, capture-ask, capture-no-run) |
| F08-4 | Fixed | Arrow key places a box (last reusable box, else the middle half), arrows 1 px, Shift 10 px, Alt resizes, Enter captures; the pill explains it |
| F08-5 | Fixed | `displayChanged` logged when the saved fixed box or the last box no longer fits any display; `region_info.displayChanged` → pill "The screen changed. Draw the region again." |
| F08-6 | Fixed | The capture banner (`#bar-perm`) stays until the next action, with Retry (same mode; region for the Region key) and Open pre-check; OS error text "… Try again, or open the pre-check." |
| F08-7 | Fixed | Low disk rides in the toast: "Saved Fig 1.1 · Disk low: 80 MB free" (warning colour, full text for screen readers) |
| F08-8 | Fixed | Visible text "Almost all black: protected content?"; the full sentence is screen-reader text and the tooltip |
| F08-10 | Fixed | Esc returns focus to Capture (button path); the 2-minute timeout is an error "The region selection timed out after 2 minutes. Nothing was captured." with Retry |
| F08-11 | Fixed | PRD "Capture bar" bullets and M5 row match what is built |
| F08-22 | Fixed | Rust emits `capture-no-run` and brings the window forward; the UI asks "Start a quick run?" (Start = quick run with the last tester + capture; no tester → the Quick run form; Cancel/Esc = nothing, focus back) |
| F08-13 to F08-17, F08-23, F08-24 | Skipped (Later) | Not in this batch |

Still needs the real app (owner hands-on list above): hold ⌘⇧F8 for one image, Capture during the overlay, Region twice, the frozen overlay on Retina and on mixed-scale monitors, and the no-run prompt from another app. The EC-4.21 "log the error" part is not built (no run-log entry for a failed capture).

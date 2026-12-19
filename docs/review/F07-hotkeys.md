# F07 review: Hotkeys (PRD M4)

Review date: 19 Dec 2026. Build: section K working tree on top of `2de3510`. Captured from the mock UI (Playwright, Chrome, window 920 × 720, forced Mac and Windows platform). Demo data only. Global keys pressed while another app has focus cannot be tested in a browser; those checks are listed under [Owner hands-on checks](#owner-hands-on-checks).

## What it is and why it matters

Four global keys work from any app: Capture ⌘⇧F8, Region ⌘⇧F9, Result menu ⌘⇧F10 and Show or hide bar ⌘⇧F7 (Ctrl+Shift on Windows). Settings → Capture → Hotkeys lets the tester **Record** or **Clear** a key for all 12 bar actions. A backend rule refuses keys that would break other apps, keys the system keeps, and keys another action already has. On first launch, Home asks the tester to press Capture once and offers ⌘⌥⇧ / Ctrl+Alt+Shift + 7, 8, 9, 0 if the key does not arrive.

Hotkeys are the main promise of Testmate: test without leaving the app under test. If a key silently fails, or a key steals Copy or close-tab from the app under test, the tester goes back to clicking and the product loses its point.

## Videos

![Recording a key: Settings → Capture → Hotkeys, Record on Pass, ⌘C refused, ⌘⇧F8 refused because Capture has it, ⌘⇧F2 accepted, then Clear](F07/hotkeys-record.gif)

[Watch the full video (MP4)](F07/hotkeys-record.mp4): Record and Clear with refusals, 16 s, 204 KB (GIF preview 1.6 MB).

<video src="F07/hotkeys-record.mp4" controls width="800"></video>

![First-launch Capture key check: no key arrives in 10 s, the alternative set is offered, Use these switches the four keys, then Settings shows ⌘⌥⇧8/9/0/7](F07/hotkeys-key-check.gif)

[Watch the full video (MP4)](F07/hotkeys-key-check.mp4): key check fallback, 17 s, 184 KB (GIF preview 1.6 MB).

<video src="F07/hotkeys-key-check.mp4" controls width="800"></video>

## Screenshot gallery

All files are in `F07/`.

| # | State | File(s) |
| --- | --- | --- |
| 01 | Hotkeys list with the 4 defaults, 8 Not set | `01-list-defaults-{mac,win}-{light,dark}.png` |
| 02 | Home: "Check the Capture key" card | `02-key-check-start-{mac,win}-{light,dark}.png` |
| 03 | Key arrived: "✓ ⌘⇧F8 works." | `03-key-check-works-mac-light.png` |
| 04 | 10 s, no key: alternative set offered, focus on **Use these** | `04-key-check-no-key-{light,dark}.png`, `04b-key-check-no-key-win-light.png` |
| 05 | After **Use these**: "✓ Capture key is now ⌘⌥⇧8." (never pressed) | `05-key-check-alt-applied-mac-light.png` |
| 06 | **Use these** fails (Pass has ⌘⌥⇧8): error below the card, wrong advice | `06-key-check-alt-blocked-mac-light.png` |
| 07 | French AZERTY: list shows ⌘⌥⇧_ / Ç / À / È; the offer said 7, 8, 9 and 0 | `07a-azerty-alt-applied-mac-light.png`, `07b-azerty-list-mac-light.png` |
| 08 | Keyboard focus on **Record** | `08-keyboard-focus-record-mac-light.png` |
| 09 | Recording: row tinted, **Press keys…** | `09-recording-mac-light.png` |
| 10 | Modifiers held: ⌘⇧ shown live | `10-recording-modifiers-held-mac-light.png` |
| 11 | ⌘C refused (used by other apps) | `11-refused-common-mac-light.png` |
| 12 | ⌘Q refused (kept by the system) | `12-refused-system-mac-light.png` |
| 13 | ⌥P refused (mock text differs from the backend's "types a character") | `13-refused-alt-letter-mac-light.png` |
| 14 | ⌘⇧F8 refused: already used by Capture. Message spells it ⇧⌘F8 | `14-refused-used-by-capture-mac-light.png`, `14b-…-mac-dark.png` |
| 15 | ⌘⇧F2 accepted: OK, Clear enabled | `15-accepted-mac-light.png` |
| 16 | **Clear**: back to Not set, no confirm, no Undo | `16-cleared-mac-light.png` |
| 17 | Esc cancels recording; Settings stays open | `17-esc-cancels-mac-light.png` |
| 18 | Windows: Ctrl+V refused | `18-refused-common-win-light.png` |
| 19 | Windows: Alt+F4 kept by the system | `19-refused-alt-f4-win-light.png` |
| 20 | Windows: Ctrl+F4 (close tab in browsers and Office) **accepted** | `20-accepted-ctrl-f4-win-light.png` |
| 21 | Same key, two spellings: list ⌘⌥⇧8, message ⌥⇧⌘8 | `21-two-key-orders-mac-light.png` |
| 22 | Recorded key taken by another app: chip "Used by another app" next to the OLD key, which still works | `22-record-conflict-old-key-stays-mac-light.png` |
| 23 | Startup conflict: Home banner "1 hotkey could not be set" | `23-home-banner-conflict-{light,dark}.png` |
| 24 | **Open Settings** lands at the top of Capture; Hotkeys are below the fold | `24-open-settings-lands-top-mac-light.png` |
| 25 | Region row "Used by another app", no **Try again** | `25-conflict-row-mac-light.png` |
| 26 | Home notices: key can't be used any more (**Set key**) and duplicate dropped | `26-home-notices-migrated-dup-mac-light.png` |
| 27 | **Set key** opens Settings with Pass recording at the bottom edge, notice text gone | `27-set-key-opens-record-mac-light.png` |
| 28 | 620 px wide: rows wrap, long refusal text | `28-narrow-620-mac-light.png` |
| 29 | Result menu hotkey: bar shows the single-letter keys | `29-result-menu-bar-mac-light.png` |
| 30 | Capture key set by a `--config` file: no "Overridden by" hint, Record still enabled | `30-config-file-key-not-marked-mac-light.png` |

41 PNGs (3.1 MB), 2 MP4s (388 KB) and 2 GIFs (3.3 MB).

## Persona findings

### Product owner (PM, team lead)

- **Works:**
  - AC-M04.1 is met: 4 defaults, all 12 actions recordable, Record and Clear (01, 15, 16).
  - "One key = one action" is enforced at Record time, in `hotkey_set` and at load (14, 26). This is the basics rule from the 19 Dec incident.
  - The first-launch check with an all-or-nothing alternative set is a good answer to media-key laptops (04, video).
  - The refusal texts teach the rule instead of just saying no (11, 12).
- **Problems:**
  - **Use these** declares success without a test press (05, F07-5). The alternative set can fail for the same reasons as the first.
  - The Home banner sends the tester to the top of a long Capture tab, and nothing points at the broken row (24, F07-4).
  - The key check only tests Capture. Region, Result menu and Show or hide bar are never confirmed (F07-16).
  - Related, already filed: the Capture key with no run does nothing (F04-2, EC-4.01), and the pre-check hotkey row checks the defaults, not the tester's keys (F01-P3).
- **Ideas:**
  - Make "every global key proven once" the goal: after a key change, ask for one press.
  - Add a small "Try your keys" panel in Settings that lights up each row when its key arrives. It reuses the `hotkey-check` event.

### UI designer (visual, UX writer, accessibility WCAG 2.2 AA)

- **Works:**
  - The table is easy to scan: name, key cap, state chip with text (not colour only), Record, Clear (01).
  - The recording row has a clear tint and a pressed button state (09). The live modifier preview is a nice touch (10).
  - Each error sits inside its row (11–14). Dark mode holds up (01 dark, 14b).
- **Problems:**
  - The same key is written two ways on Mac. The key cap says ⌘⇧F8; the backend message says ⇧⌘F8 or ⌥⇧⌘8 (14, 21, F07-3).
  - On AZERTY the key caps show ⌘⌥⇧È / _ / Ç / À, while the offer said "7, 8, 9 and 0" (07b, F07-7).
  - "Used by another app" sits next to a key that still works (22, F07-2).
  - The alternative-set error appears under the card as a generic page error. It says "Press another key", but there is nothing to press (06, F07-6).
  - Windows key caps (Ctrl+Shift+F10) are wider than the 92 px column, so the column misaligns (01 win, F07-14). Mac modifier glyphs are small in the 13 px monospace cap (01, F07-15).
  - A refusal is announced twice by screen readers: the row's `role=alert` and `#hk-live` get the same text (F07-17).
- **Ideas:**
  - Write the rule as two examples, not syntax: "Try ⌘⇧F2 or ⌘⌥⇧K."
  - Keep the pressed key visible after a refusal, struck through, so the tester sees what was tried.

### Engineer (frontend, backend, performance, security)

- **Works:**
  - One backend rule (`hotkeys.rs` `rule`) is used by `hotkey_check`, `hotkey_set`, `validate` and `sanitize`.
  - Shortcut identity uses `Shortcut::id()`, so spelling never matters.
  - `apply_alternatives` registers all four keys first, rolls back on failure and saves once (unit tested through the `Registrar` seam).
  - Windows uses `ToUnicodeEx` for the "types a character" check.
  - `checkSeq` drops stale `hotkey_check` answers.
- **Problems:**
  - **Suspend timeout vs UI.** `hotkey_suspend` re-registers every key after 10 s (`testmate-qa-evidence/crates/testmate-desktop/src/prefs.rs:25`, `:818`). The UI keeps showing **Press keys…** with no time limit (`testmate-qa-evidence/ui/hotkeys.js:161`). After 10 s, pressing one of your own keys runs that action, or the OS swallows it, and Record waits forever (F07-1).
  - **Conflict on the wrong key.** A failed registration in `set_hotkey` puts the action into `conflicts` while the old key stays registered and working (`testmate-qa-evidence/crates/testmate-desktop/src/prefs.rs:676`). That causes the false chip (22, F07-2).
  - **Two formatters.** `display()` in `testmate-qa-evidence/crates/testmate-desktop/src/hotkeys.rs:52` uses the order ⌃⌥⇧⌘. `formatAccel` in `testmate-qa-evidence/ui/hotkeys.js:44` puts ⌘ first. Refusal text is pre-formatted in Rust, so the UI can't fix it (F07-3).
  - **Gaps in the reserved list** (`hotkeys.rs:320`). It allows Windows Ctrl+F4 (close tab or document), Ctrl+F5 (hard reload) and Ctrl+F6, and Mac ⌃F1–⌃F8 (keyboard navigation: ⌃F2 menu bar, ⌃F3 Dock) (20, F07-8).
  - **No retry after a startup conflict.** `conflicts` is only rebuilt on suspend/resume or restart (F07-9).
  - **Result menu keys are not layout-proof.** `RESULT_KEYS` matches `ev.key` (`testmate-qa-evidence/ui/app.js:1029`). On a Cyrillic or Greek layout, P gives "з" or "π", so the Result menu does nothing (F07-20).
- **Performance:**
  - Settings → Hotkeys rows are visible 52–62 ms after the click (mock).
  - One `hotkey_check` per key press: a parse and a rule check, no OS call. `hotkey_set` makes one OS registration.
  - Startup makes at most 12 registrations. Nothing here is on a hot path.
- **Config levels.** A project file can't set hotkeys (`PROJECT_KEYS`). A `--config` file can, per action, and `sources` gets `hotkeys.<action>`. But the Hotkeys rows have no `data-key`, so they show no "Overridden by" hint and **Record** stays enabled (30). `set_hotkey` saves the new key to the user file and registers it, while the merged set keeps the `--config` key. From reading the code, the row looks unchanged and the new key does nothing (`action_for` uses the merged set) (F07-23).
- **Security:** refusal text is set with `textContent`. Nothing to fix.

### QA (functional, exploratory, basics checklist)

- **Works:** `jira-hotkeys-config.spec.js` and `section-k-basics.spec.js` cover Record, Clear, the refusals, the banner and the key check on both platforms. Rust tests cover the rule, `sanitize` and the alternatives rollback.
- **Problems:**
  - **Mock drift** (F07-10):
    - The mock keeps the accelerator order in its messages, while the backend sorts it.
    - The mock says "used by other apps" for ⌥P, where the backend says "types a character" (13).
    - The mock's alternative-set error text differs from the backend's (06).
  - **A test asserts a bad state:** HK-07 expects "Used by another app" next to the old key (22).
  - **Stale test-plan rows:** HK-02 and HK-08 still use Ctrl+Alt+P, which the K rule now refuses (F07-11).
  - **Basics checklist misses:**
    - Undo where possible: **Clear** has neither undo nor confirm, even on Capture (16, F07-12).
    - Every failure has a way forward: a startup conflict has no Try again (25, F07-9).
    - Behaviour over time: Record after 10 s (F07-1).
    - Non-Latin layouts: the Result menu letters (F07-20).
- **Ideas:**
  - A mock flag `suspendMs` with a test "Record, wait, press": it fails on today's code.
  - A layout-map init script (as in 07) for label tests.
  - Negative tests: Ctrl+F4 refused, ⌃F2 refused.

### Real users

- **New tester, day one:** the key check is clear (02, 03). If F8 is a media key, the offer is friendly (04). But after **Use these** they are told it works without trying it (05).
- **Senior tester:** records Pass/Fail keys fast (video). They are confused when ⌘⇧F8 shows as ⇧⌘F8 in the error (14). They may pick Ctrl+F4 on Windows and then lose close-tab in Chrome (20).
- **QA lead rolling out:** a team with French or German keyboards sees odd caps (07b). There is no way to tell from Settings whether a key actually reaches Testmate.
- **IT admin:** hotkeys can't be pushed by a project file, by design. A `--config` file can set them, but Settings doesn't show which keys came from it, and Record on such a row seems to work and changes nothing (30, F07-23). If corporate tools (Teams, Zoom, Snagit) hold F-key combos, the banner appears with no "Try again" after the tool is closed (25).
- **Developer reading the report / auditor:** not affected; hotkeys leave no trace in reports.

## Ranked list

Impact: H/M/L. Effort: S (under half a day), M (1–2 days), L (more). Fix now = high value, small or medium effort, and no product decision needed.

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F07-1 | Backend ends the Record suspend after 10 s, but the UI keeps **Press keys…** forever. A later press of one of your own keys fires its action or is swallowed, and Record waits on | Eng, QA, senior | H | S | UI renews `hotkey_suspend {on:true}` every 8 s while recording, or stops at 10 s with "Recording stopped. Click Record to try again." | Fix now |
| F07-2 | A recorded key taken by another app marks the row "Used by another app" next to the old key that still works (22). HK-07 asserts it | UI, Eng, QA | H | S | `set_hotkey`: on failure, leave `conflicts` unchanged and return the refusal as an error ("⌘⇧F12 is used by another app. Your key ⌘⇧F9 still works."). Chip stays OK. Fix HK-07 | Fix now |
| F07-3 | The same key is spelled two ways on Mac: cap ⌘⇧F8, message ⇧⌘F8 / ⌥⇧⌘8 (14, 21) | UI, senior | M | S | One order everywhere: backend `display()` and UI `formatAccel` share it (order: see owner decision 1) | Fix now |
| F07-4 | Home banner / pre-check **Open Settings** lands at the top of Capture. The conflicting row is below the fold and not focused (24) | PO, UI, new tester | M | S | `openSettings('capture', …)` scrolls to the first conflict row and focuses its Record | Fix now |
| F07-5 | **Use these** reports "✓ Capture key is now ⌘⌥⇧8." without a test press (05) | PO, new tester | H | S | After Use these, restart the check with the new key ("Press ⌘⌥⇧8 once"), keep **Keep and set later** | Fix now |
| F07-6 | Alternative-set failure shows as a page error under the card with "Press another key" (06). The mock text differs from the backend's | UI writer, QA | M | S | Show the backend text inside the card plus **Open Settings**. The mock copies the backend text | Fix now |
| F07-7 | AZERTY and other layouts: caps show ⌘⌥⇧È/_/Ç/À while the offer says 7, 8, 9, 0 (07) | UI, QA lead | M | S | For `Digit*` codes always show the digit (Shift is in the combo); use the layout map only for letters | Fix now |
| F07-8 | Rule accepts keys that apps rely on: Windows Ctrl+F4 / Ctrl+F5 / Ctrl+F6, Mac ⌃F1–⌃F8 (20) | Eng, senior, PO | H | S | Add them to `reserved()` (or `common`) with the existing messages. Add Rust and UI tests | Fix now |
| F07-9 | Startup conflict never retries: row and banner stay until restart or a Record (25) | QA, IT admin | M | S | `hotkey_retry` command (= `resume_hotkeys`). **Try again** on the banner and conflict rows; also retry when the window gains focus | Fix now |
| F07-10 | Mock drift: key order in messages, ⌥+letter text, alternative-set error text (13, 06) | QA | M | S | Mock sorts modifiers like `display()`, returns `types` for ⌥+letter, copies the `alternatives_set` text | Fix now |
| F07-11 | Docs drift: ipc-contract lists `duplicate:<action>` and says a failed registration "is saved". Test-plan HK-02/HK-08 use Ctrl+Alt+P. PRD EC-10.07 says "Save waits" (Settings save as you go) | QA, PO | L | S | Align the three docs with the K rule | Fix now |
| F07-12 | **Clear** has no undo and no confirm. Clearing Capture leaves no capture key (16) | QA, new tester | M | S | Toast "Capture key cleared" with **Undo**; one-line warning when a main key (first four) is cleared | Fix now |
| F07-13 | **Set key** from a notice starts recording at the bottom edge and drops the notice text (27) | UI, senior | L | S | Scroll the row to centre; row message "Your old key ⌘P can't be used any more. Press a new key." | Fix now |
| F07-14 | Windows key caps overflow the 92 px column; the column misaligns (01 win) | UI | L | S | `.hk-key` min-width 128 px (or a grid column) | Fix now |
| F07-15 | Mac modifier glyphs are small in the 13 px monospace cap (01) | UI | L | S | System UI font for caps, 14 px | Fix now |
| F07-17 | A refusal is read twice (row `role=alert` + `#hk-live`) | UI (a11y) | L | S | Drop `role=alert` from the row message, keep `#hk-live` | Fix now |
| F07-20 | Result menu letters use `ev.key`, so they fail on Cyrillic/Greek layouts (and maybe the JIS kana mode) | Eng, QA lead | M | S | Match on `ev.code` (KeyP, KeyF…) when `ev.key` is not a Latin letter | Fix now |
| F07-23 | A hotkey set by `--config` shows no "Overridden by" hint; Record stays enabled and (by code reading) saves a key that never runs (30) | Eng, IT admin, QA | M | S | Give each hotkey row `data-key="hotkeys.<action>"` so the existing override hint and disable apply; `hotkey_set` refuses an overridden action with "Set by <file>" | Fix now |
| F07-16 | First-launch check proves only Capture; Region / Result menu / Show or hide bar are never tried | PO, QA | M | M | "Try your keys" panel in Settings: each row lights up when its key arrives | Later |
| F07-18 | No "Reset hotkeys to defaults" (only the global Reset to defaults) | Senior | L | S | Small link under the list | Later |
| F07-19 | Result menu letters can't be changed | Senior | L | M | Leave fixed for v0.9; revisit with pilot feedback | Later |
| F07-21 | Mac display order: ⌘ first (spec, guide, UI) vs Apple standard ⌃⌥⇧⌘ (backend, macOS menus) | PO, UI | M | S | **Owner decision.** Recommended: Apple order (⇧⌘F8) as macOS menus show it, then update the UI, guide and PRD | Owner |
| F07-22 | Should Testmate set default keys for Pass / Fail (for example ⌘⇧F2 / ⌘⇧F3) for keyboard-only testers? | PO | M | S | **Owner decision.** Recommended: no for v0.9 (fewer conflicts). Offer it as a one-click "Add step keys" set in Settings later | Owner |

Cross-references, not counted again: F04-2 (Capture key with no run, EC-4.01) and F01-P3 (pre-check hotkey row checks the defaults; its Fix only re-checks).

## Owner decisions needed

1. **F07-21:** Mac key order. Should it be ⌘⇧F8 (spec today) or ⇧⌘F8 (Apple standard, matches macOS menus)? F07-3 needs this choice, but either answer fixes the mismatch.
2. **F07-22:** should Pass and Fail get default keys? Recommended no for v0.9.

## Owner hands-on checks

These need the real app with another app focused. A browser mock cannot do them.

1. AC-M04.2: with a text field focused in Chrome, Word, VS Code and Excel, press each default key and each key of the alternative set. The action runs and no character is typed. Repeat on Windows with a German (QWERTZ) and a French (AZERTY) layout.
2. F07-1: click **Record** on Capture, wait 12 s, then press ⌘⇧F8. Expected today: the press is lost (or a capture fires during a run), and the row keeps **Press keys…**.
3. Laptop with the top row in media mode: the key check without Fn (expect the 10 s fallback), then with Fn.
4. Conflict: give ⌘⇧F9 / Ctrl+Shift+F9 to another tool (Rectangle or BetterTouchTool on Mac, AutoHotkey or PowerToys on Windows) and start Testmate. Expect the banner and the row state. Quit the tool. Expect today: still a conflict until restart (F07-9).
5. F07-8: record Ctrl+F4 on Windows and check that close-tab in Chrome stops working. Record ⌃F2 on Mac and see which one wins: Testmate or the menu bar focus.
6. Result menu: from Chrome press ⌘⇧F10, then P, then Esc. Focus goes back to Chrome (Windows restores the window; macOS hides Testmate). Try it with a Russian layout active (F07-20).
7. EC-4.18: hold the Capture key down. Auto-repeat is ignored, and separate presses are all saved.
8. F07-23: start with `--config team.yml` containing `hotkeys: {capture: CmdOrCtrl+Shift+F6}`, then record ⌘⇧F2 on Capture. Check whether the row and the working key change.
9. Remote Desktop or Citrix in full screen: the key goes to the remote machine (EC-4.11). The bar button still works.

## Docs impact

When a Fix-now item is fixed, these docs must change in the same change:

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F07-1 | §4 Set your own keys: "Recording stops after 10 s" if that option is picked | M4 Hotkeys paragraph (Record timing) | Fixed | `hotkey_suspend` note: UI renews, or UI stop at 10 s | New test: Record, wait > 10 s, press (mock `suspendMs`) | – |
| F07-2 | §4 The hotkey rule: the paragraph "If another app already uses a key…" (old key stays and is shown as OK) | M4 / EC-10.07 wording | Fixed | `hotkey_set`: failure is an error, state unchanged (lines 235/247) | HK-07 expected result | – |
| F07-3 | All Mac key spellings if the order changes (§2 Check the Capture key, §4 tables, screenshots `settings-capture.png`, `result-menu.png`) | M4 table and Hotkeys paragraph | Changed | Note: refusal `text` uses the shared order (or the new `{code, key}` shape) | Label tests in `section-k-basics.spec.js` (Mac) | – |
| F07-4 | §4 The hotkey rule: "Open Settings goes straight to the row" | – | Fixed | – | HK-09: focus lands on the conflict row | – |
| F07-5 | §2 Check the Capture key: after **Use these**, press the new key once | AC-M04.3 (the new key is checked too) | Changed | `hotkey-check` also during the re-check (no new command) | KC rows: alt set → re-check → works / not received | – |
| F07-6 | §2 Check the Capture key: what happens if a key of the set is taken | – | Fixed | – | KC row: alternatives refused → error in the card | – |
| F07-7 | §4 Default hotkeys: note that digits show as digits on every layout | – | Fixed | – | New label test with a layout map | – |
| F07-8 | §4 The hotkey rule table: add Ctrl+F4 / Ctrl+F5 / Ctrl+F6 and ⌃F1–⌃F8 to the "kept by the system" row | M4 Hotkeys paragraph (rule list) | Changed | – | New rows: Ctrl+F4 refused, ⌃F2 refused (Rust + UI) | – |
| F07-9 | §4 The hotkey rule + §12 Troubleshooting: **Try again** after closing the other app | AC-M04.N1 / EC-1.04 (retry) | Added | New `hotkey_retry` → SettingsView | New tests: banner Try again, row Try again | – |
| F07-10 | – | – | – | – | Note in the test plan header: mock texts copied from `hotkeys.rs` | – |
| F07-11 | – | EC-10.07 "Save waits…" → "the old key stays; nothing is saved" | – | Remove `duplicate:<action>`; fix line 235 | HK-02 / HK-08 keys → Ctrl+Alt+Shift+P or ⌘⇧F2 | – |
| F07-12 | §4 Set your own keys step 4: Clear shows Undo | – | Added | – | New test: Clear → Undo restores the key | – |
| F07-13 | §4 (notice "can't be used any more" → Set key) | – | Fixed | – | Notice test: row message text | – |
| F07-14 | Retake `guide/images/settings-capture.png` if a Windows shot is used | – | – | – | – | – |
| F07-15 | Retake `guide/images/settings-capture.png` | – | – | – | – | – |
| F07-17 | – | – | Fixed (accessibility) | – | Accessibility row: one announcement per refusal | – |
| F07-23 | §4 Set your own keys + §11 Config files: keys set by `--config` show "Overridden by …" and can't be recorded | Configuration / Config files: hotkeys per action from `--config` are shown as overridden | Fixed | `hotkey_set` refusal for an overridden action | New test: `sources` `hotkeys.capture` → hint shown, Record disabled | – |
| F07-20 | §4 The Result menu: letters work on any layout | M4 Hotkeys paragraph (Result menu) | Fixed | – | New test: Result menu with a non-Latin `key` and `code` KeyP | – |

## Metrics

Mock UI, Chrome, Apple silicon Mac, window 920 × 720.

| Measure | Value |
| --- | --- |
| Settings click → Hotkeys rows visible | 52–62 ms (4 platform/theme runs) |
| Invokes, record flow (5 key presses, 1 accepted) | `hotkey_check` 5, `hotkey_suspend` 2, `hotkey_set` 1, `settings_get` 2, `browsers_list` 1, `extension_status` 1 |
| Invokes, key check → Use these | `hotkey_alternatives_apply` 1, `first_key_check_done` 1, event listen 4 / unlisten 1 |
| Key check timeout | 10 s (UI), Record suspend 10 s (backend), UI recording: no limit |
| Backend cost per key press during Record | 1 parse + rule check, no OS call; `hotkey_set` makes 1 OS registration |
| Startup registrations | up to 12 (`register_all`) |
| Keyboard | Record reachable with Tab, focus ring visible (08). Esc cancels without leaving Settings (17) |
| Media | 41 PNGs 3.1 MB; MP4 204 KB + 184 KB; GIF 1.6 MB + 1.6 MB |

Capture script: `/private/tmp/claude-501/s/013641708248/scratchpad/review/f07.js` (port 4497).

## Pass 2 (independent)

Review date: 19 Dec 2026, final pass (owner: 2 passes). Same build. Mock UI on port 4508 (Chrome; Mac and Windows forced; layout maps faked with an init script), plus a reading of `crates/testmate-desktop/src/hotkeys.rs`, `prefs.rs`, `commands/mod.rs`, `ui/hotkeys.js`, `ui/app.js` and the `global-hotkey` 0.8.0 key mapping. Probe script: `/private/tmp/claude-501/s/013641708248/scratchpad/review/p2f07.js`. No item had been marked Fixed yet, so there were no fixes to re-check.

Owner decisions taken before this pass: Mac labels use Apple's order ⌃⌥⇧⌘ everywhere (closes F07-21), and v0.9 has no default Pass/Fail keys (closes F07-22).

### Verification of pass 1

| ID | Verdict | Evidence / note |
| --- | --- | --- |
| F07-1 | Confirmed | `prefs.rs:25` `SUSPEND_MAX` 10 s; `ui/hotkeys.js` `startRecord` has no timer. A second path does the same thing: `main.rs` resumes the keys on `Focused(false)`, but the UI only stops if the Record button gets a `blur` |
| F07-2 | Confirmed (worse) | `prefs.rs` `set_hotkey` puts the action into `conflicts` while the old key stays registered. `hotkeyFailures` also feeds the Home banner (`ui/app.js:281`), so Home says "1 hotkey could not be set" while every key works |
| F07-3 | Confirmed, wider scope | With the owner's order ⌃⌥⇧⌘, the backend's own text is wrong too: `mods_words()` in `hotkeys.rs:45` says "⌘⌥⇧ with a letter", and `HK_HELP`, `ALT_SET` and `MAC_ORDER` in `ui/hotkeys.js` and `hkCommon` in the mock all put ⌘ first |
| F07-4 | Confirmed | Capture 24; `openSettings` does not scroll to the row |
| F07-5 | Confirmed | `wireKeyCheck`: Use these → "✓ Capture key is now …" with no press |
| F07-6 | Confirmed | `showError(e)` is a generic page error |
| F07-7 | Overrated (wrong platform) | Real Mac app = WKWebView, which has no `navigator.keyboard`, so Mac always shows 7/8/9/0. The bug is Windows only (WebView2 is Chromium). It also hits only the alternative set: recorded keys are stored as `8`/`Y`, not `Digit8`/`KeyY`, so `keyLabel` never finds them in the layout map. M → L |
| F07-8 | Underrated | More gaps, including assistive-tech keys; see P2-1 for a rule change that closes the whole class instead of a list |
| F07-9 | Confirmed | Side note: Record then Esc retries every key (resume calls `register_all`). That is a hidden workaround, not a fix |
| F07-10 | Confirmed | Mock `hkCommon` (`mock-backend.js:156`) |
| F07-11 | Confirmed | `ipc-contract.md:229` still lists `duplicate:<action>`; `test-plan.md:161,167` use Ctrl+Alt+P |
| F07-12 | Confirmed | Clear calls `setKey(action, '')` directly |
| F07-13 | Confirmed | `recordKey` uses `scrollIntoView({ block: 'nearest' })` |
| F07-14 | Confirmed | `.hk-key { min-width: 92px }`; see P2-5 for 200% zoom |
| F07-15 | Confirmed | 13 px monospace cap |
| F07-16 | Confirmed (Later) | – |
| F07-17 | Confirmed | Row `role=alert` and `#hk-live` `role=status` get the same text |
| F07-18, F07-19 | Confirmed (Later) | – |
| F07-20 | Underrated | It is not only Cyrillic/Greek. With any IME on (Japanese kana, Chinese, Korean) `ev.key` is `Process`, and Arabic, Hebrew and Tamil give non-Latin letters. The `ev.code` fix covers all of them. Impact M → H for those markets |
| F07-21 | Closed | Owner: Apple order ⌃⌥⇧⌘ |
| F07-22 | Closed | Owner: no default Pass/Fail keys in v0.9 |
| F07-23 | Confirmed | `buildRows` sets no `data-key`; Record is never disabled |

Totals: 18 confirmed, 1 overrated (F07-7), 2 underrated (F07-8, F07-20), 2 closed by the owner.

### Key rule vs real reserved lists and layouts

`rule()` allows (a) an F-key with any one of ⌘/Ctrl/Alt (Shift optional) or (b) ⌘ or Ctrl, plus Alt and Shift, with a letter or digit. `reserved()` lists only ⌘Q/W/H/M/Tab/Space, ⌘⇧3/4/5, Ctrl+arrows, Alt+Tab, Alt+F4 and any Win-key combo.

| Platform | Accepted today but owned by someone else | Source |
| --- | --- | --- |
| macOS | ⌘F5 VoiceOver on/off; ⌥⌘F5 Accessibility Shortcuts; ⌃F1–⌃F8 keyboard navigation (menu bar, Dock, toolbar…) | macOS keyboard shortcuts (Accessibility, Keyboard) |
| macOS | ⌃⌥⇧ + letter: VoiceOver's VO+Shift commands (VO = ⌃⌥), for example VO-Shift-M (open shortcut menu) | VoiceOver commands |
| macOS | ⌥⇧⌘Q: log out at once, with no confirmation | macOS system shortcut |
| macOS | ⌥⇧⌘V: Paste and Match Style in Notes, Mail, Pages, Keynote, TextEdit | app standard |
| Windows | Ctrl+F4 close tab/document, Ctrl+F5 hard reload (browsers) and Start without debugging (Visual Studio), Ctrl+F6 next pane | Chrome/Edge/Office/VS |
| Windows | Alt+F8 macros, Alt+F11 VBA editor (Office), Alt+F12 peek definition (VS Code) | Office/IDE |

Every F-key entry has a single modifier. The defaults (⌘⇧F7–F10) and the alternatives (⌘⌥⇧ + digit) already use two or three.

| Layout | Result | Evidence |
| --- | --- | --- |
| QWERTZ (Windows) | Press the key printed **Z** → the row shows and saves `Y`. Windows registers VK_Y, so the key that fires is the one printed **Y**: the tester pressed one key and got another | `pass2-qwertz-win-z-label-y-key.png`; `accelFrom` uses `ev.code`; `global-hotkey-0.8.0/src/platform_impl/windows/mod.rs:230` maps `KeyY → VK_Y` (VK letters follow the layout) |
| AZERTY (Windows) | Same for A↔Q and Z↔W. The key printed **M** sends code `Semicolon` and is refused | same |
| AZERTY / QWERTZ (macOS) | macOS registers the physical key (`kVK_ANSI_*`), so the key pressed is the key that fires. But WKWebView has no Keyboard API, so the label is the US letter (press **A**, see Q) | `keyLabel` falls back to the code |
| JIS | Letters and digits sit where they do on US keyboards, and ¥/Ro are refused as "common". The Result menu fails in kana mode (`ev.key` is `Process`): F07-20 | code reading |
| Arabic / Tamil | Recorded letters show their Latin key (A, D). Fine for keys that also print Latin letters. A Tamil vowel sign never reaches a key cap. The Result menu fails: F07-20 | probe |
| Windows AltGr layouts (Polish, Czech…) | Checked only at Record time against the active layout (`types_char`). If the tester records a key in English and then switches to Polish, the key takes over ⌃⌥⇧A, which types Ą | `check_stored` uses `layout=false` |

Also checked, no problem: forced colours (state is text; recording reads as "Press keys…"), reduced motion (no transitions), a rapid double click on Record (starts and stops cleanly, suspend on/off paired), Esc, and Tab and Shift+Tab (stop recording).

### New findings (pass 1 missed these)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | The rule accepts keys that the OS or assistive tech owns: ⌘F5 (VoiceOver), ⌥⌘F5, ⌃⌥⇧ + letter (VoiceOver VO+Shift), ⌥⇧⌘Q (log out with no confirmation), ⌥⇧⌘V; on Windows Ctrl+F4/F5/F6 and Alt+F8/F11. The help text says "⌘⌥⇧ with a letter", but the rule also allows ⌃⌥⇧ | Eng, UI (a11y), senior, PO | H | S | Change the rule instead of growing a list. (1) An F-key needs **Shift** plus ⌘/Ctrl/Alt. (2) On Mac a letter or digit needs ⌘ (⌥⇧⌘ or ⌃⌥⇧⌘). (3) Add ⌥⇧⌘Q to `reserved()` and ⌥⇧⌘V to `common`. `sanitize` already migrates stored keys with the "can't be used any more" notice, and the defaults and alternatives still pass. Rust ★ tests for each key in the table above. **Supersedes F07-8** | Fix now |
| P2-2 | On Windows with QWERTZ or AZERTY, the letter saved is not the key pressed (Z → Y, A → Q, Z → W), and AZERTY M can't be recorded | Eng, QA lead, real users (DACH/FR) | M | S | On Windows, build the letter from `navigator.keyboard.getLayoutMap().get(ev.code)` when it is a–z (VK letters follow the layout), otherwise use the code. Keep `ev.code` on macOS. Label test with a QWERTZ map; owner checks on real Windows | Fix now |
| P2-3 | macOS with a non-US layout: the key cap shows the US letter for the physical key (AZERTY: press A, see Q). The press works | UI, QA lead | L | M | Small backend `key_label(code)` via `UCKeyTranslate` for the current input source, used by `formatAccel` on macOS | Later |
| P2-4 | Numpad digits are refused with "…with a letter or number", which reads as a contradiction (`pass2-numpad-refused-mac.png`) | UI writer | L | S | For `Numpad*`, say "Use the number keys above the letters, not the number pad." (backend + mock) | Fix now |
| P2-5 | At 200% zoom (460 px wide) action names break inside words: "Blocke/d", "…t menu", "Show/or/hide/bar" (`pass2-zoom200-win.png`), WCAG 1.4.10 | UI (a11y) | L | S | `.hk-row .grow { min-width: 9em }` and wrap the key cap, chip and buttons onto a second line under 640 px | Fix now |
| P2-6 | While recording, the visible label "Press keys…" is not in the accessible name "Record key for Capture" (WCAG 2.5.3, voice control) | UI (a11y) | L | S | Set `aria-label` to "Press keys for Capture" while recording, and back after | Fix now |
| P2-7 | A stored key is never re-checked when the Windows layout changes, so a key recorded in English can take a character in Polish/Czech | Eng | L | M | Re-run `types_char` on `WM_INPUTLANGCHANGE`, or at start-up, and show the migrated notice | Later |

### Updated top 5

1. **F07-1:** Record keeps listening after the backend has given the keys back (10 s, or focus loss).
2. **F07-2:** a failed Record marks a working key "Used by another app" and shows a false Home banner.
3. **P2-1 (+ F07-8):** the rule lets testers take VoiceOver, log-out, close-tab and Office keys.
4. **F07-5:** **Use these** says the keys work without a test press.
5. **F07-20:** Result menu letters fail with any IME or non-Latin layout. **P2-2** (Windows QWERTZ/AZERTY letters) is next.

### Docs impact for the new Fix-now items

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | §4 The hotkey rule: "F-key with Shift and ⌘/Ctrl/Alt; on Mac a letter or number needs ⌘"; table of refused keys | M4 Hotkeys paragraph (rule), K-R3 rule 1 text | Changed | `hotkey_check` rule summary | New rows: ⌘F5, ⌃F2, ⌃⌥⇧K, ⌥⇧⌘Q, Ctrl+F4, Alt+F11 refused; migration notice for a stored Alt+F2 | – |
| P2-2 | §4 Set your own keys: note that letters follow the keyboard layout | – | Fixed | `hotkey_set`: on Windows the letter is the layout letter | Label/record test with a QWERTZ layout map | – |
| P2-4 | – | – | Fixed | – | Refusal text row for Numpad | – |
| P2-5, P2-6 | – | – | Fixed (accessibility) | – | Accessibility rows: 200% zoom, label in name | – |
| F07-3 (scope) | All Mac spellings → ⇧⌘F8, ⌥⇧⌘7…0; retake `settings-capture.png`, `result-menu.png` | M4 table | Changed | Refusal texts use ⌃⌥⇧⌘ | Mac label tests | – |

### Final ranked Fix-now list (for the fixers)

| Rank | ID | One-line fix |
| --- | --- | --- |
| 1 | F07-1 | UI renews `hotkey_suspend` every 8 s while recording, and stops recording on window blur/focus loss with a "Recording stopped" message |
| 2 | F07-2 | `set_hotkey` failure → error, `conflicts` unchanged; fix HK-07 |
| 3 | P2-1 (+F07-8) | F-keys need Shift + ⌘/Ctrl/Alt; Mac letters need ⌘; ⌥⇧⌘Q system, ⌥⇧⌘V common; ★ tests |
| 4 | F07-5 | After Use these, ask for one press of the new Capture key |
| 5 | F07-20 | Result menu matches `ev.code` (works with IME, Cyrillic, Arabic, Tamil) |
| 6 | P2-2 | Windows: record the layout letter, not the physical code |
| 7 | F07-3 | One Mac order ⌃⌥⇧⌘ in backend `display()`/`mods_words()`, UI `MAC_ORDER`/`HK_HELP`/`ALT_SET`, mock, guide, PRD |
| 8 | F07-9 | **Try again** (`hotkey_retry`) on the banner and conflict rows |
| 9 | F07-23 | `data-key="hotkeys.<action>"` on rows; `hotkey_set` refuses an overridden action |
| 10 | F07-4 | Open Settings scrolls to and focuses the first conflict row |
| 11 | F07-6 | Alternative-set error inside the card, with the backend text |
| 12 | F07-12 | Clear → toast with Undo |
| 13 | F07-10 | Mock copies the backend texts and order |
| 14 | F07-11 | ipc-contract, test-plan HK-02/08, PRD EC-10.07 |
| 15 | F07-7 | Digits always show as digits (Windows, alternative set) |
| 16 | F07-13 | Set key: centre the row, keep the notice text |
| 17 | P2-4 | Numpad refusal text |
| 18 | P2-5 | Hotkey row reflow at 200% zoom |
| 19 | F07-14 | Wider key cap column |
| 20 | F07-15 | Larger cap font |
| 21 | F07-17 | One announcement per refusal |
| 22 | P2-6 | Label in name while recording |

Owner hands-on checks added: (10) Windows with German QWERTZ: record the Z key on Pass and check which key fires (P2-2). (11) macOS with VoiceOver on: record ⌃⌥⇧M, then check whether VO-Shift-M still opens the shortcut menu (P2-1).

Pass-2 screenshots: `F07/pass2-qwertz-win-z-label-y-key.png`, `F07/pass2-numpad-refused-mac.png`, `F07/pass2-zoom200-win.png`, `F07/pass2-forced-colors-recording.png`.

## Fix status (19 Dec 2026)

All 22 Fix-now items are fixed in the working tree (not committed). Owner decisions applied: Apple order ⌃⌥⇧⌘ on macOS everywhere (F07-21), and no default Pass/Fail keys (F07-22). The defaults (⇧⌘F7–F10, Ctrl+Shift+F7–F10) and the first-launch alternatives (⌥⇧⌘ / Ctrl+Alt+Shift + 7, 8, 9, 0) pass the tightened rule, so no default changed. Tests: `ui-tests/tests/f07-hotkeys.spec.js` (every ★ test failed on a copy of the old `ui/` and mock) and new Rust tests in `hotkeys.rs`; test plan section "F07".

| Rank | ID | Status | What changed |
| --- | --- | --- | --- |
| 1 | F07-1 | Fixed | `ui/hotkeys.js` renews `hotkey_suspend {on:true}` every 8 s while recording; a Record blur or window blur stops recording with "Recording stopped. Click Record to try again." |
| 2 | F07-2 | Fixed | `hotkeys::register_new`: a taken key is an error naming both keys; `conflicts` untouched, so no false chip or Home banner. HK-07 now asserts the right state |
| 3 | P2-1 (+F07-8) | Fixed | `rule()`: F-keys need Shift + ⌘/Ctrl/Alt; Mac letters need ⌘; ⌥⇧⌘Q and Mac ⌃⌥+letter are `system`; ⌥⇧⌘V is `common`. Refusal gives examples. Stored keys the rule now refuses are migrated with the existing notice |
| 4 | F07-5 | Fixed | After Use these, the card asks for one press of the new Capture key; `first_key_check_done` waits for it or for Keep and set later |
| 5 | F07-20 | Fixed | Result menu falls back to `ev.code` when `ev.key` is not a Latin letter (IME, Cyrillic, Arabic…) |
| 6 | P2-2 | Fixed | Windows: a Key* code is saved as the layout's letter. Edge case left: a Key* code whose layout character is not a letter (AZERTY `,` on KeyM) still saves the US letter |
| 7 | F07-3 | Fixed | One order: backend `display()` (already ⌃⌥⇧⌘), `mods_words` replaced by examples, UI `MAC_ORDER`, `HK_HELP`, `ALT_SET`, mock, guide, PRD |
| 8 | F07-9 | Fixed | New `hotkey_retry`. **Try again** on the Home banner and one **Try again** box under the Hotkeys list (not one per row). No automatic retry on window focus |
| 9 | F07-23 | Fixed | Record/Clear carry `data-key="hotkeys.<action>"`, so the override hint and disable apply; `set_hotkey` refuses an overridden action |
| 10 | F07-4 | Fixed | Banner Open Settings scrolls to the first conflict row and focuses its Record. The pre-check "Change keys" path is F01's file and still scrolls to the Hotkeys heading |
| 11 | F07-6 | Fixed | Backend text inside the card (`#key-check-err`) with Open Settings; mock copies the backend text |
| 12 | F07-12 | Fixed | Clear shows "… key cleared." (main keys add "… has no hotkey now.") with an inline **Undo** in the row, not a toast |
| 13 | F07-10 | Fixed | Mock: platform-aware parse, Rust rule and texts, ⌃⌥⇧⌘ order, conflicts set only by start-up / retry / resume |
| 14 | F07-11 | Fixed | ipc-contract (no `duplicate:`, failed `hotkey_set` is an error, new F07 section), test plan HK-02/04/07/08/09, KC-02/03, PRD EC-10.07 |
| 15 | F07-7 | Fixed | Digit codes always show the digit |
| 16 | F07-13 | Fixed | Set key centres the row and shows the notice text + "Press a new key." |
| 17 | P2-4 | Fixed | Number-pad refusal text (backend + mock) |
| 18 | P2-5 | Fixed | `.hk-row .grow { min-width: 9em }`; under 640 px the name takes its own line |
| 19 | F07-14 | Fixed | `.hk-key` min-width 128 px. The OK / Not set chips still differ in width, so the Record column moves a little between states |
| 20 | F07-15 | Fixed | Key caps in a 14 px system font |
| 21 | F07-17 | Fixed | Row message has no `role=alert`; `#hk-live` announces once |
| 22 | P2-6 | Fixed | `aria-label` is "Press keys for …" while recording |

After-fix captures (mock UI, Chrome, 920 × 720, Mac labels unless noted): `after-F07-2-taken-key-old-stays-ok.png`, `after-F07-9-banner-try-again.png`, `after-F07-4-open-settings-focuses-row.png`, `after-F07-23-config-key-overridden.png`, `after-P2-1-ctrl-f4-refused-win.png`, `after-P2-5-narrow-460-win.png`. The user-guide clips were re-recorded: [Record, refusals, Clear and Undo](../guide/videos/F07-hotkeys-record.mp4) and [key check with the one-press re-check](../guide/videos/F07-key-check.mp4); `guide/images/settings-capture.png` was re-taken. The clips above in this review show the state before the fixes.

Still for the owner (real app): hands-on checks 1–11 above, especially VoiceOver with ⌃⌥⇧M (now refused), Windows QWERTZ Z (P2-2) and Try again after quitting the other tool (F07-9).

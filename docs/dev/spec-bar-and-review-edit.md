# Spec: capture bar layout and editing in Review (owner decisions, 2026-12-18)

Why: in a Quick run, adding a step was hidden under ⋯ and Finish lived in the same menu, so the two
actions a tester needs most at the end of a step were the hardest to find. Testers also need to
correct a step name or a status after the run without starting again.

## A. Capture bar: one layout for planned and Quick runs

Rules:

- The things a tester does every step are always visible, in the order they happen:
  describe → capture → mark → move on.
- Rare actions go under ⋯; anything that can lose work goes last.
- Finish is always in the same place, never in a menu.

```
Row 1: [Step 3/8 ▮▮▮▯▯]  [step text ………………………]  [🖼 2]  [Finish ✓]
Row 2: [◉ Capture]  [✓ Pass] [✕ Fail] [■ Blocked] [↷ Skip]  [‹] [›]  [＋ Step]*  [⋯]
                                                               * Quick run only
```

- **Finish (`#btn-finish`)** is the top-right of row 1 in every run.
  - In a Quick run it is disabled until the first capture, with the tooltip "Capture at least one screenshot to finish".
  - Clicking it ends the run and opens Review, as today.
- **Quick run step text (row 1)** is an inline field (`#step-text-input`), placeholder "What are you checking? (optional)".
  - Enter or leaving the field saves it with `step_edit`. Esc puts back the old text.
  - A planned run shows the text read-only, as today.
- **＋ Step (`#btn-add-step`)**, Quick run only: adds an empty step after the current one, moves to it and focuses the step text field.
  - Capturing with no current step still creates one, as today.
- **The ⋯ menu (`#bar-menu`)**, top to bottom by how often testers need each item:
  1. **↻ Retry step** (`#m-retry`): a new attempt on this step. Most used after a Fail.
  2. **＋ Add step after this** (`#m-add`): planned run only. In a Quick run this is the ＋ Step button.
  3. **☰ Review so far** (`#m-review`): opens Review without ending the run. Review shows "Back to run".
  4. A separator.
  5. **■ Stop run** (`#m-stop`, red): asks inline "Stop the run? Steps not done stay Not run." with **Stop run** (`#stop-yes`) and **Keep testing** (`#stop-no`).
- The menu has no Finish and no ✕ item. It closes with Esc, a click outside it, or after an item is chosen.
- Under 420 px the buttons show icons only, as today. Finish keeps its text label because it is the end of the flow.

## B. Review: edit the step name and the status

The tester corrects a run after it ends, before or after export.

- **Step name.** Each step card heading is `3. Step text` plus a ✎ icon button (`.edit-text`, aria-label "Edit step 3 name").
  - Clicking it turns the heading into a text field with **Save** and **Cancel**. Enter saves, Esc cancels.
  - An empty name is not allowed.
  - Calls `step_edit`.
- **Status.** The status chip becomes a dropdown button (`.status-menu`: chip and ▾) with Pass, Fail, Blocked and Skipped.
  - "Not run" is shown but cannot be chosen: a step nobody tested cannot be un-tested.
  - **Pass** saves at once.
  - **Fail**, **Blocked** or **Skipped** opens a small form inside the card, filled with the current values:
    - Fail: the actual result.
    - Blocked: "Choose a reason…" and the actual result.
    - Skipped: the reason.
  - The form has Save and Cancel; errors show inline in the card.
  - Picking the current status again opens the same form, so the actual result can be corrected.
  - Calls `review_set_status`.
- **After any edit:**
  - The overall result recalculates.
  - The card shows a small grey tag, "Edited in review".
  - Attempts do not change, because an edit is a correction, not a new attempt.
- **Audit (value for QA and auditors):** every edit is an event in `session.jsonl`. The report prints, under the step:
  - "Name edited in review." when the name changed.
  - "Changed in review: Fail → Pass, 14:32 +05:30." for each status change.
- **After an export:** a note at the top of Review says "You changed this run after exporting. Export again to make version N+1." The Export button reads "Export again".
- Allowed while the run is active (from "Review so far") and after it ended.

## Contract additions (docs/dev/ipc-contract.md)

| Command | Args | Returns | Notes |
|---|---|---|---|
| `step_edit` | `{ stepId, text }` | `RunView` | Text is trimmed. Empty text is refused, except in a Quick run, where it falls back to "Step N". Allowed while active and after the run ended. |
| `review_set_status` | `{ stepId, status, actual?, reason?, category? }` | `RunView` | Same checks as `run_set_status`, plus `notRun` is refused. Allowed while active and after the run ended. Attempts do not change. |
| `run_add_step` | `{ text }` | `RunView` | Unchanged. Empty text is allowed in a Quick run. Adds after the current step and moves to it. |

New fields:

- On `StepView`:
  - `editedInReview: boolean`
  - `nameEdited: boolean`
  - `changes: { at: string; from: StepStatus; to: StepStatus }[]`, where `at` is a display time such as "14:32 +05:30"
- On `RunView`:
  - `exportedVersion: number | null`
  - `changedSinceExport: boolean`

Core:

- New events `StepTextSet { step_id, text }` and `StatusCorrected { step_id, from, to, actual, reason, category }`. Replay handles both.
- An old log without them still replays.

## C. Screen permission (owner decision, 2026-12-18)

Problem: the Screen Recording switch was on in System Settings, yet a capture made macOS show "would like to record this computer's screen" in the middle of a test. Cause: a stale permission entry from an earlier build signature, and the app calling the capture API without checking first.

- **No system prompt during a test.** Before every capture (button and hotkey) the app checks the permission (macOS `CGPreflightScreenCaptureAccess`, which never prompts). If it is off, the capture API is not called and the window is not hidden. The bar shows "Screen Recording is off for Testmate QA Evidence. Open the pre-check to turn it on."
- **Stale entries.** After Fix was pressed once and the check still fails, the row says "Turned it on? Restart Testmate QA Evidence to apply it. Already on in the list but still not working? Click Reset permission." and offers a second button, **Reset permission** (`secondaryFix`, app action `resetScreenPermission`). It runs `tccutil reset ScreenCapture <bundle id>`, adds the app to the list again and opens the Screen Recording settings page. The tester turns the app on again, then clicks Restart.
- **Stable signature.** Local builds are signed with the "Testmate Dev" certificate so the permission survives reinstalls.
- **Windows.** There is no Screen Recording permission, so the check stays Skipped. Capture hides the window and waits until it is really hidden (up to 500 ms), captures the display under the mouse pointer (where the app under test is), and records that display's scale factor with the image. When the pointer position is not available it captures the primary display.
- **Which display (both OSes).** The display under the mouse pointer; otherwise the primary one.
- **Errors.** Capture-library errors become tester messages: permission errors become the message above, a missing display becomes "No screen was found to capture.", anything else becomes "The screen could not be captured: … If this keeps happening, run the pre-check from Home."

## D. Decisions after the first QA pass

- The Review form buttons read "Save as Fail", "Save as Blocked" and "Save as Skipped", which is clearer than "Save".
- The Review form is filled with the step's current values only when the chosen status is the same as the current one. A new status starts with empty fields.
- Done has a **Review and edit** button (`#done-review`), so a run can be corrected after export and exported again as the next version.

## E. Continue testing from Review (owner feedback, 18 Dec 2026)

Testers finish a run, look at Review, and realise a step is missing or needs another capture. Today an ended run cannot be resumed.

- Review always shows **Continue testing** (`#review-continue`), next to Export:
  - While the run is active ("Review so far"), it is the same as Back to run.
  - After Finish or Stop, it reopens the run.
- Reopening (`run_reopen`):
  - The run becomes active again. Event `RunReopened { at }`, so the log stays an honest audit trail.
  - The window goes back to the bar, on the first Not run step. In a Quick run, or when no step is Not run, a new empty step is added after the last one and the step-text field is focused.
- Review cards also get **＋ Add a step here** (`.add-after`) between cards. It reopens the run if needed, adds the step after that card and goes to the bar on it.
- **If the run was already exported:**
  - The note "You changed this run after exporting…" shows.
  - The next export is the next version.
- **Report audit:** "Run reopened at 14:32 +05:30." in the run summary, once for each reopen.
- `retest_start` is unchanged: a retest is still a new linked run.

Contract: `run_reopen {}` → `RunView` (bar mode). `run_add_step` gains an optional `afterStepId`. `RunView.reopenedAt: string[]`.

## F. System time format, delete a step, delete a run (owner feedback, 19 Dec 2026)

### F1. Times follow the computer's settings
- **Every time a person reads** uses the operating system's own 12- or 24-hour setting and its time zone. That covers the app (bar, Review, Home, Done), the Word and PDF reports, and the "Run reopened at…" lines.
  - macOS: the system locale, including the "24-hour time" switch in System Settings.
  - Windows: the user's short time format (`LOCALE_STIMEFORMAT`).
  - Fallback: the locale default.
- **Time zone label:** the short name the system gives (for example IST). When the system only has an offset, show `UTC+05:30`.
- **In the app and in step times:** the time plus the label, for example `2:32 PM IST` or `14:32 IST`.
- **In the report:** the run summary states the zone once, as `Time zone: IST (UTC+05:30)`, so the evidence is never ambiguous.
- **Machine files stay ISO 8601 with the offset:** `session.jsonl`, `manifest.json` and the file names. They don't change.
- **One backend formatter** (`timefmt`) produces the strings, and `RunView` and the report use it. The UI never formats times itself.

### F2. Delete a step in Review
- **The control:** each Review card has a quiet "Delete step" (trash icon, `.del-step`) next to edit.
  - It uses an inline confirmation in the card, not a system dialog: "Delete step 3 and its 2 screenshots from this run? [Delete] [Cancel]". Focus goes to Cancel.
- **What happens:**
  - Event `StepDeleted { step_id, at }`.
  - The step and its images leave the run and the report.
  - The image files stay in `images/` and the manifest lists them as `removed`, as when removing a single image.
  - Steps are renumbered.
- **Report audit line:** "Step "…" deleted at 2:40 PM IST."
- **Allowed:** in planned and Quick runs, while active or ended. The only step left can't be deleted; its button is disabled with the title "A run needs at least one step".
- **Cursor:** if the deleted step was current, it moves to the next step, else the previous one.
- **Export:** the run counts as changed since export, so the next export is `_v2`.
- **Contract:** `step_delete { stepId }` → `RunView`.

### F3. Delete a run from Home → Recent runs
- **The control:** each Recent runs row has a "Delete" icon button (`.del-run`, aria-label "Delete run <title>").
- **Confirmation in the app** (a modal-style card, never a native dialog):
  - Title: "Delete this run?"
  - Body: "<title> · <date> · N steps, M screenshots, K reports. It moves to the Trash (Recycle Bin on Windows), where you can restore it."
  - Buttons: [Move to Trash] (danger) and [Cancel] (default focus). Esc cancels.
- **What happens:**
  - The whole run folder goes to the OS Trash or Recycle Bin (crate `trash`). It's never deleted permanently, so evidence can be recovered.
  - The run leaves Recent runs, and a toast says "Run moved to Trash".
- **The run that's open now** (active or in Review) can't be deleted. The button is disabled with the title "Finish or close this run first".
- **If moving to Trash fails** (permissions, network drive): an error names the folder, and nothing is removed from the list.
- **Contract:** `run_delete { runId }` → the updated recent-runs list.

## G. Improvements from real-use review (manager, 19 Dec 2026)

Sources: the owner's real runs in `~/Testmate QA Evidence Results` (reports, `session.jsonl`, manifests) and a tester walkthrough of every screen.

- **G1. A capture toast never outlives its step.**
  - Problem: "Saved Fig 1.1" stayed visible on step 2 (0 images), on the Fail panel and on Review, so it looked as if the old screenshot belonged to the new step.
  - Rule: the toast hides after 5 s (H3 Undo window, decided 19 Dec; this supersedes the earlier 2.5 s), and also at once on any step change, screen change or new toast.
- **G2. A result without evidence gets a nudge, not a block.**
  - Problem: a real run exported as PASSED with 0 screenshots, after its only image was removed.
  - Fail and Blocked panel: when the step has 0 images, show "No screenshot for this step yet." with a [Capture now] button. It captures with the panel hidden, then returns to the panel.
  - Export: when any step with Pass, Fail or Blocked has 0 images (steps auto-Blocked because an earlier failure stopped the run are not listed), show an inline warning before writing: "2 steps have a result but no screenshot: Step 1 (Pass), Step 4 (Fail)." with [Export anyway] and [Back to review].
  - `RunView.stepsWithoutEvidence: [{number, text, status}]`.
- **G3. A duplicate capture is flagged.**
  - Problem: in a real run, Fig 1.1 and Fig 1.2 were identical, captured 4 s apart.
  - Rule: when a new image's SHA-256 equals the step's previous image, keep it, but the toast says "Same as the previous screenshot" with [Remove].
  - `CaptureOutcome.duplicateOf: evidenceId?`.
- **G4. No empty placeholder steps in Quick-run reports.**
  - Problem: "4. new · Not run · 0 images" appeared in a real report.
  - Rule: at Finish, a Quick run drops steps that have no images and status Not run (StepDeleted events, F2), and Review shows "Removed 1 empty step".
  - Planned runs keep Not run steps, because those are real test-case steps.
- **G5. Quick-run names and titles.**
  - Problem: the default title was "untitled_2026-12-19_0000", the file stem repeated the date (`QUICK_untitled_2026-12-19_0000_Passed_2026-12-19_0000`), and the report title read "QUICK aaa".
  - Default title: "Quick run" plus the start time in the system format (F1).
  - Report title: "Quick run · <title>". Planned runs keep "<caseId> · <title>".
  - The file stem uses a slug of the title and never repeats the date when the title already holds it, for example `QUICK_checkout-flow_Passed_2026-12-19_0005`.
- **G6. Report page 1 is tidier.**
  - Unrecorded environment fields go on one line, "Not recorded: App base URL, Build, Browser, Test account", instead of one "Not recorded" line each.
  - The summary is a table: #, Step, Result (coloured as in the heading), Images.

## H. Settings screen and the missing MVP capture items (manager, 19 Dec 2026)

The owner noticed there is no Settings page. M11, M13 and parts of M4 and M5 were never built. Build them now, in this order.

### H1. Settings screen (M11, M13)
- **Where:** Home gets a ⚙ Settings button next to "Run the pre-check". It opens `#settings` (full window), with tabs down the left. Changes save as you go, with a "Saved" note.
- **Storage:** values live in `testmate.yml` in the app config folder. A syntax error starts the app with defaults and shows the line number (AC-M11.N1). Show only tabs for shipped features.
- **Contract:** `settings_get` → `Settings`; `settings_set {patch}` → `Settings` or a field error; `settings_reset` (with confirm); `pick_folder` → a path.
- **General:**
  - Tester name: default is the OS user.
  - Theme: Follow system · Light · Dark.
  - Reset to defaults (with confirm).
- **Capture:**
  - What to capture: Full screen · Selected region · Ask each time.
  - Which screen: Screen with the app under test (the screen the bar is not on, else the main one) · All screens · Main screen.
  - Move to next step after Pass: on.
  - Date and time stamp: off by default; drawn on report images only, never on originals. Format follows F1 or is set explicitly, with a position (Below · corners).
- **Output and reports:**
  - Save reports to: a folder picker plus "Open folder".
  - Folder for each run: `{date}/{case}` · `{case}/{date}` · one folder for all.
  - File name pattern with tokens `{case} {title} {result} {date} {time} {tester}`. The live preview must be byte-equal to the real path (AC-M13.R2). An unknown token blocks saving and shows the reason.
  - Formats: Word on, PDF on. At least one must stay on.
  - Report image format: PNG (full resolution) · JPEG 90 (smaller files). Originals stay PNG.
- **About:** version, licences, "Run the pre-check", "Export diagnostics" (a zip of logs only, no evidence), and the releases page link.

### H2. Selected-region capture (M5)
- In region mode, Capture shows a full-screen dimmed overlay on each display. The tester drags a box (Esc cancels). Enter reuses the last box only if the display, rectangle and scale all match (AC-M05.4).
- The overlay and the bar are absent from the image.
- Evidence records `mode: region` and the rect.
- The bar's ⋯ menu gets "Capture region once".

### H3. Capture safety (M5)
- **Black-image warning (AC-M05.N1):** if over 99% of pixels have luminance ≤ 5, the toast says "This screenshot is almost all black. Protected video (Netflix, Prime Video) and some apps block screenshots." with [Remove] and [Keep]. This would have caught the owner's Prime Video capture.
- **The capture toast** shows a small thumbnail and [Undo] for 5 s (AC-M05.5). This merges with G1 and G3: one toast component.

## I. Browser plugin: API and console evidence (S7, v1 slice) (manager, 19 Dec 2026)

PRD section F is the full design. This slice ships the core loop. Debugger mode only; the page hook, proxy, WebSocket and SSE come later.

### I1. Pieces and owners
- **`extension/`** (new; extension dev): Chrome/Edge MV3.
  - `manifest.json` gets a fixed `key`, so the unpacked ID is stable and can go in `allowed_origins`.
  - Permissions: `debugger`, `tabs`, `nativeMessaging`, `storage`.
  - It has a service worker and a small popup showing connection state, the tab under test and the number of calls recorded.
- **`crates/testmate-nm-host`** (new crate; backend): the native-messaging host binary.
  - It speaks Chrome's length-prefixed JSON on stdin/stdout and relays it to the desktop app over a Unix socket (mode 0600, in the app data dir) or a per-user named pipe on Windows.
  - Messages are capped at 1 MB.
- **Desktop** (backend):
  - A socket server, plus host manifest registration for Chrome and Edge on macOS and Windows (HKCU).
  - Pre-check rows NativeHostRegistered and CompanionExtension become real. The Fix for the host registers it; the Fix for the extension opens the install guide.
- **UI** (UI dev): the Fail panel "API calls" tab and Settings → API evidence (connected browsers, Test, Disconnect).

### I2. Connection and security (owner decision 19 Dec: no pairing code)
- **Zero-step connect.** The installed extension connects through native messaging on its own. Chrome launches the host only for extension IDs in `allowed_origins`, and the socket only accepts the same OS user (peer uid on Unix, pipe ACL on Windows).
- **Session secret.** The desktop app writes it to `<app data>/nm-secret` (0600, per-user ACL on Windows) and rotates it at each app start. The host reads the file and hands the secret to the extension in its first reply. Every message carries an HMAC-SHA256 made with it, and messages without a valid HMAC are dropped and logged (EC-S7.24). No keychain and no code to type.
- **Settings → API evidence** lists the connected browsers, for example "Chrome — connected" and "Edge — not installed". Each row has [Test], which sends a test call and shows it arriving, and [Disconnect].
- When more than one browser is connected, Run setup's "Where are you testing?" picks one. The default is the browser that sent the last message.

### I3. Recording
- At run start, the app tells the extension the run is active.
- The extension attaches `chrome.debugger` to the tab under test (default: the active tab), plus every tab or popup opened from it (`Target.setAutoAttach`, flat).
- It enables `Network` and `Runtime` / `Log`, keeps Fetch/XHR/Document calls (skipping images, fonts, CSS and JS), and fetches each body with `Network.getResponseBody`.
- **Masking happens in the extension, before sending:**
  - headers `Authorization`, `Cookie` and `Set-Cookie`, and any name containing token, secret, password, otp, card, cvv or cvc, in headers, query strings and JSON at any depth
  - masked values become `"•••"` and are flagged `_masked`
- Bodies are cut at 1 MB.
- **Ring buffer** in the desktop core, in memory only: 500 calls or 50 MB, oldest dropped first with a count, cleared at run end. Console errors and warnings go in their own ring.
- Recording stops at run end, and the debugger detaches.

### I4. Fail panel "API calls" tab
- It lists failed calls (status ≥ 400 or network error) from the last 60 s, then the 5 most recent.
- Search filters the whole buffer as you type: URL, method, status ("500", "4xx") and body text.
- An empty state names the tab, and when not paired shows [Connect browser] (EC-S7.01).
- "Recording since 14:32:05" is in F1 format.
- Calls polling the same path are grouped with a count ("×14"), and each one can still be selected.
- The tester selects calls, previews them (masked), and clicks Attach.
- **Saved files:**
  - `files/step-{stepId}_api-K.json` for each call
  - `files/step-{stepId}_console.txt` with console errors from 30 s before to 5 s after
  - the hashes go in the manifest
- **Report:** the step gets an "API calls" table (method, URL, status, time relative to the nearest Fig) and the console excerpt.

### I5. Tests
- Unit tests for masking (a seeded corpus with 0 unmasked values, EC-S7.22), ring buffer drops, HMAC reject, and length-prefix framing.
- A Playwright e2e with Chromium loading the unpacked extension. A local test page calls `/api/ok` and `/api/fail` (500). The extension streams into a test socket server, and calls arrive masked.
- Host plus desktop: a selftest path sends signed messages through the real host binary into the core buffer, then attaches to a step and exports. The JSON and the report table appear.

### I6. Distribution: free, self-installed (owner decision 19 Dec)
- **No store and no fees.** The extension is bundled in the app as a Tauri resource (`extension/`).
- **Settings → API evidence → "Install browser extension"** (command `extension_install`):
  1. It copies the bundled extension to a fixed per-user folder: `~/Testmate QA Evidence/Browser extension` on macOS, `%USERPROFILE%\Testmate QA Evidence\Browser extension` on Windows. The path never changes across app updates.
  2. It shows a 3-step guide: open `chrome://extensions` or `edge://extensions` (button), turn on Developer mode, click Load unpacked and pick the folder (button: Open folder).
- **On app update:** if the bundled version is newer, the folder is refreshed and Settings says "Extension updated — click Reload on chrome://extensions". The fixed manifest `key` keeps the ID stable, so `allowed_origins` and the connection keep working.
- **The pre-check row CompanionExtension** has the Fix "Install browser extension", which runs the same flow.
- **The install guide** gets an "For IT" note: Developer mode can be blocked by policy (`DeveloperToolsAvailability`, `ExtensionInstallBlocklist`). IT can allow the folder, or force-install it by policy.
- **Store listings stay optional for later:** Edge Add-ons is free; the Chrome Web Store has a one-time USD 5 fee.

### Not in this slice
Store publishing, the page-hook fallback, WebSocket/SSE, HAR export and device emulation.

### H2b. Selected region: draw every time or same region every time (owner request, 19 Dec)

- Settings → Capture → **Selected region** shows two options (only while it is chosen):
  - **Draw the region every time** (default): the overlay opens at each capture, as in H2.
  - **Same region every time (draw it once)**: the first capture opens the overlay; the box is saved (`fixedRegion` in `testmate.yml`, physical pixels plus display id and scale). Later captures crop that box from a fresh capture of the same display, with no overlay.
- The saved box shows as "Saved region: W × H px"; **Draw again** clears it, so the next capture draws and keeps a new one.
- If the display, scaling or resolution changed so the box no longer fits, the overlay opens again and the new box replaces the old one.
- ⋯ → Region ("Capture region once") always draws a one-off box and never changes the saved one.

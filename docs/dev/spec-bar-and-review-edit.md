# Spec: capture bar layout and editing in Review (owner decisions, 2026-12-18)

Status (19 Dec 2026): sections A–J are built and committed (up to 2de3510). Section K (with K-R1, K-R2 and the final K-R3) is built, tested and installed, not yet committed. Next: the MCP server (`spec-mcp.md`, section L), after the section K commit.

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
- **Errors.** Capture-library errors become tester messages: permission errors become the message above, a missing display becomes "No screen was found to capture.", anything else becomes "The screen could not be captured: … Try again, or open the pre-check." The bar keeps that message until the next action, with Retry and Open pre-check (review F08-6).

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
  - Placement on the bar (owner fix, 19 Dec; replaces the F06-4 "over the step text" placement): the bar's rows sit at the top (6 + 38 + 4 + 32 = 80 px of the 112 px window) and the toast shows in a status line under row 2 (24 px, 8 px from each side, 3 px from the bottom). It never covers the step text, the image count, Finish or a row-2 button, at 480 px and at the narrow (≤ 420 px) width. One line: thumbnail 32 × 20, buttons 20 px high, text cut with "…" and given whole in the tooltip and to screen readers (aria-live unchanged). Hover and focus still pause it.
  - The restore notice (F12-3) uses the same line. One at a time: a toast takes the line and the notice comes back when it hides. Both hide the bottom hints ("Capture at least one screenshot first.", "All N steps marked.") until they go; while the Result menu is open its keys hint keeps the line (U undoes). With the whole step text open (F06-8), row 1 scrolls within 42 px while the line shows. The bar size stays 480 × 112.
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
  - Move to the next step after Pass or Fail: on.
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

## J. Jira upload (M9), privacy check (M10), hotkeys (M4), config levels (M11)

Owner request 19 Dec: build all remaining Must features except M12 (signing). PO decisions below follow the PRD (Jira integration, Hotkeys, Settings tabs, Config files); where the PRD is silent the decision is marked **Decision**.

### J1. Settings → Jira tab (Cloud only)
- Fields: Use Jira (off) · Site URL (`https://…`, required; anything not https is refused) · Email · API token · Token expiry date (optional) · Attach: Report (Word+PDF, always) / Images zip (off) / API and console files (on when present).
- **The token lives in the OS keychain** (macOS Keychain, Windows Credential Manager; `keyring` crate, free). It is never written to testmate.yml, never logged, never sent to the UI: the UI sees `hasToken: true/false` and can only set or remove it.
- Expiry: a warning on the Jira tab and on Home 14 days before the entered date; expired → upload is off with "Token expired: enter a new one".
- **Test connection**: GET `/rest/api/3/myself` → "Connected as <displayName>". 401/403 → the reason in the tab. No network → "Can't reach <site>".
- **Remove Jira credentials** (confirm) deletes the token from the keychain and clears email.
- `jira.*` keys are read only from the user file or `--config` (never a project file, J4).

### J2. Upload a run (M9)
- Where: Done screen and Review show **Upload to Jira** when Use Jira is on. Recent runs on Home show a "Not uploaded" chip for queued runs with **Retry now**.
- Issue key: the case's Jira column, or Run setup's "Jira issue key"; if empty, the upload dialog asks for it (pattern `[A-Z][A-Z0-9_]+-\d+`).
- Before the privacy check: GET issue (exists), GET `/rest/api/3/mypermissions?issueKey=…&permissions=CREATE_ATTACHMENTS,ADD_COMMENTS`, GET `/rest/api/3/attachment/meta` (enabled, uploadLimit). Any failure shows its reason and stops; nothing is sent.
- Then the privacy check (J3); then upload:
  1. If any image is left out: export a new report version without it (a "Removed before upload" placeholder in its place); the manifest marks it `excludedFromUpload: true`.
  2. Idempotency: GET the issue's comments and attachments; skip files already attached with the same name; skip the comment if one already contains `testmate-run:<uuid>` for this report version.
  3. Attach as multipart POST `/rest/api/3/issue/{key}/attachments` with `X-Atlassian-Token: no-check`.
  4. One ADF comment: overall result, counts per status, tester, date, environment (OS, app version), file names, manifest SHA-256, `testmate-run:<uuid>`; a later upload's comment names the version it replaces. Old attachments are never deleted.
  5. A new `JiraUploaded {issueKey, reportVersion, attachmentIds, commentId}` event in session.jsonl.
- Failures: no network / 5xx → queued ("Not uploaded", the reason, auto-retry when the network is back, Retry now); 429 → wait `Retry-After` + jitter (max 3 tries) then queue; 401/403 → open Settings → Jira with the reason; 404 → "Issue <key> not found or you can't see it"; 413 or over `uploadLimit` → PDF only, then report images as JPEG, then queue with "Too large for this Jira site".
- **Decision:** the automatic retry sends exactly the file set confirmed in the privacy check for that queued item; **Retry now** opens the privacy check again (AC-M10.3). The queue lives in `<app data>/jira-queue.json` and survives restarts.
- Progress: a modal with per-file progress and Cancel (cancel stops before the next request; a partial upload is completed idempotently by the next try).

### J3. Pre-upload privacy check (M10)
- A modal listing every image as a thumbnail with a **Leave out** toggle, and every file (Word report, PDF report, images zip if on, API calls, console) as a row with a toggle and its size.
- "I checked for personal data" checkbox; **Upload** stays disabled until it is ticked; changing any toggle clears the tick.
- Runs before every outbound call: Upload and Retry now.
- Leaving out every report file is refused ("Keep the Word or PDF report").

### J4. Hotkeys (M4)
- Settings → Capture gets a **Hotkeys** list, one row per action: Capture (⌘⇧F8), Region (⌘⇧F9), Result menu (⌘⇧F10), Show or hide bar (⌘⇧F7), and unassigned Pass, Fail, Blocked, Skip, Next, Previous, Undo, Focus bar. Each row: the key, **Record**, **Clear**, and a state: OK / "Used by another app" / "Same as <action>". Record refuses a key another action already has ("⌘⇧F8 is already used by Capture…") and keeps listening; "Same as" can then only come from a config file (fix 19 Dec: one key runs one action).
- Record: press a combination with at least one of ⌘/Ctrl/Alt plus a key (Shift alone is not enough; Esc cancels). The change registers at once; a failed registration keeps the row with the conflict state and the old key stays unregistered.
- Region key captures a region (using the region setting from H2b). Result menu shows the bar with focus; inside it P Pass, F Fail, B Blocked, K Skip, N Next, ←/→ previous/next, U Undo, Esc returns focus to the app under test.
- Pass/Fail/Blocked/Skip from a hotkey follow the same rules as the bar (Fail/Blocked open the Fail panel).
- Stored as `hotkeys: {capture, region, resultMenu, showHideBar, pass, fail, blocked, skip, next, previous, undo, focusBar}` ("" = none).
- AC-M04.3: the pre-check's existing hotkey row stays; no extra first-launch key test (**Decision**: the pre-check row already registers the Capture key and reports a conflict).

### J5. Config levels (M11)
- Levels, highest first: `--config <path>` · `testmate.yml` next to the loaded test-case file · the user file · defaults. Merged key by key.
- **Decision:** files keep the flat keys Settings already writes (`captureMode`, `fileNamePattern`, …); the PRD's nested example is documentation only.
- A project file may set only output, capture, report and import keys (`captureMode`, `regionMode`, `captureScreen`, `stamp*`, `outputDir`, `folderLayout`, `fileNamePattern`, `format*`, `reportImageFormat`, `advanceOnPass`). Other keys in it are ignored and listed in a notice. `hotkeys` are user-only for project files. `fixedRegion`, `captureProtection`, `jiraCloudId`, `jiraTokenKind` and `jiraTokenExpiry` are user-only: neither a project file nor `--config` may set them (a shared file must never turn capture protection off).
- First use of a project file: a dialog shows its contents and asks **Trust this file** / **Ignore it**; the answer is remembered per file path + SHA-256 (a changed file asks again).
- Settings shows "Overridden by <path>" under a value set by a higher level, and that control is disabled. Settings always writes the user file.

### J-R1. Review round 1 amendments (19 Dec; these override J1–J5 where they differ)
1. **AC-M04.3 restored.** First launch, after the pre-check: "Press ⌘⇧F8 once to check the Capture key". If nothing arrives in 10 s, offer the alternative set ⌘/Ctrl+Alt+Shift+F8/F9/F10 with **Use these** / **Keep and set later**. Done once, remembered.
2. **Token safety.**
   - The keychain entry is keyed by site+email. Changing the site or email clears `jiraHasToken`.
   - The site must be `https://<host>` with no path, user info or port.
   - HTTP redirects are off.
   - Hosts that resolve to loopback, private, link-local or unspecified addresses are refused.
   - rustls only; no certificate overrides.
   - The token is sent only to the configured site, or to the gateway in item 3.
3. **Scoped tokens.**
   - Option "Scoped token" uses `https://api.atlassian.com/ex/jira/{cloudId}`.
   - The cloudId is read from `<site>/_edge/tenant_info` at Test or first use, and stored. Classic tokens use the site.
   - View field `jiraTokenKind: "classic" | "scoped"`.
4. **The automatic retry amends the PRD:** it resends only the file set confirmed for that queue item. A changed run (new export) drops the item back to "Needs check", and Retry now always reopens the check.
5. Leaving out an api or console file re-exports the report without that appendix entry.
6. **Idempotency.**
   - Page through comments to the end (`GET /issue/{key}/comment?startAt=…`).
   - Read attachments with `GET /issue/{key}?fields=attachment`.
   - The marker is `testmate-run:<uuid> v<N>`, where N is the report version.
   - Files match on name and size.
7. **Errors (AC-M09.N1).**
   - 401, 403, 404 and 413 all keep the item queued with its reason.
   - After an interactive upload, 401/403 offers **Open Jira settings**. A background 401/403 never opens anything: the item shows **Reconnect**.
   - An expired token shows Reconnect.
8. **Hotkey registration failure:** the old key stays registered, the row shows "Used by another app", and nothing is saved. `hotkey_set` returns the view with that row's state `conflict` and the old accelerator.
9. **Record.**
   - Uses `KeyboardEvent.code` (the physical key) and shows the layout's label.
   - Refused with "Reserved by the system": ⌘Q/W/H/M/Tab/Space, ⌘⇧3/4/5, Ctrl+arrows, Alt+Tab, Alt+F4 and any Win key.
   - `hotkey_suspend` ends by itself after 10 s or when the window loses focus.
10. **Not exported, or edited since export:** the button reads **Export and upload**. It exports a new version first, then runs the privacy check.
11. **Config errors and trust.** A YAML syntax error in any level gives defaults for that level plus a notice with the file and line (AC-M11.N1). Trust answers are stored in the user data folder (`trusted-configs.json`), never in the project file.
12. **Jira API details.**
    - The multipart field is `file`.
    - Read `permissions.<KEY>.havePermission`.
    - The ADF body is `{type:"doc",version:1,content:[{type:"paragraph",content:[{type:"text",text:…}]}…]}` with no empty text nodes.
13. **Corrections.**
    - J1 cross-reference: "never a project file, J5".
    - J1 Attach "Report": the formats exported (Settings → Formats), not "always Word+PDF".
14. **Contract additions.**
    - `jira_prepare` returns `prepareId`, and `jira_upload` requires it.
    - New `jira_queue_remove {runId}`.
    - Deleting a run removes its queue item.
15. **macOS conflicts:** shown when registration fails. "Used by another app" can't be detected for every case on macOS, and that is noted in the test plan.
16. **Test connection** also runs `mypermissions` on an issue key typed into the optional "Check issue" field on the Jira tab.

### J-R2. Review round 2 amendments (19 Dec; override J and J-R1 where they differ)
1. **TLS on company networks (EC-9.13):** rustls with `rustls-platform-verifier`, so the OS certificate store is used and TLS-inspecting proxies work. The system proxy and PAC are honoured. No per-site certificate overrides.
2. **Test-only base URL:** in debug and test builds only, `TESTMATE_JIRA_TEST_BASE` may point at `http://127.0.0.1:<port>` for the mock-Jira contract tests. It is compiled out of release builds (`cfg(any(test, debug_assertions))`).
3. **Exporting before upload:**
   - `jira_prepare {runId, issueKey?, export?: bool}`.
   - With `needsExport` and no `export` flag, it returns `needsExport: true` and no files.
   - With `export: true`, it exports a new version first.
   - The old "not exported yet" error is removed.
4. **Queue state `needsAction`** covers 403, 404, 413 and attachments being off. It is never retried automatically. Actions: Retry now, Change issue key, Remove. `jira_retry {runId, issueKey?}`.
5. **Attachment limit and the 401 quirk:**
   - A failure or 302 from `/attachment/meta` means "limit unknown", not a stop.
   - File sizes are checked against a known limit before sending.
   - A 401 on the attachment POST after `/myself` passed is treated as too large (JRACLOUD-75756).
6. **AC-M04.N1 at startup:** a Home banner "N hotkeys could not be set" with **Open Settings**.
7. **A user file that failed to parse is never overwritten.** Settings changes are blocked with "Fix line N in <file> or Reset". Reset first writes `testmate.yml.bak`.
8. **`jira_upload` result:**
   - Adds `reasonCode`: `network | rateLimited | auth | forbidden | notFound | tooLarge | attachmentsOff | cancelled`.
   - `status` may be `"cancelled"`.
9. **Scoped tokens need** `read:jira-user`, `read:jira-work` and `write:jira-work`. The help text lists them, and Test names a missing scope when Jira reports it.
10. **First-key check:**
    - During the check, the Capture key only emits `hotkey-check` and takes no screenshot.
    - The alternative set is ⌘/Ctrl+Alt+Shift+F7/F8/F9/F10.
11. **Comments:**
    - The comment POST body is `{ "body": <ADF doc> }`.
    - The marker search joins a comment's text nodes before matching.
12. Changing the site or email deletes the old keychain entry.
13. The PRD's default config file is shown in flat keys (updated in docs/PRD.md).

### J-D. Manager decisions after the build (19 Dec)
- **"Open Jira settings" is offered only for 401** (bad or expired token). A 403 is a permission problem on the issue, so it goes to needsAction (Change issue key / Remove), where Settings can't help.
- **401/403/404 may come from `jira_prepare` or from `jira_upload`; both are handled.** A failure in prepare stops before the privacy check and queues nothing. A failure in upload queues the item with its state.
- **The Undo hotkey** does what the bar's Undo does: it removes the last capture of the current step, within the toast's Undo rules.
- **Expired token:** Upload is disabled with "Token expired: enter a new one in Settings → Jira", and the backend also refuses.
- **The trust dialog shows `projectConfig.contents`** (up to 8 KB), so the tester sees what they are trusting.

## K. PDF/A-2b, Connect browser doc, Verify run (S3b), Log bug and Link bug (S2), basics fixes (manager, 19 Dec 2026)

Status: built (uncommitted on top of 2de3510). K-R3 is final where the rounds differ.

Owner request: build the 4 next items, review the spec 3 times, then build, optimise 3 times and verify. Every item must also pass the **basics checklist** (memory: basics-before-spec):
- unique keys and names
- backend validation of every input
- no silent data loss
- confirm destructive actions
- empty and error states that say what to do
- keyboard access
- prevention over "warn but allow"

### K1. PDF report is PDF/A-2b (M8, AC-M08.1)
- `export/pdf.rs` saves with printpdf `PdfConformance::A2B_2011_PDF_1_7`:
  - XMP metadata: `pdfaid:part=2`, `conformance=B`, title = report title, creator tool "Testmate QA Evidence <version>"
  - an sRGB output intent (printpdf's embedded profile)
  - a trailer document ID
  - embedded Noto Sans (already the case)
  - no encryption, no JavaScript, no external links that act
- Images stay lossless at full screen size (owner rule): PNG passthrough as today, DeviceRGB under the sRGB output intent.
- The report's info dictionary and XMP agree: same title, same dates in UTC. PDF/A needs a plain ASCII-safe producer string.
- **Check:** a unit test runs printpdf's `preflight` with `PreflightProfile::PdfA2b` on an exported report and expects 0 findings. The selftest does the same.
  - If veraPDF (free, Java) is on PATH, `scripts/verify-pdfa.sh` validates a sample; CI may add it later.
  - Do not add a dependency for this.
- Done when: preflight is clean, the PDF still opens in Preview/Edge/Acrobat Reader, image pixels are identical to before, and export time stays within +10% of the round-3 figure (20 images ≈ 0.14 s).

### K2. PRD "Connect browser" rewritten to match what shipped (doc only)
- Remove the store install and the 6-digit pairing code.
- Describe:
  - the self-installed extension (I6)
  - zero-step native-messaging connect with a per-start session secret (I2)
  - the copy-`chrome://extensions` button, Copy folder path and Load unpacked steps
  - the "started debugging this browser" bar
  - Test call
  - the IT note
- Also fix any other PRD text that still says pairing (search "pair").

### K3. Verify run (S3b)
- **Help → Verify run…** (Home menu and Done screen): a folder picker for a run folder, or the current run on Done.
  - Shows one row per file: Unchanged / Changed / Missing / Not in manifest, plus a summary line, for example "All 14 files unchanged" or "1 changed: images/fig-3.png".
  - A changed file names the file. Nothing is repaired or rewritten.
- **CLI:** `<program> verify <folder>` (the installed binary, also `--verify <folder>`; the usage text shows the short program name plus one "Full path:" line, F22 P2-6).
  - Prints the same rows.
  - Exit codes: 0 = all unchanged, 1 = something changed or extra, 2 = a file or manifest.json is missing or unreadable, 3 = usage error.
  - On Windows (GUI subsystem) it attaches to the parent console (`AttachConsole(ATTACH_PARENT_PROCESS)`), so output shows in cmd/PowerShell.
  - It never opens a window.
- **Rules:**
  - Hashes are recomputed with SHA-256 streaming (no full file in memory).
  - Paths in the manifest must stay inside the folder: `..`, absolute paths and symlinks pointing out are reported as Changed ("unsafe path") and never read.
  - Removed images listed as removed are reported "Removed (as recorded)", not Missing.
- **Jira check (optional, UI only):** when the run was uploaded and Jira is set up, a "Check against Jira" button compares the local manifest hash with the `manifest.json SHA-256` line in that run's Jira comment (found by the run marker). It reports Match / Differs / Not found, and runs no privacy check (it sends nothing). The CLI never uses the network.
- Core logic lives in `testmate-core` (pure, wasm-safe, takes a file-reader trait), so it can be unit-tested and reused.

### K4. Log bug and Link bug from a failed step (S2)
**Entry points:** Fail panel and Review (on a step with status Fail or Blocked). Two buttons: **Log bug in Jira** and **Link existing bug**. Hidden when Jira is off; disabled with a reason when Jira is set up but no token is stored.

**Settings → Jira additions:**
- **Bug project** key (`jiraBugProject`).
  - Required for Log bug. Validated by Test connection: it must exist, the user needs CREATE_ISSUES there, and a Bug issue type must exist (else the first issue type named "Bug"/"Defect" is chosen, else the tester picks one).
- **Link type** dropdown (`jiraBugLinkType`), filled from `/rest/api/3/issueLinkType`. Default "Relates" (or the first type if the site has no "Relates"); the tester can change it per bug.

**Log bug flow:**
1. Privacy check (M10) for the images and files that will go with the bug. By default these are the failed step's images and attached API files; earlier steps' images are opt-in.
2. A bug form, pre-filled and editable:
   - **Summary:** "<case id> step <n> failed: <step text>", cut to 255 characters
   - **Description (ADF):**
     - steps 1..n with their test data
     - expected vs actual
     - environment (OS, app version, browser from S7 if any)
     - first-seen UTC
     - "Reproduced k of n attempts" (from retries)
     - correlation IDs from attached API calls
     - the run marker
   - **Priority** if the project has it
   - **Required custom fields:** read from create-metadata (`/rest/api/3/issue/createmeta/{project}/issuetypes/{id}`). Only these field types are rendered: string, number, option, multi-option, user picker by search, date. Any other required type shows "This project needs field X that Testmate can't fill: create the bug in Jira and use Link existing bug". Nothing is half-created.
   - **Labels:** `testmate` plus the idempotency label `testmate-<bugUuid>`, which is not editable
3. **Create:**
   - Before creating, search JQL `labels = "testmate-<bugUuid>"` in the bug project. If a bug with that label is found, reuse it, so a retry after a timeout creates exactly one bug (AC-S02.N1).
   - Then attach the chosen files (by file name, skip ones already there).
   - Then link to the tested issue with the chosen link type (skip if the link exists).
   - Each sub-step is idempotent.
4. **Result:**
   - The step records `bugKey`. The bar/Review shows "Bug QA-123" as a link, and the report lists it in the step.
   - A second Log bug on the same step asks "This step already has QA-123: log another?" (uniqueness basic).
   - **No network or 5xx:** the bug draft is queued in the same Not uploaded queue as a "Bug" item, with Retry/Edit/Remove. It retries on reconnect with the same bugUuid.
   - **401/403/404/413/429:** same outcomes as J2.

**Link existing bug:**
- Type a key (validated `[A-Z][A-Z0-9_]+-\d+`) or search text. The search is JQL `text ~ "<escaped>" AND project = <bugProject> ORDER BY updated DESC`, max 20, shown as key, summary and status.
- On pick: the issue must exist and be readable, then an issue link to the tested issue is created, and the step records `bugKey`.
- Linking the same bug twice to the same step is refused ("Already linked").

**Events and model:**
- Event `BugLinked {stepId, key, created: bool, bugUuid?}`, with `#[serde(other)]` forward-compat.
- The report and the Jira upload comment list bugs per step.

**Security:** same client rules as J (no redirects, no private IPs, token only in the keychain). JQL text is escaped (quotes, backslashes) and length-capped at 200.

### K5. Basics fixes from the eng and QA audits (19 Dec)
Each fix gets a negative test that fails before the fix. E = backend (eng audit), U = UI (QA audit). PO decisions are inline.

**Backend**
- **E1. A bad value never wipes settings (High).** A value that fails `validate()` in any settings file (user or project) drops only that key, with a notice naming the key and line. All other keys load. The user file is never saved over after a parse or validation failure until the tester fixes it or chooses Reset. Reset first keeps a `.bak` copy.
- **E2. One key, one action, on every path (High).**
  - `validate()` checks hotkeys: `check_new` rules plus uniqueness.
  - `settings_set` refuses a `hotkeys` patch, so only `hotkey_set` changes keys.
  - A settings file with a duplicate keeps the first action's key, drops the later one, and shows a notice.
  - The "Same as" state is removed.
  - The PRD text that allowed "Same as" from a config file is reworded.
- **E3. Removed means gone from everything shareable (High).**
  - On export, originals of removed images are deleted from the export folder.
  - If older report versions in that folder still contain a removed image, the export result offers "N older reports still show a removed image: [Move to Trash] [Keep]", with Move to Trash as the default button.
  - The manifest keeps listing removed images as removed.
- **E4. Credentials are deleted only on request.** Editing the Jira site or email never deletes a token. Tokens are keyed by site + email. A token left for an old account is removed only with Remove token, and Settings shows "A saved token for <old email> is not used: [Remove]".
- **E5. Never overwrite what could not be read.** A damaged `jira-queue.json` or `trusted-configs.json` is renamed to `.bak` and a notice is shown. A new file is started only after that.
- **E6. Undo for removing an image and deleting a step.**
  - New events `EvidenceRestored` and `StepRestored`.
  - Remove (image) needs no confirm but shows an Undo toast for 8 s.
  - Step delete keeps its confirm and also gets Undo.
- **E7. All-or-nothing apply of the alternative keys.** All four are checked first, nothing is saved if any fails, and the error names the key.
- **E8. One limits table, enforced in core** and mirrored by UI `maxlength`. Text is trimmed, and whitespace-only counts as empty.

  | Field | Max characters |
  |---|---|
  | title | 200 |
  | tester | 80 |
  | each env field | 200 |
  | step text and expected | 2,000 |
  | actual | 5,000 |
  | reason | 1,000 |
  | Jira summary | 255 |
  | bug description field | 5,000 |
  | search | 200 |

  An over-long value is refused with "<field> is too long (max N)", never cut silently.
- **E9.** Retry now checks the Jira key format first. The queue item is changed and saved only after prepare succeeds.
- **E10.** An upload that worked, followed by a failed local log write, shows "Uploaded to KEY; the local record could not be updated", is never queued, and logs the error.
- **E11.** An API call already attached to a step is refused for that step. `callIds` are deduplicated.
- **E12.** Unknown settings keys (from a newer version) are kept on save and shown once as a notice (EC-10.02).
- **E13.** Open samples writes a sample file only if it is missing.
- **E14.** One in-flight guard per run: a background retry and a manual upload of the same run never run at the same time; the second waits or is refused with "Upload already in progress".

**UI**
- **U1. Run setup starts clean for each run (High).** Title, Jira key, account and build are cleared. The case's own Jira key and title are filled in from the case. Tester and environment keep the last values (they rarely change).
- **U2. Review has Back (High).** "← Home" is always shown, or "← Back to run" while the run is active. Looking at an old run never forces Continue testing or Export.
- **U3. Typed text is never lost (High).** Esc or Cancel on the Fail, Blocked or Skip panel keeps the text as a draft for that step and status, and the draft comes back on reopen. Drafts are kept in the session, as M7 requires for unsaved notes.
- **U4. A global hotkey can't steal common shortcuts.** In UI and backend `check_new`: a key with only ⌘/Ctrl plus a letter or digit is refused ("would take over Copy/Paste… in every app: add ⇧ or ⌥"). F-keys with ⌘/Ctrl alone are allowed.
- **U5.** The Done screen's file labels follow the real format: "Report (Word)", "Report (PDF)", or both.
- **U6. Test connection uses the pasted token.** If the test passes, the token is saved and the field cleared ("Token saved"). If it fails, nothing is saved and the field is kept.
- **U7.** Reopening Blocked keeps the saved reason category.
- **U8. One Jira key rule everywhere:** trim, convert to capitals, then the core regex `^[A-Z][A-Z0-9_]+-[1-9][0-9]*$`. The core accepts `_` too. An error shows under the field and focus moves there.
- **U9.** Esc during an upload does nothing. The Cancel button asks "Stop the upload? Files already sent stay on the issue."
- **U10. One checkbox meaning in the privacy check.** Every image and file row has an **Include** checkbox, ticked by default. Leaving something out means unticking it. A summary shows "Sending 6 of 8".
- **U11.** Tester, title and every text input are trimmed, with `maxlength` from E8. Whitespace-only shows "Tester can't be empty" where the field is required.
- **U12.** Esc on Settings goes back. A disabled Finish run shows its reason as visible text under the bar ("Capture at least one image first"), not only in a tooltip.
- **U13. Test-suite gaps.** `IS_MAC` uses a case-insensitive check (`/mac/i`), and the suite also runs the hotkey and label tests with Mac labels. The mock can open seeded past runs in Review.

### K6. Tests (QA owns)
- Unit: K1 preflight; K3 verify cases (unchanged, changed, missing, extra, removed, unsafe path, missing manifest, exit codes); K4 JQL escaping, idempotent create (mock Jira: timeout after create → retry finds the label → 1 bug), required-field rendering and unsupported-field refusal, link dedupe.
- Playwright (mock): Verify run screen states; Log bug form, privacy check, unsupported field message, queue item; Link bug by key and by search; duplicate-link refusal; second Log bug prompt.
- Every K5 fix gets a negative test that would have failed before the fix.

### K-R1. Review round 1 amendments (engineering; these override K where they differ)
**Blockers fixed**
1. **K4 idempotent create.**
   - Before the create POST, the app saves `BugDraft {stepId, bugUuid, fields}` as a session event, so the uuid survives a crash.
   - The idempotency search is `GET /rest/api/3/search/jql?jql=project = "<P>" AND labels = "testmate-<uuid>"&fields=key`. When an earlier create attempt returned an issue id, that id is passed in `reconcileIssues`.
   - After a create that timed out, the search is retried 3 times over 10 s before creating again. JQL search is eventually consistent.
   - `/rest/api/3/search` (removed by Atlassian) is never used.
2. **K4 create screen.**
   - Test connection and Log bug read createmeta.
   - If `labels` is not on the Bug create screen, they refuse with "Add the Labels field to the Bug create screen in project <P>".
   - Description, priority and environment are sent only if they are on the screen.
3. **K4 field shapes.**

   | Field type | Value sent |
   |---|---|
   | textfield | string |
   | textarea | ADF doc |
   | number | number |
   | select or radio | `{id}` |
   | multiselect, checkboxes, versions or components | `[{id}]` from `allowedValues` |
   | user | `{accountId}`, found with `/rest/api/3/user/assignable/search?project=` |
   | date | `YYYY-MM-DD` |

   Any other required field type gets the "can't fill" message. createmeta is paged (`startAt`/`maxResults`) and read to the end.
4. **K3 command line on Windows.**
   - The installer ships `testmate-verify.cmd` (`start "" /wait /b "%~dp0testmate-desktop.exe" verify %*` then `exit /b %errorlevel%`), so cmd and PowerShell get the exit code.
   - `AttachConsole(ATTACH_PARENT_PROCESS)` is called only when stdout has no handle, so redirects and pipes keep working. It is declared with `extern "system"`, so no new crate.
   - `main()` handles `verify` before `started_by_browser` and before Tauri starts.

**Should-fix edits**
5. **K3 files to ignore:** Verify ignores the same files the manifest writer skips (dotfiles), plus `Thumbs.db` and `desktop.ini`.
6. **K3 paths in the manifest.**
   - They are split on `/` only.
   - A path is refused if it contains `\` or `:`, starts with `/`, contains `..`, or has an empty part.
   - The folder is canonicalized once, and each file is checked with `symlink_metadata`, which also catches Windows junctions.
   - Names are compared after NFC normalisation.
7. **K3 removed images:**
   - A file listed in `removed` and absent from the folder = "Removed (as recorded)".
   - A file listed in `removed` that is still present = "Removed but still present" (exit 1).
8. **K3 and E3:** after Move to Trash, manifest.json is rewritten for the same report version, so Verify stays clean.
9. **K3 exit codes:** when both apply, 2 beats 1. An unsafe path counts as 1.
10. **K3 wording and the Jira check.**
    - The UI says "Unchanged against its manifest". A local check cannot catch someone who edits a file and manifest.json together, and the Jira check covers that case.
    - "Check against Jira" compares against the comment with the same `v<N>` marker.
11. **K3 hashing:** core takes a trait that gives `(sha256)` per path. Desktop implements it with `storage::sha256_file`, which already streams. Core needs no `sha2`.
12. **K1 metadata.**
    - Dates are set in UTC.
    - C0 control characters are removed from title and author.
    - A character missing from Noto Sans is drawn as "?" and counted in a notice, because PDF/A forbids `.notdef`.
    - The "ASCII-safe producer" sentence is dropped.
13. **K4 summary:** whitespace and newlines collapse to single spaces. The pre-fill is cut to 255; text the tester types beyond 255 is refused.
14. **K4 description:** the 5,000-character cap applies to text the tester types. The generated steps part is cut at 30,000 characters with "(N more steps in the attached report)".
15. **K4 text search:** the characters `+ - & | ! ( ) { } [ ] ^ ~ * ? \ : "` are replaced with spaces before quoting, and the project key is quoted too.
16. **K4 links.**
    - Direction: the bug is `outwardIssue`, the tested issue is `inwardIssue`.
    - Before linking, the app reads `GET /issue/{bug}?fields=issuelinks`. If a link with the same type, direction and key exists, it is skipped (mandatory).
    - `mypermissions` also checks `CREATE_ISSUES`, `CREATE_ATTACHMENTS` and `LINK_ISSUES` on the bug project.
    - A 404 from `issueLinkType` shows "Issue linking is off on this site".
17. **E4 overrides J-R1 item 2 and J-R2 item 12.** keyring cannot list entries, so `jiraTokenAccounts: [site+email]` is kept in the user data folder to find unused tokens.
18. **E14 in-flight guard:** an RAII guard keyed by runId (and by bugUuid for Bug items), held from prepare to the end of upload and released on error or panic. A background retry skips; a manual action is refused with the message.
19. **New events** (`EvidenceRestored`, `StepRestored`, `BugDraft`, `BugLinked`) put `#[serde(default)]` on optional fields. Known limit: an older build ignores the restore events, so in that build restored items show as removed.
20. **IPC contract:** the commands `verify_run`, `verify_against_jira`, `jira_bug_prepare`, `jira_bug_create`, `jira_bug_link`, `jira_bug_search`, `evidence_restore` and `step_restore`, and the settings `jiraBugProject`/`jiraBugLinkType`, are added to ipc-contract.md before the build.

### K-R2. Review round 2 amendments (QA; these override K and K-R1 where they differ)
**Testing rule (meta):** every backend rule is proven by a Rust unit test or the selftest. Playwright-mock tests only prove that the UI shows what the backend returns. Mock error strings are copied from the Rust constants, never written separately.

**Blockers fixed**
1. **E1 with E2: no deadlock.**
   - Only a YAML syntax error blocks saving.
   - A value dropped by `validate()` or by the duplicate rule does not block saving. The first save after a drop writes a timestamped `.bak` first.
   - The notice says "<key> was removed from testmate.yml (copy in <bak>)" and offers **Remove this setting**.
2. **E2: uniqueness is checked on the merged set** (all config levels).
   - "First" means the fixed action order: capture, region, resultMenu, showHideBar, pass, fail, blocked, skip, next, previous, undo, focusBar.
   - A dropped key counts in the Home hotkey banner as "same key as <Action>".
3. **E7: alternatives are applied as one set.**
   - The final 12-action set is validated first (format, U4, reserved keys, uniqueness).
   - Then the 4 keys are registered. If any registration fails, the new ones are unregistered and the old ones stay.
   - The set is saved once.
4. **K4: a step keeps a list of bugs.**
   - A step holds `bugs: [{key, created, at}]`. Report, Review, the bar and the comment list them all.
   - One bug may link to several steps.
   - The same bug on the same step is refused ("Already linked").
5. **K4: no duplicate bug after a timeout.**
   - When the form reopens, an unresolved `BugDraft` for that step is always reused ("A bug for this step may already exist: checking…").
   - After a create with an unknown outcome, automatic retries only search.
   - A new create POST needs the tester to confirm "No bug labelled testmate-<uuid> found: create it now?".
6. **U3: drafts survive a crash (M7).**
   - The draft is saved as a `DraftSaved {stepId, status, text, category}` event 1 s after typing stops, and on close.
   - Esc leaves the step status unchanged. PRD EC-5.11 is reworded to match.
   - Saving the status clears the draft.
   - Deleting a step deletes its drafts, and Undo brings them back.
7. **E8/U11: never cut silently.**
   - No `maxlength`. Each field shows a live counter near its limit, and save is refused with "<field> is too long (N / max)".
   - Length is counted in Unicode scalars. The Jira summary is counted in UTF-16 units and cut on a grapheme boundary.
   - The bar's step text limit goes from 500 to 2,000 (`ui/index.html`).
   - Old runs and imported cases replay over-long values as they are; import names the row.
8. **E6: restore from Review, not only from a toast.**
   - Review shows "Removed (N)" with **Restore** on each item for as long as the run exists, plus the 8 s toast.
   - Restoring after an export marks the run "edited since export".
   - The Undo hotkey only undoes the last capture (J-D), never a Review removal.
   - Originals stay in the app-data run folder.

**Should-fix edits**
9. **U4, final rule.**
   - Allowed: F1–F24 with any modifier, and ⌘/Ctrl+Alt+Shift with any key.
   - Every other combination is refused with the reason. That includes ⌘/Ctrl+letter, Alt+letter (Mac dead keys), Ctrl+Alt+letter on Windows (AltGr) and ⌘/Ctrl+punctuation.
   - A stored key that breaks the rule is dropped under E1. The defaults and the alternative keys follow the rule.
10. **E3 order inside export.**
    - The trash prompt is answered inside export, before the manifest hash and before any upload.
    - Trash moves happen first, then one atomic manifest write. A `trash-pending` marker finishes the job on restart.
    - On a drive with no Trash: "[Delete permanently] [Keep]".
    - Every `.bak` is timestamped and never overwritten.
11. **E5:** the notice gives the count: "N queued uploads couldn't be read. The runs are safe: upload them again from Recent runs." Recent runs show "Not uploaded" when the run has no `JiraUploaded` event.
12. **U6:**
    - Leaving Settings with an untested token asks "Token not saved: [Save without testing] [Discard]".
    - After a "Can't reach" error, **Save anyway** is offered.
13. **K4 privacy.**
    - Order: form, then the privacy check. The check also shows the description text that will be sent.
    - Earlier steps' images show unticked under "Other steps", an explicit exception to U10.
    - Edit or Retry of a queued Bug item reopens the check.
14. **K4 states.**
    - Log bug from the Fail panel first saves Fail with the typed text.
    - A queued bug shows "Bug queued (not created)" in the bar and the report.
    - `BugLinked` marks the report stale.
    - The step-delete confirm names the step's bugs and queued bug items.
    - Link search has empty, loading and error states.
    - Create is disabled while it runs.
15. **K3 states.**
    - Progress line and Cancel.
    - A folder with no manifest: "This isn't a run folder: choose the folder with manifest.json".
    - Verify is disabled during export.
    - An `.export-in-progress` marker gives "Export unfinished" (exit 2).
    - Help shows the exact command for each OS, including the path inside the .app on macOS.
16. **K1:**
    - The "?" notice names the field and step, and points to the Word report (Noto Sans has no Arabic, Hebrew or emoji).
    - veraPDF on a sample with images, emoji and RTL text is a manual release gate.
17. **U1 with S5:** Retest and Continue testing keep the case, Jira key and account, and clear the build. U1 clears fields only when a new run starts, not when the tester leaves the screen.
18. **E14:**
    - Recent runs shows "Uploading…" for a run being uploaded.
    - While that run is being exported or uploaded, edits to it are refused with "Wait for the upload to finish".
19. **The test matrix is in docs/dev/test-plan.md section K.** Every test marked ★ must fail on the code as of 2de3510 and pass after the build.

### K-R3. Review round 3: PO/UX consolidation (FINAL; overrides K, K-R1 and K-R2 wherever they differ)
**Resolved rules**
1. **Hotkey rule** (replaces U4 and K-R2 item 9). A key is allowed if it is one of these:
   - (a) F1–F24 with at least one of ⌘/Ctrl/Alt. Shift is optional; Shift alone is refused.
   - (b) ⌘/Ctrl+Alt+Shift with a letter or digit.

   Punctuation, arrows and Space are always refused. On Windows, (b) is refused when it types a character on the current layout (one `ToUnicodeEx` call at Record time). Reserved system keys stay refused.
2. **Hotkeys are user-level only** (config.rs already does this). "Merged set" means the user file plus `--config`.
3. **E1.**
   - Only a YAML syntax error blocks saving.
   - The first save after a dropped value writes a timestamped `.bak`.
   - The app writes only the user file. A value dropped from a project or `--config` file is ignored, and the notice says to ask whoever shared the file.
   - Every notice names the file path.
4. **E2.** For duplicates, the first action in the fixed order keeps the key. The check runs at load and on save.
5. **E3.** The trash prompt comes inside export, before hashing. Files are moved to the Trash, then the manifest is written once.
6. **E6.** Review "Removed (N)" lists removed images and deleted steps, each with Restore. The Undo toast lasts 8 s; the capture toast stays at 5 s.
7. **Lengths.** No `maxlength` anywhere; the bar's step text limit becomes 2,000. Typed text over the limit is refused. Only generated text (the bug summary pre-fill and the steps part) may be shortened, always with a visible "…".
8. **U3.** Esc or Cancel keeps a draft and leaves the status unchanged. PRD EC-5.11 and the Fail panel's "actual result pending" line are reworded.
9. **One Jira key rule everywhere** (U8), including Link existing bug.
10. **K4 entry points.** Fail and Blocked steps, in the panel and in Review. Never Skip.
11. **K4 model.** A step has `bugs: [...]`. `BugLinked` stores `key`, `summary`, `status` (at link time), `created`, `at` and `bugUuid?`, so export needs no network.
12. **Bug retries.**
    - If the POST was never sent, the auto-retry may create the bug.
    - If it was sent and the outcome is unknown, retries only search, and creating again needs the tester's confirm.
    - Auto-retry sends exactly the set that was already checked. Edit or a manual Retry reopens the check.
13. **Log bug or Link bug from the Fail panel** saves Fail first, which needs the actual result. "Move to next step" runs after the bug dialog closes, for both (PO decision 19 Dec).
14. **Quick run or no tested issue.** Log bug works; the link step is skipped.
15. **Verify CLI.**
    - Windows: `testmate-verify.cmd`. macOS: the full path inside the .app, `".../Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence" verify <folder>`.
    - Exit codes:
      - 0: all unchanged
      - 1: changed, extra, unsafe path, or removed but still here
      - 2: missing, unreadable, no manifest, or export unfinished
      - 3: usage error
      - 2 wins over 1.
16. **PRD fixes.**
    - Privacy check rows use an Include checkbox.
    - The "I checked" tick is cleared only when an item is added.
    - The S3b Jira check is UI-only.
    - The PDF embeds Noto Sans only.
    - PDF/UA tags are deferred.

**UX changes**
1. **First-launch alternative keys:** ⌘⌥⇧ / Ctrl+Alt+Shift + 7, 8, 9, 0 (mirroring F7–F10). The Record hint mentions Fn.
2. **Migration:** a stored key that the rule now refuses shows the `hk.migrated` notice with [Set key]. It is never dropped silently.
3. **One bug dialog** in the main window, never the 480×360 panel:
   - details;
   - "What will be sent": Include rows and the description preview;
   - the tick, then **Create bug**.
4. **Bug project is optional.** When `jiraBugProject` is empty, the tested issue's project is used. An issue-type dropdown shows only when no Bug/Defect type exists.
5. **Jira token buttons.** Save token + Test connection become **Connect**, which tests and then saves. Test connection stays for a stored token.
6. **Verify entry points.** Each Recent runs row gets "Verify files", and a quiet link "Verify a run folder…" sits under Recent runs. Not on Done.
7. **Review back button** reuses `review-back`: "← Back to run" while the run is active, else "← Home".
8. **"Remove from this step" for a bug.** Local only; it says the Jira link stays.
9. **Report bugs.**
   - Per step: "Bugs: QA-123 (logged) · QA-99 (linked)".
   - End page table: Key · Summary · Status at link time · Steps.
10. **Jira off.** A Review Fail step shows one quiet line: "Log bugs straight to Jira: set up Jira in Settings."
11. **Step delete.** Confirm only when the step has images or bugs; otherwise delete with Undo only.
12. **PDF label.** The export option label is "PDF", with the hint "archive-safe".

**Cuts and deferrals:**
- Verify on Done
- user-picker required fields (show the can't-fill message instead)
- per-bug link-type override (the Settings default is used)
- Verify Cancel (progress line only)
- PDF/UA tags

"Check against Jira" stays, and is the first to slip to v1.1 if time runs short.

**Final copy.** Use the text exactly. `{mods}` is ⌘/⌥/⌃ on macOS and Ctrl/Alt on Windows.

| Key | Text |
|---|---|
| hk.refuse.common | {key} is used by other apps (Copy, Paste…). Try an F-key with {mods}, or {mods3} with a letter or number. |
| hk.refuse.types | {key} types a character on your keyboard. Try another key. |
| hk.refuse.system | {key} is kept by the system. Try another key. |
| hk.help | Press an F-key with ⌘, ⌥ or ⌃, or ⌘⌥⇧ with a letter or number. On a laptop, hold Fn for F-keys. Esc cancels. (Windows: Ctrl/Alt) |
| hk.used | {key} is already used by {Action}. Press another key, or clear it from {Action} first. |
| hk.dup | {A} and {B} had the same key ({key}). {B} keeps it. [Set a key for {A}] |
| hk.migrated | Your key for {action} ({key}) can't be used any more. [Set key] |
| set.dropped | {label} in {path}, line {n}, wasn't valid, so the default is used. A copy is in {bak}. [Remove it] [Show file] |
| set.dropped.shared | {label} in {path}, line {n}, wasn't valid, so the default is used. Ask whoever shared this file to fix it. |
| e3.prompt | {n} older report(s) here still show(s) a screenshot you removed (singular: "1 older report here still shows…"). Move them to the Trash? [Move to Trash] [Keep] |
| e3.notrash | This drive has no Trash. Delete the {n} older reports for good? [Delete] [Keep] |
| e4.unused | A saved token for {email} isn't used any more. [Remove it] |
| e5.queue | {n} queued uploads couldn't be read. The runs are safe: upload them again from Recent runs. |
| e6.toast | Removed Fig {n} · Undo — or — Step {n} deleted · Undo |
| e6.edited | Changed since the last export. Export again to update the report. |
| len | {Field} is too long ({n} / {max}). |
| busy | This run is uploading. Try again when it's done. |
| u6.leave | Your new token isn't saved. [Save without testing] [Discard] |
| u6.unreach | Can't reach Jira right now. [Save anyway] |
| u9 | Stop the upload? Files already sent stay on the issue. [Keep uploading] [Stop] |
| u12 | Capture at least one screenshot first. |
| v.title | Verify a run folder |
| v.ok | All {n} files are unchanged since export. |
| v.bad | {n} changed: {file} |
| v.note | This compares files with the run's file list. Edits to both can't be caught here. Check against Jira can. |
| v.rows | Unchanged · Changed · Missing · Extra file · Removed (as recorded) · Removed but still here · Not checked: points outside the folder |
| v.notrun | This isn't a run folder. Choose the folder with manifest.json. |
| v.unfinished | This export didn't finish. Export the run again. |
| v.jira | Matches the record on {key} / Differs from the record on {key} / No upload record found on {key} |
| b.btn | Log bug in Jira · Link existing bug |
| b.notoken | Add your Jira token in Settings to log bugs. |
| b.title | Log a bug for step {n} |
| b.again | This step already has {key}. Log another? [Log another] [Cancel] |
| b.checking | Checking whether the last try already created this bug… |
| b.confirm | Jira shows no bug from the last try. Create it now? [Create bug] [Check again] |
| b.cantfill | {project} needs {field}, which Testmate can't fill. Create the bug in Jira, then use Link existing bug. |
| b.labels | To avoid duplicate bugs, Testmate needs the Labels field on the Bug screen in {project}. Ask your Jira admin to add it. |
| b.nolink | Issue linking is turned off on this Jira site. |
| b.sent | Sending {k} of {n} · tick "I checked these for personal data" · button "Create bug" |
| b.done | Bug {key} created and linked |
| b.queued | No connection. The bug is saved and will be created when you're back online. (bar: "Bug queued (not created)") |
| b.dup | {key} is already linked to this step. |
| b.search | empty: No bugs match. Try other words or type the key (e.g. QA-123). · error: Couldn't search Jira: {reason}. [Try again] |
| b.unlink | Removed from this step. The link in Jira stays. |
| b.jiraoff | Log bugs straight to Jira: set up Jira in Settings. |
| pdf.glyph | Some characters in step {n} ({field}) can't show in the PDF and appear as "?". The Word report shows them. |

## Bar window and screenshot protection (review F06 / F21, PO decisions, 19 Dec 2026)

- **Non-activating bar.** `bar_window::switch` (`crates/testmate-desktop/src/bar_window.rs`) owns every window-mode change. Full → Bar applies the bar style first (no decorations, not resizable, on top), then makes the window non-activating: macOS converts it to an NSPanel (`tauri-nspanel`, NonactivatingPanel, level 3, all Spaces and full-screen apps), Windows sets `WS_EX_NOACTIVATE`. Bar → Full restores the normal window before any style change (tao resets the style mask). The bar is shown without activation (`orderFrontRegardless` / `SW_SHOWNOACTIVATE`) everywhere, including after a capture. `acceptFirstMouse: true` so the first click presses the button.
- **Keyboard.** The bar takes the keyboard only for: Panel mode (Fail/Blocked/Skip), the Focus bar and Result menu keys, and text fields (`bar_take_focus`: Quick-run step name, Add step). It gives it back with `bar_release_focus` after panel Save/Cancel/Esc, Log/Link bug close, Esc in Focus bar or Result menu mode, and Enter/Esc in those fields. `#bar.kbd` shows a focus ring while the bar has the keyboard by key.
- **Size and place.** Bar 480 × 112; panel 480 × 360 growing upward from the bar inside the work area. The bar opens at the place saved for the monitor layout (`bar-position.json` in the config folder, sorted `name:WxH@scale` key, 16 layouts), else bottom-centre. A 1 s check during a run moves it back to bottom-centre of the main screen when it is off every monitor and logs `displayChanged`.
- **Bar feedback.** Toast over the step text only (count and Finish stay visible), pauses on hover/focus; errors stay until the next action or a click; "Press Capture or {captureKey}" on an empty planned step; click/Enter on the step text shows the whole step; Try again on the permission banner; `#bar-live` announces "Step N of M, status"; forced-colours outlines. Finish #1a7a43.
- **Protection.** One effective value = `captureProtection` AND NOT the run override. The ⋯ item "Show Testmate in screen shares (this run)" (`protection_override`) is memory-only and bound to the recording run. Windows builds < 19041 can't exclude windows: protection falls back to hiding during each capture, Settings says so (`protectionSupported: false`) and the ⋯ item is hidden. The main window is protected from the first paint (`contentProtected` in tauri.conf.json) and the region overlay at build time.
- **Later:** collapsed pill, idle fade, edge snapping, count pulse, opening on the monitor without the app under test.

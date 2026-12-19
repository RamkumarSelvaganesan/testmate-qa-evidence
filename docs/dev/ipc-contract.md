# UI ↔ backend contract (desktop app)

Owner: manager. Backend (Rust, `crates/testmate-desktop`) implements it; UI (`ui/`) calls it;
QA (`ui-tests/`) mocks it. Change it only through the manager.

Call: `window.__TAURI_INTERNALS__.invoke(name, args)`. Args and results are camelCase JSON.
Errors reject with a plain string meant for the tester (show it as is, with textContent).
The UI never sends a path; it sends run, step and evidence IDs only.

## Types

```ts
type StepStatus = "pass" | "fail" | "blocked" | "skipped" | "notRun";
type Overall = "passed" | "failed" | "blocked" | "incomplete";
type BlockedCategory = "environment" | "testData" | "otpCaptcha" | "thirdParty" | "other";

type Env = { baseUrl: string; build: string; browser: string; testAccount: string };

type RecentRun = {
  runId: string; caseId: string; title: string; startedAt: string;      // display string, e.g. "18 Dec 2026 14:05 +05:30"
  state: "active" | "ended" | "exported"; overall: Overall | null;
};

type AppState = {
  firstLaunch: boolean;              // true until the pre-check screen has been passed once
  requiredFailing: boolean;          // a Required pre-check item fails now → UI opens the pre-check
  tester: string;                    // default tester name (OS user)
  recentRuns: RecentRun[];           // newest first, max 10
};

type ImportView = {
  fileName: string;
  cases: { caseId: string; title: string; steps: number }[];
  badRows: { row: number; reason: string }[];
};

type Image = { evidenceId: string; fig: string; caption: string };   // fig "Fig 2.1"; caption "Fig 2.1 · 14:05:09 +05:30"

type StepView = {
  id: string; number: number; text: string; expected: string; data: string;
  status: StepStatus; actual: string; reason: string; blockedCategory: BlockedCategory | null;
  attempts: number; images: Image[];
};

type RunView = {
  runId: string; quick: boolean; caseId: string; title: string;
  tester: string; env: Env; jiraKey: string; retestOf: string | null;
  cursor: number;                    // index into steps; equals steps.length when a Quick run has no current step
  steps: StepView[];
  state: "active" | "ended";
  overall: Overall;
  canFinish: boolean;                // false for a Quick run with no capture yet
  imageCount: number;
  notice: string | null;             // e.g. "2 damaged lines were dropped when the run was restored"
};

type ExportResult =
  | { needsConfirm: { notRun: number } }
  | { folder: string; reportName: string; overall: Overall; version: number; files: number };
```

## Commands

| Command | Args | Returns | Notes |
|---|---|---|---|
| `app_state` | – | `AppState` | |
| `precheck_run` | – | pre-check report (existing) | |
| `precheck_fix` | `{ id }` | `string` | existing |
| `precheck_passed` | – | `null` | clears `firstLaunch` |
| `import_open` | – | `ImportView \| null` | Rust opens the native file dialog (.xlsx .csv .txt .md); `null` = cancelled; the backend keeps the parsed file |
| `samples_open` | – | `string` | copies samples to the results folder and opens it |
| `run_start` | `{ caseId: string \| null, tester, env: Env, jiraKey }` | `RunView` | `caseId: null` = Quick run; switches the window to bar mode |
| `run_resume` | `{ runId }` | `RunView` | bar mode if active, else full |
| `run_view` | – | `RunView \| null` | current run; UI polls it every 1 s while a run is active and on window focus (hotkey captures happen in Rust) |
| `run_capture` | – | `{ run: RunView, toast: string, warning: string \| null }` | toast "Saved Fig 2.1"; warning when disk is low |
| `run_set_status` | `{ stepId, status, actual?, reason?, category? }` | `RunView` | validation errors come back as the error string |
| `run_go` | `{ index }` | `RunView` | |
| `run_retry` | – | `RunView` | new attempt on current step |
| `run_add_step` | `{ text }` | `RunView` | |
| `run_stop` | `{ fromFailAt: number \| null }` | `RunView` | from the Fail panel pass the step number |
| `run_finish` | – | `RunView` | window back to full mode |
| `evidence_thumb` | `{ evidenceId }` | `string` | `data:image/png;base64,…`, max 320 px wide |
| `evidence_remove` | `{ evidenceId }` | `RunView` | |
| `export_run` | `{ confirmNotRun: boolean }` | `ExportResult` | first call with `false`; if `needsConfirm`, ask, then call with `true` |
| `open_output` | `{ what: "folder" \| "report" }` | `null` | last export |
| `retest_start` | – | `RunView` | only when overall is failed or blocked |
| `window_mode` | `{ mode: "full" \| "bar" \| "panel" }` | `null` | bar ≤ 480×112 always on top (AC-M03.1); panel ≈ 480×360 for the Fail/Blocked/Skip panel |
| `go_home` | – | `null` | drops the current run from memory (files stay), full mode |

## Screens (ids the UI must use; QA tests rely on them)

Pre-check: `#continue` (Let's go), `#again` (Check again).

`#precheck`, `#home`, `#setup`, `#bar`, `#panel`, `#review`, `#done` — one visible at a time.
Buttons: `#open-cases`, `#quick-run`, `#run-precheck`, `#samples`, `#start-run`, `#btn-capture`,
`#btn-pass`, `#btn-fail`, `#btn-blocked`, `#btn-skip`, `#btn-prev`, `#btn-next`, `#btn-more`,
`#panel-save`, `#panel-cancel`, `#panel-stop`, `#btn-finish`, `#export`, `#open-folder`,
`#open-report`, `#retest`, `#home-btn`. Error text area of each screen: `.error` (role="alert").
Toast: `#toast` (role="status").

## Rules agreed after the first build

- **Moving on:** after Pass or Skip the UI calls `run_go` to the next step; after Fail or Blocked it stays on the step so the tester can retry it or stop the run. `run_set_status` never moves the cursor.
- **Blocked reason:** the category list starts empty ("Choose a reason…"); the backend rejects Blocked without a category.
- **Extra fields the backend returns** (the UI may use them): `RunView.total`, `notRun`, `canRetest`, `finished`, `StepView.added`; `warning` on `run_capture` and `ExportResult`; optional `title` on `run_start` for Quick runs; event `capture-result` after a hotkey capture.
- **Disk guard:** capture and export warn under 100 MB free and refuse under 20 MB.

## Bar and Review edit

Spec: `docs/dev/spec-bar-and-review-edit.md`.

| Command | Args | Returns | Notes |
|---|---|---|---|
| `step_edit` | `{ stepId, text }` | `RunView` | Text is trimmed. Empty text is refused ("A step needs a name."), except in a Quick run, where it becomes "Step N". Allowed while active and after the run ended. |
| `review_set_status` | `{ stepId, status, actual?, reason?, category? }` | `RunView` | Same checks as `run_set_status`; `notRun` is refused. Allowed while active and after the run ended. Attempts do not change. |
| `run_add_step` | `{ text }` | `RunView` | Empty text is allowed in a Quick run. Adds after the current step and moves to it. |

New fields:

```ts
// StepView
editedInReview: boolean;   // nameEdited || changes.length > 0
nameEdited: boolean;       // the name of a done step changed (typing the current step's name in the Quick-run bar does not count)
changes: { at: string; from: StepStatus; to: StepStatus }[];   // at: "14:32 +05:30", oldest first
// RunView
exportedVersion: number | null;   // version of the last export
changedSinceExport: boolean;      // a name, status or image changed after it
```

The cursor never moves on `run_set_status`; the UI calls `run_go` after Pass and Skip.

## Screen permission

- `run_capture` (and the hotkey) refuses with "Screen Recording is off for Testmate QA Evidence. Open the pre-check to turn it on." when macOS reports no permission, before the window hides and before the capture API runs.
- Pre-check rows have `secondaryFix: null | { label: string; kind: "appAction"; action: string }`. Today only Screen Recording uses it, after Fix was pressed once and the check still fails: `{ label: "Reset permission", kind: "appAction", action: "resetScreenPermission" }`.
- `precheck_fix { id, secondary?: boolean }`: `secondary: true` runs the row's `secondaryFix`.

## Continue testing from Review

Spec: `docs/dev/spec-bar-and-review-edit.md` section E.

| Command | Args | Returns | Notes |
|---|---|---|---|
| `run_reopen` | `{}` | `RunView` | Only for an ended run (Stopped or Finished); an active run is refused. Logs `runReopened`, keeps all statuses, switches to bar mode. The cursor goes to the first Not run step; when there is none, an empty step is added after the last one and the cursor is on it. |
| `run_add_step` | `{ text, afterStepId? }` | `RunView` | Adds after `afterStepId`, or after the current step when it is left out, and moves to the new step. If the run has ended it is reopened first and the window goes to the bar. Empty text: Quick run only. |

New field on `RunView`: `reopenedAt: string[]`, display times such as "14:32 +05:30", oldest first. Reopening an exported run sets `changedSinceExport`; the next export is the next version. The report's run summary prints "Run reopened at 14:32 +05:30." once per reopen.

## Times, delete step, delete run (spec F)

- **Times:** every human-readable time comes from the backend in the computer's own format: 12- or 24-hour, plus the zone's short name (`2:32 PM IST`, `14:32 IST`), or `UTC+05:30` when the system has no short name (always on Windows) or the time was taken at another offset. This applies to `Image.caption` (with seconds), `StepView.changes[].at`, `RunView.reopenedAt`, `RecentRun.startedAt` (`18 Dec 2026, 2:32 PM IST`) and the reports, which also print `Time zone: IST (UTC+05:30)`. `session.jsonl`, `manifest.json` and file names stay ISO 8601.

| Command | Args | Returns | Notes |
|---|---|---|---|
| `step_delete` | `{ stepId }` | `RunView` | Active or ended. The only step left is refused ("A run needs at least one step."). Images leave the run; the files stay and `manifest.json` lists them under `removed`. The report prints `Step "…" deleted at 2:40 PM IST.` If the current step is deleted, the cursor moves to the next step, else the previous one. |
| `run_delete` | `{ runId }` | `RecentRun[]` (max 10) | Moves the run's export folder and its live folder to the OS Trash / Recycle Bin. The open run is refused ("Finish or close this run first."). On failure the error names the folder and nothing leaves the list. |

`RecentRun` gains `steps: number`, `screenshots: number`, `reports: number` (report versions exported; each is a Word and a PDF file).

## Real-use improvements (spec G)

- `RunView.stepsWithoutEvidence: { number: number; text: string; status: StepStatus }[]`: steps with Pass, Fail or Blocked and no screenshot.
- `CaptureOutcome.duplicateOf: string | null`: the evidenceId of the step's previous image when the new one is byte-identical (SHA-256). The image is kept; `toast` is then "Same as the previous screenshot".
- Quick run Finish (`run_finish`) deletes Not run steps without images first (`stepDeleted` events) and returns `notice: "Removed 1 empty step"` / `"Removed N empty steps"`.
- Quick run default title: `Quick run 2:32 PM` (system time format). File names use a slug of the title without repeated dates or times (`QUICK_checkout-flow_Passed_2026-12-19_0005`). Report title: `Quick run · <title>`.

## Settings, region capture, capture safety (spec H) — backend, 19 Dec 2026

**Settings** (`testmate.yml` in the app config folder; a broken or invalid file starts with defaults and `configError` names the line, AC-M11.N1).
- `settings_get` → `SettingsView`; `settings_set {patch}` → `SettingsView`; `settings_reset` → `SettingsView`.
- `SettingsView` (flat): `tester` (empty = OS user), `theme` `system|light|dark`, `captureMode` `full|region|ask`, `captureScreen` `appScreen|all|main`, `advanceOnPass`, `stamp`, `stampPosition` `below|topLeft|topRight|bottomLeft|bottomRight`, `stampClock` `system|24h|12h` (backend extra, default `system`), `outputDir` (the folder in use, the default when none was chosen), `folderLayout` `dateCase|caseDate|flat`, `fileNamePattern`, `formatDocx`, `formatPdf`, `reportImageFormat` `png|jpeg90`; view-only: `fileNamePreview`, `defaultOutputDir`, `defaultTester`, `version`, `configError`.
- A patch may hold any keys; view-only keys are ignored, unknown keys are refused. Errors are the string `"<field>: <message>"` (field `fileNamePattern`, `formats`, `outputDir`, `tester`, or the key sent).
- `fileNamePreview` is built by the same code as the export, so it equals the real path (AC-M13.R2): the open run's next version if it was exported, else the open run, else a sample run.
- `flat` layout: each run's folder, named like its report, sits directly in the output folder.
- Stamp and JPEG 90 change report images only; originals stay PNG and unchanged. With PDF off, `ExportView.reportName` is the Word file and `open_output {what:"report"}` opens it.
- `pick_folder` → path or `null`. `open_output {what:"results"}` opens the output folder (created if needed).

**Capture**
- `run_capture {mode?}`: `"full"`, `"region"`, or omitted = Settings (`ask` without a mode = full screen). Returns `CaptureOutcome`, or `null` when a region selection was cancelled (Esc, or 2 minutes without a box).
- `captureScreen: all` → one evidence per screen (mode `allScreens`); the toast reads `Saved Fig 2.1–2.2 (2 screens)`; `evidenceId` is the first one.
- Region: all screens are frozen first (bar hidden), then one transparent overlay window `region-<n>` per screen loads `region.html`. Overlay commands (only from an overlay window): `region_info` → `{lastRect: {x,y,width,height} | null, lastMatches}` (CSS px; reuse only when display, scale and fit match, AC-M05.4); `region_select {rect}` (CSS px of that overlay); `region_cancel`. Evidence records `mode: region`, the display and the rect in image pixels.
- `CaptureOutcome` adds `evidenceId`, `duplicateOf` (uuid or null), `mostlyBlack` (AC-M05.N1; the toast then carries the black-image message).

**Log compatibility (all builds from now)**
- Unknown event types (with or without `payload`) and unknown evidence kinds are kept in the log and skipped on replay; `run_resume` adds a notice "N saved actions from a newer version of the app were skipped…". Unknown and API/console evidence are not figures.

## Browser plugin: API and console evidence (spec I) — backend, 19 Dec 2026

Wire protocol: `extension/PROTOCOL.md` v1, followed as written (envelope `{v,type,seq,ts,payload,mac}`, HMAC over `v\ntype\nseq\nts\npayload`, unsigned only `hello`/`welcome`/`unavailable`, 1 MiB cap, `seq` per connection and direction). The app's signed messages start at `seq` 2 because the host's `welcome` is 1.

**Host.** The registered native-messaging host is the app executable itself: started with `chrome-extension://…/` it runs the relay from `crates/testmate-nm-host` (no window) and exits. Manifest `io.github.testmate.qaevidence`, `allowed_origins` = `chrome-extension://cbjepbfkmfpmphabpaohheklpgohmlfa/`. It is registered at every app start: macOS in the Chrome/Edge/Chromium `NativeMessagingHosts` folders, Windows as a manifest in `%LOCALAPPDATA%\io.github.testmate.qaevidence` plus HKCU keys for Chrome and Edge.
**Secret.** `<app data>/nm-secret` (base64 of 32 random bytes, mode 0600), new at each app start. Socket `<app data>/nm.sock` (0600, same-uid peers only); Windows pipe `\\.\pipe\io.github.testmate.qaevidence-<user>` (remote clients refused). Rejected messages are counted in the connection log.
**Run.** While a run is active the app sends `runStarted {runId}` (the run's UUID) to the browser that sent the last message; when the run ends or closes, `runEnded`, and the buffers are cleared. Buffers: 500 calls / 50 MB, 2000 console entries / 8 MB, oldest dropped first.

Commands:
- `api_status` → `{connected, browser, recording, runId, since (computer time format), tabs:[{id,title,url}], calls, console, dropped, reason, error}`.
- `api_calls {query?}` → `[{id, method, url, path, status, error, failed, time, durationMs, group}]`, newest first. Empty query: failures from the last 60 s, then the 5 latest. Query words all match: `500`, `4xx`, method, URL or body text. `group` = calls with the same method and path (show "×N").
- `api_call {id}` → the masked call JSON as sent.
- `api_attach {stepId, callIds, console?}` → `RunView`. Writes `files/step-<id>_api-K.json` per call and, with `console: true`, `files/step-<id>_console.txt` (entries from 30 s before the first call to 5 s after the last; later attaches add `_console-2.txt`). Errors when a call has left the buffer.
- `StepView` adds `apiCalls: [{evidenceId, method, url, status, file}]` and `consoleFile`.
- Report: per step an "API calls" table (method, URL, status, time relative to the nearest figure) and the first 40 console lines; all files are in the manifest.
- `browsers_list` → `[{id: chrome|edge|chromium, name, state: connected|notConnected|notInstalled, detail}]`; `browser_test {id}` → text ("Chrome answered in 12 ms."); `browser_disconnect {id}` → the list. A disconnected browser is refused until the app restarts.
- `extension_install` → `{path, version, updated}` (copies the bundled `extension/` to `~/Testmate QA Evidence/Browser extension`; `updated` when an older copy was replaced). `extension_status` → `{updated, installed, path, version, bundledVersion}`; `updated` = refreshed at start-up.
- Pre-check: `nativeHostRegistered` (Fix `registerNativeHost`) and `companionExtension` (Fix `installExtension`: copies the extension, opens its folder, returns the Load unpacked steps) are real checks now.
- `open_link {what}`: `releases`, `licences` (TERMS.md in the releases repo), `extensionHelp` (the extension's INSTALL.md), `chromeExtensions`, `edgeExtensions` (opens the browser on its extensions page).
- `open_path {path}`: only paths inside the output folder, the default results folder or the extension folder (after resolving `..` and links).
- `export_diagnostics` → path of `<output folder>/Diagnostics/testmate-diagnostics-<time>.zip` with about.txt, precheck.json, browser-connection.log, runs.txt (IDs and counts only) and testmate.yml. No evidence or step text.

### Settings: region mode (H2b)

- `regionMode`: `"draw"` (default) | `"fixed"`.
- `fixedRegion`: `{ displayId, x, y, w, h, scale }` | `null`. Written by the backend after the first capture in `fixed` mode; the UI only sends `null` ("Draw again").
- `run_capture` with no `mode` follows Settings; `mode: "region"` always draws and leaves `fixedRegion` unchanged.

## Section J: Jira, privacy check, hotkeys, config levels

Settings view additions (flat):
- `useJira` bool, `jiraSite` string, `jiraEmail` string, `jiraTokenExpiry` "YYYY-MM-DD" | "", `jiraAttachImagesZip` bool, `jiraAttachApi` bool.
- Read-only view fields: `jiraHasToken` bool, `jiraTokenWarning` string | null.
- `hotkeys` { capture, region, resultMenu, showHideBar, pass, fail, blocked, skip, next, previous, undo, focusBar }, with Tauri accelerator strings, "" = none.
- `hotkeyStates` { <action>: "ok" | "conflict" | "duplicate:<action>" | "none" } (read-only).
- `sources` { <key>: <path> } (read-only): only keys whose value comes from a level above the user file.
- `projectConfig` { path, trusted: bool | null, ignoredKeys: [string] } | null (read-only).

Commands:
- `jira_set_token {token}` → (). Stores it in the keychain. Empty refused.
- `jira_remove` → SettingsView. Deletes the token, clears the email, sets useJira false.
- `jira_test` → { ok: bool, message } ("Connected as …" or the reason).
- `jira_prepare {runId, issueKey?}` → { issueKey, images: [{evidenceId, fig, thumbId}], files: [{id, name, bytes, kind: "docx"|"pdf"|"zip"|"api"|"console"}], uploadLimit } or the error string (issue missing, no permission, attachments off, not exported yet).
- `jira_upload {runId, issueKey, leaveOut: [evidenceId], files: [fileId], confirmed: true}` → { status: "uploaded" | "queued", issueUrl?, reason? }. Refused without `confirmed`. Emits `jira-progress` {file, done, total}.
- `jira_cancel` → ().
- `jira_queue` → [{runId, title, issueKey, reason, since}].
- `jira_retry {runId}` → same as `jira_prepare` (the UI then shows the privacy check and calls `jira_upload`).
- Recent runs items gain `jira`: { issueKey, state: "uploaded" | "queued" | "none" }.
- `hotkey_set {action, accelerator}` → SettingsView (accelerator "" clears). A failed registration is saved with state "conflict".
- `hotkey_suspend {on}` → () while Record is listening, so the keys being recorded do not fire.
- `project_config_trust {path, trust: bool}` → SettingsView.
- Events to the UI: `hotkey` {action} for pass/fail/blocked/skip/next/previous/undo/focusBar/resultMenu (capture, region and showHideBar act in Rust).

Section J, review round 1 changes (see spec J-R1):
- View adds `jiraTokenKind` ("classic" | "scoped") and `firstKeyCheckDone` bool.
- `jira_test {issueKey?}`.
- `jira_prepare` → adds `prepareId`, `needsExport` bool (true: the UI labels the button "Export and upload"; jira_prepare then exports first).
- `jira_upload {prepareId, ...}`: `prepareId` is required.
- `jira_queue` items carry `state`: "queued" | "needsCheck" | "reconnect".
- New `jira_queue_remove {runId}`.
- `hotkey_set` on failure: the old key is kept, the row state is `conflict`, and nothing is saved.
- `hotkey_suspend` auto-ends after 10 s or on blur.
- New `hotkey_alternatives_apply` → SettingsView (the alternative set). New `first_key_check_done` → ().
- New event `hotkey-check` {ok: true} when the Capture key arrives during the first-launch check.

Section J, review round 2 changes (see spec J-R2):
- `jira_prepare {runId, issueKey?, export?}` → `{prepareId, needsExport, issueKey, images, files, uploadLimit|null}`.
- `jira_queue` item `state` adds `"needsAction"`.
- `jira_retry {runId, issueKey?}`.
- `jira_upload` → `{status: "uploaded"|"queued"|"cancelled", reasonCode?, reason?, issueUrl?}`.
- View adds `hotkeyFailures` (number, for the Home banner) and `userConfigError` ({file, line, message} | null; while set, `settings_set` is refused with "settings: Fix line N in <file> or Reset").

Section J, after the UI build (manager decisions):
- `open_link {what: "jiraIssue", runId}` opens `<site>/browse/<key>` for that run's last upload. The URL is built in Rust.
- `bar_release_focus` → (): Esc in result-menu mode hands focus back to the app under test. Best effort.
- `projectConfig.contents`: the file's text (max 8 KB) for the trust dialog.
- Token expired: the UI works it out from `jiraTokenExpiry`; no extra flag.
- `jira-progress` {file, done, total}: `done` and `total` are bytes of the current file.

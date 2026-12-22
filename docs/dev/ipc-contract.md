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
  state: "active" | "ended" | "exported" | "damaged"; overall: Overall | null;   // damaged: the log can't be read (F12-1)
  cursor: number;                    // current step index (F12-7: "Step cursor+1 of steps" on an active row)
  lastSavedAt: string;               // time of the last saved change, "8:47 AM IST" today, else with the date; "" when damaged
  exportFolder: string | null;       // report folder that moves to the Trash with the run (F02-2); null = none
  reportFiles: number;               // Word + PDF files in exportFolder now (the real count, F02-2)
};

type AppState = {
  firstLaunch: boolean;              // true until the pre-check screen has been passed once
  requiredFailing: boolean;          // a Required pre-check item fails now → UI opens the pre-check (probes the Required items only, F01 P10)
  tester: string;                    // default tester name (OS user)
  recentRuns: RecentRun[];           // active runs first, then newest first, max 10 (F12-7)
  totalRuns: number;                 // every run on disk; more than recentRuns.length → Home shows "Show all runs (N)" (F02-4)
  trashName: "Trash" | "Recycle Bin"; // OS word for the delete dialog, toast and errors (F02-P2-5)
};

type ImportView = {
  fileName: string;
  cases: { caseId: string; title: string; steps: number }[];
  badRows: { row: number; reason: string }[];   // dropped rows (AC-M01.N1); reasons start with a capital
  notes: { row: number; text: string }[];       // nothing dropped, but worth saying: a repeated case ID loaded as "TC-014 (2)" (EC-2.05),
                                                // a row with unreadable characters (P2-6), or row 0 = the whole file ("Read sheet \"Cases\"…", P2-2)
  ignoredLines: number;                         // .txt/.md prose lines skipped on purpose (0 for .csv/.xlsx)
};
// import_open rejects with an ImportError object (every other command still rejects with a plain string):
type ImportError = {
  code: "missingColumn" | "unsupported" | "legacyXls" | "passwordProtected" | "damaged" | "read";
  message: string;                   // the friendly sentence, e.g. "TC.csv: no Title column. Found: ID, Name, Step.
                                     // Rename one header to Title (or Test Case or Scenario) and open the file again."
  details:
    | { missing: "Title" | "Step";   // code "missingColumn": what the column-mapping dialog needs
        required: string[];          // ["Title", "Step"]
        found: string[];             // headers of the first filled row (blank cells dropped, line breaks as spaces)
        sheet: string | null;        // sheet those headers came from; null for CSV
        sheets: { name: string; found: string[] }[] }   // every visible sheet checked (xlsx); [] for CSV
    | { extension: string }          // code "unsupported", e.g. "ods" ("" when the file has no extension)
    | null;                          // other codes
};
// showError() already reads e.message, so the current UI shows the same text.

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
  notice: string | null;             // restore notice, e.g. "Run restored after an unexpected close. 1 change could not be read and was skipped; everything else is back." — sent with every view of that run until run_notice_dismiss (F12-3)
};

type ExportResult =
  | { needsConfirm: { notRun: number } }
  | { folder: string; reportName: string; overall: Overall; version: number; files: number };
```

## Commands

| Command | Args | Returns | Notes |
|---|---|---|---|
| `app_state` | – | `AppState` | |
| `precheck_run` | – | pre-check report (existing) | `os` is a display label: "macOS 15.2 · Apple silicon", "Windows 11 (build 22631) · 64-bit" (F01 P12) |
| `precheck_fix` | `{ id }` | `string` | existing |
| `precheck_passed` | – | `null` | clears `firstLaunch` |
| `import_open` | `{ mapping?: { title, step, sheet? } }` | `ImportView \| null` | Rust opens the native file dialog (.xlsx .csv .txt .md); `null` = cancelled; the backend keeps the parsed file. Rejects with `ImportError`. With `mapping` (the column-mapping dialog, EC-2.04) no dialog opens: the last picked file is read again with those header names as Title and Step (matched like aliases: case, spaces, a trailing `*`), only on `sheet` when given; other columns keep their aliases. No file picked yet: "Open the test case file again." A name that is not a header rejects `missingColumn` again. The mapping is not saved. |
| `runs_all` | – | `RecentRun[]` | every run on disk, newest first, same rows as `recentRuns` without the cap (Home "Show all runs", F02-4) |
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
| `window_mode` | `{ mode: "full" \| "bar" \| "panel" }` | `null` | bar 480×112 always on top (AC-M03.1), **non-activating** (macOS NSPanel, Windows `WS_EX_NOACTIVATE`; shown without taking focus; joins every Space and full-screen app); opens at the place saved for this monitor layout (`bar-position.json` in the config folder, user data, not a setting), else bottom-centre; back on screen within 1 s after a monitor unplug (logs `displayChanged`). Panel ≈ 480×360 grows upward from the bar, takes the keyboard and remembers the app under test for `bar_release_focus`; the bar returns to its own place after it (F06-3, N1–N4, F06-12) |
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
- **Extra fields the backend returns** (the UI may use them): `RunView.total`, `notRun`, `canRetest`, `finished`, `StepView.added`; `warning` on `run_capture` and `ExportResult`; optional `title` on `run_start` for Quick runs; event `capture-result` after a hotkey capture (consumed by the UI since F08-1; see "Capture events (F08)" below).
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
- F01 pre-check fixes (19 Dec 2026):
  - `outputFolderWritable` probes the folder in use (Settings `outputDir`, else the default) and creates it (0700 on Unix) when missing. When it still fails, the row's `check.fix` is `{ kind: "appAction", action: "chooseOutputFolder" }` and `precheck_fix { id }` opens the folder picker and saves `outputDir`; Cancel answers `""`. A folder whose drive or share is missing gives `missing` "The drive for <path> is not connected. Connect it, or choose another folder." (N1, N5, P18).
  - `diskSpace` reads free space on the results folder's drive; its fix is `{ kind: "openSettings", target }` (the OS storage page) and answers "Opened the storage settings." (P6).
  - `hotkeysFree` probes the tester's own keys (and the keys that failed at start-up). Its `openHotkeySettings` and `openJiraSettings` actions are done by the UI (Settings → Capture / Jira, Back returns to the pre-check); the backend only answers a hint if asked (P3).
  - Help fixes open the public releases page (`…/testmate-qa-evidence-releases#download`) (P6).
  - The Screen Recording fix answers "Opened System Settings."; the row detail carries the next step (P8).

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
| (any write) | – | – | Disk full while writing the event log or any run file (`run_set_status`, `draft_save`, captures, …) rejects with the disk-full text (`DISK_FULL_MESSAGE`), never the OS error and path (F10-21). |
| `run_delete` | `{ runId }` | `RecentRun[]` (max 10) | Moves the run's live folder, then its report folder (`exportFolder`), to the OS Trash / Recycle Bin (macOS: NSFileManager, no Finder prompt). Errors are `"<code>: <text>"`; show the text after the first `": "`. Codes: `open` "Finish or close this run first." · `busy` "This run is uploading or exporting. Try again when it's done." (upload, export or bug create in flight; also a second delete of the same run) · `queued` "Cancel the upload first: this run is waiting to upload to Jira. Remove it from the queue, then delete the run." · `trash` "Could not move the run to the <Trash>: <reason>. Nothing was deleted. The run is still in <path>." (row stays) · `partial` "The run was moved to the <Trash>, but its report folder could not be: <reason>. The reports are still in <path>." (row is gone: reload with `app_state`). Unknown ID: "That run was not found." (no code). |

`RecentRun` gains `steps: number`, `screenshots: number`, `reports: number` (report versions exported; each is a Word and a PDF file).

## Real-use improvements (spec G)

- `RunView.stepsWithoutEvidence: { number: number; text: string; status: StepStatus }[]`: steps with Pass, Fail or Blocked and no screenshot.
- `CaptureOutcome.duplicateOf: string | null`: the evidenceId of the step's previous image when the new one is byte-identical (SHA-256). The image is kept; `toast` is then "Same as the previous screenshot".
- Quick run Finish (`run_finish`) deletes Not run steps without images first (`stepDeleted` events) and returns `notice: "Removed 1 empty step"` / `"Removed N empty steps"`.
- Quick run default title: `Quick run 2:32 PM` (system time format). File names use a slug of the title without repeated dates or times (`QUICK_checkout-flow_Passed_2026-12-19_0005`). Report title: `Quick run · <title>`.

## Settings, region capture, capture safety (spec H) — backend, 19 Dec 2026

**Settings** (`testmate.yml` in the app config folder; a broken or invalid file starts with defaults and `configError` names the line, AC-M11.N1).
- `settings_get` → `SettingsView`; `settings_set {patch}` → `SettingsView`; `settings_reset` → `SettingsView`.
- `SettingsView` (flat): `tester` (empty = OS user), `theme` `system|light|dark`, `captureMode` `full|region|ask`, `captureScreen` `appScreen|all|main`, `advanceOnPass`, `stamp`, `stampPosition` `below|topLeft|topRight|bottomLeft|bottomRight`, `stampClock` `system|24h|12h` (backend extra, default `system`), `outputDir` (the folder in use, the default when none was chosen), `folderLayout` `dateCase|caseDate|flat`, `fileNamePattern`, `formatDocx`, `formatPdf`, `reportImageFormat` `png|jpeg90`, `paperSize` `auto|a4|letter` (F14-11, default `auto`: Letter for US/CA/MX/PH and other CLDR Letter regions of the run's locale, else A4; also a project-file key); view-only: `fileNamePreview`, `defaultOutputDir`, `defaultTester`, `version`, `configError`.
- A patch may hold any keys; view-only keys are ignored, unknown keys are refused. Errors are the string `"<field>: <message>"` (field `fileNamePattern`, `formats`, `outputDir`, `tester`, or the key sent).
- `fileNamePreview` is built by the same code as the export, so it equals the real path (AC-M13.R2): the open run's next version if it was exported, else the open run, else a sample run.
- `flat` layout: each run's folder, named like its report, sits directly in the output folder.
- Stamp and JPEG 90 change report images only; originals stay PNG and unchanged. With PDF off, `ExportView.reportName` is the Word file and `open_output {what:"report"}` opens it.
- `pick_folder` → path or `null`. `open_output {what:"results"}` opens the output folder (created if needed).

**Capture**
- `run_capture {mode?}`: `"full"`, `"region"`, or omitted = Settings (`ask` without a mode = full screen). Returns `CaptureOutcome`, or `null` when a region selection was cancelled (Esc, or 2 minutes without a box).
- `captureScreen: all` → one evidence per screen (mode `allScreens`); the toast reads `Saved Fig 2.1–2.2 (2 screens)`; `evidenceId` is the first one.
- Region: all screens are frozen first (bar hidden), then one overlay window `region-<n>` per screen loads `region.html`, hidden until it calls `region_ready`. Overlay commands (only from an overlay window): `region_info` → `{lastRect: {x,y,width,height} | null, lastMatches, displayChanged}` (CSS px; reuse only when display, scale and fit match, AC-M05.4; `displayChanged`: the saved or last box no longer fits any display, EC-4.05); `region_frame` → raw JPEG bytes (ArrayBuffer, not JSON) of the frozen display under that overlay, empty if it could not be encoded (F08-12); `region_ready` → null, shows and focuses the overlay once its frame is painted (the backend shows it anyway after 1.5 s); `region_select {rect}` (CSS px of that overlay); `region_cancel`. A wait of 2 minutes with no box fails with "The region selection timed out after 2 minutes. Nothing was captured."; Esc still answers `null`. Evidence records `mode: region`, the display and the rect in image pixels.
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
- `api_status` also carries (extension 0.1.2, F11-2) `stopped` (the run is open but the browser stopped recording it: `stoppedByUser`, `tabClosed`, `attachFailed`, `noTab`), `stoppedAt` (computer time format, or `null`), `lastTabs` (with `stopped`: the tabs that were recorded, masked) and `tabChosenBy` (`app` | `active` | `tester`). `tabs[].title` is masked by the extension.
- `api_console` → `[{id, level, source, text, time, suggested}]`, newest first: the run's console entries for the Fail panel's include list (F11-7). `text` is cut to 300 characters for the list (the file keeps it whole); `suggested` is the extension's pre-tick (errors true, warnings false). Entries from an older extension without an `id` are not listed.
- `api_attach {stepId, callIds, console?, consoleIds?}` → `RunView`. Writes `files/step-<id>_api-K.json` per call. With `consoleIds` (F11-7) `files/step-<id>_console.txt` holds exactly those entries (an empty list writes no console file); without it, `console: true` writes the entries from 30 s before the first call to 5 s after the last. Later attaches add `_console-2.txt`. Errors when a call has left the buffer.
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
- `hotkeyStates` { <action>: "ok" | "conflict" | "none" } (read-only; section K removed `duplicate:`).
- `sources` { <key>: <path> } (read-only): only keys whose value comes from a level above the user file.
- `projectConfig` { path, trusted: bool | null, ignoredKeys: [string], unknownKeys: [string], contents, changes, error, loadId } | null (read-only). `trusted: null` = not answered (not used; F20-2: the UI says "not used yet" with **Decide…**). `ignoredKeys`: Settings labels of known settings a project file may not set ("Ignored there (only your own settings can set them): Tester name, Jira site, Hotkeys"; F20-7). `unknownKeys`: keys that are no Testmate setting, as typed ("Not a Testmate setting (check the spelling): …"); never also in `ignoredKeys`. `changes: [{key, label, value, warn, refused, note?}]` (F20-6, P2-3): what the file changes if trusted, from the merge result (`config::project_changes`), `outputDir` first with `warn: true`; `run.<key>` rows for Run setup defaults; `refused: true` rows say "Not used: <reason>."; `note` = cloud warning or "Your --config file sets this instead.". `error`: the file can't be used (link, not a regular file, over 64 KB, YAML error, duplicate key, anchor/alias/tag): no dialog; the same text is in `configError`. `loadId`: bumped per `import_open` load; the UI asks again for an unanswered file when it changes.
- `outputCloudWarning`: string | null (F20-11, EC-1.07): "This folder is synced by <service>. Reports may hold customer data: check that your team allows it there."
- `configError` (F20-1): the level and user-file notices; when `userConfigError` is set the user-file text is not repeated here (one box). The UI shows the text as is.
- `sources.outputDir` (F20-4): set when a shared file sets the report folder; `#pick-folder` carries `data-key="outputDir"`, so it shows "Overridden by" and is disabled. The value is stored resolved (absolute).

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
- `hotkey_set {action, accelerator}` → SettingsView (accelerator "" clears). A key another app holds is an error, nothing is saved (see "Hotkeys (F07 review fixes)").
- `hotkey_suspend {on}` → () while Record is listening, so the keys being recorded do not fire.
- `project_config_trust {path, trust: bool}` → SettingsView. Also used from the Settings banner (**Stop using it** answers false at once; **Use this file…** / **Decide…** open the dialog first) (F20-3). The UI sends one answer at a time (P2-5).
- Events to the UI: `hotkey` {action} for pass/fail/blocked/skip/next/previous/undo/focusBar/resultMenu (capture, region and showHideBar act in Rust).

Section J, review round 1 changes (see spec J-R1):
- View adds `jiraTokenKind` ("classic" | "scoped") and `firstKeyCheckDone` bool.
- `jira_test {issueKey?}`.
- `jira_prepare` → adds `prepareId`, `needsExport` bool (true: the UI labels the button "Export and upload"; jira_prepare then exports first).
- `jira_upload {prepareId, ...}`: `prepareId` is required.
- `jira_queue` items carry `state`: "queued" | "needsCheck" | "reconnect".
- New `jira_queue_remove {runId}`.
- `hotkey_set` on failure: the old key is kept and nothing is saved. Since F07 the old key also keeps its state (no `conflict`); the call rejects with the reason.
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
- `bar_release_focus` → (): hands the keyboard back to the app under test. Called on Esc in result-menu or Focus bar mode (F06-2), after the Fail/Blocked/Skip panel's Save, Cancel/Esc and Log/Link bug close (F06-1), after the Quick-run step name's Enter/Esc and the Add step form. macOS: the bar panel resigns key (Testmate was never activated); Windows: `SetForegroundWindow(previous)`. Best effort.
- `bar_take_focus` → (): a text field in the bar (Quick-run step name, Add step) needs the keyboard. The bar never takes it on a plain click; the UI calls this on focus and `bar_release_focus` when done.
- `protection_override {showInShares?: bool}` → `{setting, showInShares, supported}` (F21-9, P2-2): the run-only "Show Testmate in screen shares (this run)" item in the bar ⋯ menu. Memory only, bound to the recording run: Finish, Stop, another run or a restart ends it. With the argument left out it only reads. `showInShares: true` with no recording run → `"Start a run first."`. Every window, every capture and every Settings save uses one effective value: `captureProtection` AND NOT this override. The ⋯ item is shown only when `setting && supported`.
- `projectConfig.contents`: the file's whole text, behind "Show file" (F20: files over 64 KB are refused, never cut).
- Token expired: the UI works it out from `jiraTokenExpiry`; no extra flag.
- `jira-progress` {file, done, total}: `done` and `total` are bytes of the current file.

## Section K: PDF/A, Verify run, Log/Link bug, basics fixes (spec K + K-R1/R2/R3; K-R3 wins)

Errors are strings, as before. Every user-facing string comes from the K-R3 copy table. The Rust constants are the source, and the mock copies them.

### Limits (E8)
- `limits` → `{title:200, tester:80, env:200, stepText:2000, expected:2000, actual:5000, reason:1000, bugSummary:255, bugText:5000, search:200}`.
  - The UI reads it once, on the first focus of a counted field (its defaults are this table), and renders a counter from 90% of a limit.
- The backend counts Unicode scalars after trimming.
  - Over the limit: `"<Field> is too long (<n> / <max>)."`.
  - Whitespace-only counts as empty.
  - Every write command checks this: `run_start`, `run_set_status`, step edit/rename, `settings_set`, bug create.

### Runs, steps and Review
- `StepView` gains:
  - `bugs: [{key, summary, status, created: bool, at, queued: bool}]`
  - `draft: {status, text, category} | null`
- `RunView` gains:
  - `removed: [{kind:"image"|"step", id, label, at}]` — `label` (F13-13): a step is "Step: <name>" ("Step with no name" when empty), never its delete-time number; an image is "Step N image · <capture time>" with N where its step is now. The UI shows an image row's thumbnail through `evidence_thumb {evidenceId}` (a removed image keeps its file).
  - `editedSinceExport: bool`
  - `busy: bool` (an upload or export is running)
- `draft_save {stepId, status: "fail"|"blocked"|"skipped", text, category?}` → (). The UI calls it 1 s after typing stops and on close. Saving the status clears the draft.
- `evidence_restore {evidenceId}` → RunView. `step_restore {stepId}` → RunView. Both refused while `busy`.
- `evidence_remove` / `step_delete` are unchanged, but now refused while `busy` (`"This run is uploading. Try again when it's done."`).
- `run_setup_defaults {caseId?}` → `{title, jiraKey, tester, env}`. The case's own title and key; tester and env come from the last run. Retest and Continue testing keep their values (U1).
- Export result gains:
  - `trashPrompt: {count, paths:[...], hasTrash: bool} | null`. When it is not null, the UI asks, then calls `export_trash_answer {exportId, choice: "trash"|"delete"|"keep"}` → final ExportOutcome. Hashing happens after the answer.
  - `glyphNotice: [{step, field}]` (`step` 0 = the cover)
  - `glyphWarning: string | null` (P2-5): one plain line when the PDF prints "?" for some characters: "Some text uses characters the PDF can't show; the Word report has them." (without a Word report: "…; it prints "?" for them. Turn on Word reports in Settings to keep them."). The UI shows this line instead of building one sentence per `glyphNotice` entry.
  - `labels: {report: "Word"|"PDF"|"Word and PDF"}`
- `export_run` / `export_trash_answer` error strings (F14-4), shown as they are:
  - "Not enough disk space to export. Free about N MB, then click Export report again." (checked before anything is written, from the run's image bytes × (1 + formats) + 20 MB; also for a disk-full write);
  - "Testmate can't write to <output folder>. Choose another folder in Settings → Output and reports." (permission denied or read-only volume inside the output folder);
  - "Fig 3.2 (step 3) was changed after capture, so it can't go in the report. Remove it in Review to export the rest." (checksum mismatch).
  The capture text "Disk almost full: free space to keep capturing…" is no longer used by export.
- New captures are named `images/step-03_fig-3.2_<8 hex of the evidence id>.png` (F14-16). Older runs keep `images/step-<stepId>_K.png`; the manifest, Verify and Jira use whatever `Evidence.file` holds.
- Export writes are all or nothing: both reports are rendered first, then written; a failed write removes this attempt's files and the version number is reused. The `.export-in-progress` marker left by a failed, crashed or interrupted export (including quitting at the trash prompt) is overwritten by the next export, so it never blocks later exports. Verify reports such a folder as v.unfinished until it is exported again.

### Verify run (K3)
- `verify_run {folder?: string, runId?: string}` → `{rows: [{path, display, oddName, state}], summary, exitCode, manifestVersion, reportVersion, runId, manifestSha256, appVersion?, exportedAt?, runStartedAt?, runEndedAt?, folder, folderDisplay, jiraKey?, resultText}` (F15).
  - `state` is one of `"unchanged" | "changed" | "missing" | "unreadable" | "extra" | "notRegular" | "nameClash" | "removed" | "removedPresent" | "unsafe"`. Exit code per state: 0 unchanged/removed · 1 changed/extra/notRegular/nameClash/removedPresent/unsafe · 2 missing/unreadable.
  - `path` is the raw name; `display` is the name escaped by `testmate_core::verify::display_name` (C0/C1 controls, DEL, bidi controls U+061C/U+200E–200F/U+202A–202E/U+2066–2069, zero-width and line separators as `\u{…}`, `\` as `\\`); `oddName` is true when a dangerous character was escaped. The UI shows `display` only. `summary`, `folderDisplay`, `appVersion`, `exportedAt` and `resultText` are already escaped.
  - `manifestVersion` is the manifest layout version (it held the report version before F15, P2-4); `reportVersion` is the report version. `manifestSha256` is the SHA-256 of `manifest.json` (the value in the Jira upload comment).
  - `resultText`: the "Copy result" block, built in Rust from structured fields, verdict last (`Result: …`). The CLI prints the same block after a separator.
  - `jiraKey`: the issue Check against Jira will use (`commands::verify::pick_key`): this machine's upload record of that report version, else the folder's `session.jsonl` key (latest upload, else the case key) only when `session.jsonl` verified Unchanged (P2-1/P2-3), else this machine's latest upload of the run.
  - Errors (plain sentences; paths escaped): "No folder at …", "… is a file, not a run folder.", "Can't open …: permission denied.", "No manifest.json in …. This isn't an exported run folder.", v.unfinished, "manifest.json is damaged or not from Testmate." (detail in the app log), "This run was exported by a newer Testmate (manifest version N). Update Testmate to verify it.", "manifest.json lists no files, so there is nothing to verify.", "Verify was cancelled.".
  - Only regular files are opened (`open_regular`: type checked before and after open, same inode on Unix, non-blocking; never a link, pipe or device); `manifest.json` is read up to 32 MiB and `session.jsonl` up to 64 MiB and its manifest size.
  - Emits `verify-progress {done,total}`.
  - With no folder or runId, it opens the native folder picker (`null` = cancelled).
- `verify_cancel` → `null`: stops the running `verify_run`, which then fails with "Verify was cancelled." (F15-20).
- `verify_against_jira {folder}` → `{result, key, version, versions: [n], latest?, author?, created?, line}`. Read-only GETs (`GET /rest/api/3/issue/{key}/comment?…&orderBy=created`).
  - `result`: `"match" | "differs" | "olderVersion" | "noRecordForVersion" | "edited" | "notFound" | "noKey"`. `line` is the sentence to show, starting "Jira record:" (author escaped).
  - The key comes from the same `pick_key` rule as `jiraKey`, so it works without the run on this machine (F15-2).
  - Records (P2-3): only comments shaped like Testmate's upload comment for the run (first line "Testmate QA Evidence:", `Report version N`, `manifest.json SHA-256:`, marker `testmate-run:<id> vN` for the same N); only by the expected author (the author of a comment this machine posted for the run, else of the run's earliest upload comment on the issue); earliest per version, or this machine's own comment for that version. Edited (`updated` ≠ `created`) = `edited`; hash differs = `differs`; a newer trusted version exists = `olderVersion`; no record for the folder's version but others = `noRecordForVersion`; none = `notFound`; issue 404 = `notFound` ("… was not found in Jira, or you can't see it.").
- CLI (no window; handled in `main` before Tauri starts, `commands/verify.rs`):
  - `<program> verify <folder>` (also `--verify`). `<program>` is the executable: `"/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence"` on macOS, `testmate-desktop` in a dev build. On Windows use `testmate-verify.cmd "<folder>"`, bundled next to `Testmate QA Evidence.exe` (`tauri.windows.conf.json`); it waits for the app and passes on its exit code, and the app attaches to the parent console only when stdout has no handle, so redirects and pipes work.
  - Output: one row per file (problems first, names escaped, "(name has hidden characters)" when flagged), a line of dashes, then `resultText` (verdict last). Errors go to stderr with the error sentences above.
  - Exit codes: 0 all unchanged · 1 changed, extra, not a regular file, name clash, unsafe path or link, or removed but still present · 2 missing, can't read, no/damaged/newer/empty manifest, or unfinished export (2 wins over 1) · 3 usage error.
  - `--help` / `-h` / `help` print usage, exit 0. `--version` / `-V` print "Testmate QA Evidence <version>", exit 0. A bare word that is no command (e.g. `verfy`) prints "Unknown command: …" and usage to stderr, exit 3.
  - Flags (`--config`, macOS `-psn_…`), paths and `chrome-extension://…` (native messaging) still open the app, so an unknown `--flag` opens the GUI too (accepted limit).
  - `--selftest`: no window, pre-check plus a synthetic run, prints JSON, exit 0 = pass.

### Settings, hotkeys and config
- SettingsView gains:
  - `notices: [{id, kind: "dropped"|"droppedShared"|"hkDup"|"hkMigrated"|"queueLost"|"tokenUnused"|"unknownKeys"|"cliConfigError"|"cliUserOnly"|"cliUnknown"|"projectUnknown", text, actions:[{id,label}]}]`
    - A damaged trust file gives id `trustLost` with kind `dropped` (E5). Notices closed with the `dismiss` action ("OK") stay hidden for the session.
  - `jiraBugProject`, `jiraBugLinkType`, `jiraBugIssueType`
  - `jiraUnusedTokens: [email]`
- `notice_action {noticeId, actionId}` → SettingsView. Actions: remove setting, show file, set key (the UI opens Record), remove token, `dismiss`.
- `settings_set` refuses any `hotkeys` patch (`"Change keys in the Hotkeys list."`).
- `hotkey_check {action, accelerator}` → `null` (OK) | `{code: "common"|"types"|"system"|"used"|"format", text}`. The UI calls it at Record time, before `hotkey_set`; `hotkey_set` applies the same rules.
- `hotkeyStates` values: `ok`, `conflict`, `none`. There is no `duplicate:` state any more.
- `hotkey_alternatives_apply`: all four or nothing. The alternative set is ⌥⇧⌘ / Ctrl+Alt+Shift + Digit7/8/9/0.
- Notice actions also carry `action` (the hotkey action, e.g. `"pass"`) on `setKey`.
- SettingsView gains `hotkeyFailureReasons: {<action>: "same key as <Action>" | "used by another app"}`; `hotkeyFailures` is its size.
- Settings `captureProtection` (bool, default `true`): "Hide Testmate from screenshots and screen sharing". On: every Testmate window (main and region overlays) is left out of all captures (and stays visible during Testmate's own); the main window is protected from its first paint (`contentProtected` in tauri.conf.json). Off, or the run override on: the bar is hidden during a capture and is never protected. Re-shown after a capture without taking focus (F21 P2-4).
- Settings view `protectionSupported` (bool, view only): `false` on Windows builds before 19041, where `WDA_EXCLUDEFROMCAPTURE` does not exist. There protection on falls back to hiding Testmate's windows during each capture (50 ms settle wait), Settings says it still shows in screen shares, and the ⋯ "Show in shares" item is hidden (F21-1, P2-3).
- A refused `settings_set` for a checkbox puts the box back to the value in force (F21-4).
- `--config` may set `hotkeys` per action; uniqueness is checked on the merged set, and the first action in the fixed order keeps a shared key.
- User-only keys (never from `--config` or a project file; ignored if present): `fixedRegion`, `captureProtection`, `jiraCloudId`, `jiraTokenKind`, `jiraTokenExpiry`.
- Notice kind `cliUserOnly` (id `cliUserOnly`, action `dismiss` "OK"): the `--config` file tried to set user-only keys. Text (F20-13): "{path} (--config) can't change these personal settings: {labels}. Your own values are used; ask whoever manages that file to remove them." Labels are the Settings names (Hide Testmate from screenshots and screen sharing, Fixed region, Jira site ID, Jira token type, Jira token expiry date), never raw keys. Shown on Home and in Settings like the other notices.
- Notice kind `cliConfigError` (F22-2, id = kind): the `--config` file can't be used. Text: "The team settings file {absolute path} (--config) was not found. Team settings are not applied; your own settings are used." or "The team settings file (--config) can't be used: {reader error} Team settings are not applied; your own settings are used." Actions: `showFile` "Show file" (only when the file exists; reveals it), `dismiss` "OK" (for this session). The same text is printed on stderr at start. That error is no longer repeated in `configError`.
- Notice kinds `cliUnknown` and `projectUnknown` (id = kind, action `dismiss` "OK"): keys in the `--config` file, or in a trusted project file, that are no setting (typos such as `formatPfd`, or `hotkeys.<unknown action>`). Text: "{path} (--config) has settings Testmate doesn't know: {keys}. Ask whoever manages that file to check the spelling." (project: "The project settings file has settings Testmate doesn't know: {keys}. Check the spelling."). `run:` sub-keys appear as `run.<key>`. `--config` notices (`cliUserOnly`, `cliUnknown`, `droppedShared` for that file) closed with OK stay closed until the file's SHA-256 changes (`config-notices-closed` in the config folder).
- Notice kind `droppedShared` (id `droppedShared:<path>:<key>`, actions `showFile`, `dismiss` "OK"): a refused value in a shared file, by Settings label. Output folder: "Save reports to in {path}, line N, wasn't used: {why}. A shared settings file may only use a folder that starts with ~/ or one inside its own folder. Your own setting is used." `run:`: "Run setup: Base URL in {path}, line N, isn't used in Run setup: {why}. Ask whoever manages that file to fix it." Other: "{label} in {path}, line N, wasn't valid, so your own setting is used. Ask whoever manages that file to fix it." The UI shows it amber.
- Run binding (F20-5, no shape change): `run_start` remembers the loaded project file (path + SHA-256) for the run in `run-projects.json` (app data); `run_resume` reads that file again and the trust answer for that content decides. A Quick run uses no project file. Keys as typed, at most 5, then "and N more". An untrusted project file is not merged, so it gives no such notice (the trust dialog lists its keys).
- New event `capture-ask {}`: capture mode is "Ask each time" and the bar button or Capture hotkey gave no mode. Nothing is captured; the UI shows Full screen / Region and calls `run_capture {mode: "full"|"region"}`.
- `RecentRun` gains `busy` (bool). `open_link {what: "jiraBug", key}` opens `<site>/browse/<KEY>` (U8 rule; a bad key gives the format error).
- `jira_connect {token}` → SettingsView, or an error.
  - It tests the given token and saves it only on success.
  - On "can't reach" the error starts with `"unreachable:"`, and the UI offers `jira_token_save {token}` (Save anyway).
- `jira_token_forget {email}` → SettingsView.
- `link_types` → `[name]`. `issue_types {project}` → `[name]`.
- Settings `test` (`jira_test`) also checks the bug project's permissions (CREATE_ISSUES, CREATE_ATTACHMENTS, LINK_ISSUES) and the Labels field on the Bug screen.

### Log bug and Link bug (K4)
- `jira_bug_prepare {runId, stepId}` → `{bugUuid, project, issueType, summary, description: "<plain preview>", fields: [{id, name, type: "text"|"textarea"|"number"|"select"|"multiselect"|"date", required, options?: [{id,label}]}], images: [{evidenceId, fig, thumbId, step, include}], files: [{id, name, bytes, include}], pending: "none"|"checking"|"needsConfirm", existing: [key]}`.
  - Errors: b.notoken, b.cantfill, b.labels, b.nolink.
  - An unresolved BugDraft for the step is reused, with the same bugUuid.
- `jira_bug_create {runId, stepId, bugUuid, summary, text, fieldValues: {id: value}, include: [evidenceId|fileId], confirmed: true, confirmCreate?: bool}` → `{status: "created"|"found"|"queued"|"needsConfirm", key?, url?, reason?}`.
  - Without `confirmed`, it is refused.
  - `needsConfirm` means the last POST's outcome was unknown and the search found nothing. The UI shows b.confirm and calls again with `confirmCreate: true`.
  - Emits `jira-progress`.
- `jira_bug_search {runId, text}` → `[{key, summary, status}]` (max 20).
- `jira_bug_link {runId, stepId, key}` → RunView. Refused: b.dup, or an invalid key (U8 rule).
- `jira_bug_unlink {runId, stepId, key}` → RunView (local only).
- `jira_queue` items gain `kind: "run"|"bug"` and `stepId?`. `jira_retry` on a bug item returns the `jira_bug_prepare` shape.

### Jira upload changes
- Every row in the `jira_prepare` images and files lists gains `include: true` (U10), and `jira_upload` takes `include: [ids]` instead of `leaveOut`/`files`.
  - This is a breaking change made in the same build, and the mock is updated with it.
- `jira_upload` / `jira_retry` refuse a concurrent action on the same run (`busy`).
- `jira_retry {runId, issueKey}` checks the key first; the queue item changes only after prepare succeeds.
- The upload result `status` can also be `"uploadedLocalFail"` (E10), with `issueUrl`.

### Capture events (F08, 19 Dec)
- Every capture (Capture key, Region key, `run_capture` from the bar or the Fail panel) runs on one worker thread, first in, first out (EC-4.18). `run_capture` waits its turn. Key auto-repeat is ignored (a key counts again after its release, or after 1.5 s without a repeat). A Region key while an overlay is open brings it forward and queues nothing.
- `capture-result` (after a Capture or Region key, not after `run_capture`): `{ok: true, region: bool, outcome: CaptureOutcome}` or `{ok: false, region: bool, error: string}`. `error` is the same text a failed `run_capture` rejects with. Nothing is sent for a cancelled region or for "Ask each time" (which sends `capture-ask`). The UI ignores an outcome whose `run.runId` is not the open run. `region` tells the UI's Retry to draw a region again.
- New event `capture-no-run {action: "capture"|"region"}`: the key was pressed with no recording run. The backend shows the main window with focus (remembering the app under test for `bar_release_focus`). The UI asks "Start a quick run?"; Start calls `run_setup_defaults` then `run_start {caseId: null, tester, env, jiraKey: ""}` and captures; Cancel calls `bar_release_focus`.
- The run log gains `displayChanged` (no fields) when a saved or last region box no longer fits the displays.
- `CaptureError` text for OS errors: "The screen could not be captured: {reason}. Try again, or open the pre-check."

### Hotkeys (F07 review fixes, 19 Dec)
- Rule used by `hotkey_check`, `hotkey_set`, `validate` and load-time `sanitize` (hotkeys.rs `rule`): an F-key (F1–F24) with Shift plus ⌘, Ctrl or Alt; or a letter or digit with Alt + Shift + ⌘ (macOS) / Ctrl (Windows). Codes and texts:
  - `common`: "{key} is used by other apps (Copy, Paste…). Try a key like ⇧⌘F2 or ⌥⇧⌘K." (Windows: "… Try a key like Ctrl+Shift+F2 or Ctrl+Alt+Shift+K."). Also ⌥⇧⌘V. A number-pad key: "{key} is on the number pad. Use the number keys above the letters, not the number pad."
  - `system`: "{key} is kept by the system. Try another key." Adds ⌥⇧⌘Q and, on macOS, ⌃⌥ + letter/digit without ⌘ (VoiceOver).
  - `types`, `used`, `format`: unchanged.
- `{key}` in every backend text uses Apple's order ⌃⌥⇧⌘ on macOS (⇧⌘F8, ⌥⇧⌘8); the UI's `formatAccel` uses the same order.
- `hotkey_set` rejects, and changes nothing (no `conflict` state, no save, the old key stays registered):
  - key held by another app: "{new} is used by another app. Your key {old} still works." / "… No key was set." (no old key) / "…, so the key was not changed." (the old key was itself a conflict).
  - action set by `--config` (`sources["hotkeys.<action>"]`): "The {Action} key is set by {path}. Change it there." The UI marks the row "Overridden by {path}" (the Record and Clear buttons carry `data-key="hotkeys.<action>"`) and disables both.
- New `hotkey_retry` → SettingsView: registers every key again (as at start-up) and rebuilds the conflict states. Does nothing while Record suspends the keys.
- `hotkey_suspend {on: true}` still ends by itself after 10 s; the UI calls it again every 8 s while it records and stops recording (calling `{on: false}`) when the window loses focus.
- First-launch check: after `hotkey_alternatives_apply` the UI waits for one more `hotkey-check` (the backend keeps emitting it while `first_key_check_done` has not been called) and calls `first_key_check_done` when the key arrives or the tester picks Keep and set later.
- Windows: a recorded letter is the layout's letter (`navigator.keyboard.getLayoutMap()` for the pressed code), because Windows registers letters by virtual key. macOS keeps the physical code.

### Privacy check leaks (F17 review fixes, 19 Dec)
Rule: nothing the tester left out, or never saw as a row, leaves the machine.
- `jira_prepare` / `jira_retry` (run items) rows may come with `include: false` (F17-1). A row starts unticked when the run's last confirmed check left it out (kept in `<app data>/jira-left-out.json`, survives restarts and plain re-exports), when the run's queue item did not confirm it, or when the latest manifest marks it `excludedFromUpload`. If that would untick every Word/PDF report, the reports stay ticked. The UI must keep honouring `include` and must not re-tick rows on open.
- Images gain `bytes` (F17-6): the image file's size in the export folder (0 in Log bug). The `zip` row's `bytes` is the sum of the images ticked at open; the UI recomputes the zip row and the total from the ticked images. An images zip with every image left out is not sent.
- Files gain `sentAs: "file"|"report"|"reportAndFile"` (F17-4, PO decision). API (`kind: "api"`) and console (`kind: "console"`) rows are now listed even when Settings → Jira "API and console files" is off, as `sentAs: "report"` with `bytes: 0` (only printed inside the report; nothing attached). With the setting on they are `reportAndFile` (or `file` for a console file the report does not print). Unticking a `report*` row removes it from the copy of the report that is sent: the API row reads "Left out by the tester" with no method, URL or status, and the console excerpt becomes one "Left out by the tester" line. The local evidence files and earlier report versions are not changed. Suggested UI label: "in report" / "in report + file".
- `jira_upload` result, on `uploaded` / `uploadedLocalFail` (F17-5): `leftOut: [label]` ("Fig 1.2", file names; omitted when empty), `sent: [fileName]` (the set that went or was already on the issue), `fallback?: "pdfOnly"|"pdfJpeg"|"wordOnly"|"wordJpeg"` (only the report went because the chosen set was too large; named by the report that went).
- Size fallback (F17-2): the fallbacks pick only from the files the tester kept. With the PDF unticked and the kept set too large, the upload is queued as too large with reason "Too large for this Jira site. Testmate sends only what you kept, so the PDF you left out was not sent instead. Include the PDF or leave out some screenshots, then try again."
- `jira_bug_prepare` (F17-11, F17-12): `files[]` gain `correlationIds: [string]` (what that API file adds to the description while ticked). `description` uses only the default-ticked API files. New `descriptionNoTestData` (the preview without the steps' test data and data values) and `includeTestData: bool` (false when a reused draft had it taken out).
- `jira_bug_create` takes `omitTestData?: bool` (default false; `true` takes the test data and step data values out of the description; kept in the draft). The description's correlation IDs come only from API files in `include`. (Earlier text said `includeTestData`; the backend field has always been `omitTestData`.)

### Jira upload, queue and Log bug (F17 P2, F18, F19 review fixes, 19 Dec)
- `jira_prepare` / `jira_retry` answer gains `site` (the Jira host, for "Uploading to QA-1 on your-team.atlassian.net"). `jira_bug_prepare` gains `site` too. `jira_bug_prepare.description` / `descriptionNoTestData` no longer contain the tester's text (the UI puts it in front) (F19-3). `summary` is "<case> step <n>: <first line of the actual result>" (or "… failed: <step>"; "Step n" without a case ID) (F19-13).
- `jira_upload` result `fallback` is `"pdfOnly"|"pdfJpeg"|"wordOnly"|"wordJpeg"`, named by the report that went. `sent` lists only files on the issue; the UI marks "✓ Sent" from it (F17 P2-2/3).
- `jira_upload` `cancelled`: `reason` is one of "Upload stopped. Nothing was sent." / "Upload stopped. 1 of N files is on K; no comment was added. Retry now sends the rest." / "… N of M files are on K; …" / "Upload stopped. All N files are on K, but no comment was added. Retry now adds it." With any file on the issue the run is queued with `state: "stopped"` (F18-3/4).
- `jira_cancel` stops the interactive upload now (the request in flight ends); it never touches a background pass (F18-12/13).
- `jira-progress` may be `{file, waiting: seconds}` during a 429 wait (F18-12).
- New `reasonCode` values: `"server"` (5xx, queued, retried) and `"rejected"` (other 4xx such as 400/409/422, needs action, not retried) (F18-5, P2-5).
- `jira_queue` items gain `site` (host the item was checked for), `nowSite` (host in Settings now), `step?` (bug items: the failed step's number) and `bugKey?` (bug items whose bug exists; only files or link are left). `state` adds `"stopped"` (never auto-retried) and `"otherSite"` (computed when Settings point at another site or account; never sent automatically; `reason` says "Was for <old> (<email>). Jira is now set to <new> (<email>). Nothing is sent until you choose."). Items being sent right now are not listed (F17 P2-1, F18-4, F19-4, P2-1).
- `jira_retry {runId, issueKey?, bugUuid?, toNewSite?}`: an `otherSite` item is refused with the reason above unless `toNewSite: true` (the tester's "Send to <new site>"); the item then belongs to the new site and waits as `needsCheck` (runs) / `needsAction` (bugs) until checked again. For a bug item whose bug exists, the answer is a `jira_bug_create`-shaped result (files and link sent now), never a new form (F19 P2-1).
- New `jira_check_close {prepareId?, bugUuid?}` → (): the privacy check or bug form closed without sending; until then (at most 15 min) the background retry leaves that run or bug alone (F18 P2-2).
- New event `jira-queue-changed {sent: [{kind, runId, title, issueKey}]}`: after each background pass and after a Connect/token save that re-queued "reconnect" items. Home reads the queue again and shows a toast per sent item (F18-1/2/20).
- `jira_bug_create` result gains `linked: bool` and `partial: bool`; `reason` is always the honest result line ("Bug K created and linked to T." / "Found bug K from the last try and linked to T." / "Bug K created. This run has no Jira issue, so it is not linked." / "Bug K was created, but its files or link were not sent: …. Retry now sends only those; it never creates another bug.") (F19-1). A bug busy in the background is refused with "This bug is being sent in the background. Try again in a moment." (P2-5).
- Summary length: 255 UTF-16 units of the collapsed text, in UI and backend (F19 P2-3).

### Quick run, Run setup, marking steps and Review (F04, F05, F09, F13 review fixes, 19 Dec)
New or changed fields:
- `RunView` gains:
  - `lastMark: {stepId, number, status, seq} | null`: the mark Undo can take back. Cleared by the next attempt, Review correction, delete, restore, Stop, Finish and Continue testing.
  - `capturedUnmarked: number`: Not run steps with at least one image, for the Finish question.
  - `overall` now honours an override in force. `overallRule` is the result by the step rule.
  - `overallAtEnd: OverallResult | null`: the rule result when the run last ended.
  - `overrideResult: OverallResult | null`, `overrideReason: string`, `overrideNotice: string | null`. The notice is set when an override to Passed no longer applies because a step is Fail.
  - `markUnchanged: true`: only on the answer to a no-op mark or Review edit. Nothing was logged.
- `StepView` gains `originalText` (the name before the first rename, else "") (F13 P2-3). `editedInReview` counts only Review changes.
- `ChangeView` gains:
  - `source: "review" | "run"`;
  - `was` (the actual result or reason before the change, or "");
  - `reason` (the Review reason, or "").
- `EnvView` gains `screen` ("1512×982 @2x"), `locale` and `environment`. All are strings and checked against the env limits.
- `CaseView` (import) gains `jiraKey`. The cell is cleaned: a browse link, `QA 1423` and lower case are all accepted. A cell that is not a key gives the note `TC-2: Jira key "x" is not in the ABC-123 format; ignored.` with `row: 0`.
- `SetupDefaults` gains:
  - `env.screen`, `env.locale`, `env.environment` and `os`;
  - `sources: {tester?|baseUrl?|browser?|environment?: "settings"|"lastRun"|"project"|"config"}`;
  - `caseId` and `requestId`, echoed back so the UI can drop a stale answer;
  - `sourceLabels: {baseUrl?|browser?|environment?: "From testmate.yml"}`: for each field filled from a project or `--config` file, the label Run setup shows beside it (the file's own name, for example "From team.yml") (F20).
- A Quick-run step created by a capture has `text: ""`. The UI shows "Step N".

Commands:
- `run_setup_defaults {caseId?, quick?, requestId?}`. A Quick run never takes a project file's `run:` defaults; only `--config` counts (F20-5). Tester comes from Settings, else the newest run. Base URL, browser and environment follow the order typed > last run of the same file (or the last Quick run) > trusted project `run:` > `--config` `run:` > empty. Screen comes from the main window's display.
- `run_start`: a sent `jiraKey` replaces the file's key, and `""` means no key. Not sent means the file's key. An empty `env.screen` is filled from the window; an empty `env.locale` uses the OS locale.
- `run_set_status {stepId, status, actual?, reason?, category?, expectStatus?, advance?}`:
  - On a step whose last attempt already has a result, the result changes in place ("Changed during run"). This is the `statusChanged` event, not a new attempt.
  - The same result again is a no-op (`markUnchanged`).
  - `expectStatus` is the status the UI saw. A mismatch rejects with "The step changed; nothing was marked."
  - `advance: true` moves the cursor to the next Not run step (in a Quick run, to the empty slot), but only while the cursor is on the marked step.
- New `run_undo_mark {stepId}` → RunView. It takes back `lastMark`: it restores the previous result and draft, puts the cursor on the step, and logs `statusReverted`. Rejects with "Nothing to undo".
- `run_go {index}`: in a Quick run, `index` may equal `steps.length` (the empty slot). A capture there adds a step at the end.
- `step_edit`: `text: ""` leaves a Quick-run step unnamed. The same text is a no-op.
- `review_set_status` gains `reviewReason?`. Fail, Blocked or Not run → Pass or Skipped needs it (a Skipped `reason` also counts); otherwise it rejects with `ReviewReasonRequired`. The same status and text is a no-op (`markUnchanged`).
- New `run_override {result: "passed"|"failed"|"blocked"|"incomplete"|null, reason}` → RunView (EC-7.03). Only after the run has ended. A reason is needed. Passed is refused while a step is Fail. `null` clears the override. Continue testing clears it too. The log event is `overallOverridden`.
- `run_finish {capturedUnmarked?: "pass"|"leave"}` (default `"leave"`). `"pass"` marks captured steps that have no result as Pass first. Then it removes, into Removed (restorable):
  - Quick run: Not run steps with no image and no name;
  - case run: the empty step that Continue testing added.

  The notice reads "Removed 1 empty step. Restore it under Removed below." or "Removed N empty steps. Restore them under Removed below."
- New `evidence_preview {evidenceId, maxPx?}` → raw bytes (`tauri::ipc::Response`, an ArrayBuffer in JS). The default is 2560 and the value is clamped to 320–4096. A PNG within the limit comes back as is; a larger image comes back as a JPEG resized to that long side. A file that is there but not a PNG is refused as `{code: "not_png", message}` (QA P7 Q2-3), so the viewer says so instead of "missing"; any other failure stays a plain string.
- Export file names use `{result}` at each export (F13 P2-4). Version numbers keep counting across names.

Run log events (additive; old logs replay the same): `statusChanged`, `statusReverted`, `overallOverridden`. `statusCorrected` gains `reviewReason`.

Report text:
- step notes: "Changed during run: A → B, time (was: …)", "Changed in review: A → B, time (was: …; reason: …)" and "Name edited in review (was: …).";
- deleted steps: `Step N "name" (Fail: …, 1 screenshot) deleted at …`;
- cover: "Overall result changed in Review: A → B." and the override line;
- environment rows Screen, Locale and Environment, shown only when recorded.

## F12 auto-save and Resume fixes (19 Dec 2026)

- One reader for `session.jsonl` (lossy UTF-8, `eventlog::log_text`): Home (`app_state`, `runs_all`), `run_resume`, Review, `run_delete` and `open_output` read it alike, so a cut inside a multi-byte character never hides a run (P2-1). The repair on open keeps an event glued to a torn line (P2-2).
- `RecentRun.state` gains `"damaged"` (header line unreadable, empty or unreadable log): `title`/`caseId` are `""`, `startedAt` is the folder's creation time, `screenshots` counts the images on disk, `steps` is 0. `run_resume` on it rejects with "This run can't be opened: its save file is damaged. Use Show folder to see its screenshots." Delete works as for any run (F12-1).
- `RecentRun` gains `cursor` and `lastSavedAt`; active rows come first (F12-7).
- `RunView.notice`: the restore notice is held per run by the backend and sent with every view of that run (Pass, capture, Review edit…) until dismissed. Text: "Run restored after an unexpected close. N change(s) could not be read and was/were skipped; everything else is back.", "N change(s) from a newer version of Testmate was/were skipped. Update Testmate to see everything in this run.", "Your unsaved note on step N is kept." (active run with a draft). A hotkey-in-use warning is appended, not dropped (F12-8). Other one-time notices (for example "Removed 1 empty step…") still come with one view only; the UI keeps the last notice shown until OK.
- New `run_notice_dismiss {runId}` → null: OK on the notice (F12-3).
- New `run_show_folder {runId}` → null: opens the run's live folder (app data) in Finder/Explorer, for a damaged row. Unknown ID: "That run was not found."
- Save errors: disk full on a non-capture save is "Disk almost full: free some space, then try again. Nothing was lost." (F12-5); any other refused save is "Couldn't save that change: <reason>. Nothing before it was lost. Try again." with reason "no permission to write to Testmate's data folder", "Testmate's data folder is on a read-only disk", "the run's folder is missing from Testmate's data folder" or "the disk refused the write"; path and OS text go to the app log only (F12-4).
- Run log event (additive): `captureFailed {reason, region}`, written when a capture fails (EC-4.21); replay ignores it. Older builds skip it as an unknown event.
- Export (P2-4): `.export-in-progress` now holds `export in progress\nrun <runId>\n`. A first export whose folder (or a `_N` sibling) holds this run's marker and no manifest reuses that folder; before writing, a folder with a stale marker loses report files of versions above the last logged one and `.*.tmp` files. At start, `recover_exports` also finishes a run whose last export folder still has the marker (unlogged reports removed, manifest written, marker removed). Verify checks the marker before the manifest, so a half folder is `v.unfinished`.
- Single instance (F12-2): `tauri-plugin-single-instance`; a second GUI launch focuses the open window (bar or full) and exits; its argv reaches only the first instance's log (a `--config` there is not applied). Console commands never start the app, so they are not affected.

## F10 Fail panel fixes and Fail severity (19 Dec 2026)

- `run_set_status` gains `severity?: "critical"|"major"|"minor"|"trivial"|null` (F10-16). Kept only when `status` is `fail`; empty or null means none; any other word rejects with "unknown severity <word>". Same status, text **and** severity is `markUnchanged`; a different severity is a new save. The UI sends it only when one is chosen.
- `StepView` gains `severity: string|null` (the latest attempt's, Fail only). `review_set_status` keeps it on Fail and drops it otherwise; `run_retry` starts a new attempt without it.
- `StepView.apiCalls[]` gains `callId` (the recorder's call id, e.g. `"c2"`), so the UI can mark rows already attached (F10-8).
- `api_attach` is now sent by the UI **after** `run_set_status` succeeds (or before Log/Link bug), never at Attach time; Cancel sends nothing (F10-3). The backend refuses a call already on the step: "That call is already attached to this step." (E11; the mock does too).
- `draft_save` errors are shown in the panel ("Could not keep your note: <reason>."); the UI marks text kept only after success (F10-1).
- `jira_bug_prepare` gains `severity?` (word, Fail only) and `priorityNote?` (text under Priority), and for a new bug `fieldValues.priority = {id}` when a Priority option name matches the severity (Critical → Highest/Critical, Major → High/Major, Minor → Low/Minor, Trivial → Lowest/Trivial; trimmed, case-insensitive). No match: no value, note "No Jira priority matches severity Minor, so Jira's default priority is used." No Priority field: "Severity X is in the description; this Jira screen has no Priority field." The description gains "Severity: Major" after the actual result. A reused draft keeps its own values.
- `jira_bug_create` select values may be `{id}` (what the form sends) or a bare id; both were meant to work, but `{id}` was refused before this fix.
- Run log events (additive; old logs replay the same): `statusSet` and `statusChanged` gain `severity?` (omitted when none). `statusReverted` restores the previous attempt's severity; `statusCorrected` to a non-Fail clears it.
- Report: summary line "Fail severity: 1 critical, 2 major" (only when any); step block "Severity: Major" after Actual. Jira upload comment: "Fail severity: Major 2" after the Steps line.

## Screen batch B: Retest (F16) and Done files (F14-7), 19 Dec 2026

- `retest_start {build?: string}` → `RunView`. The UI asks for the build in a sheet **before** this call, so Cancel creates nothing (F16-7). The build is trimmed and checked like any env field (`env` limit); empty means none. The new header keeps the case, steps, data and Jira key; the tester comes from Settings when set (else the earlier run's); `appVersion`, `os` and `locale` are today's; `build` is the sheet's value and `commitSha` is cleared. A Quick-run retest keeps the step names. Refuses with "Finish this run before you retest it." when the run is still active (P2-3).
- New `retest_info` → `RetestInfo {runId, found, startedAt, overall, quick, steps: [{number, text, status, images: Image[]}]}` for the open retest; `found` is false when the earlier run is no longer on this computer. The images are the earlier run's, for "Earlier run" references only (`evidence_thumb` / `evidence_preview` can read them while the retest is open); they are never part of the new run or its report (F16 P2-1).
- `RecentRun` gains `retestOf: string|null` (Home row says "Retest").
- `ExportView` gains `docxName` and `pdfName` (file names with extension, or `null` when that format is off). `reportName` stays (the PDF, else the Word file).
- `open_output {what}` also takes `"docx"` and `"pdf"` (Done: Open Word / Open PDF). With that format off in the last export: "This export has no Word report. Turn on Word in Settings → Output and reports, then export again." (or PDF).
- Report cover: "Retest of: the run of 18 Dec 2026, 14:05 IST (Failed) · run ID <id>", or "run ID <id> (earlier run not on this computer)". The Jira comment does not carry it yet (see the F16 review: Jira batch).

UI-only changes in this batch (no IPC change): `run_setup_defaults {quick, requestId}` answers older than the last request are dropped; Run setup sends `env.environment`, `env.screen` and `env.locale`; the case's `CaseView.jiraKey` fills the key on a pick without IPC; `run_set_status` from the bar sends `expectStatus` and `advance: true`; `run_undo_mark {stepId}` backs the mark toast's Undo; `review_set_status` sends `reviewReason` for Fail/Blocked/Not run → Pass; `run_override {result, reason}` backs "Change overall result…"; `evidence_preview` backs the Review viewer.

## Section L: AI apps (MCP), contract C0, 19 Dec 2026

Owner: BE-app. Source of truth: `docs/dev/spec-mcp.md` L-E3, L-D3 and L-S; this section fixes the UI ↔ backend names for P2–P6. The agent-facing contract (tools, codes, app ↔ child messages) lives in `crates/testmate-core/src/mcp/` and `docs/dev/mcp-codes.json`, not here.

Rules for every command below:
- The UI never sees a raw app name. A name is always a `ClientName` made by `testmate_core::sanitize::client_display`; render it with `textContent` only, quoted as `“{short}”`, with " (unverified)" when `unverified`, " #{hash4}" when present, and `full` in `aria-label` and `title` (S-5, FD-2).
- An app `id` is all 64 hex digits of `sha256(raw name)` (never shortened, so no crafted name can share a real app's id).
- `allowAiApps`, the app list, pause, `pauseAgents` and the rotation stop are user-level only (FD-20). They live in `<config>/agents.json`, never in a settings level, so `--config` and project files can't reach them.
- Errors reject with a plain string, as everywhere else.

### Types

```ts
type ClientName = { short: string; full: string; hash4?: string; unverified: boolean };

type AgentApp = {
  id: string;                       // 64 hex of sha256(raw)
  name: ClientName;
  state: "allowed" | "denied";
  connected: boolean;               // a call in the last 60 s (FD-4)
  firstSeen: string; lastUsed: string | null;   // display strings, like RecentRun.lastSavedAt
};

type AgentsView = {
  allow: boolean;                   // "Let AI apps use Testmate"
  paused: boolean;
  sockErr: "inUse" | "noWrite" | "other" | null;   // FD-26; the UI maps to ag.set.sockerr reasons, never an OS string
  translocated: boolean;            // mac: running from AppTranslocation → every setup button off (FD-25)
  nonstdPath: boolean;              // exe not at the standard install path → .mcpb off
  rotationStopped: boolean;         // 3 Don't allow in 10 min (FD-10)
  clientTimeoutMs: number;          // 60000 by default (P0)
  lastConnection: { name: ClientName; at: string } | null;
  apps: AgentApp[];
};

type AgentMark = { client: ClientName; confirmed: boolean; rejected: boolean };

type ActivityRow = {                // run-level only, newest first, merged ×k (FD-23)
  at: string; client: ClientName; action: string;  // tool name: data for the UI, which turns it into words; never in any text an AI app can read back (PO 6)
  stepId: string | null; code: string | null;      // null = done; else a code from mcp-codes.json
  count: number;                    // ×k
};
```

The bar is 480 × 134 while AI apps are allowed (the AI apps row is reserved from the start, FD-13) and 480 × 112 otherwise; Rust sets the size, at most one resize per change of allow (PO 7).

`RunView` gains `activity: ActivityRow[]`; `StepView` gains `agent: AgentMark | null`, `addedBy: ClientName | null`, `note: string` (the step note, `""` when none; an AI app's note arrives as a `noteSet` event, P4) and `noteBy: ClientName | null`. Image entries gain `byAgent: ClientName | null`.

### Commands

| Command | Args | Result | Notes |
|---|---|---|---|
| `agents_get` | — | `AgentsView` | |
| `agents_set_allow` | `{ on: boolean }` | `AgentsView` | on: makes `mcp/` (0700 / private DACL), a new `mcp/secret`, binds the socket or pipe; off: cancels every connection, closes an open prompt as `not_connected`, deletes socket and secret (B1, L-E2 should-fix 4) |
| `agents_pause` / `agents_resume` | — | `AgentsView` | act at once; survive restart (FD-18). The Settings and bar buttons call them. The "Pause AI apps" key does not: Rust pauses on the key (so a busy UI can't hold it up), emits `ag-state`, then the `hotkey` event with action `pauseAgents`, or `pauseAgentsAlready` when it was already paused; the UI only shows a toast |
| `agents_app_remove` | `{ id }` | `{ undo: string }` | in-flight calls of that app get `denied` and commit nothing (FD-19) |
| `agents_app_undo` | `{ undo }` | `AgentsView` | restores the list entry, not run control |
| `agents_app_allow` | `{ id }` | `AgentsView` | a denied app becomes allowed |
| `agents_ask_again` | — | `AgentsView` | clears `rotationStopped` |
| `ag_consent_answer` | `{ promptId, answer: "notnow" \| "deny" \| "allow" \| "more" }` | `{ ok: true } \| { wait: true }` | `wait` = Allow pressed within 1 s of show or focus (FD-7); `more` only while `canMore` |
| `ui_editing` | `{ stepId?: string, panel?: "fail" \| "reason" \| "barAsk" \| "barStop" \| "barAdd" \| null }` | `null` | the UI reports open panels so agent writes get `editing` and prompts wait (FD-9, FD-15) |
| `review_confirm` / `review_reject` / `review_unreject` | `{ stepId }` | `RunView` | human-only (`HumanOnly` token in `commands/review.rs`); no tool reaches them (FD-21) |
| `review_confirm_all` | `{ stepIds: string[] }` | `RunView` | |
| `agents_setup_text` | `{ app: "claudeDesktop" \| "claudeCode" \| "vscode" \| "cursor" \| "codex" \| "gemini" }` | `{ text: string, where: string }` | absolute exe path + `--mcp`, no env, no secret (FD-25) |
| `agents_save_mcpb` | — | `{ saved: boolean }` | save dialog; rejects with `{ reason }` text for `ag.mcpb.fail` |
| `agents_install_link` | `{ app: "vscode" \| "cursor" }` | `null` | value review #4 (23 Dec): opens the app's own install link for this copy (VS Code `vscode:mcp/install?{encodeURIComponent(JSON)}` with `name`; Cursor `cursor://anysphere.cursor-deeplink/mcp/install?name=testmate&config={URL-encoded base64 JSON}`). The server is the Copy JSON one: absolute exe path + `--mcp`, no env. Refused like `agents_setup_text` where Testmate runs from Downloads or a disk image; a failure to open rejects with `"it may not be installed"`. The app shows its own install screen; Testmate's new-app prompt still comes on the first call |
| `ag_jira_opened` | `{ openId: string, opened: boolean }` | `boolean` | the main window's answer to `ag-jira-open` (P6): `true` when it opened the screen; `false` when something else was open (the tool answers `busy`). Returns `false` when no call waits for that `openId` (it timed out after 5 s, `failed`). |
| `export_run` (existing) | gains `confirmAgents: boolean` | `ExportResult` gains `needsAgentConfirm: number` | first call `false`; when `needsAgentConfirm > 0` the UI shows `ag.rv.export`, then calls with `true` (Export anyway, FD-24) |

Formats per app are L-E E9 (Claude Code `claude mcp add --scope user`, VS Code `servers`, Codex TOML, the others `mcpServers`).

### Events (registered at boot, FE-6)

| Event | Payload |
|---|---|
| `run-changed` | `{ runId, rev, actor: "human" \| { client: ClientName } }` |
| `ag-consent` | `{ op: "open" \| "close", promptId, kind: "newApp" \| "start" \| "control", client: ClientName, untrusted: string \| null, deadline: number, canMore: boolean, steps?: number, reason?: "answered" \| "timeout" \| "cancelled" \| "superseded" }`. `untrusted` is already `untrusted_box` text (S-7). `deadline` is epoch ms. `steps` (kind `start`) is the run's step count from the file, for "{n} steps". `reason` is on `close` only: the UI uses it, never the deadline, to say "No answer" (`timeout`); `cancelled` = the app went away or allow went off; `superseded` = held behind a bar row (it opens again later with a new `deadline`). A bar prompt is held while `ui_editing` says `barAsk`, `barStop` or `barAdd` is open, with its timer stopped, and opens when that row closes (PO 8); meanwhile `ag-state.waitask` is `true`. |
| `ag-state` | `AgentsView & { connectedNames: ClientName[], controller: ClientName \| null, waitask: boolean }`. Sent on every change, including when an app stops counting as connected (60 s after its last call). |
| `ag-conflict` | `{ stepId, client: ClientName }` |
| `ag-activity` | `{ runId, row: ActivityRow }` |
| `ag-jira-open` | `{ openId, kind: "upload" \| "bug", runId, issueKey?: string \| null, stepId?: string, number?: number, client: ClientName }`. An AI app asked for Testmate's own Jira screen (`jira_upload_prepare` / `bug_prepare`, P6). The UI opens the check or Log bug as the tester would, then answers with `ag_jira_opened`. When a prompt, panel, bar row, the pre-check or another Jira screen is open it opens nothing, answers `false` and tells the tester (value review #16: a toast, or the bar strip): "“{name}” asked to open the Jira check. Finish this first, then use Upload to Jira." / "… asked to open Log bug for step {n}. Finish this first, then use Log bug in Jira." |
| `ag-run` | `{ runId, op: "started" \| "finished" }`. An AI app started a run (`run_start`, after the tester allowed it) or finished one (`run_finish`). The UI opens a started run in the bar from Home, Setup or Done, and moves from the bar or panel to Review when the run it shows is finished. |

### Mock (`ui-tests/tests/mock-backend.js`, UI owns)

Scenario keys `agents: {allow, paused, apps, translocated, nonstdPath, sockErr, clientTimeoutMs, rotationStopped, copyFails, mcpbFails, mcpbCancel, installFails, lastConnection}` and `agentResults: [{stepId, client, confirmed}]`; every command above with the same refusals; hooks `window.__MOCK_AGENT__.write(tool, args, client)`, `.ask(kind, client, untrusted)`, `.focus()`, `.blur()`. Names in the mock come from `testdata/sanitize-vectors.json` (`clientDisplay` rows), so the mock never sanitises on its own.

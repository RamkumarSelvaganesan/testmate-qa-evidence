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

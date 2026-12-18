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

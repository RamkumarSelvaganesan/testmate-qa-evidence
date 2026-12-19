# F02 review: Home and Recent runs

**Feature:** Home screen: start a run (Open test cases, Get sample files, Quick run), Recent runs (Resume, Review, Verify files, Delete with confirm), Jira queue items, notices and banners, the empty state, and "Verify a run folder…".
**Reviewed:** 19 Dec 2026, mock UI (`ui-tests/tests/mock-backend.js`) in Chrome through Playwright, plus a read of `ui/app.js` (`renderHome`, `openDeleteRun`, `homeExtras`), `ui/index.html` and the backend (`crates/testmate-desktop/src/commands/mod.rs` `app_state`, `commands/run.rs` `run_delete`, `session.rs` `list_runs` / `delete_run`). All data is demo data.

**Why it matters:** Home is the first and last screen of every run. It is where a tester starts work, comes back after a crash, and where a QA lead finds the evidence again before handing it over. If a run cannot be found, or a delete removes more than the tester expected, the evidence is lost.

## Video

![Home: Verify files, delete a run to the Trash, then Resume after a crash](F02/home-main.gif)

[Watch the full video (MP4)](F02/home-main.mp4) · Error flow: [delete fails, then Cancel (MP4)](F02/home-delete-error.mp4) ([GIF](F02/home-delete-error.gif))

<video controls width="800" src="F02/home-main.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Empty (first day), light / dark | [01-empty-light](F02/01-empty-light.png), [01-empty-dark](F02/01-empty-dark.png) |
| Normal, 2 runs, light / dark | [02-recent-runs-light](F02/02-recent-runs-light.png), [02-recent-runs-dark](F02/02-recent-runs-dark.png) |
| After a crash: In progress + Resume, plus a "Not uploaded" row | [03-crash-resume-queued-light](F02/03-crash-resume-queued-light.png), [03-…-dark](F02/03-crash-resume-queued-dark.png) |
| Windows (same layout, no key labels on Home) | [04-recent-runs-win-light](F02/04-recent-runs-win-light.png) |
| Queue: needs action / reconnect | [05-queue-needsAction-light](F02/05-queue-needsAction-light.png), [05-queue-reconnect-light](F02/05-queue-reconnect-light.png) |
| Bug queued (not created) | [06-bug-queued-light](F02/06-bug-queued-light.png) |
| All notices at once (hotkey, token expiry, migrated key, unused token, queue) | [07-notices-stacked-light](F02/07-notices-stacked-light.png), [07b full page](F02/07b-notices-stacked-full-light.png), [07c dark](F02/07c-notices-stacked-dark.png) |
| Delete confirm, light / dark | [08-delete-confirm-light](F02/08-delete-confirm-light.png), [08b-delete-confirm-dark](F02/08b-delete-confirm-dark.png) |
| After delete: toast | [09-delete-done-toast-light](F02/09-delete-done-toast-light.png) |
| Delete fails (Trash move refused) | [10-delete-error-light](F02/10-delete-error-light.png) |
| Trash button hover (red) after Review → Home | [11-delete-disabled-open-run-light](F02/11-delete-disabled-open-run-light.png) |
| Verify files: all unchanged / mixed problems | [12-verify-ok-light](F02/12-verify-ok-light.png), [13-verify-mixed-light](F02/13-verify-mixed-light.png) |
| Verify a run folder…: not a run folder | [14-verify-folder-not-run-light](F02/14-verify-folder-not-run-light.png) |
| Uploading row: Verify disabled, Delete still enabled | [15-uploading-row-light](F02/15-uploading-row-light.png) |
| Long title and case ID, quick-run row | [16-long-title-light](F02/16-long-title-light.png) |
| 10 runs (the cap) | [17-ten-runs-full-light](F02/17-ten-runs-full-light.png) |
| Minimum width 720 px | [18-min-width-720-light](F02/18-min-width-720-light.png) |
| Get sample files message | [19-samples-msg-light](F02/19-samples-msg-light.png) |
| Keyboard focus on the trash button | [20-keyboard-focus-trash-light](F02/20-keyboard-focus-trash-light.png) |

Note on 11: the "open run cannot be deleted" state is not reachable in normal use, because Review → Home calls `go_home` and clears the open run. The shot shows the enabled hover state instead.

## Persona findings

### Product owner (PM, team lead)
- **Works:** Home does both jobs (start and find) on one screen. Quick run and the file route are equal. The offline-first promise holds: no row needs Jira. Crash recovery is a single **Resume** click (03, video).
- **Problems:**
  - Recent runs keeps only the **10 newest** (`app_state` truncates to 10). Run 11 and older stay on disk but cannot be reached in the app except by "Verify a run folder…" (17). A QA lead with a week of runs loses access to Review and upload for older ones.
  - PRD SCR-01 promises things Home does not have: the whole window as a drop target, recent files under Open test cases, and a Resume banner with **Export as is** and **Discard**. Either build them or update the PRD.
  - The empty state (01) says what will appear but gives no first action. "Get sample files" is the best first step for a new tester, and it is not pointed to.
- **Ideas:** "All runs" view with search by case ID or title and a date filter; a "Try the sample" button in the empty state; counts per row (steps, screenshots) to judge a run at a glance.

### UI designer (visual, UX writer, accessibility)
- **Works:** Clean two-card start area; colour chips for result; good dark theme (01-dark, 02-dark, 07c); visible focus ring (20); the trash button has an accessible name "Delete run <name>"; the delete dialog focuses **Cancel** and Esc returns focus to the trash button; the toast is `role=status`.
- **Problems:**
  - Action column does not line up: when Verify files is absent the Review button shifts right and the result chip floats (02, 16, 17). Rows are hard to scan.
  - Up to 4 banners and notices stack **above** Recent runs and push the list below the fold (07). The runs are the main content.
  - Delete dialog copy: "0 reports" reads oddly (08), and it does not say that the **exported report folder** goes to the Trash too, not only the app's history.
  - Delete error shows the raw path and OS text in red with no next step (10).
  - The toast sits on top of the **Settings** button (09).
  - In a queued row, **Remove** (remove from the upload queue) sits next to the trash icon (delete run); the two are easy to confuse (03, 05).
  - Quick-run rows repeat the date: title "Quick run 19 Dec 2026, 11:05" and meta "19 Dec 2026, 11:05 IST" (16).
  - "Verify a run folder…" is a muted small link outside the card (02); it is easy to miss.
  - Token expiry date is ISO "2026-12-26" while rows use "17 Dec 2026" (07).
- **Ideas:** fixed-width action column; notices collapsed into one "3 things need attention" line under the list; delete copy that names the folder.

### Engineer (frontend, backend, performance, security)
- **Works:** Home renders in about 28 ms with 1 `app_state` and 1 `settings_get` call; 10 runs and notices cost nothing extra in the UI (Metrics). Delete is one `run_delete` call that returns the new list, so no second fetch. Delete only trashes an export folder whose manifest names the run, which is a good guard. Errors from Rust are shown, not swallowed.
- **Problems:**
  - **Delete while uploading:** `run_delete` (`crates/testmate-desktop/src/commands/run.rs:214`) and `session.rs` `delete_run` do not check `busy`. The UI disables Verify on an uploading row but leaves the trash enabled (15). Trashing the folder mid-upload breaks the upload and the queue item.
  - **Partial delete:** `delete_run` trashes the export folder first, then the run folder. If the second move fails, the run stays listed but its reports are gone, so Review and Verify then show missing files.
  - **Cost per Home visit:** `app_state` runs the full pre-check (`precheck_report`) and `list_runs` replays the event log of **every** run on disk, then keeps 10. Called at start-up, on every return to Home and after Jira actions. Cost grows with history; fine at 20 runs, slow at 500.
  - The "run is open" disable path for the trash button is dead in practice (see note on 11), so its tooltip-only reason is untested.
- **Ideas:** a `busy` check in `delete_run` with the K-R3 busy text; trash the run folder first (or both, then roll back); cache the recent list (invalidate on run end, export, delete) and skip the pre-check on return to Home.

### QA (functional, exploratory, basics checklist)
- **Basics checklist:** empty state ✓; confirm before destructive action ✓; error message for failure ✓ (but no next step); undo — the Trash is the undo, but nothing in the app says how to bring a run back, and the toast has no Undo; keyboard ✓; restart behaviour ✓ (Resume); limits — 10-run cap is silent ✗; uniqueness — two runs of the same case at the same minute look identical (no run number or duration).
- **Found:** delete enabled during upload (15); partial delete (code); the 10-cap hides runs with no hint (17); toast covers Settings (09).
- **Test gaps:** no UI test for Resume of a crashed run (memory note says the mock had no active run; `crashedRun` exists now); no test that delete is refused while uploading; no test for the 11th run.

### Real users
- **New tester, day one:** "Welcome" plus an empty list; does not know to click Get sample files. After clicking it, gets a path as text, and has to go and find the folder (19).
- **Senior tester:** wants to open the last run with one key and wants step and screenshot counts on the row. Rows are long when the case title is long (16) but wrap correctly.
- **QA lead:** needs last week's runs and a filter by result (Failed only). Today only 10 are visible.
- **Auditor / developer reading the report:** Verify files on the row is the right place (12, 13). Ended runs without an export have no Verify button, which is correct, but there is no hint why.
- **IT admin:** deletes go to the OS Trash, which matches policy; the error text gives the path, which helps support.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F02-1 | A run can be deleted while it uploads; the trash stays enabled and `run_delete` has no busy check (15) | Eng, QA | H | S | Refuse in `delete_run` with the K-R3 busy text; disable the trash on a busy row with the same tooltip as Verify | Fix now · **Fixed (backend)**, UI disable in the UI batch · **Fixed (UI batch A)**: trash disabled on a busy row with "Wait for the upload to finish" |
| F02-2 | Delete confirm does not say the exported report folder goes to the Trash; "0 reports" wording (08) | UI, PO, Users | H | S | "Moves the run and its report folder (…/2026-12-17/TC-011) to the Trash. You can restore both from there." Drop zero counts | Fix now · backend data done (`exportFolder`, `reportFiles`); copy in the UI batch · **Fixed (UI batch A)**: dialog names the report folder and file count; no zero counts |
| F02-3 | Partial delete: export folder trashed, run folder move fails → listed run with missing reports | Eng | M | S | Trash the run's live folder first, then the export; on a second failure say which part is left | Fix now · **Fixed** |
| F02-4 | Only the 10 newest runs are reachable; no hint that older runs exist (17) | PO, QA lead | H | M | "Show all runs (23)" link under the list opening a full list with search and result filter | Owner decision · **Fixed (UI batch A)**: "Show all runs (N)" with a hint (`runs_all`, `totalRuns`); search and filter Later |
| F02-5 | Notices and banners stack above Recent runs and push it below the fold (07) | UI | M | S | Move notices under Recent runs, or collapse to one "N things need attention" line | Fix now · **Fixed (UI batch A)**: 3+ notices fold into "N things need attention · Show" |
| F02-6 | Action column misaligned when Verify files is absent (02, 16, 17) | UI | M | S | Fixed-width actions grid; keep a slot for Verify | Fix now · **Fixed (UI batch A)**: fixed actions grid with a Verify slot |
| F02-7 | Toast overlaps the Settings button (09) | UI | L | S | Place the toast bottom-centre on full-size screens | Fix now · **Later** (final sweep): not taken by UI batch A; low impact (the toast is dismissable and short-lived) |
| F02-8 | Queue "Remove" next to the trash icon is ambiguous (03, 05) | UI writer | M | S | Label "Remove from queue" (the aria-label already says it) | Fix now · **Fixed (UI batch A)**: "Remove from queue" |
| F02-9 | Empty state has no first action (01) | PO, New tester | M | S | Add "New here? Get sample files and open TC-014" with the button inline | Fix now · **Fixed (UI batch A)**: empty Home offers "Try the sample" |
| F02-10 | Get sample files shows a path only (19) | New tester | M | S | Add an **Open folder** button next to the message, or open the file picker in that folder | Fix now · **Later** (final sweep): not taken by UI batch A; needs a command that opens the samples folder. The empty Home's "Try the sample" covers the first-run path |
| F02-11 | Delete error has no next step (10) | UI writer, IT admin | M | S | Append "Close any app using the folder, then try again." | Fix now · **Fixed (UI batch A)**: next step appended to the trash error; codes shown as text |
| F02-12 | Quick-run row repeats the date (16) | UI writer | L | S | Hide the date in meta when the title already has it, or show "6 steps · 6 screenshots" | Later |
| F02-13 | Every return to Home re-runs the pre-check and replays every run log on disk | Eng (perf) | M | M | Cache the recent list; skip the pre-check on Home return; list newest folders first and stop at 10 | Later (Trash moves now run outside the engine lock) |
| F02-14 | PRD SCR-01 drop target, recent files and Resume banner (Export as is, Discard) are not built | PO | M | M | Decide: build or remove from the PRD | Owner decision · **Closed**: PRD SCR-01 now describes what is built; drop target, recent files and the Resume banner are Later (PO, 19 Dec) |
| F02-15 | No step/screenshot counts on rows | Senior tester, QA lead | L | S | Add "5 steps · 12 screenshots" to the meta line (data is already in `RecentRun`) | Later |
| F02-16 | Token expiry date is ISO while rows use "17 Dec 2026" (07) | UI writer | L | S | Format with the same time style as runs | Later |
| F02-17 | No UI tests for Resume after a crash, delete-while-busy and the 11th run | QA | M | S | Add specs using `crashedRun`, `busy` and a 12-run scenario | Fix now · **Fixed (UI batch A)** in part: busy row, 11th run (Show all) and delete specs in `batch-a-home-import-api.spec.js`; Resume after a crash is covered by `f12-resume.spec.js` (F12 batch); Cancel during a delete is covered by the "can't be cancelled once started" specs in the same batch-A file |

## Metrics

| Measure | Value |
| --- | --- |
| Time to Home (median of 5, mock, Chrome) | 28 ms empty · 28 ms with 2 runs · 28 ms with 10 runs + notices |
| Calls at start-up | `app_state` 1, `settings_get` 1, `plugin:event\|listen` 3 (+ `jira_queue` 1 when Jira is on) |
| Calls for one delete | `run_delete` 1 (returns the new list) |
| Calls Review → Home | `go_home` 1, `app_state` 1, `settings_get` 2, `run_resume` 1 (on opening Review) |
| Tab stops to the first row's trash button | 8 (Run the pre-check, Settings, Open test cases, Get sample files, Start quick run, Review, Verify files, Delete) |
| Delete dialog focus | opens on Cancel; Esc returns to the trash button |
| Backend cost per `app_state` (code read) | full pre-check + replay of every run log on disk, then keep 10 |
| Media | 27 screenshots (about 2.0 MB); home-main.mp4 163 KB (14 s), home-main.gif 1.79 MB; home-delete-error.mp4 98 KB, .gif 1.41 MB |

## Docs impact

When each Fix-now item is fixed, change these docs:

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F02-1 | §7 "Delete a run": add "A run that is uploading can't be deleted until the upload ends." | Data lifecycle row "Delete one run": add the busy rule | Fixed: delete refused while uploading | `run_delete` errors: add the busy text | Add delete-while-busy case (F3 / E14) | – |
| F02-2 | §7 "Delete a run": new dialog text naming the report folder | "Delete one run" row: state that the report folder moves too | Changed: delete dialog wording | – | Update the dialog-text assertion | – |
| F02-3 | – | – | Fixed: a failed delete no longer leaves a run without its reports | `run_delete` error text names the folder left behind | Add a "second Trash move fails" backend case | – |
| F02-5 | §3 screenshot `guide/images/home.png` if the layout changes | SCR-01 layout note | Changed: notices under Recent runs | – | Update notice-position checks (section K notices spec) | – |
| F02-6 | Retake `guide/images/home.png` | – | Changed: aligned row actions | – | – | – |
| F02-7 | – | – | Changed: toast position | – | – | – |
| F02-8 | §9 "The Not uploaded queue": "Remove from queue" | J2 queue wording | Changed: label | – | Update the locator for Remove | – |
| F02-9 | §3 "Your first run": mention the empty-state hint | Screen states table, Home "Empty" cell | Added: empty-state sample hint | – | Add an empty-state case | – |
| F02-10 | §3 "Get sample files": Open folder button | – | Added: Open folder | New command if a folder-open is needed (`samples_open` result shape) | Add a case | – |
| F02-11 | §7 "Delete a run": what to do if it fails | Error table | Changed: delete error text | `run_delete` error text | Update the error assertion | – |
| F02-17 | – | – | – | – | Add rows: Resume after crash, delete while busy, 11th run | – |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, mock UI on a private port (Chrome through Playwright; script `scratchpad/review/f02p2.js`), plus a read of `ui/app.js` (`renderHome`, `openDeleteRun`, the `del-run-ok` handler), `crates/testmate-desktop/src/session.rs` (`delete_run`, `list_runs`, `Busy`), `commands/run.rs` `run_delete`, `commands/mod.rs` `app_state`, the `trash` 5.4.2 crate source and PRD SCR-01, the "Delete one run" row and EC-11.06. Pass 2 is the final pass (owner, 19 Dec).

Explored beyond pass 1: Cancel and Esc while a delete is still running (slow and failing Trash move), a busy row, Tamil, Arabic (RTL) and emoji titles, 200% zoom, the accessibility tree, Tab inside the delete dialog, a double click on **Move to Trash**, forced colours with reduced motion, and the Windows dialog and toast text.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F02-1 | Confirmed | `delete_run` (`testmate-qa-evidence/crates/testmate-desktop/src/session.rs:978`) checks only the open run, never `self.busy`. The probe deleted a row marked `busy` (trash enabled, row gone). The mock marks only the open run busy (`ui-tests/tests/mock-backend.js:331`), so a UI test needs a mock change too |
| F02-2 | Confirmed | Dialog text is `<name> · <date> · N steps, N screenshots, N reports. It moves to the Trash…` (`ui/app.js` `openDeleteRun`); "0 reports" comes from `report_version` 0. PRD line 701 says the output folder goes "after a confirm", which the dialog never names |
| F02-3 | Confirmed | Code comment: "Export folder first: if it fails, the run stays in the list". The second-move failure is not handled: the error returns after the export folder is already in the Trash. The proposal (live folder first) is right: a leftover export folder is still valid, verifiable evidence |
| F02-4 | Confirmed | `app_state` and `run_delete` both `truncate(10)`. The list is sorted by start time, so a run started long ago but exported today can also drop off |
| F02-5 | Overrated (M → L) | In 07, with 4 notices at 920×720, the first row is still above the fold. The notices need action, so showing them first is reasonable. A one-line collapse is enough |
| F02-6 | Confirmed, and wider | Misalignment confirmed. At 200% zoom the actions never wrap, so the title column shrinks to about 180 px and wraps word by word (pass2-05). Merged with P2-3 below |
| F02-7 | Confirmed | 09: the toast covers the right half of Settings for 3 s |
| F02-8 | Confirmed | The aria-label already says "Remove <name> from the upload queue"; the visible label is "Remove" |
| F02-9 | Confirmed | `renderHome` empty state is one `li` with text only |
| F02-10 | Confirmed (capture 19) | – |
| F02-11 | Confirmed | `del-run-error` shows `String(e)` raw |
| F02-12 | Confirmed | – |
| F02-13 | Confirmed, and wider | `app_state` runs `required_ready` and `list_runs` replays every log while holding the engine lock. `delete_run` also holds the engine lock across both Trash moves (see P2-2) |
| F02-14 | Confirmed | PRD line 351 (SCR-01) |
| F02-15 | Confirmed | `RecentRun` already carries `steps` and `screenshots` |
| F02-16 | Confirmed (capture 07) | – |
| F02-17 | Confirmed | No spec covers these. The busy case needs the mock to allow a busy non-open row |

**Counts:** 15 confirmed (2 of them wider than pass 1 said), 1 overrated (F02-5), 0 wrong. Pass 1's note on 11 is mostly right; one exception: Retry now on a queued bug sets `run` from Home without `go_home`, so the "open run" disable path can show there.

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F02-P2-1 | **Cancel during a running delete looks like a cancel but isn't.** After **Move to Trash**, Cancel and a click on the backdrop stay active. Clicking Cancel closes the dialog, the delete carries on, and the toast then says "Run moved to Trash" (pass2-02). If the Trash move fails, the error is written into the hidden dialog and the tester sees nothing (pass2-10). Esc is ignored while the delete runs, so the two exits behave differently | QA, Eng, UI | H | S | While `run_delete` runs: disable Cancel and the backdrop close, set `aria-busy`, label the button "Moving to Trash…". Close only on the result. On error, keep the dialog open with the message | Fix now · **Fixed (UI batch A)**: "Moving to Trash…", Cancel/backdrop/Esc wait, error stays in the dialog |
| F02-P2-2 | **macOS Trash goes through Finder (AppleScript).** `trash::delete` defaults to `DeleteMethod::Finder` (an `osascript` call to Finder). On first use macOS asks "Testmate wants to control Finder". If the tester says no, every delete and every E3 export trash move fails. The app has no Apple Events usage text, and the engine lock is held while the prompt is open, so other commands wait. Two Finder calls per delete add about 0.5–1 s each. Not verifiable in the mock: check on a real Mac | Eng, IT admin | M | S | Use `trash::TrashContext` with `DeleteMethod::NsFileManager` (no Automation permission, faster; "Put Back" may be missing, but the item is still in the Trash). Do the Trash moves outside the engine lock | Fix now · **Fixed** (verify on a real Mac) |
| F02-P2-3 | **No reflow at 200% zoom / narrow windows.** Row actions stay on one line and squeeze the title column to about 180 px; titles and meta wrap word by word (pass2-05). WCAG 1.4.10 | UI (a11y) | M | S | Below about 560 px of content width, wrap the actions onto their own line under the title. Do it together with F02-6's actions grid | Fix now · **Fixed (UI batch A)**: actions wrap under the title at ≤600 px / 200% zoom |
| F02-P2-4 | **Mixed-direction text in the delete dialog.** An Arabic title is not isolated, so the date's "19" jumps in front of the title: "19 ‏تسجيل… Dec 2026" (pass2-04). The row titles are fine (`dir=auto`) | UI writer | L | S | Put the name in a `<bdi>` (or a span with `dir=auto`) in `openDeleteRun` | Fix now · **Fixed (UI batch A)**: name and date in `<bdi>` |
| F02-P2-5 | **Windows wording.** On Windows the dialog reads "It moves to the Trash (Recycle Bin on Windows)" and the toast says "Run moved to Trash" (pass2-08) | UI writer, Windows user | L | S | Use the platform: "Recycle Bin" on Windows and "Trash" on macOS, in the dialog, the toast and the error | Fix now · backend done (`trashName`, error text); UI batch · **Fixed (UI batch A)**: dialog, button, toast and errors use `trashName` |
| F02-P2-6 | **A run whose log can't be read disappears silently.** `list_runs` skips a folder whose `run.jsonl` is missing or fails to replay (`.ok()?`), with no hint, even though `open` can repair damaged lines. This breaks the "no silent data loss" basic | QA, Eng | M | M | Show it as "Damaged run · Open folder" (or count it: "1 run could not be read") instead of hiding it | Later · Skipped (Later) |
| F02-P2-7 | **Deleting a queued run drops its pending upload without saying so.** `run_delete` calls `jira.forget(run_id)`, but the dialog says nothing about the "Not uploaded" item | PO, QA lead | L | S | When `jira.state === 'queued'`, add "Its upload to QA-1399 is cancelled." to the dialog | Later · **Fixed** (backend refuses: `queued:` "Cancel the upload first…") |
| F02-P2-8 | The Recent runs `<ul>` has no accessible name (the `h-recent` heading isn't linked). Focus after a delete goes to the page title, not the next row | UI (a11y) | L | S | `aria-labelledby="h-recent"`; after a delete, focus the next row's trash button (or the previous one) | Later · **Fixed (UI batch A)**: list named by its heading; focus moves to the next row after a delete |

Checked and fine: a double click on **Move to Trash** sends one `run_delete`. The backdrop blocks a second click on a trash button. Tab stays inside the dialog (Cancel ↔ Move to Trash). Forced colours keep every button outlined and every chip has text (pass2-07). Emoji with ZWJ and Tamil titles render and wrap correctly (pass2-03). `run_dir` refuses anything that is not a UUID, so a run ID can't escape the runs folder. Each run exports to its own folder (`_2`, `_3` on a clash), and the manifest check stops a delete from trashing another run's reports. Windows Trash uses `RecycleItem`, which never deletes permanently on a network share (trash 5.4.2).

### Updated top 5

1. F02-1: delete refused while uploading (backend busy check plus a disabled trash button)
2. F02-P2-1: no Cancel while a delete runs; never swallow the error
3. F02-2: the dialog names the report folder; no zero counts
4. F02-3: trash the live folder first; on a second failure, name what is left
5. F02-P2-2: NsFileManager Trash on macOS, outside the engine lock

### Docs impact (new Fix-now items)

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F02-P2-1 | §7 "Delete a run": "Once you click Move to Trash it can't be cancelled; if it fails, the reason shows in the dialog." | Screen states: delete dialog "Deleting" state | Fixed: Cancel during a delete no longer hides the result | – | Add: Cancel/backdrop disabled while deleting; error visible after a slow failure | – |
| F02-P2-2 | §7: drop any "Testmate wants to control Finder" mention; troubleshooting note if the Trash fails | Data lifecycle: macOS Trash method | Fixed: deleting no longer needs Finder control on macOS | – | Real-Mac manual check: first delete shows no Automation prompt | – |
| F02-P2-3 | Retake `guide/images/home.png` if row layout changes | SCR-01 layout note (reflow at 200%) | Changed: Recent runs rows wrap at narrow widths | – | Add a 460 px / 200% zoom layout check | – |
| F02-P2-4 | – | – | Fixed: right-to-left titles in the delete dialog | – | Add an RTL title case | – |
| F02-P2-5 | §7: "Recycle Bin" on Windows | – | Changed: Windows says Recycle Bin | – | Assert the platform word on Mac and Windows (force platform) | – |

### Final ranked Fix-now list (for the fixers)

| Rank | ID | Fix | Files |
| --- | --- | --- | --- |
| 1 | F02-1 | Busy check in `delete_run` (K-R3 busy text); disable the trash button on a busy row with the Verify tooltip | `session.rs`, `ui/app.js`, mock + spec |
| 2 | F02-P2-1 | Lock the delete dialog while `run_delete` runs; show errors in it | `ui/app.js` |
| 3 | F02-3 | Trash the live folder, then the export; on failure name the folder left | `session.rs` + backend test with a failing second trasher |
| 4 | F02-2 | Dialog copy names the report folder; drop zero counts | `ui/app.js` |
| 5 | F02-P2-2 | `TrashContext` with NsFileManager on macOS; Trash moves outside the engine lock | `session.rs` (trasher), verify on a real Mac |
| 6 | F02-11 | Next step after a failed delete | `ui/app.js` |
| 7 | F02-6 + F02-P2-3 | Actions grid that aligns and wraps at narrow widths / 200% zoom | `ui/app.js`, CSS |
| 8 | F02-17 | Specs: Resume after a crash, delete while busy, the 11th run, Cancel during a delete | `ui-tests/` |
| 9 | F02-9, F02-10 | Empty-state sample hint; Open folder after Get sample files | `ui/app.js`, maybe a command |
| 10 | F02-8, F02-P2-5, F02-P2-4, F02-7 | "Remove from queue"; Recycle Bin wording; `<bdi>` name; toast position | `ui/app.js`, CSS |
| 11 | F02-5 (now L) | Collapse notices into one line | `ui/app.js` |

New screenshots: [pass2-02 Cancel still deletes](F02/pass2-02-cancel-during-delete-still-deletes.png), [pass2-10 failure hidden after Cancel](F02/pass2-10-cancel-then-delete-fails-silently.png), [pass2-03 Tamil/Arabic/emoji](F02/pass2-03-tamil-arabic-emoji.png), [pass2-04 RTL in dialog](F02/pass2-04-arabic-delete-dialog.png), [pass2-05 200% zoom](F02/pass2-05-zoom200.png), [pass2-07 forced colours](F02/pass2-07-forced-colors.png), [pass2-08 Windows dialog](F02/pass2-08-win-delete-dialog.png).

### Fix status (backend batch, 19 Dec 2026)

| ID | Status | Where |
| --- | --- | --- |
| F02-1 | Fixed (backend): `busy:` refusal for an upload, export or bug create in flight; the run's busy guard is held during the move | `session.rs` `prepare_delete`, ★ tests in `session/tests.rs` (F02 block) |
| F02-3 | Fixed: live folder first; `trash:` (nothing deleted) or `partial:` (names the folder that still holds the reports) | `session.rs` `DeletePlan::run`, 2 ★ tests with an injected failure |
| F02-P2-2 | Fixed: macOS uses `TrashContext` + `DeleteMethod::NsFileManager` (trash 5.4.2, MIT); Trash moves run outside the engine lock. Real-Mac check still open | `session.rs` `os_trash`, `commands/run.rs` `run_delete` |
| F02-P2-7 | Fixed: refused with `queued:` "Cancel the upload first…" | `commands/run.rs` |
| F02-2, F02-P2-5 | Backend data done (`RecentRun.exportFolder`, `reportFiles`; `AppState.trashName`); dialog copy in the UI batch | `session.rs`, `commands/mod.rs` |
| F02-P2-6 | Skipped (Later) | – |

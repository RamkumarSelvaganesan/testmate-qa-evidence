# F13 review: Review screen (edit, remove/restore images, add or delete steps, continue testing)

**Feature:** PRD SCR-04 Review, M6 overall result, D7 (EC-7.01, 7.03, 7.04, 7.05), spec `docs/dev/spec-bar-and-review-edit.md` sections B (name and status edits), E (Continue testing, Add a step here), F2 (delete step) and E6 (Remove, Undo, Removed (N), Restore). Covers: per-step name and status edits with the inline Fail / Blocked / Skipped form, the audit lines ("Edited in review", "Changed in review: …"), image Remove with Undo and Restore, step delete and restore, Add a step here, Continue testing, "Changed since the last export", the busy (uploading) state and the overall result banner. The privacy check (F17) and Export (F14) have their own reviews. The Log / Link bug dialogs are in F19.
**Reviewed:** 19 Dec 2026. Mock UI (`ui-tests/tests/mock-backend.js`) in Chrome through Playwright at 1000 × 760. Thumbnails were replaced with a Demo Store picture through an invoke wrapper. I also read the code:
- UI: `ui/app.js` (`showReview`, `renderReview`, `stepCard`, `statusForm`, `stepTextForm`, `deleteConfirm`, `renderRemoved`, `restore`, `addSlot`, `ensureActive`), `ui/index.html`.
- Backend: `crates/testmate-desktop/src/commands/review.rs`, `session.rs` (`edit_step`, `correct_status`, `add_step_after`, `reopen`, `delete_step`, `remove_image`, `restore_*`).
- Core: `crates/testmate-core/src/run.rs` (`correct_status`, `restore_evidence`, `removed`), `report.rs` (`review_notes`).

Demo data only. Capture script: scratchpad `review/f13.js` (port 4513, `ONLY=shots|metrics|videos|probe`).

**Why it matters:** Review is the last look before the report leaves the tester's hands. Here a tester fixes a wrong status, drops a screenshot that shows the wrong thing, or adds a missed step. Everything done here must be easy, and must leave an honest trail that a lead or auditor can trust.

## Video

![Review: rename step 1, change step 2 from Fail to Pass, remove Fig 1.1 and Undo, then add a step after step 3 and land on the capture bar](F13/F13-review-edit.gif)

[Watch the full video (MP4)](F13/F13-review-edit.mp4) · Delete, restore, export, edit after export: [delete step 2 and restore it, export, then change step 4 to Skipped (MP4)](F13/F13-review-delete-export.mp4) ([GIF](F13/F13-review-delete-export.gif))

<video controls width="800" src="F13/F13-review-edit.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Review after Finish: Failed banner, 5 cards, Not run step 5 not highlighted (light / dark, full page) | [01-review-ended-light](F13/01-review-ended-light.png), [01-…-dark](F13/01-review-ended-dark.png) |
| Status menu (listbox) open; Not run disabled | [02-status-menu-light](F13/02-status-menu-light.png), [02-…-dark](F13/02-status-menu-dark.png) |
| Pass → Fail: inline "Actual result (required)" form | [03-fail-form-light](F13/03-fail-form-light.png), [03-…-dark](F13/03-fail-form-dark.png) |
| Name edit open | [04-name-edit-light](F13/04-name-edit-light.png) |
| Empty name: error | [05-name-empty-error-light](F13/05-name-empty-error-light.png) |
| Long name saved, "Edited in review" + "Name edited in review." | [06-name-long-saved-light](F13/06-name-long-saved-light.png) |
| Fail → Pass: audit line, old actual result gone | [07-fail-to-pass-audit-light](F13/07-fail-to-pass-audit-light.png) |
| Save as Fail with an empty box: error, focus left on the button | [08-fail-empty-error-light](F13/08-fail-empty-error-light.png) |
| Blocked form (category + actual) | [09-blocked-form-light](F13/09-blocked-form-light.png) |
| Remove Fig 2.1: page jumps to Removed (1), Undo toast | [10-remove-toast-light](F13/10-remove-toast-light.png), [10-…-dark](F13/10-remove-toast-dark.png) |
| After Remove, scrolled up: the next image is now "Fig 2.1" | [11-after-remove-top-light](F13/11-after-remove-top-light.png) |
| Jira on: header wraps, bug line, Log / Link bug per Fail and Blocked step | [12-jira-bug-buttons-light](F13/12-jira-bug-buttons-light.png) |
| Delete a step with screenshots and a bug: inline confirm | [13-delete-confirm-light](F13/13-delete-confirm-light.png) |
| Removed (2) with Restore, Undo toast | [14-removed-list-light](F13/14-removed-list-light.png) |
| Last step: trash disabled, reason only in a tooltip; overall now Passed | [15-last-step-light](F13/15-last-step-light.png) |
| Add a step here: form, empty error | [16-add-step-form-light](F13/16-add-step-form-light.png), [17-add-step-empty-light](F13/17-add-step-empty-light.png) |
| Add and capture lands on the bar on the new step | [18-add-step-bar-light](F13/18-add-step-bar-light.png) |
| Reopened run, Review so far: ← Back to run, "Reopened at …" | [19-reopened-active-light](F13/19-reopened-active-light.png) |
| Export pre-prompts (owned by F14) | [20a-export-no-screenshot-light](F13/20a-export-no-screenshot-light.png), [20b-export-notrun-confirm-light](F13/20b-export-notrun-confirm-light.png) |
| Edited after export: "Changed since the last export", Export again | [21-changed-since-export-light](F13/21-changed-since-export-light.png) |
| Uploading (busy): edit allowed to start, then refused; message twice | [22-busy-light](F13/22-busy-light.png) |
| Review so far, Windows | [23-review-so-far-windows-light](F13/23-review-so-far-windows-light.png) |
| Quick run Review | [24-quick-run-review-light](F13/24-quick-run-review-light.png) |
| Keyboard focus on Remove; status listbox active option (dark) | [25-focus-remove-dark](F13/25-focus-remove-dark.png), [26-focus-listbox-dark](F13/26-focus-listbox-dark.png) |
| 200 % zoom (500 × 380) | [27-zoom-200-light](F13/27-zoom-200-light.png) |
| Fail → Skipped with Tamil + emoji reason: the long Arabic/English actual result is dropped | [28-skip-after-fail-light](F13/28-skip-after-fail-light.png) |
| Thumbnail file missing: broken image and a generic "No such image." | [29-thumb-missing-light](F13/29-thumb-missing-light.png) |
| Continue testing when every step has a result: bar on an unnamed step 6 | [30-continue-all-done-bar-light](F13/30-continue-all-done-bar-light.png) |
| Back in Review: the unnamed Not run step 6 stays | [31-empty-step-after-continue-light](F13/31-empty-step-after-continue-light.png) |

## Persona findings

### Product owner (PM, team lead)
- **Works:**
  - Every correction a tester needs is on one screen: rename, re-status, remove and restore, delete and restore, add a step, reopen.
  - Undo for 8 s plus Restore "for as long as the run exists" means nothing in Review is lost by accident.
  - "Changed since the last export" plus **Export again** makes report versions obvious (21).
  - Continue testing removes the "start a new run" dead end.
- **Problems:**
  - **Audit integrity.** A Fail can become Pass with no reason, and the old actual result disappears from the card and the report (07, 28). Only "Changed in review: Fail → Pass" remains. Deleting the failed step turns the overall result to Passed (15). EC-7.03 forbids an override to Passed while a Fail exists, but these two paths get the same effect without a reason.
  - EC-7.03 (override the overall result with a reason, v0.9 P0) is not built.
  - SCR-04 promises more than is built: a full-size viewer, reorder with Alt+Up/Down, thumbnails per attempt, and Add image from file.
  - Continue testing on a finished run adds an unnamed step that stays as Not run if the tester comes straight back (30, 31). The next export then asks about "1 step Not run".
- **Ideas:**
  - Ask for a reason when a step moves away from Fail or Blocked, and print "was Fail: <old actual>" in the step history.
  - Add a status summary at the top ("3 Pass · 1 Fail · 1 Blocked · 1 Not run") that jumps to the problem steps.

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - Clean card per step, with clear status chips and a listbox that has the selected tick and Not run disabled (02).
  - "Save as Fail / Blocked / Skipped" labels, and the inline form keeps the tester in context (03, 09).
  - Focus rings are visible in dark (25, 26). Esc on a name edit puts the old name back and returns focus to the pencil.
- **Problems:**
  - **Remove jumps the page to the bottom** (scrollY 0 → 788): focus goes to the newest Restore in Removed (10). The tester loses their place in a long run, and the step they just changed is off screen.
  - Not run steps look like any other step (01). EC-7.04 / EC-5.02 say "highlighted". A Pass step whose last image was removed only shows "No images for this step."
  - Thumbnails (160 × 100) cannot be opened, so the tester judges a screenshot from a stamp-sized picture.
  - Error states: an empty name (05) or an empty Fail (08) shows the text, but the field gets no `aria-invalid` and no `aria-describedby` to the error. After the Fail error, focus stays on Save.
  - The last-step trash is `disabled`, and its reason "A run needs at least one step" is only a `title` (15): keyboard and screen-reader users never hear it.
  - With Jira on, the header wraps at 1000 px and **Export report** drops to a second row (12). At 200 % zoom the three buttons stack beside the title (27).
  - The edit and delete icons move left or right with the width of the status chip (Pass / Fail / Blocked, 01). The trash sits 8 px from the pencil with the same look, which invites misclicks.
  - "Log bugs straight to Jira: set up Jira in Settings." repeats on every Fail and Blocked card (01): a promo, not help.
  - A missing thumbnail shows a broken-image icon whose alt text overflows the box, plus a page-level "No such image." with no file named (29). The PRD wants the missing file named.
  - While uploading, every control looks live; the busy text shows twice (22).
  - Dark theme: **Export report** is the accent with white text (3.08:1, the known global issue).
- **Ideas:**
  - Keep focus in the card after Remove, on the next image's Remove or the thumbnails list, and announce "Fig 2.1 removed. Undo in Removed below."
  - Give Not run cards a warn edge and the hint "Not run: set a status, or Continue testing to capture it."

### Engineer (frontend, backend, performance, security)
- **Works:**
  - One backend rule set: `review_set_status` uses the same `check_result` as the bar, and Not run is refused.
  - Every mutation is one event appended to the log (`commit`), and Restore is an event too. The audit is append-only by design.
  - The backend refuses an image restore while its step is deleted (`StepIsDeleted`), and the Removed list hides those images.
  - Thumbnails lazy-load through one IntersectionObserver and a cache: 9 of 297 thumbnails load on a 99-step run.
  - All text goes in through `textContent` (`el()`), and the inputs use `dir="auto"`.
- **Problems:**
  - `run_reopen` (`session.rs` `reopen`) adds an empty-text step when nothing is Not run. A case run's bar has no name field for it (`toBar` only focuses the Quick-run input), so the step stays unnamed (30, 31).
  - `correct_status` replaces `actual` / `reason`. The report's `review_notes` prints only the from → to labels, so the earlier actual result is in the event log but in no human-readable output.
  - Every edit re-renders the whole list (`renderReview` → `replaceChildren` on all cards). It is fine at 100 steps (name edit opens in 15 ms, Remove click to render 69 ms), but the focus jump in Remove comes from this design.
  - There is no client-side empty check for Fail or Blocked: every empty Save is an IPC round trip. The name form does check.
  - Busy is not reflected in the controls. The backend refuses (`ensure_not_busy`) after the tester has typed.
  - Mock drift: the mock's Removed label for an image is "Fig 2.1", but the backend's is "Step 2 image · 14:31:05".
  - The Removed label for a step freezes its number at delete time ("Step 4: Pay…" stays after step 2 is restored, 14).
- **Performance:** open Review 14 ms (5 steps) / 23 ms (99 steps, 3,211 nodes); status menu open < 1 ms; Remove = 1 `evidence_remove` (plus lazy thumbnails coming into view after the jump). No action needed now; patch one card instead of the whole list only if runs grow past about 300 steps.

### QA (functional, exploratory, basics checklist)
- **Works:**
  - Empty name and empty add are refused.
  - Esc cancels both forms; double-clicking Remove removes one image (`act()` guard).
  - Delete asks only when the step has images or bugs, and lists both ("…its 2 screenshots and its bug QA-123 … The bugs stay in Jira.", 13).
  - Restoring a step puts it back in place.
  - The banner follows every change. "Reopened at …" shows after Continue testing.
- **Basics checklist:**
  - *No silent data loss*: fails twice. The old actual result is dropped when the status changes (07, 28), and the unnamed step 6 is silent junk (31).
  - *Confirm destructive*: OK. Delete step confirms, and Remove has Undo and Restore.
  - *Undo*: OK.
  - *Empty state*: "No steps captured." exists. Removed hides when empty.
  - *Error for every failure*: thumbnail failure is generic (29); busy shows twice (22).
  - *Limits*: name and actual result use the shared counters (2,000 / 5,000).
  - *Keyboard*: works, but Remove sends focus to the page bottom, and the last-step reason is unreachable.
  - *Restart*: restore works after reopen (event log), per the backend tests.
- **Gaps in tests:** no UI test asserts focus or scroll after Remove; none covers Continue testing on an all-done run, Fail → Pass history text, or the busy state for name or status edits.

### Real users
- **New tester, day one:** "I clicked a screenshot to check it and nothing happened." "Where did my page go?" after Remove (10).
- **Senior tester:** wants to jump straight to Fail, Blocked and Not run steps, a reorder for a step captured in the wrong order, and no Jira promo on every failed card.
- **QA lead:** needs to see that a Fail became a Pass, and why. Today the report says only "Changed in review: Fail → Pass, 14:40 IST" (07).
- **Auditor:** "Deleting the failed step makes the run Passed" (15) undermines the "honest trail" promise unless the cover says so. Wants the original actual result kept.
- **Developer reading the report:** loses the original failure text when someone re-marks a step.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F13-1 | Continue testing on a run with no Not run step adds an unnamed empty step. It stays as Not run if the tester returns to Review, and export then warns about it (30, 31) | QA, PO, new tester | H | S | Drop an empty, unnamed step with no images when the tester leaves the bar (Review so far, Finish, Stop). Or, in a case run, open the bar with a "Name this step" field, like Add a step here | Fix now |
| F13-2 | A Fail or Blocked step can become Pass or Skipped with no reason, and the old actual result is dropped from card and report. Deleting the failed step turns the overall result to Passed (07, 15, 28) | Auditor, QA lead, PO | H | M | Ask for a reason when leaving Fail or Blocked. Keep "was Fail: <actual>" in the step history and report. Put "Overall changed in review: Failed → Passed" on the cover | Owner decision |
| F13-3 | No full-size viewer: thumbnails can't be opened, so Remove is decided blind (01) | New tester, senior tester, UI | H | M | Click or Enter on a thumbnail opens a viewer with ← → between images, Esc to close and Remove inside. Needs a full-size image command (thumbnails are capped at 320 px) | Fix now |
| F13-4 | Remove moves focus to Removed at the page bottom; the page jumps 788 px (10) | UI, new tester | M | S | Keep focus in the card (the next image's Remove, else the step's status menu). Announce in `#review-live`. Keep the toast's Undo and Restore | Fix now |
| F13-5 | Not run steps and evidence-less results are not highlighted, and there is no status summary (01) | UI, senior tester, PO | M | S | Warn edge plus hint on Not run cards, and "No screenshot" on result cards with no image. A summary line with counts that jump to the first step of each kind | Fix now |
| F13-6 | Review form errors are not tied to the field (no `aria-invalid` or `aria-describedby`). The empty Fail error leaves focus on Save. No client-side empty check for Fail or Blocked (05, 08) | UI (a11y), Eng | M | S | Same pattern as F10-7: check empty on the client, set `aria-invalid`, describe the field by the error, focus the field | Fix now |
| F13-7 | While uploading, every edit control looks live; the tester types and is then refused; the message shows twice (22) | UI, Eng | M | S | When `run.busy`, disable the pencil, status, Remove, trash and Add buttons with `aria-describedby` to the single busy message | Fix now |
| F13-8 | The last-step trash is `disabled` and its reason is only a tooltip (15) | UI (a11y) | M | S | Use `aria-disabled="true"` (focusable) plus `aria-describedby` to a short hint, or show the hint on focus | Fix now |
| F13-9 | A missing thumbnail shows a broken image with overflowing alt text and a generic "No such image." (29) | UI, QA, IT admin | M | S | A placeholder in the thumbnail box: "Image file missing" plus the file name, and no page-level error | Fix now |
| F13-10 | Header wraps with Jira on at 1000 px: Export report drops below (12). At 200 % zoom the buttons stack (27) | UI | M | S | Right-aligned flex row that wraps as one group with the primary button last. Shorter labels ("Upload"), or move ← Home to the left of the title | Fix now |
| F13-11 | The edit and delete icons shift with the status chip width; the trash sits right next to the pencil (01) | UI | L | S | Fixed-width status column, more gap or a separator before the trash | Fix now |
| F13-12 | The Jira promo "Log bugs straight to Jira…" repeats on every Fail and Blocked card (01) | UI, senior tester | L | S | Show it once, under the banner, only while Fail or Blocked steps exist | Fix now |
| F13-13 | Removed labels: a step keeps its delete-time number after other restores (14). Image rows have no picture. Mock label "Fig 2.1" ≠ backend "Step 2 image · time" | UI, Eng, QA | L | S | Label rows with the step name, and the image row with a 40 px thumbnail. Align the mock with `session.rs` | Fix now |
| F13-14 | EC-7.03 overall result override with a reason (v0.9 P0) is not built | PO, auditor | H | M | Build it now, or move it to v1.0 and mark the PRD | Owner decision |
| F13-15 | SCR-04 items not built: reorder (Alt+Up/Down), thumbnails per attempt, Add image from file or clipboard | PO, senior tester | M | L | Mark them Later in the PRD and add them to the backlog | Later |
| F13-16 | The Undo toast does not pause on hover or focus (8 s) | UI | L | S | Covered by the global toast item from F06; fix it there | Later |
| F13-17 | Full-list re-render on every edit | Eng | L | M | Patch one card; only needed above about 300 steps | Later |

**Top 5 Fix now:** F13-1, F13-3, F13-4, F13-5, F13-6.
**Owner decisions:** F13-2 (reason and history when a step leaves Fail/Blocked, and how deleting a failed step shows), F13-14 (EC-7.03 override now or v1.0).

## Metrics

| Measure | 5 steps | 99 steps × 3 images |
| --- | --- | --- |
| Open Review (click to visible) | 14 ms | 23 ms |
| DOM nodes in Review | 165 | 3,211 |
| Thumbnails loaded on open (lazy) | 5 of 5 | 9 of 297 |
| Status menu open | 0.7 ms | 0.9 ms |
| Name edit open (full re-render) | 1.6 ms | 15.3 ms |
| Remove: click to Removed shown | 38 ms | 69 ms |
| IPC per Remove | 1 `evidence_remove` | 1 `evidence_remove` (+9 lazy thumbnails after the jump) |
| Scroll after Remove | 0 → 788 px | – |
| Tab stops from the title to the first Remove | 7 (← Home, Continue, Export, pencil, trash, status, Remove) | – |

Videos:
- `F13-review-edit`: 14.9 s, MP4 241 KB, GIF 1.66 MB.
- `F13-review-delete-export`: 14.8 s, MP4 309 KB, GIF 1.86 MB (7 fps, 96 colours).

## Docs impact

When each Fix-now item is fixed, change these docs:

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F13-1 | §6 "Continue testing": say what happens when every step already has a result (name the new step / an empty step is dropped) | Spec E / SCR-04: empty reopened step rule | Fixed: Continue testing no longer leaves an unnamed Not run step | `run_reopen`: document the empty-step behaviour (or the drop on leave) | Case: all-done run → Continue → back to Review → no step 6 | – |
| F13-3 | §6: new "View a screenshot" subsection (click, ← →, Esc); retake `guide/images/review.png` | SCR-04 viewer: mark built | Added: full-size screenshot viewer in Review | New command (e.g. `evidence_image`) with size limits | Cases: open, arrows, Esc returns focus, Remove inside | – |
| F13-4 | §6 "Remove and restore screenshots": "You stay where you were; Restore is listed under Removed." | E6 / K-R3 UX 6 focus rule updated | Changed: Remove keeps your place in Review | – | Case: focus and scrollY after Remove | – |
| F13-5 | §6: describe the Not run highlight and the summary line; retake `review.png` | EC-7.04 / EC-5.02: mark built; Review checklist row | Added: Not run steps highlighted, status summary | – | Cases: Not run card class, summary counts, jump links | – |
| F13-6 | – | Basics: error tied to field (a11y) | Changed: clearer Review form errors | – | Case: empty Fail → focus textarea, `aria-invalid` | – |
| F13-7 | §6: "While a run uploads, editing is paused." | E14 busy: controls disabled | Changed: Review edit buttons pause during upload | – | Case: `busy` scenario → controls disabled, one message | – |
| F13-8 | §6 "Delete a step": keep the sentence; no change | – | Fixed: last-step delete reason readable by keyboard and screen readers | – | Case: last-step trash focusable with description | – |
| F13-9 | §12 Troubleshooting: "A screenshot shows Image file missing" | Review states table: "Missing image file named": mark built | Fixed: missing screenshot files are named in Review | `evidence_thumb` error carries the file name | Case: thumb rejects → placeholder with file name | – |
| F13-10 | Retake `review.png` if the header changes | – | Fixed: Review header no longer wraps with Jira on | – | Visual check at 1000 px with Jira on and at 200 % zoom | – |
| F13-11 | Retake `review.png` | – | Changed: steadier step card icons | – | – | – |
| F13-12 | §6 / §9: the Jira hint shows once in Review | – | Changed: Jira setup hint shown once in Review | – | Update any spec asserting the per-card `.jira-off` hint | – |
| F13-13 | §6 "Remove and restore": Removed rows show the step name and a small picture | – | Changed: clearer Removed list | – | Mock: image label matches backend; case for the label after restores | – |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass. Mock UI on port 4519 in Chrome through Playwright (`scratchpad/review/p2f13.js`, `p2f13b.js`). I also read the Rust review paths: `testmate-core/src/run.rs` (`correct_status`, the `StatusCorrected` / `StepTextSet` / `StepDeleted` handlers, `first_export_result`), `report.rs` (`review_notes`, `deleted_steps`), `testmate-desktop/src/session.rs` (`correct_status`, `reopen`, `finish`, `export` naming, `thumbnail_of`, the Removed labels) and the PDF and DOCX cover writers. I tried: Pass on a step that is already Pass, Not run → Pass, re-saving a Fail, deleting the Fail and Blocked steps, long Tamil, Arabic RTL and emoji names, 500 × 380 (200 % zoom), the accessibility tree, forced colours and reduced motion, Esc and Tab in the status form, a double submit, Windows labels, and Continue testing on an all-done run followed by Finish.

**PO decisions already made (not re-opened):** a reason is required when a Fail or Blocked step becomes Pass or Skipped; the old actual result stays in the step history and the report; deleting a failed step is allowed but recorded in the report history; the cover says "Overall result changed in Review: Failed → Passed"; EC-7.03 override with a reason is built now; a full-size viewer is built. So F13-2 and F13-14 are now **Fix now**.

Note: other agents are changing `run.rs` / `report.rs` right now. The F09 fix added `StatusChange.source` and `was` ("Changed during run … (was: …)"). The Review path still writes `was: None` (`run.rs`, `StatusCorrected` handler).

### Pass 2 screenshots

| State | File |
| --- | --- |
| Status menu on a Pass step, with Pass already ticked | [pass2-pass-on-pass-menu](F13/pass2-pass-on-pass-menu.png) |
| After choosing the Pass it already had: "Edited in review" appears with no change | [pass2-pass-on-pass-edited-tag](F13/pass2-pass-on-pass-edited-tag.png) |
| Not run → Pass in Review: no screenshot, no reason, only "Changed in review: Not run → Pass" | [pass2-notrun-to-pass-no-evidence](F13/pass2-notrun-to-pass-no-evidence.png) |
| Two steps deleted: Removed rows show the step numbers from delete time ("Step 3" was step 4) | [pass2-deleted-two-steps](F13/pass2-deleted-two-steps.png) |
| Tamil + emoji (3× long) and Arabic RTL names: they wrap and keep direction | [pass2-nonlatin-names](F13/pass2-nonlatin-names.png) |
| 500 × 380 (200 % zoom): no horizontal scroll | [pass2-zoom200-nonlatin](F13/pass2-zoom200-nonlatin.png) |

### Verification of pass 1

| ID | Verdict | Evidence / correction |
| --- | --- | --- |
| F13-1 | **Confirmed, partly fixed since pass 1** | The bar now has a "Name this step" field for an unnamed planned step (`app.js` `renderBar`, `editable = run.quick \|\| !s.text`), and focus goes to it. But `session.rs` `reopen` still adds an empty step, and `finish` drops empty steps only in a Quick run (`if run.header.quick`). So Continue → Finish with no capture still leaves "6." as Not run (probe: overall Incomplete). Keep it Fix now: drop the empty step on Finish/Stop/Review in case runs too |
| F13-2 | Confirmed; **wrong in one detail** | The cover does say "Step "…" deleted at 14:45." (`report.rs` `deleted_steps`, printed in `pdf.rs` and `docx.rs`), so a delete is not silent. It does not say the step was a Fail, what failed, or how many images went with it, although `DeletedStep.step` and `.images` hold this. Now Fix now (PO) |
| F13-3 | Confirmed | `evidence_thumb` is capped at 320 px (`session.rs` `thumbnail_of`). Images have no tab stop and no click handler |
| F13-4 | Confirmed | `renderReview('#removed-list li:last-child .btn')` in the Remove handler |
| F13-5 | Confirmed | No class or hint on Not run cards (01, pass2-nonlatin-names step 5) |
| F13-6 | Confirmed; **slightly overrated** | `cardError()` already has `role="alert"`, so the message is announced. Still missing: `aria-invalid`, `aria-describedby`, and focus on the field after a server-side error (`busyTry` only re-enables the button) |
| F13-7 | Confirmed (code) | Not re-run. `showReview` + `renderReview` both write `BUSY_TEXT`; controls are never disabled |
| F13-8 | Confirmed | `trashButton` sets `disabled` + `title` (`dom.js`) |
| F13-9 | **Partly wrong** | "No such image." is the **mock** text. The real backend returns `StorageError::Io` = "<full path>: No such file or directory (os error 2)" through `showError`. So it does name the file, but as a raw OS error with the user's home path, at page level, once per missing thumbnail. The broken-image box is real. Fix stays the same |
| F13-10 | Confirmed (from 12, 27) | Not re-run with Jira on |
| F13-11 | Confirmed | Visible in 01 and in pass2-nonlatin-names (icon x moves with chip width) |
| F13-12 | Confirmed | Accessibility tree: the Jira hint paragraph is read on every Fail and Blocked card |
| F13-13 | Confirmed | Probe: after deleting steps 2 and then 4, the rows read "Step 2: …" and "Step 3: …"; the second was step 4. Real label for an empty step is `"Step 6: "` (trailing colon, `session.rs` RemovedView) |
| F13-14 | Confirmed (not built) | Now Fix now (PO). Details in P2-6 |
| F13-15 | Confirmed | – |
| F13-16 | Confirmed | Toast is `role="status"`; no hover pause |
| F13-17 | Confirmed | – |

**Counts:** 15 confirmed (1 partly fixed since), 1 partly wrong (F13-9), 1 detail wrong (F13-2), 1 overrated (F13-6), 2 re-tagged from Owner decision to Fix now by the PO (F13-2, F13-14).

### New findings (pass 1 missed these)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **Choosing the status a step already has still writes a correction.** `chooseStatus` sends `review_set_status` for Pass even when the step is Pass. The core never checks `from == to`, so the real app logs "Changed in review: Pass → Pass, 14:40" in the report and sets "Changed since the last export". Re-saving a Fail with the actual result edited gives "Fail → Fail" and drops the old text. The mock hides this (it skips the change line but still sets "Edited in review", pass2-pass-on-pass-edited-tag) | QA, auditor, Eng | H | S | UI: choosing the current Pass closes the menu and does nothing. Core `correct_status`: refuse or no-op when status and text are unchanged. A same-status text edit is logged as "Actual result edited in review (was: …)". Align the mock. Core test: Pass → Pass gives no event | Fix now |
| P2-2 | **The Review path doesn't fill `was`.** The F09 fix added `StatusChange.was`, but `StatusCorrected` writes `was: None`, and `review_notes` prints `was` only for `ChangeSource::Run`. This is where the PO decision "old actual result stays in history" has to land | Eng, auditor | H | S | In the `StatusCorrected` handler, set `was` from the attempt's `actual` / `reason` (+ category) before overwriting it. Add the reason to the event (new `review_reason` field, `serde(default)` for old logs). Print "Changed in review: Fail → Pass, 14:40 (was: …; reason: …)" for both sources. Show the same line on the card | Fix now (part of F13-2) |
| P2-3 | **A name edit loses the original step text.** In a case run the step text comes from the imported case. After a rename, the report says only "Name edited in review." and the case's wording is gone from every output | Auditor, QA lead | M | S | Keep the first text in `Step` (`original_text`, set on the first `StepTextSet` after the run ended) and print "Name edited in review (was: …)." | Fix now |
| P2-4 | **The re-exported file name contradicts the cover.** The default pattern includes `{result}`, and the stem is fixed at the first export (`session.rs` export, `last_export.stem`). Export a Failed run, correct it to Passed, export again: you get `…_Failed_…_v2.pdf` with PASSED on the cover | QA lead, auditor | M | S | Keep the stable stem (EC-7.05 links), and add a line under the new cover note: "File name shows the result at the first export (Failed)." Or let the user pick in Settings later | Owner decision (recommend the cover line) |
| P2-5 | **Not run → Pass in Review needs no reason and no evidence.** A step nobody ran becomes Pass with one click; only "Changed in review: Not run → Pass" marks it (pass2-notrun-to-pass-no-evidence). The export warning for results without a screenshot catches only part of this | QA lead, auditor | M | S | Apply the same reason rule as Fail → Pass when the step had no attempt. The card and report say "Marked in review, not run on the bar" | Fix now (with F13-2) |
| P2-6 | **Design notes for the override (EC-7.03) and the cover note.** The core has no "overall at end" value: `first_export_result` is the first export's result, not the result at Finish. A run can end, reopen and end again | Eng | M | M | Store `overall_at_end` when `RunFinished` / `RunStopped` is first applied, and compare with the current overall for "Overall result changed in Review: A → B". Store the override as an event (`OverallOverridden {result, reason}`). Re-check it whenever a step status changes or a step is deleted or restored: an override to Passed is dropped, with a notice, as soon as a Fail exists again. Print the reason on the cover in PDF and DOCX | Fix now (implementation of F13-14) |
| P2-7 | **The overall banner is not announced.** `#review-banner` has no `role` / `aria-live`. When a correction or a delete flips Failed → Passed, a screen-reader user isn't told; only `review-live` speaks for Remove | UI (a11y) | M | S | After a change that moves the overall result, write "Overall result now Passed" to `#review-live` (not a live banner, to avoid a read on every render) | Fix now |
| P2-8 | **The viewer must not send full-size images as base64 through IPC.** Reports keep full screen-size images (owner rule). A 5K PNG as a data URL is ~10–20 MB of IPC per image, plus decoding on the main thread | Eng (perf) | M | M | Add `evidence_preview {evidenceId, maxPx: 1600}` (cached JPEG/PNG), or serve via the asset protocol scoped to the run's `images/` folder. Preload only the next image | Fix now (part of F13-3) |
| P2-9 | **The deleted-step line can read `Step ""`** for an unnamed step (a reopened empty step, see F13-1), and it never says the status | Auditor | L | S | Use the report fallback "Step N" and the status: "Step 2 "Add to cart" (Fail: Coupon refused…, 2 screenshots) deleted at 14:45." | Fix now (with F13-2) |
| P2-10 | No `@media (forced-colors: active)` rules. Chips and banners carry their text, so meaning survives, but the selected listbox option and the card edges depend on background colour | UI (a11y) | L | S | Add `forced-color-adjust` / `outline` for `.option[aria-selected]`, `.banner`, `.chip` | Later |

Checked with no problem found: Arabic and Tamil names keep direction and wrap inside the card. 500 × 380 has no horizontal scroll. Esc in the Skipped form keeps the draft and returns focus to the status menu; reopening brings the draft back. Tab order in the form is textarea → Cancel → Save. A double submit sends one `review_set_status`. Reduced motion is covered by the global rule. Review has no platform-specific labels, so Windows and Mac show the same text. Step delete is announced through the `role="status"` toast.

### Updated top 5 (Fix now)

1. **F13-2 + P2-2 + P2-5 + P2-9:** reason when leaving Fail/Blocked (and Not run → Pass), `was` kept and printed for Review changes, and deleted-step lines with status, actual result and image count.
2. **P2-1:** no correction event when nothing changed (Pass → Pass, Fail → Fail).
3. **F13-14 + P2-6:** overall override with a reason, plus "Overall result changed in Review: A → B" on the cover, based on a stored `overall_at_end`.
4. **F13-3 + P2-8:** full-size viewer with a preview command (not raw base64).
5. **F13-1:** drop the empty reopened step in case runs on Finish, Stop or Review.

### Docs impact for the new Fix-now items

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan |
| --- | --- | --- | --- | --- | --- |
| P2-1 | – | Basics: "a correction that changes nothing is not logged" | Fixed: picking the same status no longer adds a "Changed in review" line | `review_set_status`: no-op when unchanged | Core + UI: Pass → Pass writes no event; Fail text edit → "Actual result edited" |
| P2-2 / P2-5 | §6 "Change a status": a reason is asked when a Fail, Blocked or Not run step becomes Pass/Skipped; the old result stays in history | SCR-04 / spec B: reason rule, `was` in history | Changed: Review corrections keep the earlier result and the reason | `review_set_status`: new `reviewReason`; view `changes[].was`, `changes[].reason` | Cases: Fail → Pass without a reason refused; report prints was + reason |
| P2-3 | §6 "Rename a step": the report keeps the original wording | Spec B: original text kept | Changed: renamed steps keep their original wording in the report | view `originalText` | Case: rename → report "was: …" |
| P2-6 | §6: new "Override the overall result" subsection | EC-7.03: mark built; define `overall_at_end` | Added: overall result override with a reason; cover notes a change made in Review | new `run_override {result, reason}`; view `overrideReason`, `overallAtEnd` | Cases: override to Passed refused with a Fail; override dropped when a Fail returns; cover line |
| P2-7 | – | Basics: overall change announced | Changed: screen readers hear the new overall result | – | Case: `#review-live` text after Fail → Pass |
| P2-8 | (with F13-3) | (with F13-3) | (with F13-3) | `evidence_preview {evidenceId, maxPx}` | Perf: open viewer on a 5K image < 300 ms |
| P2-9 | – | Report cover: deleted-step line format | Changed: deleted steps show their result on the cover | – | Report unit test: deleted Fail step line |

### Final ranked Fix-now list (for the fixers)

| Rank | IDs | One-line fix |
| --- | --- | --- |
| 1 | F13-2, P2-2, P2-5, P2-9 | Reason required when leaving Fail/Blocked/Not run for Pass/Skipped; fill and print `was` + reason for Review changes; deleted-step cover line with status, actual result and image count |
| 2 | P2-1 | No event when the status and text are unchanged; same-status text edit logged as "Actual result edited (was: …)"; fix the mock |
| 3 | F13-14, P2-6 | `overall_at_end` + "Overall result changed in Review" cover line; `OverallOverridden` event with reason, re-checked on every status change |
| 4 | F13-3, P2-8 | Full-size viewer (click/Enter, ← →, Esc, Remove inside) using a capped preview command |
| 5 | F13-1 | Drop the empty reopened step in case runs on Finish/Stop/leaving the bar |
| 6 | F13-4, P2-7 | Keep focus in the card after Remove; announce overall result changes in `#review-live` |
| 7 | F13-5 | Not run highlight and status summary line |
| 8 | P2-3 | Keep and print the original step text after a rename |
| 9 | F13-6, F13-8 | `aria-invalid` + `aria-describedby` + focus the field; focusable last-step trash with a visible hint |
| 10 | F13-7 | Disable edit controls while busy; one busy message |
| 11 | F13-9 | Missing-file placeholder in the thumbnail box with the file name only (no raw OS error) |
| 12 | F13-10, F13-11, F13-12, F13-13 | Header wrap, fixed icon column, one Jira hint, Removed labels with the step name and a thumbnail |

Owner decision left: **P2-4** (file name keeps the first export's result; recommended: a cover line that explains it).

## Backend fix status (19 Dec 2026)

| ID | Status | Notes |
| --- | --- | --- |
| F13-1 | Fixed (backend) | Finish drops the empty step that Continue testing added in a case run. It goes to Removed. |
| F13-2 / P2-2 / P2-5 | Fixed (backend) | Fail, Blocked or Not run → Pass or Skipped needs `reviewReason` (a Skipped reason counts). The change keeps `was` and `reason`, and the report prints both. The reason field is for the UI batch. |
| F13-3 / P2-8 | Fixed (backend) | `evidence_preview {evidenceId, maxPx?}` returns raw bytes, capped at 2560 px by default. The viewer is for the UI batch. |
| F13-14 / P2-6 | Fixed (backend) | `run_override` (EC-7.03) and the cover lines "Overall result changed in Review: A → B." and the override line. The RunView override fields are listed in ipc-contract. |
| P2-1 | Fixed (backend) | The same status and text is a no-op (`markUnchanged`). |
| P2-3 | Fixed (backend) | `StepView.originalText`. The report prints "Name edited in review (was: …)." |
| P2-4 | Fixed (backend) | The PO chose the result at each export: the file name carries the current result. |
| P2-9 | Fixed (backend) | Deleted line: `Step N "name" (Fail: …, 1 screenshot) deleted at …`. |
| F13-4 to F13-13, P2-7 | UI batch | — |

## Screen batch B fix status: UI (19 Dec 2026)

| ID | Status | Notes |
| --- | --- | --- |
| F13-2 / P2-5 | Fixed | Fail, Blocked or Not run → Pass opens "Why is step N Pass now?" (required, sent as `reviewReason`). |
| P2-1 | Fixed | Choosing the current status sends nothing. |
| P2-2 / P2-3 | Fixed | Card lines "Changed in review: A → B, time (was: …; reason: …)." and "Name edited in review (was: …)." |
| F13-3 | Fixed | Full-size viewer from `evidence_preview` (Blob URL): ← →, Esc, Remove inside; focus returns to the last viewed thumbnail. |
| F13-4 | Fixed | Focus stays in the card after Remove; `#review-live` says it. |
| F13-5 | Fixed | Not run highlight, "No screenshot" tag and the reason line with counts. |
| F13-6 | Fixed | Form errors set `aria-invalid` + `aria-describedby` and focus the field. |
| F13-7 | Fixed | While busy, edit controls are disabled and described by the busy note; they come back when it ends. |
| F13-8 | Fixed | Last-step trash: `aria-disabled`, focusable, with the visible reason. |
| F13-9 | Fixed | Missing thumbnail: "Image file missing" placeholder. |
| F13-10 / F13-11 | Fixed | Header actions wrap; fixed-width status column so the icons line up. |
| F13-12 | Fixed by F19-6 | One "Set up Jira" note per Review (Jira batch). |
| F13-13 | **Fixed** (final sweep) | A deleted step's Removed row is its name (`session::removed_step_label`: "Step: <name>", "Step with no name"), so it never shows a stale delete-time number; an image row keeps "Step N image · time" with N computed now, and shows a 40 px thumbnail (`evidence_thumb`, cached, in `renderRemoved`). Mock labels match `session.rs`. Tests: Rust `removed_labels_stay_true_across_deletes_and_restores`; Playwright ★ `section-k-review.spec.js` "F13-13 Removed rows". |
| F13-14 / P2-6 / P2-7 | Fixed (UI part) | "Change overall result…" with a required reason (`run_override`), "Use the step result again", "Overall result changed in Review: A → B", and the change announced. |

Tests: `batch-b-screens.spec.js` "F13 Review" (★), `bar-review-edit.spec.js`, `k-fixes3.spec.js`. Guide: `guide/images/review.png`, `guide/videos/F13-review-edit.*`.

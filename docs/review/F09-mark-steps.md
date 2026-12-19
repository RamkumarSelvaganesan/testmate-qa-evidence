# F09 Mark steps (Pass / Fail / Blocked / Skip): feature review

**Feature:** PRD M6 "Step and overall result" (AC-M06.1–3, N1) and D5 edge cases EC-5.01–5.13. This covers:
- the four bar buttons and the Result menu letter keys;
- the setting "Move to the next step after Pass or Fail";
- step navigation (‹ ›);
- the overall result;
- Undo.

The Fail panel's contents are reviewed in F10 and bug logging in F19. Here they are covered only as far as how you reach them.

**Reviewed:** 19 Dec 2026, pass 1, on the mock UI (`ui-tests/tests/mock-backend.js`) in Chrome through Playwright on port 4499. The backend code was also read: `testmate-core/src/run.rs` (`set_status`, `check_result`, `finish`, `StatusSet` apply), `result.rs` (`overall_result`) and `testmate-desktop/src/session.rs` (`navigate`).

## Summary

Marking steps is the action a tester repeats most: 5 to 50 times per run. Each mark ends up on the report as the step's verdict. So a mark must be fast, must be visibly confirmed, and must be easy to take back.

**What works:**
- One click marks Pass and moves to the next step.
- Fail, Blocked and Skip each ask for what the PRD requires. The backend checks this again (`check_result`).
- Blocked stays on the step and Skip moves on, as the hint says.
- The overall result follows the 5-rule order (Failed > Blocked > Incomplete > Passed).
- The Result menu marks steps without the mouse.

**The gaps are all basics:**
- A mark cannot be undone. U answers "Nothing to undo".
- A stray Pass silently replaces a Fail and its actual result.
- Two quick clicks mark two steps.
- After a move, nothing confirms what was marked, either on screen or to a screen reader.

![Marking steps: Capture, Pass (moves on), Fail with an actual result, Blocked with a reason (stays), Next, Skip with a reason (moves on), Finish, then the overall result in Review](F09/F09-mark-steps.gif)

[Watch the full video (MP4)](F09/F09-mark-steps.mp4)

<video controls width="800" src="F09/F09-mark-steps.mp4"></video>

The second clip uses only the keyboard, in the Result menu:
1. P marks Pass twice.
2. ← goes back.
3. B opens Blocked, and the reason is saved.
4. After the save, the Result menu is gone, so the hotkey is pressed again before N and Esc.

[F09-result-keys.mp4](F09/F09-result-keys.mp4) · ![Result menu keys](F09/F09-result-keys.gif)

<video controls width="800" src="F09/F09-result-keys.mp4"></video>

## Screenshots

The bar has one dark look in both themes, so its light and dark shots differ only around it.

| State | File |
| --- | --- |
| Step 1/5, Not run chip, all four result buttons on | [01 light](F09/01-step1-not-run-light.png) · [dark](F09/01-step1-not-run-dark.png) |
| Pass with the setting on: now on step 2/5 with a Not run chip; nothing says step 1 passed | [02 light](F09/02-after-pass-moved-light.png) · [dark](F09/02-after-pass-moved-dark.png) |
| ‹ back on step 1: Pass chip | [03 light](F09/03-back-pass-chip-light.png) · [dark](F09/03-back-pass-chip-dark.png) |
| Save as Blocked: stays on the step with the Blocked chip | [04 light](F09/04-blocked-stays-light.png) · [dark](F09/04-blocked-stays-dark.png) |
| How the panel is reached: Fail, Blocked (reason list) and Skip. The contents are F10's | [05](F09/05-reach-fail-panel-light.png) · [06](F09/06-reach-blocked-panel-light.png) · [07](F09/07-reach-skip-panel-light.png) |
| Save as Skipped: always moves on | [08](F09/08-skip-moves-on-light.png) |
| Setting off: Pass stays and the chip turns Pass | [09 light](F09/09-advance-off-pass-stays-light.png) · [dark](F09/09-advance-off-pass-stays-dark.png) |
| Settings → Capture: the setting with "Blocked stays on the step. Skip always moves on." | [10](F09/10-setting-advance-light.png) |
| Fail saved with the setting off: Fail chip | [11 light](F09/11-fail-chip-light.png) · [dark](F09/11-fail-chip-dark.png) |
| The Skipped chip looks the same as Not run | [12 dark](F09/12-skipped-chip-dark.png) · [23](F09/23-all-skipped-bar-light.png) |
| Pass on the last step 5/5: stays; nothing points to Finish | [13](F09/13-last-step-pass-light.png) |
| Result menu, Mac and Windows: same letter keys, no platform difference | [14 mac](F09/14-result-menu-mac-light.png) · [14 win](F09/14-result-menu-win-light.png) |
| P in the Result menu: step 1 Pass, now on 2/5, with no confirmation | [15](F09/15-result-menu-after-p-light.png) |
| U right after P: "Nothing to undo", because Undo only removes screenshots | [16](F09/16-undo-nothing-light.png) |
| A stray Pass on a Fail step: the Fail and its actual result are replaced, with no confirm and no undo | [17](F09/17-pass-over-fail-light.png) |
| Two clicks on Pass 100 ms apart: steps 1 and 2 both Pass, now on 3/5 | [18](F09/18-double-click-pass-light.png) |
| Pass on step 1 when step 2 is already Pass: lands on the done step 2, not on 3 | [19](F09/19-advance-into-marked-light.png) |
| Keyboard focus ring on Pass | [20 light](F09/20-focus-pass-light.png) · [dark](F09/20-focus-pass-dark.png) |
| Quick run: Pass moves to an empty "Step 2" slot, and the result buttons are off until Capture or ＋ Step | [21](F09/21-quick-run-pass-light.png) |
| Review after Finish: overall Failed; one of each status; the Not run step is not highlighted; no "why" | [22 light](F09/22-review-overall-light.png) · [dark](F09/22-review-overall-dark.png) |
| All 5 steps Skipped → overall Incomplete (rule 4) | [24](F09/24-all-skipped-incomplete-light.png) |
| Blocked chip: the category and reason are not shown anywhere in the bar | [25](F09/25-blocked-chip-no-reason-light.png) |
| ⋯ → Stop confirm "Steps not done stay Not run." (Finish mid-run has no such confirm) | [26](F09/26-stop-confirm-light.png) |
| After Stop: Incomplete, steps 2–5 Not run | [27](F09/27-stopped-review-light.png) |

## Persona findings

### Product owner (PM, team lead)
- **Works:**
  - M6 is built as specified: 5 statuses, the required inputs, and the overall-result rule (`result.rs`, tested for all 5^5 combinations).
  - The advance setting is on by default, which is right for linear manual cases.
  - Blocked staying on the step lets the tester retry once the environment is back.
- **Problems:**
  - Undo exists for screenshots but not for the action testers repeat most ([16](F09/16-undo-nothing-light.png)). That breaks the basics invariant "undo where possible".
  - EC-5.01 (a setting to require at least one image per step) is not built. Pass with 0 images is silent, while Fail and Blocked get the "No screenshot yet" nudge.
  - EC-5.02 says "Review highlights" Not run steps. It does not ([22](F09/22-review-overall-light.png)).
  - **Finish ✓** before the last step silently becomes Stop, with no confirm (main video, at the end). **⋯ → Stop** asks first ([26](F09/26-stop-confirm-light.png)). This relates to the F04-8 decision.
- **Value ideas:**
  - When every step has a status, say so and offer Finish ([13](F09/13-last-step-pass-light.png)).
  - Show a running tally in the bar (✓3 ✕1 ■1), so a lead watching a shared screen sees the state.

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - The buttons pair an icon with a word (✓ Pass, ✕ Fail, ■ Blocked, ↷ Skip).
  - Focus rings are clear ([20](F09/20-focus-pass-light.png)).
  - The setting's hint explains the asymmetric rule in one line ([10](F09/10-setting-advance-light.png)).
  - Chip contrast passes AA: Pass 4.78:1, Fail 5.59:1, Blocked 5.87:1 and Not run 6.97:1 in the bar.
- **Problems:**
  - No feedback when a mark moves the bar on. The new step shows "Not run", so the tester's eye sees the opposite of what they just did ([02](F09/02-after-pass-moved-light.png), [15](F09/15-result-menu-after-p-light.png)).
  - The status chip and the step title are not live regions, and the progress bar is `aria-hidden`. A screen-reader user hears nothing after Pass, which goes against PRD "status changes are announced through a live region".
  - The Skipped and Not run chips share the grey `skip` style and have no icon ([12](F09/12-skipped-chip-dark.png), [23](F09/23-all-skipped-bar-light.png)). The PRD asks for icon + word + colour.
  - The Blocked category and the Fail actual result are invisible in the bar ([25](F09/25-blocked-chip-no-reason-light.png)).
- **UX writing:**
  - The Result-menu line says "U Undo". Users will expect it to undo the last mark, not the last screenshot.
  - The guide's Result menu table says "Undo the last screenshot", but the bar's line does not.

### Engineer (frontend, backend, performance, security)
- **Works:**
  - `act()` disables the button while a call runs, so a true double-click event pair is absorbed.
  - The backend validates each status (`check_result`) and refuses Not run by hand.
  - Event-sourced: every `StatusSet` is in `events.jsonl`, so nothing is lost on disk even when the UI overwrites.
- **Problems:**
  - Once the first call finishes (a few ms), the button is on again. On a ~100 ms double-click the second click marks the **next** step ([18](F09/18-double-click-pass-light.png)). This holds at 80, 150 and 250 ms gaps. The P key and the Pass hotkey behave the same way.
  - `advance()` goes to `cursor + 1` even when that step is already marked ([19](F09/19-advance-into-marked-light.png)).
  - Pass costs 2 IPC calls (`run_set_status` then `run_go`). Each one is a log append (an F_FULLFSYNC of about 3.5 ms on macOS, see the perf notes) and builds a full `RunView` (2.3 KB for 5 steps, growing with steps). One call with `advance: true` would halve that.
  - `StatusSet` on Pass clears `actual` but keeps the step's bugs. A Fail step with QA-123 re-marked Pass reports "Pass" with a bug (F19 territory, noted here).
  - After a panel opened from the Result menu is saved, the bar keeps keyboard focus on `#bar-title`. The Result menu is off and `bar_release_focus` is not called, so keystrokes no longer reach the app under test (shown in the second clip).
- **Security:** nothing new. Statuses carry no secrets, and actual and reason are length-limited by E8.

### QA (functional, exploratory, basics checklist)
- **Passes:**
  - AC-M06.1 required inputs (via the panel); AC-M06.2 rule (Failed, Incomplete for all Skipped, Incomplete after Stop);
  - EC-5.02 status stays Not run on ›;
  - EC-5.04 Blocked category list;
  - EC-5.05 back and re-mark;
  - EC-5.08 Skip moves on;
  - EC-5.13 Stop leaves Not run;
  - the setting off: Pass and Fail stay;
  - Windows and Mac: the same keys, no differences.
- **Basics checklist failures:**
  - **Undo:** none for a status.
  - **Silent data loss:** Pass over Fail drops the actual result ([17](F09/17-pass-over-fail-light.png): `status pass, actual ""`).
  - **Duplicate action:** a fast double-click marks two steps.
  - **Confirm destructive actions:** Finish mid-run has no confirm, while Stop has one.
  - **Screen-reader access:** no announcement.
- **Gaps in the tests:**
  - No test for: double-click, Pass over Fail, advance into an already-marked step, the last-step state, focus after a Result-menu panel save.
  - The test plan has no "Mark steps" basics rows.

### Real users
- **New tester (day one):** clicks Pass and sees "Not run". Did it work? They click ‹ to check ([02](F09/02-after-pass-moved-light.png)).
- **Senior tester:**
  - marks fast with the keyboard. A double tap on P marks two steps, and there is no way back except ‹ and re-marking. A step that was Not run can never go back to Not run in the bar.
  - After saving Blocked from the Result menu, their next keystrokes go to the bar instead of the app.
- **QA lead:** a wrong Pass on a failed step hides a defect from the report and from Jira. This is the costliest error this product can make.
- **Developer reading the report:** depends on the actual result of a Fail. A stray Pass erases it from the report; only the raw event log keeps it.
- **Auditor:** the report shows the final status only. A Fail→Pass change during the run leaves no trace in the report, unlike Review edits, which print "Changed in review: A → B".

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F09-1 | No undo for a mark. U says "Nothing to undo". After a move, nothing confirms what was marked ([02](F09/02-after-pass-moved-light.png), [15](F09/15-result-menu-after-p-light.png), [16](F09/16-undo-nothing-light.png)) | PO, UI, senior tester, QA lead | H | M | After any mark from the bar or keys, show the toast "✓ Step 1 Pass" with **Undo** for 5 s. Undo restores the previous status, actual, category and reason, and the cursor. Backend: a `run_undo_status {stepId}` that appends a `StatusReverted` event, because Not run can't be set by hand. The U key and Undo hotkey undo the newest of the last capture or the last mark. | Fix now |
| F09-2 | A second click or key press within about 250 ms marks the next step too ([18](F09/18-double-click-pass-light.png)) | Eng, QA, senior tester | H | S | After a mark that moved the cursor, ignore result actions (buttons, P/F/B/K, hotkeys) for 400 ms. Also ignore `click` events with `detail > 1`. | Fix now |
| F09-3 | A stray Pass silently replaces a Fail or Blocked and drops its actual result ([17](F09/17-pass-over-fail-light.png)); the bugs stay on a Pass step | QA lead, dev reader, auditor | H | S | Pass on a step that is Fail or Blocked with an actual result: an inline bar confirm, "Step 1 is Fail. Mark Pass? The actual result is kept in the log." (Pass / Keep Fail). Together with F09-1's Undo. | Fix now |
| F09-4 | No screen-reader announcement of the mark or the new step (no live region on the chip or the title) | A11y, UI | M | S | An sr-only `role=status` in the bar: "Step 1 Pass. Step 2 of 5: Open a product and add it to the cart." Fill it from the same place as the F09-1 toast. | Fix now |
| F09-5 | After saving the panel opened from the Result menu, the Result menu is gone and focus stays in the bar. Keys stop reaching the app under test (second clip) | Senior tester, a11y | M | S | Remember that the panel came from the Result menu. On Save or Cancel, re-enter Result menu mode, or call `bar_release_focus`, as Esc does. | Fix now |
| F09-6 | Last step marked, or all steps marked: nothing points to Finish ([13](F09/13-last-step-pass-light.png)) | New tester, PO | M | S | When no step is Not run, show "All 5 steps marked." in the keys-hint line, move focus to **Finish ✓**, and announce it. | Fix now |
| F09-7 | Finish ✓ before the last step silently stops the run with Not run steps. ⋯ Stop confirms ([26](F09/26-stop-confirm-light.png)) | QA, PO | M | S | When any step is Not run, Finish shows the Stop confirm row: "2 steps not run. Finish anyway?" Align with the F04-8 decision (captured but unmarked). | Fix now |
| F09-8 | The Skipped and Not run chips look the same, and chips have no icon ([12](F09/12-skipped-chip-dark.png)) | UI, a11y | L | S | Chips get the button glyphs (✓ ✕ ■ ↷, ○ for Not run), and Skipped gets its own outline style | Fix now |
| F09-9 | Advance lands on an already-marked step ([19](F09/19-advance-into-marked-light.png)) | Senior tester | L | S | Move to the next **Not run** step after the cursor. If there is none, stay (and F09-6 applies). | Fix now |
| F09-10 | Review: Not run steps are not highlighted (EC-5.02), and the overall result gives no reason or counts ([22](F09/22-review-overall-light.png)) | PO, dev reader, auditor | M | S | Under "Overall result: Failed", add "Step 2 failed · 1 Pass · 1 Fail · 1 Blocked · 1 Skipped · 1 Not run". Not run cards get an accent left border. | Fix now |
| F09-11 | Pass costs 2 IPC calls, 2 log appends (fsync) and 2 full views | Eng (perf) | L | S | `run_set_status {…, advance: true}` commits StatusSet and Navigated together and returns one view | Later |
| F09-12 | The Blocked reason or Fail actual result is not visible in the bar ([25](F09/25-blocked-chip-no-reason-light.png)) | UI, senior tester | L | S | Give the chip a `title` and add it to **More**: "Blocked · Environment down: Payment sandbox returns 503…" | Later |
| F09-13 | The Pass, Fail, Blocked or Skip hotkey while the panel is open is ignored silently | QA | L | S | A short toast: "Save or cancel the panel first." | Later |
| F09-14 | A Fail→Pass change during the run leaves no trace in the report, unlike Review's "Changed in review: A → B" | Auditor | M | M | Owner: list in-run status changes the same way, or only Fail/Blocked→Pass changes | Owner decision |
| F09-15 | EC-5.01 setting "require at least one image per step" is not built; Pass with 0 images is silent | PO, auditor | M | M | Owner: build the setting (off by default; Pass then shows the no-screenshot nudge), or drop EC-5.01 from v0.9 | Owner decision |

## Docs impact (when each Fix-now item lands)

| ID | Docs to change |
| --- | --- |
| F09-1 | USER-GUIDE §5 table ("What happens next": the toast with Undo) and a new short "Undo a mark" paragraph. §4 Result menu table, U row ("Undo the last screenshot or mark"). PRD M6 (new AC: undo of the last mark) and the Result menu sentence on U in the Hotkeys rules (line about "U (Undo)"). ipc-contract: new `run_undo_status` and the `StatusReverted` event. test-plan: rows for undo after Pass, Fail and Skip (★ fail on old code). CHANGELOG. Guide clip `F09-result-keys` if U is shown. |
| F09-2 | test-plan: a double-click row and a P P row (★). CHANGELOG. No guide text. |
| F09-3 | USER-GUIDE §5 ("You can … go back with ‹ to change a status": add the confirm when a Fail or Blocked becomes Pass). PRD AC-M06 (new N2: no silent overwrite of a recorded actual result). test-plan row (★). CHANGELOG. |
| F09-4 | PRD accessibility line (bar status announcements: name the live text). test-plan a11y row. CHANGELOG. |
| F09-5 | USER-GUIDE §4 Result menu ("after you save the panel, the Result menu comes back"). test-plan row. CHANGELOG. |
| F09-6 | USER-GUIDE §5 "Finish or stop" (the "All steps marked" hint). test-plan row. CHANGELOG. |
| F09-7 | USER-GUIDE §5 "Finish or stop" (Finish with Not run steps asks first). PRD EC-5.13 behaviour. USER-GUIDE §12 FAQ only if Finish wording changes. test-plan EC-5.13. CHANGELOG. Coordinate with the F04-8 doc changes. |
| F09-8 | PRD accessibility line ("icon + word + colour" is now true for chips). Guide screenshots that show a chip: `guide/images/result-menu.png`, and any Review shot showing Skipped. CHANGELOG. |
| F09-9 | USER-GUIDE §5 table ("moves to the next step not yet marked"). The Settings hint `advance-help` text, if it changes, plus USER-GUIDE §11 Capture. PRD Settings row wording. test-plan row. CHANGELOG. |
| F09-10 | USER-GUIDE §5 "Overall result" (the reason line) and §6 Review (Not run highlight). PRD EC-5.02. Guide Review screenshots (`guide/images/review*.png`). test-plan EC-5.02. CHANGELOG. |

No extension docs are affected.

## Metrics

Mock UI in Chrome (Playwright), 920×680; the bar is shot at 480×130. 3 runs; the times include Playwright round-trips.

| Measure | Result |
| --- | --- |
| Pass → bar shows the next step | 94 / 37 / 40 ms (first run cold) |
| Skip → panel shown | 55 / 57 / 55 ms |
| Save as Skipped → bar on the next step | 43 / 45 / 30 ms |
| Invokes for Pass (advance on) | `run_set_status` 1 + `run_go` 1 |
| Invokes for Fail → Save (advance on) | `run_set_status` 1, `run_go` 1, `window_mode` 2, plus panel open: `api_status` 1, `api_calls` 1, `limits` 1 |
| Invokes for Blocked → Save | `run_set_status` 1, `window_mode` 2 |
| `run_view` payload | 2,342 bytes for 5 steps, 1 image (returned twice per Pass) |
| Backend cost per Pass | 2 log appends, each an F_FULLFSYNC of about 3.5 ms on macOS (perf notes), so about 7 ms per Pass on disk |
| Double-click guard | a true dblclick is absorbed; 2 clicks 80, 150 or 250 ms apart → 2 steps marked |
| Focus after Pass | stays on Pass; nothing announced (no live region) |
| Focus after a Result-menu panel save | `#bar-title`; the Result menu is off; `bar_release_focus` not called |
| Chip contrast (bar) | Pass #1d7a3e/#e7f5ec 4.78:1 ✓ · Fail #b42318/#fde8e6 5.59:1 ✓ · Blocked #8a5100/#fff3df 5.87:1 ✓ · Not run/Skipped #b4bac5/#2a2e37 6.97:1 ✓; the Not run/Skipped chip on the bar #1c1f26 is 1.21:1 (shape only by its border) |
| Media | F09-mark-steps.mp4 113 KB (19.9 s) and .gif 1.0 MB; F09-result-keys.mp4 59 KB (13.6 s) and .gif 617 KB; 36 PNG shots |

Capture script: `/private/tmp/claude-501/s/013641708248/scratchpad/review/f09.js` (`ONLY=shots|metrics|videos`).

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, pass 2 (final), on the mock UI in Chrome through Playwright on port 4512, plus the backend code. The backend findings were proven with a scratch test in a copy of `testmate-core`; the repo was not changed. Probe script: `/private/tmp/claude-501/s/013641708248/scratchpad/review/p2f09.js`. Raw results: `p2f09-out.json` in the same folder.

**What pass 2 tried that pass 1 did not:**
- the accessibility tree before and after Pass;
- Tamil, Arabic (RTL) and very long emoji step text;
- 150% and 200% zoom;
- forced colours (high contrast) with reduced motion;
- P P on the last step;
- a double-click with a 40 ms backend delay;
- the global Pass hotkey fired twice;
- Capture then Pass, then U;
- re-saving Fail to fix a typo;
- Tab inside the Result menu;
- Windows labels;
- all steps marked;
- the backend re-mark path (`run.rs` `StatusSet` apply and `report.rs` attempts).

**The key correction to pass 1:** pass 1 found the Fail→Pass data loss in the mock. The real backend does not lose it. `StatusSet` on a step that already has a result starts a **new attempt** (`testmate-qa-evidence/crates/testmate-core/src/run.rs:643`). So the Fail and its actual result stay as Attempt 1. The report prints them under "Attempts", and Review shows "Attempts: 2". The mock overwrites the step instead (`testmate-qa-evidence/ui-tests/tests/mock-backend.js:692`) and never counts attempts.

The scratch test printed:

```
P2 attempts=2 a1=Fail/Some("Cart stays 0") a2=Pass changes=0
P2 report: Attempt 1 Fail Cart stays 0
P2 report: Attempt 2 Pass As expected.
P2 pass-pass attempts=2          (Pass pressed twice on the same step)
P2 report s2: Attempt 1 Pass As expected. / Attempt 2 Pass As expected.
```

So the real bug is different from pass 1's: every re-mark is labelled as a **retry**, including a typo fix and a double P. This contradicts PRD AC-M06.3, where only Retry step adds an attempt, and EC-5.05, where "status can be changed".

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F09-1 No undo for a mark | **Confirmed** (H) | `undoLast` only clicks a capture toast's button (`testmate-qa-evidence/ui/app.js:994`). Fix trap: `renderBar` calls `hideToast()` whenever the step changes (`testmate-qa-evidence/ui/app.js:662`), so an Undo toast shown before the cursor moves is wiped at once. Show it after the move, or keep an undo stack that does not depend on the toast. A backend undo must also remove the attempt that the mark created (see P2-1). |
| F09-2 Double-click marks two steps | **Confirmed** (H) | Clicks 120 ms apart with a 40 ms backend: steps 1 and 2 both Pass. The global Pass hotkey fired twice 150 ms apart does the same (`hotkeyTwice`). `act()` releases once `run_go` returns. The backend has no guard: `set_status` takes any step id (`testmate-qa-evidence/crates/testmate-desktop/src/session.rs:1962`). On the last step, or with the setting off, the second press creates a phantom Attempt 2 Pass in the real backend (P2-1). |
| F09-3 Pass over Fail loses the actual result | **Wrong as stated / re-rated to M** | Not lost in the real backend: it is kept as Attempt 1 and printed in the report. The loss is a mock artefact. What is true: the change is mislabelled as an attempt (P2-1), and there is no confirmation in the bar. The bug link stays on the Pass step: confirmed, because `bugs` are per step (`testmate-qa-evidence/crates/testmate-core/src/model.rs:173`). With the PO decision (changes are recorded and shown), an inline confirm is no longer needed. Undo (F09-1) plus the change line (P2-1) cover it. |
| F09-4 No screen-reader announcement | **Confirmed** | Accessibility tree after Pass: only "main Step 2/5", with no live region. The chip is plain text. The result buttons have no `aria-pressed`, so on a marked step nothing on the buttons says which result is set. |
| F09-5 Focus stuck after a Result-menu panel save | **Confirmed** (code) | `panel-form` submit runs `mode('bar'); showBar()`. `exitResultMode(false)` ran when F, B or K was pressed, so the Result menu is never re-entered and `bar_release_focus` is never called. |
| F09-6 Nothing points to Finish | **Confirmed** | After 5 Passes, focus stays on Pass and there is no hint ([pass2-10](F09/pass2-10-all-marked-light.png)). |
| F09-7 Finish mid-run stops with no confirm | **Confirmed**, narrower | `finish()` returns `RunStopped` only when the cursor is before the last step **and** the last step is Not run (`testmate-qa-evidence/crates/testmate-core/src/run.rs:426`). If the last step is marked and a middle step is Not run, the run finishes as Incomplete with no prompt. Either way, steps that were not run are left with no question. |
| F09-8 Skipped and Not run chips look the same | **Confirmed** | `STATUS.skipped` and `STATUS.notRun` both use `cls: 'skip'` (`testmate-qa-evidence/ui/dom.js:30`). |
| F09-9 Advance lands on a marked step | **Confirmed** | `advance()` goes to `cursor + 1` (`testmate-qa-evidence/ui/app.js:876`). |
| F09-10 Review: no Not run highlight and no reason | **Confirmed** (code) | `renderReview` prints only `Overall result: X` (`testmate-qa-evidence/ui/app.js:1396`). Cards have no Not run class. |
| F09-11 Two IPC calls per Pass | **Confirmed** | Both `set_status` and `navigate` commit an event. |
| F09-12 Reason not shown in the bar | **Confirmed** | The chip has no `title`. |
| F09-13 Hotkey ignored while the panel is open | **Confirmed** (code) | `barReady()` is false outside the bar (`testmate-qa-evidence/ui/app.js:991`), so the hotkey returns silently. |
| F09-14 No trace in the report | **Wrong** | The report does list the change, but as "Attempt 1 · Fail … / Attempt 2 · Pass". The PO has decided it must read as a change, like Review edits. Merged into P2-1, which is now Fix now. |
| F09-15 EC-5.01 | **Closed** | PO: dropped from v0.9 (Later). |

**Counts:** 11 confirmed; 2 wrong (F09-3 as stated, F09-14); F09-3 re-rated from H to M and F09-7 narrowed; F09-15 closed by the PO decision.

### New findings (pass 1 missed these)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **Every re-mark becomes a new "attempt" in the real backend** (`testmate-qa-evidence/crates/testmate-core/src/run.rs:643`). Each of these adds "Attempts: Attempt 1 …, Attempt 2 …" to the report and "Attempts: 2" to Review, as if the step were retested: Fail→Pass after ‹; re-saving Fail to fix a typo; a second P on the last step or with the setting off. Proven by the scratch test above. | QA lead, auditor, dev reader | H | M | In `apply(StatusSet)`, when the last attempt is finished and no `AttemptStarted` came after it, update that attempt in place and push `StatusChange { at, from, to }` with a source flag (`run` vs `review`) to `step.changes`. Only Retry (`AttemptStarted`) opens a new attempt. Report and Review: "Changed during run: Fail → Pass, 14:32." (PO decision), keeping the earlier actual result in the line ("was: Cart stays 0"). Same status and same text: no event (a no-op). Replay must give the same result for existing logs: add an event version or a new `StatusChanged` kind, and do not change the meaning of old `StatusSet` lines. Tests: Fail→Pass gives 1 attempt and 1 change; Pass Pass gives 1 attempt and 0 changes; Retry then Pass gives 2 attempts. | Fix now |
| P2-2 | **The mock differs from the backend on re-marks** (`testmate-qa-evidence/ui-tests/tests/mock-backend.js:688`): it overwrites the actual result and never counts attempts or changes. So the UI suite cannot see P2-1, and pass 1 drew a wrong conclusion from it. | Eng, QA | M | S | After P2-1, make the mock's `run_set_status` follow the same rule (keep the change history and expose `changes` in the view), and add a UI test that reads Review after Fail→Pass. | Fix now |
| P2-3 | **Capture then Pass hides the screenshot's Undo**. "Saved Fig 1.1 · Undo" disappears on the move, and U then says "Nothing to undo" ([pass2-09](F09/pass2-09-capture-pass-undo-gone-light.png)). Capture then Pass is the most common pair of actions. The screenshot can now only be removed from Review. | Senior tester, new tester | M | S | Part of F09-1: one undo stack ordered by time (last capture, last mark), and U undoes the newest. The toast after Pass shows the mark and "Undo". The capture can still be undone with U within its 5 s window. | Fix now (with F09-1) |
| P2-4 | **Forced colours (Windows High Contrast)**: every bar button and chip loses its border. The chips become bare text, and buttons look like labels ([pass2-06](F09/pass2-06-forced-notrun-light.png), [pass2-07](F09/pass2-07-forced-pass-light.png)). | A11y | L | S | `@media (forced-colors: active) { #bar button, .chip { border: 1px solid ButtonText; } #bar button:disabled { border-color: GrayText; } }` | Fix now |
| P2-5 | **The result buttons do not show the current result**: no pressed state, visually or in ARIA. Back on a Pass step, all four buttons look the same, and the chip is the only cue. | UI, a11y | L | S | Set `aria-pressed="true"` and an inset outline on the button that matches the step's status. Fold into F09-4. | Fix now (with F09-4) |
| P2-6 | At 200% zoom (240×65 CSS px), the step text collapses to "S…" and the buttons show glyphs only. The tester cannot see which step they are marking ([pass2-04](F09/pass2-04-zoom200-light.png)). Tamil, Arabic RTL (`dir=auto` works) and 800-character emoji text truncate cleanly at 100% ([pass2-01](F09/pass2-01-tamil-step-light.png)–[03](F09/pass2-03-emoji-long-step-light.png)). | A11y, low-vision tester | L | M | Let the bar grow to 2 rows when the text would be cut to fewer than 12 characters, or show the step number with the first words on focus | Later |
| P2-7 | The backend accepts `run_set_status` for any step id, with no check that the UI still sees the state the user saw. The UI is the only defence against double-marks and stale views (the 1 s `run_view` poll). | Eng | L | S | Optional `expect: { cursor, status }` on `run_set_status` / `run_go`. If the state does not match, refuse with "The step changed; nothing was marked." | Later |

Checked with no new problem found:
- Windows and Mac show the same Result-menu line, with no per-platform labels.
- Tab in the Result menu moves focus, and P still marks the current step.
- Arabic text renders RTL.
- Reduced motion: the progress bar has no transition.
- Restart: the cursor and statuses are rebuilt from `Navigated` and `StatusSet` on replay. A crash between the two calls of a Pass leaves the step marked but the cursor not moved, which is harmless.

### Updated top 5

1. **P2-1:** re-marks are logged as retries; record them as "Changed during run" (PO decision).
2. **F09-1 + P2-3:** an undo for the last mark and capture, plus a visible confirmation of the mark.
3. **F09-2:** double-click and double-hotkey guard.
4. **F09-4 + P2-5:** live region and pressed state.
5. **F09-5:** focus and Result menu after a panel save.

### Docs impact for the new Fix-now items

| ID | Docs to change |
| --- | --- |
| P2-1 | PRD AC-M06.3 (only Retry adds an attempt) and EC-5.05 (a change is recorded as "Changed during run: A → B"). USER-GUIDE §5 (going back with ‹ to change a status: the report shows the change) and §7 report contents (the change line next to "Changed in review"). ipc-contract: the `changes` entries gain `source: run|review`. test-plan: rows for Fail→Pass, Pass Pass and typo re-save (★ fail on old code). CHANGELOG. |
| P2-2 | test-plan note: the mock follows the change rule. No user docs. |
| P2-3 | Same rows as F09-1 (USER-GUIDE §4 U row: "Undo the last screenshot or mark, the newer one"). |
| P2-4 | PRD accessibility line (forced colours). test-plan a11y row. CHANGELOG. |
| P2-5 | PRD accessibility line (the current result is shown on its button). CHANGELOG. |

### Final ranked Fix-now list (for the fixers)

| Rank | ID | Fix | Where |
| --- | --- | --- | --- |
| 1 | P2-1 | Re-mark updates the attempt in place and records a `StatusChange` with source `run`. Report and Review print "Changed during run: A → B, time (was: actual)". A no-op when nothing changed. Old logs replay the same. | `testmate-qa-evidence/crates/testmate-core/src/run.rs` (apply), `testmate-qa-evidence/crates/testmate-core/src/model.rs` (`StatusChange`), `testmate-qa-evidence/crates/testmate-core/src/report.rs` (`review_notes`), `testmate-qa-evidence/ui/app.js` Review card |
| 2 | F09-1 + P2-3 | An undo stack (last capture, last mark). After the move, a toast "✓ Step 1 Pass · Undo". The backend `run_undo_status` reverts the mark (and its change entry). U undoes the newest. | `testmate-qa-evidence/ui/app.js` (btn-pass handler, `undoLast`, `renderBar` hideToast), backend `testmate-qa-evidence/crates/testmate-desktop/src/session.rs` |
| 3 | F09-2 | Ignore result actions for 400 ms after a mark that moved the cursor (buttons, P/F/B/K, hotkeys), and ignore clicks with `detail > 1` | `testmate-qa-evidence/ui/app.js` |
| 4 | F09-4 + P2-5 | sr-only `role=status` in the bar ("Step 1 Pass. Step 2 of 5: …"), plus `aria-pressed` on the current result's button | `testmate-qa-evidence/ui/index.html`, `testmate-qa-evidence/ui/app.js` `renderBar` |
| 5 | F09-5 | After saving or cancelling a panel opened from the Result menu, re-enter the Result menu (or call `bar_release_focus`) | `testmate-qa-evidence/ui/app.js` panel submit and cancel |
| 6 | F09-7 | Finish with any Not run step shows the confirm row: "N steps not run. Finish anyway?" | `testmate-qa-evidence/ui/app.js` btn-finish |
| 7 | F09-6 | All steps marked: the hint "All 5 steps marked." and focus on Finish ✓ | `testmate-qa-evidence/ui/app.js` |
| 8 | F09-9 | Advance to the next Not run step after the cursor | `testmate-qa-evidence/ui/app.js` `advance()` |
| 9 | F09-10 | Review overall reason and counts, plus a Not run card accent | `testmate-qa-evidence/ui/app.js` `renderReview`, `testmate-qa-evidence/ui/styles.css` |
| 10 | P2-2 | The mock follows P2-1, with a UI test for Fail→Pass in Review | `testmate-qa-evidence/ui-tests/tests/mock-backend.js` |
| 11 | F09-8 | Chip glyphs, and Skipped gets its own outline style | `testmate-qa-evidence/ui/dom.js`, `testmate-qa-evidence/ui/styles.css` |
| 12 | P2-4 | Forced-colours borders for bar buttons and chips | `testmate-qa-evidence/ui/styles.css` |

F09-3's inline confirm is dropped: Undo (rank 2) and the change line (rank 1) replace it. Later: F09-11, F09-12, F09-13, P2-6, P2-7. Closed: F09-14 (merged into P2-1) and F09-15 (PO).

## Backend fix status (19 Dec 2026)

| ID | Status | Notes |
| --- | --- | --- |
| F09-1 / P2-3 | Fixed (backend) | `run_undo_mark` and `RunView.lastMark`. The toast is for the UI batch. |
| F09-2 | Fixed (backend) | The same result again is a no-op (`markUnchanged`). `expectStatus` guards a stale view. |
| F09-3 | Fixed (backend) | A re-mark changes the result in place and keeps the old text in the "Changed during run (was: …)" line. A mismatched `expectStatus` is refused. The confirm is for the UI batch. |
| F09-9 | Fixed (backend) | `run_set_status {advance: true}` goes to the next Not run step, or to the Quick slot. |
| F09-14 / P2-1 | Fixed (backend) | PO decision: the change is made in place as "Changed during run: A → B". Only Retry adds an attempt. New `statusChanged` event. |
| P2-2 | Fixed (mock) | The mock follows the same rule. |
| P2-7 | Fixed (backend) | Done through `expectStatus`. |
| F09-4 to F09-8, F09-10, P2-4, P2-5 | UI batch | — |

## Screen batch B fix status: UI (19 Dec 2026)

| ID | Status | Notes |
| --- | --- | --- |
| F09-1 / P2-3 | Fixed | "✓ Step 1 Pass" toast with Undo (`run_undo_mark`); one undo list for captures and marks, newest first, for the Undo key and U. |
| F09-2 | Fixed | 400 ms guard on Pass after a Pass that moved on (a capture in between resets it); a double-click's second click is ignored. |
| F09-3 | Fixed (by Undo) | The inline confirm was dropped, as decided. |
| F09-4 / P2-5 | Fixed | The mark is announced (polite toast); result buttons carry `aria-pressed`. |
| F09-5 | Fixed | A panel opened from the Result menu returns to the Result menu on Save or Cancel. |
| F09-6 | Fixed | "All 5 steps marked. Finish ✓ when ready." and focus on Finish. |
| F09-7 | Fixed | Finish with Not run steps asks "N steps are not run. Finish anyway?". |
| F09-8 | Fixed | Chip shapes from `data-glyph`; Skipped outlined, apart from Not run. |
| F09-9 | Fixed (UI part) | The bar sends `expectStatus` and `advance: true`, one call. |
| F09-10 | Fixed | Reason and counts under the Review banner (counts jump to the step); Not run cards have an accent edge. |
| P2-1 | Fixed (UI part) | Review shows "Changed during run: A → B, time (was: …)." |
| P2-4 | Fixed | Forced-colours borders for chips, tags, pressed buttons. |

Tests: `batch-b-screens.spec.js` "F09 marking" (★). Guide: `guide/videos/F09-mark-steps.*`.

# F04 Quick run: feature review

**Feature:** PRD M2 Quick run (no file). AC-M02.1 default title, AC-M02.2 each Capture with no current step adds a step, AC-M02.N1 Finish disabled at 0 captures, plus naming steps in the bar and ＋ Step.
**Reviewed:** 19 Dec 2026, mock UI (ui-tests/tests/mock-backend.js) in Chrome via Playwright. The Rust code was read for the backend rules.

## Summary

With Quick run, a tester can start collecting evidence in two clicks: no test case file, no Jira. This covers exploratory testing, bug repros and quick checks.

The core rules all work:
- each Capture adds a step;
- Finish stays disabled, with a visible reason, until there is a screenshot;
- Undo of the only screenshot disables Finish again;
- empty placeholder steps are dropped at Finish.

The biggest problem is naming steps. Steps made by Capture come prefilled with the real text "Step 1", so the "What are you checking?" hint never shows, and clicking the field and typing gives "Step 1Add item to cart" (screenshot 20).

The second problem is a missing basic: the Capture hotkey with no run open does nothing. The PRD (EC-4.01) says it should ask "Start a quick run?".

![Quick run: Home → setup → bar → capture, name, pass → Finish → Review](F04/quick-run-main.gif)

[Watch the full video (MP4)](F04/quick-run-main.mp4)

<video controls width="800" src="F04/quick-run-main.mp4"></video>

Second clip, Finish rules: Finish is disabled at the start, Undo of the only capture disables it again, and an empty ＋ Step is dropped at Finish. [quick-run-finish-rules.mp4](F04/quick-run-finish-rules.mp4) · ![Finish rules](F04/quick-run-finish-rules.gif)

<video controls width="640" src="F04/quick-run-finish-rules.mp4"></video>

## Screenshots

All screenshots are in `docs/review/F04/`. Mac labels unless noted. The bar is shot at 520x150, except shot 18, which is the real 480x112.

| # | State | Light | Dark |
| --- | --- | --- | --- |
| 01 | Home, Quick run card | 01-home-quick-card-light.png | 01-home-quick-card-dark.png |
| 02 | Quick run setup (empty) | 02-setup-empty-light.png | 02-setup-empty-dark.png |
| 03 | Bar at start: field disabled, Finish disabled with the reason | 03-bar-start-light.png | 03-bar-start-dark.png |
| 04 | After Capture: step 1 created, "Saved Fig 1.1" + Undo | 04-bar-after-capture-light.png | 04-bar-after-capture-dark.png |
| 05 | Step named, Finish enabled | 05-bar-named-light.png | 05-bar-named-dark.png |
| 06 | After Pass: placeholder "Press Capture or ＋ Step to add step 2" | 06-bar-after-pass-light.png | 06-bar-after-pass-dark.png |
| 07 | ＋ Step: new step with focus in the field | 07-bar-plus-step-light.png | 07-bar-plus-step-dark.png |
| 08 | Review after Finish: "Removed 1 empty step", step 2 Not run, Incomplete | 08-review-after-finish-light.png | 08-review-after-finish-dark.png |
| 09 | Setup: typing a title, focus ring | 09-setup-title-focus-light.png | |
| 10 | Setup: Tester empty → inline error, focus moved | 10-setup-tester-empty-error-light.png | |
| 11 | Keyboard focus on Capture | 11-bar-focus-capture-light.png | |
| 12 | Undo of the only capture → Finish disabled again | 12-bar-after-undo-light.png | |
| 13 | Step name over 2,000 characters → refused, "2159 / 2000" | 13-bar-name-too-long-light.png | |
| 14 | Long step name, clipped in the field | 14-bar-long-name-light.png | |
| 15 | Esc puts back the saved name | 15-bar-esc-reverts-light.png | |
| 16 | Finish with a capture but no result → Not run, Incomplete | 16-review-unmarked-incomplete-light.png | |
| 17 | Windows: ⋯ menu in a Quick run (no Add step) | 17-bar-menu-quick-win-light.png | |
| 18 | Real bar size 480x112 | 18-bar-real-size-480x112-light.png | |
| 19 | Capture hotkey with no run: nothing happens | 19-home-hotkey-no-run-light.png | |
| 20 | Click the field and type → "Step 1Add item to cart" | 20-bar-click-and-type-appends-light.png | |

The bar is dark in both themes. This is by design (`--bar`), so the light and dark bar shots look alike.

## Persona findings

### Product owner (PM, team lead)

**Works:**
- Starting takes two clicks, and nothing needs uploading.
- The rules match AC-M02.2 and AC-M02.N1.
- File names keep the date apart from the title (G5), so runs never overwrite each other.

**Problems:**
- PRD AC-M02.1 says the default title is `untitled_<date>_<time>`, but the product shipped "Quick run 14:05" (spec G5). The USER-GUIDE is right. The PRD, the doc comment on `session.rs` `quick_title`, and the test-plan row AC-M02.1 are stale.
- EC-4.01 is P1 for v0.9 and is not built: the Capture hotkey with no run is ignored (`testmate-desktop/src/commands/mod.rs:395`, shot 19). That is the most natural way to start an exploratory run.

**Value ideas:**
- Start a quick run straight from the hotkey.
- Offer "Save as test case" from a finished quick run, so exploratory steps become a planned case.

### UI designer (visual, UX writing, accessibility)

**Works:**
- The Finish reason is visible text with `aria-describedby` (shot 03).
- The setup subtitle explains the mode in one line.
- The over-limit refusal shows the count and never cuts text (shot 13).
- Focus rings are visible (09, 11).

**Problems:**
- The step field holds the real text "Step N", so the hint "What are you checking? (optional)" is never seen on a captured step. Click-and-type appends to it (shot 20). The guide promises the hint.
- The title field does not say what an empty title becomes. The placeholder is "e.g. Checkout smoke test" (shot 02).
- "Removed 1 empty step" does not say that it can be restored under Removed (shot 08).
- Review shows "Name edited in review." for a name typed in the bar after the step had a status. The wording is wrong for where the edit happened, and the report carries the same audit line.
- The report heading reads "Quick run · Quick run 14:05" (`report.rs` heading): the words "Quick run" appear twice.

**Accessibility:**
- When the bar opens, focus goes to the h1. One Tab reaches Capture, which is good.
- When the setup opens, focus is on the h1. For a two-click flow, focus on Title or on Start would be faster.

### Engineer (frontend, backend, performance, security)

**Works:**
- The core refuses Finish with 0 live images (`run.rs` `QuickRunEmpty`), checked before anything is deleted.
- `step_edit` fires only on Enter or blur: 0 calls while typing, 1 after Enter.
- Steps are inserted after the current one, not at the end.

**Problems:**
- The default text is written into the data. `session.rs:1494` adds `format!("Step {n}")`, while ＋ Step adds "". The two paths are inconsistent, and the UI cannot tell a default name from a typed one.
- `name_edited` is set by the bar during an active run when the step already has a status (`run.rs:802`). That is authoring, not a Review correction.
- Mock drift:
  - the mock's ＋ Step gives "Step N" (real: "");
  - the mock marks `nameEdited` on any rename (real: only when the step has a status, or the run has ended).

  The UI tests therefore assert behaviour that the real app does not have.

**Performance (mock):** Home→setup 23–33 ms, setup→bar 40–42 ms, capture→bar 23–25 ms, pass+finish→review 68–69 ms. These times include Playwright overhead. Invoke count for the whole flow is 9 commands; `settings_get` runs twice (low).

**Security:** nothing new. The title and step names are length-checked (`stepText` 2,000).

### QA (functional, exploratory, basics checklist)

**Basics checklist:**

| Check | Result |
| --- | --- |
| Empty state | Yes (03) |
| Error for every failure | Yes (10, 13) |
| Undo | Capture Undo works and Finish re-locks (12) |
| Limits | Yes (13) |
| Keyboard | Yes (11; Esc reverts, 15) |
| No silent data loss | **Partly**. A named step with no capture is deleted at Finish. The notice says so, and Restore exists, but a tester who typed a step name can lose it without noticing. |
| Unique names | Not enforced. Two quick runs started in the same minute on different days have the same title, "Quick run 14:05", in Recent runs. The date shows on the row, so this is low. |
| Restart | Not tested in the mock. The mock has no seeded active run. |

**Exploratory findings:**
- A quick run whose steps were captured but never marked finishes as **Incomplete** (16). Testers often capture only during exploratory work, so most quick-run reports may read Incomplete.
- Test-plan rows AC-M02.1 and EC-4.01 need updating: the title format is outdated, and there is no test for the hotkey with no run.

### Real users

| User | Finding |
| --- | --- |
| New tester, day one | Understands the setup screen. Clicks the step field, types, and gets "Step 1Add item…" (20). Doesn't know why Finish is grey until reading the banner, which works (03). |
| Senior tester | Wants to press the Capture key from anywhere to start (EC-4.01). Wants "Pass and next" without leaving the keyboard; the existing hotkeys do that. |
| QA lead | Sees many quick-run reports marked Incomplete because steps were not marked (16). Wants a clear rule on whether unmarked exploratory steps count. |
| Developer reading the report | Gets "Quick run · Quick run 14:05" and step names "Step 1, Step 2" when the tester did not rename. These carry little meaning. |
| Auditor | "Name edited in review." on a step that was only named during the run is a false audit trail. |

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F04-1 | A captured step's field holds "Step N" as real text: the hint never shows and click+type appends (shot 20) | UI, new tester, dev reader | H | S | Create capture steps with empty text, as ＋ Step already does, and show "Step N" only as a display fallback (bar placeholder, Review, report). Smallest UI-only variant: select all on focus while the text is still the default. | Fix now |
| F04-2 | Capture hotkey with no run does nothing (EC-4.01, P1 v0.9) (shot 19) | PO, senior tester | H | M | Rust emits `capture-no-run`. The UI shows "Start a quick run?" with Start / Cancel. Start runs `run_start` (quick) and then the capture. | Fix now |
| F04-3 | Naming a step in the bar after it has a status sets `name_edited`, so Review and the report print "Name edited in review." | Auditor, UI | M | S | Set `name_edited` only when the run has ended (a Review correction), not for bar edits during an active run. | Fix now |
| F04-4 | Mock drift: ＋ Step text and the `nameEdited` rule differ from Rust | QA, Eng | M | S | Align the mock (`run_add_step` text "", `step_edit` rule = `run.rs:802`), then re-run the suite. | Fix now |
| F04-5 | PRD AC-M02.1 (`untitled_<date>_<time>`), the `quick_title` doc comment and the test-plan row disagree with the shipped "Quick run HH:MM" | PO, QA | M | S | Update the PRD AC-M02.1 text, the comment and test-plan row AC-M02.1 to the G5 rule. | Fix now |
| F04-6 | The title field does not say what an empty title becomes | UX writer | L | S | Hint under the field: "Leave empty to use 'Quick run 14:05'". | Fix now |
| F04-7 | "Removed 1 empty step" does not mention Restore; a named but uncaptured step is dropped | QA, new tester | M | S | Notice: "Removed 1 empty step. Restore it under Removed below." Keep steps the tester named, or ask. | Fix now (text) / Owner decision (keep named steps) |
| F04-8 | A quick run with captures but no results ends Incomplete (shot 16) | QA lead, PO | M | M | On Finish, ask "2 steps have no result: Mark Pass / Leave Not run", or count captured-but-unmarked quick steps as "Observed". | Owner decision |
| F04-9 | The report heading repeats the words "Quick run" ("Quick run · Quick run 14:05") | Dev reader | L | S | Use the bare title when it is the default, or include the date: "Quick run · 19 Dec 2026, 14:05". | Later |
| F04-10 | Focus lands on the h1 when the setup opens; a two-click flow would gain from focus on Title | A11y, senior tester | L | S | Focus `#f-title` in a quick setup (keep the h1 for planned runs). | Later |
| F04-11 | "Save as test case" from a finished quick run | PO, senior tester | M | L | Export the steps as a CSV or .md test case. | Later |

## Docs impact

These docs must change when each Fix-now item lands.

| ID | Docs to update |
| --- | --- |
| F04-1 | USER-GUIDE §3 "Quick run" (the step field starts empty, "Step N" when unnamed) and §4 bar; PRD AC-M02.2 note on default step names; CHANGELOG; ipc-contract (`run_capture` creates the step with empty `text`); test-plan (new row: click+type in a captured step does not append) |
| F04-2 | USER-GUIDE §3 "Quick run" and §4 "Default hotkeys" (Capture with no run asks to start one); PRD EC-4.01 status → done; CHANGELOG; ipc-contract (new `capture-no-run` event, or `run_start` followed by `run_capture`); test-plan (EC-4.01 E2E row) |
| F04-3 | USER-GUIDE §6 "Fix a step name" (when "Name edited in review." appears); PRD audit-line rule for name edits; CHANGELOG; test-plan (bar rename after a status: no audit line) |
| F04-4 | test-plan (mock-alignment note); none user-facing |
| F04-5 | PRD AC-M02.1 (and line 608, "Output rules"); test-plan row AC-M02.1; CHANGELOG not needed (docs fix) |
| F04-6 | USER-GUIDE §3 "Quick run" (the last line already describes the default; mention the hint); CHANGELOG |
| F04-7 (text) | USER-GUIDE §3 "Quick run" ("empty steps are dropped… restore under Removed"); CHANGELOG; ipc-contract notice text; test-plan |

No item changes the extension docs.

## Metrics

| Measure | Value |
| --- | --- |
| Screenshots | 28 (8 states in light and dark, plus 12 extra states) |
| Videos | 2: main flow 19.1 s; Finish rules 15.3 s |
| Home → setup | 23–33 ms (3 runs, mock, incl. Playwright click) |
| Setup → bar | 40–42 ms |
| Capture → bar updated | 23–25 ms |
| Pass + Finish → Review | 68–69 ms |
| Invokes for the whole flow | app_state 1, settings_get 2, run_setup_defaults 1, run_start 1, run_capture 1, evidence_thumb 1, run_set_status 1, run_finish 1 |
| `step_edit` calls while typing / after Enter | 0 / 1 |
| Media sizes | quick-run-main.mp4 107 KB, .gif 1.17 MB; quick-run-finish-rules.mp4 64 KB, .gif 746 KB; folder total 2.8 MB |
| Existing UI specs touching Quick run | 8 spec files (bar-review-edit, run, reopen, real-use, section-k-basics and others) |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, mock UI on port 4504 (script `scratchpad/review/p2f04.js`), plus the Rust code for the paths the mock cannot show. Pass 2 is the final review pass.

**Already decided by the PO (not re-opened):**
- Finish asks "Mark captured steps Passed / Leave as Not run" when steps have captures but no result (F04-8).
- Steps the tester named but never captured are kept as Not run (F04-7).
- The Capture key with no run asks "Start a quick run?" (F04-2).

At the time of this pass, no F04 item was marked Fixed, so there were no fixes to re-check.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F04-1 | **Confirmed** | `testmate-desktop/src/session.rs:1698` adds `format!("Step {n}")`; ＋ Step adds "". This also blocks the PO decision on F04-7: if a capture-made step whose capture was undone still holds "Step 1", it counts as "named" and is kept as Not run, so the run reads Incomplete. Fix F04-1 first, or treat the default text as unnamed. |
| F04-2 | **Confirmed**, slightly underrated | `testmate-desktop/src/commands/mod.rs:415`: `"capture" \| "region" if !in_run => {}`. The **Region** key is ignored the same way, so the fix must cover both keys. PRD line 377 says the Quick-run prompt takes focus and gives it back by window handle, and the fix must follow that rule. PRD line 166 lists M2 as "Done" while EC-4.01 is open. |
| F04-3 | **Wrong for the real app**: mock only | `run.rs:802` sets `name_edited` only for a step that already has a result. In a Quick run the bar never shows such a step, because `session.rs:383` replaces the cursor with the empty slot once the current step has a result. Pass 1 saw "Name edited in review." because the mock's `step_edit` sets `nameEdited` on every rename (confirmed again in pass2-03). This becomes part of F04-4 and is dropped as a separate fix. |
| F04-4 | **Confirmed**, underrated (M → M/H) | There is more drift than pass 1 listed: (a) mock `run_capture` adds the new step at the end, while Rust inserts it after the current step (`session.rs:1696`, `run.rs:674`), which hides P2-2; (b) mock `run_finish` filters out empty steps, so they cannot be restored, while Rust uses `delete_step`, so Restore works; (c) mock `step_edit` sets `nameEdited` on every rename (F04-3). |
| F04-5 | **Confirmed** | PRD:197 and :608, `session.rs:1020` doc comment, test-plan:49. Also update PRD:166 (M2 "Done") once EC-4.01 lands. |
| F04-6 | **Confirmed** | `ui/index.html:386`, placeholder "e.g. Checkout smoke test". |
| F04-7 | **Confirmed**, now decided | The notice text and Restore work in Rust. Keep-named is the PO decision. It depends on F04-1 (see above). |
| F04-8 | **Confirmed**, now decided | The prompt must work from the keyboard (Finish can be pressed after a hotkey session) and must count only steps with ≥1 live capture and no result. |
| F04-9 | **Confirmed** | `testmate-core/src/report.rs:696` is a unit test that asserts "Quick run · Quick run 2:41 PM". It is a test that asserts a bad state; change it together with the fix. |
| F04-10 | **Confirmed** | The setup opens with focus on `#setup-title` (h1). |
| F04-11 | **Confirmed** (Later) | — |

**Counts:** 9 confirmed, 1 wrong (F04-3), 2 re-rated up (F04-2, F04-4).

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **Silent loss of a typed step name.** A tester types a name in the bar field, does not press Enter, and presses the Pass, Next or Previous **hotkey**. The name is dropped: `step_edit` is called 0 times, step 1 keeps "Step 1" (pass2-01). With the Fail hotkey the name is saved on blur, but the Fail panel title still shows the old name. Root cause: `hotkeyAction` (`ui/app.js` ~l.1020) calls `.click()` on the button, which does not blur the field. `renderBar` then refills the focused field for the new step, and the unsaved text is gone. | Senior tester (keyboard user), QA | H | S | `await saveStepText()` at the start of `hotkeyAction` and in the Pass/Prev/Next handlers. In `renderBar`, never replace a focused field's unsaved text for another step without saving it first. Test: type, fire `hotkey {pass}`, and expect the name to be saved. | Fix now |
| P2-2 | **‹ › cannot reach a step that has a result, and the next Capture lands in the middle with the wrong number.** After Pass, ‹ does nothing. From an unmarked step, ‹ jumps *forward* to the empty "Press Capture or ＋ Step to add step 3" slot, and ‹ again goes back (ping-pong, pass2-09; seen in the mock, and the same rule is in Rust). In Rust the real cursor then sits on the hidden passed step, so the next Capture inserts a new step after it, named "Step {len+1}" (`session.rs:1694-1698`, `run.rs:674`). The bar jumps from "Step 3" to "Step 2", and later steps and their Fig numbers shift. Root cause: `view_of` (`session.rs:383`) shows the slot whenever the current step has a result, while `navigate` (`run.rs:253`) can put the cursor on such a step. | New tester, senior tester, developer reading the report | H | M | Make the empty slot an explicit position (cursor == steps.len) that only Pass/Fail/Skip at the last step or › from the last step reach. ‹ › show real steps, and Capture on a viewed step adds to that step (as in a planned run). New capture steps are always added at the end. Align the mock. | Fix now |
| P2-3 | A double-click on ＋ Step adds two empty steps. Both are dropped at Finish, so no data is lost, but the bar shows "Step 3". | QA | L | S | Ignore ＋ Step while the current step is empty and unnamed: focus its field instead. | Later |
| P2-4 | An RTL title is not isolated in the Review subtitle: "1 · اختبار سريع step · 1 image" reads scrambled, and the step number "1." moves to the far side of an Arabic step name (pass2-03). The fields themselves work (`dir="auto"`; Tamil, Arabic and emoji are saved intact, pass2-02-*). | UI designer (i18n) | L | S | Wrap user text in `<bdi>` (or `dir="auto"` spans) in the Review header and step titles. | Later |
| P2-5 | At 200% zoom (bar 240 px wide) the capture toast covers the whole step row for 5 s, and the name field is 35 px wide (pass2-04). Naming steps at that size is impractical. This overlaps the F06 zoom findings. | A11y | L | M | Collapse the toast to an icon at narrow widths, or let the field take the row while it has focus. | Later |

Other checks found no problem:
- A double-click on Start quick run starts 1 run, and a double-click on Finish sends 1 `run_finish`.
- Enter in the title starts the run. A whitespace-only title becomes "Quick run 14:05".
- The Tab order in the setup is logical.
- Forced colors keep the field and the buttons visible (pass2-05/06).
- Windows labels are correct (pass2-08).
- The bar's accessibility tree has proper names. The step field is "Step text", with the placeholder read as its description.

Not testable in the mock: restart with an active Quick run. The view is rebuilt from the event log, so the slot state survives a restart. An unsaved name typed before a crash is lost, which is expected.

### Updated top 5

1. **P2-1**: a hotkey drops a typed step name (silent data loss).
2. **P2-2**: ‹ › navigation in a Quick run, and a capture inserted mid-run with the wrong number.
3. **F04-1**: "Step N" stored as real text. This also blocks the F04-7 decision.
4. **F04-2**: the Capture or Region key with no run asks "Start a quick run?" (PO decided).
5. **F04-8 + F04-7**: the Finish prompt for captured-but-unmarked steps, and keeping named uncaptured steps as Not run (PO decided).

### Final ranked Fix-now list (for the fixers)

| Rank | ID | Fix | Effort |
| --- | --- | --- | --- |
| 1 | P2-1 | Save the bar field before any hotkey action or Pass/‹/› handler, and in `renderBar` before switching steps. Add a UI test with `hotkey {pass|next|previous}` while typing. | S |
| 2 | P2-2 | Make the slot explicit (`cursor == steps.len`) in core, `view_of` and the mock. ‹ › show real steps, Capture on a viewed step adds to it, and new steps are added at the end. Add Rust and UI tests: Pass → ‹ shows step 1; capture after ‹ does not insert mid-list. | M |
| 3 | F04-1 | Capture-made steps get empty text, and "Step N" is only a display fallback (bar, Review, report, Jira). Align the mock's `run_capture`. | S |
| 4 | F04-2 | The Capture and Region keys with no run: Rust emits `capture-no-run`, the window shows and takes focus, "Start a quick run?" Start / Cancel, Start = `run_start` (quick) + capture, and focus goes back (PRD l.377). If a run is open in Review, say so instead of closing it silently. | M |
| 5 | F04-8 | On Finish, when N steps have captures and no result, ask "Mark captured steps Passed / Leave as Not run" (keyboard-operable, Esc = cancel Finish). | M |
| 6 | F04-7 | At Finish, drop only steps that are unnamed, uncaptured and Not run, and keep named ones as Not run. Notice: "Removed 1 empty step. Restore it under Removed below." Depends on rank 3. | S |
| 7 | F04-4 | Align the mock: ＋ Step text "", `nameEdited` rule = `run.rs:802`, capture inserts after the current step, Finish-deleted steps go to trash (restorable). Re-run the suite. This also covers F04-3. | S |
| 8 | F04-5 | Docs: PRD AC-M02.1 / l.608 / M2 status, `quick_title` comment, test-plan AC-M02.1. | S |
| 9 | F04-6 | Hint under Title: "Leave empty to use 'Quick run 14:05'". | S |

### Docs impact (new Fix-now items)

| ID | Docs to update |
| --- | --- |
| P2-1 | CHANGELOG (fix: a typed step name is kept when a hotkey is pressed); test-plan (new row: hotkey Pass/Next/Previous while typing keeps the name); USER-GUIDE §4 bar, one line: "A name you type is saved when you press Enter, leave the field or use any bar key." |
| P2-2 | USER-GUIDE §3 "Quick run" (‹ › go back to earlier steps; Capture there adds to that step; new steps are added at the end); PRD AC-M02.2 (define "no current step" as the empty slot after the last step); ipc-contract (`run_go` may take `steps.length` in a Quick run, and `RunView.cursor` semantics); test-plan rows; CHANGELOG |
| F04-2 (update) | Add the Region key to the USER-GUIDE §4 hotkeys text, PRD EC-4.01 and the test-plan row. |
| F04-7 / F04-8 (decided) | USER-GUIDE §3 "Quick run" (what Finish asks; named steps are kept); PRD AC-M02 notes; ipc-contract (`run_finish` option such as `markCapturedPassed`, or a separate prompt flow); test-plan; CHANGELOG |

### Pass-2 screenshots

| File | State |
| --- | --- |
| pass2-01-hotkey-pass-drops-typed-name.png | After typing "Login with SSO" and the Pass hotkey: step 1 kept "Step 1" |
| pass2-02-name-tamil.png / -arabic.png / -emoji.png | Non-Latin and emoji names saved intact; Arabic right-aligned |
| pass2-03-review-arabic.png | RTL title scrambles the Review subtitle (P2-4); mock-only "Name edited in review." (F04-3) |
| pass2-04-bar-zoom200.png | 200% zoom: the toast covers the step row (P2-5) |
| pass2-05/06-bar-forced-colors-*.png | Forced colors: start and after capture |
| pass2-08-bar-start-windows.png | Windows labels |
| pass2-09-prev-jumps-to-empty-slot.png | ‹ from unmarked step 2 jumps to the empty "step 3" slot (P2-2) |

## Backend fix status (19 Dec 2026)

Backend batch: Rust, the mock and the docs. Nothing is committed yet. UI items are left for the UI batch.

| ID | Status | Notes |
| --- | --- | --- |
| F04-1 | Fixed (backend) | A captured step stores `text: ""`, and an empty `step_edit` keeps it unnamed. The UI shows "Step N" as a hint (UI batch). |
| F04-2 | Fixed by the F08 batch | `capture-no-run` event (ipc-contract, Capture events). |
| F04-3 | Fixed (mock) | The real rule (`run.rs`) was already right. The mock now sets `nameEdited` only for a step that has a result, or after the run. |
| F04-4 | Fixed (mock) | Mock captures go to the end with "" text, ＋ Step is "", `nameEdited` follows Rust, and the mock has the slot rule. |
| F04-5 | Fixed | PRD AC-M02.1 now reads "Quick run HH:MM", and the `quick_title` doc comment is fixed. |
| F04-6 | UI batch | — |
| F04-7 | Fixed (backend) | Named steps are kept. The new notice says "Removed 1 empty step. Restore it under Removed below." |
| F04-8 | Fixed (backend) | `run_finish {capturedUnmarked: "pass"|"leave"}` and `RunView.capturedUnmarked`. The prompt is for the UI batch. |
| P2-1 | UI batch | Saving the typed name before a hotkey is UI work. |
| P2-2 | Fixed (backend + mock) | The slot is now an explicit position: `cursor == steps.len()`, and `run_go` can reach it. A capture on a step adds to that step. Marking the last step moves to the slot. |

## Screen batch B fix status: UI (19 Dec 2026)

| ID | Status | Notes |
| --- | --- | --- |
| F04-1 | Fixed | An unnamed step reads "Step N" in Review; the bar field says "Step N: what are you checking? (optional)". |
| F04-6 | Fixed | Title hint: Leave empty to use "Quick run 14:05". |
| F04-8 | Fixed | Finish asks "N steps have screenshots but no result." with Mark Passed / Leave Not run / Keep testing (Esc). |
| P2-1 | Fixed | The typed name is saved before a hotkey, Pass, ‹ or › (and when the bar shows another step). |

Tests: `ui-tests/tests/batch-b-screens.spec.js` "F04 Quick run" (★ against the old `ui/`). Guide clip retaken: `guide/videos/F04-quick-run.*`.

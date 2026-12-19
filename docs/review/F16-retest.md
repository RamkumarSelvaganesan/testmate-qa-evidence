# F16 review: Retest failed cases

**Feature:** PRD S5 (AC-S05.1, AC-S05.N1), Glossary "Retest", SCR-06, EC-7.06 / 7.07, and K-R2 item 17 in `docs/dev/spec-bar-and-review-edit.md` ("Retest and Continue testing keep the case, Jira key and account, and clear the build"). The **Retest failed cases** button on the Done screen starts a new run of the same case, linked to the earlier one (`retestOf`), with every step reset to Not run. This review covers where the button shows, what the new run carries over, how the link appears in the app, the report and Jira, and the numbering.
**Reviewed:** 19 Dec 2026, mock UI (`ui-tests/tests/mock-backend.js`) in Chrome through Playwright, plus a read of `ui/app.js` (`showDone`, the `#retest` handler), `ui/index.html` (Done screen), the backend (`crates/testmate-core/src/run.rs` `retest_header`, `crates/testmate-desktop/src/session.rs` `retest` / `begin` / `list_runs`, `commands/review.rs` `retest_start`, `export/pdf.rs` and `export/docx.rs`, `jira/flow.rs` `comment_for`, `testmate-core/src/jira.rs` `build_comment`) and the tests (`run.rs` and `session/tests.rs` retest tests, `ui-tests/tests/review-export.spec.js`, `section-k-basics.spec.js` U1-1c, `selftest.rs`). Demo data only. Capture script: scratchpad `review/f16.js` (port 4516).

**Why it matters:** retesting after a fix is the second most common thing a tester does after the first run. The retest report is what a developer or a QA lead uses to close the bug. It has to say clearly which build was retested and which earlier run it follows up. If it doesn't, the evidence trail breaks exactly where an auditor looks.

## Video

![Retest: fail step 2 and stop, export, click Retest failed cases, the new run opens on step 1, pass all 5 steps, export: Overall Passed and Retest is hidden](F16/F16-retest.gif)

[Watch the full video (MP4)](F16/F16-retest.mp4) · Retesting a past run: [Home → Review → Export again (Version 2) → Retest (MP4)](F16/F16-past-run.mp4) ([GIF](F16/F16-past-run.gif))

<video controls width="800" src="F16/F16-retest.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Done after a Failed run: Retest and its hint, light / dark | [01-done-failed-retest-light](F16/01-done-failed-retest-light.png), [01-…-dark](F16/01-done-failed-retest-dark.png) |
| Retest opened: capture bar on step 1, light / dark (bar is always dark) | [02-retest-bar-step1-light](F16/02-retest-bar-step1-light.png), [02-…-dark](F16/02-retest-bar-step1-dark.png) |
| Done after a Blocked run: Retest shown | [03-done-blocked-light](F16/03-done-blocked-light.png) |
| Done after a Passed run: Retest hidden (AC-S05.N1) | [04-done-passed-no-retest-light](F16/04-done-passed-no-retest-light.png) |
| Done after an Incomplete run (only Not run left): Retest hidden | [05-done-incomplete-no-retest-light](F16/05-done-incomplete-no-retest-light.png) |
| Keyboard focus ring on Retest | [06-retest-focus-ring-light](F16/06-retest-focus-ring-light.png) |
| Review of the retest run: no "Retest of" anywhere | [07-retest-review-no-link-light](F16/07-retest-review-no-link-light.png) |
| Done for the retest run (Incomplete): no link line | [08-done-retest-run-incomplete-light](F16/08-done-retest-run-incomplete-light.png) |
| Home after a retest: two identical TC-014 rows | [09-home-two-identical-rows-light](F16/09-home-two-identical-rows-light.png) |
| `retest_start` fails (disk full): error on Done | [10-retest-error-light](F16/10-retest-error-light.png) |
| Narrow window (560 px) with a long report name | [11-done-long-name-narrow-light](F16/11-done-long-name-narrow-light.png) |
| Jira on, not uploaded: Upload to Jira and Retest side by side | [12-done-jira-upload-and-retest-light](F16/12-done-jira-upload-and-retest-light.png) |
| Windows labels (same screen) | [13-done-failed-windows-light](F16/13-done-failed-windows-light.png) |
| Review of a past Failed run: no Retest button | [14-review-past-run-no-retest-light](F16/14-review-past-run-no-retest-light.png) |
| Past run exported again just to reach Retest: "Version 2" | [15-done-version2-to-retest-light](F16/15-done-version2-to-retest-light.png) |

## Persona findings

### Product owner (PM, team lead)
- **Works:**
  - One click from a Failed or Blocked Done screen into a fresh run of the same case (01 → 02).
  - The earlier run, report and upload stay untouched (Rust test `retest_is_a_new_linked_run_and_refused_when_passed`, selftest "retest").
  - The button is hidden when nothing failed (04, 05), and the backend refuses with a clear message if called anyway.
- **Problems:**
  - The link is almost invisible. The app never shows it: not in the bar (02), not in Review (07), not on Done (08), and not on Home, where the two runs are identical rows (09). The report shows only a raw UUID. The Jira comment says nothing at all.
  - Retest is reachable only from Done. To retest yesterday's failed run, the tester must export it again, which writes a needless "Version 2" report (14, 15, past-run video).
  - A retest is usually on a new build, but the retest skips setup, so there is no place to enter that build.
- **Ideas:**
  - Make "Retest of 18 Dec 14:05 run (Failed)" visible everywhere the run appears.
  - Add Retest to Review and to Recent runs.
  - Ask for the build in one field before the bar opens (owner decision).
  - Later: "Compare with the previous run" (PRD Could).

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - Retest sits in the second button row with Back to Home, and the primary action stays Open report (01).
  - The focus ring is visible (06). Light and dark are both readable (01).
  - Narrow windows wrap cleanly (11). Windows shows the same screen (13).
- **Problems:**
  - The label "Retest failed **cases**" is plural, but a run holds one case, and every step reruns, including the Passed ones. A tester can read it as "only the failed step".
  - The hint "Retest starts a new run linked to this one…" is the last line of the card. When a warning shows, the warning sits between the hint and the button. The button has no `aria-describedby` (metrics), so screen readers never hear the hint.
  - The retest bar looks exactly like a first run (02). Nothing tells the tester they are verifying a fix, or which step failed last time.
  - The error from a failed `retest_start` shows at the bottom of the card, far from the button (10). It is the same pattern as other Done errors, so this is acceptable.
- **Ideas:**
  - Put a "Retest" chip in the bar title and the Review header.
  - Mark the steps that failed last time with a small "Failed last time" note.
  - Move the hint directly under the button row and link it with `aria-describedby`.

### Engineer (frontend, backend, performance, security)
- **Works:**
  - `retest_header` returns None when nothing Failed or Blocked. `session.retest` maps that to `NothingToRetest`.
  - `begin` writes a fresh log, and `self.active` is replaced only on success.
  - The UI wraps the click in `act()`: a double click sends one `retest_start` (metrics).
  - Step names edited in Review carry over, because the new steps are built from the current steps.
- **Problems:**
  - **K-R2 item 17 is not built in Rust.** `retest_header` uses `..self.header.clone()`, so the whole `environment` is kept, **including `build`**. The mock clears `build` (`mock-backend.js` `retest_start`), so the ★ test U1-1c ("clears the build") passes in the mock only. A real retest report says it ran on the old build, which is wrong evidence for a fix verification.
  - The same clone also keeps the old `tester`, `app_version`, `schema_version` and OS (`environment.os`). This has three effects:
    - A retest after Settings → tester changed is credited to the old tester, against the F5 P2-7 precedence (Settings > last run).
    - A retest of a run made by an older app records the old app version in its header.
    - A run started from a fresh `run_start` gets these values fresh (`session.rs` `start`).
  - `RunView.retestOf` reaches the UI but no UI code reads it. `RecentRun` has no `retestOf`, so Home can't show the link.
  - The PDF and Word reports print "Retest of run <UUID>" (`export/pdf.rs`, `export/docx.rs`), with no date, result or report name of the earlier run.
  - `CommentInput` has no retest field. The Jira comment for a retest is the same as for a first run.
  - Mock drift: the mock copies only `text` and `expected` into the new steps, while Rust also keeps `test_data`.
  - Minor: if the first log append fails in `begin`, the new run folder and its `images/` are left behind. `list_runs` hides it because it has no log.
- **Performance:** fine. Click → bar takes 9–13 ms in the mock (5 samples). The flow makes 2 invokes (`retest_start`, `window_mode`). The backend clones the header, writes one log line and creates the folder; no export work.

### QA (functional, exploratory, basics checklist)
- **Works:**
  - EC-7.06: the new run is linked and the old run is unchanged.
  - EC-7.07: the button is hidden for Passed (04) and Incomplete (05) runs.
  - Blocked runs can be retested (03). By the code, a retest of a retest links to its immediate parent (not captured here: the captured retest ended Incomplete, 08).
  - Double click is guarded.
- **Problems:**
  - The basics checklist flags "a test that asserts a state the real backend does not produce": U1-1c (see Eng).
  - No Rust test checks what a retest carries over (build, tester, test data, Jira key). `retest_is_a_new_linked_run_and_none_when_passed` checks only the link and the step count.
  - Nothing tests the report's "Retest of run" line or the Jira comment of a retest.
  - The test plan has no S5 rows beyond U1-1.
- **Exploratory:**
  - A retest of a quick run keeps `quick: true`. Captures attach to the copied steps, and after the last step a capture adds a new step. That is consistent with Quick run.
  - Retest with Jira on and the first run not uploaded: the Upload to Jira button for the earlier run leaves the screen (12). It is still on Home as "Not uploaded", so nothing is lost.

### Real users
- **New tester, day one:** "Retest failed cases" is easy to find on Done (01). They may expect only step 2 to rerun and be surprised to start at step 1 of 5 (02).
- **Senior tester:**
  - They retest from yesterday's run every morning. Today that means Review → Export (Version 2) → Retest (15), and an extra report version in the folder.
  - They want the build field before the bar opens.
- **QA lead:** sees two identical "Place an order as a guest" rows on Home (09) and two unlinked comments on QA-1423 in Jira ("Failed", then "Passed"). They can't tell which is the retest.
- **Developer reading the report:** "Retest of run 6f1c…" tells them nothing. They want "Retest of the run of 18 Dec 2026 14:05 (Failed at step 2), report TC-014_…_Failed.docx".
- **Auditor:** the retest report claims the old build. With the old tester also copied, the evidence can name the wrong person and the wrong build.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F16-1 | Real retest keeps the old **build** (K-R2 17 says clear it). The mock clears it, so ★ U1-1c passes against the mock only. The mock also drops `test_data`. | Eng, QA, auditor | H | S | In `retest_header`, set `environment.build = None`. Fix the mock to keep `test_data`, like Rust. Add a Rust test for what a retest carries over. | Fix now |
| F16-2 | Retest copies the old **tester, app version, schema version and OS** from the earlier header. | Eng, auditor | M | S | Build the retest header fresh: the tester from Settings (falling back to the earlier run's tester, per P2-7), plus the current app version, schema version and OS. Keep the case, Jira key, base URL, browser and test account. | Fix now |
| F16-3 | Nothing in the app shows a run is a retest: bar (02), Review (07), Done (08), Home (09). `RecentRun` has no `retestOf`. | PO, UI, QA lead | H | M | Add `retestOf` (plus the earlier run's start time and result) to `RecentRun` and `RunView`. Show a "Retest" chip and "Retest of 18 Dec 14:05 run (Failed)" in the Review header, the Done card and the Home row meta. Use a short "Retest" tag in the bar title. | Fix now |
| F16-4 | Report says "Retest of run <UUID>" only. | Dev, auditor | H | M | Print "Retest of: run of 18 Dec 2026 14:05, Failed, report TC-014_…_Failed (v1), run ID …". Look up the earlier run with `load_run` at export. If it was deleted, keep the ID and add "(earlier run not on this computer)". | Fix now |
| F16-5 | The Jira comment of a retest doesn't say it is a retest. | QA lead, dev | H | S | Add an optional `retest_of` line to `CommentInput`: "Retest of the run of 18 Dec 2026 14:05 (Failed)". | Fix now |
| F16-6 | Retest only from Done. A past run must be exported again (a needless v2 report) to reach it (14, 15). | PO, senior tester | M | M | Show "Retest failed cases" in the Review header when the run has ended and is Failed or Blocked. `retest_start` already works on the run that `run_resume` opens. | Fix now |
| F16-7 | Retest skips setup and clears the build, so the new build can't be entered. | PO, senior tester, auditor | H | M | Recommended: a one-field sheet "Build under test" (optional, with Start retest and Cancel) before the bar. The alternative is an editable build field in Review. | Owner decision |
| F16-8 | The retest doesn't show what failed before (no earlier actual result, bug key or image on that step) (02). | Senior tester, dev | M | M | Show a "Failed last time: …" note with the bug key on those steps in the bar and Review. The side-by-side compare stays the PRD "Could" item. | Later |
| F16-9 | The label "Retest failed cases" is plural, and every step reruns. | UX writer, new tester | M | S | Recommended: "Retest this case", with the hint "Starts a new run of all 5 steps, linked to this one." The alternative is to keep the PRD label. | Owner decision |
| F16-10 | The hint is far from the button and not linked to it (`aria-describedby` is null). | UI, accessibility | L | S | Move `#retest-hint` directly under the button row and add `aria-describedby="retest-hint"` to `#retest`. | Fix now |
| F16-11 | No run numbering or retest chain: "retest of a retest" points only to its parent. PRD `runNumber` and `cycleId` are not built. | QA lead, auditor | L | M | Add "Retest 2 of the run of 18 Dec 14:05" when chains matter. | Later |
| F16-12 | A failed first log append leaves an empty run folder. | Eng | L | S | Remove the new folder when `begin` fails. | Later |
| F16-13 | After Retest from Done with Jira on, the earlier run's Upload button leaves the screen (12). | QA lead | L | S | A toast "The 14:05 run is not uploaded yet. Upload it from Home." | Later |

## Metrics

| Metric | Value |
| --- | --- |
| Screenshots | 17 (15 states; light + dark where the theme shows) |
| Videos | 2: F16-retest (21 s), F16-past-run (10 s) |
| Retest click → bar visible (mock, 5 samples) | 11.4, 11.7, 12.8, 8.7, 11.5 ms |
| Invokes for one retest | `retest_start` 1, `window_mode` 1 |
| Double click on Retest (300 ms slow backend) | 1 `retest_start` |
| Focus on Done open / Shift+Tab from Back to Home | `#done-title` / `#retest` |
| `#retest` aria-describedby | null |
| Retest view (mock) | `retestOf` set, case TC-014, Jira QA-1423, build "" (mock only: Rust keeps it), 5 steps all Not run, no bugs or actual results carried |
| Past-run route | Review shows no Retest; export again → "Version 2" before Retest |
| Media sizes | F16-retest.mp4 155 KB, .gif 1.32 MB; F16-past-run.mp4 170 KB, .gif 1.35 MB |

## Docs impact (for the fixers)

| Fix-now item | Docs to change when it is fixed |
| --- | --- |
| F16-1 build cleared | USER-GUIDE §7 Done table, "Retest failed cases" row: add what is kept (case, Jira key, base URL, browser, account) and that the build is empty. PRD Glossary "Retest": list what is carried over. CHANGELOG Unreleased (fix). test-plan: U1-1 note "Rust test too", plus a new S5 row for carried-over fields. |
| F16-2 fresh header | PRD Glossary "Retest" (tester from Settings, current app version). CHANGELOG. test-plan S5 row. |
| F16-3 link visible in the app | USER-GUIDE §3 Home (Recent runs "Retest" tag) and §14 For QA leads, §6 Review header, §7 Done. Re-take `guide/images/home.png` and `done.png` if they change. ipc-contract: `RecentRun.retestOf` (+ earlier start and result) and the `RunView` additions. PRD SCR-01, SCR-05 and SCR-06 text, and AC-S05.1. CHANGELOG. test-plan. |
| F16-4 readable report line | USER-GUIDE §7 "What is in the report" (add the "Retest of" line). PRD S5 / report content. CHANGELOG. test-plan (export test for the line, plus the deleted-earlier-run case). |
| F16-5 Jira comment line | USER-GUIDE §9 "What gets sent to Jira". `docs/dev/spec-bar-and-review-edit.md` J2 step 4 comment lines. PRD S5 / Traceability row. CHANGELOG. test-plan (Jira comment test). |
| F16-6 Retest from Review | USER-GUIDE §6 Review buttons and §7 (Retest also from Review). Re-take the F16 clip. PRD SCR-05 and AC-S05.1 (entry points). ipc-contract `retest_start` row ("on the open run, also an ended run opened for Review"). CHANGELOG. test-plan. |
| F16-10 hint placement | CHANGELOG (accessibility). test-plan (aria-describedby check). No guide text change. |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass (owner rule: 2 passes). Mock UI in Chrome through Playwright on a private port (script: scratchpad `review/p2f16.js`, port 4521), plus a fresh read of `crates/testmate-core/src/run.rs` (`retest_header`, `finish`), `crates/testmate-core/src/model.rs` (`RunHeader`, `Environment`), `crates/testmate-desktop/src/session.rs` (`retest`, `begin`, `start`, `RecentRun`), `crates/testmate-desktop/src/jira/flow.rs` (`comment_for`), `crates/testmate-core/src/jira.rs` (`CommentInput`, `build_comment`), `export/pdf.rs`, `export/docx.rs` and `export/mod.rs`. No item was marked Fixed yet, so there were no fixes to re-check.

**PO decisions already made (not re-opened):**
- F16-7: a one-field "Build under test" sheet opens before the retest bar.
- F16-9: the label becomes "Retest this case". A run holds one case; revisit this when multi-case runs (S6) arrive.
- F16-2: the retest header takes the tester from Settings and clears the build (K-R2 17).

### What a retest copies today (Rust, `retest_header`, `testmate-core/src/run.rs:557`)

| Field | Today | Should be (K-R2 17 + PO) |
| --- | --- | --- |
| `case` (ID, title, Jira key, preconditions), steps (`text`, `expected`, `test_data`) | Copied. Steps come from the current steps, so names edited in Review carry over. Deleted steps are left out. | Keep |
| `environment.base_url`, `browser`, `test_account` | Copied | Keep |
| `environment.build` | **Copied** (`..self.header.clone()`) | Cleared, then filled from the Build sheet |
| `environment.commit_sha` | Copied. Run setup never sets it today, so it is always empty. | Clear it with the build: it names the same build |
| `tester` | Copied from the earlier run | From Settings (falling back to the earlier run, per F5 P2-7) |
| `app_version`, `schema_version`, `environment.os` | Copied from the earlier run | Current values, as `session.rs` `start` sets them |
| `quick`, `source_file` | Copied | Keep |
| Results, images, bugs, notes, step data | Not copied | Keep as is (a fresh run) |

### Verification of pass 1

| ID | Verdict | Evidence / note |
| --- | --- | --- |
| F16-1 | **Confirmed** | `run.rs:557-582` builds the header with `..self.header.clone()`. Only the mock clears the build (`mock-backend.js` `retest_start`, `{ build: '' }`). So ★ U1-1c (`section-k-basics.spec.js:65`) proves the mock, not the app. The mock also drops `test_data` (`makeStep(s.text, s.expected)`): a probe showed `testData` null on every retest step. Extend the fix: clear `commit_sha` too. |
| F16-2 | **Confirmed** | Same clone. `start` (`session.rs` ~1373) sets `app_version` from `CARGO_PKG_VERSION` and `os` from `self.os`; `retest` does neither. The Jira comment then mixes them: OS from the header (old), app version current (`flow.rs:749-750`). |
| F16-3 | **Confirmed** | No `ui/` file reads `retestOf`. `RecentRun` (`session.rs:849`) has no link field. |
| F16-4 | **Confirmed** | `pdf.rs:608`, `docx.rs:116`: "Retest of run" plus the bare UUID. |
| F16-5 | **Confirmed, underrated** | `CommentInput` (`testmate-core/src/jira.rs:139`) has no retest field. Worse, it has no build either (see P2-2). |
| F16-6 | **Confirmed** | `retest` works on whatever run is open, so Review can call it. There is a missing guard to add with it (P2-4). |
| F16-7 | **Confirmed, now decided** | The header is written once, in `runStarted`, so the build can't be added after `retest_start`. The sheet must come first and pass the build in (P2-5). |
| F16-8 | **Confirmed (Later), underrated for quick runs** | For a quick run, the missing "last time" context makes a retest unusable (P2-1). |
| F16-9 | **Confirmed, now decided** | Label "Retest this case". |
| F16-10 | **Confirmed** | Accessibility tree: the button "Retest failed cases" is followed by "Back to Home", and the hint is a separate paragraph after them. There is no `aria-describedby`. `#done-warning` sits between the button row and `#retest-hint` (`ui/index.html`). |
| F16-11 | **Confirmed** | A retest of a retest links only to its parent. The probe confirmed that the second retest's `retestOf` is the first retest. |
| F16-12 | **Confirmed** | `begin` (`session.rs` ~1438) creates the folder and `images/`, then appends. It has no cleanup on error. |
| F16-13 | **Confirmed** | By code: `renderDoneJira` only runs on Done. Not re-captured. |

**Counts:** 13 confirmed. 0 wrong. 2 underrated (F16-5, F16-8). 0 overrated.

**Pass 1 claims that held up under new probes:**
- A double click on Retest with a 300 ms slow backend sends one `retest_start`.
- The Tab order on Done follows the visual order (Open report, Open folder, Review and edit, Retest, Back to Home).
- At 200% zoom (460×340) there is no horizontal scroll, and the buttons wrap cleanly ([pass2-02](F16/pass2-02-done-zoom200.png)).
- Forced colors with reduced motion keeps every button readable ([pass2-03](F16/pass2-03-done-forced-colors.png)).
- Esc in the retest bar does nothing harmful.
- A Tamil, Arabic and emoji title carries into the retest unchanged.

### New findings (pass 1 missed these)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F16-P2-1 | **A retest of a quick run is a list of blank steps.** Quick-run steps are created with empty names (`session.rs:1977`, `:2364` `add_step(…, String::new())`). The retest copies the empty names and none of the images, so the bar shows "Step 1" with no hint of what to check ([pass2-01](F16/pass2-01-quick-retest-blank-step.png)). Two more problems follow. Pass on step 1 jumps to a new "Step 3", skipping step 2, because of the quick-run cursor trap (F04 P2-2). Finish stays disabled ("Capture at least one screenshot first.", `run.rs:545`) until a new capture is taken ([pass2-04](F16/pass2-04-quick-retest-finish-disabled.png)). | New tester, senior tester, QA | H (quick runs) | S | In `retest_header`, give a step with an empty name a name built from the earlier run: "Step 2 (Failed last time: Checkout button does nothing)" or "Step 1 (Passed last time)". Cut the result text at the step-name limit. The Finish rule is right for evidence; keep it. The cursor skip is fixed under F04 P2-2. | Fix now |
| F16-P2-2 | **The Jira comment has no build line**, for any run. The "Environment" line is only `<OS> · Testmate <version>` (`testmate-core/src/jira.rs:171`), while PRD J step 5 says the comment carries the environment. After the Build sheet decision, the build is the key fact of a retest, and Jira will not show it. | QA lead, developer | H | S | Add `build`, `base_url` and `browser` to `CommentInput`, and print "Environment: Build 2.14.1 · https://demo.store.test · Chrome · macOS 15 · Testmate 1.0.0", leaving out empty parts. Ship it with F16-5 (the retest line). | Fix now |
| F16-P2-3 | **No "run ended" guard on retest.** `retest_header` and `session.retest` never check that the earlier run ended. Today only Done shows the button. F16-6 adds Retest to Review, and Review can show a run that is still active: a retest from there would replace the active run, which stays active and unfinished on disk. | Eng, QA | M | S | In `retest_header` (or `session.retest`), refuse an active run: "Finish this run before you retest it." Add a Rust test. In the UI, show Retest in Review only for an ended run. | Fix now (with F16-6) |
| F16-P2-4 | **The Build sheet must come before `retest_start`.** `RunHeader` is written once (`runStarted`), so a build typed after the run was created can't reach the header or the report. Also, a Cancel that comes after `retest_start` would leave an empty run on Home. | Eng, PO | H | S | Change the IPC to `retest_start { build }`. Open the sheet first (focus in the field, Enter = Start retest, Esc = Cancel). Only Start calls `retest_start`; Cancel creates nothing. Apply the same `check(Field::Env, …)` limit as Run setup. | Fix now (part of F16-7) |
| F16-P2-5 | The retest report goes to `<date>/TC-014_2/` with the same file name as the first run (`…_Failed_…`). Nothing in the folder or the file name says which one is the retest. | QA lead, auditor | L | S | Later: add "Retest" to the folder leaf (`TC-014_retest`) or offer a `{retest}` token (AC-M13.R1). | Later |

### Updated top 5

1. **F16-1 + F16-2: a fresh retest header.** Build cleared (and `commit_sha`). Tester from Settings. Current app version, schema version and OS. Keep the case, Jira key, base URL, browser and test account. Fix the mock (keep `test_data`) and add a Rust test that checks every carried field.
2. **F16-7 + F16-P2-4: the Build sheet before the bar.** `retest_start { build }`; Cancel creates nothing.
3. **F16-3: the link is visible in the app** (Home row, Review header, Done, a "Retest" tag in the bar).
4. **F16-4 + F16-5 + F16-P2-2: the report and Jira describe the retest.** A readable "Retest of" line in the report. In Jira, a retest line and the build.
5. **F16-P2-1: quick-run retests get step names** from the earlier result.

### Docs impact (new Fix-now items)

| Item | Docs to change when it is fixed |
| --- | --- |
| F16-P2-1 quick-run step names | USER-GUIDE quick-run section and §7 Done ("Retest of a quick run names each step from the last result"). PRD Glossary "Retest". CHANGELOG. test-plan: a new S5 row (quick-run retest). |
| F16-P2-2 build in the Jira comment | USER-GUIDE §9 "What gets sent to Jira". `docs/dev/spec-bar-and-review-edit.md` J2 step 4 comment lines. PRD J step 5 ("environment: build, base URL, browser, OS"). CHANGELOG. test-plan (Jira comment test, including empty parts left out). |
| F16-P2-3 ended-run guard | ipc-contract `retest_start` row (a new error, "Finish this run before you retest it"). CHANGELOG. test-plan (Rust test). |
| F16-P2-4 Build sheet / `retest_start { build }` | ipc-contract `retest_start` (the `build` argument). USER-GUIDE §7 (the sheet; re-take `done.png` and the F16 clip). PRD SCR-06, AC-S05.1, Glossary "Retest". CHANGELOG. test-plan: rewrite ★ U1-1c so it runs against the Rust rule, not the mock (build typed in the sheet, Cancel creates no run). |
| F16-9 label (decided) | Update the tests that assert the old label: `ui-tests/tests/k-fixes2.spec.js:143` and `review-export.spec.js`. Update the PRD Glossary and S5 title, USER-GUIDE §7, and SCR-06. |

### Final ranked Fix-now list (for the fixers)

| Rank | Item(s) | Where |
| --- | --- | --- |
| 1 | F16-1, F16-2: a fresh retest header (clear the build and `commit_sha`; tester from Settings; current `app_version`, `schema_version` and `os`). Mock keeps `test_data`. Rust test for the carried-over fields. | `testmate-core/src/run.rs` `retest_header` (pass the tester, OS and version in, or build the header in `session.rs` `retest`), `mock-backend.js` `retest_start` |
| 2 | F16-7 + F16-P2-4: the Build sheet, `retest_start { build }`, Cancel creates nothing | `ui/index.html`, `ui/app.js` `#retest`, `commands/review.rs`, `session.rs` `retest`, mock |
| 3 | F16-9 + F16-10: label "Retest this case", hint "Starts a new run of all N steps, linked to this one." under the button row, `aria-describedby` | `ui/index.html`, `ui/app.js` `showDone`, tests |
| 4 | F16-3: `retestOf` (plus the earlier run's start time and result) on `RecentRun` and `RunView`; shown on Home, Review, Done and the bar | `session.rs`, `ui/app.js` |
| 5 | F16-4: a readable "Retest of" line in the report, with the deleted-earlier-run case | `export/pdf.rs`, `export/docx.rs` |
| 6 | F16-5 + F16-P2-2: a retest line and the build (base URL, browser) in the Jira comment | `testmate-core/src/jira.rs` `CommentInput`/`build_comment`, `jira/flow.rs` `comment_for` |
| 7 | F16-P2-1: quick-run retest step names from the earlier result | `run.rs` `retest_header` |
| 8 | F16-6 + F16-P2-3: Retest from Review for ended runs only; refuse an active run in the backend | `ui/app.js` Review header, `run.rs`/`session.rs` |

Later: F16-8, F16-11, F16-12, F16-13, F16-P2-5.

## Screen batch B fix status (19 Dec 2026)

| ID | Status | Notes |
| --- | --- | --- |
| F16-1 / F16-2 | Fixed | Fresh header: build and `commitSha` cleared (or the sheet's build), tester from Settings, current app version, schema and OS. Core test `retest_header_clears_the_build_and_keeps_the_rest`; session test for the sheet build and Settings tester. |
| F16-3 | Fixed | `RecentRun.retestOf`; `retest_info`; Retest tag on the bar, "Retest of the run of … (Failed)." in Review and Done, "Retest" on the Home row. |
| F16-4 | Fixed | Report "Retest of: the run of … (Failed) · run ID …", or "(earlier run not on this computer)". |
| F16-P2-2 | **Fixed** (Jira batch) | `CommentInput` `build`, `base_url`, `browser`; one line each, empty ones left out (`build_comment`, core test `adf_comment_has_marker_and_no_empty_text`) |
| F16-5 | **Fixed** (final sweep) | `CommentInput.retest_of`, filled by `comment_for` from `Engine::retest_label`: "Retest of the run of 18 Dec 2026, 14:05 (Failed) · run ID …"; none for a first run. Tests: core `adf_comment_has_marker_and_no_empty_text`, desktop `retest_comment_names_the_earlier_run` |
| F16-6 / F16-P2-3 | Fixed | Review-header "Retest this case" for an ended run with a Fail or Blocked step; the backend refuses an active run ("Finish this run before you retest it."). |
| F16-7 / F16-P2-4 | Fixed | Build sheet before `retest_start {build}`; Enter starts, Esc/Cancel create nothing. |
| F16-9 / F16-10 | Fixed | "Retest this case"; hint "Starts a new run of all N steps, linked to this one." under the button, `aria-describedby`. |
| F16-P2-1 | Fixed | A quick-run retest keeps the step names; the earlier screenshot shows as an "Earlier run" reference in the bar and on Review cards (never saved in the new run). |
| F16-8, F16-11, F16-12, F16-13, F16-P2-5 | Later | As ranked. |

Tests: `batch-b-screens.spec.js` "F16 Retest" (★), `section-k-basics.spec.js` U1-1c, `k-fixes2.spec.js` 5, `review-export.spec.js`. Guide: `guide/videos/F16-retest.*`.

# F12 review: Crash-safe auto-save and Resume (PRD M7)

**Summary.** Every action is written to `session.jsonl` and flushed to disk (`F_FULLFSYNC`) before the app applies it. After a crash, the run shows "In progress" on Home and **Resume** rebuilds it from the log. The core is solid. 400 SIGKILLs at random moments lost 0 committed actions, and a real full disk is now rolled back cleanly. The gaps are at the edges: a damaged first line makes a run vanish, two app instances can write the same run, and the restore and error messages are developer text that disappears after 6 s.

**Why it matters.** Testers trust Testmate with hours of evidence. "Nothing is lost" has to hold at the edges too, and when something is lost, the tester must be told in plain words.

![Resume after a crash: Home shows the run In progress, Resume opens the bar with the restore notice, and the unsaved Fail note on step 2 is back](F12/F12-resume-after-crash.gif)

[Watch the full video (MP4)](F12/F12-resume-after-crash.mp4) · Error path: [disk full on Save, then a retry works (MP4)](F12/F12-disk-full-save.mp4) ([GIF](F12/F12-disk-full-save.gif))

<video controls width="800" src="F12/F12-resume-after-crash.mp4"></video>

Review captures used the mock UI on port 4510 (script `scratchpad/review/f12.js`). An invoke wrapper injected the real backend's texts. The backend crash tests ran in a scratch workspace copy (`qa_f12_*` tests, not committed). They ran twice: first on the code as of 11:50, then again on the working tree after the F10 fix batch changed `storage.rs`/`eventlog.rs` at 11:59.

## Screenshots

| State | File |
| --- | --- |
| Home after a crash: "In progress" + Resume (light / dark) | [01-home-in-progress-light](F12/01-home-in-progress-light.png), [dark](F12/01-home-in-progress-dark.png) |
| Bar right after Resume: nothing says the run was restored | [02-bar-after-resume-light](F12/02-bar-after-resume-light.png), [dark](F12/02-bar-after-resume-dark.png) |
| Torn last line: restore notice as a 6 s green toast on the 480×120 bar | [03-recovered-toast-bar-light](F12/03-recovered-toast-bar-light.png), [dark](F12/03-recovered-toast-bar-dark.png) |
| Longest notice (2 damaged lines + newer-version events): 4 lines, covers the title | [04-recovered-long-notice-light](F12/04-recovered-long-notice-light.png) |
| 6.5 s later: the notice is gone, with no way to read it again on the bar | [05-notice-gone-after-6s-light](F12/05-notice-gone-after-6s-light.png) |
| Same notice when opened via Review: a note that stays | [06-review-recovered-note-light](F12/06-review-recovered-note-light.png), [dark](F12/06-review-recovered-note-dark.png) |
| Draft survived the crash: "Your unsaved note is back." | [07-draft-back-after-crash-light](F12/07-draft-back-after-crash-light.png), [dark](F12/07-draft-back-after-crash-dark.png) |
| Non-disk-full write error (permission denied): raw path + "os error 13" over the bar | [08-save-failed-io-error-bar-light](F12/08-save-failed-io-error-bar-light.png), [dark](F12/08-save-failed-io-error-bar-dark.png) |
| Disk full on a status save (current code): the text says "to keep capturing" | [08b-save-failed-disk-full-bar-light](F12/08b-save-failed-disk-full-bar-light.png), [dark](F12/08b-save-failed-disk-full-bar-dark.png) |
| Capture under 20 MB free: the guard message | [09-capture-disk-guard-light](F12/09-capture-disk-guard-light.png) |
| Resume of a run whose first line is damaged: "The log does not start with runStarted." | [11-resume-error-home-light](F12/11-resume-error-home-light.png) |
| Keyboard: focus ring on Resume (6th Tab stop) | [12-focus-resume-light](F12/12-focus-resume-light.png) |
| Long title + two "In progress" runs, with no progress or last-saved time | [13-long-title-two-in-progress-light](F12/13-long-title-two-in-progress-light.png), [dark](F12/13b-long-title-two-in-progress-dark.png) |
| Windows: same row | [14-home-in-progress-win-light](F12/14-home-in-progress-win-light.png) |

## Backend crash tests (scratch copy, real files)

| Test | Old code (11:50) | Current working tree |
| --- | --- | --- |
| A. Last line cut in half (torn write) | Line dropped, notice "1 damaged line was dropped… (line 6); 5 saved actions before it are back.", everything else restored | Same |
| B1. Line 3 (step 1 Pass) damaged in the middle | Step 1 silently back to Not run. The notice gives a line number, not the step | Same |
| B2. Line 1 (runStarted) damaged | **Run gone from Home** (`list_runs` skips it). Resume error: "The log does not start with runStarted." The 2 images stay hidden on disk | Same |
| C. Empty `session.jsonl` / 4 KB of NUL bytes at the end | Empty: run gone, no message. NUL tail: dropped as 1 line, all restored | Same |
| D. Failed append left half a line, then the tester carried on | **Next committed action lost on restart** (glued to the fragment) | Fixed: `glued_tail` recovers it |
| E. Real full disk (4 MB HFS+ disk image), free space, carry on | Partial line left, raw "No space left on device (os error 28)". After freeing space, a Pass that returned OK was **lost on restart** | Fixed: write rolled back, disk-full text shown, the later Pass survives restart, no damaged line |
| F. Two engines (two app windows) on one run | Both writes OK, both use seq 6, window A shows Pass and B shows Fail, restart shows the last writer | Same |
| G. Commit latency (fsync per action) | p50 4.0 ms, p95 4.2 ms | p50 3.0 ms, p95 4.1 ms |
| H. Kill loop: child process committing captures/drafts/statuses, SIGKILL after 150–750 ms | 250 kills: 0 committed actions lost, 0 torn tails, 0 open failures; 3 `.tmp` left in images/, 1 orphan PNG | 150 kills: same (0 lost; 2 `.tmp`) |

## Persona findings

**Product owner (PM, team lead)**
- Works: the core promise holds. After 400 random kills, nothing that was confirmed was lost. Drafts survive. Resume is one click and is fast (24–26 ms to the bar in the mock).
- Problems:
  - A run with a damaged first line silently disappears (B2, C), which breaks "no silent data loss".
  - Two instances can both write a run (F).
  - Home gives no "you have an unfinished run" moment, and the row shows no progress (01, 13). PRD SCR-01's Resume banner was already moved to Later in F02-14 (Export as is / Discard).
- Value ideas: on an unfinished row, show "Step 3 of 5 · 2 screenshots · last saved 08:47", so the tester knows what Resume brings back.

**UI designer (visual, UX writer, accessibility)**
- Works:
  - Resume has a clear primary style, an `aria-label` that includes the run title, and a visible focus ring (12).
  - The toast is `role=status aria-live=polite`.
  - Review keeps the notice as a note (06).
- Problems:
  - The restore notice uses developer words ("damaged line", "line 6", "saved actions"). It also says "before it" even when the damage is in the middle (04).
  - It uses the green success colour for a warning, covers the bar title and progress for 6 s, then is gone (03–05).
  - Write errors show a full app-data path and "os error 13" and cover the title. They start with "The step could not be saved" even for a draft or a capture (08).
  - The disk-full text says "to keep capturing" for a status save (08b).
  - "The log does not start with runStarted." (11).
- Ideas: one restore sentence in tester words, a warn style, and an OK button. Put paths behind "Details".

**Engineer (frontend, backend, performance, security)**
- Works:
  - The pipeline is check → append + fsync → apply.
  - Images are written temp → fsync → rename before their event.
  - `open()` repairs the log through an atomic rewrite.
  - Unknown future events are skipped and counted.
  - The F10 batch added rollback of torn writes, fresh-line-after-fragment, glued-event recovery and `AppError::DiskFull` mapping. E and D now pass on a real full disk.
- Problems:
  - `list_runs` uses `Run::replay(..).ok()?`, so an unreadable header drops the run (session.rs `list_runs`).
  - There is no single-instance guard: no `tauri-plugin-single-instance` in Cargo.toml, so there is no file lock on the run. A second launch also tries to register the same global hotkeys.
  - `with_notice` keeps the restore notice and drops the "Hotkey in use by another app" warning on Resume.
  - Killed image writes leave `.step-…png.<uuid>.tmp` files that are never cleaned (H).
  - The repo has no automated test for AC-M07.1 ("1,000 random kills").
  - EC-6.05 (antivirus lock: retry 3 times) and EC-6.03 (sleep pause) are not built.
- Performance: an fsync per action costs about 3–4 ms, which is fine for one action per keypress. Opening a 6,206-line log takes about 25 ms (debug build).

**QA (functional, exploratory, basics checklist)**
- Basics checklist:
  - No silent data loss: fails for B2/C.
  - An error message for every failure: present, but raw (08, 11).
  - Behaviour on restart: passes.
  - Uniqueness, one writer per run: fails (F).
  - Keyboard: passes (6 Tabs to Resume; focus goes to the bar title after Resume).
- Problems:
  - The draft is only discoverable if the tester goes back to that step and presses Fail (07). Nothing on the bar says that step 2 has an unsaved note.
  - There is no UI test for crashed run → Resume → notice → draft. The mock now has `crashedRun`.

**Real users**
- **New tester:** "1 damaged line was dropped… 5 saved actions before it are back" reads like something broke, and they cannot tell what. They also miss it if they look away for 6 s.
- **Senior tester:** resumes at step 3 and forgets the half-written Fail note on step 2 (07). They want progress on the Home row.
- **QA lead / auditor:** a run that silently vanishes (B2) is an evidence-integrity problem. They also want to know which change was skipped (B1 names a line, not the step).
- **IT admin:** two instances writing one run on shared machines; raw app-data paths in messages (08).
- **Developer reading the report:** unaffected when nothing is damaged; a skipped change is invisible in the report.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F12-1 | A damaged first line or an empty log makes the run vanish from Home with no message. The images stay hidden in app data. Resume says "The log does not start with runStarted." (B2, C, 11) | PO, QA, Auditor, Eng | H | M | `list_runs` keeps an unreadable run as a row: "This run can't be restored (its save file is damaged). Show files · Delete", with the date and screenshot count from the folder. Friendly error text for `open`. Later: write a `run.json` header copy at start so replay can rebuild | Fix now |
| F12-2 | Two app instances can open and write the same run: duplicate seq, each window shows a different status, the last writer wins (F) | Eng, IT admin, QA | H | S | Add `tauri-plugin-single-instance` (free): a second launch focuses the existing window and exits | Fix now |
| F12-3 | The restore notice is developer text ("damaged line", "line 6", "saved actions before it", wrong for mid-log damage). It is green, covers the bar title for 6 s and can't be read again (03, 04, 05) | UI writer, New tester, PO | M | S | "Run restored after an unexpected close. 1 change could not be read and was skipped; everything else is back." Warn style with OK, kept until dismissed. Review note unchanged | Fix now |
| F12-4 | Any non-disk-full write error shows the full app-data path and "os error 13". It starts with "The step could not be saved" for every action and covers the bar title (08) | UI writer, IT admin, Eng | M | S | "Couldn't save that change: no permission to write to Testmate's data folder. Nothing before it was lost. Try again." Map common kinds (permission, read-only, not found); path only in the app log | Fix now |
| F12-5 | The disk-full text says "free space to keep capturing" for status, note and draft saves (08b) | UI writer | L | S | Use a neutral text: "Disk almost full: free some space, then try again. Nothing was lost." | Fix now |
| F12-6 | A draft restored after a crash is invisible: Resume lands on step 3, and the step 2 note appears only on going back and pressing Fail (07) | Senior tester, QA, PO | M | S | Add "Your unsaved note on step 2 is kept." to the restore notice, and a small "Draft" chip on the bar for a step with a draft | Fix now |
| F12-7 | An unfinished Home row shows no progress or last-saved time; two "In progress" runs look alike (01, 13) | PO, Senior tester, QA lead | M | S | Meta for active rows: "Step 3 of 5 · 2 screenshots · last saved 08:47"; active rows first | Fix now |
| F12-8 | The restore notice replaces the "Hotkey in use by another app" warning on Resume (`with_notice` keeps the first) | Eng, Senior tester | L | S | Join both messages (or show the hotkey one as a second toast) | Fix now |
| F12-9 | No UI test for crashed run → Resume → notice → draft | QA | M | S | Playwright spec using mock `crashedRun` plus a notice/draft flag | Fix now |
| F12-10 | A damaged line in the middle silently reverts that change (step 1 Pass → Not run); the notice names a line, not the step (B1) | Auditor, QA lead | M | M | A lenient parse of `type`/`stepId` from the bad line names the step ("the Pass on step 1 could not be read"); list it in Review | Later |
| F12-11 | Killed image writes leave `.tmp` files (5 in 400 kills) and rare orphan PNGs that are never cleaned | Eng, IT admin | L | S | On run open, remove `images/.*.tmp`; ignore orphans in the report (already done) | Later |
| F12-12 | AC-M07.1 (1,000 random kills) has no automated test | Eng, QA | M | M | Turn the scratch kill loop (child test process + SIGKILL, check the committed seq is in the log) into an `#[ignore]` test run in CI nightly | Later |
| F12-13 | EC-6.05 (antivirus lock: retry 3 times) and EC-6.03 (sleep pauses the run) are not built | Eng, PO | M | M | Retry `append_line` 3× on sharing-violation errors on Windows; record sleep/wake as a pause event | Later |
| F12-14 | Launch with an unfinished run is quiet: no top banner or prompt. PRD SCR-01 / EC-1.10 promise a Resume banner (Export as is / Discard already moved to Later in F02-14) | PO, New tester | M | S | Owner: is a simple top banner "You have an unfinished run: TC-014 · Resume" in v0.9, or does the row (with F12-7) suffice? | Owner decision |
| F12-0 | (Verified) A failed append left half a line, and the next action that returned OK was lost on restart, on a real full disk | Eng, QA | H | — | Fixed in the working tree by the F10 batch (rollback, fresh line, `glued_tail`, `AppError::DiskFull`). Re-verified with the disk-image test (E) and the fragment test (D) | Done (uncommitted) |

## Metrics

| Metric | Value |
| --- | --- |
| Resume click → bar visible (mock) | 24 ms light, 26 ms dark |
| Invokes for one Resume | `run_resume` 1, `run_view` 1 |
| Tab stops to Resume on Home | 6; focus after Resume: `#bar-title` |
| Commit latency, one action (append + `F_FULLFSYNC`, debug build, this Mac) | p50 3.0 ms, p95 4.1 ms, max 6.8 ms |
| `list_runs` / `open` on a 6,206-line log (debug) | 25 ms / 26 ms |
| SIGKILL rounds (old + current code) | 400; committed actions lost 0; torn tails 0; open failures 0; `.tmp` leftovers 5; orphan PNG 1 |
| Real full disk (4 MB HFS+ image) | Old: committed Pass lost after freeing space. Current: rolled back, text "Disk almost full…", no damaged line |
| Restore toast on the bar | 472×43 px (2 lines) to 472×60 px (4 lines) of a 120 px bar, visible 6 s |
| Media | Resume MP4 68 KB (13 s), GIF 549 KB (800 px); disk-full MP4 21 KB, GIF 195 KB (480 px) |

## Docs impact (for the fixers)

| Fix-now item | Docs to change when fixed |
| --- | --- |
| F12-1 unreadable run row | USER-GUIDE §5 "If the app or the computer crashes" (what a "can't be restored" row means, Show files) and FAQ "What happens if my laptop crashes mid-run?"; PRD AC-M07.N1 / EC-6.02 (header damage case) and SCR-01 row states; CHANGELOG Unreleased; ipc-contract (`RecentRun.state` new value, e.g. `damaged`, plus the Show files command); test-plan AC-M07.N1 row (★ damaged first line, empty log) |
| F12-2 single instance | USER-GUIDE FAQ (opening Testmate twice focuses the open window); PRD Appendix E write safety / basics invariants (one writer per run); CHANGELOG; test-plan (second launch focuses the first; manual check); README/CONTRIBUTING dependency list if it lists plugins |
| F12-3 restore notice copy + persistence | USER-GUIDE §5 crash section (quote the new sentence; the GIF/MP4 `F12-resume-after-crash` must be re-recorded); PRD AC-M07.N1 wording "the tester is told what was recovered"; CHANGELOG; test-plan AC-M07.2/.N1 row; ipc-contract if `RunView.notice` gains a kind/severity |
| F12-4 write error copy | USER-GUIDE troubleshooting/errors table; PRD error-copy list (Appendix copy / EC-6.05); CHANGELOG; test-plan (error-copy row); ipc-contract error strings if listed |
| F12-5 neutral disk-full text | USER-GUIDE disk-full mention (EC-1.08) and screenshots that show the text; PRD EC-1.08 copy; CHANGELOG; test-plan EC-1.08 row; mock `DISK_FULL` constant in ui-tests/tests/mock-backend.js |
| F12-6 draft cue after Resume | USER-GUIDE "Drafts: your text is never lost" (§5) and the crash section; PRD U3 / EC-5.11; CHANGELOG; test-plan U3-1 row |
| F12-7 progress on active rows | USER-GUIDE Home / Recent runs section and its screenshot plus `F02-home` clip; PRD SCR-01; CHANGELOG; ipc-contract `RecentRun` (new fields `cursor`, `lastSavedAt`); test-plan Home rows |
| F12-8 joined notices | CHANGELOG; test-plan (Resume with a hotkey conflict shows both) |
| F12-9 Resume UI test | test-plan (new row under AC-M07.2: UI ★ crashed run → Resume → notice → draft); ui-tests mock header if a flag is added |

## Pass 2 (independent)

Second reviewer, 19 Dec, 12:10–12:45. Method: the PRD M7 section and EC-6.xx, then `eventlog.rs`, `storage.rs`, `session.rs` (`open`, `list_runs`, `export_with`) and `ui/app.js` (notice, toast, Resume), and only then the pass-1 doc. UI probes ran on the mock at port 4525 (script `scratchpad/review/p2f12.js`, results in `p2f12-results.json`). The backend tests ran in a fresh scratch copy of the working tree as of 12:10 (`scratchpad/f12p2/wcopy`, tests in `scratchpad/f12p2/qa_f12p2_tests.rs`, not committed). They included all of pass 1's `qa_f12_*` tests again.

PO decisions already made, not re-opened here: (1) no separate Resume banner in v0.9. The Home row shows progress and a prominent Resume (F12-7), and the banner stays Later, as in F2. (2) A second app instance is prevented with the free `tauri-plugin-single-instance`, which focuses the existing window (F12-2).

### Crash tests, pass 2 (current working tree)

| Test | Result |
| --- | --- |
| Pass-1 A–G again | Same as pass 1: A torn last line restored with notice; B1 mid-line damage silently reverts step 1; B2/C damaged first line or empty log: run gone from Home; D fragment then carry on: OK; E real full disk (4 MB HFS+ image): rolled back, later Pass survives restart; F two engines: seqs `…5, 6, 6`; G p50 3 ms per commit, 6,206-line log opens in 26 ms |
| H kill loop (mixed actions), 100 more SIGKILLs | 0 committed lost, 0 torn tails, 0 open failures, 0 `.tmp` this time (95 images) |
| **Crash during a Review edit**: 60 SIGKILLs during edit name / correct status / remove + restore image / delete + restore step on an ended run | 369 commits, 0 lost, 0 torn, 0 damaged lines, the ended run never came back as active |
| **Crash during a draft save**: 60 SIGKILLs during ~4,600-char Tamil + emoji drafts (11 KB lines) | 4,347 commits, 0 lost, the restored draft was never older than the last committed one, 0 torn tails |
| **Power loss: log cut at every byte offset of the last 3 lines** (1,099 cuts; lines hold Tamil, Arabic and emoji text) | 0 open errors, event count always right, notice exactly when a partial line was left, log always repaired, the next action always survived the next restart. **But 60 of 1,099 cuts (every cut inside a multi-byte character) made the run disappear from Home** → P2-1 |
| **Crash during export**: 80 SIGKILLs at 40–1,440 ms into one export (one export takes ~330 ms in debug) | 54 kills after the export finished: fine. **25 kills before `exportDone`**: a half export folder `TC-014` was left behind, holding the `.export-in-progress` marker and copied images, sometimes with a complete PDF + DOCX but no manifest. Home shows "Ended". The retry writes v1 into a second folder, `TC-014_2`; the first folder is never cleaned. **1 kill between `exportDone` and the manifest**: Home shows "Exported", and Verify files says "This isn't a run folder" until the next export → P2-4 |
| Old-format glued event, open twice | First open shows the glued Pass (step 4). The repair rewrite drops that whole line, so **after the next restart step 4 is Not run again** (seqs on disk `…5, 6, 8`) → P2-2 |
| Big log: 500 long drafts (5.5 MB) | `list_runs` 21 ms, `open` 20 ms (debug): fine |

### Verification of pass 1

| ID | Verdict | Evidence / note |
| --- | --- | --- |
| F12-0 | Confirmed, with a caveat | D and E pass again on the current tree. But the glued event that `glued_tail` recovers is dropped by `open()`'s repair rewrite, so it survives only until the next restart (P2-2) |
| F12-1 | Confirmed, **underrated** | B2/C re-run: same. There are more ways to vanish: an unreadable `session.jsonl` (permission) is also hidden, and so is a log cut inside a multi-byte character (P2-1). All come from `list_runs`'s `.ok()?` |
| F12-2 | Confirmed | F re-run: duplicate seq 6, A shows Pass, B shows Fail. PO decision: single-instance plugin. Fix now |
| F12-3 | Confirmed, **underrated (M → H)** | The notice lasts much less than 6 s. The first Pass changes the step and `renderBar` hides the toast (0.3 s in the probe, [pass2-notice-wiped-by-first-pass](F12/pass2-notice-wiped-by-first-pass.png)). The first capture replaces it with "Saved Fig 3.1" ([pass2-notice-replaced-by-capture-toast](F12/pass2-notice-replaced-by-capture-toast.png)). Pass 1 said Review "keeps the notice as a note that stays". **Wrong**: any Review action returns a view with `notice: null` (`view_of` sets `None`), so the note is gone after the first edit ([pass2-review-note-gone-after-edit](F12/pass2-review-note-gone-after-edit.png)). AC-M07.N1 "the tester is told" is barely met |
| F12-4 | Confirmed | `log_error` → `AppError::Log(e.to_string())` puts in the path and the OS text. The Resume of an unreadable log shows a raw `…/session.jsonl: Permission denied (os error 13)` too |
| F12-5 | Confirmed | E re-run: the draft saves and the capture on a full disk both get "free space to keep capturing" |
| F12-6 | Confirmed | `ui/app.js:1222`: the draft line only appears inside the panel |
| F12-7 | Confirmed | Accessibility tree of the row: "Place an order as a guest TC-014 · 19 Dec 2026, 08:30 IST · In progress": no progress, no last-saved time. By the PO decision this row now replaces the banner, so it is the main "you have unfinished work" cue |
| F12-8 | Confirmed | `commands/mod.rs` `with_notice` keeps the first notice |
| F12-9 | Confirmed, **narrowed** | `ui-tests/tests/k-fixes4.spec.js` §3 already covers crashed run → Resume → bar → capture. Still missing: the notice (and that it stays), the draft, and Review after an edit |
| F12-10 | Confirmed | B1: step 1 back to Not run, and the notice names "line 3" |
| F12-11 | Confirmed (rare) | No cleanup code anywhere (`storage.rs` only asserts none are left after a success). 0 leftovers in 100 more kills |
| F12-12 | Confirmed | No such test in the repo |
| F12-13 | Confirmed | No retry on sharing violations and no sleep handling in `storage.rs` / `session.rs` |
| F12-14 | Closed by the PO | Banner → Later; the row (F12-7) and a prominent Resume carry it in v0.9 |

Totals: 15 items. 11 confirmed as rated, 3 re-rated (F12-1 and F12-3 underrated, F12-9 narrowed), 1 closed by a PO decision. Pass 1 had one claim wrong: "the Review note stays" (folded into F12-3).

### New findings (pass 1 missed these)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F12-P2-1 | **A power loss or crash while a non-Latin note or step name is being written hides the run from Home for good.** `list_runs` reads the log with `std::fs::read_to_string`, which fails on a cut inside a multi-byte UTF-8 character (Tamil 3 bytes, emoji 4), so the run is skipped. `open()` reads with `from_utf8_lossy` and would restore it fine, but it is only reachable from Home. 60 of 1,099 cut points (all the non-ASCII ones) hit this. `load_run`, `output_of`, `prepare_delete` and `recover_exports` use the same strict read | Real user (Tamil/Arabic tester), QA lead, Eng | H | S | Read bytes + `String::from_utf8_lossy` in `list_runs`, `load_run`, `output_of`, `prepare_delete` (one shared `read_log_text(dir)` helper). ★ test: cut the log inside a Tamil character → the run is listed and Resume restores it with the notice (fails on today's code) | Fix now |
| F12-P2-2 | **The log repair throws away an event it just recovered.** `open()` rewrites the log without every dropped line, including a line that `glued_tail` took an event from. The first Resume shows the change; the next restart loses it, silently (seq gap). Hits logs written by earlier dev builds (before the F10 append fix) and the two-instance race | Eng, Auditor | M | S | In the repair, write the recovered event (re-serialised, or the slice from the `{"seq":` offset) in place of the damaged line. ★ test: glued line → open → restart → the event is still there | Fix now |
| F12-P2-3 | The restore notice is lost on the tester's first action. A step change hides the toast and the first capture replaces it (bar). In Review, the first edit clears the note (`view_of` sets `notice: None`). Re-rates F12-3; pass 1 had the Review half wrong | New tester, Auditor, UI writer | H (with F12-3) | S | Keep the notice in engine state until the tester dismisses it (`notice` returned by every view of that run until `run_notice_dismiss`). On the bar: a warn toast with OK that is not hidden by a step change or a capture (queue the capture toast after it). In Review: the note stays until OK. Do it together with the F12-3 copy change | Fix now (merge with F12-3) |
| F12-P2-4 | **A crash during export leaves a half export folder that the app forgets.** If the kill comes before `exportDone`, folder `TC-014` keeps the marker, the copied images and sometimes a complete PDF + DOCX, but no manifest. Home says "Ended", and the retry exports v1 into `TC-014_2`, so two folders exist and the first one looks like a real report. If the kill comes after `exportDone` but before the manifest, Home says "Exported" and Verify files says "This isn't a run folder". `verify.rs` checks the manifest before the in-progress marker, so the existing "export didn't finish" message is never shown. Breaks the basics rule "every marker is recoverable" | QA lead, Auditor, Real user, Eng | M | M | (1) `verify`: check `.export-in-progress` before the manifest → the "unfinished" text (S). (2) At start, `recover_exports` also finishes runs whose `last_export` folder still has the marker (write the manifest, remove the marker) (S). (3) Before writing, log the chosen folder/stem (e.g. an `exportStarted {folder, stem}` event, or reuse a folder of this run that has a marker and no manifest), so a retry reuses it and overwrites the half files instead of making `_2` (M). ★ test: crash before `exportDone` → retry → one folder, Verify OK | Fix now |
| F12-P2-5 | In forced colours (Windows High Contrast) the toast has no border, so the notice text runs into the bar and hides the step title with no boundary ([pass2-bar-notice-forced-colors](F12/pass2-bar-notice-forced-colors.png)) | UI designer (a11y) | L | S | `@media (forced-colors: active) { #toast { border: 1px solid CanvasText } }`; part of the F12-3 restyle | Fix now (with F12-3) |
| F12-P2-6 | `lastNotice` in `ui/app.js` is global. A second run whose notice text is the same (e.g. "1 damaged line… (line 6)…") shows no toast | QA | L | S | Key it by run ID, or drop it once the notice is kept in engine state (P2-3) | Later |

Checked and fine: a double-click on Resume makes 1 `run_resume` (with a 400 ms backend delay). Resume has accessible name "Resume Place an order as a guest". The Resume error is `role=alert`. Tamil and Arabic (RTL, `direction: rtl`) titles wrap with no horizontal overflow at 200% zoom (460×360). Windows labels on the bar are unchanged by Resume. Cross-reference, not F12: `draftSaver` still sets `sent` before the call succeeds and swallows errors (`ui/app.js:1252–1255`, an F10 item), so a draft save that fails on a full disk is never retried.

### Updated top 5

1. **F12-P2-1**: a crash mid-write of non-Latin text hides the run (S, one helper).
2. **F12-1**: an unreadable run must still show as a row (damaged header, empty or unreadable log).
3. **F12-2**: single instance (PO: `tauri-plugin-single-instance`).
4. **F12-3 + P2-3 (+ P2-5)**: a restore notice in tester words that stays until OK, on the bar and in Review.
5. **F12-P2-4**: crash-during-export recovery (verify order, finish at start, reuse the folder).

### Docs impact for the new Fix-now items

| Item | Docs to change when fixed |
| --- | --- |
| F12-P2-1 | CHANGELOG Unreleased (Fixed: a run could vanish from Home after a crash while saving non-Latin text); PRD EC-6.02 (the cut can split a character; the run still opens) and the basics invariant "no silent data loss"; test-plan AC-M07.N1 row (★ cut inside a multi-byte character → listed + restored) |
| F12-P2-2 | CHANGELOG; PRD EC-6.02a (a recovered glued event is kept by the repair); test-plan F10 torn-append row (★ glued → open → restart keeps it) |
| F12-P2-3 (with F12-3, P2-5) | USER-GUIDE §5 "If the app or the computer crashes" (the notice stays until OK; also in Review), and the `F12-resume-after-crash` GIF/MP4 must be re-recorded; PRD AC-M07.N1 ("told" = shown until dismissed); ipc-contract `RunView.notice` lifetime plus the new dismiss command; CHANGELOG; test-plan AC-M07.2/.N1 UI row (notice survives Pass, capture and a Review edit) |
| F12-P2-4 | USER-GUIDE §5 (what happens if Testmate closes during an export: the next start finishes it, and the export again uses the same folder) and the Verify section ("export didn't finish" text); PRD EC-6.01/AC-M08 export atomicity and EC-8.xx (no `_2` folder after a crashed export); ipc-contract if an `exportStarted` event is added (event list in `docs/dev/ipc-contract.md`/log format); CHANGELOG; test-plan (★ crash before `exportDone` → retry → one folder; ★ crash before the manifest → next start writes it; verify marker-first) |

### Final ranked Fix-now list (for the fixers)

| Rank | ID | Fix | Effort |
| --- | --- | --- | --- |
| 1 | F12-P2-1 | Lossy UTF-8 read in `list_runs` / `load_run` / `output_of` / `prepare_delete` (shared helper) + ★ test | S |
| 2 | F12-1 | `list_runs` keeps unreadable runs as a "can't be restored" row (Show files · Delete); friendly `open` error text | M |
| 3 | F12-2 | `tauri-plugin-single-instance`: a second launch focuses the open window and exits | S |
| 4 | F12-3 + F12-P2-3 + F12-P2-5 | Notice in tester words, warn style, kept until OK (engine-held notice + dismiss), not wiped by Pass, capture or a Review edit; forced-colours border | S–M |
| 5 | F12-P2-4 | Verify checks the marker first; `recover_exports` finishes marker-only folders at start; retry reuses the half folder | M |
| 6 | F12-P2-2 | The repair keeps a glued event it recovered + ★ test | S |
| 7 | F12-4 | Map write errors to plain text (permission, read-only, not found); path only in the app log | S |
| 8 | F12-6 | "Your unsaved note on step N is kept." in the notice + Draft chip on the bar | S |
| 9 | F12-7 | Active Home rows: "Step 3 of 5 · 2 screenshots · last saved 08:47", active rows first, prominent Resume (the PO's banner replacement) | S |
| 10 | F12-5 | Neutral disk-full text for non-capture saves | S |
| 11 | F12-8 | Join the restore notice and the hotkey warning | S |
| 12 | F12-9 | Playwright: crashed run → Resume → notice stays after Pass → draft cue; Review note stays after an edit | S |

Later: F12-10, F12-11, F12-12, F12-13, F12-P2-6; banner (F12-14, PO).

## Fix status (F12 fix batch, 19 Dec)

| Rank | ID | Status | Where / note |
| --- | --- | --- | --- |
| 1 | F12-P2-1 | Fixed | One lenient reader: `eventlog::log_text` / `read_log_bytes` (core) and `storage::read_run_log`, used by `list_runs`, `open`, `load_run`, `output_of`, `prepare_delete`. ★ core property test over every cut of the last lines (Tamil, Arabic, emoji); ★ session test: the run is listed and opens at every cut of its last line |
| 2 | F12-1 | Fixed | `list_runs` keeps an unreadable run as `state: "damaged"` (folder date, screenshots on disk); Home row "Unreadable run · Can't open — damaged" with **Show folder** (`run_show_folder`) and Delete; `open` says "This run can't be opened: its save file is damaged…" (damaged header, empty, missing or unreadable log) |
| 3 | F12-2 | Fixed (needs the hands-on check) | `tauri-plugin-single-instance` 2.5.5 (MIT OR Apache-2.0, tauri ≥ 2.12, our pin 2.13.1), registered first in `main.rs`; a second GUI launch focuses the open window; console commands exit before the app is built |
| 4 | F12-3 + P2-3 + P2-5 (+ P2-6) | Fixed | Engine-held notice per run, sent with every view until `run_notice_dismiss`; tester-words copy; warn style with OK on the bar (toasts show above it, Finish stays visible) and in Review; forced-colours border on toast and notice; per run, so P2-6 is gone too |
| 5 | F12-P2-4 | Fixed | Marker names the run; a first-export retry reuses the half folder (no `_2`), stale-marker cleanup of unlogged report versions and `.tmp` files; `recover_exports` finishes marker-only folders at start; Verify checks the marker first |
| 6 | F12-P2-2 | Fixed | `eventlog::repaired` writes the glued event in place of the torn line. ★ core + session tests |
| 7 | F12-4 | Fixed | "Couldn't save that change: <reason>. Nothing before it was lost. Try again." (permission, read-only, folder missing, other); path and OS text to the app log |
| 8 | F12-6 | Fixed | "Your unsaved note on step N is kept." in the notice (active run with a draft) + **Draft** tag on the bar |
| 9 | F12-7 | Fixed | `RecentRun.cursor` / `lastSavedAt`; active rows first; "In progress · Step 3 of 5 · 2 screenshots · last saved 08:47 IST" |
| 10 | F12-5 | Fixed | `AppError::SaveDiskFull`: "Disk almost full: free some space, then try again. Nothing was lost." (captures keep the capture text) |
| 11 | F12-8 | Fixed | `with_notice` joins the restore notice and the hotkey warning |
| 12 | F12-9 | Fixed | `ui-tests/tests/f12-resume.spec.js` (6 ★ tests, all fail on the UI without this batch) |
| — | EC-4.21 (from F08) | Fixed | `captureFailed {reason, region}` event written from `commands/queue.rs` for capture failures (not for run refusals) |
| — | Media | **Fixed** (final sweep) | `docs/guide/videos/F12-resume-after-crash` GIF/MP4 re-recorded with the mock `crashedRun + crashedNotice` scenario: the warning-colour restore notice with OK |

Crash probes re-run on the fixed tree (scratch copy, pass-2 tests): cut at every byte of the last 3 lines (1,080 cuts, Tamil/Arabic/emoji): 0 open errors, 0 missing from Home (was 60), 0 wrong event counts, 0 wrong notices, log always repaired, next action always survived. Glued event: still there after the next restart (seqs 0–8, no gap). Kill during export (80 SIGKILLs): 15 mid-export kills left a marker-only folder; Verify said "This export didn't finish", and every retry wrote into the same folder (1 folder, Verify exit 0; was `TC-014_2`). Kill during Review edits (60): 612 commits, 0 lost, 0 torn, 0 damaged; big Tamil drafts (60): 4,422 commits, 0 lost, 0 torn, restored draft never older. Damaged header / unreadable log: listed (1 row), friendly open error.

Later (unchanged): F12-10, F12-11, F12-12, F12-13; banner (F12-14, PO).

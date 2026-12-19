# F15 — Integrity checksums and Verify run (PRD S3, S3b) — review pass 1

**Summary.** Each export writes `manifest.json` with a SHA-256 for every file. Verify compares a run folder with that list in three places: Recent runs → **Verify files**, **Verify a run folder…**, and the CLI `verify <folder>` (exit codes 0/1/2/3). The core works: the real installed app caught every accidental change we made (edited, deleted, extra, removed-but-back, symlink, `../` path, unfinished export, bad JSON). It is fast, too: 2.9 GB in 1.8 s using 12 MB of memory.

**Why it matters.** This is the only feature an auditor or client uses to trust the evidence (US-14). Gaps here cost trust. The biggest ones: a green "unchanged" verdict next to a red "Differs from Jira", Check against Jira that can't work on an auditor's computer, and a manifest that doesn't record the app version or the times that AC-S03.1 promises.

![Verify in the app: Verify files finds one changed image, Check against Jira, then Verify a run folder… shows all unchanged](F15/F15-verify-app.gif)

[Watch the full video (MP4)](F15/F15-verify-app.mp4)

<video controls width="800" src="F15/F15-verify-app.mp4"></video>

Error flow (wrong folder → unfinished export → right folder): ![Verify errors](F15/F15-verify-errors.gif) [MP4](F15/F15-verify-errors.mp4)

<video controls width="800" src="F15/F15-verify-errors.mp4"></video>

CLI session (real output from the installed app, typed into a terminal-styled page): ![Verify CLI](F15/F15-verify-cli.gif) [MP4](F15/F15-verify-cli.mp4)

<video controls width="800" src="F15/F15-verify-cli.mp4"></video>

## How it was tested

- **UI.** Mock backend through Playwright (Chrome, port 4515). Script: `scratchpad/review/f15.js`. An invoke wrapper returns results shaped like the real backend, using file names from a real TC-014 export.
- **CLI.** The installed app, `~/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence verify <folder>`, run against copies of a real export (`scratchpad/f15/cases/*`). The test copies were: unchanged, image edited, report deleted, extra file, manifest and file both edited, `.export-in-progress`, wrong path, file path, symlink, removed image put back, bad or empty JSON, `manifest.json` as a folder, unreadable file, unreadable folder, case-renamed file, dotfiles, `manifestVersion: 99`, upper-case hashes, a wrong `bytes` value, a 2.9 GB folder (2,002 files) and a 20,000-file folder.
- **Code read.** `crates/testmate-core/src/verify.rs`, `crates/testmate-desktop/src/commands/verify.rs`, `crates/testmate-desktop/src/jira/flow.rs` (`verify_against_jira`), `ui/verify.js`, `crates/testmate-desktop/testmate-verify.cmd`.

### CLI results (installed app)

| Case | Output | Exit | Verdict |
| --- | --- | --- | --- |
| Unchanged | All 6 files are unchanged since export. | 0 | OK |
| One image edited (1 byte) | `Changed images/step-…_2.png` | 1 | OK |
| Report deleted | `Missing …_v2.pdf` | 2 | OK |
| Extra `notes.txt` | `Extra file notes.txt` | 1 | OK |
| Removed image put back | `Removed but still here` | 1 | OK |
| Symlink to a file outside | `Not checked: points outside the folder` | 1 | OK, never read |
| Manifest path `../../../etc/hosts` | Not checked | 1 | OK, never read |
| `.export-in-progress` present | This export didn't finish. Export the run again. | 2 | OK |
| Bad JSON / `{}` | `manifest.json can't be read: missing field \`manifestVersion\` at line 1 column 2` | 2 | Code right; the message is developer jargon |
| `manifest.json` is a folder | manifest.json is not a plain file | 2 | OK |
| **Manifest and PDF both edited (deliberate)** | All 6 files are unchanged | **0** | As documented, but the CLI gives no anchor (no manifest hash printed) |
| **`.hidden-evidence.png`, `.cache/swap.png` added** | All 6 files are unchanged | **0** | Hidden content is ignored (F15-7) |
| **Unreadable file (chmod 000)** | `Missing session.jsonl` | 2 | Exit code right; the label is wrong (F15-9) |
| **Path that doesn't exist** | This isn't a run folder. Choose the folder with manifest.json. | 2 | Misleading; "Choose" is GUI wording (F15-8) |
| File path instead of a folder | the same "isn't a run folder" message | 2 | OK-ish |
| **`manifestVersion: 99`** + unknown field | All unchanged | **0** | A newer format is accepted silently (F15-10) |
| `session.jsonl` renamed to `Session.jsonl` | Missing + Extra | 2 | OK |
| Upper-case hashes in manifest | Unchanged | 0 | OK |
| Wrong `bytes` value | Unchanged | 0 | `bytes` is never checked (Later) |
| No folder / two folders | `Usage: "Testmate QA Evidence" verify <run folder>` | 3 | OK |
| `--verify <f>`, trailing `/`, relative path, spaces + `é` | normal output | 0 | OK |
| `--help`, `--version`, `-V` | usage / `Testmate QA Evidence 0.1.0` | 0 | OK |
| `verfy <f>` | Unknown command + usage | 3 | OK |
| Piped to `head -1` | first line | 0 | OK (no SIGPIPE panic) |

## Screenshots

| State | File |
| --- | --- |
| Home entry points (light / dark) | [01-home-entry-light](F15/01-home-entry-light.png), [dark](F15/01-home-entry-dark.png) |
| Checking… progress | [02-checking-light](F15/02-checking-light.png), [dark](F15/02-checking-dark.png) |
| All unchanged | [03-ok-light](F15/03-ok-light.png), [dark](F15/03-ok-dark.png) |
| One image changed | [04-changed-light](F15/04-changed-light.png), [dark](F15/04-changed-dark.png) |
| Every row state | [05-mixed-all-states-light](F15/05-mixed-all-states-light.png), [dark](F15/05-mixed-all-states-dark.png) |
| Not a run folder | [06-not-a-run-light](F15/06-not-a-run-light.png), [dark](F15/06-not-a-run-dark.png) |
| Unfinished export | [07-unfinished-light](F15/07-unfinished-light.png), [dark](F15/07-unfinished-dark.png) |
| Check against Jira button | [08-jira-button-light](F15/08-jira-button-light.png) |
| Jira: match / differs / not found / error | [match](F15/09-jira-match-light.png), [differs](F15/09-jira-differs-light.png), [differs dark](F15/09-jira-differs-dark.png), [notfound](F15/09-jira-notfound-light.png), [error](F15/09-jira-error-light.png) |
| Keyboard: focus on Close / on Jira | [10-focus-close](F15/10-focus-close.png), [11-focus-jira](F15/11-focus-jira.png) |
| Long path and names | [12-long-names](F15/12-long-names.png) |
| 200% zoom (500×380) | [13-zoom200](F15/13-zoom200.png) |
| Windows path | [14-windows-path](F15/14-windows-path.png) |
| Verify disabled while uploading | [15-home-uploading](F15/15-home-uploading.png) |
| CLI session | [16-cli-session](F15/16-cli-session.png) |

## Persona findings

### Product owner (PM, team lead)
- **Works:**
  - three entry points, as the PRD asks;
  - the honest boundary note ("Edits to both can't be caught here");
  - the exit-code contract matches AC-S3b.1 exactly, and every case in the table above behaves as specified.
- **Problems:**
  - **AC-S03.1 is not met.** `manifest.json` has no app version and no UTC times (fields: `manifestVersion`, `schemaVersion`, `runId`, `reportVersion`, `files`, `removed`). The PRD build status says "Done".
  - Check against Jira is the only answer to deliberate edits, but it can't work on an auditor's computer (F15-2). That weakens the US-14 promise.
- **Ideas:**
  - a one-click "verification receipt" (text or PDF with the folder, time, app version, manifest hash and result) that an auditor can file;
  - show the manifest hash so it can be compared with the Jira comment by eye.

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - problems are sorted first;
  - chips carry text, not only colour;
  - long names wrap ([12](F15/12-long-names.png));
  - dark theme is legible;
  - focus returns to the same row's button after Esc.
- **Problems:**
  - **Contradictory verdict:** a green "All 6 files are unchanged" banner, with a small red "Differs from the record on QA-1423" under the note ([09-jira-differs](F15/09-jira-differs-light.png)). The reverse case reads just as oddly in the video: a "1 changed" banner, then a green "Matches the record on QA-1423". The user can't tell *what* matched.
  - **200% zoom:** the file list collapses to an 8 px strip and no row is visible ([13-zoom200](F15/13-zoom200.png); measured `rowsH: 8.3` with 7 rows). WCAG 1.4.10.
  - The result is **not announced**: `#verify-summary` has no role or live region, the progress live region is emptied, and focus jumps to Close. A screen reader hears "Close, button" and not the verdict (WCAG 4.1.3).
  - The error state ([06](F15/06-not-a-run-light.png)) does not show which folder was checked and has no "Choose another folder…" button. Fixing it takes Close, then the link again (see the errors video).
  - The title is always "Verify a run folder", even when opened from a run's "Verify files". It never names the run.
  - The rows scroller (max 300 px) is not focusable. WKWebView (the Mac app) does not make scrollers keyboard-focusable, so long lists can't be scrolled by keyboard (WCAG 2.1.1).
  - "Verify a run folder…" is a muted link outside the Recent runs card, easy to miss ([01](F15/01-home-entry-light.png)).
- **Ideas:**
  - one verdict line that combines the files result and the Jira result;
  - "Copy result" and "Show in Finder/Explorer" buttons.

### Engineer (frontend, backend, performance, security)
- **Works:**
  - the canonicalized root;
  - no link following (`symlink_metadata`);
  - `safe_path` rejects `..`, `\`, `:` and NUL;
  - NFC matching;
  - streaming hash;
  - progress throttled to 100 ms;
  - stale-answer guard (`openSeq`): we closed during a check and reopened, and the new answer won;
  - a double-click makes one `verify_run` call;
  - one open plus a Jira check = 2 invokes.
- **Problems:**
  - **`verify_against_jira` finds the issue key from the local run store** (`crates/testmate-desktop/src/jira/flow.rs:1004`, `load_run(m.run_id)`). On any other computer (the auditor's) the run isn't there, so it returns `notFound` with `key: ""`. The UI shows the button anyway, because `jiraKey` comes from the folder's `session.jsonl`. It then prints "No upload record found on " with an empty key: `ui/verify.js:120` uses `j?.key ?? result.jiraKey`, and `""` is not nullish.
  - `ignored()` (`crates/testmate-core/src/verify.rs:129`) skips **every** dotfile and dot-folder at any depth. Content hidden in `.cache/` passes as unchanged.
  - A read error during hashing becomes `Missing` (`crates/testmate-core/src/verify.rs:183`).
  - `canonicalize` failure becomes `NotARun` (`crates/testmate-desktop/src/commands/verify.rs:27`), so "folder not found" and "permission denied" are reported as "not a run folder".
  - There is no check of `manifestVersion` against `MANIFEST_VERSION`, so a newer format is verified with old rules and passes.
  - Windows risk (unverified): `testmate-verify.cmd "C:\run folder\"`, with the trailing backslash that PowerShell tab-completion adds, reaches Rust as `C:\run folder"` (MSVC argv rules). It then fails as "not a run folder". Add this to manual K3-4.
- **Performance:**
  - CLI: 2.9 GB in 2,002 files took 1.76–1.83 s with 12 MB peak RSS. That is about 5× faster than `shasum -a 256` (9.8 s) and still faster than 8-way parallel `shasum` (2.6 s).
  - 20,000 small files took 0.50 s at 25 MB RSS.
  - UI (mock): 14 rows render in 156 ms (including the first lazy load of `verify.js`), 2,000 rows in 126 ms, and 20,000 rows in 245 ms with 20,000 `<li>`. Close takes 23 ms and reopen 213 ms.
  - No action needed now. Cold or network folders have no Cancel (K-R3 cut).

### QA (functional, exploratory, basics checklist)
- **Basics:**
  - an error message for every failure: yes, but two are misleading (wrong path, unreadable file);
  - no silent data loss: Verify only reads;
  - keyboard: the Tab cycle stays inside the dialog (Jira ↔ Close), Esc closes, and focus is restored;
  - limits: tested to 20k files;
  - restart behaviour: not applicable.
- **Gaps:**
  - hidden files are ignored;
  - a newer manifest version is accepted;
  - the error state is a dead end;
  - the 200% zoom list is invisible;
  - the empty Jira key.
- **Mock drift:**
  - the mock summary placeholder matches the Rust format;
  - the mock's `verify_against_jira` always returns `QA-1388` and never `key: ""`, so the auditor-machine path is untested.

### Real users
- **Auditor:**
  - "Green 'unchanged' while Jira says 'differs' — which do I write in my finding?";
  - wants the manifest hash and the expected vs found hash for a Changed file;
  - wants a receipt to file;
  - can't run Check against Jira on their own computer.
- **CI engineer:**
  - exit codes are clean and documented;
  - stdout/stderr are split correctly;
  - piping works;
  - but there is no `--json` or `--quiet`: one changed file in a 20k-file run gives 20,001 log lines, and problems are not first (alphabetical order). The summary is last, which is fine.
- **QA lead:**
  - wants one click from the error to "Choose another folder";
  - wants the run name in the title.
- **IT admin:** CLI wording says "Choose the folder…" in a terminal; the path is not echoed.
- **New tester:** Home → Verify files → result is clear in the normal case ([04](F15/04-changed-light.png)).

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F15-1 | Verdict contradicts the Jira check: green "unchanged" + red "Differs"; green "Matches" next to "1 changed" ([09-differs](F15/09-jira-differs-light.png), app video) | UI, Auditor, PO | H | S | After the Jira check, update the banner. Differs → red "manifest.json differs from the upload record on QA-1423: the file list was changed after upload." Match → "manifest.json matches the upload record on QA-1423." Keep the files verdict separate and worded as "Files:" / "Jira record:" | Fix now |
| F15-2 | Check against Jira can't work on another computer: key from the local run store, so it returns `notFound` with `key ""`, and the UI shows "No upload record found on " | Eng, Auditor, PO | H | S–M | In `verify_against_jira`, fall back to the folder's `session.jsonl` upload key (as `VerifyView.jira_key` already does) when `load_run` fails. The marker (runId + version) still anchors it. In the UI, treat `""` as no key. Add a mock `key: ''` scenario | Fix now |
| F15-3 | 200% zoom: file list collapses to 8 px, no rows visible ([13-zoom200](F15/13-zoom200.png)) | UI (a11y) | H | S | `.verify-rows { flex-shrink: 0; min-height: min(120px, 30vh) }`. Add a Playwright check at 500×380 | Fix now |
| F15-4 | Manifest lacks app version and UTC times (AC-S03.1) | PO, Auditor | M | M | Add `appVersion`, `exportedAt` (UTC ISO) and `runStartedAt`/`runEndedAt` with `#[serde(default)]`; show them in Verify ("Exported 18 Dec 2026 14:41 UTC by Testmate 0.1.0") | Fix now |
| F15-5 | Result not announced to screen readers (no live region on the summary; focus jumps to Close) | UI (a11y) | M | S | `role="status"` on `#verify-summary`, or `aria-describedby="verify-summary verify-note"` on the dialog | Fix now |
| F15-6 | CLI gives no offline anchor for deliberate edits | Auditor, CI | M | S | Print `manifest.json SHA-256: <hex>` before the summary (the same hash as the Jira comment). Optional later: `--expect <hex>` → exit 1 on mismatch | Fix now |
| F15-7 | Every dotfile or dot-folder is ignored, so `.cache/x.png` passes as unchanged | Eng, Auditor, QA | M | S | Ignore only OS litter (`.DS_Store`, `._*`, `Thumbs.db`, `desktop.ini`, `.export-in-progress` handled separately); report other dotfiles as Extra file. Writer and verifier share one rule | Fix now |
| F15-8 | Wrong or missing path says "This isn't a run folder. Choose the folder…" with no path; permission denied says the same | IT admin, CI, UI | M | S | Separate errors: "No folder at <path>.", "Can't open <path>: permission denied.", "No manifest.json in <path>." Use "Choose…" wording only in the app | Fix now |
| F15-9 | Unreadable file is labelled Missing | QA, Auditor | M | S | New row state `unreadable` → "Can't read" (exit 2). UI chip + CLI words | Fix now |
| F15-10 | `manifestVersion` newer than supported is accepted silently | Eng, Auditor | M | S | If `manifest_version > MANIFEST_VERSION`, exit 2: "This run was exported by a newer Testmate. Update to verify it." | Fix now |
| F15-11 | Error state is a dead end, folder not shown ([06](F15/06-not-a-run-light.png), errors video) | UI, QA lead | M | S | Show the checked path, and add a "Choose another folder…" button in the error state (picker path only) | Fix now |
| F15-12 | Bad-manifest error is serde jargon ("missing field `manifestVersion` at line 1 column 2") | UX writer, Auditor | L | S | "manifest.json is damaged or not from Testmate." Keep the detail in the app log | Fix now |
| F15-13 | Dialog title never names the run | UX writer, QA lead | L | S | "Verify files — Sign up with email" when opened from a row | Later |
| F15-14 | CLI for CI: no `--json` or `--quiet`; problems not first; 20,001 lines for one change | CI | M | M | `--quiet` (problems + summary) and `--json` (the `verify_run` shape) | Later |
| F15-15 | No receipt or "Copy result" for auditors | Auditor, PO | M | M | "Copy result" (text) now; a signed PDF receipt later | Owner decision |
| F15-16 | Changed rows give no detail (expected vs found SHA, size) | Auditor | L | S | Expand a row to show both hashes and sizes (`bytes` is already in the manifest) | Later |
| F15-17 | Windows trailing-backslash argv (`"C:\run\"` → `C:\run"`) | Eng, IT admin | M | S | Verify in manual K3-4. If confirmed, trim one trailing `"` in `cli()` on Windows | Later (verify first) |
| F15-18 | Rows scroller not keyboard-scrollable in WKWebView | a11y | L | S | `tabindex="0"` on `#verify-rows` when it overflows | Later |
| F15-19 | "Verify a run folder…" is a muted link outside the card | UI, PO | L | S | Move it into the Recent runs card header as a small button | Later |
| F15-20 | No Cancel for slow or network folders | Eng | L | M | Cancel token in `verify_run` (K-R3 cut) | Later |

**Owner decision needed:** F15-15 (receipt / Copy result scope). F15-4 is a manifest format change that is backward compatible, so it is tagged Fix now because the PRD already requires it.

## Metrics

| Metric | Value |
| --- | --- |
| CLI 2.9 GB / 2,002 files (warm cache) | 1.76–1.83 s, 12 MB peak RSS |
| `shasum -a 256` same folder | 9.76 s (1 process), 2.61 s (8 parallel) |
| CLI 20,000 × 10 KB files | 0.50 s, 25 MB peak RSS |
| UI time to result, 14 / 2,000 / 20,000 rows (mock) | 156 / 126 / 245 ms |
| UI close / reopen with 20,000 rows | 23 / 213 ms |
| Invokes: open + Check against Jira | 2 (`verify_run`, `verify_against_jira`) |
| Double-click Verify files | 1 `verify_run` |
| Close during check, reopen | new answer shown (no stale result) |
| Focus after result / after Esc | Close / the same row's Verify files button |
| 200% zoom file-list height | 8.3 px for 7 rows (bug) |
| Media | 27 PNG; app MP4 172 KB + GIF 1.43 MB; errors MP4 173 KB + GIF 1.22 MB; CLI MP4 240 KB + GIF 1.54 MB |

## Docs impact (for the fixers)

| Fix-now item | Docs to change when fixed |
| --- | --- |
| F15-1 verdict + Jira wording | USER-GUIDE §8 (Check against Jira messages, and "What Verify can and cannot prove"); re-take `guide/images/verify.png` and the F15-verify-app clip; ipc-contract K3 (no shape change, copy only); test-plan K3 (new UI case: banner after differs); CHANGELOG Unreleased |
| F15-2 Jira check on another computer | PRD AC-S3b.2 (works on any computer with Jira access, given the folder); USER-GUIDE §8 + Troubleshooting line "Check against Jira only works for runs Testmate uploaded" (clarify that it works on any computer); ipc-contract `verify_against_jira` (key source); test-plan (flow test with no local run; mock `key: ''`); CHANGELOG |
| F15-3 zoom list | test-plan (UI case at 500×380); CHANGELOG |
| F15-4 manifest fields | PRD AC-S03.1 + Appendix E manifest example; USER-GUIDE §7 output table row `manifest.json` and §8; ipc-contract `verify_run` (`appVersion`, `exportedAt` in the answer); test-plan K3; CHANGELOG |
| F15-5 announce result | test-plan (a11y case); CHANGELOG |
| F15-6 CLI manifest hash line | USER-GUIDE §8 "From the command line" (sample output, how to compare with the Jira comment) + re-take the F15-verify-cli clip; PRD AC-S3b.1; ipc-contract CLI section; test-plan; CHANGELOG |
| F15-7 dotfile rule | USER-GUIDE §8 (which OS files are ignored); PRD AC-S3b.1; test-plan K3-3 (the ignored list changes); ipc-contract K3; CHANGELOG |
| F15-8 path errors | USER-GUIDE §8 (error messages); ipc-contract K3 error copy; test-plan; CHANGELOG |
| F15-9 Can't read state | USER-GUIDE §8 result table (new row "Can't read") + exit-code table; PRD AC-S3b.1 (unreadable is already exit 2; add the label); ipc-contract `state` enum (`unreadable`); mock-backend scenario; test-plan; CHANGELOG |
| F15-10 newer manifest | USER-GUIDE §8 (message); PRD AC-S3b.1; ipc-contract error copy; test-plan; CHANGELOG |
| F15-11 error state button + path | USER-GUIDE §8 ("If the folder is not a run folder…" paragraph); test-plan UI case; CHANGELOG |
| F15-12 damaged manifest copy | USER-GUIDE §8 (message); ipc-contract error copy; CHANGELOG |

No extension docs are affected.

## Pass 2 (independent)

**How.** Second reviewer, adversary mindset ("I edited the evidence; can I get a clean verdict?"). CLI: the installed app (`verify <folder>`) on 25 more tampered copies of the real TC-014 export in `scratchpad/p2f15/c/*`. UI: mock on port 4523, script `scratchpad/review/p2f15.js` (output `p2f15-out.json`). Code: `crates/testmate-core/src/verify.rs`, `crates/testmate-desktop/src/commands/verify.rs`, `crates/testmate-desktop/src/jira/flow.rs` (`verify_against_jira`), `crates/testmate-desktop/src/jira/client.rs` (`comments`), `ui/verify.js`, `ui/index.html`. No item had been marked Fixed, so there were no fixes to re-check.

### Adversary results (installed CLI)

| Tampering | Output | Exit | Caught? |
| --- | --- | --- | --- |
| Swap the two PDFs | 2 changed | 1 | Yes |
| Image replaced by a zero-byte file | 1 changed | 1 | Yes |
| Zero-byte extra file | 1 extra | 1 | Yes |
| `touch` the PDFs to 2000-01-01 | All unchanged | 0 | Not a content change (fine; docs should say dates aren't checked) |
| Image replaced by a hard link to an identical outside file | All unchanged | 0 | Same content (fine) |
| 3 KB payload in an extended attribute on `session.jsonl` | All unchanged | 0 | Not checked (docs) |
| Empty folders `secret/deeper` added | All unchanged | 0 | Not checked (docs) |
| FIFO added as an extra | All unchanged | 0 | Silently skipped (docs) |
| `images/` replaced by a symlink to an identical outside copy | Missing + `1 extra: images` | 2 | Yes; but a folder link is labelled "Extra file" |
| **A 690 KB PDF saved as `Desktop.ini`, a PNG as `images/THUMBS.DB`** | All unchanged | **0** | **No**: OS-litter names are ignored whatever their content or case (extends F15-7) |
| `session.jsonl` → `sessiоn.jsonl` (Cyrillic о) | `Missing session.jsonl` + `Extra file sessiоn.jsonl` | 2 | Yes, but the two names look identical (P2-6) |
| **Extra file named `z⏎Unchanged  session.jsonl⏎All 6 files are unchanged since export.`** | the last printed line is the fake "All 6 files are unchanged since export." | 1 | Exit code yes; **a human reading the output is fooled** (P2-2) |
| Extra file name with `ESC[2K ESC[1G` | raw escape sequences reach the terminal and rewrite the line | 1 | Same (P2-2) |
| Extra file `images/evil‮gnp.exe` (U+202E) | shows as `evilexe.png` in the UI and the terminal | 1 | Same (P2-2) |
| **`session.jsonl` replaced by a FIFO** | **no output, still running after 5 s** | — | **Hangs forever** (P2-1) |
| **`session.jsonl` → symlink to a 1 GB file outside the folder** | "Not checked: points outside the folder" | 1 | **The file was read anyway: 1.08 GB peak RSS** (P2-1) |
| Manifest `files: {}` and an empty folder | "All 0 files are unchanged since export." | **0** | No (P2-7) |
| Duplicate `session.jsonl` key in manifest (bogus hash first) | All unchanged | 0 | Last key wins silently (low; the Jira hash covers the bytes) |
| NFC + NFD versions of one name in one folder | could not be made on macOS (APFS, case-sensitive APFS and ExFAT images all refuse the second name) | — | Code read only: possible on NTFS/ext4 (P2-5) |

![Adversary CLI: forged last line, FIFO hang, 1 GB read through a link](F15/pass2-cli-adversary.png)

UI with spoofed names (RLO shows `evilexe.png`; the homoglyph `sessiоn.jsonl` Extra sits under `session.jsonl` Missing): [pass2-spoof-names](F15/pass2-spoof-names.png). Forced colours, dark: [pass2-forced-colors](F15/pass2-forced-colors.png) (chips lose colour and border but keep their words, so OK). Two keys in one check: [pass2-key-mismatch](F15/pass2-key-mismatch.png).

### Verification of pass 1

| ID | Verdict | Note |
| --- | --- | --- |
| F15-1 | Confirmed | `render()` never touches `#verify-summary` after `checkJira()` |
| F15-2 | Confirmed, **with a caveat** | `jira/flow.rs:1004` uses `load_run`; `ui/verify.js` `j?.key ?? result.jiraKey` keeps `""`. Also new: the UI says "Checking QA-9999…" (key from the folder log) and then "Matches the record on QA-1423" (key from the local store), [pass2-key-mismatch](F15/pass2-key-mismatch.png). Caveat for the fix: the folder's `session.jsonl` is attacker-editable, so falling back to it lets a tamperer choose the issue. Use the folder key only when `session.jsonl` verified Unchanged, and always show which issue was checked |
| F15-3 | Confirmed | `ui/styles.css:470` `.verify-rows { max-height: 300px }` with no min-height inside a scrolling flex modal |
| F15-4 | Confirmed | real manifest fields: `manifestVersion, schemaVersion, runId, reportVersion, files, removed` |
| F15-5 | Confirmed, **underrated (M→H for a11y)** | Worse than stated: the live region is the wrong element. `#verify-folder-path` is an `<output>` (implicit `role=status`), so a screen reader announces the folder path, not the verdict; `aria-describedby` points at the boundary note. Fix: `role="status"` on `#verify-summary`, `<output>` → `<p>` for the path |
| F15-6 | Confirmed | `cli()` prints only `cli_text` |
| F15-7 | Confirmed, underrated | also `Thumbs.db` / `desktop.ini` in any case and of any content are skipped (a 690 KB PDF named `Desktop.ini` passes). Ignore them only when they are small and look like the real thing, or report them as "OS file (ignored)" rows |
| F15-8 | Confirmed | `commands/verify.rs:27` maps every `canonicalize` error to `NotARun` |
| F15-9 | Confirmed | `verify.rs:183` `Err(_) => RowState::Missing` |
| F15-10 | Confirmed | and see P2-4: the field the fix would check is filled with the wrong value |
| F15-11 | Confirmed | |
| F15-12 | Confirmed | |
| F15-13 | Confirmed | |
| F15-14 | Confirmed | |
| F15-15 | Decided by the PO | "Copy result" now (folder, verdict, counts, manifest SHA-256, app version, UTC time), the same summary + manifest hash in the CLI; saved receipt Later. Re-tagged Fix now, merged with F15-6 |
| F15-16 | Confirmed | |
| F15-17 | Confirmed by rule | Rust std on Windows follows the MSVC rule (`\"` is a literal quote); still needs a real Windows run |
| F15-18 | Confirmed | |
| F15-19 | Confirmed | |
| F15-20 | Underrated | without Cancel, P2-1's FIFO hang leaves the app spinner up forever |

**Counts:** 20 items: 20 confirmed, 0 wrong; re-rated 4 (F15-5, F15-7, F15-20 underrated; F15-15 decided). F15-2 confirmed with a security caveat on its proposed fix.

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | `check()` reads `session.jsonl` with `std::fs::read_to_string` after the verify (`crates/testmate-desktop/src/commands/verify.rs:103`), following links and opening FIFOs. A FIFO hangs the CLI (CI job never ends) and the app (no Cancel); a symlink to a 1 GB file costs 1.08 GB RAM (to `/dev/zero`: out of memory). It also breaks the promise that a link is "never read" | Eng (security), CI, Auditor | H | S | Read the Jira key only when the `session.jsonl` row is Unchanged (so it is a verified regular file); open with `symlink_metadata` + `is_file` check and a size cap. Same guard for `fs::read(manifest.json)` in `verify_against_jira` | Fix now |
| P2-2 | File names are printed raw. A planted file name with newlines forges rows and a fake last line "All 6 files are unchanged since export."; ESC sequences rewrite terminal lines; U+202E shows `evil‮gnp.exe` as `evilexe.png` (CLI and UI). Exit code stays 1, but people read the text ([pass2-cli-adversary](F15/pass2-cli-adversary.png), [pass2-spoof-names](F15/pass2-spoof-names.png)) | Eng (security), Auditor, CI | H | S | One `display_path()` in core: escape C0/C1 controls, DEL and bidi controls (U+200E/F, U+202A–202E, U+2066–2069) as `\u{202e}`; quote the path when escaped. Use it for CLI rows, the summary, the UI and Copy result. Print the summary from counts (not names) last | Fix now |
| P2-3 | The Jira anchor can be dodged or forged. (a) Bump `reportVersion` in the edited manifest → no marker → "No upload record found" (not red). (b) Anyone who can comment on the issue can post `testmate-run:<id> v3` + `manifest.json SHA-256: <hash>` → "Matches" (author, date and edits are not checked; first marker comment wins). (c) Replace the folder with an older genuine export (v1) → files unchanged and Jira "Matches", never told v2 exists | Auditor, PO, Eng | H | M | Read every Testmate marker comment for the run id (already fetched). Show the matched comment's author and date. Red when: the folder's version has no record but others do; a newer version exists on the issue; more than one comment claims the same version; the comment was edited (`updated` ≠ `created`). Docs: say the anchor trusts who can comment on the issue | Fix now |
| P2-4 | `Report.manifest_version` is filled with `manifest.report_version` (`crates/testmate-core/src/verify.rs:211`). The contract field `manifestVersion` says 2 for a version-1 manifest | Eng | L | S | Use `manifest.manifest_version`; add `reportVersion` as its own field (Copy result needs both) | Fix now |
| P2-5 | Name clashes are dropped: folder entries go into a `HashMap` keyed by the NFC name (`verify.rs:166`), so on NTFS/ext4 a second name that differs only in normalisation overwrites the first and one file is never reported. `to_string_lossy` (`commands/verify.rs`) has the same effect for non-UTF-8 names on Linux | Eng | M | S | On a key clash, report both entries as Extra ("Name clash"), exit 1. Unit test with an in-memory host | Fix now |
| P2-6 | Look-alike names: `Missing session.jsonl` next to `Extra file sessiоn.jsonl` (Cyrillic о) look identical | Auditor, UI | M | S | For non-ASCII names in a Missing/Extra pair, also show the escaped form (`sessi\u{43e}n.jsonl`) and "looks like session.jsonl" | Later |
| P2-7 | A hand-written manifest with `files: {}` in an empty folder gives "All 0 files are unchanged since export." and exit 0 | Auditor, QA | M | S | A manifest with no files, or without `session.jsonl` and a report, is exit 2: "manifest.json lists no run files." | Fix now |
| P2-8 | Content-only checks are not stated: dates, extended attributes/ADS, empty folders, FIFOs and hard links are invisible to Verify | Auditor, UX writer | L | S | One line in USER-GUIDE §8 "What Verify can and cannot prove" | Fix now (docs only) |
| P2-9 | A symlinked folder is labelled "Extra file" (`1 extra: images`) | UX writer | L | S | Label links "Link (not followed)" | Later |

**Notes for the Copy result fix (PO decision):** build the text from structured fields, never from the on-screen summary; escape every path with `display_path()` (P2-2); include run id, report version and manifest version (P2-4), the manifest SHA-256, the Jira result with key, comment author and date (P2-3), the app version and the UTC time. The CLI prints the same block.

### Updated top 5

1. **P2-1** session.jsonl read through links/FIFOs (hang, memory) — H/S
2. **P2-2** raw file names forge CLI/UI output — H/S
3. **P2-3** Jira anchor dodged by a version bump, forged by any commenter, fooled by an older genuine export — H/M
4. **F15-1** verdict contradicts the Jira result — H/S
5. **F15-2** Jira check fails on another computer (with the caveat: folder key only when verified) — H/S–M

### Docs impact (new Fix-now items)

| Item | Docs to change when fixed |
| --- | --- |
| P2-1 | ipc-contract K3 (Jira key source: verified `session.jsonl` only); test-plan K3 (FIFO and symlinked `session.jsonl` cases, must finish < 1 s); CHANGELOG |
| P2-2 | USER-GUIDE §8 (escaped names, sample line); ipc-contract CLI section (paths are escaped); test-plan (newline/ESC/RLO file names, CLI + UI); CHANGELOG |
| P2-3 | PRD AC-S3b.2 (all records listed, newer version and edited comment are red, author/date shown); USER-GUIDE §8 Check against Jira messages + "What Verify can and cannot prove" (trusts issue commenters); ipc-contract `verify_against_jira` answer (`version`, `latest`, `author`, `created`, `edited`); test-plan flow tests; CHANGELOG |
| P2-4 | ipc-contract `verify_run` (`manifestVersion` value, new `reportVersion`); mock-backend; CHANGELOG |
| P2-5 | test-plan (core unit test); CHANGELOG |
| P2-7 | USER-GUIDE §8 (message); ipc-contract error copy; test-plan; CHANGELOG |
| P2-8 | USER-GUIDE §8 only |
| F15-15 (now Fix now, with F15-6) | USER-GUIDE §8 (Copy result + CLI sample output); PRD AC-S3b.1; ipc-contract (CLI output); test-plan; re-take F15-verify-app and F15-verify-cli clips; CHANGELOG |

### Final ranked Fix-now list (for the fixers)

| Rank | ID | Fix | Effort |
| --- | --- | --- | --- |
| 1 | P2-1 | Jira key only from a verified `session.jsonl`; no link/FIFO reads; size cap | S |
| 2 | P2-2 | `display_path()` escaping everywhere (CLI, summary, UI, Copy result) | S |
| 3 | F15-1 | Separate "Files:" and "Jira record:" verdicts; banner reflects Jira | S |
| 4 | F15-2 | Jira check without the local run (key from verified folder log); one key source shown; `""` = no key | S–M |
| 5 | P2-3 | List all marker comments; red for newer version / missing version / duplicate / edited; show author + date | M |
| 6 | F15-6 + F15-15 | Copy result (app) + same summary with manifest SHA-256 (CLI) | S–M |
| 7 | F15-5 | `role="status"` on the summary; path `<output>` → `<p>` | S |
| 8 | F15-3 | Min height for the file list at 200% zoom | S |
| 9 | F15-7 | Dotfiles reported; OS-litter names ignored only when they are real litter | S |
| 10 | F15-9 | "Can't read" state (exit 2) | S |
| 11 | F15-10 + P2-4 | Refuse newer `manifestVersion`; fill `manifestVersion` correctly, add `reportVersion` | S |
| 12 | P2-7 | Empty manifest → exit 2 | S |
| 13 | P2-5 | Report NFC/lossy name clashes | S |
| 14 | F15-8 | Separate path errors, no "Choose…" in the CLI | S |
| 15 | F15-11 | Error state shows the path + "Choose another folder…" | S |
| 16 | F15-4 | `appVersion`, `exportedAt`, run times in the manifest | M |
| 17 | F15-12 | Plain damaged-manifest message | S |
| 18 | P2-8 | Docs line: content only | S |

## Fix status (19 Dec 2026)

Fixed in the working tree (not committed). Code: `crates/testmate-core/src/verify.rs`, `crates/testmate-core/src/manifest.rs`, `crates/testmate-desktop/src/commands/verify.rs`, `crates/testmate-desktop/src/export/manifest.rs`, `crates/testmate-desktop/src/jira/flow.rs` (`judge`, `verify_against_jira`), `crates/testmate-desktop/src/jira/client.rs` (`comment_records`), `ui/verify.js`, `ui/index.html` (verify modal), `ui/styles.css`, mock `ui-tests/tests/mock-backend.js`. Tests: see test-plan "F15 Verify run review fixes" (★ UI tests fail on the pre-fix `ui/` copy; Rust ★ cases match the pass-2 adversary table above, re-run below).

![After the fix: Verify files, Files and Jira record lines, Copy result, then all unchanged](F15/F15-verify-app.gif) [MP4](F15/F15-verify-app.mp4)

Errors after the fix (each names the folder and offers Choose another folder…): ![errors](F15/F15-verify-errors.gif) [MP4](F15/F15-verify-errors.mp4)

CLI after the fix (real output of the new build; a planted name can't fake the last line): ![CLI](F15/F15-verify-cli.gif) [MP4](F15/F15-verify-cli.mp4)

| ID | Status | What changed |
| --- | --- | --- |
| P2-1 | Fixed | Only regular files are opened (`open_regular`: type before and after open, same inode, non-blocking; Windows opens reparse points themselves). FIFO/device = "Not a regular file", link = "Not checked". `session.jsonl` is read only when its row is Unchanged, capped and re-hashed. manifest.json capped at 32 MiB. Re-run: `fifo`, `fifo2`, `biglog` cases finish at once, 16 MB RSS (was hang / 1.08 GB) |
| P2-2 | Fixed | `display_name()` in core escapes controls, DEL, C1, bidi, zero-width and line separators as `\u{…}` (and `\` as `\\`); rows carry `display` + `oddName`; CLI prints rows, a dashed separator, then the result block, verdict last. Re-run: `nl`, `ansi`, `bidi` show escapes; the last line is the real `Result:` ([fix-05](F15/fix-05-odd-names-light.png), [fix-10](F15/fix-10-cli-session.png)) |
| F15-1 | Fixed | "Files:" and "Jira record:" lines; a bad Jira result turns Files red with "can't be relied on" ([fix-01](F15/fix-01-changed-jira-match-light.png), [fix-02](F15/fix-02-jira-differs-light.png), [dark](F15/fix-02-jira-differs-dark.png)) |
| F15-2 | Fixed | One key rule (`pick_key`) for the button and the check: this machine's record of that version, else the folder's `session.jsonl` only when Unchanged, else the latest local upload. `noKey` has its own sentence |
| P2-3 | Fixed | Only Testmate-shaped comments by the expected author (this machine's upload account, else the run's first uploader), earliest per version. New results: `noRecordForVersion` (red), `olderVersion`, `edited`; author and time shown ([fix-03](F15/fix-03-jira-noRecordForVersion-light.png), [fix-04](F15/fix-04-jira-olderVersion-light.png)). Limit documented in USER-GUIDE §8 and SECURITY.md |
| F15-6 + F15-15 | Fixed | Copy result (Rust `resultText` + the Jira line) and the same block in the CLI: folder, check time UTC, app version, run, report and manifest version, export line, manifest SHA-256, counts, verdict last |
| F15-5 | Fixed | `#verify-verdict` (`role=status`, atomic) holds both lines; the path is a `<p>`; dialog `aria-describedby="verify-verdict"` |
| F15-3 | Fixed | `.verify-rows { min-height: min(120px, 30vh); flex-shrink: 0 }`: 300 px at 500×380 ([fix-07](F15/fix-07-zoom200.png)) |
| F15-7 | Fixed | One `skipped()` rule for writer and verifier: only Testmate markers and real `.DS_Store`/`Thumbs.db`/`desktop.ini`/`._*` (exact name, size cap, signature). Re-run: `thumbs` (690 KB `Desktop.ini`, `THUMBS.DB`) and `dotfile` give 2 extra, exit 1 |
| F15-9 | Fixed | "Can't read" state, exit 2 ([fix-06](F15/fix-06-new-states-light.png)) |
| F15-10 + P2-4 | Fixed | `manifestVersion` > 1 refused ("exported by a newer Testmate"); `manifestVersion` holds the layout version, `reportVersion` added |
| P2-7 | Fixed | Empty `files` = exit 2 "manifest.json lists no files, so there is nothing to verify." (`empty0`, `zerofiles`) |
| P2-5 | Fixed | Names equal after NFC are both "Name clash", exit 1 (in-memory test; NTFS check is manual F15-M2) |
| F15-8 | Fixed | "No folder at …", "… is a file, not a run folder.", "Can't open …: permission denied.", "No manifest.json in …"; no "Choose" on the CLI |
| F15-11 | Fixed | Error state: **Choose another folder…** (focused) ([fix-08](F15/fix-08-error-choose-light.png)) |
| F15-4 | Fixed | Manifest `appVersion`, `exportedAt`, `runStartedAt`, `runEndedAt` (UTC ISO, optional); shown in the meta line; old manifests say "not recorded" |
| F15-12 | Fixed | "manifest.json is damaged or not from Testmate." (detail to the app log) |
| P2-8 | Fixed (docs) | USER-GUIDE §8 "What Verify can and cannot prove": content only (dates, xattrs/ADS, empty folders, hard links) |
| F15-20 | Fixed | Close reads **Cancel** while checking; `verify_cancel` stops the walk and the hash loop ([fix-09](F15/fix-09-checking-cancel-light.png)) |
| F15-13, F15-14, F15-16, F15-17, F15-18, F15-19, P2-6, P2-9 | Skipped (Later) | Not in this batch |

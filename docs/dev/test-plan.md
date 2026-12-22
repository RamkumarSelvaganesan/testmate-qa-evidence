# Testmate QA Evidence: test plan (v0.9 build, section K)

Owner: QA. Scope now: M1–M11, M13, M14 and the disk guard, plus S2, S3, S3b, S5 and the S7 v1 slice (sections A–K of `spec-bar-and-review-edit.md`). M12 (signing) is excluded by the owner; S1, S4, S6, S8, S9 and S10 are not started.
Layers:

- **Core unit:** `cargo test -p testmate-core`, pure Rust, no OS.
- **Desktop unit:** `cargo test -p testmate-desktop`, the session engine with the fake capturer and a temp folder, plus the mock-Jira contract tests.
- **Native host unit:** `cargo test -p testmate-nm-host`, frames, HMAC, relay, and the Windows pipe security.
- **Selftest:** the desktop binary with `--selftest`, a whole synthetic run to a real export, with every file and hash checked. It runs in CI and on each tester machine (release selftest: 15/15 checks).
- **UI:** `cd ui-tests && npm test`, Playwright with Chromium on `ui/`, against the mocked IPC in `ui-tests/tests/mock-backend.js`.
- **Extension:** `cd extension && node --test`, masking (with the synthetic personal-data corpus `test/pii-corpus.json`), protocol and HMAC.
- **Manual:** a human on a real Mac or PC.

## Current counts (19 Dec 2026, section K build, macOS)

| Layer | Tests | Where |
| --- | --: | --- |
| Rust core | 101 | `crates/testmate-core/src/**` (`#[cfg(test)]` next to the code; `jira_bug_tests.rs`, `verify.rs`, `limits.rs` new in K) |
| Rust desktop | 148 | `crates/testmate-desktop/src/**` (`session/tests.rs`, `jira/flow_tests.rs`, `jira/bug_tests.rs`, `commands/verify.rs`, …) |
| Rust nm-host | 7 (+1 on Windows) | `crates/testmate-nm-host/src/lib.rs`, `winsec.rs` |
| Playwright UI | 418 passed + 1 skipped (419 listed) | `ui-tests/tests/*.spec.js` (21 files; section K: `section-k-*.spec.js`, `k-fixes2/3/4.spec.js`, `lazy-load.spec.js`) |
| Extension | 35 | `extension/test/mask.test.js`, `pii.test.js`, `protocol.test.js` |
| Selftest | 15 checks | `crates/testmate-desktop/src/selftest.rs` |

The 1 skipped Playwright test is `delete-time.spec.js` (it skips when the mock renders no row for the open run). Clippy (debug and release) and the WebAssembly build of the core are clean.

**Platform-only tests** (run on CI `windows-latest` / `macos-latest`; this Mac cannot run the Windows ones):

| Test | Platform | What it proves |
| --- | --- | --- |
| `testmate-nm-host` `winsec::tests::pipe_dacl_grants_only_the_current_user` ★ | Windows only | The app's pipe DACL has exactly one ACE (allow, current user's SID); a default pipe has more; both peer-owner checks pass for the same user |
| `testmate-desktop` `nm::tests::the_socket_is_private_and_serves_this_user` | Unix only | Socket is 0600 and a same-user client is served |
| `testmate-desktop` `nm::tests::the_secret_file_is_private_and_rotates` | Unix only | Session-secret file is 0600 and renews at start |
| `testmate-desktop` `commands::verify::tests::a_symlink_out_of_the_folder_is_never_read_k3_2` | Unix only | Verify never follows a symlink out of the run folder (Windows junctions: manual K3-2) |
| `testmate-desktop` `ext::tests::host_manifest_points_at_the_app_for_the_extension` | not Windows | Native-host manifest file (Windows uses the registry) |
| Manual K3-4 `testmate-verify.cmd` redirect and errorlevel | Windows, manual | CLI output reaches cmd/PowerShell and the exit code is kept |

So the Windows run has desktop 144 and nm-host 8.

## Coverage map

| AC / rule | What is checked | Core unit | Desktop unit | Selftest | UI | Manual |
| --- | --- | :-: | :-: | :-: | :-: | :-: |
| AC-M01.1/.2 | Import speed: 5,000 rows in under 3 s; 50,000 rows with cancel | | x (timed) | | | x (reference Mac) |
| AC-M01.3 | Cell text kept as shown (`=SUM`, `1-2`, `007` as text and as a number formatted `000`, `15.00%`, dates as the cell shows them: `1/1/2025`, `1-Jan-25`, `2:30 PM`) — `import::tests::xlsx::excel_cells_keep_the_displayed_text_ac_m01_3` ★, `import::display::tests` | x | | | | |
| AC-M01.N1 | Bad rows listed with row number and reason; good rows load (`samples/TC-bad-rows.csv`) | x | | | x (bad-rows box) | |
| AC-M01.N2 | .xls is refused with one save-as message ★; a password-protected .xlsx (OLE file with EncryptedPackage, built in the test) says "save a copy without a password" ★; a renamed .xls and a damaged file get plain words — `password_protected_workbook_is_named_ac_m01_n2`, `refusal_messages_are_plain_sentences` | x | | | | |
| EC-2.07 | CSV encodings (UTF-8 BOM, UTF-16 LE/BE with and without BOM, Windows-1252) and separators (comma, semicolon, tab, pipe, `sep=`) ★ — `csv_encodings_from_excel_and_notepad`, `csv_separator_is_detected`, `decode::tests` | x | | | | |
| EC-2.05 | Repeated case ID loads as `TC-014 (2)` with a note, never dropped; suffix never collides; text headings too ★ — `csv_duplicate_ids_load_with_suffix_and_note`, `text_duplicate_ids_get_a_suffix`, desktop `import_view_carries_notes_and_ignored_lines` | x | x | | | |
| EC-2.04 (interim) | Missing column names the file and headers found, starts with a capital, no "mapping dialog", code `missingColumn` ★ — `missing_column_message_names_file_and_headers`, desktop `parse_file_needs_no_engine` | x | x | | | |
| F03-18 | `.txt`/`.md` prose lines are ignored and counted, a misplaced step is still a bad row ★ — `text_prose_lines_are_ignored_not_bad_rows` | x | x | | | |
| P2-1 | .txt/.md: `1.Open`, `+ step` are steps; a case heading with no steps is a bad row; `### Steps` inside a case is a label ★ — `text_rules_lose_nothing_silently` | x | | | | |
| P2-2 | Hidden and very hidden sheets skipped; cover sheet skipped with a note; no matching sheet names every sheet checked ★ — `hidden_and_cover_sheets_are_skipped` | x | | | | |
| P2-5 | Wrapped, starred, NBSP and `:` headers recognised; Found list on one line ★ — `wrapped_and_starred_headers_ac_m01_1` | x | | | | |
| P2-6 | One bad byte in a UTF-8 file: rest kept, row named in a note ★ — `one_bad_byte_does_not_garble_utf8`, `csv_bad_byte_is_a_note_not_mojibake` | x | | | | |
| F03-13 | Header row below a title row and blank rows (CSV and xlsx), note "Headers found on row N", no note for row 1 or after `sep=`, only 20 filled rows searched ★ — `csv_header_row_is_found_below_a_title`, `excel_header_row_is_found_below_a_title` | x | | | | |
| IPC import error | `import_open` rejects with `{code, message, details}`; missingColumn details (found, required, sheet, sheets); other commands stay strings ★ — `missing_column_details_for_the_mapping_dialog`, desktop `import_errors_are_structured_over_ipc` | x | x | | | |
| F03-9 | File read and parsed outside the app state lock — `parse_file_needs_no_engine` (no engine needed) | | x | | | |
| M1 flow | Open test cases → Setup → case list | | | | x | |
| AC-M02.1 | Quick run title `untitled_<date>_<time>` | x | x | | | |
| AC-M02.2 | Capture with no current step creates a step | | x | | x | |
| AC-M02.N1 | Finish disabled with 0 captures | | x | | x | |
| AC-M05.1 | PNG flushed and renamed; SHA-256 taken first | | x | x | | |
| AC-M05.2 | Bar, toast and panel absent from the image | | | | | x |
| AC-M05.3/.4 | Multi-monitor, region reuse | | | | | x |
| AC-M05.5 | Toast "Saved Fig N.M" after a capture: bar button, Capture/Region hotkey (`capture-result`, F08-1) and Fail panel | | | | x | x (5 s, Undo) |
| AC-M05.N1 | Black-image warning | x | | | | |
| AC-M06.1 | Fail needs actual; Blocked needs category and actual; Skip needs reason | x | x | | x (mock and UI error text) | |
| AC-M06.2 | Overall result rule, all 5^5 combinations | x (exhaustive) | | x | x (Review/Done label) | |
| AC-M06.3 | Retry adds an attempt | x | x | | | |
| AC-M06.N1 | Override to Passed refused with a Fail | x | | | | |
| Stop run | From Fail: rest Blocked "Blocked by failure at step N"; from bar: Not run | x | x | | x (reaches Review) | |
| AC-M07.1 | Kill at random points: 0 committed events lost | x (truncation fuzz) | x | | | x (kill -9 soak) |
| AC-M07.2/.N1 | Resume restores everything; damaged last line dropped with notice (kept until OK, F12-3); an unreadable log is a damaged row, never hidden (F12-1) | x | x | | x (`f12-resume.spec.js`) | x |
| AC-M08.1 | DOCX + PDF + original images in report order | | x | x | | x (Word, Preview) |
| AC-M08.3 | Export needs no network | | x | x | | x (Wi-Fi off) |
| AC-M08.N1 | Export with Not run asks to confirm | | x | | x | |
| AC-M13.R1–R7 | Tokens, `NA`, sanitising, folder clash `_2`, path budget | x | x | | | |
| AC-M13.R8 | Captures are PNG; originals kept | | x | x | | |
| AC-M14.1 | First launch shows the pre-check; later launches show Home | | | x (prints report) | x | x |
| AC-M14.2 | One Fix per fixable item; Fix calls `precheck_fix` | x (catalogue) | | | x | x (opens Settings pane) |
| AC-M14.3 | Only Required items block; features-off banner | x (`summarize`) | | | x | |
| AC-M14.N1 | No network: Fix says so on its row, button becomes Retry; a failed re-check keeps the last result, no internal text | | | | x (`precheck-f01.spec.js` P5, N3) | x |
| Disk guard | Under 100 MB free: warning (pre-check and capture `warning`); under 20 MB: capture refused with a clear message | x (`Space` verdicts) | x | | x (warning shown) | x (fill disk) |
| UI safety | Case text with HTML renders as text (XSS) | | | | x | |
| A11y | Every button has a name; one h1 per screen | | | | x | x (VoiceOver pass) |
| Spec A: bar layout | Finish in row 1 for both run types (Quick: disabled until a capture, tooltip); ⋯ order Retry, Add step after this, Review so far, separator, Stop run; no Finish in the menu; Esc and outside click close it | | | | x | x (icons only under 420 px) |
| Spec A: Stop run confirm | Keep testing does nothing; Stop run reaches Review with the rest Not run | x | x | | x | |
| Spec A: Review so far | Opens Review without ending the run; Back to run returns to the bar | | | | x | |
| Spec A: Quick-run step text | ＋ Step adds, moves and focuses the field; Enter saves with `step_edit`; Esc restores; empty falls back to "Step N" | x | x | | x | |
| Spec B: edit name | ✎ edit, empty refused, Esc cancels, "Edited in review" tag, report line "Name edited in review." | x | x | x (report text) | x | |
| Spec B: edit status | Dropdown is keyboard operable; Not run shown but disabled; Pass saves at once; Fail, Blocked and Skipped forms with the core's rules; overall result recalculates; attempts unchanged; "Changed in review: A → B, time" in report | x (`StatusCorrected` replay, old logs replay) | x | x | x | |
| Spec B: after export | Note "You changed this run after exporting. Export again to make version N+1." and "Export again" → `_v2` | | x | | x | |
| Spec E: Continue testing | Reopen lands on the first Not run step (else a new focused step); ＋ Add a step here; export note after reopen; overall recalculates | x | x | | x | |
| Spec F1: time format | UI shows backend time strings as given, 12 h and 24 h; report states the zone once | x (`timefmt`) | | x (report text) | x | x (switch macOS 24-hour, Windows short time) |
| Spec F2: delete step | Inline confirm (focus Cancel), renumbering, last step disabled, export note, images kept as `removed` in the manifest | x | x | x | x | |
| Spec F3: delete run | In-app confirm with counts, Cancel/Esc, Move to Trash + toast, error keeps the row, open run disabled | | x | | x | x (Trash / Recycle Bin restore) |
| F12 review: auto-save and Resume | ★ cut at every byte of the last lines (Tamil, Arabic, emoji) keeps every whole line, drops only the torn one, repair reads clean (core `eventlog` tests); ★ repair keeps a glued event; ★ the run stays listed and opens at every cut of its last line (P2-1); ★ damaged first line / empty / missing / unreadable log → `damaged` row, Resume text, delete works (F12-1); ★ glued event survives the next restart (P2-2); ★ restore notice in tester words stays through Pass, capture, Review edit, per run, until dismissed (F12-3/P2-3); ★ kept draft named (F12-6); ★ permission-refused save in plain words (F12-4); ★ neutral disk-full text on a status save (F12-5); ★ active rows first with cursor/lastSavedAt (F12-7); ★ `captureFailed` logged (EC-4.21); ★ crashed first export → retry reuses the half folder, no `_2`; ★ crash before the manifest → finished at start (P2-4); ★ Verify: marker without manifest = unfinished (`session/f12_tests.rs`, core `verify.rs`); ★ hotkey warning joined to the notice (`commands/mod.rs`) | x | x | | x (`f12-resume.spec.js`: ★ notice stays after Pass and capture, OK calls `run_notice_dismiss`; ★ Draft tag; ★ Review note stays after an edit; ★ forced-colours border; ★ row progress; ★ damaged row with Show folder) | x (second launch focuses the open window and exits; kill during edits/saves soak) |
| F10 review: torn append | ★ short write (injected disk full) is rolled back and the next event survives replay; ★ append after a crash fragment starts a fresh line; reader keeps an event glued to a fragment; disk-full codes; ★ disk full on Save → `AppError::SaveDiskFull` (neutral text, F12-5), retry works, reopen has no damaged line (`storage.rs` tests, `session/tests.rs`) | x | | | | x (real full disk: Save shows the disk-full text) |
| F02 review: safe delete | ★ refused while uploading/exporting (run guard) and while a bug create runs (bug guard); ★ live folder fails first → nothing moved, reports kept; ★ report folder fails → `partial:` error names the folder, run gone; ★ moves run after the check with the run busy (no engine needed); ★ `exportFolder` + `reportFiles`; error codes + platform word (`session/tests.rs` F02 block). Queued run refused (`queued:`) is in `run_delete` (command layer): E2E | x | | | x (queued run, busy row) | x (real Mac: first delete shows no "control Finder" prompt; item is in the Trash; Windows Recycle Bin) |
| Spec G1: toast lifetime | Toast hides by itself and at once on step change, Fail panel, Review, new capture (regression) | | | | x | |
| Spec G2: missing evidence | Fail/Blocked panel "Capture now" with 0 images; export warning with Export anyway / Back to review | | x (`stepsWithoutEvidence`) | | x | |
| Spec G3/G4: duplicates, empty steps | Duplicate capture toast with Remove; Quick-run Finish drops empty steps with a notice | x | x | | x | x (real identical captures) |
| Spec H1: Settings | Opens from Home; tabs; saves as you go; live file-name preview; unknown token and both formats off refused; theme; reset with confirm; folder picker | x (config merge, tokens) | x (preview byte-equal to path, AC-M13.R2) | | x | x (`testmate.yml` syntax error, AC-M11.N1) |
| Spec H2: region capture | ⋯ Capture region once; Esc cancels; mode recorded | x (AC-M05.4 reuse rule) | x | | x | x (overlay on each display, overlay absent from image) |
| Spec H3: capture safety | Toast thumbnail + Undo; black-image warning with Remove/Keep | x (luminance rule) | | | x | x (protected video) |
| Spec I4: API calls tab | Failed-first list, search (4xx/status/URL/body), grouping ×N, masked preview, Attach with console, empty and no-extension states | x (masking corpus, ring buffer) | x | x (signed messages → export) | x (mock) | x (real Chrome/Edge) |
| Spec I2/I6: browsers | Settings → API evidence: browsers_list states, Test, Disconnect, Install browser extension guide (no pairing code); HMAC reject | x | x | | x (mock) + extension e2e | x (load unpacked in Chrome and Edge) |

## Section J: Jira (M9), privacy check (M10), hotkeys (M4), config levels (M11)

Spec J1–J5 with the J-R1 and J-R2 amendments; contract "Section J" and its review rounds 1 and 2.
UI tests: `ui-tests/tests/jira-hotkeys-config.spec.js` against `mock-backend.js` (scenario switches: `jira`,
`jiraExpiry`, `jiraError`, `jiraErrorAt`, `jiraQueued`, `jiraUploadDelayMs`, `hotkeyConflict`, `firstKeyCheckDone`,
`projectConfig`, `sources`, `configError`, `userConfigError`; events through `window.__MOCK_EMIT__`).
The real Jira calls (multipart field `file`, `X-Atlassian-Token`, ADF body, paging, idempotency marker
`testmate-run:<uuid> v<N>`, redirects off, private hosts refused) are for the backend's mock-Jira contract tests
(`TESTMATE_JIRA_TEST_BASE`, debug builds only) and are not in this table.

| ID | AC / spec | Steps | Expected |
| --- | --- | --- | --- |
| J1-01 | AC-M09.1, J1 | Settings → Jira | Use Jira (off), Site URL, Email, API token, Token expiry date, Images zip, API and console files, Test connection |
| J1-02 | J1 | Site URL `http://demo.atlassian.net`, leave the field | Refused with an https message; nothing saved |
| J1-03 | J-R1 2 | Site URL with a path, a port, or a user name | Refused; nothing saved |
| J1-04 | J1 | Site URL `https://demo.atlassian.net` | Saved |
| J1-05 | J1 token safety | Type a token, Save token | `jira_set_token {token}` only; the field empties; the token is not in the page or in any `settings_set` |
| J1-06 | J1 | Reopen Settings with a stored token | Token field empty |
| J1-07 | contract | Save with an empty token | No `jira_set_token` with text |
| J1-08 | AC-M09.1 | Test connection | "Connected as Demo Tester" |
| J1-09/10 | J1 | Test connection, Jira answers 401 / 403 | The reason (401 / 403) in the tab; not "Connected" |
| J1-11 | J1 | Test connection, no network | "Can't reach https://demo.atlassian.net" |
| J1-12 | J-R1 16 | Check issue `QA-1423`, Test connection | `jira_test {issueKey: "QA-1423"}`; the result names the issue |
| J1-13 | J-R1 16 | Same, no permission on the issue | Message names the issue and the missing permission |
| J1-14 | J-R1 3, J-R2 9 | Choose Scoped token | `jiraTokenKind: "scoped"` saved; help lists read:jira-user, read:jira-work, write:jira-work |
| J1-15 | J-R2 9 | Scoped token, Test, a scope is missing | The message names `write:jira-work` |
| J1-16 | J1 | Remove Jira credentials, Cancel | Asked first; `jira_remove` not called; email kept |
| J1-17 | J1 | Remove Jira credentials, confirm | `jira_remove` once; email empty; Use Jira off |
| J1-18 | J1 | Token expiry 7 days ahead | Warning with the date on Home and on the Jira tab |
| J1-19 | J1, J-D | Token expiry in the past; finish and export a run | "Token expired: enter a new one in Settings → Jira" on Home and Done; Upload disabled; no `jira_upload` |
| J1-20 | J1 | No expiry date | No warning |
| J2-01 | J2 | Use Jira off; Done and Review | No Upload to Jira / Export and upload |
| J2-02 | J2 | Use Jira on; Done | Upload to Jira shown |
| J2-03 | J-R1 10, J-R2 3 | Review before export | Button reads Export and upload; `jira_prepare {export: true}`; then the privacy check |
| J2-04 | J2 | Run of TC-014 (Jira column QA-1423) | No key prompt; the check names QA-1423 |
| J2-05 | J2 | Quick run with no key; Upload; type `QA1`, then `QA-77` | `QA1` refused ("ABC-123"), no check; `QA-77` → `jira_prepare {issueKey: "QA-77"}` and the check |
| J2-06 | J2 | No permission on the issue | Reason shown; no privacy check; no `jira_upload` |
| J2-07 | J2, J-D | Issue missing, found before the check | "Issue QA-1423 not found or you can't see it"; nothing sent; nothing queued |
| J3-01 | AC-M10.1, J3 | Open the check | One thumbnail per image with Leave out; each file with its size |
| J3-02 | AC-M10.1 | Look at Upload | Disabled until "I checked for personal data" is ticked |
| J3-03 | J3 | Tick, then change any toggle | Tick cleared; Upload disabled |
| J3-04 | J3 | Turn off both Word and PDF | "Keep the Word or PDF report"; one report stays on; no upload without a report |
| J3-05 | AC-M10.2, J-R1 14 | Leave out the image, drop Word, tick, Upload | `jira_upload {prepareId, runId, issueKey: "QA-1423", leaveOut: [ev-…], files: ["f-pdf"], confirmed: true}` |
| J3-06 | AC-M09.2, J-D | Upload succeeds; Open in Jira | "Uploaded to QA-1423" with the issue URL; `open_link {what: "jiraIssue", runId}` |
| J3-07 | J3 | Cancel the check | Nothing sent |
| J2-10 | J2, J-R2 8 | Slow upload; Cancel | Per-file progress; `jira_cancel`; result `cancelled` shown; not queued |
| J2-11 | AC-M09.N1 | No network during upload | Queued; Home row "Not uploaded" with Retry now |
| J2-12 | AC-M09.N1 | 429 / 413 / 500 | Queued with the reason ("Too large for this Jira site" for 413) |
| J2-13 | J-R1 7 | 401 during an interactive upload | Reason; Open Jira settings opens Settings → Jira |
| J2-13b | J-R2 4, J-D | 403 during upload | Reason names the issue; queue item `needsAction`; no Open Jira settings (401 only) |
| J2-14 | J-R1 7, J-R2 4 | 404 during upload | "Issue QA-1423 not found or you can't see it"; no Open Jira settings |
| Q-01 | AC-M10.3, J-R1 4 | Home with a queued run; Retry now | `jira_retry {runId}`; the privacy check opens unticked; upload sends `confirmed: true` |
| Q-02 | J2 | Home, an uploaded run | No "Not uploaded" chip |
| Q-03 | J-R2 4 | needsAction run; Change issue key → `QA-1500` | `jira_retry {runId, issueKey: "QA-1500"}`; the check opens |
| Q-04 | J-R2 4 | Change issue key → `1500` | Refused; no retry with that key |
| Q-05 | J-R1 14 | needsAction run; Remove | `jira_queue_remove {runId}`; chip gone |
| Q-06 | J-R1 7 | Background 401 (reconnect) | Home stays; Reconnect opens Settings → Jira; no retry |
| Q-07 | J-R1 4 | needsCheck run; Retry now | Privacy check opens |
| Q-08 | J-R1 14 | Delete a queued run | Row gone; `jira_queue` empty |
| HK-01 | J4 | Settings → Capture → Hotkeys | 12 rows with Record and Clear; Capture F8, Region F9 |
| HK-02 | AC-M04.1, J4 | Record on Pass; press ⌥⇧⌘P (Mac labels forced; Ctrl+Alt+P is refused since K, ⌃⌥⇧P since F07) | `hotkey_suspend {on: true}`; `hotkey_set {action: "pass", accelerator: …Alt…Command…P}`; `hotkey_suspend {on: false}` |
| HK-03 | J4 | Record; Shift+P, then P; Esc | Nothing saved; suspension ends |
| HK-04 | J-R1 9 | Record; Alt+F4 | "… is kept by the system. Try another key."; nothing saved |
| HK-05 | J4 | Clear on Region | `hotkey_set {action: "region", accelerator: ""}` |
| HK-06 | AC-M04.2 | Region key used by another app at start | Row "Used by another app" |
| HK-07 | J-R1 8, F07-2 | Record ⇧⌘F12, which another app holds | Error "⇧⌘F12 is used by another app. Your key ⇧⌘F8 still works."; the row stays **OK** (not "Used by another app"); nothing saved |
| HK-08 | J4 | Record Pass as ⇧⌘F8 | Refused: "already used by Capture"; Pass stays unset; ⌥⌘P is refused too; recording goes on and ⌥⇧⌘P is saved |
| HK-08b | J4 | Backend `hotkey_set` Pass = Shift+CommandOrControl+F8 | Refused whatever the spelling |
| HK-09 | AC-M04.N1, J-R2 6 | Two keys fail at start | Home "2 hotkeys could not be set" with Try again and Open Settings |
| HK-10 | J-R2 6 | No failures | No banner |
| KC-01 | AC-M04.3, J-R1 1, J-R2 10 | First launch; `hotkey-check {ok: true}` | `first_key_check_done`; prompt gone; no screenshot taken |
| KC-02 | J-R1 1 | First launch; nothing for 10 s; Use these | `hotkey_alternatives_apply`; then the card asks for one press of the new key (F07-5) |
| KC-03 | J-R2 10, K-R3 UX 1 | Same | The alternative set shown is ⌥⇧⌘ / Ctrl+Alt+Shift + 7, 8, 9 and 0 |
| KC-04 | J-R1 1 | Keep and set later | `first_key_check_done`; keys unchanged |
| KC-05 | J-R1 1 | Later launch | No prompt |
| HE-01 | J4 | `hotkey {pass}` during a run | Step 1 Pass; bar on step 2 |
| HE-02/03/04 | J4 | `hotkey {fail}` / `{blocked}` / `{skip}` | The Fail panel opens (same rules as the bar) |
| HE-05 | J4 | `hotkey {next}`, then `{previous}` | `run_go` 1, then 0 |
| HE-06 | J4, J-D | Capture twice, then `hotkey {undo}` | `evidence_remove` of the last capture of the step, once |
| HE-07 | J4 | `hotkey {focusBar}` | Focus in the bar |
| HE-08 | J4 | `hotkey {resultMenu}`; P; again, F | Pass saved; Fail panel opens |
| HE-09 | J4, J-D | Result menu; →, ←; Esc; P; Result menu; K | Cursor moves; Esc calls `bar_release_focus`, then P does nothing; K opens the Skip panel |
| HE-10 | J4 | Result menu; N | Next step |
| CF-01 | AC-M11.2, J5, J-D | Open cases with an untrusted `testmate.yml` next to them; Trust this file | Dialog shows the path and the file's contents; `project_config_trust {path, trust: true}` |
| CF-02 | J5 | Same; Ignore it | `project_config_trust {path, trust: false}` |
| CF-03 | J5 | Trusted project file; Settings | Notice lists the ignored keys (tester, jiraSite, hotkeys) |
| CF-04/05 | J5 | Trusted file / no file | No dialog |
| CF-06 | AC-M11.1, J5 | `captureMode` from `--config` | "Overridden by <path>"; its radios disabled; other controls enabled |
| CF-07 | J5 | Trusted project file sets captureMode | Settings → Capture "Overridden by" the project path |
| CF-08 | AC-M11.N1, J-R1 11 | YAML error in a project or `--config` file | Notice with the file and line |
| CF-09 | J-R2 7 | User file fails to parse | "Fix line 4 in <file> or Reset"; changes not saved; Reset works and clears the notice |

Manual (real machine) for Section J:
- Token is in macOS Keychain / Windows Credential Manager under the site + email, never in `testmate.yml` or the logs; changing the site or email deletes the old entry (J-R2 12).
- Hotkeys with another app focused; the Region and Result menu keys; Record on a non-US layout shows the layout's label (J-R1 9).
- "Used by another app" cannot be detected for every case on macOS (J-R1 15): check that a failed registration shows it; a silently shadowed key is a known limit.
- Upload behind a TLS-inspecting proxy with the OS certificate store and PAC (J-R2 1).
- Queue survives a restart (`jira-queue.json`) and the automatic retry sends only the files confirmed for that item.

## Manual checks on a real machine

1. **Screen Recording prompt (macOS):** first capture on a clean Mac shows the OS prompt. The pre-check Fix opens Privacy → Screen Recording, and after a restart of Testmate QA Evidence the item reads Ready.
2. **Capture excludes the Testmate window:** full-screen captures at 100% and 200% scaling contain no bar, toast or Fail panel (RK-06).
3. **Hotkeys with another app focused:** Cmd+Shift+F8 captures and Cmd+Shift+F10 opens the Result menu while Safari or Chrome has focus, and the other app keeps focus after each bar click (AC-M03.2).
4. **Bar stays on top:** the bar stays above a full-screen browser and over Mission Control or space switches, and it comes back on screen after a monitor is unplugged.
5. **Word opens the .docx:** no repair prompt, images in step order, captions "Fig N.M".
6. **PDF looks right:** Preview and Acrobat open it; pages, images and the overall result match the DOCX; veraPDF reports PDF/A-2b.
7. **Windows install:** the installer runs on clean Windows 10 22H2 and 11 with SmartScreen on; WebView2 pre-check passes; capture and export work as a standard user.
8. **Kill and resume:** force-quit mid-run, relaunch, Resume. Every image and status is back.
9. **Low disk:** with under 100 MB free, a warning shows; with under 20 MB free, capture is refused and nothing is half-written.

## How to run

```
cargo test --workspace
cargo run -p testmate-desktop -- --selftest
cd ui-tests && npm install && npx playwright install chromium && npm test
```

## K. PDF/A-2b, Verify run, Log/Link bug, basics fixes (spec K, K-R1, K-R2)

Levels: U = Rust unit, P = Playwright mock, S = selftest, M = manual on a real machine or site. ★ = must fail on 2de3510 and pass after the build. Backend rules are proven at U or S level only; P tests prove the UI shows the backend's result.

| ID | Given / when / then | Level |
|---|---|---|
| K1-1 | A run with 20 images, emoji and Arabic is exported. printpdf preflight PdfA2b gives 0 findings, image pixels are equal to before, and the notice names the field | U/S |
| K1-2 | That sample passes veraPDF and opens in Acrobat Reader, Preview and Edge | M (release gate) |
| K2-1 | `grep -i pair docs/PRD.md` matches only browser-edition text. The install steps work on a clean Chrome profile | M |
| K3-1 | One edited image: the row says Changed, exit 1. All unchanged: exit 0. manifest.json missing: exit 2 | U |
| K3-2 | The manifest has `../x`, `C:\x` or a symlink/junction pointing outside: "unsafe path", the file is never opened, exit 1 | U |
| K3-3 | Removed as recorded is not Missing; a removed file still present gives exit 1; `.DS_Store`, `Thumbs.db`, `desktop.ini` and `._*` are ignored only when name, size and format match (F15-7); other dotfiles are Extra | U |
| K3-4 | Windows `testmate-verify.cmd <dir> > out.txt`: the text is in the file, errorlevel is correct, no window opens | M |
| K4-1 | Create times out, then the form is reopened: same uuid, search only, Jira has exactly 1 bug ★ | U (mock Jira) |
| K4-2 | Log another bug on a step that has QA-1: both QA-1 and QA-2 are listed. Linking QA-1 again is refused ★ | U/P |
| K4-3 | A required cascading field: "can't fill" is shown and nothing is POSTed. Labels missing from the screen: refused with the reason | U/P |
| K4-4 | JQL escaping: text with `" \ ( ) :` and 300 characters gives a safe, quoted query of at most 200 characters | U |
| K4-5 | A link that already exists is skipped; the bug is `outwardIssue` | U |
| E1-1 | One bad key in the user file, then a hotkey change: the change saves, a timestamped `.bak` exists, and the other keys are kept ★ | U |
| E2-1 | `settings_set {hotkeys:{pass:<capture key>}}` is refused ★ | U |
| E2-2 | `--config` sets Pass=X and the user file sets Capture=X: Pass is dropped and the banner shows "same key as Capture" ★ | U |
| E3-1 | Export after a removal: the export folder has no original; Trash, then Verify gives exit 0 ★ | S |
| E3-2 | Upload, then Check against Jira: Match | M |
| E4-1 | Edit the Jira email: the keychain entry survives and "token not used" is offered ★ | U |
| E5-1 | A corrupt `jira-queue.json`, then start: a `.bak` exists and the notice gives the count ★ | U |
| E6-1 | Remove an image in Review, then Restore after 30 s: the image is back and the run is "edited since export" ★ | P + U |
| E6-2 | After Restore, the upload privacy check lists the image | P |
| E7-1 | Pass is already on ⌘⌥⇧F9, then Use these: nothing changes and the error names it ★ | U |
| E8-1 | Paste 6,000 characters into Actual: a counter and a refusal, no cut ★ | P |
| E8-2 | Backend step edit with 2,001 characters of step text is refused with the field name ★ | U |
| E9-1 | Retry now with "qa-0": the error shows under the field and the queue file is unchanged ★ | P + U |
| E10-1 | The upload works, then the log write fails: the message shows and nothing is queued | U |
| E11-1 | Attach the same API call twice to a step: the second is refused ★ | U |
| E12-1 | Unknown key `fooBar` in the user file, then save: the key is kept ★ | U |
| E13-1 | An edited sample, then Open samples: it is not overwritten ★ | U |
| E14-1 | A background retry and a manual upload of one run: one runs, the other gets "already in progress" ★ | U |
| U1-1 | Run A with a title and key, then a new run of another case: the fields are cleared and the case's own key is filled. Retest keeps the key ★ | P |
| U2-1 | Open an old run in Review: "← Home" is shown and works by keyboard ★ | P |
| U3-1 | Type in the Fail panel, kill the app, then Resume: the draft is back ★ | S |
| U3-2 | Esc, then reopen: the draft is back. Save clears it | P |
| U4-1 | Record ⌘C, ⌥E, Ctrl+Alt+Q or Ctrl+Shift+P: refused. ⇧⌘F8 and ⌥⇧⌘P: allowed ★ (F07 tightened the rule: see section F07) | U + P |
| U5-1 | PDF-only export shows "Report (PDF)"; Word-only shows "Report (Word)" ★ | P |
| U6-1 | Test with a pasted good token: saved and the field cleared. A bad token: nothing saved, field kept. Leaving Settings with an untested token asks ★ | P |
| U7-1 | Reopen Blocked: the category is kept ★ | P |
| U8-1 | Key " qa-12 " becomes QA-12; "QA-0" is refused in the UI and the core ★ | U + P |
| U9-1 | Esc during an upload: it keeps uploading. Cancel asks first | P |
| U10-1 | Every privacy check row is an Include checkbox, with "Sending 6 of 8" ★ | P |
| U11-1 | A whitespace-only tester gives "Tester can't be empty" ★ | P |
| U12-1 | A disabled Finish shows its reason as visible text; Esc on Settings goes back ★ | P |
| U13-1 | The suite runs with Mac labels (`IS_MAC` true) too | P |
| X-1 | The Undo hotkey after a Review removal undoes only the last capture ★ | P |
| X-2 | Delete a step with a draft and a queued bug, then Undo: both are back | U + P |

## F01 pre-check review fixes (19 Dec 2026)

Specs: `ui-tests/tests/precheck-f01.spec.js` (UI, mock with the real 10 rows per platform) and `crates/testmate-desktop/src/probes.rs` `precheck_probe_tests` + `crates/testmate-core/src/precheck.rs` tests. ★ = fails on the code before the fix (checked against a copy of the old `ui/` or the old 6-row mock).

| ID | Test | Level |
| --- | --- | --- |
| P1 | A missing results folder is created and passes ★ | U |
| P2 | The folder set in Settings is the one checked ★ | U |
| P3 | Configured hotkeys are probed, not the defaults ★; Change keys opens Settings → Capture and Back returns ★ | U + P |
| P4 | Low disk shows one amber line on the all-set card; two warnings are counted; none = no line ★ | P |
| P5 / AC-M14.N1 | Offline WebView2: error on the row, Retry, then passes ★; Check again clears the error | P |
| P6 | OS too old: How to fix ★; low disk: Free up space opens storage settings ★; help URLs are the public releases page ★ | P + U |
| P7 / P20 | Dark theme: Let's go ≥ 4.5:1 ★, tick ≥ 3:1 ★ | P |
| P9 | At 720 px the Required label is visible ★ | P |
| P10 | Required-only start-up probe (core) ; Let's go makes no second `app_state` ★ | U + P |
| P11 | Register, Get Chrome, Change keys labels ★ | P |
| P12 | OS label format ★ | U |
| P13 | The fix note is still there after 6 s ★ | P |
| P14 | Low disk chip is amber "Low"; card says "Capture is ready" ★ | P |
| P15 | 10 rows on Mac and on Windows (★ against the old 6-row mock) | P |
| P18 / N1 | Folder not writable: Choose folder… is the main button, saves the folder ★; Cancel changes nothing; a failed save shows Retry | P |
| N2 | Tab order on the all-set card follows the screen ★ | P |
| N3 | A failed re-check keeps Let's go and shows plain text ★; a failed first run shows the could-not-run state ★ | P |
| N4 | During a slow fix the other actions wait and focus returns to the pressed button ★; double click = one fix | P |
| N5 | A drive under /Volumes that is not there says "not connected" ★ (macOS) | U |
| N6 | The created results folder is 0700 ★ (Unix) | U |
| P24 | Focus stays on the row after a fix ★; moves to Let's go when the row passes ★ | P |

## F08 capture review fixes (19 Dec 2026)

Specs: `ui-tests/tests/capture-f08.spec.js` (UI and the region overlay, mock `__MOCK_HOTKEY__` emits `capture-result` / `capture-no-run` like `on_shortcut`), `ui-tests/tests/run.spec.js` (low disk, disk full), and Rust tests in `crates/testmate-desktop/src/commands/{queue,region}.rs` and `session/tests.rs`. ★ = fails on the code before the fix (checked by running the spec against a copy of the old `ui/` with the new mock).

| ID | Test | Level |
| --- | --- | --- |
| F08-1 / AC-M05.5 | Hotkey capture shows its own toast and image count ★; Screen Recording error shows the pre-check row without taking focus ★; a failed Region key shows the error with Retry, which draws a region again ★; a `capture-result` for another run is ignored; black image from the hotkey gets Remove/Keep ★ | P |
| F08-18 | Undo hotkey after a hotkey capture removes the new image ★ | P |
| F08-20 | Hotkey capture with the Fail panel open hides the nudge ★ | P |
| F08-2 / F08-19 | Fail panel Capture now with Ask each time: chooser, F = `{mode:'full'}` ★; region cancelled = no error, focus on Capture now ★; Capture key in the panel asks there ★; Esc closes only the chooser and keeps the text ★ | P |
| F08-3 / EC-4.18 | One worker, FIFO, never two jobs at once (slow first job still first) — `jobs_run_one_at_a_time_in_send_order`; auto-repeat ignored until release — `held_key_repeats_are_ignored_until_release`; a lost release recovers — `a_key_with_a_lost_release_counts_again_after_the_window`; payloads — `cancelled_captures_send_nothing_and_errors_send_their_text` | U |
| F08-12 | The overlay paints the frozen frame full size before `region_ready` ★; no frame = live screen fallback; JPEG frame — `the_overlay_frame_is_a_jpeg_of_the_frozen_image` | P + U |
| F08-4 | Arrow key places a box, Shift 10 px, Alt resizes, Enter sends the rect ★; first arrow starts from a reusable last box ★ | P |
| F08-5 / EC-4.05 | Pill "The screen changed. Draw the region again." ★; `fits_any` (scale, resolution, unplugged) — `a_box_that_no_display_holds_means_the_display_changed`; `displayChanged` in the log — `display_changed_is_logged_in_the_run_and_replays` | P + U |
| F08-6 / EC-4.21 | OS error banner stays after 10 s, Retry re-runs, the next action hides it ★; disk full in the banner with Retry ★ | P |
| F08-7 | Low disk inside the Saved toast ("Saved Fig 1.1 · Disk low: 80 MB free") ★ | P |
| F08-8 | Black warning visible text "Almost all black: protected content?" ★ (full sentence for screen readers) | P |
| F08-10 / EC-4.03 | Esc on ⋯ Region puts focus on Capture ★; timeout text — `CaptureError::RegionTimeout` | P |
| F08-22 / EC-4.01 | No run: "Start a quick run?", Esc captures nothing and gives focus back ★; Start = quick run + capture ★; Region key = region ★ | P |
| F08-9 | Mock alignment: `regionCancel` with Selected region and no mode; `captureError`; `__MOCK_HOTKEY__` | P |

Real machine only: hold ⌘⇧F8 (one image), press Capture while the overlay is open (saved after it closes, without the dim layer), press Region twice (one overlay), the frozen overlay with a hover menu open, the Capture key from another app with no run (window comes forward, focus goes back after).

## F07 hotkeys review fixes (19 Dec 2026)

Specs: `ui-tests/tests/f07-hotkeys.spec.js` (UI, mock with the backend's rule, texts and ⌃⌥⇧⌘ order; Mac and Windows forced; layout maps faked) and `crates/testmate-desktop/src/hotkeys.rs` tests. ★ = fails on the code before the fix (checked against a copy of the old `ui/` and mock: every ★ row failed there, the controls passed). Mock texts are copied from `hotkeys.rs` (F07-10); a new refusal text changes both.

| ID | Test | Level |
| --- | --- | --- |
| F07-1 | While recording, `hotkey_suspend {on:true}` is sent again every 8 s and stops after Esc ★; window blur stops recording with "Recording stopped. Click Record to try again." ★ | P |
| F07-2 | Recording a key another app holds: error names both keys, row stays OK, no Home banner ★ (Rust `register_new` ★); no old key: "No key was set." | U + P |
| P2-1 | Refused: ⌘F5, ⌥⌘F5, ⌃F2, Ctrl+F4/F5/F6, Alt+F8/F11/F12, ⌘F8, Alt+F2 (common); ⌃⌥⇧M/K, ⌃⌥K, ⌥⇧⌘Q (system, macOS); ⌥⇧⌘V (common) ★. Allowed: ⇧⌘F2, ⌃⌥⇧⌘K, Windows Ctrl+Alt+Shift+K. A stored Alt+F2 is migrated with the notice. Defaults and alternatives pass | U + P |
| P2-4 | A number-pad digit: "… is on the number pad. Use the number keys above the letters, not the number pad." | U + P |
| F07-3 | Mac key cap ⇧⌘F8 and the backend message ⇧⌘F8 agree ★ | U + P |
| F07-5 | Use these → "Keys changed. Press ⌥⇧⌘8 once…"; `first_key_check_done` only after `hotkey-check` ★; not arriving either → Open Settings / Keep and set later | P |
| F07-6 | Alternative set refused: backend text inside the card, focus on Open Settings ★ | P |
| F07-7 | Windows AZERTY layout map: the alternative Capture key reads Ctrl+Alt+Shift+8 ★ | P |
| F07-9 | Home Try again after the other app lets go clears the banner ★; Settings Try again: still taken / freed (Rust `register_all_with`) | U + P |
| F07-4 | Banner Open Settings focuses the broken row's Record, in view ★ | P |
| F07-23 | `sources["hotkeys.capture"]`: "Overridden by …", Record and Clear disabled, `hotkey_set` refused ★ | P |
| F07-12 | Clear on Capture: warning + Undo (focused) restores ⇧⌘F8 ★ | P |
| F07-13 | Set key from a notice: Record starts and the row keeps the notice text + "Press a new key." ★ | P |
| F07-20 | Result menu: `key` "з" with `code` KeyP marks Pass; "Process" with KeyF opens Fail ★ | P |
| P2-2 | Windows QWERTZ: code KeyY with layout "z" saves `…+Z` ★; macOS keeps the code (control) | P |
| F07-17 / P2-6 / F07-14 / P2-5 | Row message has no role=alert ★; "Press keys for Pass" while recording ★; Windows key caps one width ★; 460 px: no action name breaks ★ | P |

Manual (owner hands-on, real app): F07 checks 1–11 in `docs/review/F07-hotkeys.md` (AC-M04.2 per layout, Record after 12 s now stays suspended, VoiceOver ⌃⌥⇧M, Windows QWERTZ Z, Try again after quitting the other tool, `--config` key).

## F17 privacy-check leak fixes (19 Dec 2026)

Rule: nothing the tester left out, or never saw as a row, leaves the machine. Rust tests against the mock Jira in `crates/testmate-desktop/src/jira/flow_tests.rs`, `bug_tests.rs` and `queue.rs`. ★ = fails on the code before the fix (L1 and L2 checked by running the same assertions on a copy of the old crates; L3/L4 by reading the old code: rows only with `jira_attach_api`, `describe` read every API file).

| ID | Test | Level |
| --- | --- | --- |
| F17-2 / L1 | PDF unticked, Word kept, 413 once: the JPEG fallback sends the Word report only, never the PDF ★; the refused Word file is not sent again as "report only" (2 attach requests, F17 P2-3 ★); result `fallback: "wordJpeg"` ★, `leftOut` names the PDF; everything too large: queued with "Testmate sends only what you kept…", no PDF request at all (`f17_2_…`) | U |
| F17-1 / L2 | Leave out an image and the PDF, upload; the next check from Done has both unticked ★; zip row bytes = the kept image only (F17-6); unchanged after a plain re-export and a restart; a deleted run forgets the choice (`f17_1_earlier_…`) | U |
| F17-1 / L2 | Queued upload with an image left out; Retry now opens with that image and the unconfirmed Word report unticked ★ (`f17_1_retry_now_…`) | U |
| F17-1 | An old choice never unticks every report (`f17_1_the_report_rule_…`); the choice file survives a restart, a damaged file reads as empty (`left_out_choices_survive_a_restart`) | U |
| F17-4 / L3 | "API and console files" off: API and console rows listed as `sentAs: "report"`, `bytes: 0` ★; unticked: the sent report v2 shows "Left out by the tester" and neither the API URL nor the console text; only reports attached; v1 and the evidence files unchanged (`f17_4_in_report_…`) | U |
| F17-4 | Ticked `report` rows: printed, not attached, no new version; setting on: `reportAndFile` with sizes (`f17_4_ticked_…`) | U |
| F17-11 / L4 | Log bug with the API file unticked: no correlation ID in the posted description ★; ticked: present; `files[].correlationIds` lists it (`f17_11_…`) | U |
| F17-12 | `describe` without test data drops test data and data values, keeps step text; `omitTestData` kept in the draft, `includeTestData: false` on reopen (`f17_12_…`) | U |
| F17-1 / F17-4 UI | Mock: `jira_prepare` rows honour `include: false`; `sentAs` labels; result `leftOut` / `fallback` text (`ui-tests/tests/jira-f17-f19.spec.js`) | P |

## F17 pass 2, F18 and F19 Jira fix-now items (19 Dec 2026)

Rust against the mock Jira (`jira/flow_tests.rs`, `bug_tests.rs`, `tests.rs`, `queue.rs`, core `jira.rs`, `jira_bug_tests.rs`) and Playwright against the mock backend (`ui-tests/tests/jira-f17-f19.spec.js`, port 4480 in the fixer run). ★ = fails on the code before the fix: the 15 Playwright ★ tests were run against the old `ui/` copy with `UI_DIR` (all 15 fail there); the Rust ★ tests use new APIs, and the behaviour they pin was shown on the old code by the pass-2 scratch tests (`p2f18/qa_p2f18_tests.rs`).

| ID | Test | Level |
| --- | --- | --- |
| F17 P2-1 | Upload fails, Settings switch site: background pass and Retry now send not one request ★; `current_state` = otherSite; "Send to new site" moves the item to the new account as needsCheck, still not auto-sent (`f17_p2_1_switching_the_site_sends_nothing`); a queued bug is not sent either (`f17_p2_1_a_queued_bug_…`) | U |
| F18-4 / P2-1 | Stop during file 2 (mock delays it 5 s): result "1 of 2 files is on QA-1", item `stopped`, never auto-sent ★; Stop before anything went leaves no item (`f18_4_…`); an item left in flight is `stopped` after a restart ★ (`queue::…cut_off_by_a_quit…`) | U |
| F18-12/13 | Stop ends the request in flight in < 3 s and counts what landed (`stop_interrupts_…`); a 429 wait is reported (`a_429_wait_is_reported`); Retry-After seconds and HTTP dates (`retry_after_reads_…`); background and interactive Stops are separate ★ (`f18_13_…`) | U |
| F18-1 | 401 → reconnect; `requeue_reconnect` with another site changes nothing, with the same site → queued and sent (`f18_1_…`) | U |
| F18 P2-2 | Background pass waits while a Retry now check is open, sends after `close_check` ★; an item removed after the pass took its list is not sent ★ (`p2_2_…`) | U |
| F18 P2-3 | Background re-export then a failed comment: item version follows, next pass sends ★ (`p2_3_…`) | U |
| F18 P2-4 | Damaged queue file: the readable item survives a restart ★ (`p2_4_…`) | U |
| F18-5 / P2-5 | 503 → `Failure::Server` "Jira had a problem (503)…" ★; 400/409/415/422 → Rejected, needs action; Stopped / OtherSite never auto-retried (core `failures_map_to_queue_states`) | U |
| F18-15 | Attachment 401 with a revoked token is Auth, not too large (`attach_401_with_a_revoked_token_…`) | U |
| F16 P2-2 | Comment carries Build / Base URL / Browser lines (core comment test) | U |
| F19 P2-1 | Link POST 500: result `partial`, "Bug BUG-1 was created, but …", item carries the key; Retry now finishes the link, one create only ★ (`p2_1_created_but_not_linked_…`) | U |
| F19 P2-2 | Quit (timeout) during a slow create POST: the bug item was written first ★; after restart recovery the background pass finds it by label: one create, linked (`p2_2_quit_mid_create_…`) | U |
| F19-1/9/13 | Honest result texts; configured issue type wins; summary from the actual result (core `bug_result_text_is_honest`, `pick_issue_type`, `summary_prefill` asserts) | U |
| UI ★ | F17-5 left-out list + site in the check; F17-6 zip size follows ticks; F18-4 Stop text + "stays on Home"; stopped / reconnect / otherSite rows; F18-2 event refresh + toast; F18 P2-6 double click = one `jira_retry`; F18-5 500 text; F18-9 pasted link; F19-1/5 result + Open in Jira; F19-2 Cancel does not advance; F19 P2-3 UTF-16 summary; P2-4 `omitTestData` + "Jira default"; F19-4 step label + Remove asks first | P |

## F15 Verify run review fixes (19 Dec 2026)

Rust: core tests in `crates/testmate-core/src/verify.rs` and `manifest.rs`; folder and CLI tests in `crates/testmate-desktop/src/commands/verify.rs`; Jira tests in `crates/testmate-desktop/src/jira/flow_tests.rs`. Playwright: `ui-tests/tests/section-k-verify.spec.js` ("F15 Verify fixes"). ★ = fails on the code before the fix: the UI ★ tests were run against the pre-fix `ui/` copy (all ★ fail there); the Rust ★ tests use new types, and the old behaviour they guard is recorded by the installed app in `docs/review/F15-verify.md` (pass-2 adversary table: FIFO hang, 1.08 GB read through a link, forged last line, `Desktop.ini` passed, `files: {}` exit 0, `manifestVersion: 99` accepted, unreadable = Missing, wrong path = "not a run folder").

| ID | Given / when / then | Level |
|---|---|---|
| P2-1 | `session.jsonl` replaced by a FIFO, or a link to a FIFO outside: the check ends within 5 s, "Not a regular file" / "Not checked", no Jira key ★; an extra FIFO is reported; a manifest over 32 MiB is refused unread ★ (`fifo_and_linked_session_log_never_block_p2_1`, `huge_manifest_is_refused_p2_1`, core `pipes_and_devices_are_never_opened_p2_1`) | U |
| P2-2 | Names with newline, ESC, U+202E and U+200B are escaped and flagged; the last CLI line is the real `Result:` ★ (`planted_names_cannot_forge_the_cli_verdict_p2_2`, core `hostile_names_are_escaped_…`); UI shows `\u{202e}` and "Hidden characters in name", no U+202E in the DOM ★ | U, P |
| F15-2 | Run forgotten on this machine: `jiraKey` and Check against Jira use the verified folder log, result match ★ (`verify_against_jira_works_on_another_computer_f15_2`); an edited `session.jsonl` gives no key and no request to its issue ★ (`edited_session_log_is_not_trusted_for_the_key_p2_3`); UI `noKey` shows a sentence, never "on " with an empty key ★ | U, P |
| P2-3 | Raised version + a matching comment from another account: `noRecordForVersion` ★; same uploader v1+v2, folder v1: `olderVersion` ★; edited record: `edited`; a later copy by someone else is ignored (earliest counts) (`forged_edited_and_older_records_are_flagged_p2_3`); version bump with no record: red line ★ | U |
| F15-1 | Jira differs turns "Files:" red with "can't be relied on" ★; Jira match next to a changed file says "manifest.json matches", Files stays warn ★ | P |
| F15-3 | 500×380 viewport, mixed result: `#verify-rows` ≥ 100 px high ★ | P |
| F15-4 | Manifest has `appVersion`, `exportedAt`, `runStartedAt` (UTC ISO), absent fields skipped; an old manifest reads ★ (`app_version_and_utc_times_…`); UI meta "exported … UTC by Testmate …", old manifest "export time not recorded" | U, P |
| F15-5 | `#verify-summary` sits in the `role=status` `#verify-verdict`; `#verify-folder-path` is a `<p>` outside any live region; dialog `aria-describedby` has the verdict ★ | P |
| F15-6/15 | Result block: folder, check time, app version, run, versions, export line, real manifest SHA-256, counts, `Result:` last ★ (`result_block_has_the_manifest_hash_f15_6`, core `result_text_has_every_field_f15_6`); Copy result = Rust `resultText` + Jira line last ★ | U, P |
| F15-7 | 690 KB PDF as `Desktop.ini`/`desktop.ini`, PNG as `THUMBS.DB`/`Thumbs.db`, fake `.DS_Store`/`._x`, `.cache/x.png`, `.hidden.png`: Extra; real ones ignored ★ (`dotfiles_and_fake_os_files_are_extra_f15_7`, `fake_os_files_and_dotfiles_are_reported_f15_7`) | U |
| F15-8 | No folder / a file / permission denied: separate messages naming the path, no "Choose" on the CLI ★ (`path_errors_are_separate_f15_8`) | U |
| F15-9 | Unreadable file: "Can't read", exit 2, not Missing ★ (core + `unreadable_file_is_cant_read_f15_9`) | U |
| F15-10/12, P2-7 | `manifestVersion: 99` refused with the update message; `{}`/empty/garbage/version 0 = "damaged or not from Testmate"; `files: {}` = exit 2 "nothing to verify" ★ | U, P |
| P2-4 | `manifestVersion` = layout version 1, `reportVersion` separate ★ (`manifest_and_report_version_are_separate_p2_4`) | U |
| P2-5 | NFC and NFD forms of one name in one folder: both "Name clash", exit 1 ★ (`nfc_name_clashes_are_reported_p2_5`, in-memory host; macOS can't hold both names) | U |
| F15-11 | Error state: "Choose another folder…" focused; it calls `verify_run {}` again ★ | P |
| F15-20 | Cancel while checking calls `verify_cancel`, closes, focus returns ★; core/host stop with Cancelled (`cancel_stops_the_check`, `cancel_flag_stops_the_check_f15_20`) | U, P |
| F15-M1 | Real Jira: upload, then on a second computer without the run, Check against Jira gives match with author and time (Jira API shape of `author`/`created`/`updated` unverified) | M |
| F15-M2 | Windows: an extra file named with U+202E and a NTFS folder holding NFC + NFD twins (`P2-5`); `testmate-verify.cmd` output keeps the escapes | M |

## F04 / F05 / F09 / F13 backend review fixes (19 Dec 2026)

Rust: core tests sit in `crates/testmate-core/src/{run,report,model}.rs`; engine tests in `crates/testmate-desktop/src/session/review_fix_tests.rs`. ★ = fails on the code before the fix. Most of these tests use new commands or fields (undo, override, reviewReason, capturedUnmarked, preview), so the old code does not even compile them. The behaviour ones (in place, P2-1 key, P2-4 name, F13-1 drop) assert values that the old code got wrong.

| ID | Test | Level |
| --- | --- | --- |
| F09 P2-1 | A re-mark on a done step changes that attempt in place, with one "Changed during run" line and no new attempt ★; replay gives the same run (`a_re_mark_changes_…`, `a_change_during_the_run_…`, `marks_change_in_place_…`) | U |
| F09-2 | The same result twice logs nothing; the answer has `markUnchanged` ★ (`the_same_result_twice_…`) | U |
| F09-3 | `expectStatus` that does not match the step rejects with "The step changed; nothing was marked." ★ | U |
| F09-1 | `run_undo_mark` restores the previous result, draft and cursor; Retry, delete or Finish clears `lastMark`; "Nothing to undo" otherwise ★ (`undo_…`) | U |
| F09-9 | `advance` skips steps that are already marked and goes to the Quick slot after the last step ★ (`advance_skips_…`) | U |
| F04 P2-2 | Quick run: a capture on the slot adds an unnamed step at the end; a capture on step 1 after `run_go 0` adds to step 1; `run_go steps.length` is allowed ★ (`quick_run_slot_…`) | U |
| F04-1 | A captured step stores `text: ""`, never "Step N" ★; an empty `step_edit` keeps it unnamed | U |
| F04-7/8 | Finish `capturedUnmarked: "pass"` marks the captured steps Pass; `"leave"` keeps them Not run; a named step with no capture stays; unnamed, uncaptured steps go to Removed with the new notice ★ (`quick_finish_options_…`) | U |
| F05 P2-1 | `jiraKey: ""` on a case with a file key starts with no key ★ (`a_cleared_jira_key_…`) | U |
| F05 P2-3 | Import cleans `…/browse/QA-1423?x`, `qa 1423`; a bad cell gets a note and no key ★ (`import_cleans_jira_keys_…`, `jira_key_from_a_file_cell_…`) | U |
| F05-2 / F20 | Defaults: tester Settings > last run; baseUrl/browser/environment last run of the same file > trusted project `run:` > `--config` `run:`; `sources` names each ★ (`setup_defaults_follow_…`); a `run:` block is read and is no unknown setting (`run_block_is_read_…`) | U |
| F05-6/13 | `caseId`/`requestId` echoed; the run records screen and locale; the report prints Screen and Locale only when recorded ★ (`defaults_echo_…`, `screen_and_locale_print_…`) | U |
| F13-2 | Review Fail → Pass without `reviewReason` rejects; with it the change keeps `was` and `reason`, and the report prints both ★ (`review_corrections_need_a_reason_…`) | U |
| F13 P2-1 | Choosing the same status and text in Review logs nothing ★ | U |
| F13 P2-3 | The first rename keeps `originalText`; the report prints "Name edited in review (was: …)" ★ (`rename_keeps_…`) | U |
| F13 P2-9 | The deleted-step line names its result and image count ★ (`deleted_step_line_…`) | U |
| F13 P2-6 / EC-7.03 | Cover "Overall result changed in Review: A → B."; `run_override` needs a reason and an ended run, refuses Passed while a step is Fail, stops applying when a step becomes Fail, cleared by Continue testing ★ (`overall_change_and_override_…`) | U |
| F13-1 | The empty step added by Continue testing in a case run is removed at Finish ★ (`empty_continue_step_…`) | U |
| F13 P2-4 | A re-export after a Review change names the file with the result now (`…_Passed_v2`) ★ (`reexport_name_uses_…`) | U |
| F13 P2-8 | `preview_of` returns the PNG's own bytes under the cap and a resized JPEG above it ★ (`preview_is_capped_…`) | U |
| Mock | `ui-tests/tests/mock-backend.js` follows all of the above. Two specs changed: `bar-review-edit.spec.js` (Fail → Pass needs a reason) and `reopen.spec.js` (a captured Quick step has text "") | P |

## UI batch A: F02 Home, F03 Import, F11 app side (19 Dec 2026)

Playwright `ui-tests/tests/batch-a-home-import-api.spec.js` (34 tests) plus Rust units. ★ = fails on the `ui/` before the batch (31 of 34 checked by running the spec against a copy of the old `ui/` with the new mock).

| ID | Test | Level |
| --- | --- | --- |
| F02-2 | Delete dialog names the report folder and "(2 report files)"; no "0 reports" ★ | P |
| F02-P2-1 / F02-11 | Cancel, backdrop and Esc wait while `run_delete` runs ("Moving to Trash…", `aria-busy`), then the toast ★; a slow failure keeps the dialog open with the error and "Close any app that uses the folder, then try again." ★ | P |
| F02 codes | `queued` shows the text only ★; `partial` removes the row, keeps the message with Close ★ | P |
| F02-1 | A busy (uploading) row has the trash disabled with "Wait for the upload to finish" ★ | P |
| F02-P2-5 | Windows: Recycle Bin in the dialog, the button and the toast ★ | P |
| F02-P2-4 / P2-8 | RTL title isolated from the date (`bdi`) ★; list named Recent runs, focus to the next row after a delete ★ | P |
| F02-4 | `totalRuns` > 10: "Show all runs (N)" loads `runs_all`, "Show fewer" goes back ★ | P |
| F02-9 / F02-8 / F02-5 | Empty Home "Try the sample" ★; "Remove from queue" ★; three notices fold into one line and Recent runs stays on screen ★ | P |
| F02-6 / P2-3 | Review buttons line up with and without Verify ★; at 200% zoom the actions wrap under the title ★ | P |
| F03-17 | `missingColumn` opens the mapping dialog; picked columns import (`import_open {mapping}`) ★; same column twice refused ★; workbook asks for the sheet ★; legacy .xls error has no dialog | P |
| F03-17 core | `column_mapping_reads_a_file_with_other_header_names`, `column_mapping_picks_the_sheet` (core); `parse_file_mapped_uses_the_picked_headers` (desktop) | U |
| P2-4 / F03-6 | Notes and ignored lines in the panel ★; many skipped rows: neutral, counted, folded ★ | P |
| F03-5 / P2-3 | Long case ID at 720 and 920 px: title keeps its width ★ | P |
| F03-10 | No cases: names the file, offers Get sample files ★ | P |
| F11-1 | Contract fields: since, tab title, call time ★ | P |
| F11-2 | Stopped: reason, `stoppedAt`, "Record this tab", tab from `lastTabs` ★; `attachFailed` shows the browser error ★ | P |
| F11-6 | Installed but not connected: browser detail, no Attach row ★; load error keeps its text ★ | P |
| F11-7 | Console: errors pre-ticked from `suggested`, ticked ids sent as `consoleIds` ★; none ticked → `consoleIds: []`; older extension without ids → time-window console | P |
| F11-7 Rust | `ticked_console_entries_are_the_console_file_f11_7` (session); nm status/console pass-through (`stopped`, `stoppedAt`, `lastTabs`, `tabChosenBy`, `console_list`) | U |
| Mock | `mock-backend.js`: `runDeleteError`, `runDeleteDelayMs`, `busyRun`, `olderRuns`, `importError`, `apiState`, `apiConsole`; contract-shape `api_status`/`api_calls`. Changed specs: `api-evidence.spec.js`, `delete-time.spec.js` | P |

## F20 Settings and testmate.yml review fixes (19 Dec 2026)

Specs: `ui-tests/tests/f20-settings.spec.js` (UI + mock), updated rows in `jira-hotkeys-config.spec.js` (CF-01, CF-03*), `settings-capture.spec.js` and `section-k-notices.spec.js`; Rust tests in `crates/testmate-desktop/src/config.rs` and `prefs.rs`. ★ = fails on the code before the fix (UI rows checked against a copy of the pre-fix `ui/` with the new mock: every ★ row failed there; rows marked "Rust ★" are proved by the backend test, because the UI only shows what the backend sends). Also covers F22 P2-3, P2-4, P2-5 (same reader and rules for `--config`).

| ID | Check | Level |
| --- | --- | --- |
| P2-1 | Shared `outputDir`: `~/QA evidence` and `evidence/run` resolve under home / the file's folder; refused: `/Users/Shared/drop`, `\\host\drop`, `//host/drop`, `../../x`, `evidence/../../x`, `~/../../x`, `\x`, `C:x`, `C:\drop`, `~root/x`, a symlinked sub-folder (and below it) ★; `--config` relative = its own folder; refused value keeps the user's folder | U (Rust ★) |
| P2-2 | Project file that is a link: refused, target never read ★; `--config` link to a regular file: read; FIFO (project and `--config` link to FIFO): returns at once, "not a regular file" ★; folder refused; 70 KB file: "larger than 64 KB", no values ★; project error shows in `configError`, no trust dialog | U (Rust ★) + P |
| P2-3 | Duplicate key (top level and in `run:`), anchor, alias, `!!str` tag, `? key`, whole-file `{…}`: file unused with the line ★; not traps: `&`/`*` in URLs, quotes, comments, block scalars, flow values; escaped `"\u006futputDir"` shows as "Save reports to" in the summary ★ | U (Rust ★) |
| F20-6 | Trust dialog: body copy (P2-4) ★, change list with "Save reports to" first in warning style ★, refused rows and notes, file text only after **Show file** ★ | P |
| F20-2 | Esc on the dialog: no `project_config_trust`; Settings "not used yet" + **Decide…** reopens it; opening the case file again asks again ★ | P |
| F20-3 | **Stop using it** → trust false, banner "ignored"; **Use this file…** opens the dialog → trust true; focus back on the banner button ★ | P |
| P2-5 | Double-click Trust (300 ms backend) + Ignore → one call `[true]` ★ | P |
| F20-4 | Trusted project folder: `#set-outdir` shows it, **Change…** disabled with "Overridden by <path>", **Open folder** enabled; Stop using it → enabled, own folder ★ | P |
| F20-5 | Run keeps its project: run of the loaded file uses it; Quick run uses none; Resume (fresh Prefs) of the first run after loading another file uses the run's file; a run without one gets none; changed file → nothing ★ | U (Rust ★) |
| P2-6 | `--config` `run:`: `run.baseURL` unknown, `javascript:` base URL and non-text browser dropped with line, valid environment kept; a clean `run:` gives no notice ★ | U (Rust ★) |
| F20-1 | Broken user file: `configError` empty (one box) ★ Rust; UI shows `configError` without the suffix ★ | U + P |
| F20-7 | `ignoredKeys` are labels; `droppedShared` uses the label and "your own setting is used" ★ Rust | U + P |
| F20-8 | Tester placeholder "demo.tester (computer user)" ★ | P |
| F20-9 | Reset copy ★; mock reset keeps Jira site/email ★ | P |
| F20-10 | Reset unregisters the merged keys and registers the merged set (code review; needs an AppHandle) | Manual |
| F20-11 | OneDrive folder → warning ★; local folder → none; `cloud_folder` table (CloudStorage, Mobile Documents, `OneDrive - Demo Store`, Dropbox, not "Boxing") | U + P |
| F20-12 | 7 characters at 450 ms gaps then blur → exactly one `settings_set` ★ | P |
| F20-13 | `--config` notice closed with OK stays closed after restart for the same SHA, comes back after a change; user-file notices not remembered ★ Rust; texts name the file | U + P |
| F20-14 | Mock: `:` refused with the Rust text, `{env}` previews `https-demo.store.test`, trusted project merged into Capture | P |

## F22 command line review fixes (19 Dec 2026)

Tests: `crates/testmate-desktop/src/commands/cli/tests.rs` (parser, usage, `config check`), `crates/testmate-desktop/tests/cli.rs` (the built binary: exit code, stdout, stderr, killed after 10 s = a window opened, throwaway HOME), `prefs.rs` `a_missing_or_broken_cli_file_shows_on_home_f22_2`, `ui-tests/tests/f22-cli.spec.js`. ★ = fails on the code before the fix (old behaviour from the review probe tables: these opened the app or gave the wrong exit code).

| ID | Check | Level |
| --- | --- | --- |
| F22-1, P2-2, P2-9 | `-v`, `--verbose`, `--Version`, `--HELP`, `-help`, `--some-tauri-flag`, `-NS…`, `""`, `vérifier`, `சரிபார்`, `team.yml`, `/Users/demo/cases.csv`, `C:\cases\TC.csv`: exit 3, reason + usage on stderr, nothing on stdout, no window ★; `-psn_…` and no arguments still open the app; `--selftest` still runs | U + I ★ |
| P2-1 | Every argument is checked: `--config f -v`, `--help extra`, `-h verify`, `--version --json`, `--config f verify x`, `--selftest x` → exit 3 ★ | U + I ★ |
| F22-3 | `--config f` = `--config=f`; `--config`, `--config=`, `--config ""`, `--config -v` → "--config needs a file path." ★; two `--config` → "given twice" ★; relative path made absolute | U + I ★ |
| F22-2 | Missing `--config` file: `cliConfigError` notice with the absolute path, OK only, not the user-file text, kept after a settings save ★; YAML error: the reader's reason with the line, **Show file** ★; not repeated in `configError`; stderr line at start (main.rs, same text); Home row in warning style ★ | U (Rust ★) + P ★ |
| F22-4, P2-10 | `verify --help` / `-h` / `help` → verify usage on stdout, 0 ★; `verify --version` → version, 0 ★; `verify ""`, `verify --json` → 3 ★; `verify`, `verify a b` → 3 | U + I ★ |
| F22-5, P2-6 | Usage rows use the short name and fit 80 columns on the Mac; one `Full path: '…'` line, POSIX-quoted (`'` → `'\''`, `$` and backticks literal) ★; App Translocation path → "move … to Applications first" ★; Windows: `testmate-verify <folder>` row, double-quoted exe path and `testmate-verify.cmd` path ★ | U ★ |
| P2-7 | Echoed argument with newline, ESC, CR, RLO: escaped as `\u{…}`, one line, cut at 60 characters ★ | U + I ★ |
| P2-8 | `/?` = help on Windows (and `verify /?`), a usage error elsewhere; `testmate-verify.cmd` passes `/?` through (pinned) ★ | U ★ |
| F22-8, P2-3, P2-5 | `config check`: clean file → 0, verdict last after the separator ★; personal, unknown (top level, `run.`, `hotkeys.`), invalid output folder, invalid `run:` value, with lines, problems first → 1 ★; missing file (stderr), folder, FIFO (returns within 5 s), comment-only, empty, duplicate key, YAML error → 1 ★; `config`, `config check`, extra args, unknown subcommand → 3 ★; `config check --help` → 0 | U + I ★ |
| Manual | Windows: `testmate-verify /?`, `testmate-verify --help`, and `"…\Testmate QA Evidence.exe" config check team.yml` from cmd and PowerShell | Manual |

## F14 export review fixes, backend (19 Dec 2026)

Rust tests in `crates/testmate-desktop/src/session/tests.rs` (`mod f14`), `export/docx.rs`, `export/layout.rs` and `testmate-core/src/naming.rs`. ★ = fails on the code before the fix (checked in a workspace copy of the pre-fix tree: the P2-3, F14-4 checksum and F14-16 rows failed there; the other ★ rows use fields or settings the old code did not have).

| ID | Check | Level |
| --- | --- | --- |
| F14-1 / P2-4 | Word image `cx` ≤ text width on A4 and Letter, portrait and landscape ★; `pgMar` 1120 twips (2 cm) on every side, no `w:top="1985"` ★; `settings.xml` has no `useFELayout` / `balanceSingleByteDoubleByteWidth` ★; default tab 720 | U |
| F14-2 | `core.xml`: `dc:creator` = run tester, `dc:title` = report heading, created/modified = export time; no "unknown", no 1970 ★; XML escaping and control characters | U |
| F14-13 | Each `wp:docPr` has its own id and `descr` = "Fig N.K · … · step N · Status" ★ | U |
| F14-14 | `styles.xml` docDefaults: Calibri 11 pt | U |
| F14-11 | `paperSize: letter` → cover 612×792, wide step 792×612 (PDF MediaBox), step without image portrait, checksums portrait; Word `w:orient="landscape"` and `w:w="12240"` ★; `Paper::resolve(auto)`: en-US / en_US.UTF-8 / es-MX / fr-CA → Letter, en-GB / en-IN / de-DE / "" → A4 | U |
| P2-3 | A 1440×3000 first image shares the page with its step heading: page count = cover + steps + checksums ★ | U |
| F14-4 | Checksum error: "Fig 1.1 (step 1) was changed after capture, so it can't go in the report. Remove it in Review to export the rest." ★; read-only output folder (Unix): "Testmate can't write to <folder>. Choose another folder in Settings → Output and reports." ★ | U |
| F14-4 / F14-20 | 21 MB free and four 4K captures: "Not enough disk space to export. Free about N MB, then click Export report again.", nothing written ★; EC-1.08 test now expects `ExportError::NoSpace` at 5 MB | U |
| P2-5 | Tamil title → `glyphWarning` = "Some text uses characters the PDF can't show; the Word report has them." and `glyphWarning` in JSON ★; Latin-only run → null | U |
| F14-16 | Captures are `images/step-02_fig-2.1_<8 hex>.png`, `…fig-2.2…`; manifest and `verify_export` agree ★; `image_file_name` unit test | U |
| P2-2 | JPEG 90 kept only when smaller than the PNG (flat page stays PNG, `embedded()` = PNG); Word media named by real type (`.jpeg` ↔ FF D8 FF) in the AC-M13.R2 test and a docx unit test | U |
| Bench | 200 × 2880×1800 release, peak RSS / ms, before → after: PNG 370 MB / 695–776 ms → 388 MB / 718–770 ms; stamp 1.11 GB / 856 ms → 732 MB / 779 ms; JPEG 681 MB / 1640 ms → 373 MB / 1143 ms (PDF 53 → 33 MB). 10 and 50 images: same or faster | Bench (scratch) |
| Selftest | `--selftest` (release) passes; PDF/A preflight: no failures | Selftest |

| F20-5 follow-up | Quick-run defaults ignore the project `run:` block and use only `--config`; `sourceLabels` gives "From testmate.yml" / "From team.yml" for file-filled fields and nothing for the tester ★ (in `setup_defaults_follow_…`) | U |

## F06 capture bar window + F21 screenshot protection (19 Dec 2026)

Specs: `ui-tests/tests/f06-f21-bar-window.spec.js` (mock: `bar_take_focus`, `protection_override`, scenario `protectionSupported`), updated rows in `bar-review-edit.spec.js` (⋯ order), `capture-f08.spec.js` (Try again) and `settings-capture.spec.js` (refused box reverts); Rust tests in `crates/testmate-desktop/src/bar_window.rs` and `commands/capture.rs`. ★ = fails on the code before the fix. U = Rust unit, P = Playwright, M = manual (owner, real machine).

| ID | Test | Level |
| --- | --- | --- |
| F06-1 | Fail panel Save and Blocked Cancel each call `bar_release_focus` ★ | P |
| F06-2 / N5 | Focus bar after a mouse click: focused Capture has a visible outline (`#bar.kbd`); Esc calls `bar_release_focus` and drops the ring ★ | P |
| F06-3 | Quick-run step field calls `bar_take_focus` on focus and `bar_release_focus` on Enter ★ | P |
| F06-4 | Toast right edge left of the image count and Finish; still shown after 6 s of hover; hides after the pointer leaves ★ | P |
| N6 | "Type the step text first." still shown after 6.5 s; a click clears it ★ | P |
| F06-5 | Finish background `rgb(26, 122, 67)` ★ | P |
| F06-6 | `the_bar_is_480_by_112` | U |
| F06-7 | Planned step, 0 images: "Press Capture or …F8 · Expected: …"; gone after a capture ★ | P |
| F06-8 | Click / Enter toggles `aria-expanded` and wraps the text; Esc and a new step close it ★ | P |
| F06-9 | Screen Recording banner: "Try again" re-runs `run_capture`; banner starts right of "Step N/M" ★ | P |
| N7 | `#bar-live` = "Step 1 of 5, Not run" → "Step 2 of 5, Not run" after Pass; count reads "0 images for this step" ★ | P |
| N8 | `forcedColors: active`: bar buttons have a solid border ★ | P |
| N1 / F21-3 | tauri.conf `main` has `acceptFirstMouse` and `contentProtected` true — `main_window_config_accepts_the_first_click_and_is_protected_from_the_start` ★ | U |
| F06-12 / N4 / AC-M03.N1 | Layout key order-independent — `layout_key_is_the_sorted_monitor_list`; unplugged monitor → bottom-centre of the main screen — `a_bar_on_an_unplugged_monitor_comes_back_to_the_main_screen`; usable part rule — `on_screen_needs_a_usable_part_of_the_bar`; panel grows up inside the work area — `the_panel_grows_up_from_the_bar_inside_the_work_area`; positions per layout, capped, damaged file ignored — `positions_are_kept_per_layout_and_capped` ★ | U |
| F21-1 / P2-3 | Builds 18362/18363/19040 → Hide, 19041+ and macOS → Protect — `old_windows_builds_hide_the_bar_instead_of_protecting_it` ★; Settings hint on `protectionSupported: false` ★; no ⋯ item there ★ | U + P |
| F21-9 / P2-2 | Override on → effective off and the capture takes the Hide path; run end / another run → protected again — `the_run_override_wins_until_its_run_ends` ★; ⋯ item is a `menuitemcheckbox`, sends `{showInShares:true}`, reads off after Finish ★; hidden when the setting is off ★ | U + P |
| F21-4 | Refused save puts the box back; the second click sends `false` again (not `true`) ★ | P |
| F21-2 | Region overlay built with `content_protected(effective)` (code read; real share check below) | M |

Owner hands-on checks (real machines; the mock can't show native windows or protection):
1. **No focus steal (AC-M03.2, macOS + Windows):** type in TextEdit/Notepad, click Pass on the bar 50 times while typing between clicks; every keystroke stays in the editor; the first click always presses the button.
2. **Fail panel / Focus bar return:** Fail → type → Save → keep typing: text goes to the app under test. Focus bar key → Esc → typing goes back.
3. **Spaces and full screen (macOS):** Chrome full screen, switch Spaces, Mission Control, Stage Manager: the bar stays visible and on top.
4. **Multi-monitor:** drag the bar to the external display, finish, start a run: it opens there. Unplug the display during a run: the bar is on the laptop screen within about 1 s and the run log has `displayChanged`. Change resolution: same.
5. **Shares:** Zoom, Teams and Google Meet screen share with protection on: bar, Fail panel and region overlay are not visible to viewers; ⋯ "Show in shares": visible; Finish: hidden again. Protection off: visible.
6. **Windows builds:** 10 1909 (18363): protection on → bar absent from captured evidence (hidden during capture, no focus steal while typing in Notepad), Settings shows the old-build hint; 10 22H2 (19045) and 11: bar stays visible during captures and is absent from images and shares.
7. **Windows, protection off:** type in Notepad, press the Capture key, keep typing: text stays in Notepad.

## F10 Fail panel fixes and Fail severity (19 Dec 2026)

Specs: `ui-tests/tests/f10-fail-panel.spec.js` (mock: `draftError`, `stopError`, `attachError`, severity, E11 duplicate refusal, Log bug priority by name with options High/Medium/Low); updated rows in `api-evidence.spec.js` and `batch-a-home-import-api.spec.js` (attach on Save), `helpers.js` / `reopen.spec.js` (stop confirm) and `run.spec.js` (Blocked check in the panel). Rust: core `model.rs`, `run.rs`, `report.rs`, `jira.rs`, `jira_bug_tests.rs` (`*_f10_16`); desktop `session/f10_tests.rs`, `jira/bug_tests.rs`. ★ = fails on the code before the fix (the old `ui/` with the new mock).

| ID | Test | Level |
| --- | --- | --- |
| F10-2 | Focus in the box on open; caret at the end of saved text ★ | P |
| F10-6 | Visible "Expected: …" line ★ | P |
| F10-23 | `aria-required` on Fail and Blocked ★ | P |
| F10-1 | Failed autosave shows "Could not keep your note: …"; Esc keeps the panel and the text; retried; Cancel after recovery keeps the draft ★ | P |
| F10-22 | Delayed `run_set_status` + Esc/Cancel: no `draft_save`, one trip to the bar, no draft ★ | P |
| F10-7 | Empty Save: error, focus, `aria-invalid`, `aria-describedby`, no backend call ★; Blocked: "Choose why the step is blocked." on the select | P |
| F10-5 | Cmd+Enter (macOS) and Ctrl+Enter (Windows) save, with the hint (forced platform) ★ | P |
| F10-4 | Stop confirm: Keep testing and Esc change nothing; Stop run saves and stops ★ | P |
| F10-11 | `stopError`: "Saved as Fail, but the run did not stop: …"; retry sends only `run_stop` ★ | P |
| F10-3 | Attach then Cancel: no `api_attach` ★; Attach then Save: `api_attach` after `run_set_status` ★; `attachError` keeps panel + picks, Save again attaches ★ | P |
| F10-8 | Picks listed with Remove; reopened step shows "Attached: 1 API call", row checked + disabled ★; `attached_calls_carry_their_call_id_f10_8` | P + U |
| F10-9 | Esc in the preview returns to the list, focus on the row ★ | P |
| F10-18 | Mock refuses a duplicate attach (E11) ★ (old mock) | P |
| F10-16 | Severity none by default, keyboard reachable, sent, kept on reopen, shown in Review ★; Blocked/Skip have none; Log bug Major → Priority High with note ★, Critical → Jira default with note ★ | P |
| F10-16 | Kept on Fail only, revert/correct rules, replay — `fail_severity_is_kept_on_fail_only_f10_16`; old attempts read — `severity_words_and_old_attempts_f10_16`; report — `report_shows_fail_severity_f10_16`, `report_prints_severity_f10_16` (Word + PDF text); old logs open — `old_logs_without_severity_still_open_f10_16`; session — `severity_is_saved_on_a_fail_and_shown_f10_16` | U |
| F10-16 / F19-14 | `priority_for_matches_by_name_f10_16`; POST body carries priority `{id:"2"}` + "Severity: Major" — `severity_sets_the_priority_of_a_new_bug_f10_16`; no match leaves Jira's default — `unmatched_severity_leaves_the_jira_default_f10_16`; `{id}` select values taken — `select_values_in_the_form_shape_are_taken_f10_16` ★ | U |

Real-site checks (not done; mock only): on a real Jira Cloud site, read the createmeta Priority option names (default scheme: Highest, High, Medium, Low, Lowest) and confirm a Major Fail creates a bug with Priority High; on a site with a custom scheme without those names, confirm the bug keeps the default priority. Also check a team-managed project whose Bug screen has no Priority field.

## Screen batch B: F04 Quick run, F05 Run setup, F09 marking, F13 Review, F14 Export/Done (UI) and F16 Retest (19 Dec 2026)

Playwright `ui-tests/tests/batch-b-screens.spec.js` (36 tests) plus Rust units. ★ = fails on the `ui/` before the batch (36 of 36, run against a copy of the old `ui/` with the new mock).

| ID | Test | Level |
| --- | --- | --- |
| F04-8 | Finish with captured steps and no result asks; Mark Passed sends `capturedUnmarked: "pass"` ★; Esc keeps testing, no `run_finish` ★ | P |
| F04-6 / P2-1 | Title hint `Leave empty to use "Quick run HH:MM".` ★; a typed step name is saved (`step_edit`) before a hotkey's `run_set_status` ★ | P |
| F05-3 | All errors at once under their fields, `aria-invalid` + description, focus on the first, no `run_start` ★ | P |
| F05-13/14 | Environment sent with screen and locale; auto line names OS and locale; "From team.yml" goes when the tester types ★ | P |
| F05-1 / F05-4 | A pick fills the case key, never over a typed key ★; Enter before a pick says "Pick a case to start." ★; a one-case file is picked (run.spec) | P |
| F09-1 / P2-3 | Mark toast with Undo → `run_undo_mark` ★; one undo list: Undo takes back the Pass, then the capture ★ | P |
| F09-2 / F09-9 | Double-click on Pass marks one step ★; Pass sends `expectStatus` + `advance: true`, no `run_go` ★ | P |
| F09 P2-5 / F09-8 / F09-6 / F09-7 | `aria-pressed` and chip `data-glyph` ★; all marked: hint and focus on Finish ★; "4 steps are not run. Finish anyway?" ★ | P |
| F09-5 / F13-9 / F05-6 | Panel from the Result menu returns to it ★; missing thumbnail placeholder ★; a late defaults answer keeps the typed URL ★ | P |
| F09-10 / P2-1 | Review reason and counts, count jumps to the step, Not run card class ★; "Changed during run: Fail → Pass … (was: …)" ★ | P |
| F13 P2-1 / F13-2 | Choosing the current status sends nothing ★; Not run → Pass asks a reason ★; Fail → Pass reason form, error with `aria-invalid` (bar-review-edit.spec) | P |
| F13-14 / P2-6 / P2-7 | Override with a reason (`run_override`), banner "(set in Review)", clear ★; "Overall result changed in Review: A → B" and the live announcement ★ | P |
| F13-3 / F13-4 / F13-8 | Viewer: Blob from `evidence_preview`, ← →, Esc back to the thumbnail ★; Remove inside the viewer ★; last-step trash `aria-disabled` and focusable ★; Remove keeps focus in the card (k-fixes3 6b) | P |
| F13-7 | While busy, edit controls are off and described by the busy note; back on after (k-fixes3 6c) | P |
| F14-7 / F14-8 | Both file names; Open Word → `docx`, Open PDF → `pdf` ★; glyph warning above the actions with "Where: cover; steps 1–3." ★ | P |
| F14-5 / F14-3 / F14-6 | No Trash: Keep focused, Review `aria-busy` + inert while the prompt waits ★; export questions are named groups ★ | P |
| F14 paper | Paper size select saves `paperSize`; JPEG hint "some loss of detail" ★ | P |
| F16-7 / F16-10 | Build sheet first; Esc creates nothing; Start sends the trimmed build; bar Retest tag ★; label "Retest this case" + hint (k-fixes2 5); U1-1c rewritten: build from the sheet, Cancel creates no run | P |
| F16-3 / F16-6 / P2-3 | Review header Retest for an ended failed run; "Retest of the run of … (Failed)."; hidden while active ★; Home row "Retest" ★ | P |
| F16 P2-1 | Quick-run retest: earlier screenshot as a reference in the bar, names kept, no images in the new run ★ | P |
| F16 Rust | `retest_header_clears_the_build_and_keeps_the_rest` (core); `retest_takes_the_sheet_build_and_settings_tester_and_needs_an_ended_run`, `quick_run_retest_keeps_names_and_shows_earlier_images_as_references` (docx "Retest of"), `output_file_names_the_word_and_pdf_report_of_the_last_export` (session) | U |
| Changed specs | `helpers.js` (`leaveUnmarked`, `finish` answers the Finish question), `bar-review-edit`, `delete-time`, `k-fixes2`, `k-fixes3`, `real-use`, `reopen`, `review-export` (`open_output` now `['pdf','folder']`), `run`, `section-k-basics` U1-1c, `f06-f21-bar-window`. Mock: binary results reach JS as ArrayBuffer; `retest_start {build}`, `retest_info`, `docxName`/`pdfName`, `open_output` docx/pdf | P |

## Final sweep (19 Dec 2026)

| ID | Test | Kind |
| --- | --- | --- |
| F16-5 | Retest upload comment says "Retest of the run of … (Failed) · run ID …"; none for a first run ★ (core `adf_comment_has_marker_and_no_empty_text`, desktop `retest_comment_names_the_earlier_run`) | U |
| F21-5 | `cliUserOnly` notice and `config check` use "Hide Testmate from screenshots and screen sharing" (`prefs.rs` notice test, `commands/cli/tests.rs`, `tests/cli.rs`, `section-k-notices.spec.js`) | U + P |
| F21-7 | Settings at 900×320, Capture tab scrolled, protection unticked: "✓ Saved" and Back are in the viewport ★ (`f20-settings.spec.js`) | P |
| F13-13 | Removed rows: deleted steps named, label unchanged after another restore; image row "Step N image · time" with N now, and a thumbnail ★ (`removed_labels_stay_true_across_deletes_and_restores`, `section-k-review.spec.js` "F13-13 Removed rows") | U + P |

## Section L (MCP), C0 contract, 19 Dec 2026

| Test | Kind | Proof | Result |
|---|---|---|---|
| ★ `mcp::tests::tool_schemas_have_no_path_fields` (B3) | R | guard: added `outputPath` to `RunExportIn` in a scratch copy | fails there ("run_export: input field outputPath"); passes on C0 |
| `mcp_schemas_snapshot`, `mcp_codes_snapshot`, `tool_inputs_reject_unknown_nested_field` | R | — | pass |
| `sanitize_vectors_match` (43 vectors in `testdata/sanitize-vectors.json`), `untrusted_cut_at_4k_char_boundary` | R | — | pass |
| L-S conformance: `tool_definitions_follow_the_spec_rules`, `annotations_are_complete_and_right`, `tools_validate_against_the_official_mcp_schema` (3 versions), `schemas_compile_and_outputs_match_them`, `protocol_constants_hold` | R | — | pass |

Snapshots: `UPDATE_SCHEMAS=1 cargo test -p testmate-core mcp` rewrites `crates/testmate-core/src/mcp/schemas.json` and `docs/dev/mcp-codes.json`; run it twice, because `include_str!` only sees the new snapshot on the next build. Review the diff before committing.

## Section L (MCP), P1 actor and events, 19 Dec 2026

| Test | Kind | Proof | Result |
|---|---|---|---|
| ★ `session::agent_tests::old_session_log_reads_as_human` (B4) | R | guard: `#[serde(default)]` off `Event::actor` → fails ("rec.dropped_lines.is_empty()"); doesn't compile on 6ac4d59 (no `Actor`) | pass |
| ★ `run::tests::later_agent_write_clears_confirmation` (FD-21) | R | guard: `mark_result` carries `confirmed_by` over → fails ("confirmation cleared") | pass |
| ★ `run::tests::undo_reject_restores_unconfirmed` (FD-21) | R | guard: `ResultUnrejected` arm emptied → fails (status stays Blocked) | pass |
| `eventlog::tests::human_event_lines_byte_equal` (golden `testdata/human-event-lines.jsonl`, written by 6ac4d59) | R | — | pass |
| `eventlog::tests::a_cut_at_any_byte_keeps_every_whole_agent_line_ac_m07_1` (AC-M07.1) | R | — | pass |
| `agent_actor_keeps_raw_name_8_chars_of_child_id_and_request_id`, `agent_line_reads_in_a_build_without_actor` (L-E1 16), `human_only_events_from_an_agent_are_counted_unknown` | R | — | pass |
| `run::tests::agent_status_sets_unconfirmed_result`, `confirm_with_agent_actor_ignored`, `reject_and_unreject_by_an_agent_are_ignored`, `undo_of_a_mark_restores_the_ai_result_before_it`, `agent_steps_notes_and_images_are_marked`, `rev_skips_agent_activity_and_request_ids_replay` | R | — | pass |
| `session::agent_tests::acting_marks_agent_events_and_puts_human_back` (Err and panic), `run_changed_after_each_commit_with_rev_and_actor`, `agent_activity_does_not_move_rev` | R | — | pass |
| `sanitize_vectors_match` + 4 S-4 vectors (C0 QA fix) | R | old check → fails (`reserved-after-other-symbol unverified`) | pass |
| ★ `config::tests::cli_config_cannot_set_allow_ai_apps_or_pause_key` (X3, FD-20) | R | `#[ignore = "P2"]`: passes today for the wrong reason (`pauseAgents` is no action yet); run and guard-prove in P4 | ignored |

P2/P3 ★ tests that need code that doesn't exist yet, still to write in their phase: `mcp::tests::{no_mcp_socket_while_allow_off, stale_socket_removed_at_start, replayed_call_on_new_connection_refused}`, `mcp::limits::tests::fifth_child_in_60s_refused`, `mcp::dispatch::tests::agent_args_cannot_claim_human_or_confirm` (the core half is `tool_inputs_reject_unknown_nested_field` + `wire` `unknown_fields_and_kinds_are_refused`), H `limit_21st_call_in_one_second`, H `fixture_with_private_details_leaks_nothing_and_fits_256k`. Already present: `mcp::tests::tool_schemas_have_no_path_fields` (C0).

## Section L value review, build-now items, 23 Dec 2026

Spec: the value review (#1, #3, #4, #7, #8, #11, #12, #13, #16). The ★ proof runs each ★ spec against the UI before this change, rebuilt from the dropped stash and the untracked backup, with `UI_DIR=<copy>/ui`. Every ★ below fails there and passes now.

| Test | Kind | Proof | Result |
|---|---|---|---|
| ★ #7 `agents-consent.spec.js` "with a 40-character name the {480, 400} px bar still shows 'wants to control this run' and 'not verified' in full" (range rect inside the question, not clipped, row ≤ 34 px) | P | old UI: `verb: false, nv: false` at both widths | pass |
| #8 `agents-consent.spec.js` "a new app: …" body says "It will ask you again before it starts or controls a run." | P | — | pass |
| ★ #3 `agents-settings.spec.js` "after Copy the tester is told to restart the app (or start a new session) and what to ask" (+ the Copy, clipboard-refused and .mcpb lines updated) | P | old UI fails | pass |
| ★ #4 `agents-settings.spec.js` "Add to VS Code and Add to Cursor ask the app to install it" + "an install link that does not open says why" | P | old UI: no button | pass |
| ★ #4 `mcp::setup::tests::install_links_carry_the_copy_json_server_and_nothing_else` (VS Code and Cursor links decode to the Copy JSON server; a path with spaces, `&`, `#`, `%`, `+`, quotes or `é` stays one value; no link for the other apps) | R | guard `uri_component` made the identity → fails | pass |
| ★ #1 `agents-settings.spec.js` "Home: the AI apps line": on/who is connected, Pause/Resume with focus kept, follows `ag-state`, gone when off, never on the bar | P | old UI fails (3 of 4; "nothing while off" is not ★) | pass |
| ★ #11 `agents-review.spec.js` "Next to check goes to each result still to check in order, then starts again" | P | old UI: no button | pass |
| ★ #12 `agents-review.spec.js` "Confirm all shows each result's note (cut to 80) and says when there is no screenshot" (the note is text, never markup) | P | old UI fails | pass |
| #13 wording: "set by AI apps?", "AI app activity (n)", "put back the AI app's result", "back to the AI app's result" (`agents-review.spec.js` updated) | P | — | pass |
| ★ #16 `agents-jira.spec.js` "a refused ask is told to the tester (toast, or the strip on the bar); nothing opens" | P | old UI fails | pass |
| ★ `mcp::jira_tools::tests::a_panic_in_the_emitter_never_leaves_the_context_busy` (and a second context is not busy while one waits) | R | guard `Waiting`'s drop emptied (remove after `recv_timeout` only) → fails "busy" | pass |

The P5 flake in `prepare_says_check_opened_only_when_the_window_opened_it` had this root cause. `jira_tools::open` keyed waiting opens by the context's **address**, and removed the entry only after `recv_timeout`. A panic in between, from another test's failing emitter assert, left the entry behind. A later test thread on the reused stack then got a `Ctx` at the same address and was told `busy`. Fixed with `Ctx::id`, a per-process counter, and the `Waiting` drop guard. The full unit suite ran 20 times in a row after the fix.

`agents_get` is now read once at boot for Home's line, so `agents-settings` "loads its code on first use" counts the pane's own read.

## Section L QA pass 1 fixes (P7 optimisation round 1), 23 Dec 2026

Spec: spec-mcp "QA P7: pass 1 fixes". **old** = fails on the code before this change; **guard** = fails with the named guard removed in place (file copied aside, edited, test run, copied back, `cmp` clean).

| Test | Kind | Proof | Result |
|---|---|---|---|
| ★ F1 `core::mcp::tests::input_problem_names_the_field_and_the_rule` (type, enum, range, empty, length, pattern, items, unknown key never echoed, no-input tools, 200-char cap) | R | new module; guard: `input_problem` returns `None` → fails | pass |
| ★ F1 `mcp::child` unit test (id 6) and H `protocol_errors_and_tool_failures` bad-input loop (actor, limit 0, limit "5", cursor "zzz" → `isError`, `bad_input`, exact text) | R/H | old: −32602 | pass |
| ★ F2 `mcp::write_tools::tests::capture_failures_name_what_to_do` (PermissionMissing, NoMonitor → `capture_blocked`; region off every screen → `region_off_screen` (Q2-4); Backend, Other → `failed`; no figure saved) | R | guard: `shutter_code` always `Failed` → fails | pass |
| ★ F4 `mcp::setup::tests::save_mcpb_names_the_running_app` (`~/Applications` and Program Files not off; manifest validates with the real path; the standard path equals the release bytes) | R | old `nonstd_path`: `~/Applications` was off → fails | pass |
| ★ F5 `core::mcp::tests::served_schemas_use_only_standard_formats` | R | old snapshot (`uint32`, `uint`) → fails | pass |
| ★ F6 `core::mcp::tests::counted_texts_are_singular_for_one_and_say_ai_app` + report tests ("AI app actions: 2 results (1 confirmed in Testmate, 1 not confirmed), 1 screenshot.") | R | old: "1 agent results" → fails | pass |
| F7 H `limit_21st_call_in_one_second` on a frozen clock (`TESTMATE_MCP_TEST_CLOCK=frozen`), `retryAfterMs == 1000`, no wall-time assert | H | — | pass |
| ★ VS Code key: `mcp::setup::tests::snippet_is_abs_path_and_mcp_no_env` reads `mcpServers` for every JSON app; `agents-settings.spec.js` Copy JSON for VS Code gives `mcpServers.testmate = {type, command, args}` and the new next steps (VS Code, Cursor) | R/P | old: `servers` key and "restart" text → fails | pass |
| ★ bar row `agents-consent.spec.js` "at 480 px the usual app names show in full, with the countdown at the end of line 2" | P | old layout copy (`UI_DIR`): name cut, countdown beside the buttons → fails | pass |
| F3 CI `mcp-conformance` (macOS): every release `.mcpb` passes `@anthropic-ai/mcpb@2.1.2 validate`; Inspector `runs_list limit=0` is a `bad_input` tool error | C | run locally: both manifests "Manifest schema validation passes!" | pass |

## Section L QA pass 2 fixes (P7 optimisation round 2), 23 Dec 2026

Spec: spec-mcp "QA P7: pass 2 fixes". **old** and **guard** as in the pass 1 table.

| Test | Kind | Proof | Result |
|---|---|---|---|
| ★ Q2-1 desktop `tests/size_guard.rs` `shipped_app_code_avoids_the_known_binary_size_traps` | R | guard: a format-guessing reader planted inside `preview_of` (session.rs:4055) → fails; a typed `from_str::<…eventlog::Event>` planted in `run_headers` (session.rs:2099) → fails; restored, `cmp` clean | pass |
| ★ Q2-1 core `tests/size_guard.rs` `shipped_event_log_code_has_one_event_decoder` + `guard_reads_code_after_a_test_module_and_skips_only_test_items` | R | guard: `from_value::<EventKind>(json!(…))` planted in `unknown_event` → fails | pass |
| ★ Q2-2 `mcp::setup::tests::snippet_is_abs_path_and_mcp_no_env` (VS Code keys `args, command, tools, type`, `tools == ["*"]`) + `agents-settings.spec.js` Copy JSON | R/P | guard: `tools` dropped → fails | pass |
| ★ Q2-3 `session::review_fix_tests::preview_of_a_non_png_says_not_png_not_missing` + `batch-b-screens.spec.js` "a file that is not a PNG says so in the viewer" (and "another reason still says missing") | R/P | guard: `AppError::Other` again → fails; UI copy without the `not_png` branch → fails | pass |
| ★ Q2-4 `mcp::write_tools::tests::capture_failures_name_what_to_do` (`Ok(None)` → `region_off_screen`) + `agents-review.spec.js` every code has UI copy | R/P | guard: `NoRegion` again → fails | pass |
| ★ Q2-7 `mcp::setup::tests::where_names_the_file_in_the_platform_s_own_form` + `agents-settings.spec.js` "on Windows every setup path is %USERPROFILE%\…" / "on a Mac … stay ~/…" | R/P | guard: `home_file` Mac form on Windows → fails; UI copy with `home` always `~/` → fails | pass |
| ★ Q2-8 `mcp::setup::tests::home_on_windows_is_the_profile_folder_even_with_a_git_bash_home` | R | guard: `HOME` first on Windows → fails | pass |
| Q2-5 release `--selftest` (temp HOME and TMPDIR) | S | — | passed, exit 0 |

## Section L final review fixes, 23 Dec 2026

Spec: spec-mcp "Final review fixes". **guard** as in the pass 1 table: the fix reverted in place, the test run, the file restored.

| Test | Kind | Proof | Result |
|---|---|---|---|
| ★ 2 `mcp::write_tools::tests::activity_500_limits_one_event_one_row_no_payload` (500 over-limit calls → 1 logged event; next minute → 2) | R | guard: always log → fails | pass |
| ★ 3 `mcp::run_tools::tests::agent_cases_file_is_capped_by_cases_and_by_size` (500 cases, then 1 MB → `cases_full`, file unchanged) | R | guard: no room check → fails | pass |
| ★ 4+5 core `run::tests::reject_restores_the_testers_note_and_severity` (Fail/Major + "Login slow" back; later tester note stays; old reject line reads) | R | guard: `note: None` → fails; `severity: None` → fails | pass |
| ★ 7 `mcp::server::tests::off_closes_even_when_the_save_fails` | R | guard: save before close → fails | pass |
| ★ 8 `mcp::store::tests::a_name_sharing_the_short_hash_prefix_never_takes_another_apps_row` (birthday pair on 8 hex) | R | guard: 8-hex id → fails | pass |
| ★ 9 `mcp::project::tests::scrub_catches_percent_encoded_private_values` (vectors `privateScrub`) | R | guard: no encoded forms → fails; no `%XX` boundary → fails | pass |
| 6 `mcp::child::tests::only_a_busy_pipe_is_tried_again_and_only_in_time` | R | — | pass |
| 1, 6 Windows code: clippy `-D warnings` for `x86_64-pc-windows-msvc` in a scratch crate with the new `accept_loop` and `open_pipe` (the desktop crate can't cross-build: ring's C build) | S | — | clean; runtime only on Windows CI |


### Section L CI fixes (23 Dec 2026)

| Test | Kind | Proof | Result |
|---|---|---|---|
| ★ core `mcp::tests::tools_validate_against_the_official_mcp_schema` (an error has no `structuredContent`; code in `_meta`; text starts `stale: `) | R | guard: `structuredContent` back on errors → fails | pass |
| ★ core `mcp::tests::limit_refusal_carries_retry_after_in_meta` | R | same guard → fails | pass |
| ★ H `protocol_errors_and_tool_failures` and every harness refusal (`refusal_shape`: no `structuredContent`, `_meta` code, `<code>: ` text) | H | same guard → fails | pass |
| CI step "Inspector CLI - a bad input is a tool error naming the field", run locally against a debug build (Inspector 2.20.0: exit 5, result on stdout) | S | — | pass |
| Inspector CLI by hand against the debug test app: `tools/list` (15), `runs_list` success, `run_get` unknown id → `unknown_id:` text + `_meta` | S | — | pass |
| nm-host `winsec::tests::mcp_secret_dacl_readback` (an older folder narrowed to one ACE: inheritable ACE uses `FA`) | R (Windows CI) | — | CI |
| nm-host `paths::tests::socket_path_falls_back_for_long_home` gated to Unix | R | — | pass (Mac) |

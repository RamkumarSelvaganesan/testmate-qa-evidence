# Testmate QA Evidence: test plan (v0.9 build, current scope)

Owner: QA. Scope now: M1, M2, M5, M6, M7, M8, M13, M14 and the disk guard.
Layers:

- **Core unit:** `cargo test -p testmate-core`, pure Rust, no OS.
- **Desktop unit:** `cargo test -p testmate-desktop`, the session engine with the fake capturer and a temp folder.
- **Selftest:** the desktop binary with `--selftest`, a whole synthetic run to a real export, with every file and hash checked. It runs in CI and on each tester machine.
- **UI:** `cd ui-tests && npm test`, Playwright with Chromium on `ui/`, against the mocked IPC in `ui-tests/tests/mock-backend.js`.
- **Manual:** a human on a real Mac or PC.

## Coverage map

| AC / rule | What is checked | Core unit | Desktop unit | Selftest | UI | Manual |
| --- | --- | :-: | :-: | :-: | :-: | :-: |
| AC-M01.1/.2 | Import speed: 5,000 rows in under 3 s; 50,000 rows with cancel | | x (timed) | | | x (reference Mac) |
| AC-M01.3 | Cell text kept as shown (`=SUM`, `1-2`, `007`) | x | | | | |
| AC-M01.N1 | Bad rows listed with row number and reason; good rows load (`samples/TC-bad-rows.csv`) | x | | | x (bad-rows box) | |
| AC-M01.N2 | .xls is refused with a save-as message | x | | | | |
| M1 flow | Open test cases → Setup → case list | | | | x | |
| AC-M02.1 | Quick run title `untitled_<date>_<time>` | x | x | | | |
| AC-M02.2 | Capture with no current step creates a step | | x | | x | |
| AC-M02.N1 | Finish disabled with 0 captures | | x | | x | |
| AC-M05.1 | PNG flushed and renamed; SHA-256 taken first | | x | x | | |
| AC-M05.2 | Bar, toast and panel absent from the image | | | | | x |
| AC-M05.3/.4 | Multi-monitor, region reuse | | | | | x |
| AC-M05.5 | Toast "Saved Fig N.M" after a capture | | | | x | x (5 s, Undo) |
| AC-M05.N1 | Black-image warning | x | | | | |
| AC-M06.1 | Fail needs actual; Blocked needs category and actual; Skip needs reason | x | x | | x (mock and UI error text) | |
| AC-M06.2 | Overall result rule, all 5^5 combinations | x (exhaustive) | | x | x (Review/Done label) | |
| AC-M06.3 | Retry adds an attempt | x | x | | | |
| AC-M06.N1 | Override to Passed refused with a Fail | x | | | | |
| Stop run | From Fail: rest Blocked "Blocked by failure at step N"; from bar: Not run | x | x | | x (reaches Review) | |
| AC-M07.1 | Kill at random points: 0 committed events lost | x (truncation fuzz) | x | | | x (kill -9 soak) |
| AC-M07.2/.N1 | Resume restores everything; damaged last line dropped with notice | x | x | | | x |
| AC-M08.1 | DOCX + PDF + original images in report order | | x | x | | x (Word, Preview) |
| AC-M08.3 | Export needs no network | | x | x | | x (Wi-Fi off) |
| AC-M08.N1 | Export with Not run asks to confirm | | x | | x | |
| AC-M13.R1–R7 | Tokens, `NA`, sanitising, folder clash `_2`, path budget | x | x | | | |
| AC-M13.R8 | Captures are PNG; originals kept | | x | x | | |
| AC-M14.1 | First launch shows the pre-check; later launches show Home | | | x (prints report) | x | x |
| AC-M14.2 | One Fix per fixable item; Fix calls `precheck_fix` | x (catalogue) | | | x | x (opens Settings pane) |
| AC-M14.3 | Only Required items block; features-off banner | x (`summarize`) | | | x | |
| AC-M14.N1 | No network: Fix says so, capture still works | | | | | x |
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
| HK-02 | AC-M04.1, J4 | Record on Pass; press Ctrl+Alt+P | `hotkey_suspend {on: true}`; `hotkey_set {action: "pass", accelerator: …Alt…+P}`; `hotkey_suspend {on: false}` |
| HK-03 | J4 | Record; Shift+P, then P; Esc | Nothing saved; suspension ends |
| HK-04 | J-R1 9 | Record; Alt+F4 | "Reserved by the system"; nothing saved |
| HK-05 | J4 | Clear on Region | `hotkey_set {action: "region", accelerator: ""}` |
| HK-06 | AC-M04.2 | Region key used by another app at start | Row "Used by another app" |
| HK-07 | J-R1 8 | Record a key another app holds | Row "Used by another app"; old key kept and shown; nothing saved |
| HK-08 | J4 | Record Pass as Ctrl+Shift+F8 | "Same as Capture" |
| HK-09 | AC-M04.N1, J-R2 6 | Two keys fail at start | Home "2 hotkeys could not be set" with Open Settings |
| HK-10 | J-R2 6 | No failures | No banner |
| KC-01 | AC-M04.3, J-R1 1, J-R2 10 | First launch; `hotkey-check {ok: true}` | `first_key_check_done`; prompt gone; no screenshot taken |
| KC-02 | J-R1 1 | First launch; nothing for 10 s; Use these | `hotkey_alternatives_apply` |
| KC-03 | J-R2 10 | Same | The alternative set shown is Alt+Shift F7, F8, F9, F10 |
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

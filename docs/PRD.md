# Testmate QA Evidence — PRD and design

Dec 18, 2026 · @Ram · Draft for review

> **Build status, 19 Dec 2026:** the M1–M14 Must features (except M12 signing, which the owner excluded: builds are unsigned and free) and S2, S3, S3b, S5 and the S7 v1 slice are built (section K, committed as ae8eb04; main at 5db80c1). S1, S4, S6, S8, S9 and S10 are not started. Section L (AI apps over MCP: 15 tools, 2 prompts, per-app and per-run consent, Review confirmation) is built. Per-item status is in [Build status](#build-status-19-dec-2026).

## Summary

Testmate QA Evidence is a free, open-source desktop tool that turns a manual test run into a finished evidence report. Load your test cases, press one hotkey per step, and get a step-by-step Word and PDF report saved on your computer. Uploading it to Jira is optional. It replaces the loop of testing, pressing Print Screen, pasting into Word and attaching files by hand.

- **Who:** manual testers and QA leads in any company, any domain and any test management setup, on macOS and Windows.
- **MVP (v0.9 pilot beta):** 14 Must features, M1–M14: test case import (Excel, CSV, plain text), Quick run, a capture bar run by global hotkeys, capture, step statuses with a defined overall result, crash-safe auto-save, DOCX + PDF + image export, optional Jira Cloud upload behind a privacy check, settings, signed installers (M12; excluded for now by the owner: builds ship unsigned at no cost), capture and output settings, and a first-run pre-check that installs anything missing with one click.
- **v1.0 launch:** adds S7 API and console evidence and the Should features that are ready (see Release plan and gates).
- **Design rule:** zero config to start; one Settings screen and one `testmate.yml` file for everything else.
- **Design of record:** the clickable prototype and flow video (see Screens and UX).
- **Built on:** an earlier in-house screen-capture prototype and its feature notes, written by the project lead (see Appendix A).

**Works with nothing uploaded.** Neither a test case file nor Jira is required. Quick run starts with no file. A run with no Jira key, or with Jira not set up, ends with the report saved on the tester’s computer, and Upload stays available later from Recent runs. Every Jira feature is an add-on to a complete offline flow.

## Decisions

Every product question is decided. Each decision names what would make it change.

| Question | Decision | Why | Revisit if |
| --- | --- | --- | --- |
| Platform | Desktop app for macOS and Windows first; browser edition last (v2.0) | Testers capture more than the browser | – |
| Release scope | v0.9 pilot beta = MVP (M1–M13); v1.0 launch adds S7 | The pilot can start before S7 is built | S7 misses the v1.0 launch ready gate |
| API and console evidence (S7) | Required for v1.0 (rule in Release plan and gates) | Failed steps without the API call behind them are the most common gap in manual bug reports | Spike SP-10 shows company policy blocks Developer mode or unpacked extensions |
| Browser edition | A Chrome and Edge extension with a side panel (v2.0). A Jira app inside the issue view is a Could after that, on the same core | Reaches web testers who cannot install desktop software; grows from the S7 extension | Fewer than 30% of active users test only web apps |
| Jira scope | Jira Cloud in the MVP; Data Center in v1.1; Xray and Zephyr through adapters after v1.0 | Cloud is Atlassian’s main product; Data Center is still common in regulated companies | Discovery survey finds over 30% of target orgs on Data Center (then it moves into the MVP) |
| Design of record | Clickable prototype + flow video; the prototype wins where they differ; Figma holds components and tokens only | One source the whole team can click through | – |
| Evidence integrity | Captured images are always PNG and never modified; SHA-256 is taken first; stamps go on report renditions only | Hashes must match what was captured | – |
| Run retention | No automatic deletion in v1.0; a retention setting is a v1.1 Could | Deleting evidence by default is risky | – |
| Data at rest | No app-level encryption in v1.0; run folders are 0700; FileVault or BitLocker is advised | OS disk encryption already covers it | A pilot team’s IT requires app-level encryption |
| Updates | Opt-in, signed update check with no identifiers; no automatic updates | Privacy-first; no surprise changes during a run | – |
| Licence | Apache-2.0, with DCO sign-off on commits | As permissive as MIT, plus an explicit patent grant that company legal teams prefer; DCO is lighter than a CLA | – |
| Name | Testmate QA Evidence | Matches the repository name | The trademark check at the PRD gate finds a conflict |
| Company neutrality | Fully neutral: no company-specific behaviour, branding or data | Required for adoption by any organisation | – |
| Tech stack | Tauri 2 with a Rust core that also compiles to WebAssembly, as the plan of record | Small installers on macOS and Windows, one core for desktop and browser | Spike SP-08 finds a blocker in capture or report writing; then Electron with a TypeScript core |
| Repository | The code repository is public (since 19 Dec 2026, owner decision); installers are published in the public releases-only repository `RamkumarSelvaganesan/testmate-qa-evidence-releases` (README install guide, terms, issue templates). A GitHub organisation can come later | No client material in the code or history; early commits name the internal prototype only (owner accepted, history not rewritten) | Maintainers join |
| Signing and funding | **Owner decision 19 Dec 2026: zero cost.** Installers ship unsigned (Gatekeeper “Open Anyway”, SmartScreen “Run anyway”, both documented in the README). A free open-source signing programme (SignPath) may be applied for later; paid signing (Apple Developer ID, cloud signing) is only a later option, never a dependency. GitHub Sponsors and Open Collective from launch | Signed installers are a release gate on both OSes | Sponsorship covers costs |
| Maintainers | Project lead plus at least one more, recruited from pilot teams or a QA community call, before the PRD gate | Removes the single-maintainer risk | – |
| Pilot teams | Open call in Ministry of Testing and LinkedIn QA groups, plus one team from the lead’s network: 3 teams, at least 2 companies, both OSes | Independent feedback, not only friendly users | – |
| Telemetry | Off by default; opt-in counts only | Privacy-first is a selling point for evidence tools | – |

Owner actions that need a person, not a decision:

- [x] IP confirmed: the idea and code belong to the project lead (confirmed 18 Dec 2026).
- [ ] Trademark check for “Testmate QA Evidence”.
- [ ] Create the GitHub organisation (later; the Apple Developer account is dropped while builds are unsigned).
- [ ] Run the Data Center survey with 10 target organisations.

## Glossary

The UI, the report and this PRD use only these words. Where another section repeats a rule below, the Glossary wins.

| Term | Meaning |
| --- | --- |
| Run | One test case executed once (called a session only in the data model). |
| Quick run | A run with no test case file; each Capture with no current step creates a step. |
| Step status | Pass, Fail, Blocked, Skipped, Not run. The bar buttons are Pass, Fail, Blocked and Skip; **Skip** is the button and **Skipped** the status. |
| Overall result | Passed, Failed, Blocked or Incomplete, set by the rule in M6. Used only for a run, never for a step. |
| Blocked reason | Required for Blocked: Environment down, Test data, OTP/Captcha, Third party, Other. Skipped needs a free-text reason. |
| Attempt | One try at a step. Retry step adds Attempt N to the same step, with its own images, status, actual result and times. The step status is the last attempt’s. |
| Finish run | Ends the run after the last step. Finish run before the last step works as Stop run. |
| Stop run | Ends the run early; it sits in the bar’s ⋯ menu and in the Fail panel. From the Fail panel it needs the actual result, and the remaining steps become Blocked with the reason “Blocked by failure at step N”. From the bar they become Not run. |
| Retest | A new run linked to the earlier one (`retestOf`) with only its Failed and Blocked cases, every step reset to Not run. The earlier run, its report and its upload never change. The button reads “Retest this case” and is shown only for an ended run with a Fail or Blocked step (Done and the Review header). A sheet asks for the build under test first; Cancel creates nothing. The tester comes from Settings, the app version and OS are today's, the build is the sheet's. A Quick-run retest keeps the step names and shows the earlier screenshots as references only (F16, 19 Dec). |
| Evidence | Anything attached to a step: image, file, API call or console excerpt. |
| Imported image | An image added from a file or the clipboard instead of captured; marked imported, with its source and file time. |
| Shutter time | The moment the image is taken: after the delay, if one is set. Every capture time in the report is shutter time. |
| Stamp | Date and time drawn on a report rendition of an image. The captured PNG is never changed. |
| App under test | The last focused window that is not Testmate; its monitor is the default capture screen. |
| Fail panel | The panel that opens on Fail. |
| API call | One recorded HTTP request and its response (S7). |
| Log bug / Link bug | Create a Jira bug from a failed step, or link the step to an existing one (S2). |
| Not uploaded queue | Runs and bug drafts waiting to be sent. It retries by itself on reconnect and has Retry now. |
| Report version | A re-export of a run. The first export has no suffix; later ones are saved as `_v2`, `_v3` and so on, and earlier versions are kept. |
| Companion extension | The Chrome or Edge extension that records API calls for S7. |
| Browser edition | The side-panel product of the last phase (v2.0). |
| Tier 1, tier 2 | Test matrix levels: tier 1 must pass fully; tier-2 items are listed once in Security and privacy. |

## Users and stories

Manual testers lose time and focus building evidence by hand, and the evidence they produce is hard to review. For every step they leave the app under test, take a screenshot, paste it into Word, type a caption, and later attach the file to a tracker.

What this causes:

- Testing flow breaks on every step, so testers skip screenshots and evidence becomes incomplete.
- Screenshots lose their order and their link to the step they prove.
- Every tester formats evidence differently, so reviewers and auditors read each report from scratch.
- Attaching to the tracker is a separate manual task that is often forgotten.

| Persona | Goal | Job to be done |
| --- | --- | --- |
| Manual tester | Finish the run without breaking focus | “When I run a test case, I want each step captured with one key so I keep testing, not documenting.” |
| QA lead | Same evidence format across the team | “When I review a release, I want every test run in one standard report.” |
| Developer | Reproduce a failure fast | “When a step fails, I want the screenshot, the step and the environment in the bug.” |
| Auditor or client (regulated domains: banking, insurance, health) | Proof that a test was run, by whom and when | “I want a time-stamped document I can file.” |
| Community contributor | Add a format or a tool | “I want an extension point so I can add TestRail or Azure DevOps without forking.” |

**Primary user for the MVP:** a manual tester whose test cases live in Excel and who has no Xray or Zephyr licence; Jira Cloud is used when the team has it. The QA lead is secondary. Auditor and contributor needs shape the design but are not MVP targets, so their edge cases do not block release.

| ID | Persona | Story | Feature |
| --- | --- | --- | --- |
| US-01 | Manual tester | Capture each step with one hotkey without leaving the app under test | M3, M4, M5 |
| US-02 | Manual tester | Load my Excel test cases and walk their steps | M1 |
| US-03 | Manual tester | Start a run with no file and name the steps as I capture | M2 |
| US-04 | Manual tester | Lose nothing when the app or the laptop crashes, and resume where I was | M7 |
| US-05 | Manual tester | Get the report on my computer even with no Jira | M8 |
| US-06 | QA lead | Read every team’s report in the same standard layout | M8, Report layout |
| US-07 | Manual tester | See and leave out every file before anything leaves my computer | M10 |
| US-08 | Manual tester | Install a signed app without admin rights or security warnings | M12 |
| US-09 | QA lead | Open a run’s report from the Jira comment | M9 |
| US-10 | Developer | Get the failed step’s images, actual result and environment in the bug | S2 |
| US-11 | Manual tester | Retest only the failed cases in a new run linked to the first | S5 |
| US-12 | Manual tester | Write results back into a copy of my Excel file | S8 |
| US-13 | Web tester | Attach the failing API call to the failed step | S7 |
| US-14 | Auditor | Check that evidence was not changed after the run | S3, S3b |
| US-15 | Web tester who cannot install desktop software | Run the same flow inside the browser | Browser edition (P1–P7) |

## Goals and success metrics

The MVP succeeds if pilot testers produce a finished evidence report for a 10-step case in under 3 minutes of evidence time, against a manual baseline measured before the build starts.

Goals:

1. Cut evidence work per test case by at least half compared with manual Print Screen + Word.
2. One standard, readable evidence format any team can adopt.
3. Easy to configure: works with zero config; every option in one screen and one file.
4. Open to extension: internal extension points in v1.0; public plugins after v1.0.

Non-goals for the MVP:

- Test case management (storing, versioning, assigning test cases).
- Automated testing or recording clicks into scripts.
- A hosted cloud service: all data stays on the tester’s machine unless they upload it.
- Mobile device capture (phones are tested through mirroring or emulators for now).

**Evidence time** is computed from `session.jsonl`: the time from `runStarted` to the end of the first export, minus the time the app under test had focus (from the focus events). It counts only time spent on Testmate and on evidence.

| ID | Metric | Target | How we measure |
| --- | --- | --- | --- |
| MET-01 | Manual baseline per 10-step case | Measured, not assumed | Pilot step 1: time 10 manual runs (Print Screen + Word + attach) per pilot team |
| MET-02 | Evidence time per 10-step case | At most 50% of MET-01, and p50 under 3 min | Shared `session.jsonl` files, using the definition above |
| MET-03 | Install to first report | Under 10 min on each OS, macOS permission grants included | 5 outside testers per OS, observed |
| MET-04 | Setup fields before first capture | 0 | Product check |
| MET-05 | Runs uploaded to Jira | 80% of finished runs that have a Jira key | Shared session files; runs with no key are not counted |
| MET-06 | Steps with evidence | 90% of Pass and Fail steps have an image | Shared session files |
| MET-07 | Usability | SUS score of 70 or more | Survey at pilot end |
| MET-08 | Week-4 retention | 3 of 3 pilot teams still using it | Pilot check-in |
| MET-09 | Community (6 months after launch) | 5 outside contributors with merged PRs | GitHub |

There is no telemetry by default, so pilot numbers come from session files that testers choose to share. An opt-in count is limited to app launches, runs finished, exports and uploads.

## Features

The MVP is the 14 Must features, M1–M14; it ships as the v0.9 pilot beta. Should features ship in v1.0 when they are ready, otherwise in v1.1; S7 is the exception, with its rule in Release plan and gates. Every acceptance criterion has an ID (AC-M01.1 positive, AC-M01.N1 negative) and maps to at least one positive and one negative test (Appendix I).

### Build status (19 Dec 2026)

What the current build (main at 5db80c1, plus section L) contains, item by item. “Done” means built, with unit and UI tests; real-machine checks still open are listed under Known limits in `CHANGELOG.md`.

| Item | Status | Notes |
| --- | --- | --- |
| M1 Import | Done: core; D2 gaps open | .xlsx, .csv, .txt, .md; bad rows listed. F03 fixes (19 Dec): encodings and `;` CSV (EC-2.07), Excel displayed text (AC-M01.3, EC-2.10), duplicate IDs suffixed (EC-2.05), password message (AC-M01.N2), hidden sheets skipped (EC-2.02 in part). UI batch A (19 Dec): column-mapping dialog on a missing Title/Step column (EC-2.04, not saved to testmate.yml yet), notes and ignored lines in the folded import panel (SCR-02), long case IDs wrap. Open: mapping saved to testmate.yml (EC-2.04), sheet picker (EC-2.02), merged cells and hidden rows (EC-2.03), search and cancel (EC-2.12) |
| M2 Quick run | Done | |
| M3 Capture bar | Partial | Non-activating bar, remembered position and back on screen after an unplug are built (F06). Collapsed pill, idle fade, edge snapping and the count pulse are Later. |
| M4 Global hotkeys | Done | Hotkey rule in Hotkeys; one key = one action; first-launch alternatives ⌥⇧⌘ / Ctrl+Alt+Shift + 7, 8, 9, 0. Review F07 fixes (19 Dec): F-keys need Shift (OS and assistive-tech keys refused), Mac letters need ⌘, Record renews the suspend and stops on focus loss, a taken key is an error (old key stays OK), Try again, the alternative set is proven with one press, `--config` keys shown as overridden, Result menu letters work on any layout, Apple key order ⌃⌥⇧⌘ |
| M5 Capture: full screen and region | Done | Plus Ask each time (Full screen or Region per capture) and Same region every time. Review F08 fixes (19 Dec): hotkey captures give the same toast, Undo, warnings and errors as the button; one capture at a time in press order; frozen-image overlay with arrow keys; `displayChanged` logged |
| M6 Step and overall result | Done | |
| M7 Crash-safe auto-save | Done | Fail-panel drafts survive a crash |
| M8 Export DOCX + PDF + images | Done | PDF is PDF/A-2b (“PDF”, hint “archive-safe”), checked with printpdf’s preflight; veraPDF is a manual release gate. All-or-nothing report writes; recovery after a failed or interrupted export |
| M9 Jira Cloud upload | Done | Some Jira REST shapes are checked only against a mock (Known limits) |
| M10 Privacy check | Done | Include checkboxes; also before Log bug and every Retry |
| M11 Settings + testmate.yml | Done | Config levels with notices for user-only and unknown keys |
| M12 Signed installers | **Excluded by owner** | Unsigned builds, first-run steps in the README; zero-cost rule |
| M13 Capture and output settings | Done | Stamp date/time formats, step number and tester options: Later (F20-16); `stampClock` (system · 24h · 12h) is a file-only key |
| M14 First-run pre-check | Done | The browser extension row copies the bundled extension (Load unpacked), no store |
| S1 Window capture + delay | Not started | |
| S2 Log bug / Link bug | Done | Idempotent create, privacy check, drafts, offline queue |
| S3 Integrity checksums | Done | |
| S3b Verify run | Done | App (Recent runs → Verify files, Verify a run folder…) and CLI `verify <folder>` |
| S4 Attach file or image | Not started | |
| S5 Retest failed cases | Done | |
| S6 Multi-case run | Not started | |
| S7 API and console evidence | Done (v1 slice, spec I) | Debugger mode only; extension 0.1.2 masks secrets and personal data (F11 fixes: URLs in text, fragments, session IDs, OAuth codes, signed links, name/value lists, keys, base64 JSON, Unicode emails, XML/HTML forms, tab titles); popup **Record this tab** picks the tab under test (EC-S7.03); a stopped recording is reported (`status.stopped`). App side (UI batch A, 19 Dec): the API tab reads the contract fields (since, tab title, call time), says when recording stopped or never started, names the real cause when no browser is connected, and lets the tester choose console entries (errors pre-ticked, `api_attach.consoleIds`) |
| S8 Results back to the file | Not started | |
| S9 Open evidence format | Not started | |
| S10 Capture last moment | Not started | v1.1 |
| L MCP server for AI agents | Done | The app runs as an MCP server with `--mcp`: 15 tools, 2 prompts, per-app, per-run and control consent, Pause AI apps key, Review confirmation and report markers, setup text and a `.mcpb` for 6 AI apps. Real-client checks are open. Spec: [`docs/dev/spec-mcp.md`](dev/spec-mcp.md) |

### Must (MVP, v0.9)

| # | Feature | Acceptance criteria |
| --- | --- | --- |
| M1 | Import test cases (.xlsx, .csv, .txt) | **AC-M01.1** A 5,000-row .xlsx shows every case with its step count within 3 s (p95 of 20 runs on the reference machine). **AC-M01.2** 50,000 rows keep the UI responsive (under 200 ms) and loading can be cancelled. **AC-M01.3** Cells are read as the text Excel displays in the en-US locale, and the preview shows that text before loading. **AC-M01.N1** A file with 3 known bad rows lists exactly those rows with row number and reason; good rows still load. **AC-M01.N2** A .xls or password-protected file is refused with a save-as-.xlsx message. |
| M2 | Quick run (no file) | **AC-M02.1** The title defaults to `Quick run HH:MM` (start time) and can be edited. **AC-M02.2** A Capture on the empty slot after the last step adds one unnamed step at the end ("Step N" is shown, never stored); a capture on an existing step adds to that step. Marking the last step moves to the slot. **AC-M02.3** Finish asks what to do with captured steps that have no result: mark them Passed, or leave them Not run. Named steps with no capture are kept as Not run; unnamed, uncaptured Not run steps are removed and can be restored. **AC-M02.N1** With 0 captures, Finish run is disabled. |
| M3 | Capture bar | **AC-M03.1** An always-on-top bar of at most 480 × 112 px in two rows, laid out as in Screens and UX: Capture bar. **AC-M03.2** 50 clicks on bar controls while another app has focus: that app keeps focus every time (focus rule in Capture bar). **AC-M03.N1** A monitor unplugged mid-run: the bar is back on a visible screen within 1 s. |
| M4 | Global hotkeys | **AC-M04.1** 4 global defaults (Capture, Region, Result menu, Show or hide bar); every other bar action can get a key in Settings with Record and Clear. **AC-M04.2** On each of the 9 tier-1 keyboard layouts, each default pressed in a text field runs its action and types no character. **AC-M04.3** First launch asks the tester to press Capture once; if the press is not received, an alternative key set is offered, and after it is applied the tester presses the new Capture key once too (the check ends only when a key arrives or the tester chooses Keep and set later). **AC-M04.4** Record never outlives the backend suspend: while the row says "Press keys…" the keys stay released (renewed before the 10 s limit), and focus leaving the window stops recording with a visible message. **AC-M04.N1** A key taken by another app shows the conflict state in Settings and at startup, with Try again; it never fails silently. Recording a key another app holds is an error that names both keys; the old key stays registered and keeps its OK state. |
| M5 | Capture: full screen and region | **AC-M05.1** The PNG is flushed and renamed within 1 s (p95), before the next capture is accepted; its SHA-256 is taken before any other step reads it. **AC-M05.2** The bar, toast and overlays are absent from the image (pixel comparison). **AC-M05.3** All screens gives one image per monitor at native scale. **AC-M05.4** Region: Enter reuses the last box only when display ID, physical rectangle and scale all match; otherwise the region is asked again and a `displayChanged` event is logged. **AC-M05.5** A 5 s thumbnail toast with Undo confirms each capture. **AC-M05.N1** An image with over 99% of pixels at luminance 5 or less gets a black-image warning. **AC-M05.P1** (protection, F21) With "Hide Testmate from screenshots and screen sharing" on (default, user-only), every Testmate window (main from its first paint, region overlays) is absent from system screenshots and screen shares, and from Testmate's own images while staying visible on screen; "Show Testmate in screen shares (this run)" in the bar ⋯ menu shows it until the run ends; one effective value (setting AND NOT that run choice) is used by every window, capture and Settings save. On Windows builds before 19041 the windows are hidden during each capture instead (50 ms settle), re-shown without taking focus, and Settings says they still show in shares. |
| M6 | Step and overall result | **AC-M06.1** Each step takes a status from the Glossary; Fail and Blocked require an actual result, Blocked a reason category and Skipped a reason. **AC-M06.2** Overall result: any Fail → Failed; else any Blocked → Blocked; else any Not run → Incomplete; else no Pass (all Skipped, or 0 steps) → Incomplete; else Passed. The rule is tested for all 5^5 status combinations. **AC-M06.3** Retry step adds an attempt; the step status is the last attempt’s and the report lists every attempt. Changing a step's result during the run (going back, or marking again) changes that attempt in place and is recorded as "Changed during run: A → B"; only Retry step is a new attempt. Marking the same result again records nothing. The last mark can be undone until the next mark, Retry, delete or Finish. **AC-M06.4** In Review, changing Fail, Blocked or Not run to Pass or Skipped needs a reason (a Skipped reason counts); the report prints "Changed in review: A → B (was: …; reason: …)", and the cover prints "Overall result changed in Review: A → B" when it differs from the result at the end of the run. **AC-M06.N1** An override to Passed is refused while a Fail exists. |
| M7 | Crash-safe auto-save | **AC-M07.1** Kills at 1,000 random points during a run lose 0 committed events. **AC-M07.2** Resume restores every image, step status and note; an unsaved note is kept as a draft. **AC-M07.N1** An event log damaged at the last line: that line is dropped, everything before it is restored, and the tester is told what was recovered ("told" = a notice in tester words that stays on the bar and in Review until the tester clicks OK; F12-3). A run whose log can't be read at all is still listed on Home as damaged, never hidden (F12-1). |
| M8 | Export DOCX + PDF + images | **AC-M08.1** Given a finished run, a DOCX, a PDF/A-2b and the original images are written locally, with the content and order in Report layout. **AC-M08.2** API calls and console excerpts print inline in each step section (content from S7); an option to leave them out of the report is Later (owner, F14-18). **AC-M08.3** Export needs no Jira and no network. **AC-M08.N1** Export with Not run steps asks to confirm. |
| M9 | Jira Cloud upload (optional) | **AC-M09.1** Upload run twice after a network drop: exactly one attachment per file and one comment, found by the run’s `testmate-run:<uuid>` marker. **AC-M09.N1** 401, 403, 404, 413 and 429 each lead to their documented outcome; the run stays in the Not uploaded queue with the reason, retries on reconnect, and offers Retry now. **AC-M09.N2** (F18) A 5xx says Jira had a problem (not "can't reach") and retries; 400/409/422 are refused with Jira's reason and never retried by themselves; Stop ends the file in flight and says what reached the issue, and a partial upload stays as "Not uploaded · stopped" (never auto-sent), also after a quit mid-upload; a successful Connect sends "reconnect" items back to the queue; Home refreshes and shows a toast when the background retry sent a run; the background retry never sends a run whose privacy check is open, or an item removed or changed meanwhile. **AC-M09.N3** (F17 P2-1) Every queued upload and bug is bound to the Jira site and account it was checked for: after a site or account change nothing is sent until the tester chooses "Send to <new site>" and checks it again. |
| M10 | Pre-upload privacy check | **AC-M10.1** Every image and every file is a row with an Include checkbox (“Sending 6 of 8”). **AC-M10.2** An image left out: the uploaded report is a new report version without it. **AC-M10.3** The check runs before every outbound call the tester starts: Upload, Log bug and every manual Retry now. The automatic retry sends exactly the set the tester ticked, only to the Jira site and account it was checked for (F19-17, F17 P2-1). **AC-M10.N1** Upload stays disabled until “I checked for personal data” is ticked; the tick is cleared when an item is added back. **AC-M10.N2** Nothing the tester left out, or never saw as a row, leaves the machine: items left out before stay unticked on Retry now and on a new upload (also after a restart or a plain re-export); the size fallback sends only kept files; API calls and console excerpts printed inside the report are rows even when their files are not attached, and unticking one removes it from the uploaded copy of the report (“Left out by the tester”); the images zip size follows the left-out screenshots; the result names what was left out and when only the report went, named by the report that went (PDF or Word), and marks "✓ Sent" only on files Jira got (F17, F17 P2-2/3). |
| M11 | Settings + testmate.yml | **AC-M11.1** A capture works on first launch without opening Settings. **AC-M11.2** A value set at several levels: Settings shows the winning value and “Overridden by \<path>”. **AC-M11.N1** A `testmate.yml` syntax error: the app starts with defaults and shows the line number (one message for a broken user file). **AC-M11.3** (F20) The trust dialog lists what a project file changes, built from what was parsed (report folder first); Esc decides nothing and the dialog asks again on the next load; the answer can be changed in Settings. **AC-M11.4** (F20) A shared file (project or `--config`) may set the output folder only as `~/…` or inside its own folder; anything else is refused with a notice and the tester's own folder stays. **AC-M11.5** (F20) A shared file that is a link (project), not a regular file, over 64 KB, or that repeats a key or uses YAML anchors, aliases, tags, `?` keys or a whole-file flow map is not used, with a plain message. **AC-M11.6** (F20) A run keeps the project file it started with for Resume and later exports; a Quick run uses none. |
| M12 | Signed installers for macOS and Windows (**excluded by the owner for now**: builds are unsigned and the first-run steps are in the README) | **AC-M12.1** On a clean macOS 13+ and a clean Windows 10/11 machine, the installer launches with Gatekeeper and SmartScreen on, with no warning, or the warning is documented in the install guide. **AC-M12.2** The full tier-1 test matrix passes. **AC-M12.N1** Uninstall removes app data, native-host keys and credentials, and leaves reports. |
| M13 | Capture and output settings | **AC-M13.R1** File names follow one token set, `{case} {title} {result} {date} {time} {tester} {env}`; the default is `{case}_{title}_{result}_{date}_{time}`. **AC-M13.R2** The Settings preview is byte-equal to the path written. **AC-M13.R3** An unknown token, or all outputs off, blocks Save with the reason. **AC-M13.R4** A token with no value writes `NA`. **AC-M13.R5** `{result}` is evaluated once, at the first export; later report versions keep it. **AC-M13.R6** The run folder `{date}/{case}/` is created atomically (create-new); a clash adds `_2`, `_3`. **AC-M13.R7** Each token is sanitised on its own, and the path budget is checked on the longest child path. **AC-M13.R8** Captured images are always PNG; the JPEG setting applies to report images only; Keep original images cannot be turned off. **AC-M13.R9** The stamp is off by default and drawn only on report renditions, with a numeric UTC offset. **AC-M13.R10** (v1.1) Retention defaults to Never, and runs not uploaded or anchored in Jira are never deleted automatically. |
| M14 | First-run pre-check | **AC-M14.1** On first launch, and from Home → Run the pre-check or Settings → About, Testmate checks the machine and lists each item as Ready, Needs action, Missing, Low, Too old, Could not check or Not needed now, with what it is for. When the Required items pass, the "You're all set" card still names any Recommended problem in one line (for example low disk space or a taken hotkey); it never blocks. **AC-M14.2** Every item that can be fixed has one Fix button: a permission opens the exact OS settings page; a missing component downloads the vendor’s evergreen (always latest) installer, verifies its signature, installs it silently and checks again; the browser extension row copies the bundled extension to a fixed folder and opens the Load unpacked guide. Testmate never bundles or pins an old version of a third-party component. **AC-M14.3** Only Required items block Start (macOS: OS version and Screen Recording; Windows: OS version and WebView2 Runtime; both: a writable results folder); a missing browser or extension turns off API evidence only, and an unreachable Jira turns off upload only. **AC-M14.N1** With no network, a Fix that downloads says so on its row and its button becomes Retry; capture still works when the Required items pass. A re-check that cannot run keeps the last result and says "Couldn’t check again", never an internal error. |

### Should (v1.0 if ready, else v1.1)

| # | Feature | Acceptance criteria |
| --- | --- | --- |
| S1 | Window capture + delay | **AC-S01.1** Delay options 3, 5 and 10 s; an open dropdown with a 3 s delay is in the image; the capture time is shutter time. **AC-S01.2** Window captures the frontmost non-Testmate window at the moment of the hotkey. **AC-S01.N1** That window closed before the shutter: a message shows and nothing is captured. |
| S2 | Log bug or Link bug from a failed step | **AC-S02.1** Log bug opens the privacy check, then creates a Jira bug in `jira.bugProject` with steps 1..N and test data, expected vs actual, environment, first-seen UTC time, “Reproduced k of n attempts”, correlation IDs and the failed step’s images (earlier images only if picked), linked to the tested issue with the configured link type. Correlation IDs come only from the API files the tester includes, and the tester can take the test data out of the description (F17). **AC-S02.2** Required custom fields are asked for before submit; Link bug accepts a key or a search. **AC-S02.N1** Log bug retried after a timeout: exactly one bug, found by its `testmate-<uuid>` label. **AC-S02.N2** No network: the bug draft is queued. Jira off: Log bug is unavailable. **AC-S02.N3** (F19) The result says what happened: created and linked to the tested issue, found from the last try, created but not linked (Quick run), or created with files/link still to send; a partial create is finished by Retry now without a second create; the bug is queued before its create request, so a quit mid-create is finished at the next start by label search; Cancel never advances; the summary prefill is the first line of the actual result and is counted in UTF-16 units (255). **AC-S02.4** (F10-16, F19-14) A Fail severity prefills Priority on a new bug by option name, case-insensitive: Critical → Highest or Critical, Major → High or Major, Minor → Low or Minor, Trivial → Lowest or Trivial; the form says where it came from ("Priority High comes from severity Major."). No matching name, or no Priority field: Jira's default stays and the form says so. The description carries "Severity: Major". |
| S3 | Integrity checksums | **AC-S03.1** At Finish run, `manifest.json` lists the SHA-256 of every image and of the report, the app version (`appVersion`) and UTC times (`exportedAt`, `runStartedAt`, `runEndedAt`, ISO 8601 with `Z`); removed images stay listed as removed. The new fields are optional, so manifests from older builds still verify ("Exported: not recorded"). The writer and Verify share one skip rule: only Testmate's markers and real OS files (`.DS_Store`, `Thumbs.db`, `desktop.ini`, `._*`, checked by exact name, size and format) are left out; every other file, dotfiles included, is listed. **AC-S03.2** When uploaded, the Jira comment carries the manifest hash. It detects accidental change, not deliberate tampering. **AC-S03.N1** One byte changed: Verify run names the file and exits with code 1. |
| S3b | Verify run | **AC-S3b.1** Recent runs → Verify files, “Verify a run folder…” under Recent runs, and the CLI `verify <folder>` (macOS: the binary inside the .app; Windows: `testmate-verify.cmd`) recompute every hash against `manifest.json`. Exit code 0 = unchanged; 1 = changed, extra (dotfiles too), unsafe path or link, not a regular file, name clash, or removed but still present; 2 = missing, can't read, no manifest, damaged manifest, newer `manifestVersion`, empty file list ("nothing to verify") or unfinished export (2 wins over 1); 3 = usage error. Only regular files are opened: links, pipes and devices never (no hang, no read through a link), and whole-file reads are capped. File names are shown escaped (controls, bidi and zero-width characters as `\u{…}`, flagged "Hidden characters in name"); the CLI prints rows, a separator, then the result block with the verdict as its last line, so a file name can't forge the verdict. Path errors are separate ("No folder at …", "… is a file", "Can't open …: permission denied", "No manifest.json in …"). The app shows "Files:" and "Jira record:" as separate labelled lines in a live region, keeps the file list usable at 200% zoom, has Cancel while checking, "Choose another folder…" on an error, and **Copy result** (folder, check time UTC, app version, run ID, report and manifest version, export time and version, manifest SHA-256, counts, verdict last, plus the Jira line); the CLI prints the same block. **AC-S3b.2** “Check against Jira” (app only) compares the manifest hash with Testmate's upload comment and works on any computer with the folder and Jira access. The issue comes from this machine's upload record of that version, else from the folder's `session.jsonl` only when it verifies Unchanged. Only comments shaped like Testmate's upload comment for the run count, by the expected author (the account this machine uploaded with, else the run's first uploader), earliest per version. Results: match; differs (also turns the Files line red); "Matches an earlier version (vN), not the latest (vM)"; "No matching upload for this report version" (red); edited record (red, not trusted); no record; no issue. The matched comment's author and time are shown. Limit (documented): anyone posting as the uploading account, or a Jira admin, could still plant a record. |
| S4 | Attach file or image to a step | **AC-S04.1** Any file (log, HAR, video) can be attached to a step; it is hashed and listed in the report. **AC-S04.2** Add image from file or clipboard: the image is marked imported, with source and file time, and `imported: true` in the manifest. |
| S5 | Retest failed cases | **AC-S05.1** “Retest this case” asks for the build, then opens a new run as defined in the Glossary (Retest); the bar, Review, Done, the Home row and the report say it is a retest of the earlier run. **AC-S05.N1** A run with nothing Failed or Blocked, or a run still active: the button is hidden. |
| S6 | Multi-case run | **AC-S06.1** Several selected cases run one after another; one report per case. |
| S7 | API call and console evidence | **AC-S07.1** 500 recorded calls, Fail pressed: the failed calls of the last 60 s and the 5 most recent, with bodies, show within 1 s, and no new navigation request is made. **AC-S07.2** Every tab or popup opened from the tab under test is recorded (cross-domain redirect, 3-DS popup, return to the merchant), and tab switches are logged. **AC-S07.3** Correlation IDs are kept; the HAR file passes the schema check. **AC-S07.N1** Seeded 50-secret corpus: 0 unmasked values. **AC-S07.N2** Seeded personal-data corpus (card, CVV, UPI, IBAN, account, email, phone, address): 0 unmasked values. |
| S8 | Results back to the test case file | **AC-S08.1** “Write results” writes Status, Actual, Run date and Report columns per step into a copy named `<file>_results_<date>.xlsx`; formulas and formatting in other columns are kept. **AC-S08.N1** The original file is never changed. |
| S9 | Open evidence format | **AC-S09.1** Each release publishes versioned JSON schemas for `session.jsonl`, `manifest.json` and the report model; every run file names its schema version; CI checks every sample run against them. |
| S10 | Capture last moment (v1.1) | **AC-S10.1** A rolling 5 s frame buffer is kept in memory and never written to disk until used; “Capture last moment” saves the chosen frame as an image of the current step. |

**S7 – API call and console evidence on failure.** Given a web app under test in Chrome or Edge with the companion extension connected, when a step fails, the Fail panel lists the recorded calls without reloading the page. Search covers the whole run’s buffer. The chosen calls (request, response, status, timing) and console errors are attached to the step with secrets and personal data masked. The extension also fills browser, version, viewport, zoom, emulated device, page URL and app build into the run’s environment. When connected, Full page capture uses CDP `captureBeyondViewport`; without a connection the report marks the image “not full page”. Detail and edge cases are in Appendix F.

### Could (v1.1 and later, by pilot demand)

| Feature | Why later |
| --- | --- |
| Keep runs for (v1.1): Never (default) · 1 year · 90 days. Runs not uploaded, and runs anchored in Jira, are never deleted automatically | Deleting evidence needs pilot feedback first |
| Screen recording: a video of the run with a marker at each step, through the OS encoders, no audio, Testmate windows excluded, not uploaded by default and listed in the privacy check | Large files and Jira size limits |
| Blur and annotate (boxes, arrows, text) | High privacy value; needs an image editor |
| Jira Data Center (personal access token) | Moves into the MVP if the Discovery survey finds over 30% of target orgs on Data Center |
| Exploratory mode: charter, timebox, notes tagged Bug / Question / Idea, SBTM session sheet | Different flow from scripted runs |
| Data-driven iterations (a Data Set sheet, one iteration per row) | Needs pilot examples |
| Combined multi-case report and test cycles | Needs the cycle model in use first |
| Report template with logo and company name | Default template first |
| Team config with locked values (`--config`) | Needs an IT pilot |
| Xray, Zephyr Scale, TestRail, Azure DevOps adapters | Built on the internal integration interface |
| Markdown and HTML reports, Google Sheets input | Easy once interfaces are stable |

### Won’t (not before v1.0)

- Third-party plugin loading and a public plugin API (internal extension points only until the API has been used in the pilot).
- E-signature, automatic deletion of runs (retention is a v1.1 Could), and any compliance claim (21 CFR Part 11, GAMP).
- Automatic updates (an opt-in update check only; see Install, update, remove and support).
- Linux build; mobile capture beyond mirrored-window capture. The companion extension in S7 only records API calls and console output; capture stays in the desktop app.

### Browser edition (last phase, built for from day one)

The browser edition is a Chrome and Edge extension with a side panel that runs the whole Testmate flow inside the browser, so web testers can use it with no desktop install. It ships last (v2.0), but the desktop build is structured from the first sprint so the browser edition reuses the same core (Appendix E). It grows from the companion extension built for S7.

| # | Feature | Acceptance criteria |
| --- | --- | --- |
| P1 | Side panel run | Given the extension, when the tester opens the side panel and loads a test case file, then the same import, step list, statuses and overall result as the desktop app are shown. |
| P2 | Browser capture | Visible tab, full page and a dragged region of the page; the side panel is never in the image. Full page uses CDP `Page.captureScreenshot` with `captureBeyondViewport` when the debugger permission is granted; otherwise the page is scrolled and stitched with sticky elements hidden, the scroll position restored, and the report notes “stitched”. `captureVisibleTab` allows about 2 calls a second (verify). A 20,000 px page: stitched images are split below the canvas limit and fixed headers appear once. Desktop apps outside the browser cannot be captured, and the panel says so. |
| P3 | Shortcuts | 4 suggested shortcuts through `chrome.commands`; more can be set at chrome://extensions/shortcuts; they work only while the browser has focus. The rest are in the panel. |
| P4 | API and console evidence | S7 works the same way, with no separate companion extension needed. |
| P5 | Save and export | A dedicated worker writes the event log through OPFS `SyncAccessHandle.flush()` (fallback: IndexedDB with `durability: 'strict'`), with the `unlimitedStorage` permission. Run state lives outside the panel. Side panel closed or extension updated mid-run: the run and buffer survive, and the update waits for the run to end. DOCX, PDF and images download with the same layout as the desktop report. |
| P6 | Jira | Upload and Log bug as in the desktop app. Sign-in only by pairing with the desktop app (the desktop proxies Jira calls; the token is never handed to the extension) or by a scoped API token typed by the tester. OAuth 3LO is deferred until a PKCE public client is confirmed (SP-13). No refresh token is stored in plain text in `chrome.storage.local`. |
| P7 | Same files | Runs move between desktop and browser as an exported `.testmate` zip (same session, manifest and report formats). A session from a newer version opens read-only with a warning. |

Extension updates are deferred while a run is active; app and extension versions are checked when the extension connects.

| Topic | Desktop app | Side panel |
| --- | --- | --- |
| Width | Bar up to 480 × 112 px, placed anywhere on any monitor | Set by the browser; the panel narrows the page and can switch it to another responsive layout |
| Focus | The bar never takes focus (rule in Capture bar) | Part of the browser window; clicking it moves focus out of the page (verify) |
| Collapsed pill | Later (not in v0.9) | None |
| Fail panel | 480 × 360 px floating panel | Inline in the side panel |
| Shortcuts | 4 global defaults, more in Settings; work in any app | 4 suggested through `chrome.commands`, more at chrome://extensions/shortcuts; only while the browser has focus |
| Capture area | Full screen, region or window (S1) | “Capture at full width” option hides the panel during capture |

What the browser edition cannot do: capture other apps or the browser’s own menus, run outside Chrome and Edge in its first release, or work where company policy blocks extensions.

### Further areas explored

Fourteen more areas were assessed against the primary user, effort and privacy, so they are not re-debated later.

| Area | What it would do | Value | Effort and risk | Decision |
| --- | --- | --- | --- | --- |
| Results back to the test case file | Writes status, actual result, run date and report path into a copy of the Excel or CSV file | High: Excel users keep their sheet as the source of truth | Low | **S8 Should** |
| Open evidence format | Publishes the session, manifest and report model as a versioned JSON schema | High: other tools can read and write Testmate runs | Low; formats already exist | **S9 Should** |
| Environment auto-detect | The extension adds browser, version, viewport, page URL and app build to the run | Medium | Low; part of S7 | Added to S7 |
| Compare with the previous run | On a retest, shows old and new screenshots of each step side by side, with differences highlighted | High for regression and bug verification | Medium | Could, with S5 |
| Automation reporters | Playwright, Selenium/Cucumber and Cypress reporters that write the same evidence format | High for mixed teams | Medium; community-built on S9 | Could, after v1.0 |
| Step-aware screen recording | A video of the run with markers at each step | Medium; helps hard-to-repeat bugs | Large files, Jira size limits | Could (see Could table) |
| Session replay for web | Records page changes (DOM) in the browser edition so a step can be replayed | Medium | High privacy risk; heavy | Could, browser edition only, off by default |
| Local AI assist (opt-in) | Text search across screenshots (OCR), a suggested bug summary, and personal-data detection that proposes blur areas | Medium to high | Must run locally or with the user’s own key; off by default; never sends data silently | Could, after blur ships |
| Real-device mobile capture | Android screenshots over adb and iOS through the system’s device mirroring | Medium | Device setup on both OSes | Could, after mirrored-window capture |
| Chat sharing | Posts the run summary and Jira link to Slack or Teams through a webhook | Medium | Low | Could |
| Audit pack export | One zip with report, images, files, manifest and a readme for auditors | Medium for regulated teams | Low | Could |
| Test management write-back | Sets Xray or Zephyr execution status from the run | High for those teams | Medium per tool | Could (adapters) |
| Shared team library or server | Central storage of all runs | Low for the primary user | Breaks local-first and privacy promises | Won’t |
| Accessibility testing of the app under test | Automated checks of the tested page | Low here | Other tools do it well | Won’t |

## Release plan and gates

The MVP ships as the v0.9 pilot beta; v1.0 launches once S7 passes its own gate. We are in phase 1: this PRD is under review. Durations and dates are set in the engineering deep dive, once the stack and team size are known.

| Release | Contents |
| --- | --- |
| v0.9 pilot beta (MVP) | M1–M13 |
| v1.0 launch | v0.9 + S7 + the Should features that are ready. Edge-case rows for S7 are tagged v1.0 |
| v1.1 | Remaining Should features (including S10 Capture last moment), Jira Data Center, Could picks (including Keep runs for), and the tier-2 items listed in Security and privacy |
| v2.0 | Browser edition (P1–P7) |

**Section L (built):** AI apps connect over MCP by starting the app itself with `--mcp` (there is no separate binary). The tester stays in the loop, it runs locally, and it is free. Spec: [`docs/dev/spec-mcp.md`](dev/spec-mcp.md).

**S7 rule (stated once here):** S7 is required for the v1.0 launch. It is built after M1–M13 and is not needed to enter the pilot.

The deep dive is where engineers confirm the stack, the capture approach on macOS and Windows, and the extension points, before any MVP code is written.

*Diagram: Six phases, each opened by a gate; the browser edition comes last (roadmap · 6 phases, 5 gates)*

| Gate | Exit criteria |
| --- | --- |
| PRD approved | Open questions closed; Must list frozen; IP clearance in place and maintainers named |
| Stack chosen | Spikes SP-01 to SP-08 and SP-10 to SP-12 meet their pass conditions; stack score sheet signed off |
| v0.9 passes on both OSes | Definition of done for v0.9 (below) is met |
| Pilot passed | 3 pilot teams for 4 weeks; MET-02 met (evidence time at most 50% of the baseline, p50 under 3 min); MET-05 80% of runs with a Jira key uploaded; MET-06 90% of Pass and Fail steps with an image; MET-08 week-4 retention 3 of 3 teams; MET-07 SUS 70 or more; 0 data-loss bugs |
| v1.0 launch ready | Every S7 acceptance criterion and the SP-10 pass condition met; S7 beta used by at least 2 teams for 2 weeks |
| v1.0 stable (opens the browser edition phase) | 8 weeks after launch with no open Critical bugs; core still green on the WebAssembly build; S7 extension in use by pilot teams |

### Definition of done for v0.9

- Tier-1 test matrix passes 100%; tier-2 has no data-loss bugs.
- 100% of v0.9-tagged P0 and P1 edge-case rows ran with a recorded result; P2 rows at 90% or more, with gaps listed. v1.0, v1.1 and browser-edition rows wait for their own gate.
- No open Critical or Major bugs in capture, save, export or Jira.
- Performance targets met at p95 on the reference machines.
- Security review of token handling, config trust and UI security done; the token never appears in logs or files (checked by search after the test run).
- Accessibility check of the app and the PDF passed (veraPDF in CI).
- Signed installers launch on clean machines with Gatekeeper and SmartScreen on (M12); SBOM published.
- The shared core still builds for WebAssembly and passes its tests there (SP-11).
- User guide, sample files, a 2-minute demo video and CONTRIBUTING published.
- 5 outside testers per OS reach their first report in under 10 minutes (MET-03).

## Screens and UX

The tester spends almost the whole run in the capture bar and never has to leave the app under test: the main bar actions have global hotkeys, and the bar never takes focus.

**Design of record:** the clickable prototype (`prototype/index.html`) and its flow video (`testmate-qa-evidence-flow.mp4`, 87 s). Where the two differ, the prototype wins. Figma holds components and colour tokens only. The sample data in both is the neutral Demo Store case TC-014 “Place an order as a guest”.

The app has 7 screens, plus First launch and Empty Home:

| ID | Screen | Contents |
| --- | --- | --- |
| SCR-01 | Home | Open test cases, Quick run, and Recent runs (the window as a drop target and a recent-files list are Later, F02-14 PO), Quick run, and Recent runs: a table with result, Jira state and Retry. A Resume banner for an unfinished run offers Resume, Export as is and Discard (Discard asks to confirm); the banner is Later (F02-14, F12-14 PO): in v0.9 the row of a run in progress carries it, listed first with "Step N of M · K screenshots · last saved 8:47 AM IST" and a primary Resume (F12-7). A run whose save file can't be read is a row "Unreadable run · Can't open — damaged" with Show folder and Delete (F12-1). Built (UI batch A, 19 Dec): the 10 newest runs with "Show all runs (N)" when there are more; empty state offers the sample; three or more notices fold into one line; row actions in a fixed grid that wraps under the title at 200% zoom; delete dialog names the report folder, can't be cancelled once started, and keeps any error in view. |
| SCR-02 | Run setup | Case list (ID, title, step count, priority) with search; import errors in a folded panel. Tester: Settings, else the last run, else the OS user; editable. Environment: OS, screen and locale are filled in by the app (screen from the window's display, locale from the UI, else the OS); fields for browser, build, base URL, environment name and test account (built, screen batch B: a value from a file shows "From testmate.yml"; a line names what the app adds; every error shows at once under its field with focus on the first; a one-case file is picked; Enter before a pick says "Pick a case to start."; a typed Jira key is never replaced by a pick). Base URL, browser and environment are prefilled from the last run of the same test file, else the `run:` block of a trusted project `testmate.yml`, else the `run:` block of `--config`, else empty; a typed value always wins. An optional Jira key with an ABC-123 format check: the field is authoritative (empty = no key, even when the file has one). Later (not v1.0): role, region/currency, feature flags, test data and whether it was reset, and "Tab under test" (S7). |
| SCR-03 | Capture bar | Spec below. |
| SCR-04 | Review | Built (screen batch B, 19 Dec): full-size viewer (← →, Esc, Remove inside); overall reason with counts; "Changed during run" / "Changed in review (was: …; reason: …)" lines; Pass from Fail, Blocked or Not run needs a reason; overall override with a reason (EC-7.03); focus stays in the card after Remove; "Retest this case" button for an ended failed run. Spec: Thumbnails per step and per attempt, a full-size viewer with arrow-key navigation, reorder with Alt+Up/Down, delete and Undo for the whole Review session, edit notes and results. A banner shows “Changed after capture – shown in report”. Files and API calls show as chips under the thumbnails (S4, S7); removing one keeps it in the manifest as removed. |
| SCR-05 | Export | Formats (Word, “PDF” with the hint “archive-safe” (PDF/A-2b), images), and the file name and folder preview from Settings. Export with Not run steps asks to confirm. Stamp previews follow the stamp settings. |
| SCR-06 | Done | Built (screen batch B, 19 Dec): both report names, Open PDF and Open Word, warnings above the actions with where they occur, "Retest this case" with its hint under the button. Spec: Open report, Open folder, then one of: the issue link; Upload to Jira for a local-only run; or the queue state, which retries by itself on reconnect and has Retry now. Retest failed cases (S5, hidden when nothing failed), New run, Close. A button shows only if its output was turned on. |
| SCR-07 | Settings | 7 tabs, listed in Configuration. |
| SCR-08 | First launch | The pre-check screen (M14): "Before you start" with one button per failing Required row (macOS: Open Settings for Screen Recording, then Restart Testmate), or "You're all set" with Let's go. Then Home shows the **Check the Capture key** card (press Capture once, M4; offers alternative keys after 10 s). No guided sample run (owner decision, 19 Dec 2026: the built flow is kept). |
| SCR-09 | Empty Home | Drop zone, Open sample file and Quick run; shown until the first run. |

Help holds the keyboard shortcuts sheet (Cmd/Ctrl+/), the user guide and Export diagnostics.

Dialogs (15): Sheet picker, Column mapping, Resume, Fail panel, Log bug (S2), Link bug search (S2), Jira connect, Pre-upload privacy check, Not uploaded queue, Trust project config, Hotkey conflict, Skip or Blocked reason, Override reason, Add image from file or clipboard (S4), Connect browser (S7). Confirm prompts (Discard, Export with Not run steps) are not counted. A dialog for a Should feature is hidden until that feature ships.

### User flow

*Diagram: Every branch of a run ends in a saved, reported state (user flow · 13 steps, 3 decisions, every branch)*

The tester stays in the capture loop until the last step, and every capture is saved before the next action. A failed step opens the Fail panel (actual result, Log or Link bug, API calls); the tester then continues or uses Stop run. Either way the run reaches Review, Export and a report. Upload happens once, at the end, after the privacy check; when it fails, the run is queued with Retry.

### Capture bar

- **Layout:** two rows, 480 × 112 px. Rows sit at the top; the space under row 2 is a one-line status line for toasts and notices. Row 1: Step N/M with a progress bar, the step text on one line (click or Enter on it shows the whole step and expected result; Esc or the next step closes it, F06-8), and the image count. Row 2: Capture · Pass · Fail · Blocked · Skip · ‹ › · ⋯ (a Quick run adds ＋ Step). The ⋯ menu holds Retry, Add step, ⌗ Region (this capture only), Review, "Show Testmate in screen shares (this run)" (only while protection is on and the system supports it, F21-9) and Stop run; Finish ✓ sits in row 1. There is no Collapse item (the pill is Later). With no image yet, a planned step reads “Press Capture or {captureKey}” in the expected-result line (F06-7).
- **Capture modes (as built, review F08-11):** Settings → Capture chooses Full screen, Selected region (draw every time, or Same region every time) or Ask each time. Ask each time shows Full screen [F] · Region [R] · Cancel on the bar (and in the Fail panel) at each Capture. ⋯ → Region draws a box for this capture only; the default stays in Settings. Window capture (S1) is not built. Monitor is not a mode: the screen comes from the “Which screen” setting.
- **Region:** the overlay shows the frozen image taken at the key press, which is the image that is saved (owner decision, F08-12). Enter reuses the last box (only under the rule in AC-M05.4), a drag draws a new one, an arrow key places a box that arrow keys nudge 1 px and Shift+arrow 10 px (Alt+arrow resizes; Enter captures it), and Esc cancels. Built (F08-4).
- **Status buttons:** Blocked and Skip ask for a reason (Glossary); Fail opens the Fail panel. Retry step, for a step that already has a status, is in the Result menu and in Review.
- **Focus rule (stated once here):** the bar and toast never take focus. Only the Fail panel, Add step, the Quick-run step name, the reason prompt and the Quick-run prompt take keyboard focus; when they close (Save, Cancel, Esc, Log/Link bug closed), focus returns to the app that had it (Windows: by window handle; macOS: the bar panel resigns key, Testmate never activated). A Focus bar hotkey lets keyboard users Tab through the bar with a visible focus ring; Esc returns focus (built, F06-1, F06-2, N5).
- **States:** Running; Fail panel open; Excluded from capture; Paused (screen locked); Error (permission missing: inline banner with Try again and Open pre-check, "Step N/M" stays visible, F06-9; other errors stay until the next action or a click, N6). Later: Collapsed pill (48 px high, step N/M and last status).
- **Behaviour (built, F06-3, N1–N4, F06-12):** a non-activating window: on macOS an NSPanel during the run (tauri-nspanel) that accepts the first click, joins every Space and shows over full-screen apps; on Windows `WS_EX_NOACTIVATE`, shown with `SW_SHOWNOACTIVATE` (also after a capture). It opens at the position saved for the current monitor layout, else bottom-centre; the Fail panel grows upward from the bar and the bar returns to its place after it; if its monitor is unplugged or the resolution shrinks, it is back on the main screen within 1 s and `displayChanged` is logged. Later: opening on the monitor without the app under test, edge snapping, and fading to 30% when collapsed or idle.
- **Feedback:** after each capture, a thumbnail toast shows for 5 s with “Saved Fig 3.2 · Undo” in the bar's status line under row 2 (one line, cut with “…”, the whole text in its tooltip and for screen readers), so it never covers the step text, the image count, Finish or a row-2 button (owner fix 19 Dec, follows F06-4); the restore notice uses the same line, and a toast takes it first and the notice comes back after it; it pauses while hovered or focused, and a new capture replaces it (F06-4). Undo works from the toast, with U inside the Result menu, and from Review; it moves the image to the Review trash (a `removed` event, never deleted). A screen reader hears "Step N of M, status" on each step change (N7). Later: the image count pulse.

### Hotkeys

Defaults never type a character on any of the 9 tier-1 keyboard layouts (US, UK, DE, FR, ES, PL, CS, HU, JP) and never override standard macOS, Windows, Chrome, Edge, Office or VS Code shortcuts. Windows defaults never use Ctrl+Alt+letter. SP-03 verifies, including laptops whose function row is in media mode.

| Action | Windows | macOS |
| --- | --- | --- |
| Capture | Ctrl+Shift+F8 | ⇧⌘F8 (Cmd+Shift+F8) |
| Region | Ctrl+Shift+F9 | ⇧⌘F9 (Cmd+Shift+F9) |
| Result menu | Ctrl+Shift+F10 | ⇧⌘F10 (Cmd+Shift+F10) |
| Show or hide bar | Ctrl+Shift+F7 | ⇧⌘F7 (Cmd+Shift+F7) |

On macOS every key is written in Apple's modifier order ⌃⌥⇧⌘, as macOS menus write it (owner decision, F07-21), in the UI and in backend messages.

The Result menu opens the bar with focus. Letter keys work only inside it: P (Pass), F (Fail), B (Blocked), K (Skip), N (Next), ← / → and U (Undo); Esc returns focus to the app under test. The letters are matched by the physical key when the layout or an input method gives a non-Latin character (Cyrillic, Greek, Arabic, IME "Process"). Every other action (Pass, Fail, Blocked, Skip, Next, Previous, Undo, Focus bar) can get its own global key in Settings with Record and Clear; a conflict shows as a state on that row. **One key runs one action:** Record refuses a key that another action already has, names that action, and keeps listening for another key; the backend refuses it too, whatever the spelling (Cmd+Shift+F8 = Shift+CommandOrControl+F8). A settings file that repeats a key keeps the first action's key, drops the later one, and says so. **Hotkey rule:** a key is allowed only if it is an F-key (F1–F24) with Shift plus at least one of ⌘/Ctrl/Alt, or Alt+Shift plus ⌘ (macOS) or Ctrl (Windows) with a letter or digit. A single-modifier F-key is refused because the OS and assistive tech own many of them (⌘F5 VoiceOver, ⌃F1–⌃F8 keyboard navigation, Ctrl+F4/F5/F6 in browsers and Office, Alt+F8/F11). On macOS ⌃⌥ + letter without ⌘ (VoiceOver) and ⌥⇧⌘Q (log out) are system keys, and ⌥⇧⌘V (Paste and Match Style) is refused. Punctuation, arrows, Space, number-pad keys and reserved system keys are refused, and on Windows a letter combination that types a character on the current layout is refused. So Copy, Paste and Undo keep working in every app. On Windows a recorded letter is the layout's letter (the virtual key), so QWERTZ and AZERTY save the key the tester pressed. A key set by `--config` shows "Overridden by <file>" in Settings, and Record and `hotkey_set` refuse it. A stored key the rule now refuses shows a notice with Set key; it is never dropped silently. Hotkeys are user-level only (the user file and `--config`, never a project file). Pass and Fail can also move to the next step (the setting “Move to the next step after Pass or Fail”, on by default; Blocked stays on the step). First launch checks the Capture key (M4); if it is not received, the alternative set ⌥⇧⌘ / Ctrl+Alt+Shift + 7, 8, 9, 0 is offered, and the new Capture key is checked with one press too.

### Fail panel

The Fail panel is 480 × 360 px, opens with focus, grows upward from the bar and is excluded from captures.

| Zone | Height | Contents |
| --- | --- | --- |
| Header | 32 px | “Step 4 of 9 · Fail”, an Esc hint, and “No image yet — Capture” when the step has no image |
| Tabs | 32 px | Result · API calls (n) · Console (n), where n is the number of rows listed; Cmd/Ctrl+1 / 2 / 3 |
| Body | 248 px | The chosen tab |
| Footer | 48 px | The current selection (“2 calls · console selected”), Stop run, Continue (primary; disabled until the actual result has text) |

- **Result tab:** actual result (required), Log bug and Link bug (S2). With Jira off, Log bug is unavailable. Log bug opens the privacy check before submit.
- **API calls tab (S7):** status line “Recording since 14:32:05 · 240 calls · 12 dropped”. Nothing is preselected. Search (150 ms debounce) matches URL, method, status including “4xx”, GraphQL operation and body text; body matches carry a “body” tag. Default list: failed calls from the last 60 s, then the 5 most recent, at most 8 rows. Row: checkbox · method · path (middle-elided) · status icon and word · duration · relative time (“−3 s”). An OPTIONS preflight is grouped under its call; pending calls show a spinner; repeated polls are grouped (“×14”).
- **Select vs preview:** a click on a row opens the preview; Space or the checkbox selects it.
- **Preview side sheet:** Request and Response; masked values show as `••••• masked (token)` with a count (“3 fields masked”); bodies over 1 MB are cut; nothing can be unmasked.
- **Console tab (S7):** errors and warnings from 30 s before to 5 s after Fail, grouped with counts.
- **Empty states:** not connected → Connect browser; no calls → Pick another tab; no match → Clear; debugger refused → “Using page hook — some calls may be missing”.
- **Keys:** Tab moves between zones; ↑ ↓ move in the list; Space toggles; → opens the preview and ← closes it; Cmd/Ctrl+A selects all shown; Cmd/Ctrl+F searches; Cmd/Ctrl+Enter is Continue; Cmd/Ctrl+Shift+Enter is Stop run; plain Enter adds a new line. Esc clears the search, then closes. Esc with text in the actual result collapses the panel to “Fail – actual result pending” and keeps the draft.
- **States:** Open, Submitting, Attached (toast with the count), Error (Retry; the note is kept).
- **Stop run:** see the Glossary.

**As built (F10 fix batch, 19 Dec 2026)** — the shipped panel has a Note tab and an API calls tab (console entries are ticked inside the API tab, F11-7). Acceptance:

- **AC-FP.1** On open, focus is in the actual-result box with the caret at the end; the box is `aria-required` for Fail and Blocked; a visible "Expected: …" line (one line, expands on focus) is under the step name (F10-2, F10-6, F10-23).
- **AC-FP.2** Optional **Severity** on Fail only: None (default) / Critical / Major / Minor / Trivial as a radio group, keyboard reachable (Tab, arrows). It is sent as `run_set_status.severity`, stored on the attempt in the run log (old logs read as none), shown in Review ("Severity: Major"), in the report and in the Jira upload comment, and used for the Log bug priority (S2) (F10-16).
- **AC-FP.3** Save with an empty required field is checked in the panel: the field gets focus, `aria-invalid` and `aria-describedby` to the error ("Fail needs an actual result.", "Choose why the step is blocked.", "Skipped needs a reason."); no backend call (F10-7).
- **AC-FP.4** Cmd+Enter (macOS) / Ctrl+Enter (Windows) saves; with Shift it is Save and stop run; the panel shows the key (F10-5).
- **AC-FP.5** Save and stop run asks inline: "Stop the run? N steps not run yet become Blocked." Stop run / Keep testing; Esc = Keep testing. If the save worked but the stop failed: "Saved as Fail, but the run did not stop: <reason>. Choose Stop run to try again."; the retry sends only the stop (F10-4, F10-11).
- **AC-FP.6** Picked API calls are attached only after the status is saved (or before Log/Link bug); Cancel attaches nothing; a failed attach keeps the panel and the picks. Attached calls are listed under the tabs, checked and disabled in the list and cannot be attached twice; Esc in the preview returns to the list (F10-3, F10-8, F10-9).
- **AC-FP.N1** A draft is marked kept only after `draft_save` succeeds; a failure says "Could not keep your note: <reason>." and Cancel keeps the panel open once, so text is never lost silently (F10-1).
- **AC-FP.N2** While a save is running, Esc and Cancel are ignored and no draft is written, so a stale draft never comes back on a saved step (F10-22).

### Pre-upload privacy check

- Every image and every file (API calls, console, HAR, attachments, recordings) is a row with an Include checkbox, with a count (“Sending 6 of 8”). There is no blur in v1.0.
- Upload stays disabled until “I checked for personal data” is ticked; the tick is cleared when an item is added back.
- It runs before every outbound call (M10): Upload, Log bug, and every Retry from Done, Home or the queue.
- Items left out before start unticked (AC-M10.N2). API calls and console excerpts printed in the report are rows (“in report” / “in report + file”) even when “API and console files” is off; unticking one replaces it in the uploaded copy with “Left out by the tester”. The local evidence and earlier report versions are not changed.

### Connect browser

Free and self-installed (no store, no fees). The dialog opens from Settings → API evidence, from the pre-check row Testmate browser extension, and from the Fail panel's empty state (S7).

1. **Install browser extension** copies the bundled extension to a fixed per-user folder: `~/Testmate QA Evidence/Browser extension` on macOS, `%USERPROFILE%\Testmate QA Evidence\Browser extension` on Windows. The path never changes across app updates.
2. The guide has three numbered steps. Chrome blocks other apps from opening `chrome://` pages, so **Open Chrome extensions** copies `chrome://extensions` (or `edge://extensions`) and brings the browser forward for the tester to paste. The steps are:
   - turn on Developer mode
   - click **Load unpacked**
   - pick the folder, using **Copy folder path** or **Open folder**
3. **No pairing code.** The extension connects by itself through native messaging. Chrome starts the host only for the extension's fixed ID. The host hands over a session secret that the app writes to a per-user file and renews at each start. Every message is signed with it.
4. The dialog explains the "started debugging this browser" bar that Chrome shows while recording.
5. **Test** sends a test call and shows it arriving.

Settings → API evidence lists the connected browsers ("Chrome — connected"). When the app updates the bundled extension, Settings says "Extension updated — click Reload on chrome://extensions". **For IT:** Developer mode can be blocked by policy (`DeveloperToolsAvailability`, `ExtensionInstallBlocklist`); IT can allow the folder or force-install the extension by policy. After it connects, Run setup shows a "Tab under test" dropdown.

### States for each screen

| Screen | Empty | Loading | Error | Success |
| --- | --- | --- | --- | --- |
| First launch | – | Waiting for the Capture key press | Permission missing: button to System Settings, then Quit & Reopen | Sample report opens |
| Home | Empty Home: drop zone + Open sample file + Quick run | – | Inline message for a bad file type | Recent runs and recent files listed |
| Run setup | “No cases found” + column mapping link | Progress with row count | Import errors panel | Case list |
| Capture bar | “Press Capture or {captureKey}” | – | Inline permission or capture error with Retry | Toast with Undo |
| Review | Step with no image: “Capture or remove step” | Thumbnails load progressively | Missing image file named | All steps resolved |
| Export | – | Writing DOCX, PDF and images, with progress | Write failed: path and reason, Retry | Files written; Done opens |
| Done | – | Upload progress | Upload failed: item in the queue, Retry now | Issue link + native notification |
| Settings | – | – | Unknown token or all outputs off: Save blocked with the reason | Saved |

### Platform conventions

- **macOS:** app menu with Settings… (Cmd+,); a menu-bar icon while a run is active; primary button on the right; shortcut labels use the system symbols.
- **Windows:** a tray icon with Capture and Show bar; primary button on the left; shortcut labels read Ctrl+Shift.
- **Both:** native notifications for upload results; light, dark and high-contrast themes follow the OS.

### Accessibility

- Status is shown by icon + word + colour, never colour alone; colours are colour-blind-safe, and Blocked uses #8a5100 for contrast.
- Text is at least 12 px. Targets are at least 24 × 24 px (WCAG 2.5.8); dragging the bar, selecting a region and reordering images all have keyboard alternatives (2.5.7).
- Focus follows the focus rule in Capture bar.
- Bar focus order: step text, Capture, Mode, Pass, Fail, Blocked, Skip, Previous, Next, ⋯. Status changes are announced through a live region. Windows contrast themes are respected.
- The toast stays 5 s and pauses on hover, so it can be read and undone.

### Localisation

- The UI ships in English at v1.0; community translations follow. The report language is set separately from the UI language.
- All UI text is in ICU MessageFormat resource files; dates and numbers use `Intl`.
- CSS uses logical properties from v1.0, so a right-to-left layout needs no rewrite; the mirrored bar is tier 2.
- IDs, URLs and names are wrapped in `<bdi>` so mixed-direction text displays correctly.
- CI runs a pseudo-locale with 35% longer strings and right-to-left text.

### Not yet in the prototype

These parts still need design before build:

1. Column mapping and Sheet picker.
2. Log bug form and Link bug search.
3. Connect browser install steps (Load unpacked) after Install.
4. Trust project config and Hotkey conflict.
5. Attempts in Review, and Add image from file or clipboard.
6. Report pages: cover, summary page and one step page.
7. Error states: permission revoked mid-run, disk full, capture failed.
8. High-contrast theme and the pseudo-locale.
9. Browser edition side panel beyond the first screen.

## Configuration

Every setting has a default, so a tester can capture on first launch without opening Settings. The Settings screen and `testmate.yml` hold the same values; editing either updates the other. Settings for features that have not shipped are hidden.

### Settings tabs

| Tab | Fields (default first) |
| --- | --- |
| General | Tester name (OS user, editable) · UI language (English at v1.0) · Theme (follow OS) · Show First launch again · Reset to defaults (with confirm; Jira credentials kept unless chosen) |
| Capture | What to capture: Full screen · Selected region · Active window (S1) · Ask each time. Which screen: Screen with the app under test · All screens · Main screen. Delay before capture (S1): Off · 3 s · 5 s · 10 s. Date and time stamp (rules below). Hotkeys: one row per action with Record, Clear and a conflict state. Move to the next step after Pass or Fail: on. Hide Testmate from screenshots and screen sharing: on (personal, user-only; turn it off to demo or share the screen) |
| Jira | Use Jira: off · Jira type: Cloud (Data Center in v1.1) · Site URL · Email · API token (kept in the OS keychain) · Token expiry date (for the 14-day warning) · Project for bugs (`jira.bugProject`; optional, empty = the tested issue's project) · Bug link type: Relates · Attach: report · Connect (tests the token, then saves it) · Test connection · Remove Jira credentials |
| API evidence (S7) | Connected browsers and Install browser extension · Keep in memory: last 500 calls or 50 MB · Correlation headers |
| Output and reports | Save reports to · Folder for each run: `{date}/{case}` · `{case}/{date}` · one folder for all · File name pattern with live preview · Formats: Word on, “PDF” (hint “archive-safe”, PDF/A-2b) on, Keep original images (always on, locked) · Report image format: PNG · JPEG 90 (report images only; "smaller files, some loss of detail") · Paper size: Automatic (from the locale) · A4 · Letter · Report image width: screen size (full resolution) · Report language: English · Report template: default |
| AI apps | Let AI apps use Testmate: off · Pause AI apps key (none) and Resume · Allowed apps (Remove, Allow) · Ask about new apps again · Connect an AI app (setup text per app, `.mcpb` for Claude Desktop). Stored in `agents.json`, user-only |
| About | Version and licences · Check for updates: off (opt-in) · User guide · Export diagnostics · Privacy policy |

Privacy and masking is not a tab yet. The cloud-folder warning shows under the report folder (Output and reports). Masked names (`network.mask`) and opt-in usage counts are not built: masking rules live in the browser extension.

Each value shows its source file, and “Overridden by \<path>” when a higher level sets it. The capture bar’s Capture menu changes the area for one capture only.

### Output folder and file names

These rules are stated once here; M13 tests them.

- **Default folder:** `~/Testmate QA Evidence Results` on macOS and `%USERPROFILE%\Testmate QA Evidence Results` on Windows, resolved through the OS known-folder APIs. The home folder is used instead of Desktop or Documents because those are often redirected to OneDrive or iCloud. The Desktop location stays as an option.
- **Live runs:** kept in `~/Library/Application Support/io.github.testmate.qaevidence/runs` on macOS and `%LOCALAPPDATA%\io.github.testmate.qaevidence\runs` on Windows, then copied to the output folder when the run ends. Run folders are created with mode 0700 on macOS.
- **Cloud folders:** when the output folder is inside OneDrive, iCloud Drive, Dropbox, Google Drive or Box (iCloud's `Library/Mobile Documents`, `Library/CloudStorage/…`, or a folder named after the service), Settings shows a warning under the folder, and the trust dialog shows it when a project file points there (EC-1.07, F20-11).
- **Token set:** `{case}`, `{title}`, `{result}`, `{date}`, `{time}`, `{tester}`, `{env}`. Default file name `{case}_{title}_{result}_{date}_{time}`; default run folder `{date}/{case}/`. An unknown token blocks Save; an empty value writes `NA`; `{result}` is the overall result at each export (F13 P2-4), so a later version after a Review change carries the new result while the version number keeps counting.
- **Collisions:** the run folder is created atomically (create-new); if it exists, `_2`, `_3` is added. Report versions follow the Glossary.
- **Cleaning:** each token is sanitised on its own: characters not allowed in file names, Windows reserved names (CON, NUL, COM1), trailing dots and spaces; NFC normalisation; 80 characters per token. The full title stays inside the report.
- **Path budget:** checked on the longest child path the run will write (for example `files/step-{stepId}_api-12.json`), kept under 240 characters on Windows; the title token is shortened first, with a warning.
- **Evidence names:** images are `images/step-03_fig-3.2_1a2b3c4d.png`: the step number and figure at capture, then the first 8 hex digits of the evidence ID, which keep the name unique (F14-16, owner decision). A file is never renamed later, so after a step is inserted or an image removed the report's figure number can differ from the name; the checksum page maps each figure to its file. Runs captured before 19 Dec 2026 keep `images/step-{stepId}_K.png`, and Verify and the manifest accept both. API and console files stay `files/step-{stepId}_api-K.json` and `files/step-{stepId}_console.txt`.
- **Image formats:** captured images are always PNG, never modified, and hashed (SHA-256) before anything else. JPEG applies only to images inside the report. Keep original images cannot be turned off, because the hashes need the originals.

Example for TC-014: `~/Testmate QA Evidence Results/2026-12-18/TC-014/TC-014_Place-an-order-as-a-guest_Failed_2026-12-18_1441.docx`.

### Date and time stamp

- **Off by default.** When on, the stamp is drawn only on the report renditions of an image, and on an optional stamped copy. The captured PNG and its hash never change.
- **Time:** shutter time, from the system clock, with a numeric UTC offset, for example `2026-12-18 14:41:08 +05:30`. Time zone names are never used. The clock style follows `stampClock` (`system` · `24h` · `12h`), a file-only key with no Settings field. **Later (PO, F20-16):** date formats YYYY-MM-DD · DD/MM/YYYY · MM/DD/YYYY · 18 Dec 2026 and a UTC time option.
- **Position:** Below the image by default, or one of the four corners. Height is the larger of 2% of the image height and 14 px × display scale. A region smaller than 400 × 200 px always gets the stamp Below. All screens gets one stamp per monitor image.
- **Options (Later, F20-16):** add step number; add tester name.
- **Recorded either way:** every event stores UTC time, the UTC offset and a monotonic time; a `clockChanged` event is logged when the clock, time zone or daylight saving changes mid-run.

### Config files

Config files are merged key by key; for each key the highest level that sets it wins:

1. `--config <path>` on the command line (lets a team ship one file to everyone).
2. `testmate.yml` next to the test case file (per-project settings in the repo).
3. The user config folder (`~/Library/Application Support/io.github.testmate.qaevidence/` on macOS, `%APPDATA%\io.github.testmate.qaevidence\` on Windows).
4. Built-in defaults.

Safety rules for config files:

- A project `testmate.yml` may set only `output`, `capture`, `report` and `import`. `jira` and `network` settings are read only from the user config or `--config`, so a downloaded file can never send the stored token to another server or weaken masking.
- The first time a project file is used, Testmate asks the tester to trust it. The dialog lists what the file changes, as Settings labels and plain values built from the merge result (report folder first, in warning style; refused values with the reason; a cloud folder warning), and the raw text only behind "Show file" (F20-6, P2-3). Esc decides nothing: the file is not used and the dialog asks again on the next load. Settings shows three states (in use · ignored · not used yet) with **Stop using it** / **Use this file…** / **Decide…** (F20-2, F20-3). Trust buttons send one answer at a time.
- **Shared output folder (PO rule, F20 P2-1):** a project file or `--config` may set `outputDir` only as `~/…` (under the home folder) or a path relative to the folder that holds the file. Refused, with a `droppedShared` notice that keeps the tester's own folder: absolute paths, `\x`, `C:x`, UNC `\\host\share`, `~user`, any `..`, and a path through a link below that folder. The accepted value is stored resolved (absolute). The user file may hold any absolute folder.
- **Safe read (F20 P2-2, F22 P2-3):** a level file is checked before it is read: a project file must be a regular file and not a link; a `--config` file may be a link to a regular file; FIFOs, devices and folders are refused without blocking (`O_NONBLOCK`, `O_NOFOLLOW` / `FILE_FLAG_OPEN_REPARSE_POINT`); at most 64 KB, a larger file is refused whole. A key set twice in one map, and YAML anchors, aliases, tags, `?` complex keys or a whole-file flow map, make the file unused with the line (the text would read differently from what applies).
- **One project file per run (F20-5):** the project file (path and SHA-256) is remembered per run; Resume and later exports read it again, and the trust answer for that content decides. A Quick run uses no project file.
- **Labels, not keys (F20-7):** every notice and dialog names settings by their Settings label (for example "Save reports to", "Run setup: Base URL"); unknown keys stay as typed.
- **User-only keys** are never taken from a project file or `--config`: `captureProtection`, `fixedRegion`, `jiraCloudId`, `jiraTokenKind`, `jiraTokenExpiry` (a shared file must never turn capture protection off). Hotkeys come only from the user file and `--config`.
- **No silent refusal.** Settings shows two lines under a trusted project file: “Ignored there (only your own settings can set them): …” and “Not a Testmate setting (check the spelling): …”. A `--config` file that tries user-only keys gives the `cliUserOnly` notice (Settings names, never raw keys); keys that are no setting give `cliUnknown` (from `--config`) or `projectUnknown` (from a trusted project file), at most 5 names, then “and N more”. `--config` notices name the file and say to ask whoever manages it; OK closes them until that file's SHA-256 changes (F20-13).
- A YAML syntax error is the only thing that blocks saving; an invalid value in the user file is replaced by its default, named in a notice with the file path, and a timestamped `.bak` is written on the next save. An invalid value in a shared file is skipped and the tester's own value stays ("so your own setting is used").
- Settings always writes to the user file. Values in a `--config` file can be marked `locked: true` (v1.1); locked values win and show as locked.
- **`--config` on the command line (F22-2, F22-3):** `--config <file>` and `--config=<file>`, once; a missing value or a second `--config` is a usage error (exit 3, no window). The path is made absolute at start. A file that is missing or can't be used is printed on stderr at start and shown as the `cliConfigError` notice on Home and in Settings ("The team settings file … (--config) was not found / can't be used: <reason>. Team settings are not applied; your own settings are used."), never as the user-file text.
- **`config check <file>` (F22-8, for IT):** reads the file with the same reader and merge as the app start (over the defaults) and prints one row per value (OK · Personal · Unknown · Invalid · Error/Empty · Note) with its line, a separator, and the verdict last. Exit 0 no problems, 1 problems found (including a missing or not-regular file), 3 usage error. No window, no network.

**Run defaults (`run:` block).** A `run:` block holds Run setup defaults, not settings: `baseUrl` (must start with `http://` or `https://`), `browser` and `environment` (strings, E8 limits). It may appear in a project `testmate.yml` and in a `--config` file and is never shown in Settings; `run` itself is never an unknown key. An unknown sub-key gives the unknown-key notice as `run.<key>`; a bad value gives `droppedShared` ("Run setup: Base URL … isn't used in Run setup: …") (F20 P2-6, F22 P2-5). Precedence for each field: typed in Run setup > last run of the same test file (Quick runs: the last Quick run) > trusted project `testmate.yml` > `--config` > empty. An untrusted or ignored project file contributes nothing; a Quick run takes nothing from the project file. Run setup labels a prefilled value with its source (`run_setup_defaults.sources`: `lastRun` · `project` · `config`); a value from a file shows "From <file name>", such as "From testmate.yml" (`sourceLabels`).

```yaml
run:
  baseUrl: https://staging.example.com
  browser: Chrome 131
  environment: staging
```

Default file (shown nested for reading; the app reads and writes the same keys flat, e.g. `captureMode`, `fileNamePattern`: spec J5):

```yaml
output:
  folder: ~/Testmate QA Evidence Results
  runFolder: "{date}/{case}"
  fileName: "{case}_{title}_{result}_{date}_{time}"
  formats: [docx, pdf, images]                 # at least one report format; images always kept
  reportImageFormat: png                       # png | jpeg90 (report images only)
  paperSize: auto                              # auto (from the locale) | a4 | letter
capture:
  mode: full                                   # full | region | window (S1) | ask
  screen: app-under-test                       # app-under-test | all | main
  delaySeconds: 0                              # S1: 3 | 5 | 10
  stamp:
    enabled: false
    position: below                            # below | top-left | top-right | bottom-left | bottom-right
    date: yyyy-MM-dd
    time: local-offset                         # local-offset | 24h | 12h | utc
    stepNumber: false
    tester: false
  hotkeys:                                     # global; "" = not assigned
    capture: CmdOrCtrl+Shift+F8
    region: CmdOrCtrl+Shift+F9
    resultMenu: CmdOrCtrl+Shift+F10
    showHideBar: CmdOrCtrl+Shift+F7
    pass: ""
    fail: ""
    blocked: ""
    skip: ""
    next: ""
    previous: ""
    undo: ""
    focusBar: ""
  nextAfterResult: true
report:
  template: default
  embedImageWidth: native   # screen pixels, never resampled
  language: en
  pdf: pdfa-2b
  # apiAppendix: Later (F14-18): API calls and console excerpts show inline under each step
import:
  columnMap: {}                                # saved by the column-mapping dialog
network:                                       # S7; user config or --config only
  mask: [authorization, cookie, set-cookie, token, secret, password, otp, card, cvv, cvc, pan, expiry, upi, iban, account, email, phone, address]
  correlationHeaders: [traceparent, x-request-id, x-correlation-id, x-amzn-trace-id, cf-ray]
  bufferCalls: 500
  bufferMB: 50
jira:                                          # user config or --config only
  enabled: false
  baseUrl: https://your-site.atlassian.net
  auth: cloud-token                            # pat for Data Center (v1.1)
  email: ""
  bugProject: ""                               # project key for Log bug, e.g. QA
  bugLinkType: Relates
  attach: [report]                             # report | images-zip | evidence-files
  comment: true
updates:
  check: false                                 # opt-in; signed; sends no identifiers
```

The API token is never written to any file: it is stored in macOS Keychain or Windows Credential Manager. No API returns a token’s expiry, so the tester enters it; Settings shows that date and has Remove Jira credentials.

Output rules: an empty output folder means the default; a plain name such as “Test” means a folder of that name in the default location; at least one report format must be on, otherwise Settings shows “Select at least one output” and Save is blocked. An empty Quick run title becomes `untitled_<date>_<time>`, so runs never overwrite each other.

## Test case input formats

Excel and CSV use one row per step, so files exported from most test tools load with only a column mapping. Plain text uses a simple heading-and-list style that anyone can type.

**Excel / CSV.** Required columns: `Title` and `Step`. Optional: `Case ID`, `Step ID`, `Expected`, `Test Data`, `Preconditions`, `Postconditions`, `Priority`, `Jira`. Rows with the same Case ID (or, without IDs, rows under a filled Title cell) form one test case. Column names are matched case-insensitively with common aliases (`Test Case`, `Scenario`, `Action`, `Expected Result`). If a required column is not found, the app asks the tester to map it once and saves the mapping in `testmate.yml`.

Reading rules:

- Cells are read as the text Excel displays in the en-US locale (AC-M01.3), so “1-2” stays “1-2” and IDs keep leading zeros; formulas use their cached value, and a formula with none is flagged.
- Text starting with `=`, `+`, `@` or `-` is kept as plain text and never evaluated or written back as a formula.
- Password-protected files and legacy `.xls` are refused with a message saying how to save as `.xlsx`; macros in `.xlsm` never run.
- Preconditions show as step 0 with a checkbox the tester ticks before step 1; Test Data shows under the step text and in the report; Postconditions show after the last step.
- Data-driven cases (a `Data Set` sheet, one iteration per row) are a Could.

```csv
Case ID,Title,Step,Expected,Jira
TC-014,Place an order as a guest,Search for wireless headphones,Matching products are listed with price and rating.,QA-1423
TC-014,,Open a product and add it to the cart,Cart count shows 1.,
TC-014,,Open the cart and click Proceed to checkout,Delivery address page opens.,
TC-014,,Enter the delivery address and continue,Address is saved and the payment step opens.,
TC-014,,Pay with the test card,Payment succeeds.,
```

**Plain text (.txt / .md).** A line starting with `#` starts a test case; numbered or dashed lines are steps; `=>` splits the step from its expected result; `@jira QA-1423` links an issue.

```markdown
# TC-014 Place an order as a guest @jira QA-1423
1. Search for wireless headphones => Matching products are listed with price and rating
2. Open a product and add it to the cart => Cart count shows 1
3. Open the cart and click Proceed to checkout => Delivery address page opens
```

The app ships both samples and an Excel template under Help → Sample files. New formats (Gherkin .feature, Jira/Xray export, Google Sheets) are added through the Importer extension point.

## Report layout

The report follows one standard layout for every team. Parts that belong to a Should feature appear only once that feature has shipped.

- **Page:** A4 or Letter, from Settings → Output and reports → Paper size (`paperSize`: `auto` follows the run's locale, Letter for US, CA, MX, PH and the other CLDR Letter regions, A4 elsewhere). Margins are 2 cm on every side in both formats; the Word file sets them explicitly (not docx-rs's 3.5 cm / 3 cm defaults) and has no East Asian layout flags. Cover, summary and checksums are portrait; a step with an image wider than 1.4 : 1 (a normal screenshot) is laid out on landscape pages, so screen text is about 7.6 pt instead of 5 pt (F14-11). Header: case ID and title. Footer: page X of Y, run ID, generated time.
- **Word file properties:** title (the report heading), author (the run's tester) and created and modified (the export time, UTC). Nothing else personal: no company, user name or path (F14-2).
- **Cover:** title, overall result badge (icon + word, never colour alone), counts per status, Jira link when there is one, tester (OS user, plus the Jira account ID when connected), start and end time in UTC with the local offset, active duration. Under the badge: "Overall result changed in Review: A → B." when Review changed it after the run ended, and "Overall result set to X in review, time (by the step results: Y). Reason: …" for an override (EC-7.03), followed by reopen times and deleted steps (`Step N "name" (Fail: …, 1 screenshot) deleted at …`). Environment (v1.0 prints OS, screen, locale, environment name, base URL, build, browser and test account; Screen, Locale and Environment rows only when recorded): OS, app base URL, build and commit SHA, test account and role (never a password), region, locale and currency, feature flags and experiments, browser with version, viewport, zoom and emulated device, network throttling, and the test data used with whether it was reset. A field left empty prints “Not recorded”.
- **Summary table:** one row per step (number, action, status, evidence such as “3 images · 2 API · console”), each linked to its section; it doubles as the table of contents. Above it, when any failed step has a severity: "Fail severity: 1 critical, 2 major" (F10-16).
- **Step section:** heading with step number and status badge; the absolute UTC time with offset; Action, Expected and Actual for every step (Pass pre-fills “As expected”); "Severity: Major" after Actual on a Fail with a severity (F10-16); “Step data” key-values such as an order ID; the server `Date` header beside local time when S7 recorded one; every attempt with its status, actual result and times; change notes "Changed during run: A → B, time (was: …)", "Changed in review: A → B, time (was: …; reason: …)" and "Name edited in review (was: …)." Each image is full width with the caption “Fig 3.2 · captured 14:41:08 +05:30”, marked “Imported” with source and file time when added from a file or the clipboard, and “not full page” when full-page capture was not available. Attached files are listed with their checksum (S4); an API evidence table (method, URL, status, duration, correlation ID, file, masked-field count) and a console excerpt follow (S7). A step starts on a new page rather than split an image. The first image shares the page with the step heading: when it does not fit under the step text it is shrunk to fit there, unless that would halve it, so a heading is never left alone on a page (P2-3). Each Word picture has its own id and its caption as alt text (F14-13). Slicing very tall images into page-height parts is Later.
- **End pages:** bugs logged or linked during the run (S2); the audit appendix with checksums (S3), images removed or changed after capture, and any result override with its reason; optional sign-off block.
- **Images in the report:** embedded at the screen's own pixel size (Retina 2x included) so text is as sharp as on screen; the page only scales them to fit. PNG, or JPEG quality 90 (the report image format setting), with the stamp when it is on. With JPEG 90 each image is kept as JPEG only when that is smaller than its PNG (flat pages often stay PNG), so the setting never makes a report larger; on real captures it makes the PDF about 40 % smaller. The stamp is drawn in place on the decoded pixels and the number of image workers follows a memory budget (about 256 MB), so a stamped 200-image export peaks at about half the memory it did (P2-2). Originals stay in `images/` unchanged.
- **PDF:** PDF/A-2b (shipped 19 Dec 2026). PDF/UA tags are deferred; tagged PDF/A-2a is tier 2.
- **Type:** the PDF embeds Noto Sans only, 11 pt body; the Word report sets Calibri 11 pt as its default font (F14-14). The Word report shows every script. The PDF shows Latin, Greek and Cyrillic text; a character it cannot show appears as “?”, and the export result then carries one plain warning, "Some text uses characters the PDF can't show; the Word report has them." (`glyphWarning`, P2-5), as well as the per-field `glyphNotice`. PDF support for other scripts (shaping, bidi, fallback fonts) is Later (owner). The report is always light, whatever the app theme.

## Jira integration

Jira is optional. When it is set up, the MVP uploads to one Jira issue per run using the public Jira REST API, so it needs no Marketplace app and no admin install. Each tester connects with their own account.

Connection:

- **Jira Cloud (MVP):** the site URL, or the api.atlassian.com gateway URL plus the site’s cloudId for scoped tokens (verify), with account email and API token, sent as HTTP basic auth. Classic and scoped tokens are both supported. No API returns a token’s expiry (at most one year), so the tester enters it and Settings warns 14 days before.
- **Jira Data Center (v1.1):** site URL + personal access token, sent as a bearer token.
- **OAuth 2.0 sign-in:** later, for sites that block API tokens; until then those users export and attach by hand.
- The Test button reads the current user, then checks permissions on the chosen issue with `mypermissions` (attach and comment) and on `jira.bugProject` (create issues).

Upload steps:

1. Read the issue key from the test case file’s Jira column, or as typed in Run setup. Check that the issue exists and that the user may attach files and add comments.
2. Read the site’s attachment settings (enabled, size limit) before sending anything.
3. Show the pre-upload privacy check (M10). Leaving out an image creates a new report version without it, with a “Removed before upload” placeholder, and the manifest marks the image `excludedFromUpload`.
4. Attach the report (and the images zip or evidence files if turned on) as a multipart upload with the `X-Atlassian-Token: no-check` header.
5. Add one comment: overall result, counts per status, "Fail severity: Major 2" when failed steps have a severity (F10-16), environment, tester, date, file names, the manifest hash and the run marker `testmate-run:<uuid>`. Cloud (API v3) takes Atlassian Document Format; Data Center (API v2) takes wiki markup.
6. Store attachment and comment IDs in the session.
7. A later upload of the same run adds the new report version and a comment that names the version it replaces; older attachments are never deleted, to keep the audit trail.

**Idempotency.** Every run has a UUID. Before any retry, Testmate searches the issue’s comments for `testmate-run:<uuid>` and its attachments by file name, so a retry never creates a second comment or attachment. A bug from Log bug carries the label `testmate-<uuid>`, and a retry first searches for that label, so exactly one bug is created. SP-06 verifies both.

Failure handling: no network or a 5xx error keeps the run in the Not uploaded queue, which retries by itself on reconnect and has Retry now (a 5xx says "Jira had a problem", not "can't reach"); 400, 409 and 422 are refused with Jira's reason and wait for the tester; a Stop after some files went leaves the run "stopped" (never auto-sent; also after a quit mid-upload, because the queue item is written before sending); each queued item is bound to the site and account it was checked for; a 429 waits for the `Retry-After` time plus jitter; 401 or 403 opens Settings with the reason; a file over the site limit falls back to PDF only, then to compressed images. The fallback stays within the confirmed files: a PDF the tester unticked is never sent instead (F17-2). There is no cloud share-link fallback. The queue survives a restart; items whose token expired stay queued with Reconnect.

**Log bug (S2)** creates the bug in `jira.bugProject`. It reads the Bug type’s required fields from the create-metadata endpoint and lets the tester pick the link type from the site’s list. The body holds steps 1..N with test data, expected vs actual, environment, first-seen UTC time, “Reproduced k of n attempts” and correlation IDs (from included API files only; the tester can leave out the test data). Log bug with no network is queued.

Later adapters (Xray, Zephyr Scale, TestRail, Azure DevOps) implement the same Integration interface; they map step results onto test-run steps instead of a plain comment.

Endpoint names and limits above follow the Jira REST API as generally documented; spike SP-06 checks each one against current Atlassian docs and real Cloud and Data Center sites.

## Install, update, remove and support

Testmate installs without admin rights, never updates itself, and removes everything except the tester’s reports.

| Topic | v1.0 behaviour |
| --- | --- |
| Install, macOS | Universal DMG from the public releases repository (tag `dev` for test builds). **Unsigned for now** (owner, zero cost): first run needs System Settings → Privacy & Security → Open Anyway. Homebrew cask later |
| Install, Windows | NSIS installer and MSI from the same releases repository. **Unsigned for now**: SmartScreen → More info → Run anyway. winget later |
| First launch | The First launch screen (SCR-08); M12 covers Gatekeeper and SmartScreen |
| Update | An opt-in update check (off by default) reads a signed release feed and sends no identifiers. Updates are never installed automatically and never offered during a run |
| Remove, Windows | The uninstaller removes app data, live runs, the native-messaging host and its registry keys, and the Credential Manager entry |
| Remove, macOS | Settings → Remove Testmate data removes the same items, including the Keychain entry and the native-host manifests, before the app is dragged to Trash |
| Kept on removal | Reports and output folders are never removed |
| Delete one run | Home → Recent runs → Delete run moves its live data and its report folder to the OS Trash (Recycle Bin on Windows) after a confirm that names the report folder; the Jira upload already made is not touched. Refused while the run is open, uploading, exporting or creating a bug, and while it waits in the Jira queue ("Cancel the upload first"). The live folder moves first, so a failure never leaves a listed run without its reports; if the report folder then can't move, the error says where the reports still are. On macOS the move uses the system file manager, so no "control Finder" permission is asked |
| Support | GitHub Issues for bugs, GitHub Discussions for questions, SECURITY.md for private security reports, and a docs site with the user guide |
| Language | English UI at v1.0 (see Localisation) |
| Extension privacy policy | Shipped with the companion extension (in its folder and on the releases page): what it records, that data stays on the machine, and how to remove it |

### First-run pre-check (M14)

Testmate is for testers on any machine, so the first launch checks what the machine needs and fixes it with one click. The same list is under Home → Run the pre-check and Settings → About. Start-up probes only the Required items (no hotkey registration, no browser lookup); the full list runs on the pre-check screen, and Let's go reuses its result.

| Item | Platform | Need | One-click fix |
| --- | --- | --- | --- |
| OS version (macOS 13+, Windows 10 1903+ or 11) | Both | Required | How to fix: the supported-systems list on the public releases page (cannot be fixed by Testmate). Windows 10 1903/1909 pass, but screenshot protection there only hides Testmate during its own captures (EC-4.27) |
| Screen Recording permission | macOS | Required | Opens System Settings → Privacy → Screen Recording, then Restart Testmate |
| Microsoft Edge WebView2 Runtime | Windows | Required | Downloads the Evergreen bootstrapper from Microsoft, checks the Microsoft signature, installs silently |
| Results folder can be written (the folder set in Settings, else the default) | Both | Required | Created automatically (owner-only, 0700 on macOS) when missing; when it cannot be created or written, **Choose folder…** saves another one. A folder on a drive or share that is not connected says "The drive for … is not connected" |
| 100 MB free disk space (on the results folder's drive) | Both | Recommended | Free up space: opens the OS storage settings |
| Capture hotkeys free (the tester's own keys) | Both | Recommended | Change keys: opens Settings → Capture (Hotkeys); Back returns to the pre-check |
| Chrome or Edge installed | Both | API evidence | Get Chrome: opens the browser's download page |
| Testmate browser extension | Both | API evidence | Copies the bundled extension to a fixed folder and opens the Load unpacked guide |
| Browser connection registered | Both | API evidence | Testmate registers its native-messaging host |
| Jira site reachable (only when one is set) | Both | Jira upload | Opens Jira settings |
| Testmate up to date (only when update checks are on) | Both | Recommended | Opens the signed release page |

Rules:

- **Evergreen sources only.** Every installer Testmate runs is the vendor's always-latest channel; the extension is the one bundled with the installed app, so updating the app updates it (Testmate asks once to click Reload). So a machine fixed today is not left on an old component, and future Testmate updates do not depend on what was installed at first launch.
- **Signature checked before running** (Microsoft for WebView2). A failed check never runs the file.
- **No admin rights where avoidable.** The WebView2 per-user install is used when the tester is not an admin.
- The installer also bundles the WebView2 bootstrapper (Tauri `downloadBootstrapper` mode), so most Windows machines pass this item before first launch.
- Developers have their own pre-check: `scripts/setup-dev.sh` (macOS) and `scripts/setup-dev.ps1` (Windows) install the latest stable Rust, Node LTS, the WebAssembly target, the Tauri CLI and the platform build tools.

## Security and privacy

Screenshots often contain customer data, so the tool is offline-first: nothing leaves the machine except the Jira upload or the opt-in update check the tester starts, and what the tester lets AI apps read (section L, off by default). UI security and the native-messaging hardening are in Appendix E and F.

| Area | Requirement |
| --- | --- |
| Platforms | macOS 13+ (Apple silicon and Intel) and Windows 10 22H2 / 11 x64, with multi-monitor, mixed scaling and HiDPI. Linux after the MVP |
| Tier 2 (v1.1; the only list) | Tagged PDF/A-2a, HDR tone-mapping, the right-to-left mirrored bar and Windows ARM64. Smoke-tested only before v1.1 |
| Reference machines | M1 Mac with 8 GB RAM and a Windows 11 i5 laptop with 8 GB RAM, each with one 4K display |
| Performance (p95 on reference machines, measured in the deep dive and then fixed) | Capture to image on disk under 1 s; 50-image DOCX + PDF at 4K under 10 s; 5,000-row import under 3 s. Installer size and memory are measured in SP-07 and then fixed; no number is stated until then |
| Reliability | 0 lost captures in 1,000 forced kills during a run |
| Privacy | No telemetry by default; opt-in counts only; no cloud storage; pre-upload privacy check (M10) |
| Secrets | Jira token in macOS Keychain or Windows Credential Manager only; never in logs, testmate.yml, session files or crash output |
| Data at rest | No app-level encryption in v1.0. Run and output folders are created owner-only (0700 on macOS; current-user ACL on Windows). The user guide advises FileVault or BitLocker |
| Crash logs | Kept locally only and never sent; tokens, auth headers and masked values are removed. Help → Export diagnostics makes a zip the tester can share |
| Logging | Rotating logs in the app data folder (7 files × 5 MB) with the same redaction |
| Network | HTTPS only; system proxy, PAC files and authenticated proxies; the OS certificate store is trusted so corporate TLS inspection works |
| Permissions | macOS: Screen Recording only (the global hotkey needs no extra permission), explained on First launch. Windows: none, but endpoint security may need an allow-list |
| Accessibility | WCAG 2.2 AA for the app (Screens and UX); PDF/UA tags deferred (the PDF is PDF/A-2b) |
| Installers and signing | Unsigned while the project has no budget (owner decision, M12 excluded); a free open-source signing programme may be applied for later. Paid Apple Developer ID and Authenticode are a later option only |
| Supply chain | SBOM per release, dependency and secret scanning in CI |
| Licence | Apache-2.0 for code; no client or company material in the repo |

Deployment in locked-down companies: a portable build that runs without admin rights, and a `--config` flag so IT can push one settings file (`config check <file>` lints it first).

**Command line (F22).** One parser checks the whole argv before any window opens. Accepted: no arguments; `-psn_…` (macOS Finder, anywhere); `--config <file>` / `--config=<file>`; `verify <folder>` / `--verify <folder>`; `config check <file>`; `--selftest`; `--help` / `-h` / `help` (and `/?` on Windows); `--version` / `-V`. `verify --help` prints the verify usage (0), `verify --version` the version (0), `verify ""` is a usage error. Anything else at any position (an unknown option, an empty argument, a bare word, a file name, extra words) prints the reason and the usage on stderr and exits 3; an echoed argument has control and bidi characters escaped and is cut at 60 characters. The browser host start (`chrome-extension://…`) is recognised before this parser. Usage uses the short program name, then one shell-safe `Full path:` line (POSIX single quotes; on Windows double quotes and the path of `testmate-verify.cmd`), with a hint when macOS App Translocation runs the app. There is no `testmate` command on PATH (Later, F22-7).

## Risks

The biggest risk is screen capture differing between macOS and Windows (permissions, multi-monitor scaling), so the capture spikes on both OSes run first.

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Capture differs between macOS and Windows (permissions, scaling, remote sessions) | Broken or wrong evidence on one OS | Spikes SP-01 to SP-03 first; capture behind one interface; real-hardware matrix |
| Third-party material ends up in the repo | Cannot publish; licence or confidentiality problem | IP confirmed by the project lead; clean history; only generic sample data (Demo Store) |
| One maintainer and no money for signing | Unsigned builds blocked by Gatekeeper and SmartScreen; project stalls | 2+ maintainers before the PRD gate; signing funding before the Stack chosen gate |
| Windows endpoint security or IT policy blocks hotkeys, capture or the extension | Unusable on locked-down PCs | Signed binaries; bar button fallback; IT allow-list and extension force-install guides |
| Laptop function row in media mode swallows the F-key hotkeys | Hotkeys do nothing on many laptops | SP-03 covers it; First launch checks the Capture key and offers an alternative set |
| Many target orgs on Jira Data Center or SSO-only | Low adoption in regulated companies | Discovery survey; Data Center moves into the MVP above 30%; export works without Jira |
| Personal data or secrets in screenshots and API responses | Data leak through Jira | Pre-upload privacy check with Leave out; masking of secrets and personal data in API evidence; blur is a Could |
| Debugger mode in the extension shows a browser warning bar and is blocked by some companies | API evidence unavailable | Page-hook fallback; clear message; screenshots still work |
| MVP too large for the team | Late or unstable v0.9 | Must list frozen at the PRD gate; Should features move to v1.1 without debate |
| Low community uptake | Tool stays single-team | Pilot stories, demo video, good-first-issues, QA community channels |

## Pilot plan

The pilot proves the time saving with real teams before the public launch, and decides which Should and Could features come next.

1. **Measure the manual baseline (MET-01):** recruit 3 teams in at least 2 companies, covering macOS and Windows, with consent to share session files; each team times 10 manual runs with its current method.
2. **Run** the v0.9 pilot beta for 4 weeks on the teams’ real test cases, so week-4 retention can be measured.
3. **Collect** shared `session.jsonl` files (evidence time as defined in Goals), a SUS survey and a 30-minute interview per team.
4. **Decide:** go on to v1.0 if the Pilot passed gate is met; stop or rethink if evidence time is not at least halved against the baseline.

## Governance and sustainability

The project needs at least two maintainers before the PRD gate and a funded signing setup before the MVP build, because one person cannot carry releases and security fixes.

- **Ownership:** a GitHub organisation, not a personal account; a clean repository with no history from the prototype.
- **Maintainers:** 2 or more named before the PRD gate; GOVERNANCE.md describes how decisions are made and how maintainers are added.
- **Contributions:** Developer Certificate of Origin (DCO) sign-off on commits.
- **Funding:** none needed for the current plan (zero cost: unsigned builds, self-installed extension). Paid signing later only if a sponsor, GitHub Sponsors or Open Collective covers it.
- **Security:** SECURITY.md with a private reporting channel and a first response within 3 working days.
- **Releases:** a minor release every 6 to 8 weeks after v1.0; a beta channel for pilot teams.

## Go-to-market

- **Launch content:** a docs site, a 2-minute demo video, sample test case files and a “from Word to Testmate in 10 minutes” guide.
- **Channels:** Ministry of Testing, Atlassian Community, r/QualityAssurance and r/softwaretesting, LinkedIn QA groups, and talks at QA meetups.
- **Distribution:** GitHub Releases, Homebrew cask on macOS, winget on Windows.
- **Community:** 10 good-first-issues ready at launch (new importers, translations, report templates).

## Dependencies

| Dependency | Needed for | Owner |
| --- | --- | --- |
| IP confirmation (done 18 Dec 2026) | Going public | Project lead |
| Trademark check for “Testmate QA Evidence” | Final name | Project lead |
| Apple Developer account, Windows signing service | Signed installers (M12) | Maintainers |
| Two Atlassian Cloud developer sites; Data Center trial | Jira testing | QA |
| Test hardware: Intel Mac, Apple silicon Mac, Windows ARM laptop, three Windows laptop brands, a second monitor with different scaling | Tier-1 matrix and SP-03 | QA |
| Chrome Web Store and Edge Add-ons listings (optional, later; Edge is free, Chrome has a one-time USD 5 fee) | Companion extension (S7) | Maintainers |
| Design time for the parts listed in Not yet in the prototype | Build start | Design |
| 3 pilot teams | Pilot gate | Project lead |

# Appendix

The appendix holds background, detail and engineering material. The body above is the spec of record; where they differ, the body wins.

## A. What exists today and gap analysis

The idea is proven by an earlier in-house prototype: a single-user Java desktop tool that captured the full screen after each step and added the image to a Word document. It had no test case import, no Jira link and machine-specific paths.

Gaps in that prototype that the new build must close:

- Output paths were hard-coded to one laptop.
- Full screen only: no window or region capture, no multi-monitor choice.
- The capture dialog sat on top of the app under test and could appear in the screenshot.
- Images were fixed at a small size, so text in screenshots was hard to read.
- No pass/fail per step, no expected vs actual result, no environment details (OS, browser, build).
- One run per launch; a crash before saving lost all evidence because the document was written only at the end.

The prototype is the baseline; 16 areas need to be raised to what testers expect from commercial tools. The last column is what this PRD commits to.

| Area | Baseline today | Industry expectation | Testmate decision |
| --- | --- | --- | --- |
| Test input | Typed title and step note per screenshot | Import from files or test tools; steps, expected results, preconditions, test data | M1 import + M2 Quick run; more sources later |
| Hands-free run | Click a dialog for every screenshot | Keyboard-only flow that never leaves the app under test | M3 non-activating bar + M4 global hotkeys |
| Step result | None | Per-step status and a defined overall result | M6 five statuses, attempts and the overall-result rule |
| Expected vs actual | None | Both recorded per step | Expected from the file; actual on every step (Pass pre-fills “As expected”) |
| Evidence metadata | Creator name and date at the end | Tester, time with offset, environment, build, test data, device | Report cover fields, per-step UTC times, pre-filled environment |
| Capture modes | Full primary screen only | Full, region, window, every monitor, delayed | M5 full screen, region and all screens; S1 window and delay |
| Capture tool in image | Dialog can appear in the shot | Tool never in the evidence | Own windows excluded at capture level |
| Image quality | Shrunk to 400 × 250 pt | Readable text; original kept | Full screen resolution in the report; original PNG kept unchanged |
| Logs and API calls | None | Network and console evidence on failure | S7 companion extension, last 5 calls + search, no reload |
| Masking | None | Hide personal data, mask secrets | M10 privacy check with Leave out; S7 masking of secrets and personal data; blur is a Could |
| Data safety | Document written only at the end | No loss on crash | M7 flushed event log and Resume |
| Evidence integrity | None | Detect changed evidence | S3 checksum manifest anchored in the Jira comment; S3b Verify run |
| Defect logging | None | Create or link a bug from a failed step | S2 Log bug and Link bug |
| Retest and traceability | None | Requirement, case, run and bug linked; retest of failed cases | Jira key per case; S5 Retest as a new linked run |
| Tracker integration | Not built | Jira Cloud and Data Center; Xray, Zephyr, TestRail, Azure DevOps | M9 Jira Cloud; Data Center by survey; others later |
| Portability | Hard-coded Windows and Mac paths, Java needed | Signed installers, no runtime to install | M12 signed macOS and Windows installers + portable zip |

## B. Market scan

No free tool found loads a tester’s own test case file, walks the steps, builds a formal evidence document and uploads it to Jira. Existing tools cover one or two of those jobs.

| Tool | Covers | Gap for our users |
| --- | --- | --- |
| [Capture for Jira](https://marketplace.atlassian.com/apps/306183/capture-for-jira) (Zephyr/SmartBear) | Browser screenshots with notes, sent to Jira issues; Cloud version 2.1.0 released Jul 2026 | Paid, browser only, no test case steps, no Word/PDF evidence document |
| [Xray Exploratory App](https://getxray.app/blog/upgrade-your-test-strategy-with-the-xray-exploratory-app) | Free desktop app: screenshots, video, notes; links evidence to Xray test runs, or exports a PDF | Built for exploratory sessions; full value needs a paid Xray licence |
| Xray / Zephyr test runs | Paste a screenshot as step evidence on a test run ([community answer](https://community.atlassian.com/t5/Jira-questions/xray-screen-shot-extension-issue/qaq-p/1074080)) | Still manual: capture, then paste, step by step |
| Scribe, Tango | Auto-generated step guides from clicks | Made for how-to guides, not test evidence; cloud storage of screens |
| ShareX, Greenshot, Snagit | Strong capture and annotation | No test case or report concept |
| Testpad, TestRail | Test case management | Evidence capture is not their focus |

The Scribe, Tango, ShareX, Greenshot, Snagit, Testpad and TestRail rows above, and the habits and tools below, are from general knowledge and must be checked before launch:

- **Snipping Tool or Print Screen + Word:** the default habit that Testmate replaces directly.
- **Windows Steps Recorder:** records clicks with screenshots; Microsoft has announced it is deprecated, which leaves Windows testers looking for a replacement.
- **Azure Test Plans (Test & Feedback extension):** browser capture tied to Azure DevOps.
- **Qase, Testiny and similar test management tools:** store results and attachments, but capture is not their focus.

Why a team on Xray or Zephyr would still use Testmate: their testers keep scripted cases in Excel for UAT and vendor work, or need a filed Word/PDF evidence document that those tools do not produce.

Where we win: open source and free, reads Excel, CSV and plain text (more formats through importers), works offline, produces an audit-ready document, and connects to Jira Cloud when wanted, with other trackers through adapters.

## C. Industry standards

The report follows the structure and vocabulary QA teams and auditors already know, so any company can adopt it without changing its process. Testmate follows these standards; it does not claim certified compliance with any of them.

| Standard or practice | What Testmate does |
| --- | --- |
| ISO/IEC/IEEE 29119-3 (test documentation) | Report structure modelled on a test execution log; a logged bug (S2) follows the incident report fields |
| ISTQB glossary | Terms: test case, test step, expected result, actual result. Step statuses are Testmate’s own set (Glossary), mapped to Xray (PASS, FAIL, ABORTED, TODO) and Zephyr (Pass, Fail, Blocked, Unexecuted) in the adapter docs |
| Traceability | Each run carries the Jira key of the case or story when there is one; bugs from S2 link back to it; retests link to the earlier run |
| ISO 8601 time | Stored in UTC with the numeric local offset (for example +05:30) and a monotonic time; the report states that times come from the system clock |
| Audit evidence | Tester = OS user plus Jira account ID when connected; checksums in `manifest.json` (S3), anchored by the Jira comment time when uploaded. No claim of 21 CFR Part 11 or GAMP compliance |
| Privacy by design (GDPR principles) | Local-only storage, no telemetry by default, pre-upload privacy check (M10), warning when output sits in a synced cloud folder, owner-only run folders |
| WCAG 2.2 AA | Applies to the app (Screens and UX: Accessibility); the v1.0 PDF is PDF/A-2b + PDF/UA with image alt text; tagged PDF/A-2a is tier 2; checked with veraPDF in CI |
| Semantic Versioning 2.0 | Public versions MAJOR.MINOR.PATCH; plugin API versioned separately once public |
| Supply chain (OpenSSF Scorecard, SBOM in CycloneDX or SPDX) | Signed releases, SBOM per release, dependency and secret scanning in CI |
| Code signing | Apple Developer ID + notarisation on macOS; Authenticode through a cloud signing service on Windows |
| Open-source community health | README, CONTRIBUTING, CODE\_OF\_CONDUCT (Contributor Covenant), SECURITY.md, GOVERNANCE.md, issue and PR templates, good-first-issue labels |

## D. Branches and edge cases

Every branch below ends in a defined state: the tester is never left with a frozen screen, a silent failure or lost evidence. Each row becomes at least one test of the tool itself. Rows apply to both macOS and Windows unless marked. Release says when the row must pass (v0.9, v1.0, v1.1); Priority is P0–P2; Parent AC links to the feature tables.

### D1. Launch and first run

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-1.01 | First launch, no config | First launch screen (SCR-08); can be skipped | v0.9 | P1 | AC-M11.1 | E2E |
| EC-1.02 | macOS Screen Recording not granted | Explain why; a button opens System Settings; capture is disabled; after the grant, offer Quit & Reopen | v0.9 | P0 | AC-M12.1 | Manual |
| EC-1.03 | macOS asks again to allow screen recording (macOS 15+) | In-app note explains the system prompt; the run pauses until the tester answers | v0.9 | P1 | AC-M07.2 | Manual |
| EC-1.04 | Hotkey already used by another app | Conflict state at startup and in Settings, with Try again (after the other app is closed) and Record for another key; never fails silently | v0.9 | P0 | AC-M04.N1 | Integration |
| EC-1.05 | Capture press not received at first launch (function row in media mode) | An alternative key set is offered | v0.9 | P0 | AC-M04.3 | Manual |
| EC-1.06 | Output folder missing, read-only, or on a disconnected network drive | Ask to create it or pick another; fall back to the default folder with a warning | v0.9 | P1 | AC-M08.1 | Integration |
| EC-1.07 | Output folder inside OneDrive, iCloud Drive, Dropbox, Google Drive or Box | Warning under the folder in Settings and in the trust dialog (built, F20-11) | v0.9 | P2 | AC-M11.1 | Integration |
| EC-1.08 | Disk nearly full (under 200 MB) | Warn before the run starts; block capture under 50 MB with a clear message | v0.9 | P1 | AC-M05.1 | Integration |
| EC-1.09 | Second instance launched | Focus the running instance instead of starting another | v0.9 | P2 | AC-M11.1 | E2E |
| EC-1.10 | Unfinished run found | Resume banner: Resume, Export as is, or Discard (with confirm) | v0.9 | P0 | AC-M07.2 | E2E |
| EC-1.11 | Corporate proxy or no network | App works fully offline; only Jira actions show as unavailable | v0.9 | P1 | AC-M08.3 | E2E |
| EC-1.12 | Windows user name with non-ASCII characters | All paths handled as Unicode | v0.9 | P1 | AC-M13.R7 | Integration |

### D2. Import test cases

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-2.01 | File type not supported | Message lists supported types and links the sample files | v0.9 | P2 | AC-M01.N2 | Unit |
| EC-2.02 | Excel with several sheets | Ask which sheet; remember the choice per file | v0.9 | P1 | AC-M01.1 | E2E |
| EC-2.03 | Header row not on row 1, merged cells, hidden rows or columns | Detect the header row; unmerge by carrying values down; ignore hidden rows and say so | v0.9 | P1 | AC-M01.N1 | Unit |
| EC-2.04 | Required column missing | Column-mapping dialog; mapping saved to testmate.yml | v0.9 | P0 | AC-M01.N1 | E2E |
| EC-2.05 | Duplicate case IDs | Load both, suffix the second (TC-01 (2)) and warn | v0.9 | P2 | AC-M01.N1 | Unit |
| EC-2.06 | Empty steps or very long cells (over 2,000 characters) | Skip empty rows; keep long text, More in the bar, full text in the report | v0.9 | P2 | AC-M01.1 | Unit |
| EC-2.07 | CSV with ; separator, UTF-8 BOM, UTF-16, or Windows line endings | Detect separator and encoding; preview before load | v0.9 | P1 | AC-M01.3 | Unit |
| EC-2.08 | Non-Latin text, emoji, right-to-left text | Shown in the app and in the Word report; the PDF shows Latin text and marks other characters with "?", and the export says so in one warning (PDF scripts Later, owner) | v0.9 | P1 | AC-M08.1 | E2E |
| EC-2.09 | Formulas or macros (.xlsm) | Cell values only; macros never run; a formula with no cached value is flagged; protected files and .xls refused | v0.9 | P0 | AC-M01.N2 | Unit |
| EC-2.10 | Dates, numbers and IDs with leading zeros | Read as the en-US displayed text and shown at preview | v0.9 | P0 | AC-M01.3 | Unit |
| EC-2.11 | File open in Excel or locked | Read a copy; if not possible, ask to close it | v0.9 | P1 | AC-M01.1 | Integration |
| EC-2.12 | Large file (5,000 and 50,000 rows) | Loads within the M1 targets with progress; search and filter; loading can be cancelled | v0.9 | P0 | AC-M01.2 | Integration |
| EC-2.13 | File changed on disk during a run | Keep the loaded version for this run; offer reload at the next run | v0.9 | P2 | AC-M01.1 | E2E |

**D2 build status (19 Dec 2026, F03 review fixes):**
- Built: EC-2.05 (suffix `(2)`, `(3)` plus a note; text headings too), EC-2.07 (UTF-8 with or without BOM, UTF-16 LE/BE, Windows-1252 fallback, a UTF-8 file with a few bad bytes kept as UTF-8 with a note; comma, semicolon, tab, pipe and `sep=`; no preview yet), EC-2.10 (number formats such as `000`, `0%`, `#,##0.00`; dates as the cell's date format shows them, en-US for the built-in short date: `1/1/2025`; owner decision P2-10), EC-2.09 protected files (password message; a renamed .xls gets the .xls message), EC-2.02 in part (hidden sheets skipped; the first visible sheet with Title and Step is read and named in a note; no sheet picker yet), EC-2.03 in part (header row found in the first 20 filled rows, with a note; merged cells and hidden rows not yet).
- Header names are matched with line breaks, non-breaking spaces and a trailing `*` or `:` ignored.
- EC-2.04 in part (UI batch A): a `missingColumn` error opens **Which columns are Title and Step?**; the picked header names (and sheet) re-read the same file through `import_open {mapping}`. Not yet: saving the mapping to testmate.yml.
- Not yet: EC-2.02, EC-2.03, EC-2.12 search and cancel, the preview in EC-2.07 and EC-2.10.
- `.txt`/`.md`: lines that are not a heading or a step are ignored and counted, not listed as bad rows (owner decision, F03-18). A case heading with no steps is a bad row; a deeper heading without an ID inside a case is a section label (P2-1).

### D3. Run setup

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-3.01 | No case selected | Start is disabled | v0.9 | P2 | AC-M01.1 | E2E |
| EC-3.02 | Several cases selected | Run one after another with one report per case (S6) | v1.0 | P1 | AC-S06.1 | E2E |
| EC-3.03 | Jira key typed in the wrong format | Inline check against ABC-123 | v0.9 | P1 | AC-M09.N1 | Unit |
| EC-3.04 | Jira key valid but not found, or no access | Warn at start (if online), allow the run; upload asks again at the end | v0.9 | P1 | AC-M09.N1 | Contract |
| EC-3.05 | Environment or cover field left empty | Allowed; the report shows “Not recorded” | v0.9 | P2 | AC-M08.1 | Unit |
| EC-3.06 | Same case run again the same day | New run folder by atomic create, `_2` added; never overwrite. A half folder of the same run left by a crashed export is reused, not doubled (F12 P2-4) | v0.9 | P0 | AC-M13.R6 | Integration |
| EC-3.07 | Tester field | Defaults to the OS user; can be edited | v0.9 | P2 | AC-M08.1 | Unit |

### D4. Capture

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-4.01 | Hotkey pressed when no run is active | Asks “Start a quick run?”; nothing is captured until the tester confirms. Built (F04-2, F08-22): Capture and Region keys; Start captures as step 1, Cancel or Esc captures nothing | v0.9 | P1 | AC-M02.2 | E2E |
| EC-4.02 | Window mode while Testmate has focus | Captures the frontmost non-Testmate window | v1.0 | P1 | AC-S01.2 | Integration |
| EC-4.03 | Region cancelled with Esc | No image, no error, the bar returns. Built; focus goes back to Capture (F08-10). The 2-minute timeout shows "The region selection timed out after 2 minutes. Nothing was captured." with Retry | v0.9 | P2 | AC-M05.4 | E2E |
| EC-4.04 | Region drawn over the bar | The bar is excluded from the image anyway (protection, or on Windows < 19041 the bar is hidden before the displays are frozen) | v0.9 | P0 | AC-M05.2 | Integration |
| EC-4.05 | Enter after the display, rectangle or scale changed | Region is asked again; `displayChanged` logged. Built (F08-5): also for a saved "Same region every time" box; the overlay says "The screen changed. Draw the region again." | v0.9 | P0 | AC-M05.4 | Integration |
| EC-4.06 | Multi-monitor with different scaling (100% and 150%) | Correct pixels on each display, including a region across two displays | v0.9 | P0 | AC-M05.2 | Manual |
| EC-4.07 | Monitor placed left of or above the main one | Correct coordinates (negative origins) | v0.9 | P0 | AC-M05.2 | Manual |
| EC-4.08 | All screens | One image per monitor at native scale | v0.9 | P1 | AC-M05.3 | Manual |
| EC-4.09 | Monitor unplugged or resolution changed mid-run | Bar moves back on screen within 1 s (bottom-centre of the main screen); `displayChanged` logged. Built (F06-12); the bar reopens where it was saved for that monitor layout | v0.9 | P1 | AC-M03.N1 | Unit + Manual |
| EC-4.10 | macOS full-screen app, Spaces or Stage Manager | Full and window capture work | v0.9 | P1 | AC-M05.2 | Manual |
| EC-4.11 | Remote Desktop, Citrix or VMware Horizon session | Fallback capture method; a black image is detected and reported; in a full-screen remote session the hotkey goes to the remote machine, so the bar button is used | v0.9 | P1 | AC-M05.N1 | Manual |
| EC-4.12 | Windows UAC prompt or elevated app | Not capturable unless Testmate runs elevated; the tester is told why | v0.9 | P2 | AC-M05.N1 | Manual |
| EC-4.13 | HDR display | Image is tone-mapped, not washed out (tier 2) | v1.1 | P2 | AC-M05.2 | Manual |
| EC-4.14 | Protected content (DRM video, some banking apps) | Image may be black; detected and the tester warned | v0.9 | P2 | AC-M05.N1 | Manual |
| EC-4.15 | Screen locked or app minimised during capture | Capture refused with a message; nothing saved | v0.9 | P1 | AC-M05.1 | Integration |
| EC-4.16 | Menus, tooltips or hover states | Hotkey capture keeps focus in the app; delay in S1 | v0.9 | P1 | AC-M03.2 | Manual |
| EC-4.17 | Delay set | Capture time is shutter time, after the delay | v1.0 | P1 | AC-S01.1 | Integration |
| EC-4.18 | Hotkey held down | Key auto-repeat is ignored; separate presses are all saved, in order. Built (F08-3): one capture worker, FIFO; a second Region key while the overlay is open brings it forward instead of opening another | v0.9 | P1 | AC-M05.1 | Integration |
| EC-4.19 | Clock, time zone or daylight saving changes mid-run | UTC, offset and monotonic time kept per event; `clockChanged` logged | v0.9 | P1 | AC-M13.R9 | Unit |
| EC-4.20 | Personal data visible | Leave out at the privacy check (M10); blur is a Could | v0.9 | P1 | AC-M10.1 | E2E |
| EC-4.21 | Capture fails (OS error) | Show the reason, keep the step open, offer retry; log the error. Built (F08-6) for the reason and Retry (button and hotkey captures); the reason is written to the run log as a `captureFailed` event (F12) | v0.9 | P1 | AC-M05.1 | Integration |
| EC-4.22 | Image added from a file or the clipboard | Marked imported with source and file time; `imported: true` in the manifest | v1.0 | P2 | AC-S04.2 | Unit |
| EC-4.23 | Phone tested through mirroring (scrcpy, QuickTime, emulator) | Window capture of the mirror window (S1), region capture until then; device model and OS version fields in the environment | v1.0 | P2 | AC-S01.2 | Manual |
| EC-4.24 | Stamp on, region smaller than 400 × 200 px | Stamp goes Below the image | v0.9 | P2 | AC-M13.R9 | Unit |
| EC-4.25 | Screen share or system screenshot with protection on | Bar, Fail panel and region overlay are not visible to viewers (F21-2: the overlay is protected when built) | v0.9 | P0 | AC-M05.P1 | Manual |
| EC-4.26 | App start with protection on | The main window is protected before its first paint (`contentProtected` in tauri.conf.json, F21-3); off clears it at start | v0.9 | P1 | AC-M05.P1 | Unit + Manual |
| EC-4.27 | Windows 10 build before 19041 (1903, 1909) | `WDA_EXCLUDEFROMCAPTURE` is missing: windows are hidden during each capture (50 ms settle), re-shown without focus; Settings says Testmate still shows in shares; no ⋯ "Show in shares" item (F21-1, P2-3) | v0.9 | P0 | AC-M05.P1 | Unit + Manual |
| EC-4.28 | Setting changed or "Show in shares" chosen during a capture | The next capture uses the new effective value; a save never undoes the run choice (F21 P2-2) | v0.9 | P1 | AC-M05.P1 | Unit |
| EC-4.29 | Run ends (Finish, Stop, another run) or the app crashes with "Show in shares" on | Protection is back: the choice is memory-only and bound to the run | v0.9 | P1 | AC-M05.P1 | Unit |
| EC-4.30 | Protection save refused (disk full, locked file) | The checkbox goes back to the value in force; a second click sends the right value (F21-4) | v0.9 | P2 | AC-M05.P1 | E2E |
| EC-4.31 | OS file and folder pickers during a share | Visible (OS windows can't be protected); listed in the guide's Known limits | v0.9 | P3 | AC-M05.P1 | Manual |

### D5. Step result and navigation

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-5.01 | Next pressed with no image | Allowed, with a setting to require at least one image per step | v0.9 | P2 | AC-M06.1 | E2E |
| EC-5.02 | Next pressed with no status | Status stays Not run; Review highlights it | v0.9 | P1 | AC-M06.2 | E2E |
| EC-5.03 | Fail or Blocked without an actual result | The Fail panel or reason prompt asks before moving on | v0.9 | P0 | AC-M06.1 | E2E |
| EC-5.04 | Blocked or Skip from the bar | Reason prompt; Blocked uses the category list | v0.9 | P1 | AC-M06.1 | E2E |
| EC-5.05 | Going back to an earlier step | Allowed; new images are added to that step; status can be changed in place ("Changed during run: A → B"), not as a new attempt | v0.9 | P2 | AC-M06.1 | E2E |
| EC-5.06 | Retry step | A new attempt on the same step; the step status is the last attempt’s; all attempts in the report | v0.9 | P1 | AC-M06.3 | E2E |
| EC-5.07 | Extra step not in the test case | Add step inserts an unplanned step, marked as added in the report | v0.9 | P2 | AC-M06.1 | E2E |
| EC-5.08 | Step skipped on purpose | Skip asks for a reason; the step is Skipped and left out of the overall result | v0.9 | P2 | AC-M06.2 | Unit |
| EC-5.09 | All steps Skipped, or 0 steps | Overall result Incomplete; a Quick run with 0 captures cannot be finished | v0.9 | P1 | AC-M02.N1 | Unit |
| EC-5.10 | Fail on a step | Fail panel: actual result, Log or Link bug (S2), API calls (S7), then Continue or Stop run (Glossary) | v0.9 | P0 | AC-M06.1 | E2E |
| EC-5.11 | Esc or Cancel in the Fail panel with text typed | The status stays unchanged and the draft is kept (it also survives a crash); reopening the panel restores it | v0.9 | P1 | AC-M07.2 | E2E |
| EC-5.12 | Preconditions not met | Step 0 unticked: the run starts only after a confirm, and the report says so | v0.9 | P2 | AC-M08.1 | E2E |
| EC-5.13 | Stop run, or Finish run before the last step | Finish with Not run steps asks "N steps not run. Finish anyway?" (Quick run: captured steps with no result ask Mark Passed / Leave Not run); remaining steps set by the Glossary rule; report still generated | v0.9 | P1 | AC-M06.2 | E2E |

### D6. Auto-save and recovery

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-6.01 | App crash, force quit or power loss | Every event is flushed to the append-only log before the next action is accepted; Resume restores every image, status and note | v0.9 | P0 | AC-M07.1 | Integration |
| EC-6.02 | Event log damaged at the last line | The incomplete line is dropped; everything before it is restored; the tester is told what was recovered, in tester words, until OK (F12-3). The cut can split a multi-byte character (Tamil, Arabic, emoji): every reader (Home, Resume, Review, delete, Open folder) reads the log the same lenient way, so the run is still listed and opens (F12 P2-1). A damaged first line, an empty or an unreadable log: the run is listed as damaged with Show folder; Resume says "This run can't be opened: its save file is damaged." (F12-1) | v0.9 | P0 | AC-M07.N1 | Unit |
| EC-6.02a | A save fails partway (disk full), then a later save succeeds | The failed line is cut back, so the later event is kept on restart; an append after a crash fragment starts a new line; an event glued to a fragment in an older log is still read, and the log repair keeps it, so it survives the next restart (F12 P2-2). Disk full shows the disk-full message, never the OS text (F10-20, F10-21); for a status, note or draft save it is "Disk almost full: free some space, then try again. Nothing was lost." (F12-5). Other refused saves say why in tester words ("Couldn't save that change: no permission to write to Testmate's data folder…"), the path only in the app log (F12-4) | v0.9 | P0 | AC-M07.N1 | Unit |
| EC-6.03 | Laptop sleeps or screen locks mid-run | Run pauses; the pause is recorded so active duration stays correct | v0.9 | P1 | AC-M07.2 | Manual |
| EC-6.04 | Output folder synced by a cloud service | The live run stays in local app data; output files are written once at Finish, so no sync conflicts | v0.9 | P1 | AC-M07.1 | Integration |
| EC-6.05 | Antivirus locks a file during write | Retry 3 times, then show the path and reason; the event is not lost | v0.9 | P1 | AC-M07.1 | Integration |

### D7. Review and retest

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-7.01 | Delete or reorder images | Allowed; original checksums are never recalculated; removed images stay in the manifest as removed and the report lists them | v0.9 | P1 | AC-M08.1 | Integration |
| EC-7.02 | Remove an attached file or API call | Works like images | v1.0 | P2 | AC-S04.1 | Integration |
| EC-7.03 | Override overall result | In Review after the run has ended; needs a reason, printed on the cover as "Overall result set to X in review, time (by the step results: Y). Reason: …"; an override to Passed is refused while a Fail exists, and stops applying if a step later becomes Fail; Continue testing clears it | v0.9 | P0 | AC-M06.N1 | Unit |
| EC-7.04 | Steps still Not run | Highlighted; export asks to confirm | v0.9 | P1 | AC-M08.N1 | E2E |
| EC-7.05 | Edit after export | A new report version (Glossary); the earlier file is kept | v0.9 | P1 | AC-M13.R5 | Integration |
| EC-7.06 | Retest failed cases | A new linked run (Glossary); the original run, report and upload do not change | v1.0 | P1 | AC-S05.1 | E2E |
| EC-7.07 | Retest when nothing Failed or Blocked | The button is hidden | v1.0 | P2 | AC-S05.N1 | E2E |

### D8. Export

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-8.01 | All outputs off | Save is blocked in Settings with the reason | v0.9 | P1 | AC-M13.R3 | Unit |
| EC-8.02 | Report file open in Word | Saved as the next report version instead of failing | v0.9 | P1 | AC-M08.1 | Integration |
| EC-8.03 | 100+ images or a large report | Images downscaled in the report (originals kept); warning when over the Jira site limit | v0.9 | P2 | AC-M08.1 | Integration |
| EC-8.04 | Custom template missing or broken | Fall back to the default template and say so | v0.9 | P2 | AC-M08.1 | Unit |
| EC-8.05 | Title with characters not allowed in file names, reserved names, trailing dots or spaces | Each token cleaned as in Configuration; the full title kept inside the report | v0.9 | P0 | AC-M13.R7 | Unit |
| EC-8.06 | Longest child path near the Windows limit | Path budget checked on the longest child; the title token is shortened first, with a warning | v0.9 | P0 | AC-M13.R7 | Unit |
| EC-8.07 | Non-Latin text in the PDF | Noto Sans embedded so the PDF reads the same on every machine; characters it lacks print "?" and the export result warns once that the Word report has them | v0.9 | P1 | AC-M08.1 | Integration |
| EC-8.08 | Unknown token in the file name pattern | Save is blocked; the token is named | v0.9 | P1 | AC-M13.R3 | Unit |
| EC-8.09 | Token with no value (for example `{env}`) | Writes `NA` | v0.9 | P2 | AC-M13.R4 | Unit |
| EC-8.10 | Re-export after the result changed | `{result}` keeps the value from the first export | v0.9 | P2 | AC-M13.R5 | Unit |

### D9. Jira connection and upload

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-9.01 | No Jira set up | Done offers Upload to Jira, which opens a short setup; export never depends on Jira | v0.9 | P1 | AC-M08.3 | E2E |
| EC-9.02 | Wrong URL, wrong email or token, expired token (401) | Message naming the field; link to create a token; the entered expiry date is warned 14 days ahead | v0.9 | P0 | AC-M09.N1 | Contract |
| EC-9.03 | No permission to attach or comment (403) | Found by the permission pre-check; names the missing permission; the run stays queued | v0.9 | P1 | AC-M09.N1 | Contract |
| EC-9.04 | Issue not found, deleted or moved (404) | Ask for another key; search issues by text | v0.9 | P1 | AC-M09.N1 | Contract |
| EC-9.05 | Attachments off, or file over the site limit (413) | Read from site settings before upload; offer PDF only, then compressed images | v0.9 | P1 | AC-M09.N1 | Contract |
| EC-9.06 | Rate limited (429) or server error (5xx) | Wait for Retry-After plus jitter, then queue | v0.9 | P1 | AC-M09.N1 | Contract |
| EC-9.07 | Network drops mid-upload | Retry the file; the `testmate-run:<uuid>` marker prevents a second comment | v0.9 | P0 | AC-M09.1 | Contract |
| EC-9.08 | Upload the same run again | New report version and a comment naming the version it replaces; nothing deleted | v0.9 | P1 | AC-M09.1 | Contract |
| EC-9.09 | Image left out at the privacy check | New report version with a “Removed before upload” placeholder; manifest marks it `excludedFromUpload` | v0.9 | P0 | AC-M10.2 | E2E |
| EC-9.10 | Retry from the queue, Done or Home | The privacy check runs first, with items left out before still unticked; Home Retry updates the row that was clicked | v0.9 | P0 | AC-M10.3, AC-M10.N2 | E2E |
| EC-9.11 | Network comes back | The queue retries by itself; Retry now stays available | v0.9 | P1 | AC-M09.N1 | Integration |
| EC-9.12 | SSO-only site, or token creation blocked by admin | Explained; export and attach by hand until OAuth sign-in ships | v0.9 | P2 | AC-M08.3 | Manual |
| EC-9.13 | Corporate proxy or TLS inspection | System proxy, PAC and the OS certificate store on both OSes | v0.9 | P1 | AC-M09.1 | Manual |
| EC-9.14 | Log bug: required custom fields on the Bug type | Read from create metadata; asked for before submit | v1.0 | P1 | AC-S02.2 | Contract |
| EC-9.15 | Log bug: link type name differs on this site | Picked from the site’s link types; default Relates | v1.0 | P2 | AC-S02.1 | Contract |
| EC-9.16 | Log bug retried after a timeout | Searches for the `testmate-<uuid>` label first; exactly one bug | v1.0 | P0 | AC-S02.N1 | Contract |
| EC-9.17 | Log bug with no network | The bug draft is queued; the queue survives a restart | v1.0 | P1 | AC-S02.N2 | Integration |
| EC-9.18 | Jira turned off | Log bug is unavailable; runs are saved locally | v1.0 | P1 | AC-S02.N2 | E2E |
| EC-9.19 | Token expired while items are queued | Items stay queued with Reconnect | v0.9 | P2 | AC-M09.N1 | Integration |
| EC-9.20 | Fail is caused by a known bug | Link bug, by key or search, instead of creating a duplicate | v1.0 | P2 | AC-S02.2 | E2E |
| EC-9.21 | Jira site or account changed while items are queued | Items show "other Jira site"; nothing is sent automatically or by Retry now until "Send to <new site>" and a new check (F17 P2-1) | v0.9 | P0 | AC-M09.N3 | Contract |
| EC-9.22 | Tester stops an upload after some files went, or the app quits mid-upload | "Upload stopped. 1 of 2 files is on QA-1…"; the run stays "Not uploaded · stopped" with Retry now, never auto-sent (F18-3/4, P2-1) | v0.9 | P1 | AC-M09.N2 | Contract |
| EC-9.23 | Bug created but its files or link failed, or the app quit mid-create | Result says so; Home "files or link not sent yet" with Finish sending; never a second create (F19 P2-1/P2-2) | v1.0 | P0 | AC-S02.N3 | Contract |
| EC-9.24 | Jira refuses a request as invalid (400/409/422) | "Jira refused the request (400): <reason>. Sending it again unchanged won't help."; needs action, not retried (F18 P2-5) | v0.9 | P2 | AC-M09.N2 | Contract |

### D10. Settings and configuration

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-10.01 | testmate.yml has a syntax error, a key set twice, YAML anchors/aliases/tags, or is a link, not a regular file or over 64 KB | App starts with defaults; the message shows the file, the line or the reason (F20 P2-2, P2-3) | v0.9 | P1 | AC-M11.N1, AC-M11.5 | Unit |
| EC-10.02 | Unknown setting in testmate.yml | Ignored with a warning (allows newer files on older versions) | v0.9 | P2 | AC-M11.N1 | Unit |
| EC-10.03 | Same key set in several config files | Merged key by key; Settings shows the source and “Overridden by \<path>” | v0.9 | P1 | AC-M11.2 | Unit |
| EC-10.04 | Project file sets `jira` or `network`, or an output folder outside `~/` or its own folder | Ignored with a warning; first use asks the tester to trust the file, listing what it changes (F20 P2-1) | v0.9 | P0 | AC-M11.2, AC-M11.4 | Unit |
| EC-10.05 | Team config pushed by IT conflicts with user settings | Team values shown as locked | v1.1 | P2 | AC-M11.2 | Unit |
| EC-10.06 | Reset to defaults | One button, with confirm that names hotkeys, the tester name and the `.bak`; Jira credentials kept; the hotkeys in force (defaults + `--config`) are registered at once (F20-9, F20-10) | v0.9 | P2 | AC-M11.1 | E2E |
| EC-10.07 | A recorded hotkey conflicts with another app | An error on that row names both keys ("… is used by another app. Your key … still works."); nothing is saved, the old key stays registered and keeps its state | v0.9 | P1 | AC-M04.N1 | E2E |

### D11. App lifecycle

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-11.01 | New version available | Shown only if the opt-in check is on; never during a run; the feed is signed | v0.9 | P2 | AC-M12.1 | Manual |
| EC-11.02 | Session files from an earlier version | Migrated on open; originals kept as a backup | v0.9 | P1 | AC-M07.2 | Unit |
| EC-11.03 | Built-in extension point fails (panic) | Runs under catch\_unwind, so only that action fails, with a message | v0.9 | P1 | AC-M07.1 | Unit |
| EC-11.04 | Uninstall on Windows | As in Install, update, remove and support; reports stay | v0.9 | P1 | AC-M12.N1 | Manual |
| EC-11.05 | Remove on macOS | Remove Testmate data in Settings, then drag to Trash; reports stay | v0.9 | P1 | AC-M12.N1 | Manual |
| EC-11.06 | Delete one run | Confirm; live data and output folder removed; the Jira upload is not touched | v0.9 | P2 | AC-M08.1 | E2E |
| EC-11.07 | Delete a run that is uploading, exporting or creating a bug | Refused with "This run is uploading or exporting. Try again when it's done."; nothing moves (F02-1) | v0.9 | P1 | AC-M08.1 | Unit + E2E |
| EC-11.08 | Delete a run waiting in the Jira queue | Refused: "Cancel the upload first…"; the queue item stays (F02-P2-7) | v0.9 | P2 | AC-M08.1 | E2E |
| EC-11.09 | Trash move fails during a delete | First move (live folder) fails: nothing deleted, the run stays listed. Second move (report folder) fails: the run is gone and the error names the folder that still holds the reports (F02-3) | v0.9 | P1 | AC-M08.1 | Unit |

## E. Architecture detail

The app must run on both macOS and Windows from the first release. Working recommendation: Tauri 2 (Rust core, web UI), for small signed installers on both OSes, global hotkeys, an always-on-top window and OS keychain access in one framework. The final stack is decided in the engineering deep dive (Appendix G).

*Diagram: 4 internal extension points + 5 host interfaces keep the core small (architecture · UI, core, 4 internal extension points)*

The core never knows a file format or a tracker by name. It calls 4 internal extension points (Importer, Capturer, Exporter, Integration) and 5 host interfaces (Capturer, Storage, Secrets, Hotkeys, Notifications). In v1.0 the extension points have built-in implementations only. Public plugins come after v1.0 as sandboxed WebAssembly components with declared permissions (which folders, which hosts, no direct access to secrets) and a versioned API; script plugins are never loaded, because they could run any code. The S7 companion extension talks to the core through native messaging (Appendix F).

| Option | For | Against |
| --- | --- | --- |
| Tauri 2 (recommended) | Smaller installer and lower memory expected (measured in SP-07 and then fixed; no number stated until then); Rust capture libraries; the Rust core compiles to WebAssembly for the browser edition; web UI shared with the extension | Rust is new to most QA contributors; WebView differs between macOS (WebKit) and Windows (WebView2) |
| Electron | Largest ecosystem, easiest contributions; a TypeScript core runs in the extension as is | Larger installer and higher memory (measured in SP-07) |
| Java + JavaFX | Reuses the prototype and Apache POI; Java is familiar to QA engineers | Needs a bundled JRE; weaker global hotkey and window capture support; no path to the browser edition, so the core would be written twice |

Key technical choices, all confirmed or changed in the deep dive:

- **Report:** one report model feeds two writers. DOCX from a DOCX library (or by filling placeholders in a `.docx` template). PDF from Typst compiled to WebAssembly (typst.ts), the only candidate that runs in both the desktop and the browser; SP-04 and SP-11 test the same engine. Fonts are subset per report; WASM plus base fonts stay under 15 MB. Both outputs have the same content and order; they are not expected to be pixel-identical.
- **Capture on macOS (as built, F21-8):** xcap (`CGWindowListCreateImage`); Testmate's windows stay out through `NSWindowSharingNone` (content protection). A move to ScreenCaptureKit must keep them out through the content filter, since SCK may ignore the sharing type. Planned: macOS 13 captures through SCStream, because SCScreenshotManager needs macOS 14 (SP-01). Only the Screen Recording permission is needed; macOS 15 and later may ask the user again from time to time (verify the interval).
- **Capture on Windows:** Windows.Graphics.Capture, with fallbacks to DXGI Desktop Duplication and GDI for RDP, Citrix and machines without a GPU. Testmate’s windows are excluded from capture by display affinity (verify). The UAC secure desktop and elevated windows are documented as not supported unless Testmate runs elevated.
- **Capture pipeline:** the PNG is written to a temp file, hashed (SHA-256), flushed and renamed before anything else reads it; report renditions (resize, JPEG, stamp) are made from the original and never replace it.
- **Bar window:** on macOS the non-activating bar needs an NSPanel plugin for Tauri; on Windows it uses WS\_EX\_NOACTIVATE, and WebView2 focus behaviour must be checked (verify). SP-03 passes when focus is held in 50 clicks.
- **Displays:** one region overlay per monitor in physical pixels and Per-Monitor-V2 DPI awareness on Windows. Each region stores display ID, physical rectangle and scale for the reuse rule.
- **Native messaging (S7):** a separate small host binary, `testmate-nm-host`, relays messages between the browser and the running app (Appendix F).
- **Fault isolation:** built-in extension points run under catch\_unwind; a panic fails that action only.
- **Testability:** capture sits behind an interface with a fake implementation for CI; DOCX checked by XML diff and PDF by text and page count; Jira tested against recorded responses; WebDriver end-to-end tests on Windows; a manual capture matrix on real Macs and PCs before each release.

### UI security

The UI shows text from files, web pages and Jira that Testmate did not write, so every window treats it as untrusted.

- **Escaping:** all imported text (case titles, steps, expected results, test data, API bodies, console text, Jira responses) is escaped before it is shown. No untrusted text goes into raw HTML. Report writers escape it too (DOCX XML, Typst content).
- **Content Security Policy:** `default-src 'self'`; scripts, styles and fonts from the app bundle only; no `unsafe-eval`; no remote content.
- **Fonts:** bundled with the app; no Google Fonts or other CDN.
- **Per-window capabilities:** each Tauri window gets only the commands it needs. The capture bar can capture and set statuses; the Fail panel can query and attach calls; Settings can write config and the keychain. No window has shell access or open file-system access.
- **Asset scope:** the asset protocol can read only the current run’s folder (for thumbnails).
- **Navigation:** webviews cannot navigate away from the app; external links open in the system browser.

### IPC contract (extension, host and core)

The companion extension, `testmate-nm-host` and the core exchange versioned JSON messages. Extension ↔ host uses Chrome native messaging (a 4-byte length prefix and UTF-8 JSON); host ↔ core uses the per-user named pipe or Unix socket with the same frames. Every message carries `v` (protocol version), `type`, `id` and `runId` where relevant, plus an HMAC made with the session secret the host hands over when the extension connects. Hardening rules are in Appendix F.

| Type | Direction | Payload | Notes |
| --- | --- | --- | --- |
| `hello` | Extension → core | Extension version, browser, profile ID | Core answers with app version and protocol version; a mismatch refuses the connection with an update message |
| `record.start` / `record.stop` | Core → extension | Run ID, tab ID, filters | Starts or stops recording for the tab under test and the tabs it opens |
| `calls.batch` | Extension → core | Up to 50 masked API call records | Chunked to 1 MB per message |
| `console.batch` | Extension → core | Console entries | Same limits |
| `tab.event` | Extension → core | Opened, closed or switched; URL; opener tab ID | Logs tab switches and popups (AC-S07.2) |
| `env.info` | Extension → core | Browser, version, viewport, zoom, DPR, user agent, emulated device | Fills the run’s environment |
| `capture.fullPage` | Core → extension | Tab ID | Returns PNG chunks from CDP `captureBeyondViewport` |
| `status` | Extension → core | Buffer health, debugger state | Shown in the Fail panel status line |
| `error` | Either | Code, message | Never contains body text |

### Data model and output folder

A live run is kept in the app’s local data folder, never in a synced folder, as an append-only event log plus images; the finished run is copied to the output folder at Finish. Everything is plain files, so any report can be rebuilt and nothing is locked in a database.

| Entity | Fields |
| --- | --- |
| Cycle (v1.1) | id, name, build, caseIds |
| Session (one run) | id (UUID, also the Jira run marker), runNumber, cycleId, retestOf, startedAt (UTC), utcOffset, finishedAt, activeDuration, tester, jiraAccountId, environment, sourceFile, jiraKey, overallResult, overrideReason, stopReason, firstExportResult, reportVersion, uploadIds (attachments, comment), appVersion, schemaVersion |
| Environment | os, screen, locale, baseUrl, build, commitSha, testAccount, testAccountRole, region, currency, featureFlags, browser, browserVersion, viewport, zoom, emulatedDevice, dpr, userAgent, networkThrottling, testData, testDataReset |
| TestCase | caseId, title, preconditions, postconditions, priority, jiraKey |
| Step | index, stepId, text, expected, testData, stepData (key-values), actual, status, blockedCategory, reason, note, added (unplanned step), startedAt, finishedAt, pauses, defectKeys, attempts |
| Attempt | stepId, number, status, actual, startedAt, finishedAt, evidenceIds |
| Evidence | id, stepId, attempt, file, kind (screenshot, file, api, console), capturedAt (UTC shutter time), utcOffset, monotonicMs, mode, displayId, rect (physical px), scale, width, height, sha256, imported, importSource, fileTime, fullPage, removed, excludedFromUpload |
| Event | seq, type (runStarted, capture, status, attempt, focusChanged, tabSwitched, displayChanged, clockChanged, removed, exportDone, uploadDone), utc, utcOffset, monotonicMs, payload |
| ApiCall (S7) | requestId, tabId, openerTabId, frameId, method, url, status, startedAt, duration, requestHeaders, requestBody, responseHeaders, responseBody, serverDate, correlationIds, clockOffsetMs, redirectChain, preflightOf, fromCache, initiator, captureMode (debugger \| page-hook), maskedFields, truncated |

Output layout for one run (names follow Configuration: Output folder and file names):

```markdown
Testmate QA Evidence Results/
  2026-12-18/
    TC-014/
      session.jsonl
      manifest.json                     # checksums (S3)
      TC-014_Place-an-order-as-a-guest_Failed_2026-12-18_1441.docx
      TC-014_Place-an-order-as-a-guest_Failed_2026-12-18_1441.pdf
      TC-014_Place-an-order-as-a-guest_Failed_2026-12-18_1441_v2.pdf   # after a re-export
      images/
        step-{stepId}_1.png
        step-{stepId}_2.png
      files/
        step-{stepId}_api-1.json        # S7
        step-{stepId}_console.txt       # S7
        run.har                         # S7, chosen calls only
```

Write safety: each event is appended to `session.jsonl` and flushed to disk (`F_FULLFSYNC` on macOS, `FlushFileBuffers` on Windows) before the bar accepts the next action; images are written to a temp file, hashed, flushed, then renamed. Files in the output folder are written once and not rewritten, which avoids cloud-sync conflicts. One writer per run: only one app instance runs (`tauri-plugin-single-instance`); a second launch brings the open window forward and exits (F12-2). An export crashed before its manifest is never left behind: the in-progress marker names the run, a retry reuses that folder (no `_2`), the next start finishes an export that crashed after `exportDone`, and Verify checks the marker first ("This export didn't finish") (F12 P2-4).

### Browser-ready from the first sprint

The browser edition ships last, but these rules apply to every line of the desktop build, so the browser edition reuses the core instead of rewriting it:

1. **One shared core library** holds everything that is not OS-specific: importers, run model, overall-result rule, event log, report model, DOCX and PDF writers, checksums, masking, and the Jira client. It makes no direct OS calls.
2. **Two build targets from day one.** CI builds the core for desktop and for WebAssembly on every commit, and runs the core’s unit tests on both. A change that breaks the browser build fails CI.
3. **OS-specific parts sit behind 5 host interfaces** with one implementation per host: Capturer (ScreenCaptureKit, Windows capture, browser tab capture), Storage (file system or OPFS in the browser), Secrets (keychain, or desktop pairing and a scoped token in the browser), Hotkeys (global or browser shortcuts), Notifications.
4. **One UI component set** used by the desktop window and the extension side panel; screen-specific layout only where the host differs.
5. **Same file formats everywhere:** session event log, manifest and report, versioned (S9), so runs move between desktop and browser edition.
6. **Host feature flags:** features a host cannot offer (desktop capture in the browser, for example) are turned off by flag, not by separate code paths.
7. **The S7 companion extension is the browser edition’s starting point:** it is built in the same repository on the same core, and grows into the browser edition in the last phase.

## F. API and console evidence (S7) detail

An API call that already happened can only be attached without a reload if it was being recorded, so recording starts for the tab under test when the run starts. On Fail, the tester picks from what was recorded; nothing in the page is reloaded or changed.

How it works:

1. The tester installs the Testmate companion extension for Chrome or Edge once from the folder Testmate copies it to (Load unpacked); it connects by itself, with no code to type. It talks to the desktop app through native messaging, which works on both macOS and Windows.
2. When a run starts, Run setup’s “Tab under test” dropdown picks the tab (default: the active tab). Recording covers that tab, every tab and popup opened from it (cross-domain redirects, 3-DS popups, the return to the merchant), its service workers and its cross-origin iframes. Tab switches are logged.
3. The extension keeps no buffer. Each call’s body is fetched as soon as loading finishes (`Network.getResponseBody`), masked, and streamed to the desktop core’s ring buffer: 500 calls or 50 MB, memory only, cleared at run end. Images, fonts, CSS and scripts are skipped by default; fetch and XHR calls, page loads and WebSocket handshakes are kept.
4. On Fail, the Fail panel’s API calls tab lists failed calls from the last 60 s, then the 5 most recent (spec in Screens and UX).
5. Search filters the whole buffer as the tester types: URL, method, status (“500”, “4xx”), GraphQL operation name, and request or response body text. Search runs on masked text only.
6. The tester selects one or more calls, checks the preview, and attaches them. Each call is saved as `step-{stepId}_api-K.json`. The run also gets a HAR 1.2 file with only the chosen calls; masked values are flagged `_masked`, and the file is schema-checked in CI and import-tested in DevTools. Console errors from 30 s before to 5 s after the failure are saved as `step-{stepId}_console.txt`.
7. The report adds the API evidence table and console excerpt to the step, inline (Report layout; an option to leave them out is Later). A bug logged with S2 includes the same files.
8. Time: the extension records browser wall time, and the browser-to-core clock offset is measured when the extension connects. Calls show relative to the nearest image (“−1.8 s before Fig 3.2”), and the server `Date` header is kept beside local time.

### Native messaging setup and hardening

- The `testmate-nm-host` binary is registered for Chrome on macOS in `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/` and for Edge on macOS in `~/Library/Application Support/Microsoft Edge/NativeMessagingHosts/`.
- On Windows it is registered under `HKCU\Software\Google\Chrome\NativeMessagingHosts\<name>` and `HKCU\Software\Microsoft\Edge\NativeMessagingHosts\<name>`.
- `allowed_origins` lists the extension's fixed ID (a `key` in its manifest keeps the unpacked ID stable across updates).
- The portable zip registers the host from Settings → API evidence → Connect browser.
- Where policy sets `NativeMessagingUserLevelHosts=false`, an HKLM install is used.
- **Transport:** a per-user named pipe on Windows (ACL for the current user only) or a Unix socket with mode 0600 on macOS.
- **Session secret:** created by the core at each app start and written to a per-user file (0600, or a per-user ACL on Windows) that the host hands to the extension; every message carries an HMAC made with it, and messages without a valid HMAC are dropped.
- **Peer check:** the core accepts a pipe or socket client only if it runs as the same OS user (macOS: peer uid on the 0600 socket; Windows: a pipe DACL that grants only the current user's SID, plus a client-owner check, and the host checks the pipe server's owner before sending). Builds are unsigned, so there is no binary-signature check; other processes of the same user cannot be kept out.
- **Schema validation:** every message is validated against the IPC contract (Appendix E) before use; unknown types and fields are rejected.
- **Size caps:** 1 MB per message, larger payloads chunked; 50 calls per batch; bodies cut at 1 MB.

| Capture method | Gets | Limits |
| --- | --- | --- |
| Debugger mode (Chrome DevTools Protocol through the extension’s debugger permission) | Every request and response body, console output, timings, device emulation settings. Auto-attach (`Target.setAutoAttach`, flat) covers service workers and cross-origin iframes, including payment and 3-DS frames; each popup is attached on its own | The browser shows a “started debugging this browser” bar. Works with DevTools open (verify). `debugger` is an optional permission requested at run start (verify). Blocked by policy `DeveloperToolsAvailability=2`, which falls back to the page hook |
| Page hook (wraps fetch and XMLHttpRequest in the MAIN world at document\_start, all frames, `match_origin_as_fallback`) | Most API calls and bodies, no browser bar. Evidence is marked “captured by in-page hook” | Streamed bodies are metadata only; console limited to `console.*` and `window.onerror`; misses calls from service workers |
| Local proxy (later, for desktop and mobile apps) | All HTTP traffic from any app | Needs a trusted local certificate and usually IT approval |

Working recommendation: debugger mode by default, page hook as the fallback, proxy after v1.0. Spike SP-10 confirms this.

**Masking** runs before truncating. It covers headers, the URL query, form-urlencoded bodies, multipart bodies (part names, filenames and sizes only), JSON at any depth including GraphQL variables, every HAR field, and console text. Default names (`network.mask`): `Authorization`, `Cookie`, `Set-Cookie`, API-key headers and any field whose name contains token, secret, password, otp, card, cvv, cvc, pan, expiry, upi, iban, account, email, phone or address, matched as whole tokens (network addresses such as `ipAddress` excepted). Value detectors also catch JWTs, Bearer values, emails (any script, including IDN), phone numbers, UPI IDs and Luhn-valid card, mod-97 IBAN, PAN and Verhoeff Aadhaar numbers (12 digits unspaced only when Verhoeff passes; an unspaced Indian mobile only with +91, 91 or 0, or under a phone name; a bare 10-digit number is never masked); the extension flags what kinds were masked in `_maskedReasons`. Also masked (F11 review, 19 Dec): the query and fragment of any web address inside text or headers; session IDs (`session_id`, `JSESSIONID`, `PHPSESSID`, `connect.sid`, `sid`); the OAuth `code` next to `state`, on a callback path or in a token request (form or JSON); signed-link and credential names (`X-Amz-Signature`, `X-Amz-Credential`, `sig`, `signature`, `credential`, `auth`, `accessKey`, `privateKey`, `csrf`, and `key` in query strings, forms and headers); `{name, value}` and `[name, value]` lists; personal data used as a JSON key or query name (the key becomes `•••`, and `_masked` paths never carry it); base64-encoded JSON; XML elements and HTML form fields with sensitive names; the tab title. Masking never changes values it does not mask: numbers keep their exact digits. Correlation IDs (`network.correlationHeaders`) are never masked. Binary bodies are stored as type and size only. Files still go through the pre-upload privacy check (M10).

### F1. S7 edge cases

All rows are tagged v1.0 (S7 rule in Release plan and gates).

| ID | Case | Behaviour | Release | Priority | Parent AC | Test level |
| --- | --- | --- | --- | --- | --- | --- |
| EC-S7.01 | Extension not installed or not connected | Fail panel shows Connect browser; images work as before | v1.0 | P1 | AC-S07.1 | E2E |
| EC-S7.02 | Run started after the page loaded | Calls before recording are not available; the panel says “Recording since 14:32:05”. Tip in Run setup: start the run before opening the app | v1.0 | P2 | AC-S07.1 | E2E |
| EC-S7.03 | No API calls recorded yet | “No API calls recorded on this tab” with the tab name, and Pick another tab | v1.0 | P2 | AC-S07.1 | E2E |
| EC-S7.04 | Search finds nothing | “No calls match ‘checkout’ in 240 recorded calls”; Clear button | v1.0 | P2 | AC-S07.1 | Unit |
| EC-S7.05 | Same endpoint called many times (polling) or GraphQL on one URL | Grouped by path or by operation name, with a count (“×14”); each call still selectable | v1.0 | P1 | AC-S07.1 | Unit |
| EC-S7.06 | Call still pending at Fail | Shown with a spinner; attached when it completes, or at Finish run with “no response” | v1.0 | P1 | AC-S07.1 | Integration |
| EC-S7.07 | Redirect chain | Shown as one entry with the chain inside | v1.0 | P2 | AC-S07.1 | Unit |
| EC-S7.08 | CORS preflight (OPTIONS), status 0 or net::ERR\_FAILED | The preflight is grouped under its call; a failed call is linked to its console error | v1.0 | P1 | AC-S07.1 | Integration |
| EC-S7.09 | 304 or memory cache | Marked “from cache” | v1.0 | P2 | AC-S07.1 | Unit |
| EC-S7.10 | gzip or brotli body | Decoded; both sizes shown | v1.0 | P2 | AC-S07.1 | Unit |
| EC-S7.11 | Multipart body | Part names, filenames and sizes only | v1.0 | P1 | AC-S07.N1 | Unit |
| EC-S7.12 | Body over 1 MB | Cut at 1 MB; search says “within first 1 MB” | v1.0 | P2 | AC-S07.1 | Unit |
| EC-S7.13 | 401 then token refresh, in a loop | Collapsed into one group and flagged | v1.0 | P2 | AC-S07.1 | Unit |
| EC-S7.14 | Tab or popup opened from the tab under test (link, noopener, middle-click, cross-domain redirect, 3-DS popup, return to the merchant) | Recorded; tab switches logged | v1.0 | P0 | AC-S07.2 | Integration |
| EC-S7.15 | Single-page app route change | Divider in the list at each route change | v1.0 | P2 | AC-S07.1 | E2E |
| EC-S7.16 | Iframes and service workers | Recorded through auto-attach; the page hook misses service workers | v1.0 | P1 | AC-S07.1 | Integration |
| EC-S7.17 | WebSocket | Handshake plus the last 50 messages before Fail | v1.0 | P2 | AC-S07.1 | Integration |
| EC-S7.18 | sendBeacon and server-sent events | Recorded as calls; SSE keeps its last messages (verify count) | v1.0 | P2 | AC-S07.1 | Integration |
| EC-S7.19 | Buffer full | Oldest calls dropped first; the status line shows how many were dropped | v1.0 | P1 | AC-S07.1 | Unit |
| EC-S7.20 | Tab navigated or closed | Buffer kept for the run; recording follows the new page in that tab | v1.0 | P1 | AC-S07.1 | Integration |
| EC-S7.21 | DevTools device emulation on | Device, viewport, DPR and user agent are read from CDP into the environment; Capture offers “Capture viewport only” | v1.0 | P1 | AC-S07.1 | Integration |
| EC-S7.22 | Seeded personal-data corpus | 0 unmasked values | v1.0 | P0 | AC-S07.N2 | Unit |
| EC-S7.23 | Full page requested while not connected | Normal capture; the report marks the image “not full page” | v1.0 | P2 | AC-S07.1 | E2E |
| EC-S7.24 | Message without a valid HMAC, or from another OS user | Dropped and logged; the extension reconnects with the current secret | v1.0 | P0 | AC-S07.1 | Integration |
| EC-S7.25 | Browser on another machine (RDP, Citrix) | Not supported; the Test call fails with a message | v1.0 | P2 | AC-S07.1 | Manual |
| EC-S7.26 | Firefox or Safari | Not supported in v1; Firefox later as a WebExtension | v1.0 | P2 | AC-S07.1 | Manual |
| EC-S7.27 | Native desktop or mobile app | Not covered by the extension; proxy mode later; S4 attach file still works | v1.0 | P2 | AC-S04.1 | Manual |
| EC-S7.28 | Company policy blocks extensions | Images only; IT guide for force-installing the extension by policy | v1.0 | P1 | AC-S07.1 | Manual |

## G. Engineering deep dive: spikes

SP-01 to SP-08 and SP-10 to SP-12 run before any MVP code and decide the Stack chosen gate; SP-09 runs before v1.1; SP-13 and SP-14 run before the browser edition. Each has a pass condition, so the stack decision rests on results rather than preference. SP-11 runs with SP-08, then on every commit.

| Spike | What it proves | Pass condition |
| --- | --- | --- |
| SP-01 macOS capture | ScreenCaptureKit full, region, window and every-monitor capture on macOS 13 (through SCStream; SCScreenshotManager needs 14), 15 and the latest, with mixed scaling and HDR; own windows excluded; permission kept across a signed update | Every case passes; re-prompt behaviour documented |
| SP-02 Windows capture | Windows.Graphics.Capture, DXGI and GDI fallbacks on Windows 10 and 11, x64 and ARM64, RDP, Citrix and elevated windows; capture border and window exclusion checked | Works, or fails with a clear message, in every listed setup |
| SP-03 Hotkeys and non-activating bar | Default hotkeys on all 9 tier-1 keyboard layouts and conflict detection on both OSes; NSPanel on macOS, WS\_EX\_NOACTIVATE and WebView2 on Windows; behaviour in full-screen remote sessions. Mac laptops send media keys from the function row unless Fn is held or “Use F1, F2, etc. keys as standard function keys” is on; many Windows laptops do the same with an Fn lock | No default types a character on any tier-1 layout; focus held in 50 clicks; the defaults, or the alternative set offered at First launch, work with the function row in media mode on a MacBook and on 3 Windows laptop brands |
| SP-04 Report pipeline | 50 images with CJK and right-to-left text to DOCX and to PDF through Typst; files open in Word, LibreOffice and Acrobat; fonts subset and embedded; PDF/A-2b + PDF/UA, and tagged PDF/A-2a if proven. Same engine as SP-11 | Under 10 s and under 50 MB; veraPDF passes |
| SP-05 Session store | Forced kills and power cuts, OneDrive and iCloud folders, antivirus locks | 0 lost captures in 1,000 kills |
| SP-06 Jira | Cloud with classic and scoped tokens (site URL and gateway URL) and Data Center 9 and 10: attach, comments in both formats, permissions, create metadata, link types, size limits, the `testmate-run:<uuid>` comment search and the `testmate-<uuid>` label search, through a PAC proxy with authentication and a TLS-inspecting proxy | Every call passes; retries never duplicate a comment, attachment or bug |
| SP-07 Packaging | Signed and notarised universal DMG; signed per-user MSI and portable zip; Homebrew and winget manifests; installer size and idle memory measured, then fixed as targets | CI build matrix green |
| SP-08 Stack comparison | SP-01 to SP-04 built in Tauri and in Electron (Java only if its DOCX output is clearly better) | Scored comparison sheet |
| SP-09 Plugins (before v1.1) | A sandboxed WebAssembly importer with limited permissions; binary size; API versioning | Go or no-go |
| SP-10 API evidence | Companion extension in Chrome and Edge: debugger mode vs page hook, auto-attach to service workers, iframes and popups, response bodies, console, masking, native messaging on both OSes, a 500-call buffer | 100% of bodies kept for 500 calls; 0 unmasked values in the seeded secret and personal-data corpora; page overhead under 5% CPU and under 50 MB; works with DevTools open |
| SP-11 Browser readiness and PDF in WebAssembly | The shared core builds for WebAssembly, imports a sample Excel file and writes a DOCX and a Typst-in-WASM PDF with CJK and right-to-left text inside the side panel; the same unit tests pass on both targets | Both builds green in CI before the first MVP feature is merged; PDF passes veraPDF; WASM + fonts under 15 MB; 50-image report under 20 s in the side panel |
| SP-12 Native host install | Per-user and per-machine install, portable zip, Chrome and Edge, policy `NativeMessagingUserLevelHosts=false`; session secret, peer check and schema validation | Connects on 4 browser/OS pairs; IPC refuses other users and unsigned clients; clear error when blocked |
| SP-13 Jira auth for the browser edition | Desktop pairing proxy, scoped token typed by the tester, OAuth 3LO with a PKCE public client | A secret-free path exists, or 3LO is dropped |
| SP-14 Browser durability | Side panel and extension killed during a run | 0 lost events in 1,000 kills; an exported zip opens on desktop |

## H. Test strategy for Testmate itself

A tool that produces test evidence must not lose or alter evidence, so testing weighs most on capture, saving, checksums and upload, on real Macs and PCs.

| Level | What is tested | How |
| --- | --- | --- |
| Unit | Importers, overall-result rule (every status combination), checksums and manifest, file-name tokens and cleaning, config merging, masking rules, stamp rules | Property-based and fuzz tests on importers |
| Contract | Jira calls: 401, 403, 404, 413, 429, 5xx, slow responses, connection dropped mid-upload, marker and label searches | Recorded response stubs in CI; nightly run against sandbox sites |
| Integration | Capture on each OS, native messaging with the extension, IPC hardening | Real hardware, not virtual machines |
| End to end | Full run from import to export, with and without upload | WebDriver on Windows; a test API plus a scripted manual pass on macOS |
| Output | DOCX structure, PDF validity and accessibility, page rendering | XML checks, veraPDF, rendered-page image diff |
| Soak | Crash recovery and memory | Kill at 1,000 random points; 8-hour run for leaks |

**Test matrix.** Tier 1 (must pass fully): macOS 13 and the latest on Apple silicon; the latest Intel-supported macOS on an Intel Mac; Windows 10 22H2 x64 and Windows 11 x64; scaling 100, 125, 150 and 200%; two monitors with mixed scaling; a standard user without admin rights; the 9 keyboard layouts US, UK, DE, FR, ES, PL, CS, HU and JP; a MacBook and 3 Windows laptop brands with the function row in media mode. Tier 2 items (listed in Security and privacy) are smoke-tested. Also smoke-tested: RDP, Citrix and Azure Virtual Desktop; a monitor left of or above the main one; non-ASCII user name; OneDrive folder redirection; endpoint security (Defender and one other); a TLS-inspecting proxy.

**Browser edition matrix.** Chrome and Edge, each on stable, extended stable and the minimum version (the side panel API needs Chrome 114); several profiles, incognito and guest; multiple windows; policy `DeveloperToolsAvailability=2` and extensions blocked by policy; side panel closed mid-run; Memory Saver tab discard; storage quota reached; downloads blocked or “Ask where to save” on; pages that cannot be captured (chrome://, Web Store, PDF viewer).

**Jira test sites.** Two Cloud developer sites with company-managed and team-managed projects, attachments off on one, a small attachment limit, a Bug type with required custom fields, a user without attach permission, an issue moved to another project, and SSO enforced. Data Center on a trial instance from v1.1.

**Test data kept in the repo.** Excel files with several sheets, a header on row 4, merged cells, hidden rows, .xlsm, .xls, password protection, formulas without cached values, auto-dated IDs, leading zeros, cells starting with =, 5,000 and 50,000 rows, a 2,001-character cell, CJK, Arabic and emoji text, duplicate IDs and a missing required column. CSV with ; separators, BOM, UTF-16, CRLF and quotes in fields. Text files with steps lacking =>, two @jira tags and broken numbering. For S7, recorded Demo Store pages with REST, GraphQL, WebSocket, popups and failing calls, plus the seeded secret and personal-data corpora.

**Highest-risk test cases (RK-01 to RK-15)**

| ID | Test |
| --- | --- |
| RK-01 | Kill the app while it writes the event log; Resume restores every image. |
| RK-02 | Region capture across two monitors with different scaling gives correct pixels. |
| RK-03 | Capture on a monitor left of or above the main one. |
| RK-04 | Screen Recording permission revoked mid-run: clear refusal, nothing lost. |
| RK-05 | Hotkey inside an RDP or Citrix session, and on a laptop with the function row in media mode, behaves as documented, never silently. |
| RK-06 | The bar never appears in full, window or region captures at 200% scaling. |
| RK-07 | An image changed after export fails the checksum check, and the manifest hash in the Jira comment proves it; with the stamp on, the original PNG still matches its hash. |
| RK-08 | Network drops mid-upload, then Retry: one attachment, one comment. |
| RK-09 | Upload to the site with a small attachment limit follows the fallback order. |
| RK-10 | Log bug where the Bug type has required custom fields; a retry after a timeout creates no second bug. |
| RK-11 | The Jira token never appears in logs, config, session files or crash output. |
| RK-12 | The 50,000-row and malformed Excel files: bad rows listed, no hang. |
| RK-13 | CJK, right-to-left and emoji titles in file names and report content; the Settings preview equals the written path. |
| RK-14 | Overall result for every combination of the five step statuses. |
| RK-15 | On Fail, the last 5 API calls show without a page reload, search finds a call by response text, and secrets and personal data are masked in the attached file. |

## I. Traceability

Every requirement, edge case and test carries a stable ID that is never renumbered.

| Item | ID format |
| --- | --- |
| User story | US-01, US-02 … |
| Metric | MET-01, MET-02 … |
| Screen | SCR-01 … SCR-09 |
| Acceptance criterion | AC-M01.1 (positive), AC-M01.N1 (negative); AC-M13.R1 … R10 for M13; AC-S07.1 for Should features |
| Edge-case row | EC-\<section>.\<row>, for example EC-4.05; EC-S7.xx for the API evidence table |
| Spike | SP-01, SP-02 … |
| Risk case | RK-01 … RK-15 |
| Non-functional requirement | NFR-\<area>-NN |
| Test | T-\<level>-NNNN, where level is UNIT, CON, INT, E2E or MAN |

Every EC table has the columns ID, Release, Priority, Parent AC and Test level.

- Each AC has at least one positive and one negative test.
- Each EC row points to a parent AC; each RK case maps to at least one EC row or AC.
- Tests are tagged with the IDs they cover.
- CI builds the traceability matrix and fails on unknown IDs or untested P0 and P1 rows.

## Sources

- The earlier in-house prototype and its feature notes (not published)
- Testmate QA Evidence clickable prototype (`prototype/index.html`) with the flow video `prototype/testmate-qa-evidence-flow.mp4`
- [Capture for Jira – Atlassian Marketplace](https://marketplace.atlassian.com/apps/306183/capture-for-jira)
- [Xray Exploratory App – Xray blog](https://getxray.app/blog/upgrade-your-test-strategy-with-the-xray-exploratory-app)
- [Pasting screenshots as Xray step evidence – Atlassian Community](https://community.atlassian.com/t5/Jira-questions/xray-screen-shot-extension-issue/qaq-p/1074080)
- Market facts above come from web search results on 2026-12-18; standards and Jira API details are from general knowledge and will be checked in the deep dive.

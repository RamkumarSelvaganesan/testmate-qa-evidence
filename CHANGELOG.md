# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

Four batches since the last release, newest first. Each batch is grouped by type, then by feature area.

### AI apps over MCP (section L, Dec 2026)

#### Added

- **Settings → AI apps** (off by default): Let AI apps use Testmate, allowed apps (Remove, Allow), Ask about new apps again, a **Pause AI apps** key and Resume, and **Connect an AI app** with setup text for Claude Desktop (`.mcpb`), Claude Code, VS Code, Cursor, Codex and Gemini CLI.
- **`--mcp`**: the app itself runs as an MCP server on standard input and output (protocol versions 2025-06-18, 2025-11-25 and 2026-07-28). 15 tools (status, cases, runs, run get, API call summaries, start, capture, add step, set status, finish, export, verify, case from text, Jira upload and bug prepare) and 2 prompts (`run_test_case`, `log_failed_step`).
- **Consent:** one prompt at a time, in the main window or on the bar, for a new app, each run an app starts, and an app's control of a run. Allow works only after 1 second; "Not now" is not remembered; 3 refusals in 10 minutes stop the asking; **More time** adds 45 seconds.
- **Review:** results set by an AI app show "not confirmed" until you confirm or reject them. The AI app activity list shows what apps did and what was refused. An AI app can't finish or export a run with unconfirmed results. If you export anyway, the report marks them "not confirmed".
- **Report markers:** each AI-app result says "confirmed in Testmate" or "NOT confirmed in Testmate", AI-app screenshots say so in the caption, and an Agent actions table ends the report.
- **One-click install:** **Add to VS Code** and **Add to Cursor** open the app's own install screen with the same setup as Copy JSON. After Copy, Testmate says where to paste and what to ask the app to check it works.
- **Home** shows "● AI apps on" with who is connected and **Pause** / **Resume** while AI apps are allowed.
- **Review:** **Next to check** goes through unconfirmed results one by one; **Confirm all…** lists each step with "no screenshot" and the AI app's note.
- **Busy refusals are told to the tester:** when an AI app asks to open a Jira check or Log bug while you are busy, you see who asked and what to do, and nothing opens.
- **Agent cases:** AI apps can add test cases to `Agent cases.md`, marked "Written by AI app".
- `server.json` for the MCP Registry (not published yet), and an `mcp-conformance` CI job with the MCP Inspector.

#### Security

- The AI-app socket (macOS, 0600 in a 0700 folder) or pipe (Windows, user-only DACL, remote clients refused) exists only while the setting is on. Each call is one connection with an HMAC-SHA256 challenge and response; the secret is new each time AI apps are turned on, and both are deleted when they are turned off.
- The `--mcp` process checks that the server is this Testmate running as this user. The app checks that the client runs as this user.
- AI apps never get screenshots, API call bodies, report files, file paths, the OS user name, or the Jira site, email or token. Results are scrubbed and capped in size, and calls are rate-limited.
- Confirm, Reject, Confirm all and Export anyway can only come from the tester. AI apps can't delete, change settings, upload to Jira or create a bug.
- AI-app settings live in `agents.json` and are user-only: no `testmate.yml` or `--config` can change them. A damaged `agents.json` turns AI apps off.

#### Fixed

- **AI apps, MCP error results:** a refused call no longer puts `{code, text}` in `structuredContent`, which MCP clients check against the tool's output schema (the MCP Inspector failed the call). The code now leads the text (`bad_input: …`) and is in `_meta`.
- **Windows:** the MCP folder narrowed from an older folder has exactly one entry for the current user (an inheritable generic-rights entry was split in two).
- A wrong tool input (wrong type, out of range, unknown key, empty text, a cursor Testmate didn't give) is now a tool error the AI app can read and fix, "Wrong input: limit must be from 1 to 50. …", not a protocol error.
- `run_capture` says what to do when screen recording is off ("Testmate can't take screenshots on this computer. …") or no region is saved, instead of "Testmate hit an error".
- The `.mcpb` file can be saved when Testmate runs from `~/Applications` or another install folder; the file starts the app from where it is.
- Tool schemas use only standard JSON Schema formats.
- "AI app" replaces "AI agent" and "Agents" in Review, the report and AI-app messages, and counts of one read "1 result", "1 screenshot", "1 step is".
- VS Code setup: Copy JSON now gives the `mcpServers` entry for `~/.copilot/mcp-config.json`, VS Code's current place for a user server. After Copy, VS Code and Cursor get their own next step.
- The bar's "wants to control this run" row shows app names such as "Visual Studio Code" in full at 480 px; the countdown moved under the name.
- Below 720 px wide, toasts no longer cover the header buttons.
- A pending Jira open requested by an AI app could stay stuck after an error and make later requests look busy; each request is now tracked by its own id and always cleared.
- Windows: Verify shows file paths with single backslashes, and a write that fails on a full disk is rolled back.
- `run_capture` tells the AI app when the saved region no longer fits any screen (`region_off_screen`), not that no region is saved.
- VS Code Copy JSON includes `"tools": ["*"]`, as VS Code's own examples do.
- On Windows, setup rows name files as `%USERPROFILE%\...`, not `~/...`, and the Downloads check uses the Windows profile folder even when Git Bash sets `HOME`.
- The full-size viewer says when a file is not a PNG screenshot instead of calling it missing.
- The app is about 750 KB smaller: image previews read only PNG, and the event log has one decoder. Two tests keep these from coming back.
- Reject in Review now also puts back the tester's note and severity, not only the result. A note the tester wrote after the AI result stays.
- An AI app calling over the rate limit no longer writes one log event per refused call: one per app per minute.
- "Agent cases.md" stops at 500 cases or 1 MB, and an AI app is told so (`cases_full`); it also checks free disk space first.
- Turning AI apps off always deletes the socket and the secret, even when the settings file can't be saved.
- App ids in Settings → AI apps use the whole name hash, so a look-alike name can't take another app's row.
- Home folder and Jira email written percent-encoded in API call paths are scrubbed too.
- Windows: the AI-app pipe keeps listening after a client leaves early, and a second call at the same moment waits for a free pipe instead of failing.

#### Known limits

- Tested with a stand-in client and the MCP Inspector; real AI apps are not yet checked one by one.
- App names are not verified: any program running as you could use the connection once a name is allowed.
- The walkthrough video does not show AI apps.
- The `.mcpb` files start the installed app rather than carrying it. They pass the published MCPB validator (2.1.2, checked in CI); a later validator may ask for the program inside the file. If Claude Desktop won't open it, use **Copy JSON**.

### Feature review fixes (19 Dec 2026)

#### Added

- **Retest this case (F16):** the button reads "Retest this case", with "Starts a new run of all N steps, linked to this one." under it (F16-10). It asks for the build under test first (Cancel creates nothing), takes the tester from Settings and today's app version and OS, and is offered from Done and from the Review header of an ended run with a Fail or Blocked step. A retest says so in the bar (Retest tag), Review, Done, the Home row and the report cover ("Retest of: the run of … (Failed) · run ID …"). A Quick-run retest keeps the step names and shows each step's earlier screenshot as a reference only.
- **Review (F13):** a full-size screenshot viewer (← →, Esc, Remove inside); "Change overall result…" with a required reason (EC-7.03); a reason line with counts under the result that jump to the steps; "Overall result changed in Review: A → B".
- **Marking (F09):** "✓ Step 1 Pass" with Undo after every mark; the Undo key takes back the newest capture or mark; "All 5 steps marked." points to Finish; status chips carry a shape (✓ ✕ ■ ↷ ○) and Skipped has its own outline.
- **Done (F14):** both report file names, Open PDF and Open Word; Settings → Output gets Paper size (Automatic, A4, Letter).
- **Run setup (F05):** an Environment field, "From testmate.yml" under values from a file, and a line naming what the app records by itself (OS, screen, language and region).
- **Fail severity (F10-16):** an optional Severity (Critical, Major, Minor, Trivial; no default) in the Fail panel, reachable by keyboard. It is kept on the step in the run log (older runs open unchanged), shown in Review, printed in the Word and PDF step block with a "Fail severity: …" count above the summary, added to the Jira upload comment, and **Log bug in Jira** fills Priority from it by name (Critical → Highest, Major → High, Minor → Low, Trivial → Lowest) and says so; with no matching priority Jira's default stays and the form says that too (F19-14).
- **Fail panel keys and cues:** Cmd+Enter (Mac) / Ctrl+Enter (Windows) saves, with Shift for Save and stop run; the key is shown in the panel (F10-5). A visible "Expected: …" line (F10-6).

#### Changed

- **Finish asks when steps have no result:** "4 steps are not run. Finish anyway?" (F09-7), and in a Quick run "2 steps have screenshots but no result." with Mark Passed / Leave Not run (F04-8).
- **Review:** Fail, Blocked or Not run → Pass needs a reason; choosing the current status does nothing; Remove keeps your place in the card (F13-2, P2-1, F13-4).
- **Run setup:** every error shows at once under its field; a file with one case picks it; a typed Jira key is never replaced by a case pick (F05-1/3/4).
- **Save and stop run asks first:** "Stop the run? N steps not run yet become Blocked." with Stop run / Keep testing; Esc keeps testing (F10-4).
- **API calls are attached when the Fail is saved,** not at Attach: Cancel attaches nothing, picks are listed under the tabs with Remove, and calls already on the step are marked Attached and can't be added twice (F10-3, F10-8).

#### Fixed

- **Capture bar toasts no longer cover the step (owner report, F06-4 follow-up):** the "Saved" toast, warnings and the restore notice show in one line under the bar's buttons instead of over the step text, so the step, its expected result, the image count, Finish and the buttons stay readable. A toast takes the line first and the notice comes back after it; a long message ends with "…" and shows whole in its tooltip.
- **Final sweep (19 Dec 2026):**
  - Review → Removed: a deleted step is listed by its name ("Step: Open the cart"), not by the number it had when it was deleted, which went stale after other deletes and restores; a removed image's row shows a small picture of it (F13-13). The mock uses the backend's labels.
  - The `--config` notice and `config check` call the personal setting by its Settings label, "Hide Testmate from screenshots and screen sharing" (F21-5).
  - The Settings header ("✓ Saved", Back) stays in view while the page scrolls, so the Saved cue is seen after a change far down a tab (F21-7, F20).
  - The Jira upload comment of a retest says "Retest of the run of 18 Dec 2026, 14:05 (Failed) · run ID …" (F16-5).

- **Screen batch B (F04, F05, F09, F13, F14, F16 UI):**
  - A step name typed in the Quick-run bar is saved before a hotkey, Pass, ‹ or › acts (F04 P2-1); an unnamed step reads "Step N" (F04-1).
  - A fast double press of Pass marks one step; the bar moves to the next Not run step in one call (F09-2, F09-9). The pressed result button and the mark are announced (F09-4, P2-5); a panel opened from the Result menu returns to it (F09-5).
  - Run setup drops a defaults answer that arrives after a newer one, and fills only fields you have not typed in (F05-6).
  - Review: edit controls are off while the run uploads or exports and say why (F13-7); the last step's trash stays focusable with its reason (F13-8); a missing image file shows a placeholder (F13-9); the header and icon column no longer shift (F13-10/11).
  - Export: Review is locked while the report is written (F14-3); with no Trash, Keep has the focus (F14-5); the export questions are named for screen readers (F14-6); the PDF character warning sits above the buttons, once, with where it happens (F14-8).
  - Retest copied the earlier run's build, tester, app version and OS; it now uses the sheet's build and today's values, and refuses a run that is still active (F16 P2-3).

- **F10 Fail panel (UI):**
  - A note that could not be kept as a draft is no longer lost silently: the panel says "Could not keep your note: …", and Cancel keeps it open once so the text can be copied (F10-1). The box is marked required for screen readers (F10-23).
  - The cursor is in the text box when the panel opens (F10-2).
  - Esc or Cancel while a save is running no longer writes a stale draft that came back on a saved step (F10-22).
  - An empty required field is pointed out in the panel with focus and `aria-invalid`; Blocked says "Choose why the step is blocked." (F10-7).
  - If the Fail was saved but the run did not stop, the message says so and Stop run retries only the stop (F10-11).
  - Esc in an API call preview goes back to the list instead of closing the panel (F10-9).
  - Log bug: a chosen Priority (or any select field) was refused as "a value Jira can't take"; select values from the form are now accepted.

- **F12 crash-safe auto-save and Resume:**
  - A crash or power cut while a Tamil, Arabic or emoji note was being saved no longer hides the run from Home for good: every reader (Home, Resume, Review, delete, Open folder) now reads the log the same lenient way (F12 P2-1).
  - A run whose save file is damaged at the first line, empty or unreadable stays on Home as "Unreadable run · Can't open — damaged" with its screenshot count, **Show folder** and Delete; Resume says "This run can't be opened: its save file is damaged." instead of "The log does not start with runStarted." (F12-1).
  - The log repair keeps an event recovered from a torn line, so it is still there after the next restart (F12 P2-2).
  - The restore notice is in tester words ("Run restored after an unexpected close. 1 change could not be read and was skipped; everything else is back."), names a kept draft ("Your unsaved note on step 2 is kept."), uses the warning colour with **OK**, and stays on the bar and in Review until OK, through Pass, captures and Review edits, per run (F12-3, P2-3, F12-6, P2-6). A hotkey-in-use warning is added to it, not dropped (F12-8). A step with an unsaved note shows a **Draft** tag on the bar.
  - In forced colours (Windows High Contrast) the toast and the notice have a border (F12 P2-5).
  - A crash during an export no longer leaves a forgotten half folder: the retry reuses it (no `_2`), the next start finishes an export that crashed after `exportDone` but before the manifest, and Verify files on an unfinished folder says "This export didn't finish." (F12 P2-4).
  - Save errors no longer show the app-data path and "os error 13": "Couldn't save that change: no permission to write to Testmate's data folder. Nothing before it was lost. Try again." (F12-4). Disk full on a status, note or draft save says "Disk almost full: free some space, then try again. Nothing was lost." (F12-5).
  - A failed capture is written to the run log (`captureFailed`, EC-4.21).
  - Home lists runs in progress first, with "Step 3 of 5 · 2 screenshots · last saved 8:47 AM IST" (F12-7).
  - Only one Testmate runs: a second launch brings the open window forward, so two windows can never write the same run (F12-2, `tauri-plugin-single-instance` 2.5, MIT OR Apache-2.0).

- **F17 privacy check (UI side), F18 Jira upload and offline queue, F19 Log bug / Link bug:**
  - Queued uploads and bugs are bound to the Jira site and account they were checked for. After a change in Settings nothing is sent, not by the background retry and not by Retry now; Home shows "Not uploaded · other Jira site" with **Send to <new site>** (one click, then the privacy check again) and **Remove** (F17 P2-1).
  - The upload result marks "✓ Sent" only for files Jira got, lists what was left out, and names the fallback by the report that went (PDF or Word); after a 413 the same Word file is not sent again as "report only" (F17-5, P2-2, P2-3). The check names the site ("Uploading to QA-1 on your-team.atlassian.net"); API/console rows read "in the report" or "in the report and as a file"; the images zip size follows the image ticks (F17-4, F17-6).
  - Stop ends the file in flight at once and says what reached the issue ("Upload stopped. 1 of 2 files is on QA-1; no comment was added. Retry now sends the rest."). A partial upload stays on Home as **Not uploaded · stopped** and is never sent by itself; the queue item is written before sending, so a quit mid-upload ends the same way. The interactive Stop and each background pass have their own Stop flag (F18-3, F18-4, F18-13, P2-1).
  - A successful Connect (or saved token) sends "reconnect" items back to the queue; their row also has Retry now. Home reads the queue again when the background retry ran (event `jira-queue-changed`) and on Settings → Back, with a toast "Uploaded <run> to <key>" (F18-1, F18-2, F18-20).
  - The background retry re-reads each item under its busy guard, skips a run whose privacy check (or a bug whose form) is open, and keeps a job's own re-export in step with the item, so it is not stranded in "check again" (F18 P2-2, P2-3). Items recovered from a damaged queue file are saved at once (P2-4).
  - Error texts: a 5xx says "Jira had a problem (503). It tries again by itself." (not "can't reach"); 400/409/422 say "Jira refused the request (400): <Jira's reason>. Sending it again unchanged won't help." and are not retried; "Too large for this Jira site." has its full stop; an attachment 401 checks the token (`/myself`) before calling it too large (F18-5, P2-5, F18-15). A 429 wait shows "Jira is busy. Trying again in N s." and the progress reads "Uploading file k of n…" (F18-12).
  - Double clicks and held Enter open one check and one upload; `prepare(export: true)` exports once under the run's busy guard (F18 P2-6). A pasted issue link gives its key (F18-9). Copy link reports in its own line (F18-10).
  - Every upload comment carries Build, Base URL and Browser lines when known, and a retest's comment names the earlier run (F16 P2-2, F16-5).
  - Log bug says what happened: "Bug QA-124 created and linked to QA-1423.", "Found bug … from the last try …", "… This run has no Jira issue, so it is not linked." or "Bug QA-124 was created, but its files or link were not sent: …", with **Open QA-124 in Jira** (F19-1, F19-5). A partly sent bug is finished by **Finish sending** on Home, never created twice; the bug is queued before its create request, so a quit mid-create is finished at the next start by label search (F19 P2-1, P2-2).
  - Cancel in Log/Link bug never moves to the next step; only a created or linked bug follows the advance setting (F19-2). The preview no longer shows the tester's note twice (F19-3). Home names the step of a queued bug and Remove asks first (F19-4). The summary prefill is the first line of the actual result (F19-13) and is counted in UTF-16 units, as Jira does, in the UI and backend (P2-3). The issue type set in Settings wins over Bug/Defect (F19-9). The description preview has an **Include test data** switch and follows the ticked API files' correlation IDs; optional fields read "Jira default" (P2-4). A bug being sent in the background says so (P2-5).

- **F06 capture bar window + F21 screenshot protection:**
  - The bar no longer takes the keyboard from the app under test: on macOS it is a non-activating panel during a run (tauri-nspanel, free), one click is enough (`acceptFirstMouse`), and it shows over full-screen apps and on every Space; on Windows it is `WS_EX_NOACTIVATE` and is shown with `SW_SHOWNOACTIVATE`, including after each capture with protection off (F06-3, N1, N2, N3, F21 P2-4).
  - The keyboard goes back to the app under test after the Fail/Blocked/Skip panel (Save, Cancel, Log/Link bug) and after Esc in Focus bar mode; a focus ring shows in Focus bar and Result menu mode (F06-1, F06-2, N5).
  - The bar remembers where you put it (per monitor layout), comes back on screen within 1 s after a monitor is unplugged, and no longer jumps to bottom-centre around the Fail panel, which now grows upward from the bar (F06-12, N4, AC-M03.N1).
  - Bar window is 480 × 112 (was 120, AC-M03.1) (F06-6). Finish is #1a7a43, 5.37:1 (F06-5). High Contrast keeps bar outlines (N8).
  - The capture toast waits while the pointer or keyboard is on it and no longer covers the image count and Finish (F06-4). Bar errors stay until the next action or a click (N6).
  - Screen readers hear "Step 2 of 5, Not run" on each step change; the image count has a text name (N7).
  - Protection now applies before the first paint (`contentProtected` in tauri.conf.json, F21-3) and to the region overlay (F21-2).
  - Windows 10 builds before 19041 (1903/1909) can't exclude windows from captures: Testmate now hides its windows during each capture there (with the 50 ms settle wait), and Settings says honestly that Testmate still shows in screen shares on those builds (F21-1, P2-3).
  - One effective protection value (setting AND NOT the run override) for every window, capture and Settings save, so nothing undoes a run-only choice (F21 P2-2). A refused protection save puts the box back, so a second click sends the right value (F21-4).
  - Added on the bar: "Press Capture or ⇧⌘F8" on a planned step with no screenshot (F06-7); click or Enter on the step text shows the whole step (F06-8); **Try again** on the Screen Recording banner, which keeps "Step N/M" visible (F06-9).
  - Added: bar ⋯ **"Show Testmate in screen shares (this run)"** (F21-9): a temporary switch for a demo or a call; it resets when the run ends and is never saved. New commands `protection_override`, `bar_take_focus`; Settings view `protectionSupported`.

- **F14 Export Word + PDF/A + images (backend):**
  - Word page: images fit the text column (they ran 0.9 cm into the margin); margins are 2 cm on every side like the PDF (not docx-rs's 3.5 cm / 3 cm Japanese defaults); the East Asian layout flags that changed Latin spacing are gone; default font Calibri 11 pt; 1.27 cm tabs (F14-1, P2-4, F14-14).
  - Word file properties: title, author = the run's tester, created and modified = export time (were "unknown" and 1970). Nothing else personal (F14-2). Every picture has its own id and its caption as alt text (F14-13).
  - Paper size is a setting, `paperSize: auto | a4 | letter` (default auto: Letter for US, CA, MX, PH and other Letter regions of the run's locale, else A4). A step with a wide screenshot (wider than 1.4 : 1) gets landscape pages in both formats; cover, summary and checksums stay portrait (F14-11).
  - A step's first image shares the page with its heading: a tall image is shrunk to fit under the step text instead of leaving the heading alone on a page (P2-3).
  - Export errors say what to do: "Not enough disk space to export. Free about N MB…", checked before anything is written using the run's size (F14-20); "Testmate can't write to <folder>. Choose another folder in Settings → Output and reports."; "Fig 3.2 (step 3) was changed after capture… Remove it in Review to export the rest." (F14-4).
  - Image files are named `images/step-03_fig-3.2_<id>.png` (step and figure at capture, plus 8 hex digits). Old runs keep their names (F14-16).
  - When the PDF can't show some characters, the export result has one plain warning, `glyphWarning`: "Some text uses characters the PDF can't show; the Word report has them." (P2-5). PDF support for non-Latin scripts is Later (PRD EC-2.08, EC-8.07 updated).
  - Memory: the stamp is drawn in place on the decoded pixels, image workers follow a 256 MB budget, and originals are let go as soon as they are copied. 200 Retina images with the stamp: peak 1.11 GB → 730 MB; with JPEG 90: 680 → 370 MB and 1.6 → 1.1 s (P2-2). Export speed is unchanged otherwise.
  - JPEG 90 is kept per image only when it is smaller than the PNG, so the setting never makes a report larger (200-image PDF 53 → 33 MB) (F14-9).
  - PRD AC-M08.2 now describes the inline API and console design; the leave-out option is Later (F14-18).

- **F22 Command line:**
  - One parser for the whole command line (F22-1, P2-1, P2-2, P2-9): an unknown option (`-v`, `--verbose`, `--HELP`), an empty argument, a bare word, a file name, or extra words after a command (`--version --json`, `--help extra`) now print the reason and the usage on the error output and exit with 3. Before, most of these opened the app and a script waited forever. Only no arguments, `--config <file>` and macOS's `-psn_…` open the app. The browser host start is recognised first, so Chrome and Edge still start it.
  - `--config` (F22-2, F22-3): `--config=<file>` works; a missing value or a second `--config` is a usage error. A team file that is missing or can't be used is printed on the error output at start and shown on Home and in Settings as its own notice (`cliConfigError`), with the full path and the truth ("Team settings are not applied; your own settings are used."), instead of the user-file text in Settings only.
  - `verify --help`, `verify --version` and `verify ""` (F22-4, P2-10) print the verify usage (0), the version (0) or a usage error (3), instead of "not a run folder" (2).
  - Usage text (F22-5, P2-6): short program name, rows within 80 columns, then one `Full path:` line you can paste into a shell (single quotes; on Windows the exe and `testmate-verify.cmd` paths), plus a hint when macOS runs the app from App Translocation.
  - An echoed argument has control and bidi characters escaped and is cut at 60 characters, so it can't forge a line (P2-7). `/?` is help on Windows, and `testmate-verify.cmd` passes it through (P2-8).
  - Added `config check <file>` for IT (F22-8): checks a team settings file with the app's own reader and rules, without opening a window. One row per value (OK, Personal, Unknown, Invalid, Error, Empty, Note) with its line, then the verdict. Exit 0 no problems, 1 problems found, 3 usage.

- **F20 Settings and testmate.yml (security first; also F22 P2-3, P2-4, P2-5):**
  - Security: a shared file (project `testmate.yml` or `--config`) may set the report folder only as `~/…` or a folder inside its own folder. Full paths, network shares (`\\host\share`), `C:x`, `\x`, `..`, `~user` and a folder reached through a link are refused with a notice, and the tester's own folder stays. `~/QA evidence` in a team file now works (P2-1, F20-15, F22 P2-4).
  - Security: settings files are read safely: a project file that is a link, any file that is not a regular file (a pipe no longer freezes import or the app's start), and any file over 64 KB is refused whole with a plain message (P2-2, F22 P2-3).
  - Security: the trust dialog shows what the file changes, built from what was actually parsed: Settings labels and plain values, the report folder first in warning colours, refused values with the reason, a cloud-folder warning. The file's text is behind **Show file**. A key set twice, YAML anchors, aliases, tags, `?` keys and a whole-file `{…}` map make the file unused, so the text can't read differently from what applies (F20-6, P2-3). New dialog copy says the answer is remembered until the file changes and can be changed in Settings (P2-4).
  - Esc on the trust dialog decides nothing: Settings says "not used yet" with **Decide…**, and the next load asks again (F20-2). The answer can be changed later with **Stop using it** / **Use this file…** (F20-3). Trust buttons send one answer at a time (P2-5).
  - A run keeps the project file it started with: Resume after a restart and later exports use it again (if still trusted and unchanged); a Quick run uses none (F20-5).
  - A broken own settings file shows one message, not two contradicting ones; the wrong "saving a change writes a fresh file" suffix is gone (F20-1).
  - The report folder set by a shared file shows "Overridden by" and **Change…** is off (F20-4). A cloud-synced report folder shows a warning (EC-1.07, F20-11).
  - `run:` blocks are checked in project and `--config` files: unknown names give `run.<key>` notices, a `baseUrl` that is not http(s) or a bad value gives a notice; nothing is dropped silently (P2-6, F22 P2-5).
  - Notices and dialogs use Settings labels, never raw keys; a refused shared value says "your own setting is used", not "the default" (F20-7, F22 P2-4).
  - Reset says it resets hotkeys and your name, keeps Jira sign-in and writes `testmate.yml.bak`, and registers the hotkeys in force (defaults plus `--config`) at once (F20-9, F20-10).
  - The empty tester field shows "<user> (computer user)" (F20-8). The file name pattern saves once after an 800 ms pause and never again with the same value (F20-12). `--config` notices name the file, say to ask whoever manages it, and stay closed until the file changes (F20-13).
  - Mock in step with the backend: `:` refused, `{env}` accepted, Reset keeps the Jira fields, trusted project values merged into the view (F20-14). PRD: stamp date/time formats moved to Later, `stampClock` documented (F20-16).

- **UI batch A: F02 Home, F03 Import, F11 API tab (app side):**
  - Delete a run: the dialog names the report folder and its file count and drops zero counts; once **Move to Trash** is clicked ("Moving to Trash…") Cancel, the backdrop and Esc wait for the result, and an error stays in the dialog with the next step. Refused deletes (open, uploading, queued) show their reason; a partial delete removes the row and says where the reports are. "Recycle Bin" on Windows. An uploading run's trash icon is disabled. Focus moves to the next row after a delete (F02-1, F02-2, F02-11, P2-1, P2-5, P2-8).
  - Home: "Show all runs (N)" when there are more than 10 (`runs_all`, `AppState.totalRuns`); "Try the sample" on an empty Home; three or more notices fold into one line; row actions line up and wrap under the title at 200% zoom; "Remove from queue"; right-to-left titles are isolated in the dialog (F02-4, F02-5, F02-6, F02-8, F02-9, P2-3, P2-4).
  - Import: a file whose Title or Step column has another name opens **Which columns are Title and Step?** (and the sheet, for a workbook) and imports with those columns (`import_open {mapping}`, EC-2.04). Notes (such as duplicate IDs) and ignored text lines show with the skipped rows in one neutral, counted panel that folds when long; long case IDs no longer break the case list at 720 or 920 px; a file with no cases offers the sample files (F03-5, F03-6, F03-10, F03-17, P2-3, P2-4).
  - API tab: reads the real fields (recording time, browser and tab title, each call's time); says when recording stopped (with the time and the last tab) or could not start; names the real cause when no browser is connected and hides Attach then; the tester chooses which console entries go with the calls, errors pre-ticked (`api_console`, `api_attach.consoleIds`; `api_status` passes through `stopped`, `stoppedAt`, `lastTabs`, `tabChosenBy`) (F11-1, F11-2, F11-6, F11-7).

- **F15 Verify run and integrity checksums (security first):**
  - Verify never follows a link or opens a pipe, device or socket, for `session.jsonl` or any file: such entries are "Not a regular file" or "Not checked", whole-file reads are capped, and a FIFO no longer hangs the CLI or the app (P2-1).
  - File names are escaped everywhere (control, bidi such as U+202E and zero-width characters shown as `\u{…}`, flagged "Hidden characters in name"). The CLI prints rows, a separator, then the result block with the verdict as the last line, so a planted file name can't forge "All files are unchanged" (P2-2).
  - Check against Jira works on an auditor's computer: the issue comes from this machine's upload record, else from the folder's `session.jsonl` only when it verifies Unchanged. Only Testmate-shaped upload comments by the expected author count (earliest per version); a raised report version with no record is red "No matching upload for this report version", an older genuine export says "Matches an earlier version (vN), not the latest (vM)", and an edited record is not trusted. The matched comment's author and time are shown (F15-2, P2-3).
  - One verdict: "Files:" and "Jira record:" are separate labelled lines in a live region, and a Jira mismatch turns the Files line red (F15-1, F15-5). The file list keeps its height at 200% zoom (F15-3).
  - **Copy result** in the app, and the same block in the CLI: folder, check time (UTC), app version, run ID, report and manifest version, export time and version, the manifest SHA-256, counts and the verdict (F15-6, F15-15).
  - `manifest.json` records `appVersion`, `exportedAt`, `runStartedAt` and `runEndedAt` (UTC); older manifests still verify (F15-4, AC-S03.1). The `verify_run` answer's `manifestVersion` is now the manifest layout version, with `reportVersion` separate (P2-4).
  - Dotfiles and dot-folders are Extra files; `.DS_Store`, `Thumbs.db`, `desktop.ini` and `._*` are ignored only when name, size and format match (a 690 KB PDF named `Desktop.ini` is Extra). The manifest writer uses the same rule (F15-7).
  - New states "Can't read" (exit 2, was Missing) and "Name clash" (two names equal after Unicode normalisation, exit 1). An empty file list is exit 2 "nothing to verify"; a newer `manifestVersion` is refused clearly; a damaged manifest says "manifest.json is damaged or not from Testmate." (F15-9, P2-5, P2-7, F15-10, F15-12).
  - Separate path errors ("No folder at …", "… is a file, not a run folder.", "Can't open …: permission denied.", "No manifest.json in …"), with no app-only wording on the command line; the app's error state names the folder and has **Choose another folder…** (F15-8, F15-11).
  - **Cancel** while a check runs (`verify_cancel`) (F15-20).

- **F11 Browser extension (extension 0.1.2, extension side):**
  - Masking gaps closed: a token in the first `?parameter` of a web address inside a header or console text (`Referer: …/reset?token=…`) (F11-3); `#id_token=`, `#access_token=`, `#code=` and `#/route?token=` fragments (F11-4); `\"password\":\"…\"` in JSON logged as a string (F11-5).
  - Session IDs (`session_id`, `sessionId`, `JSESSIONID`, `PHPSESSID`, `connect.sid`, `sid`, `ASP.NET_SessionId`) and OAuth authorization codes (`code` next to `state`, on a callback path, or in a token request, form or JSON) are masked (F11-23, P2-6). `code` elsewhere (error or country codes) stays.
  - Signed links and credentials: `X-Amz-Signature`/`Credential`/`Security-Token`, Azure `sig`, `signature`, `credential`, `auth`, `accessKey`, `privateKey`, `client_assertion`, `X-CSRF-Token`, `Ocp-Apim-Subscription-Key`, and `key` in query strings, forms and headers (P2-2).
  - Form field lists `{"name":"password","value":…}` and `["password", …]` (P2-1); an email or phone used as a JSON key or query name is masked and never copied into `_masked` (P2-3); base64-encoded JSON (analytics `data=eyJ…`) is decoded and masked whole when it holds data (P2-4); accented, Hindi, Tamil and IDN emails are masked whole (P2-5); passwords and tokens in XML/SOAP elements and HTML form fields (P2-9); unspaced Aadhaar with a valid Verhoeff check and Indian mobiles with a +91/91/0 prefix (P2-11, owner decision).
  - The tab title sent to the app is masked (P2-7). Masked JSON bodies keep every digit of big IDs and the text of numbers such as `1.50` (P2-8).
  - A recording that stopped (debugging bar closed, Stop recording, tab closed) or never started (`attachFailed`, `noTab`) is reported with `stopped: true`, the time and the last tab, and the popup says why (F11-2).
  - Popup **Record this tab** (and **Record this tab instead** while another tab is recorded) picks the tab under test for the open run; the app is told who picked it (`tabChosenBy`) (F11-22, owner decision).
  - Console entries carry an `id` and `suggested` (errors true, warnings false) so the app can let the tester choose what to attach (F11-7, extension side).
  - Masking stays linear: 1 MB in about 3–25 ms.

- **F01 First-run pre-check (PRD M14):**
  - A new install is no longer blocked by "Results folder … does not exist yet": the folder is created for you, owner-only (0700 on macOS, as exports now do too) (P1, N6).
  - The pre-check checks the output folder set in Settings and your own hotkeys, not the defaults; free space is read on the results folder's drive (P2, P3).
  - A folder that can't be written has one button, **Choose folder…**, which saves another folder and checks again. A folder on an unplugged drive or a missing share says "The drive for … is not connected" (P18, N1, N5).
  - A failed fix shows its error on its row and the button becomes **Retry** (AC-M14.N1). The message after a fix stays until your next action (P5, P13).
  - A re-check that cannot run keeps the last result and says "Couldn’t check again. Try Check again." instead of an internal error (N3).
  - While a fix runs, Check again, Let's go and the other buttons wait; the pressed button keeps focus, and an older result never replaces a newer one. After a fix, focus returns to the same row (P24, N4).
  - Keyboard order on the "You're all set" card follows the screen (WCAG 2.4.3) (N2).
  - Dark theme: primary button text 3.08:1 → 5.83:1 and the tick icon now pass WCAG contrast (P7, P20).
  - At the 720 px minimum width, Required/Recommended stays visible on each row (P9).
- **F01 pre-check, changed:**
  - Warnings that don't block (low disk, a taken hotkey) show as one amber line on the "You're all set" card. Recommended rows are amber ("Low" for disk), never red (P4, P14).
  - Buttons say what they do: Choose folder…, Change keys (opens Settings → Capture; Back returns), Free up space (opens the OS storage settings), Get Chrome, Register, Set up extension, How to fix (P3, P6, P11).
  - "How to fix" for the OS row opens the public releases page instead of the private code repository (P6).
  - The OS label reads "macOS 15.2 · Apple silicon" or "Windows 11 (build 22631) · 64-bit" (P12).
  - The Screen Recording note is short ("Opened System Settings."); the row says what to do next (P8).
  - Faster start: start-up probes only the Required items (no hotkey registration, no browser lookup), and Let's go no longer probes again (P10).

- **F03 Import (backend):**
  - CSV files saved by Excel or Notepad load: UTF-8 with or without a BOM, UTF-16 ("Unicode Text", with or without a BOM) and Windows ANSI (Windows-1252). The separator (`,` `;` tab `|`) is found from the header row, and Excel's `sep=;` line is honoured (EC-2.07). `.txt`/`.md` files get the same encoding support.
  - Excel cells keep the text Excel shows (AC-M01.3, EC-2.10): `007` stays `007` for a number formatted `000`, percentages keep `%`, `#,##0.00` keeps its separators, and dates show as their cell format shows them (`1/1/2025`, `1-Jan-25`, `2:30 PM`; owner decision P2-10). The sheet is still read in one pass.
  - A missing Title or Step column names the file and the headers found and says which header to rename, with no mention of a mapping dialog that does not exist yet. The error keeps the code `missingColumn` in Rust for the later mapping dialog.
  - A repeated case ID further down loads as `TC-014 (2)` with a note instead of dropping its rows (EC-2.05). Text files with a repeated `# TC-…` heading get the same suffix (before, both cases had the same ID).
  - A password-protected workbook says "This workbook is password-protected. Save a copy without a password and import that." An old `.xls` renamed to `.xlsx` gets the `.xls` message, and a damaged workbook gets plain words instead of "Zip error … EOCD" (AC-M01.N2).
  - In `.txt`/`.md`, ordinary prose lines are ignored and counted (`ignoredLines`), not listed as bad rows (owner decision, F03-18).
  - Error and bad-row texts start with a capital. The `.xls` message says "Save As" once, and the unsupported-type message lists `.md`.
  - Workbooks: hidden and very hidden sheets are skipped, and the first visible sheet with a Title and a Step column is read; if none has them, the message lists every sheet checked with its headers (P2-2).
  - Headers that wrap onto two lines, use non-breaking spaces, or end with `*` or `:` are recognised (P2-5).
  - A UTF-8 file with a few bad bytes keeps its text: only those characters show as `�`, with a note naming the row (P2-6). Before, the whole file was read as Windows-1252 and every accented or Tamil title was garbled.
  - `.txt`/`.md` lose nothing silently (P2-1): `1.Open` and `+ step` are steps, a case heading with no steps is a bad row, and Markdown sub-headings such as `### Steps` inside a case are section labels, not cases.
  - `ImportView` carries `notes` (row 0 = the whole file, such as which sheet was read) and `ignoredLines` for the UI.
  - The header row is found among the first 20 filled rows, so a title row or blank rows above it no longer fail the file; a note says "Headers found on row N" (F03-13, EC-2.03).
  - `import_open` rejects with `{code, message, details}` instead of a string; for `missingColumn`, `details` has `missing`, `required`, `found`, `sheet` and `sheets` for the column-mapping dialog. `message` is unchanged.
  - The file is read and parsed before the app state lock is taken, so a slow drive no longer holds up other commands (F03-9).
- **F02 Home, delete a run (backend):**
  - A run can't be deleted while it uploads, exports or creates a bug: `run_delete` refuses with "This run is uploading or exporting. Try again when it's done." and holds the run's busy guard during the move, so no upload or export can start meanwhile (F02-1).
  - A run waiting in the Jira queue is refused with "Cancel the upload first…" instead of silently dropping the pending upload (F02-P2-7).
  - A failed delete no longer leaves a run without its reports: the live folder moves first; if the report folder then can't move, the error names the folder that still holds the reports (F02-3).
  - Delete errors start with a code (`open`, `busy`, `queued`, `trash`, `partial`) the UI can act on.
  - macOS: the Trash move uses NSFileManager, so deleting a run or older reports no longer asks for permission to control Finder (F02-P2-2). The Trash moves run without the app lock, so other commands don't wait (F02-13 in part). Windows keeps the Recycle Bin.
  - `RecentRun` carries `exportFolder` and `reportFiles` (the real Word + PDF count) and `app_state` carries `trashName` ("Trash" / "Recycle Bin") for the delete dialog (F02-2, F02-P2-5; the dialog text comes with the UI batch).
- **F08 Capture (PRD M5):**
  - A Capture or Region key now gives the same feedback as the bar button: the "Saved Fig 1.2" toast with Undo, the duplicate and black-image warnings, and errors (Screen Recording off, disk full). Focus stays in the app under test (F08-1). The UI listens to `capture-result`.
  - The Undo hotkey removes the image the hotkey just saved, not the earlier one (F08-18). A hotkey capture with the Fail panel open hides the "No screenshot" nudge (F08-20).
  - Fail panel **Capture now** no longer shows "Cannot read properties of null" with Ask each time or a cancelled region. With Ask each time, Capture now and the Capture key ask Full screen [F] · Region [R] · Cancel inside the panel; Esc closes only that choice (F08-2, F08-19).
  - One capture at a time, in press order: every capture (keys, bar, panel) runs on one worker thread, so figures follow the presses, the bar never lands in a region image, and the dim overlay is never captured. A key held down takes one screenshot. A second Region key while the overlay is open brings it forward (F08-3, F08-21; EC-4.18).
  - The region overlay shows the frozen picture taken at the key press, which is the picture that is saved (owner decision, F08-12). It appears only once that picture is painted (`region_frame`, `region_ready`).
  - Region overlay keyboard: an arrow key places a box, arrows move it 1 px, Shift+arrow 10 px, Alt+arrow resizes, Enter captures (F08-4, PRD "Capture bar → Region").
  - A saved or last region box that no longer fits the screen logs `displayChanged` in the run, and the overlay says "The screen changed. Draw the region again." (F08-5, AC-M05.4, EC-4.05).
  - A failed capture keeps its message until your next action, with **Retry** and **Open pre-check**. OS errors read "The screen could not be captured: … Try again, or open the pre-check." (F08-6, EC-4.21).
  - The low-disk warning is part of the Saved toast ("Saved Fig 1.1 · Disk low: 80 MB free") instead of hiding under it (F08-7).
  - The black-image warning is short ("Almost all black: protected content?") so Remove and Keep fit the bar; screen readers get the full sentence (F08-8).
  - Esc on a region puts focus back on Capture. The 2-minute region timeout now says "The region selection timed out after 2 minutes. Nothing was captured." with Retry (F08-10).
  - The Capture or Region key with no run open asks "Start a quick run?" (Start / Cancel). Start begins a quick run with the last tester and captures; Cancel captures nothing (F08-22, F04-2, EC-4.01). New event `capture-no-run`.
  - Mock backend: `regionCancel` also covers Selected region with no mode, `captureError`, and `__MOCK_HOTKEY__` emits `capture-result` / `capture-no-run` like `on_shortcut` (F08-9). New spec `ui-tests/tests/capture-f08.spec.js`.
- **F17 Privacy check (security; backend, UI batch to follow):** nothing you left out, or never saw as a row, leaves your computer.
  - Retry now, the automatic queue and a new upload from Done or Review start with the items you left out before still unticked, also after a restart or a plain re-export (F17-1). Before, every row came back ticked, and ticking only "I checked" re-sent an excluded image.
  - The "too large" fallback sends only files you kept: an unticked PDF is never sent instead of the Word report. If nothing you kept fits, the upload stops with "Too large for this Jira site. Testmate sends only what you kept…" (F17-2).
  - API calls and console excerpts printed inside the Word/PDF report are rows even when "API and console files" is off. Unticking one replaces it in the uploaded copy of the report with "Left out by the tester"; your local files and earlier report versions are not changed (F17-4, owner decision).
  - Log bug: correlation IDs come only from the API files you include (F17-11), and you can take the test data out of the bug description (`includeTestData`, F17-12, owner decision).
  - The upload result lists what was left out and says when only the report went (`leftOut`, `sent`, `fallback`) (F17-5). Images carry their size, so the images zip size and the total follow left-out screenshots; a zip with every image left out is not sent (F17-6).
- **F10 Fail panel (backend, data safety):**
  - A save that fails partway (disk full) no longer makes the next saved step vanish on restart: the log is cut back to its last whole line, an append after a crash fragment starts on a fresh line, and reading an older log keeps an event glued to a fragment (F10-20).
  - Disk full while saving a step, a draft or any run file shows the friendly disk-full message, not the OS error with the file path (F10-21).

- **F07 Hotkeys (PRD M4):**
  - Record no longer outlives the backend suspend: the UI renews `hotkey_suspend` every 8 s while it records, and recording stops with "Recording stopped. Click Record to try again." when the window loses focus (F07-1).
  - Recording a key another app holds is an error that names both keys ("⇧⌘F12 is used by another app. Your key ⇧⌘F9 still works."). The old key stays registered and keeps **OK**; no false "Used by another app" chip or Home banner (F07-2).
  - **Use these** on the first-launch check now asks for one press of the new Capture key; the check ends only when a key arrives or you choose **Keep and set later** (F07-5). If a key of the set belongs to another action, the backend reason shows inside the card with **Open Settings** (F07-6).
  - **Try again** on the Home banner and under the Hotkeys list registers the keys again after you close the other app (new command `hotkey_retry`) (F07-9). **Open Settings** on the banner goes to the broken row and focuses its Record (F07-4).
  - A key set by a `--config` file shows "Overridden by <file>"; Record and Clear are disabled and `hotkey_set` refuses it ("The Capture key is set by … Change it there.") (F07-23).
  - Result menu letters work with any layout or input method (Cyrillic, Greek, Arabic, IME): they fall back to the physical key (F07-20). On Windows, a recorded letter is the letter printed on the key on QWERTZ and AZERTY (P2-2). Digits always show as digits (F07-7).
  - **Clear** shows "… key cleared." with **Undo** (F07-12). **Set key** from a notice centres the row and keeps the notice text (F07-13). Number-pad digits get their own reason (P2-4).
  - Accessibility: a refusal is announced once (F07-17); the button's accessible name is "Press keys for …" while recording (P2-6); rows reflow at 200% zoom (P2-5); wider key caps in a 14 px system font (F07-14, F07-15).
  - The mock backend copies the backend's rule, texts and key order (F07-10); ipc-contract, test plan and PRD EC-10.07 match the backend (F07-11).
- **F07 Hotkeys, changed:**
  - The hotkey rule is stricter (P2-1, supersedes F07-8): an F-key needs Shift plus ⌘, Ctrl or Alt, so keys the OS or assistive tech owns are refused (⌘F5 VoiceOver, ⌃F2 menu bar, Ctrl+F4 close tab, Ctrl+F5 reload, Alt+F11 VBA). On a Mac a letter or number needs ⌘ (⌃⌥⇧ + letter is VoiceOver's, kept by the system); ⌥⇧⌘Q (log out) and ⌥⇧⌘V (Paste and Match Style) are refused. The defaults and the alternative set still pass. A stored key the new rule refuses shows "Your key for … can't be used any more." with **Set key**.
  - The refusal text gives examples: "… is used by other apps (Copy, Paste…). Try a key like ⇧⌘F2 or ⌥⇧⌘K." (Windows: Ctrl+Shift+F2 or Ctrl+Alt+Shift+K).
  - Mac keys are written in Apple's order ⌃⌥⇧⌘ everywhere, in the UI and in backend messages: ⇧⌘F8, ⌥⇧⌘8 (owner decision F07-21). v0.9 has no default Pass/Fail keys (owner decision F07-22).
- **F04 Quick run, F05 Run setup, F09 Mark steps, F13 Review (backend; UI batch to follow):**
  - Marking a step again during a run changes that result in place and records "Changed during run: A → B" instead of adding an attempt. Marking the same result again records nothing. A mark made on a stale screen is refused ("The step changed; nothing was marked.") (F09 P2-1, F09-2, F09-3).
  - New Undo for the last mark (F09-1). After a mark, the run moves on only to the next step that has no result (F09-9).
  - Quick run: a captured step is stored unnamed ("Step N" is only shown). A capture adds a step only on the empty slot after the last step, so going back and capturing adds to that step (F04-1, P2-2).
  - Quick run, Finish: you choose to mark captured steps Passed or leave them Not run. Named steps without a capture are kept. Removed empty steps can be restored under Removed (F04-7, F04-8).
  - Run setup: clearing the Jira key really means no key (F05 P2-1). Jira cells such as browse links and `QA 1423` are cleaned on import, and a bad cell is reported (P2-3). The tester comes from Settings, else the last run. Base URL, browser and the new environment name come from the last run of the same file, then the `run:` block of a trusted `testmate.yml`, then `--config` (F05-2, F20). Screen and locale are recorded and printed in the report (F05-13).
  - Review: changing Fail, Blocked or Not run to Pass or Skipped needs a reason. The report keeps what it said before and why ("Changed in review: Fail → Pass (was: …; reason: …)"). Choosing the same status changes nothing. A renamed step keeps its original wording. A deleted step's line says what it was (F13-2, P2-1, P2-3, P2-9).
  - Review: the cover says "Overall result changed in Review: A → B." You can override the overall result with a reason (EC-7.03). Passed is refused while a step is Fail (F13 P2-6).
  - Review: a later export's file name carries the result at that export (F13 P2-4). The empty step that Continue testing adds is removed at Finish when unused (F13-1). Full-size image previews are size-capped (F13 P2-8).

### Section K (19 Dec 2026, on top of 2de3510)

#### Added

- **PDF archive-safe export:** the PDF report is PDF/A-2b (export option "PDF", hint "archive-safe"), with Noto Sans embedded and a printpdf preflight check. Characters the PDF font can't show appear as "?", and the export names the step and field (the Word report shows them). `scripts/verify-pdfa.sh` runs veraPDF when it is installed.
- **Verify run** (S3b): Recent runs → Verify files, and "Verify a run folder…" under Recent runs. Each file is listed as Unchanged, Changed, Missing, Extra file, Removed (as recorded), Removed but still here, or Not checked (points outside the folder). "Check against Jira" compares the run with the record on its upload comment.
- **Command line:** `verify <folder>` with exit codes 0 (unchanged), 1 (changed, extra, unsafe path, or removed but still here), 2 (missing, unreadable, no manifest or unfinished export; 2 wins over 1) and 3 (usage). `--help`, `--version`, and an "Unknown command" message (exit 3) for a mistyped command. On Windows, `testmate-verify.cmd` ships next to the app so the output and exit code reach cmd and PowerShell.
- **Log bug in Jira / Link existing bug** (S2) from a Fail or Blocked step, in the Fail panel and in Review. Creation is idempotent: after a lost answer Testmate only searches by the bug's label and asks before creating again. Every bug passes the privacy check first. Drafts are kept, and offline bugs wait in the queue. Reports list the bugs per step and in an end-page table.
- **Browser extension 0.1.1:** personal-data masking in the browser (cards, CVV, UPI IDs, IBANs, account numbers, PAN, Aadhaar, emails, phones, addresses, postcodes, dates of birth) in addition to secrets. Each call and console entry carries `_maskedReasons`, so the preview says what was masked. Covered by a synthetic personal-data corpus test.
- **Ask each time** capture mode: the bar button or Capture hotkey asks Full screen or Region for each capture.
- **Hide Testmate from screenshots and screen sharing** (`captureProtection`), on by default. Turn it off in Settings → Capture to demo or share your screen.
- Undo and **Removed (N)** in Review: removed images and deleted steps can be restored.
- Fail, Blocked and Skip panel **drafts** that survive Esc, Cancel and a crash.
- **Config notices:** `cliUserOnly` (a `--config` file tried to set personal settings), `cliUnknown` and `projectUnknown` (keys that are no Testmate setting, max 5 named). Settings shows two lines under a trusted project file: "Ignored there (only your own settings can set them)" and "Not a Testmate setting (check the spelling)".
- One **limits** table for every text field (title 200, step text 2,000, actual 5,000, …), enforced by the backend with a visible counter. Text is refused, never cut.
- User guide (`docs/USER-GUIDE.md`) with screenshots.

#### Changed

- **Move to the next step after Pass or Fail** (was "after Pass"): Fail moves on too, and after Log bug or Link bug it moves when the bug dialog closes. Blocked stays on the step.
- **Hotkey rules** (tightened again by F07 P2-1, above): one key runs one action on every path (Record, `hotkey_set`, settings files). A key is allowed only as an F-key with ⌘/Ctrl/Alt, or ⌘/Ctrl+Alt+Shift with a letter or digit. A stored key that the new rule refuses shows a notice with Set key. The first-launch alternative keys are ⌘⌥⇧ / Ctrl+Alt+Shift + 7, 8, 9, 0. Hotkeys are user-level only.
- The privacy check uses one **Include** checkbox per row ("Sending 6 of 8"). The tick is cleared only when an item is added back.
- **Jira token:** Connect tests the token and then saves it. Editing the site or email never deletes a stored token; an unused token is offered for removal.
- The bug project is optional: when it is empty, bugs go to the tested issue's project.
- **Export is about 2.5× faster** (20 4K images, Word and PDF: 235 → 93 ms). Originals are written in parallel with one folder flush, PNG data is embedded in the PDF as-is, and Word and PDF render side by side.
- UI modules (pre-check, API calls, Jira, bugs, Verify, the extension guide) load lazily on first use, so Home appears sooner.
- PRD "Connect browser" now matches what shipped: self-installed extension, no store, no pairing code.

#### Fixed

26 basics fixes from the engineering and QA audits, by theme:

- **No silent data loss:** one bad settings value drops only that key, with a notice and a `.bak`. A damaged Jira queue or trust file is kept as `.bak` with a notice. Unknown settings keys are kept on save. Edited sample files are never overwritten.
- **Removed means removed:** originals of removed images leave the export folder. Older reports that still show a removed image can be moved to the Trash during export, before hashing.
- **Validation in the backend:** one Jira key rule everywhere (trimmed, upper-cased, `QA-0` refused). Over-long text and whitespace-only names are refused with the field name. The same API call can't be attached twice to a step.
- **No double actions:** a background retry and a manual upload of the same run can't run together. The alternative hotkeys apply all four or none. An upload that worked but whose local record failed is not queued again.
- **Clear UI states:** Run setup starts clean for each run. Review always has Back (← Home or ← Back to run). Done labels say Report (Word) or Report (PDF). A reopened Blocked panel keeps its category. Esc during an upload no longer cancels it. A disabled Finish shows why. Esc on Settings goes back.
- **Export recovery:** a failed, crashed or interrupted export (including quitting at the Trash prompt) no longer blocks later exports. Reports are all or nothing: if writing one fails, this attempt's files are removed and the version number is reused.

#### Security

- **Windows native-messaging pipe** is restricted to the current user: the pipe's DACL grants only the user's SID, the app drops clients of another user, and the host checks the pipe server's owner before it sends anything. (macOS already used a 0600 socket with a peer-user check.)
- `captureProtection` and the Jira token settings (`jiraCloudId`, `jiraTokenKind`, `jiraTokenExpiry`), plus `fixedRegion`, are **user-only**. A shared project file or `--config` can't change them, and an attempt is reported, never applied silently.
- The extension masks personal data, not only secrets, before anything leaves the browser.

#### Known limits

- Real Jira is unverified for some APIs (create-meta field lists, JQL search, link direction). They are tested against a mock only.
- Windows parts (pipe DACL, console printing of the CLI) are verified in CI only.
- Very large exports (about 500 MB of images per report) peak at 3–4 GB of memory.
- Verify's "Check against Jira" works only for runs this app uploaded.
- ~~An unknown `--flag` still opens the app window.~~ Fixed by F22: only no arguments, `--config` and macOS's `-psn_…` open the app; anything else exits 3.
- veraPDF is not part of CI; the PDF/A check in tests is printpdf's preflight.
- The GUI of this build still needs a hands-on pass on a real Mac and PC.

### Earlier

#### Added

- PRD, clickable prototype and flow video.
- `testmate-core` crate: run model and event log (crash-safe replay), overall-result rule tested on all 3,125 status combinations, importers for plain text, CSV and Excel, file-name patterns and sanitising, API masking, and the first-run pre-check list.
- Developer pre-check scripts for macOS and Windows that install the latest stable toolchain.
- CI on macOS, Windows and Linux with a WebAssembly build and a dependency audit.
- Desktop app backend (Tauri 2): the commands in `docs/dev/ipc-contract.md`, screen capture with xcap (the window hides itself first), crash-safe `session.jsonl` storage, the capture bar and its global hotkeys, Word and PDF reports with a `manifest.json` of checksums, versioned re-export (`_v2`), Retest, and a `--selftest` mode that runs a full synthetic run with a fake capturer.
- Disk guard: capture and export refuse under 20 MB free and warn under 100 MB.
- Continue testing from Review; full-resolution report images (1fbf6bd).
- Settings screen, selected-region capture, the browser extension for API and console evidence (S7 v1 slice), delete a step or a run, and real-use fixes (89709b5).
- Jira Cloud upload with the privacy check and an offline queue, custom hotkeys, config levels with project-file trust, and faster export (916986b).
- Release workflow: a "dev" pre-release in the public releases repository after every green commit on main, and draft releases for `v*` tags.

#### Changed

- The free-disk pre-check now asks for 100 MB (was 500 MB) and stays Recommended.
- The browser connection and browser extension checks were Skipped until API evidence (S7) shipped.

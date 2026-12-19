# Footage v2: walkthrough clips

These clips were recorded on 19 Dec 2026 by `node docs/video/src/record-v2.js [chapter-prefix…]`. The recording uses the current `ui/` on the mock backend in Playwright Chromium. Nothing comes from the real screen.

- Format: 1920×1080, 30 fps, H.264 crf 18, no audio. Light theme, macOS key labels.
- Overlays: a drawn cursor with a click ripple, and keycaps when a hotkey is pressed.
- Story in every clip: tester Priya, Demo Store, TC-014 "Place an order as a guest", Jira QA-123, build 2.14.0, https://demo-store.example. Step 5 "Pay with the test card" fails: Pay shows "Something went wrong" (Error 500) and no order is created. Severity Major.
- Bar chapters were recorded after the bar fix, so the toast and the restore notice sit in the status line under row 2.

| Clip | Chapter | Sec | What is shown |
|---|---|---|---|
| 00-hook.mp4 | 00 Hook | 12.0 | Uploaded to QA-123 → Report saved → PDF cover and the Step 5 Fail page |
| 01-precheck.mp4 | 01 Pre-check | 11.2 | First launch blocked → Open Settings fix → "You're all set" → Let's go |
| home-tour.mp4 | Home tour | 17.2 | Empty Home → Home with runs, hover/focus on the main buttons → "Show all runs" list |
| 02-home.mp4 | 02 Home / quick run | 27.2 | Start quick run → Capture adds a step, name it, Pass ×2 → Finish → Review quick run |
| 03-import.mp4 | 03 Import | 17.3 | Open test cases → column mapping → trust project settings → TC-014 selected |
| 04-setup.mp4 | 04 Run setup | 17.7 | Priya, QA-123, URL, build 2.14.0, browser, env typed → Start run |
| 05-bar.mp4 | 05 Floating bar | 14.6 | Bar parts: step, status, Capture/Pass/Fail/Blocked/Skip, ‹ ›, ⋯ |
| 06-hotkeys.mp4 | 06 Hotkeys | 16.5 | Hotkeys list; ⌘C refused ("used by other apps"); ⌥⇧⌘K accepted |
| 07-capture.mp4 | 07 Capture | 10.8 | ⇧⌘F8 capture → "Saved Fig 1.1"; ⇧⌘F9 region drag |
| 07b-capture-ask.mp4 | 07 Capture (ask mode) | 7.2 | "Ask each time" chooser: Full screen [F] / Region [R] |
| 08-mark.mp4 | 08 Mark results | 19.0 | Capture → Pass, Undo, Pass again; steps advance with the store |
| 09-fail.mp4 | 09 Fail | 16.0 | Step 5 Fail: Actual typed, severity Major → Save as Fail |
| 10-extension.mp4 | 10 Browser plugin / API | 13.8 | API calls tab → tick POST 500 → preview (Authorization •••) → Attach |
| 11-resume.mp4 | 11 Auto-save / resume | 8.5 | Home "In progress" row → Resume → bar notice "Run restored after an unexpected close" |
| 12-review.mp4 | 12 Review | 19.1 | Rename a step, status menu, Fig 5.1 viewer; ends on Export |
| 13-export.mp4 | 13 Export | 15.7 | Done screen → PDF pages → Export again → Version 2 |
| 14-verify.mp4 | 14 Verify | 9.2 | Home → Verify files → "All files are unchanged since export" (zoomed in) |
| 15-privacy.mp4 | 15 Privacy check | 23.2 | Check before upload: untick Fig 4.1, tick "I checked for personal data" → Upload |
| 16-jira.mp4 | 16 Jira | 39.7 | Connect to demo.atlassian.net → "Uploaded to QA-123" → offline "Not uploaded" → Retry now → uploaded |
| 17-bug.mp4 | 17 Log bug | 15.2 | Log bug from Step 5 → priority High from Major → "Bug QA-213 created and linked to QA-123" |
| 18-retest.mp4 | 18 Retest | 10.2 | Retest this case → build 2.14.1 → new run with the Retest badge |
| settings-basics.mp4 | Settings basics | 20.9 | Tester name Priya, report folder, paper size A4, hotkeys list |
| 19-settings.mp4 | 19 Settings / team file | 28.5 | Trust the testmate.yml → banner "Project settings file in use" → "Overridden by" note |
| 20-protection.mp4 | 20 Content protection | 14.7 | Settings Hide toggle; bar ⋯ → Show in screen shares → status-line notice |
| 21-cli.mp4 | 21 CLI | 24.5 | The real release binary: `verify` (8 files unchanged, exit 0); `config check` typo (exit 1) → fixed (exit 0) |

Total raw time: about 450 s. Trim holds or speed up to reach 5–7 min.

Not shown here: installing the browser extension (keep the illustrated card from render-cards.mjs). The privacy check doesn't show the "in the report" sentAs rows because the mock lists only docx/pdf. The paths in the verify dialog come from the mock: the date is 2026-12-17 and it lists 14 files.

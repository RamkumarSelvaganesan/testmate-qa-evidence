# Feature review summary (F1–F22)

Every built feature had a 5-persona review in exactly two passes (owner rule, 19 Dec 2026): pass 1, then an independent pass 2 that checked pass 1 and ended with a ranked Fix-now list. Fixes were made in batches on the same day, then a final sweep closed the leftovers. All checks ran against the mock UI and mock Jira; the real-machine checks are listed at the end.

**Fix now** counts the items whose final rating was Fix now (pass-1 and pass-2 items, owner decisions that became Fix now). **Fixed** counts those fixed. **Later** is every item now parked as Later in that doc, with its reason there. Status as of the final sweep, 19 Dec 2026 (committed in `ae8eb04`).

| # | Feature | Pass 1 | Pass 2 | Fix now | Fixed | Later | Status | Review |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| F1 | First-run pre-check | Done | Done | 24 | 24 | 5 | Done | [F01](F01-precheck.md) |
| F2 | Home and Recent runs | Done | Done | 16 | 14 | 7 | Done; F02-7, F02-10 moved to Later | [F02](F02-home.md) |
| F3 | Import test cases | Done | Done | 17 | 17 | 9 | Done | [F03](F03-import.md) |
| F4 | Quick run | Done | Done | 9 | 9 | 6 | Done | [F04](F04-quick-run.md) |
| F5 | Run setup | Done | Done | 15 | 15 | 7 | Done | [F05](F05-run-setup.md) |
| F6 | Capture bar | Done | Done | 20 | 20 | 7 | Done; hands-on checks open | [F06](F06-capture-bar.md) |
| F7 | Hotkeys | Done | Done | 22 | 22 | 5 | Done; hands-on checks open | [F07](F07-hotkeys.md) |
| F8 | Capture (full screen, region, Ask each time) | Done | Done | 16 | 16 | 7 | Done; hands-on checks open | [F08](F08-capture.md) |
| F9 | Mark steps | Done | Done | 15 | 15 | 4 | Done | [F09](F09-mark-steps.md) |
| F10 | Fail panel and drafts | Done | Done | 18 | 18 | 5 | Done | [F10](F10-fail-panel.md) |
| F11 | Browser extension, API calls and console | Done | Done | 24 | 19 | 17 | Done; F11-9 to F11-13 moved to Later (no batch took them) | [F11](F11-extension.md) |
| F12 | Crash-safe auto-save and Resume | Done | Done | 14 | 14 | 4 | Done; second-launch check open | [F12](F12-autosave-resume.md) |
| F13 | Review screen | Done | Done | 22 | 22 | 4 | Done (F13-13 in the final sweep) | [F13](F13-review.md) |
| F14 | Export Word + PDF/A + images | Done | Done | 18 | 18 | 10 | Done (PDF `/Lang` Later) | [F14](F14-export.md) |
| F15 | Integrity checksums and Verify run | Done | Done | 20 | 20 | 8 | Done; Windows checks open | [F15](F15-verify.md) |
| F16 | Retest failed cases | Done | Done | 13 | 13 | 5 | Done (F16-5 in the final sweep) | [F16](F16-retest.md) |
| F17 | Privacy check | Done | Done | 16 | 16 | 10 | Done | [F17](F17-privacy-check.md) |
| F18 | Jira upload and offline queue | Done | Done | 21 | 21 | 9 | Done; real-Jira checks open | [F18](F18-jira-upload.md) |
| F19 | Log bug / Link bug | Done | Done | 18 | 18 | 5 | Done; real-Jira checks open | [F19](F19-log-bug.md) |
| F20 | Settings and testmate.yml | Done | Done | 20 | 20 | 7 | Done | [F20](F20-settings.md) |
| F21 | Screenshot protection | Done | Done | 14 | 14 | 3 | Done (F21-5, F21-7 in the final sweep); real-share checks open | [F21](F21-protection.md) |
| F22 | Command line | Done | Done | 18 | 18 | 6 | Done | [F22](F22-cli.md) |
| | **Total** | 22 | 22 | **390** | **383** | **150** | 7 Fix-now items moved to Later with a reason | |

## Owner hands-on checks

These can't be done in the mock UI or against mock Jira. Each line names the review item it confirms.

### Real Mac and Windows app (window, focus, hotkeys)

- [ ] F06 #1 (AC-M03.2): type in TextEdit or a browser, click Pass on the bar, keep typing; 50 clicks on Mac and on Windows. The text stays in the app under test.
- [ ] F06 #2 (F06-1): Fail a step, Save, type: the text goes to the app under test.
- [ ] F06 #3: macOS, ⌘⇧F10 then Esc: the bar doesn't blink or disappear.
- [ ] F06 #4 (N3): full-screen Chrome, Space switch, Mission Control, Stage Manager: the bar stays on top.
- [ ] F06 #5: hide with ⌘⇧F7, capture with ⌘⇧F8 while hidden, show again: the count is right and there is feedback.
- [ ] F06 #6 (AC-M03.N1): unplug a monitor or change resolution: the bar is back on a visible screen within 1 s.
- [ ] F06 #7 (N2): Windows, the app under test keeps focus when the bar appears; also capture with protection off.
- [ ] F06 #8: drag the bar, finish, start a new run: it reopens where you left it.
- [ ] F06 Windows: if a click on the WebView2 child window still activates the bar, add a `WM_MOUSEACTIVATE`/`MA_NOACTIVATE` subclass.
- [ ] F06 Mac: `resign_key_window` gives keys back before the old hide-app + 150 ms path is removed.
- [ ] F07 #1 (AC-M04.2): with a text field focused in Chrome, Word, VS Code and Excel, press each default and alternative key: the action runs, nothing is typed. Repeat on Windows with German QWERTZ and French AZERTY.
- [ ] F07 #2 (F07-1): Record on Capture, wait 12 s, press ⌘⇧F8: "Recording stopped".
- [ ] F07 #3: laptop top row in media mode: key check without Fn (10 s fallback), then with Fn.
- [ ] F07 #4 (F07-9): give ⌘⇧F9 / Ctrl+Shift+F9 to another tool (Rectangle, BetterTouchTool, AutoHotkey, PowerToys), start Testmate, check the banner, quit the tool, press Try again.
- [ ] F07 #5 (P2-1): Ctrl+F4 on Windows and ⌃F2 on Mac are refused.
- [ ] F07 #6 (F07-20): from Chrome, ⌘⇧F10, P, Esc: focus goes back to Chrome; repeat with a Russian layout.
- [ ] F07 #7 (EC-4.18): hold the Capture key: auto-repeat ignored, separate presses all saved.
- [ ] F07 #8 (F07-23): `--config team.yml` with `hotkeys: {capture: CmdOrCtrl+Shift+F6}`: override hint, Record disabled.
- [ ] F07 #9 (EC-4.11): Remote Desktop or Citrix full screen: the key goes to the remote machine, the bar button still works.
- [ ] F07 #10 (P2-2): Windows German QWERTZ, record Z on Pass, check which key fires.
- [ ] F07 #11 (P2-1): macOS VoiceOver on: ⌃⌥⇧M refused, VO-Shift-M still opens the shortcut menu.
- [ ] F12-2: launch the app twice: the second launch focuses the open window and exits.
- [ ] F04-2 / F08-22: the Capture or Region key with no run, pressed from another app, asks "Start a quick run?" and gives focus back.
- [ ] F04: restart with an active Quick run and Resume it.
- [ ] F20-10: Reset with `--config` hotkeys registers the merged hotkeys at once.

### Capture and screens

- [ ] F08: Retina 2x region: the size label shows physical px and the saved PNG matches the box.
- [ ] F08 (EC-4.06/4.07): two monitors at 100% + 150%, region on the second screen; a monitor left of or above the main one.
- [ ] F08 (AC-M05.3): All screens gives one image per monitor at native scale.
- [ ] F08 (AC-M05.2): bar, toast and overlay absent from the image with protection on and off.
- [ ] F08-3: hold ⌘⇧F8 (one image); Capture while the region overlay is open; Region twice.
- [ ] F08-1: ⌘⇧F8 in another app shows the toast.
- [ ] F08 (EC-4.05/4.09): Same region every time, then change resolution or unplug a monitor and Capture.
- [ ] F08 (EC-4.10, EC-4.14): full-screen app, Spaces, Stage Manager; DRM video gives the black-image warning.
- [ ] F08 (AC-M05.1): key-to-saved under 1 s p95 on a real 4K or Retina screen.
- [ ] F08-12: frozen overlay on Retina and on mixed-scale monitors.
- [ ] F08: overlay box border visible on a dark or blue page.
- [ ] F05-13: screen and locale are recorded correctly in the real app.

### Screenshot protection (F21)

- [ ] Zoom, Microsoft Teams and Google Meet full-screen share and window share, on macOS and Windows: bar absent with the setting on, present with it off.
- [ ] macOS QuickTime recording and ⌘⇧4 / ⌘⇧5; Windows Snipping Tool / Win+Shift+S and Xbox Game Bar.
- [ ] macOS 15+ ScreenCaptureKit: do Zoom, Teams, Meet in Chrome and QuickTime still show the bar? If yes, update Known limits and the hint.
- [ ] Windows 10 22H2 and Windows 11 23H2/24H2: the bar is left out (not a black box); also RDP and Citrix.
- [ ] Windows 10 1909 (build < 19041): the hide-during-capture fallback works and Settings says Testmate still shows in shares.
- [ ] F21-3: first launch with a share running (Windows): the main window never flashes into the share.
- [ ] F21-2: region overlay during a share, two displays with mixed scaling.
- [ ] Testmate's own capture with protection on: no bar and no black box in the image, on each OS.
- [ ] P2-4: Windows, protection off, type in Notepad, hotkey capture, keep typing: text stays in Notepad.

### Real Jira Cloud (test site, throwaway token)

- [ ] F18: Connect with a classic and a scoped token (api.atlassian.com gateway, cloudId); scopes read:jira-user, read:jira-work, write:jira-work.
- [ ] F18: keychain first-access prompt and "Always allow" (macOS); Credential Manager entry (Windows).
- [ ] F18: multipart attach; file names right on the issue, including non-ASCII.
- [ ] F18 / F16-5: the ADF comment renders (counts, severity, retest line, tester, environment, build, base URL, browser, manifest SHA-256, run marker); marker found on the second page of comments.
- [ ] F18: pull the network mid-upload, reconnect, retry: one attachment per file and one comment.
- [ ] F18: 413 over the site limit and the 401-as-too-large quirk, PDF-only and JPEG fallbacks; real 429 `Retry-After`; 403 without permission; 404 deleted issue; attachments turned off.
- [ ] F18 (EC-9.13): corporate proxy or PAC file, TLS inspection with a company root certificate.
- [ ] F18: quit with a queued item, reopen: sent within about 1 minute of the network coming back.
- [ ] F18-1: expired or revoked token gives reconnect.
- [ ] F18 / F19: unverified API shapes: createmeta array names (EC-9.14), `search/jql`, link direction.
- [ ] F19: Log bug on a project whose Bug screen has no Labels field: refused, nothing created.
- [ ] F19 (AC-S02.N1): Wi-Fi off during "Creating…", reconnect, reopen: exactly one bug with label `testmate-<uuid>`.
- [ ] F19 (EC-9.15): bug is `outwardIssue` under the chosen link type; a site with a differently named link type.
- [ ] F19 (EC-9.17): offline create queued; restart and go online: created once, bar and Home update.
- [ ] F19: Link existing bug by a key from another project and by text search.
- [ ] F19-14: a Priority scheme with custom names (severity mapping).
- [ ] F17: site and account binding: queue an upload, switch the site in Settings: nothing sent until "Send to <site>".

### Browser extension (F11)

- [ ] Managed Chrome: Developer mode and Load unpacked under company policy; the For IT allowlist with ID `cbjepbfkmfpmphabpaohheklpgohmlfa`.
- [ ] F11-2: real Chrome, close the "started debugging this browser" bar: the Fail panel says recording stopped.
- [ ] Edge on macOS and Windows: Load unpacked, native host registration, Settings shows "Microsoft Edge · Connected".
- [ ] F11-22: start a run while Chrome's front tab is `chrome://extensions` or Jira; note which tab is recorded.
- [ ] Update flow: install 0.1.0, update the app, "Extension updated — click Reload", reconnects.
- [ ] Windows: named pipe connect, Test button, the copy-path advice in Load unpacked.

### AI apps (section L)

Tested so far with a stand-in client, the MCP Inspector and a mock UI. Use a throwaway run, for example TC-014 on the Demo Store.

- [ ] L-1: Claude Desktop: install the `.mcpb` from **Settings → AI apps → Connect an AI app** on an unsigned build, on Mac and on Windows. Ask it "What is Testmate's status?".
- [ ] L-2: Claude Code, VS Code and Cursor: paste the setup text from the same screen, restart the app, and list cases and runs.
- [ ] L-3: the new-app, start-run and control prompts with Testmate behind other windows: the Dock icon bounces (Mac) or the taskbar button flashes (Windows), and the prompt answers by mouse and by keyboard (Focus bar key on the bar).
- [ ] L-4: an AI app runs TC-014 end to end: start, capture, Pass and Fail. Its results show "not confirmed" in Review until you confirm them, and the report says "confirmed in Testmate".
- [ ] L-5: the **Pause AI apps** key while an app is controlling a run: calls stop at once and the bar says so. Resume works.
- [ ] L-6: turn **Let AI apps use Testmate** off while an app is connected: the app gets an error and the socket or pipe is gone.
- [ ] L-7: Windows: a second user account can't connect to the AI-app pipe.
- [ ] L-8: Windows 11 with Smart App Control on: what the user sees, and that the guide's advice matches.
- [ ] L-9: **Add to VS Code** and **Add to Cursor** with each app installed: its own install screen opens with Testmate and `--mcp`, Install works, and the status question answers. With Cursor not installed: "Couldn't open Cursor: it may not be installed. Use Copy JSON."
- [ ] L-10: Home's "● AI apps on" line: the connected app name appears within a few seconds of its first call and goes after a minute idle; **Pause** stops a running call at once, **Resume** brings it back; the line is gone when the setting is off.
- [ ] L-11: Review with 3 AI-app results: **Next to check** walks them in step order and wraps; a screen reader reads "Step n: result i of 3 to check."; **Confirm all…** shows "no screenshot" and each note.
- [ ] L-12: with the Fail panel open, ask the AI app to log a bug for that step: nothing opens, the bar's AI apps line names the app and says to finish first, and the app is told Testmate is busy.
- [ ] L-13: Claude Desktop (current version): open a saved `.mcpb` from Testmate in `/Applications` and one in `~/Applications`; each installs and answers "What is Testmate's status?". If either is refused, note the Claude Desktop version and the message (the known limit in CHANGELOG).
- [ ] L-14: VS Code with Copilot: paste Copy JSON into `~/.copilot/mcp-config.json`, start a new chat, and ask the status question; also **Add to VS Code**. Note where each one ends up.
- [ ] L-15: with screen recording off for Testmate, ask the AI app to take a screenshot: it is told to ask you to open the pre-check, and nothing is saved.

### Files, CLI and first run

- [ ] F02-P2-2: on a real Mac the first delete shows no "control Finder" prompt and the Trash move works.
- [ ] F01-P6: help links on the public releases page (`#download`).
- [ ] F01: probe time on a real backend; locked-down Mac (MDM/PPPC Screen Recording) and Windows PowerShell constrained mode.
- [ ] F03-7: a real password-protected workbook. F03 P2-9 (Later): aliases against real TestRail, Azure DevOps and Zephyr exports.
- [ ] F14: open the Word report in Microsoft Word itself (reviews used QuickLook).
- [ ] F15-17 / F22-10: Windows `testmate-verify.cmd "C:\run folder\"` with a trailing backslash.
- [ ] F15 P2-5: NFC/NFD name clash on NTFS (manual F15-M2).
- [ ] F22: real GUI notices for `--config` errors (checked in the mock only).

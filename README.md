# Testmate QA Evidence — QA evidence for manual testing

**Press a hotkey at each test step. Get a step-by-step Word/PDF evidence report. Attach it to Jira — or keep it local.**

Testmate QA Evidence is an open-source desktop tool for manual testers on **macOS and Windows**. It turns a manual test run into clean, repeatable evidence: one screenshot per step, the result of each step, and — when a step fails — the API calls and console logs from the browser, captured without reloading the page.

> Status: **early development.** The capture-and-report loop works end to end on macOS: pre-check, Run setup, capture bar, Review, Export to Word and PDF, Done. See "What works today".

## Get started (developers)

```sh
scripts/setup-dev.sh        # macOS: checks your machine and installs the latest stable Rust, Node LTS and Tauri CLI
scripts\setup-dev.ps1       # Windows (PowerShell), same checks via winget
cargo test --workspace
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the code rules.

Run the desktop app from source (the window opens on the pre-check the first time):

```sh
cd crates/testmate-desktop
cargo tauri dev                     # development build with the UI from ui/
cargo tauri build --bundles app     # macOS .app in target/release/bundle/macos/
cargo run -- --selftest             # no window: pre-check + a full synthetic run, prints JSON, exit 0 = pass
```

## What works today

- **Pre-check** (M14): OS, Screen Recording, results folder, free disk (100 MB recommended), hotkeys, browsers. Fix opens the right System Settings pane or does the fix itself.
- **Run setup** (M1, M2): open a test case file (CSV, plain text, Excel) through the app's own file dialog, see bad rows, or start a Quick run with no file.
- **Capture bar** (M4, M5): a small always-on-top bar; Capture with the button or Cmd/Ctrl+Shift+F8 (Cmd/Ctrl+Shift+F7 hides the bar). The app hides itself for ~200 ms so it never shows in its own screenshots. Pass, Fail (actual result required), Blocked (category required), Skip, Retry, Add step, Stop run.
- **Crash-safe runs** (M7): every action is appended to `session.jsonl` and flushed to disk; a run reopened from Recent runs is restored, and a damaged last line is dropped with a notice.
- **Disk guard**: under 20 MB free, capture and export refuse with "Disk almost full: free space to keep capturing; nothing was lost"; under 100 MB they warn and continue.
- **Review and Export** (M8): remove images, confirm Not run steps, then export a Word (.docx) and a PDF report with the images, `session.jsonl` and a `manifest.json` of SHA-256 checksums to `~/Testmate QA Evidence Results/<date>/<case>/`. Re-export writes `_v2`, `_v3`… and never overwrites.
- **Done**: open the folder or the report, or start a Retest linked to the run.

## Not yet

Jira upload, privacy check before export, API and console evidence from the browser (S7), region or window capture, Settings screen (hotkeys, naming pattern), PDF/A, other languages, auto-update. Windows builds compile in CI but real capture is only tried on macOS.

For testers, the app runs a **first-run pre-check** (PRD M14): it checks permissions and components such as WebView2 on Windows, and installs anything missing with one click from the vendor's always-latest source.

## Why

Manual test evidence is still made by hand: screenshots pasted into Word, renamed, cropped, and uploaded one by one. It is slow, inconsistent between testers, and the failing API call is usually lost by the time someone reloads the page. Testmate keeps the tester in the app under test and builds the report as they go.

## What it does

| | |
|---|---|
| **Capture per step** | Global hotkey for full screen, active window or a selected region. The Testmate bar never appears in captures. |
| **Test cases in** | Preload steps from Excel or plain text — or start a Quick run with no file at all. |
| **Pass / Fail / Blocked / Skip** | One key per result; Fail asks for the actual result. |
| **API evidence on Fail** | A companion Chrome/Edge extension keeps the last calls in memory; pick the failing call (last 5 + search) with secrets masked — no page reload. |
| **Report** | Word (.docx) and PDF/A, with environment, build, test data, expected vs actual per step and checksums of every original image. |
| **Jira (optional)** | Attach the report to an issue or log a bug, after a privacy check that shows every file before it leaves the machine. No Jira key → the report stays local. |
| **Works offline** | Nothing is sent anywhere unless you upload. |

## See it

- **Prototype:** [`prototype/index.html`](prototype/index.html) — open it in a browser and click through Home → Run setup → Capture → Fail → Review → Export → Done, plus Settings, browser pairing and the browser edition. Switch macOS / Windows at the top.
- **Flow video:** [`prototype/testmate-qa-evidence-flow.mp4`](prototype/testmate-qa-evidence-flow.mp4)
- **PRD:** [`docs/PRD.md`](docs/PRD.md) — goals, features (MoSCoW), release plan and gates, screens, configuration, report layout, security and privacy, risks, and an appendix with edge cases, architecture, spikes and the test strategy.

The sample app under test in the prototype is a generic online store ("Demo Store").

## Planned stack

Tauri 2 desktop app with a Rust core (also compiled to WebAssembly for a later browser edition), native screen capture (ScreenCaptureKit / Windows.Graphics.Capture), DOCX + PDF generation, Jira Cloud REST, and an MV3 browser extension connected through native messaging. Final choices are made in the engineering deep dive; see the PRD.

## Roadmap

1. Spikes and stack decision
2. v0.9 pilot beta — capture, results, review, local report, Jira upload
3. v1.0 — API and console evidence on Fail
4. v1.1 — blur, retention, Jira Data Center, more capture options
5. Browser edition (Chrome/Edge side panel)

## Contributing

Ideas and feedback are welcome through Issues. Contributions are under the Apache-2.0 license with a DCO sign-off (`git commit -s`).

## License

[Apache-2.0](LICENSE)

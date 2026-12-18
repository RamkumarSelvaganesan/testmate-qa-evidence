# Testmate DocGen — QA evidence for manual testing

**Press a hotkey at each test step. Get a step-by-step Word/PDF evidence report. Attach it to Jira — or keep it local.**

Testmate DocGen is an open-source desktop tool for manual testers on **macOS and Windows**. It turns a manual test run into clean, repeatable evidence: one screenshot per step, the result of each step, and — when a step fails — the API calls and console logs from the browser, captured without reloading the page.

> Status: **early development.** The product requirements, a clickable prototype and a flow video are done. The shared core library (`crates/docgen-core`) is in progress; the desktop app shell comes next.

## Get started (developers)

```sh
scripts/setup-dev.sh        # macOS: checks your machine and installs the latest stable Rust, Node LTS and Tauri CLI
scripts\setup-dev.ps1       # Windows (PowerShell), same checks via winget
cargo test --workspace
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the code rules.

For testers, the app runs a **first-run pre-check** (PRD M14): it checks permissions and components such as WebView2 on Windows, and installs anything missing with one click from the vendor's always-latest source.

## Why

Manual test evidence is still made by hand: screenshots pasted into Word, renamed, cropped, and uploaded one by one. It is slow, inconsistent between testers, and the failing API call is usually lost by the time someone reloads the page. DocGen keeps the tester in the app under test and builds the report as they go.

## What it does

| | |
|---|---|
| **Capture per step** | Global hotkey for full screen, active window or a selected region. The DocGen bar never appears in captures. |
| **Test cases in** | Preload steps from Excel or plain text — or start a Quick run with no file at all. |
| **Pass / Fail / Blocked / Skip** | One key per result; Fail asks for the actual result. |
| **API evidence on Fail** | A companion Chrome/Edge extension keeps the last calls in memory; pick the failing call (last 5 + search) with secrets masked — no page reload. |
| **Report** | Word (.docx) and PDF/A, with environment, build, test data, expected vs actual per step and checksums of every original image. |
| **Jira (optional)** | Attach the report to an issue or log a bug, after a privacy check that shows every file before it leaves the machine. No Jira key → the report stays local. |
| **Works offline** | Nothing is sent anywhere unless you upload. |

## See it

- **Prototype:** [`prototype/index.html`](prototype/index.html) — open it in a browser and click through Home → Run setup → Capture → Fail → Review → Export → Done, plus Settings, browser pairing and the browser edition. Switch macOS / Windows at the top.
- **Flow video:** [`prototype/testmate-docgen-flow.mp4`](prototype/testmate-docgen-flow.mp4)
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

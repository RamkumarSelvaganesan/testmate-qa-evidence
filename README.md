# Testmate QA Evidence — QA evidence for manual testing

**Press a hotkey at each test step. Get a step-by-step Word and PDF evidence report. Attach it to Jira, or keep it on your computer.**

Testmate QA Evidence is a free, open-source desktop app for manual testers on **macOS and Windows**. It turns a manual test run into clean, repeatable evidence: screenshots per step, the result of each step, and, when a step fails, the API calls and console errors from the browser, captured without reloading the page.

> Status: **pilot build (section L, Dec 2026).** The full loop works: pre-check, Run setup, capture bar, Review, export to Word and PDF, Verify, optional Jira upload and bug logging, and optional AI apps (MCP) with the tester in the loop. Windows builds are tested in CI. A real Jira site and real AI apps are not yet verified for every call. See [Known limits](#known-limits).

## What it does

| | |
|---|---|
| **Test cases in** | Open an Excel (.xlsx), CSV or plain-text test case file, or start a **Quick run** with no file. Bad rows are listed with the row number and reason. |
| **Capture per step** | A small always-on-top bar and global hotkeys. Full screen, a selected region (draw each time or reuse one box), or **Ask each time** (pick Full screen or Region at each capture). Testmate never appears in its own screenshots. |
| **Pass / Fail / Blocked / Skip** | One click or key per result. Fail and Blocked ask for the actual result; Blocked asks for a category. **Move to the next step after Pass or Fail** is on by default. Drafts in the Fail panel survive Esc and even a crash. |
| **Hotkeys** | Every action can have its own key (Record and Clear in Settings). One key runs one action: a key another action already has is refused and named. Keys that would break Copy, Paste or Undo are refused. |
| **API evidence on Fail** | A companion Chrome/Edge extension (free, self-installed) records the calls of the tab under test. On Fail, pick the failing call with its console errors. Secrets and personal data (cards, emails, phones, addresses, UPI IDs, IBANs, …) are masked inside the browser. |
| **Review** | Edit step names and statuses, remove and restore images and steps, continue testing, and see what changed since the last export. |
| **Report** | Word (.docx) and **PDF (archive-safe, PDF/A-2b)**, with the original full-resolution images and a `manifest.json` of SHA-256 checksums. Re-export writes `_v2`, `_v3`… and never overwrites. |
| **Verify run** | Check that an exported run folder is unchanged, in the app (Recent runs → Verify files) or from the command line (`verify <folder>`, exit code 0/1/2/3). |
| **Jira (optional)** | Upload the report to an issue, **Log bug in Jira** or **Link existing bug** from a failed step. A privacy check shows every file before anything leaves the machine. Offline uploads and bugs wait in a queue. No Jira set up: the report stays local. |
| **AI apps (optional, MCP)** | Claude Desktop, Claude Code, VS Code, Cursor, Codex or Gemini CLI can list cases and runs, start a run, capture and mark steps. You allow each app and each run, and you confirm its results in Review. Off by default. |
| **Works offline** | Nothing is sent anywhere unless you upload to Jira or turn on AI apps (off by default). No telemetry. |

## Install

Installers are published in the public releases repository: **[RamkumarSelvaganesan/testmate-qa-evidence-releases](https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases/releases)**. The pre-release tagged **`dev`** ("Latest build (dev)") always holds the newest test build.

- **macOS 13 or later:** download the `.dmg`, open it and drag **Testmate QA Evidence** to Applications.
- **Windows 10 22H2 / 11:** download the `.exe` (NSIS, per-user) or the `.msi` installer and run it.

The builds are **not code-signed** yet: the project has no budget for signing certificates. Your system warns you the first time:

- **macOS (Gatekeeper):** open the app once; when macOS says it can't check it, go to **System Settings → Privacy & Security**, scroll down and click **Open Anyway**, then confirm. On the first capture, allow **Screen Recording** when asked (the pre-check's **Open Settings** button opens the right page).
- **Windows (SmartScreen):** on "Windows protected your PC", click **More info → Run anyway**.

Compare the download with `SHA256SUMS.txt` on the release page if you want to check it.

The browser extension (optional, for API evidence) is bundled with the app: **Settings → API evidence → Install browser extension**, then Load unpacked in Chrome or Edge. Steps: [extension/INSTALL.md](extension/INSTALL.md).

## Quick start

1. Open Testmate QA Evidence. The first launch runs a **pre-check** (Screen Recording, results folder, disk space, hotkeys, browsers). One button per row fixes it; the results folder is created for you.
2. Click **Open test cases** and pick a file (try `samples/TC-014.csv`), or click **Quick run**.
3. Fill in Run setup (tester, build, environment, an optional Jira key such as `QA-123`) and start.
4. Test the app (for example a "Demo Store" checkout). At each step press **Capture** (Cmd/Ctrl+Shift+F8), then **Pass**, **Fail**, **Blocked** or **Skip**.
5. Click **Finish**, check the run in **Review**, and **Export**. The report is saved in `~/Testmate QA Evidence Results/<date>/<case>/`.
6. Optional: **Upload to Jira** or **Log bug in Jira** after the privacy check.

The full walkthrough, with screenshots, is the [User guide](docs/USER-GUIDE.md).

## Documentation

- [User guide](docs/USER-GUIDE.md): every screen, setting, hotkey, troubleshooting and FAQ.
- [Project status and restart plan](docs/STATUS.md): what is done, what is open, and what to do first when work restarts.
- [PRD](docs/PRD.md): goals, features (MoSCoW) with build status, release plan, screens, configuration, report layout, security and privacy.
- [Browser extension install](extension/INSTALL.md), [extension README](extension/README.md) and [protocol](extension/PROTOCOL.md).
- [CHANGELOG](CHANGELOG.md) and [SECURITY](SECURITY.md).
- Developer docs: [UI ↔ backend contract](docs/dev/ipc-contract.md), [test plan](docs/dev/test-plan.md), [specs](docs/dev/spec-bar-and-review-edit.md), [naming](docs/dev/naming.md).
- [Use Testmate with an AI app](docs/USER-GUIDE.md#11-use-testmate-with-an-ai-app) (MCP), and the [MCP spec](docs/dev/spec-mcp.md).
- **Videos:** [Tanglish walkthrough (8 min, MP4; recorded before AI apps)](docs/video/testmate-walkthrough-tanglish.mp4), with [subtitles](docs/video/testmate-walkthrough-tanglish.srt) and the [script with chapter times](docs/video/walkthrough-script.md).
- Prototype and flow video: [`prototype/index.html`](prototype/index.html), [`prototype/testmate-qa-evidence-flow.mp4`](prototype/testmate-qa-evidence-flow.mp4).

## Build from source

```sh
scripts/setup-dev.sh        # macOS: checks your machine and installs the latest stable Rust, Node LTS and Tauri CLI
scripts\setup-dev.ps1       # Windows (PowerShell), same checks via winget
cargo test --workspace
```

Run and build the desktop app:

```sh
cd crates/testmate-desktop
cargo tauri dev                     # development build with the UI from ui/
cargo tauri build --bundles app     # macOS .app in target/release/bundle/macos/
cargo run -- --selftest             # no window: pre-check + a full synthetic run, prints JSON, exit 0 = pass
cargo run -- --help                 # command-line usage (verify, config check, --config, --mcp, --version)
```

UI tests (Playwright with a mocked backend) and extension tests:

```sh
cd ui-tests && npm install && npx playwright install chromium && npm test
cd extension && node --test
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the code rules and [docs/dev/test-plan.md](docs/dev/test-plan.md) for what each test layer covers.

## Known limits

- Some Jira Cloud REST calls (create-meta field lists, JQL search, link direction) are tested only against a local mock, not a real Jira site yet.
- Windows-only parts (the native-messaging pipe security, console output of the CLI) are verified in CI only, not on a real PC.
- Exporting very large runs (about 500 MB of images per report) can use 2–3 GB of memory.
- "Check against Jira" in Verify works only for runs this app uploaded.
- The PDF/A check uses the built-in preflight; veraPDF is a manual release check.
- AI apps (MCP) are tested with a stand-in client and, in CI, the MCP Inspector. Not every AI app and version has been tried. Check your own AI app by hand before you rely on it.

## Free and open source

Testmate costs nothing and needs no paid service: no app-store fees, no signing certificates, no cloud. The browser extension is installed from the bundled folder, not a store. Ideas and feedback are welcome through Issues on the releases repository. Contributions are under the Apache-2.0 license with a DCO sign-off (`git commit -s`).

## License

[Apache-2.0](LICENSE)

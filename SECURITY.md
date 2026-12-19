# Security policy

Testmate QA Evidence handles screenshots, API traffic and Jira credentials, so we take security reports seriously.

## Reporting a vulnerability

Please **do not** open a public issue. Use GitHub's private reporting on the public releases repository instead: **[RamkumarSelvaganesan/testmate-qa-evidence-releases](https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases) → Security → Report a vulnerability**.

Include what you found, how to reproduce it, and the app version (`--version`, or Settings → About) and OS. We aim to acknowledge a report within 3 working days and to agree a fix and disclosure date with you.

## Supported versions

Until v1.0, only the latest build (the `dev` pre-release, or the newest tagged release) gets security fixes.

## What is protected

- **Nothing leaves the machine unless you upload.** There is no telemetry and no cloud storage. Every Jira upload, bug and retry passes the privacy check first: each image and file is a row with an Include checkbox, and nothing is sent until you tick "I checked for personal data". Nothing you left out, or never saw as a row, is sent: items you left out stay left out on Retry now, the automatic retry and the next upload; the "too large" fallback sends only files you kept; API calls and console excerpts printed inside the report are rows too, and leaving one out replaces it in the uploaded copy of the report with "Left out by the tester"; Log bug takes correlation IDs only from the API files you include. Every queued upload and bug is bound to the Jira site and account it was checked for: after you change site or account, nothing is sent (not by the automatic retry, not by Retry now) until you choose "Send to <new site>" and check it again. The upload comment also names the build, base URL and browser when the run has them. Not itemised: the Jira comment (tester name, OS, app version, file names) and, for Log bug, the step texts, base URL and environment; you can take the test data out of a bug's description.
- **Jira tokens live only in the OS keychain** (macOS Keychain, Windows Credential Manager), keyed by site and email. They are never written to `testmate.yml`, run files or logs, and the UI never reads them back. Jira calls are HTTPS only and do not follow redirects.
- **Personal settings can't be changed by a shared file.** `captureProtection`, `fixedRegion`, `jiraCloudId`, `jiraTokenKind`, `jiraTokenExpiry` and hotkeys are user-only. A project `testmate.yml` must be trusted first, and may set only capture, output and report options and Run setup defaults (`run:`). Any key a shared file tries to set but can't is listed in a notice, never dropped silently.
- **What a shared settings file can and can't do** (project `testmate.yml` next to downloaded test cases, or `--config`):
  - It **can** choose capture, report and file-name options, Run setup defaults, and a report folder **only** under the tester's home (`~/…`) or inside the folder that holds the file.
  - It **can't** send reports to any other place: full paths, network shares (`\\host\share`, which on Windows would also send the user's NTLM credentials), `C:x`, `..`, `~user` and folders reached through a link are refused. It can't set Jira, masking, hotkeys (project file), or personal settings.
  - It **can't** do anything before the tester trusts it. The trust dialog lists what will change from the parsed result (report folder first), not the raw text; the raw text is behind "Show file". Trust is remembered by path and SHA-256, so any change asks again, and it can be withdrawn in Settings.
  - It **can't** hide what it does: a key set twice, YAML anchors, aliases, tags, `?` keys or a whole-file flow map make the file unused. YAML bombs and deep nesting are refused by the parser.
  - It **can't** hang or exhaust the app: a project file that is a link, any FIFO, device or folder is refused without blocking, and files over 64 KB are refused whole.
  - Each run remembers which project file it used; a Quick run uses none.
- **API evidence is masked in the browser.** The extension masks secrets (tokens, passwords, cookies, `Authorization` values, JWTs, OTPs, PINs, CVVs) and personal data (cards, UPI IDs, IBANs, account numbers, PAN, Aadhaar, emails, phones, addresses, postcodes, dates of birth) before anything reaches the app. Each call lists what kinds were masked (`_maskedReasons`). Masked values can't be unmasked. Rules: `extension/mask.js` and `extension/PROTOCOL.md`.
- **Browser ↔ app channel.** Chrome or Edge starts the native-messaging host only for the extension's fixed ID. The host talks to the app over a per-user channel:
  - macOS: a Unix socket with mode 0600 and a peer-user check;
  - Windows: a named pipe whose DACL grants only the current user's SID. The app drops clients of another user, and the host checks the pipe server's owner before sending anything.

  Every message is signed with HMAC-SHA256, using a session secret that the app renews at each start and keeps in a per-user file (0600 on macOS). Unsigned, replayed or oversized messages are dropped.
- **Hidden from screen capture.** "Hide Testmate from screenshots and screen sharing" is on by default, so the app doesn't show in screenshots or screen shares. Turn it off in Settings → Capture to demo the app.
- **Evidence integrity (Verify run).** Captured images are never modified. Each one is hashed with SHA-256, and `manifest.json` lists every file with the exporting Testmate version and the UTC export time. Verify run (in the app, or `verify <folder>`):
  - **Proves:** every listed file has the same bytes as at export, and nothing unexpected was added (hidden files count; only genuine `.DS_Store`, `Thumbs.db`, `desktop.ini` and `._*` files are ignored, checked by name, size and format).
  - **Reads safely:** it only opens regular files. It never follows a link or junction, never opens a pipe, device or socket, refuses paths that point outside the folder, and caps whole-file reads (`manifest.json` 32 MiB). File names are shown escaped (control, bidi and zero-width characters as `\u{…}`), and the command line prints the verdict last after a separator, so a planted file name can't forge the result.
  - **Does not prove:** a deliberate edit to both a file and `manifest.json` (Check against Jira covers this), file dates, extended attributes or alternate data streams, empty folders, or that the test itself was done correctly.
  - **Check against Jira** compares the `manifest.json` hash with Testmate's upload comment on the issue, using the issue from this machine's upload record or from a `session.jsonl` that itself verifies unchanged. It trusts only Testmate-shaped comments by the expected Jira account (the account this machine uploaded with, else the run's first uploader), the earliest per report version, and flags edited comments, missing versions and newer versions. **Limit:** Jira does not sign comments, so someone who can post as the uploading account (for example with its API token) or a Jira admin could still plant a matching record. For high-stakes evidence keep the "Copy result" text or the manifest hash somewhere you control.
- **Run folders** are created owner-only (0700 on macOS). FileVault or BitLocker is advised for data at rest.

## Honest boundaries

- **Other programs running as the same OS user are not kept out.** They can read your run folders and the session-secret file, and they can talk to the app's socket or pipe, just as they could read your screenshots anyway. The protections above stop other users on the machine and remote callers, not malware already running as you.
- **Masking is pattern-based.** It is tested against a seeded corpus, but it can miss data in an unusual format. Screenshots are not masked or blurred. The privacy check is your last look before anything is uploaded.
- **Builds are unsigned** (the project has no budget for certificates). Check downloads against `SHA256SUMS.txt` on the release page.
- **The browser extension is loaded unpacked** (Developer mode), not from a store. Install it only from the folder the app copies it to.
- Windows-specific protections (pipe DACL and peer checks) are verified in CI, not yet on a real PC.

## Design rules we hold ourselves to

- No `unsafe` in the core (`unsafe_code = "forbid"`). The few `unsafe` blocks in the desktop app and native host are plain OS calls, each allowed explicitly.
- Untrusted text (test case files, web pages, Jira) is escaped before it is shown or written to a report.
- Every refusal is visible: no setting, key or file is dropped without a notice.

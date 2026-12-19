# Proposal: logs for any app under test (final, v1.0 — after 3 review rounds)

Status (19 Dec 2026): still awaiting the owner's approval; not planned for build. Exploration only. Owner request, 19 Dec 2026: "Should log support work for apps as well? Ask where the test runs (Chrome by default); when a step fails, offer to add logs."

## 1. Product owner view

**Problem.** The browser plugin (spec section I) only helps people testing web apps in Chrome or Edge. Testers of desktop and mobile apps still file Fail reports with screenshots only. The developer then asks for the logs, and by then they are gone or mixed with later activity.

**Goal.** On any Fail, the tester can attach the logs from around the failure in 2 actions after typing the actual result. They never need to know where those logs live.

**Decisions:**
- Run setup asks **"Where are you testing?"** once per test case, and the answer is remembered. The default is **Chrome**. A Quick run silently reuses the last answer. When the plugin isn't connected, the choice reads **"Chrome (plugin not connected)"**, so nobody assumes logs are on.
- Logs are **offered, never forced**. The Fail panel's Logs tab appears only when the target has a source that works on this machine right now.
- **Window:** from 2 minutes before Fail until the tester presses Continue in the Fail panel. Collection runs when the panel opens. New lines that arrive while the panel is open are shown as "+N new lines" in the preview and the footer, so they are **previewed before Continue commits them**. Nothing unseen is attached. The tester can widen the start to 5 or 15 minutes. Nothing is collected outside a run.
- **Later status changes:** if a step becomes Fail later, in Review, and the window is no longer available (logcat ring buffer, rotated file), the tab says "Logs from 14:30 are no longer available" and offers Attach file.
- **Masked preview, inline,** before anything is attached.
- The report cover gets a **"Logs captured"** line ("3 steps with logs"). Jira upload attaches the log files with the report (M9), after the privacy check (M10) lists them as rows that can be left out.

**v1 scope, delivered in this order (T-shirt size):**
1. **Log file or folder** (M): any app on any OS.
2. **Crash reports** (S): the most valuable evidence for a Fail, and a standard user can read them. Sources:
   - macOS: `~/Library/Logs/DiagnosticReports/*.ips` for the app
   - Windows: WER and the "Application Error" 1000 / ".NET Runtime" 1026 events
   - Android: the `crash` buffer and ANR / "Process died"
3. **Mac and Windows system logs** (M): the unified log and the Event Log.
4. **iOS Simulator** (S): `xcrun simctl spawn booted log show` reuses the macOS parser, so it costs almost nothing.
5. **Android logs** (L): gated on spike SP-L2 and on a pilot check that Android testers exist.

The browser console from the plugin also joins the same Logs tab.

**v1.1:** iOS devices, and auto-detecting the app under test beyond the first-capture suggestion.

**Success metrics.** There is no telemetry by default, so:
- *Adoption:* from the run files pilot testers choose to share, the share of Fail steps on non-web targets with an `EvidenceAdded` event of kind `log`. The target is 40% or more. "Logs attached" is also added to the opt-in usage counts.
- *Speed:* in moderated pilot sessions, the median time from Fail to Attach is 10 s or less.
- *Safety (leading indicator):* a seeded corpus of real log lines gives **0 unmasked secrets** before the pilot starts.

**Out of scope:** live log streaming in the bar, log analysis or AI summaries, and network capture for native apps (needs a proxy, later).

## 2. Design

**Plain words everywhere:** "Mac logs", "Windows logs", "Android logs", "Crash reports" and "App log file". Words like logcat, unified log and USB debugging appear only in the help text.

**Run setup row "Where are you testing?":** a dropdown plus a status chip. The chip shows text and an icon, never colour alone. At the first capture of a run, the app suggests the app in front: "Testing Slack? Use its logs [Yes]". The Android tools row in the pre-check shows only when Android is chosen.
- **Chrome** (default) · **Edge:** "API calls and console: on" or "Plugin not connected — Connect".
- **Other browser:** "Logs: add a log file in Settings".
- **Desktop app:** the tester types the name or picks the .app or .exe once per test case, and can add a log file. The chip lists what is ready: "System log: ready · Log file: not set".
- **Android:** the device list, with "logcat: ready" or one problem plus its fix ("USB debugging is off — How to fix").
- **API only / other:** "No logs; use Attach file".

**Fail panel (480×360, body 248 px).** The existing tabs are Result · API calls · Console. **Console is renamed "Logs"**, with the key Cmd/Ctrl+3 as before. That way the panel doesn't get a 4th tab.
- **Source list:** one row per source, with a checkbox, a name, a line count and the window ("System log · 214 lines · 14:30:10–14:32:20"). Sources containing errors are **preselected**. The list uses the ↑↓ and Space keys (PRD keyboard rules).
- **Preview:** the existing side sheet shows the masked text of the selected source, with a search box, and error lines highlighted with an icon as well as colour.
- **No separate Attach button.** This follows the Fail panel's pattern: the footer summarises what is selected ("2 calls · Mac logs · crash report"), and **Continue** (Cmd/Ctrl+Enter) commits it. With errors preselected, the flow is **Logs tab → Continue**.
- **The Fail panel header** names the target: "Logs from: Slack (Mac) · Change". A stale Quick-run target is visible straight away.
- **The tab label** is "Logs (n)", where n is the number of selected sources, like the other tabs.
- **States**, each one line with one action:
  - "Collecting…" (spinner)
  - "Timed out after 5 s — Retry"
  - "Needs permission — Fix"
  - "Device unplugged — Retry"
  - "0 lines in the last 2 min — Widen to 5 min"
  - "Earliest lines dropped (5 MB limit)" on the row: the lines nearest the Fail are always kept
  - no source: "No logs for <target>. [Attach a log file…] [Change where you test]"
- **Nudge:** the "Logs (n)" label counts the preselected error sources, and is announced through `aria-live="polite"`. There is no dialog.

**Report:**
- Each step gets a "Logs" block: the source, the window, the line count, "truncated" if capped, and the first 20 error lines (or the last 20 lines).
- The full masked text is a file next to the report.

## 3. Engineering

**The trait** (desktop crate; the core stays pure and wasm-safe):

```rust
trait LogSource {
    fn id(&self) -> SourceId;                 // kind + identity: bundle id / package / device serial / file path
    fn availability(&self) -> Availability;   // Ready | NeedsAction{reason, fix} | Unsupported
    fn start(&mut self, run: &RunCtx) -> Result<()>; // optional rolling capture / file offsets
    fn collect(&self, w: Window, cancel: &CancelToken) -> Result<Collected>;
    fn stop(&mut self);
}
struct Window { from_wall, to_wall, from_mono, to_mono }   // in memory only; persisted as wall + offset
struct Collected { lines: Vec<LogLine>, truncated: bool, source_clock_offset_ms: i64, schema: u16 }
```

| Source | How | Notes |
| --- | --- | --- |
| **macOS unified log** | `/usr/bin/log show --style ndjson --info --no-backtrace --start --end --predicate`. The predicate uses the **real executable path, resolved from the running process** (a bundle-path guess returned 0 events in review), `OR subsystem BEGINSWITH "<bundle id>"`. The output is parsed as a stream, stopping at the `finished` line; only timestamp, level, subsystem, category and message are kept. Debug-level messages are never stored by macOS, and the help text says so. | Called by absolute path (`log` is a zsh builtin). A busy process gives about 3k lines per minute, so cap while parsing. **Limit:** dynamic strings from third-party apps are often `<private>`; we measured about 20k redactions in 2 minutes. The proposal says so, and the log file is the main source for apps you don't own. **SP-L1:** non-admin access is still unproven. |
| **Windows Event Log** | `EvtQuery` (`windows` crate) with `EvtQueryReverseDirection`; XPath on `TimeCreated`. The crash providers (Application Error, .NET Runtime, WER) are filtered by **exe name** in the event data, and the app's own channel is used when it exists and is readable | A standard user can read Application; many app channels and Security need admin, and show as NeedsAction. **SP-L4:** performance. |
| **Log file or folder** | Picked once per test case. At run start, the size and identity of each file are recorded: inode on Unix, volume serial plus file index on Windows through `GetFileInformationByHandle` (`file_index` is nightly-only). At Fail, the folder is re-globbed for new files. A size below the saved offset means copytruncate, so the file is read from 0. Gzipped rotations are skipped and noted. Lines inside the window are read when they have parseable timestamps (common formats); lines with no timestamp join the entry before them; otherwise everything since the run start offset is read. | Read-only, opened with share-read. "File locked by the app" shows as NeedsAction. Non-UTF-8 text is decoded lossily, and binary files are refused. |
| **Android logcat** | `adb` by absolute path. It is found on PATH or in the SDK's default `platform-tools` folders, and shown in the pre-check row. Always `-s <serial>`. The first choice is `logcat -d -b main,system,crash -v epoch,uid -T <epoch>`, with no background process. Only if SP-L2 shows the buffer is too short does a rolling capture run from run start. Filtering is by the package's **uid**, which survives restarts. The host–device clock offset (`adb shell date +%s%N`) is recorded at run start and at each Fail. | **The rolling file holds an unmasked log of the whole device**, so it is created 0600 in the app data dir (never /tmp), deleted at run end, swept at startup if orphaned, and its child process is killed on Resume or quit. adb missing or unauthorised shows as NeedsAction. |
| **Crash reports** | macOS: new `.ips` files for the app's executable in `~/Library/Logs/DiagnosticReports` or `DiagnosticReports/Retired/` within the window. Windows: the WER and Application Error / .NET Runtime events above. Android: the `crash` buffer plus ANR in `system`. | Readable by a standard user. A crash report is never truncated. |
| **iOS Simulator** | `xcrun simctl spawn booted log show …`, using the macOS parser | Needs the full Xcode (Command Line Tools alone fail); otherwise NeedsAction. |
| **Browser console** | From the plugin (S7) | Already designed. |

**Safety for external tools:**
- Never run through a shell. Arguments are passed as an array.
- Predicate values and package names pass a strict character allowlist.
- Each source has a 5 s timeout, after which the child process is killed and partial results are kept.
- Collection runs off the UI thread and can be cancelled when the tester leaves the panel or the run.

**Masking (blocker in round 1).** Log lines are free text, so the plugin's field-name masking is not enough. A line tokenizer in `testmate-core/mask` runs on the **message field only** (not on timestamps or crash memory addresses). It reuses `mask_json` and `mask_url` on embedded JSON and URLs, and masks:
- `key=value` and `key: value` pairs, when the key matches the mask list ("address" is matched only as a word, not inside "memory address")
- `Bearer …` and `Basic …` tokens
- JWTs
- email addresses
- phone numbers
- IBAN and UPI IDs
- card numbers that pass Luhn **and** have a known card prefix (IIN) and 13–19 digits in grouped or plain form, so plain order IDs are not masked
- long hex or base64 strings over 32 characters next to the words token, key or secret

Two corpus tests:
- seeded secrets: **0 leaks**
- 10,000 benign real log lines: **at most 1% false positives**

**Caps:**
- 5 MB per source per step, and 20,000 lines. Exception: a crash report is attached whole, up to 20 MB.
- When a cap is hit, the file and the report say "truncated", and Collected.truncated is set.

**Compatibility (round 3).** `EventKind` and `EvidenceKind` get a `#[serde(other)] Unknown` variant **one release before** log evidence ships, so older builds skip unknown kinds instead of failing to replay. `SCHEMA_VERSION` is bumped only for breaking changes, and an app that meets a newer schema says "This run was made by a newer version". Spike SP-L3 proves this.

**Unsafe code:** `EvtQuery` and `GetFileInformationByHandle` are `unsafe`. They live in one new allowed module, `platform/win_logs.rs`, next to the existing one. The dependency is the `windows` crate with the `Win32_System_EventLog` and `Win32_Storage_FileSystem` features.

**Files and events (round 2 blocker):**
- No new event type. Older apps can't replay unknown `EventKind` tags, and the existing delete, privacy and export code already handles evidence. A log becomes **`EvidenceKind::Log`** (next to `Api` and `Console` in `testmate-core/src/model.rs`), recorded with the existing `EvidenceAdded` and `EvidenceRemoved` events, plus an optional `log` meta: `{ source_id, from, to, lines, truncated, clock_offset_ms }`, all wall-clock with offset.
- The monotonic time is never persisted.
- Files: `files/step-{stepId}_a{attempt}_log-{K}.txt`, so a Retry never overwrites. The source ID is kept unsanitised in the meta, and the hashes go in the manifest.

**Pre-check:** optional rows "Android tools (adb)" and "Log access" (macOS log, Windows Event Log). They never block Start.

**Spikes before build:**
- SP-L1: macOS `log show` as a standard user.
- SP-L2: how long the logcat ring buffer lasts on 3 common devices.
- SP-L3: version compatibility. Old builds must skip unknown evidence kinds (see the compatibility rule).
- SP-L4: EvtQuery speed on a large Application log.

## 4. QA

**CI (every commit), with fake runners:** fixtures of real output from `log`, EvtQuery, logcat and log files. They test:
- the parsers
- windowing with clock offset
- caps and truncation
- the masking corpus (0 leaks)
- predicate injection strings, which are refused
- the timeout path

**Nightly real targets** (they poll for a marker line until a deadline; never a fixed sleep):
- macOS runner: a real `log show` for a test helper that writes known lines.
- Windows runner: a real event written with `eventcreate`, then queried.
- **Only if SP-L2 passes:** Android emulator on ubuntu-latest with KVM (android-emulator-runner, AVD snapshot cached, boot retried once). The logcat module lives in a crate that builds on Linux. Apple-silicon macOS runners have no nested virtualisation.
- **Standard-user jobs:** GitHub runners are admin, so the job creates a user (macOS `sysadminctl -addUser` with `sudo -u`; Windows `New-LocalUser` with `Start-Process -Credential`) and asserts the NeedsAction rows.
- UI: mock-backend scenarios in `ui-tests` for every Logs tab state.

**Edge cases:**
- the app restarted during the run (new PID)
- helper and XPC processes
- two apps with the same name
- a file rotated mid-run
- a file with no timestamps
- the device clock ±5 min
- the time zone changed (F1)
- device unplugged at Fail
- adb missing or unauthorised
- the timeout fires
- 0 lines in the window
- huge lines
- binary or non-UTF-8 files
- `<private>` lines
- two Fails within 10 s (overlapping windows, each one complete)
- leaving the panel or run during collection
- collecting while the bar is hidden
- Resume after a crash during collection
- export with a log file missing or changed (hash mismatch, refused like images)

**Acceptance:**
- **AC-L1:** with errors present and the actual result typed, Logs tab → Continue attaches them (2 actions). **AC-L1.N1:** with no source ready, the empty state offers Attach file, and Continue attaches nothing.
- **AC-L2:** the attached file equals the preview as last shown (including any "+N new lines") byte for byte.
- **AC-L3:** each source times out at 5 s or less and shows "Timed out — Retry". **AC-L3.N1:** after a timeout, partial lines are kept and flagged.
- **AC-L4:** the caps hold, with "earliest lines dropped" in the file and the report.
- **AC-L5:** the manifest hash matches every log file. **AC-L5.N1:** a changed or missing log file is refused at export, like an image.
- **AC-L6:** the report excerpt is at most 20 lines.
- **AC-L7:** golden test: a run with no target chosen produces a session.jsonl and an export identical to today's.
- **AC-L8:** the seeded-secret corpus has 0 leaks, and the benign corpus has at most 1% false positives.
- **AC-L9:** a Fail set later in Review, after the window has expired, shows "no longer available" and never attaches wrong-time logs.
- **AC-L10:** a crash of the app under test inside the window appears as a "Crash report" source on Mac (`DiagnosticReports` and `Retired/`) and on Windows (WER / Application Error), preselected.
- **AC-L11:** with full Xcode installed, the iOS Simulator source reads the booted simulator's log. Without it, it shows NeedsAction.
- **AC-L12:** "Where are you testing?" defaults to Chrome, is remembered per test case, and a Quick run reuses the last answer, shown in the Fail panel header.
- **AC-L13:** an older app build opens a run that contains log evidence without failing. Log steps are shown as "evidence from a newer version".

## Doc changes this proposal makes elsewhere (round 3)
- **Spec I4 and the PRD Fail panel:**
  - the "Console" tab becomes "Logs", and the browser console is one of its sources
  - console lines use the same window as other logs (2 min before to Continue), not −30 s/+5 s
  - files are `step-{id}_a{attempt}_log-{K}.txt`, with source `browser-console`
  - attaching happens through Continue on every tab
  - the number on every tab means selected items: "API calls (2)", "Logs (1)"
- **PRD "Connect browser":** "pairing code" is removed and replaced by "connected" (spec I2).

## Review log
- **Round 1** (product, design, engineering, QA): changes made in this draft:
  - scope cut to 4 sources
  - Console merged into Logs, so the panel keeps 3 tabs
  - 2-click flow with errors preselected
  - the free-text masking tokenizer
  - the `<private>` limit documented
  - bundle-path predicate, output trimmed and capped
  - trait extended with clock offset, cancellation, truncation and identity
  - external tools by absolute path, with no shell and an allowlist
  - metrics changed to shared run files plus a leading safety corpus
  - CI fakes plus nightly real-target and standard-user jobs
  - the added edge cases
- **Round 2** (product, design, engineering, QA): changes made in this draft:
  - crash reports, iOS Simulator and a delivery order by size added
  - the window runs until Continue: collected when the panel opens, the tail refreshed at Continue
  - Continue commits the attachment; there is no Attach button; the label shows "Logs (n)"
  - plain-language names and a frontmost-app suggestion
  - logs stored as `EvidenceKind::Log` instead of a new event, with attempt-safe file names
  - Windows file identity, copytruncate and locked files handled
  - logcat: `-d -T` first, uid filter, `-s` serial, system buffer, and a protected and cleaned-up rolling file
  - unified log: `--info`, real exe path, stream end
  - masking: message field only, IIN-gated Luhn, phone, IBAN and UPI, and a false-positive budget
  - emulator on Linux with KVM, created standard users, marker polling, AC IDs with negatives
- **Round 3** (sign-off, verdict "Ready with these edits"; all applied):
  - a compatibility rule (`#[serde(other)]` one release ahead, AC-L13, spike SP-L3)
  - the "2 actions" counted after the actual result is typed
  - new lines previewed as "+N" before Continue commits them
  - the Console→Logs doc changes listed
  - the metric counts `EvidenceAdded` of kind log
  - a crash-report size exception and `Retired/`
  - the unsafe Windows module and crate features
  - AC-L10 to AC-L12
  - the Android nightly gated on SP-L2

## Build estimate
About 25 developer-days without Android and about 30 with it:
1. Spikes SP-L1 to SP-L4: 2 days.
2. Core: compatibility, Log meta, masking tokenizer and both corpora: 4 days.
3. Log file or folder source, then crash reports: 3 + 2 days.
4. Fail panel Logs tab (with the Console merge), Run setup row, report block: 5 days.
5. Mac and Windows system logs, then the iOS Simulator: 4 + 1 days.
6. QA: CI fakes, nightly jobs, standard-user jobs, UI states: 4 days.
7. Android, only after SP-L2 and the pilot check: 5 days.

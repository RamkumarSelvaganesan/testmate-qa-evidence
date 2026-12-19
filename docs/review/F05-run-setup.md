# F05 Run setup: feature review

**Feature:** PRD SCR-02 Run setup and D3 edge cases EC-3.01–3.07: tester, Jira key, environment (base URL, build, browser, account), case pick, Start. Also the U1 defaults (spec-bar-and-review-edit.md: the case's key and title, tester and environment from the last run), the E8 limits, and how this screen relates to `testmate.yml`.
**Reviewed:** 19 Dec 2026, on the mock UI (ui-tests/tests/mock-backend.js) in Chrome through Playwright, port 4495. The Rust code (`session.rs` `setup_defaults` and `start`, `commands/run.rs`) was read for the backend rules.

## Summary

Run setup is the last screen before evidence collection. What the tester types here is printed on the report cover, so a wrong tester name or Jira key ends up in an audit document.

The basics work:
- Start stays disabled until a case is picked.
- The case's Jira key is filled in from the file.
- An empty Tester and a bad key each get an inline error, and focus moves to the field.
- ` qa-123 ` is normalised to `QA-123`.
- The next run keeps tester, URL and browser and clears build, account and key.
- Enter starts the run.

There are two problems with defaults. Both silently put the wrong value on the report:
- A Jira key the tester typed is wiped when they then pick a case that has no key (shot 09).
- Changing **Settings → Tester name** has no effect after the first run, because the last run's tester always wins.

![Run setup: open TC-014.csv, pick the case, fill the run details, Start run → capture bar](F05/run-setup-main.gif)

[Watch the full video (MP4)](F05/run-setup-main.mp4)

<video controls width="800" src="F05/run-setup-main.mp4"></video>

Second clip, the error and fix path:
1. Start is disabled.
2. Empty Tester and `QA 1423` are entered.
3. The Tester error shows (only that one).
4. The tester's name is typed.
5. The key format error shows.
6. Typing `qa-1423` is accepted and the run starts.

[run-setup-errors.mp4](F05/run-setup-errors.mp4) · ![Error and fix path](F05/run-setup-errors.gif)

<video controls width="800" src="F05/run-setup-errors.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Opened, no case picked, Start disabled (no reason shown) | [01 light](F05/01-setup-no-case-light.png) · [dark](F05/01-setup-no-case-dark.png) |
| Case picked: Jira key QA-1423 filled from the file | [02 light](F05/02-case-picked-light.png) · [dark](F05/02-case-picked-dark.png) |
| All run details filled (demo values) | [03 light](F05/03-details-filled-light.png) · [dark](F05/03-details-filled-dark.png) |
| Empty Tester + bad key: only the Tester error shows | [04 light](F05/04-tester-empty-error-light.png) · [dark](F05/04-tester-empty-error-dark.png) |
| Jira key `QA 1423`: inline format error | [05](F05/05-jira-bad-format-light.png) · [17 dark `qa_14`](F05/17-jira-bad-format-dark.png) |
| App base URL near the 200 limit: counter | [06](F05/06-url-counter-near-limit-light.png) |
| App base URL over the limit: the error appears above the buttons, not under the field | [07](F05/07-url-over-limit-light.png) |
| File with 3 cases and 2 skipped rows | [08](F05/08-three-cases-bad-rows-light.png) |
| Typed QA-123, then picked TC-022 (no key): the typed key is wiped | [09](F05/09-typed-key-lost-on-pick-light.png) |
| Keyboard: focus ring on the case radio, picked with Space | [10](F05/10-keyboard-case-radio-light.png) |
| Next run: tester, URL and browser kept; key, build and account cleared | [11](F05/11-second-run-defaults-light.png) |
| Back to Home and open again: details kept, case pick lost | [12](F05/12-back-and-return-light.png) |
| Long values: inputs clip, no way to see the full value | [13](F05/13-long-values-light.png) |
| Windows: same screen, no platform differences | [14](F05/14-windows-light.png) |
| 720 px window: two columns still fit, Start in view | [15](F05/15-min-width-720-light.png) |
| testmate.yml next to the file: trust prompt on top of Run setup | [16](F05/16-trust-prompt-over-setup-light.png) |

## Persona findings

### Product owner (PM, team lead)
- **Works:**
  - The flow from file to bar is three actions: pick, (optionally) type, Start.
  - The U1 rule (keep what rarely changes, clear what changes per run) is right and works ([11](F05/11-second-run-defaults-light.png)).
  - Empty fields are allowed, as EC-3.05 says.
- **Problems:**
  - SCR-02 promises more than is built:
    - OS, screen and locale pre-filled;
    - region/locale/currency, feature flags, test data and "data reset" fields;
    - a search on the case list;
    - "Tab under test" when the extension is connected.
  - Only the OS is recorded, silently. `Environment.screen` and `locale` exist in the model but are never filled.
  - EC-3.04 (P1, v0.9) is not built: a valid but non-existent Jira key is not checked at Start.
- **Value ideas:**
  - Let a team's `testmate.yml` set run defaults (base URL, browser). Then a QA lead sets them once, not every tester.
  - With a one-case file, pick the case automatically.

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - The layout is clear in both themes. The "printed on the report cover" hint explains why the fields matter.
  - "Test account and role (no password)" is good protective copy.
  - Focus rings are visible ([10](F05/10-keyboard-case-radio-light.png)).
  - Inline errors use `role=alert`.
- **Problems:**
  - Start run is disabled with no visible reason ([01](F05/01-setup-no-case-light.png)). The capture bar's disabled Finish does show its reason (U12).
  - Validation shows one error at a time: an empty Tester hides the bad key until the next click ([04](F05/04-tester-empty-error-light.png)).
  - The over-limit errors for Title, URL, build, browser and account go to the form-level line above the buttons, not under their field, and are not linked with `aria-describedby` ([07](F05/07-url-over-limit-light.png)).
  - No field gets `aria-invalid`.
  - Dark theme: the Start run button is white on `#6b8cff`, which is 3.08:1 and fails AA ([03 dark](F05/03-details-filled-dark.png)). This is the same shared token as F01.
  - Long values clip with no way to read them ([13](F05/13-long-values-light.png)).
  - Nothing says that empty fields print as "Not recorded", or that the OS is added automatically.
- **Checked and fine:** light hint text #5b6070 on white is about 6.3:1; dark error #ff8a80 on #1e2127 is above 7:1.

### Engineer (frontend, backend, performance, security)
- **Works:**
  - The backend re-checks everything: trim, E8 limits, key normalisation, empty tester. So the UI is not the only guard.
  - Run folders are created atomically (EC-3.06, via `begin`).
  - The account field takes no password, and nothing here is sent to the network.
- **Problems:**
  - `run_setup_defaults` runs on every case pick (6 picks = 6 calls). In Rust it calls `list_runs()`, which reads and replays **every** run's event log, then loads the newest run again. All of this happens under the AppState lock, just to return the picked case's Jira key.
    - Cost: about 1.6 ms for one large log (perf notes), so it grows linearly with Recent runs.
    - The case's key is already known from the import, so this is pure waste.
  - Race in `openSetup`: the no-argument `setupDefaults()` is async and overwrites Tester, URL and browser when it resolves. If the tester types first (or picks a case first on a slow disk), their input is replaced.
  - A pick calls `put('f-jira', d.jiraKey ?? '')` with no condition. That is the root cause of the wiped key ([09](F05/09-typed-key-lost-on-pick-light.png)).
  - The Settings tester is only a fallback for the very first run: `setup_defaults` prefers `last.header.tester`. The mock does the same, so no test catches it.
- **Ideas:**
  - Add `jiraKey` to the import `CaseView` and fill the key in the UI, with no IPC.
  - Find the newest run by `started_ms` from a light header read (or keep `last_setup` in prefs) instead of replaying every log.

### QA (functional, exploratory, basics checklist)
- **Passes:**
  - EC-3.01 Start disabled;
  - EC-3.03 inline format check;
  - EC-3.05 empty allowed;
  - EC-3.07 tester default and editable;
  - U1-1 defaults;
  - U11-1 whitespace tester;
  - lowercase key normalised;
  - Enter submits;
  - Back keeps typed values;
  - Tab order is logical (Back > case > Tester > Jira > URL > Build > Browser > Account > Cancel > Start).
- **Basics checklist failures:**
  - Silent data loss: a typed Jira key is wiped on pick.
  - A setting that does nothing: Settings → Tester name after the first run.
  - Errors are not all shown at once.
  - A disabled action has no reason.
- **Gaps:**
  - EC-3.04 is not built.
  - The test plan has no row for "typed key then pick", "Settings tester change", or "over-limit field error placement".
  - The mock mirrors the backend's Settings-tester rule, so the bug is invisible in the suite.

### Real users
- **New tester (day one):** "Why can't I click Start run?" With one case in the file, the answer (pick the radio) is not obvious ([01](F05/01-setup-no-case-light.png)).
- **Senior tester:** types the key first out of habit, then picks the case, and the key is gone. They notice only when the report or the Jira upload goes to the wrong place, or nowhere. Enter to start is appreciated.
- **QA lead:** wants the team's base URL and browser set once in `testmate.yml`. Today each tester types them, and spelling varies across reports.
- **IT admin:** nothing here touches secrets. The "(no password)" label is the right nudge.
- **Developer reading the report:**
  - Needs build and commit. It is cleared per run (correct) but never required. A "Not recorded" build makes a bug report weaker.
  - Screen and locale are never recorded.
- **Auditor:** the tester name on the cover must be the person who ran the test. A renamed tester (Settings) still shows the old name on every new run.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F05-1 | A typed Jira key is wiped when a case without a key is picked; switching cases always overwrites ([09](F05/09-typed-key-lost-on-pick-light.png)) | QA, senior tester, auditor | H | S | On pick, replace the key only if the field is empty or still holds the previous case's file key. Never clear a key the tester typed. | Fix now |
| F05-2 | Settings → Tester name is ignored after the first run: `setup_defaults` always prefers the last run's tester | Auditor, dev reader, QA | H | S | Tester default = Settings tester when set, else the last run's tester, else the OS user. Align the mock. Add a test: change in Settings → next setup shows it. | Fix now |
| F05-3 | One error at a time. Over-limit errors for URL, build, browser, account and title show above the buttons, not under the field. No `aria-invalid` or `aria-describedby` ([04](F05/04-tester-empty-error-light.png), [07](F05/07-url-over-limit-light.png)) | UI, a11y, QA | M | S | Validate all fields on Start and put each message under its field (`field-error` span per input) with `aria-invalid`. Focus the first invalid field. | Fix now |
| F05-4 | Start run is disabled with no visible reason; a one-case file still needs a click ([01](F05/01-setup-no-case-light.png)) | New tester, UI, PO | M | S | Auto-pick when the file has exactly one case. Otherwise show the hint "Pick a case to start." next to the disabled Start (same pattern as U12). | Fix now |
| F05-5 | Every case pick calls `run_setup_defaults`, which replays every run log under the AppState lock to return a key the UI already could know | Eng (perf) | M | S | Add `jiraKey` to the import `CaseView` and fill it in the UI with no IPC on pick. Make `setup_defaults` read only the newest run (a header read or a cached `last_setup`). | Fix now |
| F05-6 | The open-time `setupDefaults()` can overwrite what the tester already typed (async race) | Eng, QA | L | S | Fill only fields that are still empty or unchanged since open. Ignore a stale response. | Fix now |
| F05-7 | Dark theme: white text on the primary button is 3.08:1, which fails AA ([03 dark](F05/03-details-filled-dark.png)) | A11y | M | S | Shared token fix, as in F01: dark text #15171b on #6b8cff (5.83:1) | Fix now |
| F05-8 | Nothing says empty fields print "Not recorded", or that the OS is added automatically | UX writer, new tester | L | S | One hint line under the form: "Empty fields print as 'Not recorded'. macOS 15.2 is added automatically." | Fix now |
| F05-9 | Back → open again loses the case pick but keeps the old key ([12](F05/12-back-and-return-light.png)) | QA | L | S | Keep the pick while the same file is loaded | Later |
| F05-10 | Long values clip with no way to read them ([13](F05/13-long-values-light.png)) | UI | L | S | `title` mirroring the value, or a two-line textarea for URL and account | Later |
| F05-11 | EC-3.04 (P1, v0.9) not built: a valid but unknown Jira key is not checked at Start | PO, QA lead | M | M | When Jira is set up and online, check in the background after Start and warn in the bar ("QA-1423 not found or no access; upload will ask again"). Never block. | Later |
| F05-12 | Case list has no search and no priority (see F03-11) | Senior tester | M | M | Tracked as F03-11 | Later |
| F05-13 | SCR-02 environment scope not built: OS, screen and locale prefill; region/currency, flags, test data and reset; Tab under test. `screen` and `locale` are never filled. | PO, dev reader | M | M | Owner: trim SCR-02 to the shipped fields for v0.9 and move the rest to v1.0, or build the prefill now (screen and locale are cheap in Rust) | Owner decision |
| F05-14 | `testmate.yml` cannot set run defaults (base URL, browser), so each tester retypes them | QA lead, PO | M | M | Owner: allow a `run:` block (`baseUrl`, `browser`) in a trusted project file. No secrets, so it is safe under the J-R1 rule. Precedence is shown as in Settings. | Owner decision |

## Docs impact (when each Fix-now item lands)

| ID | Docs to change |
| --- | --- |
| F05-1 | USER-GUIDE §3 "Run setup" step 2, Jira bullet: "filled in from the file's Jira column; a key you typed is kept". test-plan: new row, typed key then pick → key kept (★ fail on old code). CHANGELOG. |
| F05-2 | USER-GUIDE §3 "Run setup", the last-run sentence ("keeps your name … from the last run" becomes "uses your Settings name, else the last run's"). USER-GUIDE §11 General, Tester name. PRD EC-3.07 note. ipc-contract: `run_setup_defaults` line ("tester comes from Settings, else the last run"). spec-bar-and-review-edit.md U1 text. test-plan U1 rows. CHANGELOG. |
| F05-3 | USER-GUIDE §3 "Run setup" (errors show under each field). test-plan: new rows (all errors at once; over-limit error under its field). CHANGELOG. |
| F05-4 | USER-GUIDE §3 "Run setup" step 1 ("A file with one case picks it for you"). PRD EC-3.01 behaviour (reason text, auto-pick). test-plan EC-3.01. CHANGELOG. Screenshot `guide/images/run-setup.png` if the hint shows at default width. |
| F05-5 | ipc-contract: import `CaseView` gains `jiraKey`; `run_setup_defaults {caseId}` no longer needed on pick. test-plan perf note. CHANGELOG (internal). The UI tests that count `run_setup_defaults` calls. |
| F05-6 | test-plan: new row (typing before defaults resolve is kept). CHANGELOG. |
| F05-7 | CHANGELOG. test-plan a11y contrast row. Guide screenshots in dark theme only if any are retaken (none today). |
| F05-8 | USER-GUIDE §3 "Run setup" ("Empty fields are allowed…" paragraph: mention the hint and the auto OS). CHANGELOG. Screenshot `guide/images/run-setup.png`. |

No extension docs are affected. "Tab under test" (F05-13) would touch extension/README.md and PROTOCOL.md only if it is built.

## Metrics

Mock UI in Chrome (Playwright), 920×680, 3 runs. The times include Playwright round-trips.

| Measure | Result |
| --- | --- |
| Home → click Open test cases → Run setup painted | 42 / 37 / 40 ms |
| Pick a case (incl. a 120 ms wait in the script) | 149 / 147 / 148 ms, so about 28 ms of work |
| Start run → capture bar shown | 29 / 23 / 24 ms |
| Invokes for open | `import_open` 1, `run_setup_defaults` 1 (plus boot: `app_state` 1, `settings_get` 2, 3 event listens) |
| Invokes per case pick | `run_setup_defaults` +1 each (6 picks = 6 calls) |
| Invokes for Start | `run_start` 1 |
| Rust cost per `run_setup_defaults` | `list_runs()` replays all N run logs, then `load_run` replays the newest again (≈1.6 ms per large log, per the perf notes), under the AppState lock |
| Tab order from open | Back > case radio > Tester > Jira > URL > Build > Browser > Account > Cancel > (Start when enabled) |
| Focus at open | the `Run setup` heading (tabindex −1) |
| Enter in a field | starts the run |
| Contrast, light | hint #5b6070 on white ≈ 6.3:1 ✓; error #b42318 ✓; Start white on #2456e6 ✓ |
| Contrast, dark | Start white on #6b8cff = 3.08:1 ✗ (F05-7); error #ff8a80 on #1e2127 ✓ |
| Media | run-setup-main.mp4 70 KB (13 s) and .gif 643 KB; run-setup-errors.mp4 75 KB (12 s) and .gif 620 KB; 21 PNG shots |

Capture script: `/private/tmp/claude-501/s/013641708248/scratchpad/review/f05.js` (`ONLY=shots|metrics|videos`).

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass. I explored the mock UI on port 4505 and read the code (`ui/app.js` setup block, `ui/index.html`, `session.rs` `start`/`setup_defaults`/`list_runs`, `testmate-core/src/import.rs`). An invoke wrapper injected delays, file keys, non-Latin titles and backend errors.

Probe script: `/private/tmp/claude-501/s/013641708248/scratchpad/review/p2f05.js` (raw results in `p2f05-out.json`). No item was marked Fixed when this pass ran, so there were no fixes to re-check.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F05-1 | Confirmed. The fix should also cover the stale pick response (P2-2). | `ui/app.js` `setupDefaults(caseId)` calls `put('f-jira', d.jiraKey ?? '')` with no condition. |
| F05-2 | Confirmed | `session.rs` `setup_defaults` uses `settings.tester` only when there is no last run. The mock does the same with `lastSetup.tester`. No UI test calls `run_setup_defaults`. |
| F05-3 | Confirmed | `setupError(id, null, msg)` sends over-limit errors to the form-level `.error`. The submit returns at the first error. There is no `aria-invalid` anywhere in `ui/`. |
| F05-4 | Confirmed. Underrated a little: Enter with no case picked also does nothing and shows no message (P2-4). | The submit handler has `if (imported && !picked) return;`. |
| F05-5 | Confirmed. Raised: the per-pick IPC also causes the stale-key race (P2-2). | `list_runs()` reads and replays every `events.jsonl`, then `load_run` replays the newest again, all under `lock(&state)`. |
| F05-6 | Underrated, L → M | With a 400 ms delayed response, a typed Tester `Priya` became `Demo Tester`, and a typed URL was **wiped to empty**: `put` writes `''` because `''` is not null. The delay grows with the number of runs (see F05-5). |
| F05-7 | Confirmed | Shared `--accent: #6b8cff` in dark theme with white text. |
| F05-8 | Confirmed. The hint text must change: OS, screen and locale will all be added automatically (owner decision). | No hint in `index.html`. |
| F05-9 | Confirmed | `openSetup` sets `picked = null`. The key stays when `setupFresh` is false. |
| F05-10 | Confirmed | Inputs have no `title` attribute and no wrap. |
| F05-11 | Confirmed | `start` makes no network check. |
| F05-12 | Confirmed | Tracked as F03-11. |
| F05-13 | Decided by the owner (no longer an Owner decision) | Build the OS, screen and locale autofill. Region/currency, feature flags, test data and "Tab under test" are Later. |
| F05-14 | Decided by the owner, with one rule to add (P2-7) | A trusted `testmate.yml` may set run defaults: base URL, browser and environment. |

**Totals:** 12 confirmed (2 of them raised in scope), 1 underrated (F05-6), 0 wrong, 2 now decided by the owner.

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **A Jira key from the file cannot be removed.** The tester clears `QA-1423` and starts. The UI sends `jiraKey: ""`, and `session.rs` `start` keeps the file key (`if jira.is_some() { case.jira_key = jira }`). The run still carries QA-1423, so the report cover and the Jira upload go to an issue the tester removed. The mock does the same (`jiraKey \|\| c.jira`), so tests can't see it ([pass2-01](F05/pass2-01-file-key-cleared.png)). | Auditor, senior tester, QA | H | S | The field is the truth. The UI fills it from the file, so whatever `run_start` receives replaces the file key, and an empty value means no key. In the backend: `case.jira_key = jira` always. Align the mock. Add a ★ test (clear the file key → the run has no key) that fails on the old code. | Fix now |
| P2-2 | **Stale key after a fast case switch.** Pick TC-021 (QA-1501), then quickly pick TC-022 (no key). The slower first answer lands last, so TC-022 is shown with QA-1501 and the run is linked to the wrong issue ([pass2-02](F05/pass2-02-stale-key-after-fast-switch.png)). | QA, Eng | M | S | Goes away with the F05-5 fix (`jiraKey` in `CaseView`, filled in the UI with no IPC). If an IPC stays, ignore any answer whose `caseId` is no longer the picked one. | Fix now |
| P2-3 | **Jira keys from the file are not normalised or checked at import.** A Jira column holding a browse link (`https://your-team.atlassian.net/browse/QA-1423`) or `QA 1423` is put into the field as is. Start then blocks with a format error on a value the tester never typed, and the field turns into `HTTPS://YOUR-TEAM.ATLASSIAN.NET/BROWSE/QA-1423` ([pass2-03](F05/pass2-03-file-key-url-rejected.png)). The backend never checks `case.jira_key` from the file, so with P2-1 a bad file key can reach the report. | Senior tester, QA lead, Eng | M | S | In `import.rs`, take the key out of a `/browse/KEY-123` link, trim it and make it upper case. If it is still not ABC-123, drop it and add an import note: "Row N: Jira key 'x' is not in the ABC-123 format; ignored". | Fix now |
| P2-4 | Enter in any field before a case is picked does nothing, with no message | New tester | L | S | Part of F05-4: the same "Pick a case to start." hint, also shown on Enter | Fix now (with F05-4) |
| P2-5 | Forced colours (Windows High Contrast): placeholders show in the same strong colour as typed values, so `https://staging.example.com` looks filled in ([pass2-06](F05/pass2-06-forced-colors-no-case.png)) | A11y, Windows user | L | S | `@media (forced-colors: active) { ::placeholder { color: GrayText } }` | Later |
| P2-6 | Build, browser and account fields have no `dir="auto"`, so an Arabic account name is laid out left-to-right ([pass2-04](F05/pass2-04-tamil-arabic-emoji.png)). Tester, case titles, Tamil and emoji are fine. | Real user (RTL locale) | L | S | Add `dir="auto"` to build, browser and account. Keep the URL field `dir="ltr"`. | Later |
| P2-7 | F05-14 needs an order of precedence, or it repeats the F05-2 bug: if the last run wins, a lead's change to `testmate.yml` never reaches testers who have already run | QA lead, PO | M | S (rule) | Precedence for each field: typed in this setup > trusted `testmate.yml` `run:` value > Settings (tester) > last run > empty. Show where a value came from in a hint ("from testmate.yml"). | Fix now (with F05-14 build) |
| P2-8 | Esc on Run setup does nothing; only Back or Cancel leave the screen | Keyboard user | L | S | Esc = Cancel when no field has unsaved typing, or leave as is | Later |

**Checked and fine in pass 2:**
- Double-click Start followed by Enter sends `run_start` only once.
- A backend error on Start shows in the form line, Start is enabled again, and focus stays on Start ([pass2-07](F05/pass2-07-start-backend-error.png)).
- At 200% zoom (460×340) the page reflows to one column with no horizontal scroll. Start is reached by scrolling ([pass2-05](F05/pass2-05-zoom-200.png), [05b](F05/pass2-05b-zoom-200-scrolled.png)).
- In the accessibility tree, the case radios are named "TC-014 Place an order as a guest 5 steps", the group is "Select a case to run", and every textbox has its label. Start shows `[disabled]` but gives no reason (F05-4).
- With reduced motion, the screen has no transitions or animations.
- In forced colours, the radio and the focus ring stay visible ([pass2-06b](F05/pass2-06b-forced-colors-picked.png)).
- An Arabic case title gets `dir="auto"` and renders right-to-left correctly.
- Mac and Windows show the same screen: no key labels here.

### Updated top 5

1. **P2-1:** a cleared file Jira key still goes to the report and to Jira (H).
2. **F05-1 + P2-2 + F05-5:** one change. Add `jiraKey` to `CaseView` and fill the field in the UI with no IPC. Replace the key only if the field is empty or still holds the previous case's file key (H).
3. **F05-2:** the Settings tester is ignored after the first run (H).
4. **P2-3:** normalise or reject Jira keys at import (M).
5. **F05-3:** show all errors at once, each under its field, with `aria-invalid` (M).

### Docs impact (new Fix-now items)

| ID | Docs to change |
| --- | --- |
| P2-1 | USER-GUIDE §3 "Run setup", Jira bullet: "Clear the key to run without a Jira link." ipc-contract `run_start` row: `jiraKey` replaces the case's file key, and `""` means no key. test-plan: ★ row "clear the file key → no key on the run". CHANGELOG. |
| P2-2 | test-plan: row "fast switch between cases → the key matches the picked case". CHANGELOG (with F05-1). |
| P2-3 | USER-GUIDE §3 "Test case file formats": the Jira column takes a key or a browse link. PRD: an import edge case in Appendix D (EC-2.x, "Jira cell not ABC-123 → note, ignored"). test-plan import rows. CHANGELOG. |
| P2-4 | Covered by the F05-4 docs. |
| P2-7 / F05-14 | USER-GUIDE "Team settings file (testmate.yml)": the `run:` block (`baseUrl`, `browser`, `environment`) and its precedence. USER-GUIDE §3 "Run setup", where defaults come from. PRD SCR-02 and the testmate.yml section. ipc-contract `run_setup_defaults` (adds a source per field). naming.md if new keys are added. test-plan rows. CHANGELOG. |
| F05-13 (decided) | PRD SCR-02: OS, screen and locale prefill now. Region/currency, flags, test data, reset and "Tab under test" move to Later. USER-GUIDE §3 "Run setup" and §7 "What is in the report". F05-8 hint text: "OS, screen and locale are added automatically." |

### Final ranked Fix-now list (for the fixers)

| Rank | ID(s) | Fix | Impact / Effort |
| --- | --- | --- | --- |
| 1 | P2-1 | Field is the truth for the Jira key. Backend `start` always sets `case.jira_key = jira` (empty = none). Align the mock. ★ test. | H / S |
| 2 | F05-1, P2-2, F05-5 | `jiraKey` in import `CaseView`. Fill on pick in the UI only if the field is empty or still holds the previous file key. No IPC on pick. `setup_defaults` reads only the newest run. | H / S |
| 3 | F05-2 | Tester default: Settings tester, else last run, else OS user (UI and mock). Test: change Settings → next setup shows it. | H / S |
| 4 | P2-3 | Import: take the key out of browse links, normalise it, drop invalid keys with an import note | M / S |
| 5 | F05-3 | All errors at once, under each field, `aria-invalid` + `aria-describedby`, focus the first invalid field | M / S |
| 6 | F05-6 | Open-time defaults fill only untouched fields; ignore stale answers | M / S |
| 7 | F05-4, P2-4 | Auto-pick a one-case file. Otherwise show "Pick a case to start." next to the disabled Start, and on Enter. | M / S |
| 8 | F05-7 | Dark primary button text #15171b (shared token) | M / S |
| 9 | F05-13 | Autofill OS, screen and locale into `Environment` (owner decision) | M / M |
| 10 | F05-14, P2-7 | A trusted `testmate.yml` `run:` block (base URL, browser, environment), with the P2-7 precedence | M / M |
| 11 | F05-8 | Hint: "Empty fields print as 'Not recorded'. OS, screen and locale are added automatically." (lands after #9) | L / S |

Later: F05-9, F05-10, F05-11, F05-12, P2-5, P2-6, P2-8.

## Backend fix status (19 Dec 2026)

| ID | Status | Notes |
| --- | --- | --- |
| F05-1 | UI batch | The backend already treats the sent key as authoritative (P2-1). |
| F05-2 | Fixed (backend) | Tester: Settings, else the last run. `sources` names where each value came from. |
| F05-3, F05-4, F05-7, F05-8 | UI batch | — |
| F05-5 | Fixed (backend) | Defaults read only the first log line of each run (`run_headers`), with no full replay. |
| F05-6 | Fixed (backend) | `run_setup_defaults` echoes `caseId` and `requestId`. The UI must drop a stale answer (UI batch). |
| F05-13 | Fixed (backend) | OS, screen (from the window's display) and locale are prefilled and recorded. The report prints Screen and Locale when recorded. The other SCR-02 fields move to Later (PRD SCR-02). |
| F05-14 / P2-7 | Fixed (backend) | A `run:` block (baseUrl, browser, environment) in a trusted testmate.yml and in `--config`. Precedence: typed > last run of the same file > project > `--config` > empty (F20 PO decision; PRD Configuration). |
| F20 follow-up | Fixed (backend) | A Quick run takes no project `run:` defaults (only `--config`). `SetupDefaults.sourceLabels` gives "From testmate.yml" (the file's name) for each field filled from a file; the UI shows it (UI batch). |
| P2-1 | Fixed (backend) | A sent `jiraKey` replaces the file's key, and "" means no key. |
| P2-2 | UI batch | Use the `caseId` / `requestId` echo. |
| P2-3 | Fixed (backend) | Import cleans browse links, `QA 1423` and case. A bad cell is dropped with a note. `CaseView.jiraKey`. |
| P2-4 | UI batch | — |

## Screen batch B fix status: UI (19 Dec 2026)

| ID | Status | Notes |
| --- | --- | --- |
| F05-1 / P2-2 | Fixed | The case key comes from `CaseView.jiraKey` on a pick (no IPC); it fills only an empty field or one still holding the previous case's key. |
| F05-3 | Fixed | Every error at once under its field, `aria-invalid` + `aria-describedby`, focus on the first. |
| F05-4 / P2-4 | Fixed | A one-case file is picked; with several, "Pick a case to start." under Start (also on Enter). |
| F05-6 | Fixed | `requestId` drops a stale answer; defaults fill only untouched fields. |
| F05-7 | Fixed earlier | Dark `--on-accent` was already #15171b. |
| F05-8 | Fixed | The hint line names what the app adds (OS · screen · locale). |
| F05-13 / F05-14 / F20 | Fixed (UI part) | Environment field; screen and locale sent with `run_start`; "From testmate.yml" from `sourceLabels` while the value is unchanged. |

Tests: `batch-b-screens.spec.js` "F05 Run setup" (★), `run.spec.js` (one-case pick). Guide: `guide/images/run-setup.png`, `guide/videos/F05-run-setup.*`.

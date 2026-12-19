# F11 review: Browser extension, API calls and console (PRD S7 v1 slice, spec I)

Review date: 19 Dec 2026. Build: section K working tree on top of `2de3510`, extension 0.1.1. Pass 1 of 2.

How it was captured:
- **App screens:** the mock UI through Playwright (Chrome, port 4507, forced Mac and Windows platform), light and dark.
- **Real extension:** loaded unpacked in Playwright Chromium (MV3) with the loopback test hook standing in for the native host. It recorded a local "Demo Store" page served on a private port and mapped to `demo.store.test`.
- **Backend:** shapes taken from `crates/testmate-desktop/src/nm.rs` and `docs/dev/ipc-contract.md`, fed into the UI with an invoke wrapper.
- **Data:** demo data only.

Real-browser checks (Load unpacked on a managed Chrome, the debugging bar, Edge) are in [Owner hands-on checks](#owner-hands-on-checks).

## What it is and why it matters

The extension records the API calls and console errors of the tab under test while a run is active. It masks secrets and personal data inside the browser, then streams them to the app. In the Fail panel, the tester picks the failing call and attaches it to the step, so the developer gets the request and response next to the screenshot.

**Why it matters:** this is the v1.0 launch feature (S7). A failed step without the call behind it is the most common gap in manual bug reports. A leak of one token or password in a report breaks the privacy promise.

**Verdict:** the extension itself works well. It connects, records the tab and its pop-ups, masks most data correctly, and rejects forged messages. But the app's API tab was built and tested against the mock's field names, not the contract. So in the real app:
- "Recording since" never shows.
- The tab name never shows.
- The time column is blank.
- A stopped recording is invisible.

There are also two masking gaps that leak tokens and passwords.

## Videos

![Fail panel API calls: open the API calls tab, expand the ×14 poll group, search 500, preview the masked POST /api/cart/items 500, tick it, Attach, Save as Fail, then Review shows the call chip](F11/F11-fail-panel-api.gif)

[Watch the full video (MP4)](F11/F11-fail-panel-api.mp4): the Fail panel API calls flow in the mock UI. 13 s, 115 KB MP4, 1.2 MB GIF.

<video src="F11/F11-fail-panel-api.mp4" controls width="800"></video>

![The real extension recording a Demo Store page: the popup goes from Connecting to Connected, then Recording; Sign in, Add to cart (500), Pay (402), five polls and a console error raise the counts; Stop recording](F11/F11-extension-recording.gif)

[Watch the full video (MP4)](F11/F11-extension-recording.mp4): the real extension (unpacked, loopback host) recording a demo page, with the popup beside it. 16 s, 61 KB MP4, 140 KB GIF.

<video src="F11/F11-extension-recording.mp4" controls width="800"></video>

## Screenshot gallery

All files are in `F11/`. Mock UI panel size is 480 × 380 unless noted.

| # | State | File(s) |
| --- | --- | --- |
| 01 | Settings → API evidence: Chrome Connected (Test, Disconnect), Edge "Extension not installed" | `01-settings-connected-{light,dark}.png` |
| 02 | Test: "✓ Test call arrived from Google Chrome (masked)." | `02-settings-test-ok-light.png` |
| 03 | After Disconnect: no confirm, the old "✓ Test call arrived" line stays, no Reconnect | `03-settings-disconnected-light.png` |
| 04 | Not connected plus "Extension updated — click Reload" | `04-settings-not-connected-updated-light.png` |
| 05 | Install modal: path, 3 steps, For IT note | `05-install-modal-{light,dark}.png` |
| 06 | After Open Chrome extensions (backend text) | `06-install-open-chrome-light.png` |
| 07 | After Copy folder path: Mac and Windows advice in one sentence | `07-install-copy-path-light.png` |
| 08 | Install modal at 480 × 520 | `08-install-modal-480px-light.png` |
| 09 | `extension_install` fails: raw OS error, path "…", buttons still active | `09-install-error-light.png` |
| 10 | Fail panel opens on Note; tab label "API calls (20)" | `10-fail-panel-note-tab-light.png` |
| 11 | API calls default list (mock shapes) | `11-api-default-{light,dark}.png`, `12-api-default-tall-light.png` |
| 13 | Poll group expanded (14 rows, no collapse) | `13-api-group-expanded-light.png` |
| 14 | Search `4xx` | `14-api-search-4xx-light.png` |
| 15 | No match: no count, no Clear | `15-api-search-no-match-light.png` |
| 16 | Body-text match with no "body" tag | `16-api-search-body-light.png` |
| 17 | Preview (masked `•••`, no count or kinds) | `17-api-preview-{light,dark}.png`, `18-api-preview-tall-light.png` |
| 19 | Two ticked, "Attach 2" | `19-api-two-selected-light.png` |
| 20 | Keyboard focus on a row checkbox | `20-api-keyboard-focus-light.png` |
| 21 | Attached toast; console attached too, unasked | `21-api-attached-toast-light.png` |
| 22 | Back on the list: attached calls not marked | `22-api-after-attach-light.png` |
| 23 | Review: API and console chips on step 1 | `23-review-api-chips-light.png` |
| 24 | Not connected: "Install the browser extension…" | `24-api-not-connected-{light,dark}.png` |
| 25 | Connected, no calls | `25-api-no-calls-light.png` |
| 26 | **The same list fed with the real contract shapes: no Recording since, no tab, empty time column** | `26-api-real-contract-light.png` |
| 27 | **Debugging bar closed (`stoppedByUser`): nothing says recording stopped** | `27-api-stopped-by-user-light.png` |
| 28 | **Recording never started (`attachFailed`): "No API calls recorded … yet."** | `28-api-attach-failed-light.png` |
| 29 | Long URL, end-elided | `29-api-long-url-light.png` |
| 30 | `api_calls` fails: error replaced by "Install the browser extension" | `30-api-load-error-light.png` |
| 31 | Windows labels (no difference in this tab) | `31-api-default-win-light.png` |
| 32 | 200% zoom (240 × 190 CSS px): one row visible, Attach off-screen | `32-api-zoom200-light.png` |
| 33 | Pre-check all-set card: "API evidence turns on when the browser extension is connected." | `33-precheck-extension-row-light.png` |
| 40 | Real popup, no native host: "not installed for this browser" plus fix steps | `40-popup-no-host-{light,dark}.png` |
| 41 | **"Open the install guide" shows raw Markdown with garbled characters ("â†'", "â€”")** | `41-popup-install-guide-link-light.png` |
| 42 | Popup connected, idle | `42-popup-connected-idle-{light,dark}.png` |
| 43 | The Demo Store test page | `43-demo-store-page-light.png` |
| 44 | Popup recording: tab, since, 8 calls, 3 console | `44-popup-recording-{light,dark}.png` |
| 45 | Wire JSON of POST /api/login: email, Bearer, password, phone and token masked | `45-wire-login-masked-light.png` |
| 46 | Wire JSON of POST /api/pay (card, address, UPI masked; name kept) and the console error | `46-wire-pay-console-masked-light.png` |
| 47 | Popup after Stop recording: idle, no way to resume | `47-popup-after-stop-light.png` |
| 48 | A pop-up opened from the tab: "and 1 tab(s) opened from it" | `48-popup-two-tabs-light.png` |
| 49 | App pressed Disconnect: popup shows install fix steps and Try again | `49-popup-disconnected-by-app-light.png` |

## Persona findings

### Product owner (PM, team lead)

**Works:**
- The core S7 loop is real: record → list failures first → search → preview → attach → chips in Review → files in the report.
- Install is free and needs no code to type.
- The For IT note is in the right place.

**Problems:**
- The real app hides the three facts that make the tab trustworthy (26):
  - when recording started;
  - which tab is recorded;
  - when each call happened.
- The tests passed because the UI and the mock share the same wrong field names. `api-evidence.spec.js` asserts the mock-only "Recording since 14:32:05 IST", so a test confirms the wrong state (the basics rule).
- The tab under test is picked silently: the active tab of the last focused Chrome window when the run starts. PRD SCR-02 "Tab under test" and EC-S7.03 "Pick another tab" are not built (F11-22).

**Value ideas:**
- One line in the API tab that says exactly what is being recorded and since when.
- A "Record this tab" button in the popup.

### UI designer (visual, UX writer, accessibility)

**Works:**
- Both themes are clean, and failures are red, with a "Failed" word for network errors (11).
- The popup has a proper `role="status"`, visible focus outlines and dark mode (40, 42, 44).

**Problems:**
- **Wrong-cause messages.**
  - A load error and a browser that is installed but closed both say "Install the browser extension…" (24, 30).
  - A stopped or failed recording says "No API calls recorded … yet." (27, 28).
- **Attach controls with nothing to attach.** "Tick the calls to attach" and a disabled Attach show when not connected (24, 30).
- **Preview.** It is a plain text dump with no "3 fields masked (password, email)" line, and no way to pick the call from the preview (17).
- **Tab count.** "API calls (20)" counts calls inside groups (6 rows are visible), and it changes as you search (10, video).
- **Poll group.** It cannot be collapsed after "Show each" (13).
- **Long URLs.** They are cut at the end, so the part that tells calls apart is lost (29). The PRD says middle-elide.
- **Popup wording.**
  - "and 1 tab(s) opened from it" (48).
  - The time is in the 12-hour locale format ("11:56:48 AM"), while the app shows "14:32:05 IST".
  - "Disconnected by Testmate" comes with install steps that don't apply (49).
- **Install modal.**
  - Copy folder path gives Mac and Windows advice in one sentence (07).
  - The hint says browsers can't be opened, but the backend opens the browser and copies the address (06).
- **Accessibility.**
  - At 200% zoom only one row is visible and Attach is off-screen (32).
  - The "●" before Recording since is read aloud and is grey (not a recording colour).
  - The list has no ↑ ↓ / Space keys and no Cmd/Ctrl+1/2 tab keys (PRD Keys).

**Ideas:**
- A status strip with a red dot plus "Recording · Demo Store – Checkout · since 14:32:05".
- When recording stopped, a warning line with **Record again**.

### Engineer (frontend, backend, performance, security)

**Works:**
- **Protocol.** HMAC on every message after `welcome`; a forged `runEnded` was ignored. Replay is protected by `seq`. 35/35 extension unit tests pass.
- **Order of work.** Masking runs before cutting at 1 MB; bodies are fetched on `loadingFinished`. Pop-ups opened from the tab are auto-attached (48).
- **Speed.** Calls reach the app within the 500 ms batch delay.

**Problems:**
1. **Contract drift (UI and mock vs backend).** `ui/apicalls.js` reads `recordingSince`, `tab` and `at`. The backend and `ipc-contract.md` send `since`, `tabs[]`, `time`, plus `recording`, `reason`, `error`, `durationMs` and `group`; the UI ignores all of these (26–28).
   - `ui/extension.js` documents `extension_status → {installedPath}`, while the contract has `{updated, installed, path, version, bundledVersion}`. Only `updated` is used, so it works by luck.
2. **Masking gap A: the first URL parameter in free text.**
   - `maskText` leaves the first query parameter after `?` unmasked. `Referer: https://demo.store.test/reset?token=abc123` and the console text `see https://d.test/r?token=abc123` both keep `abc123`.
   - `&token=` is masked, and `maskUrl` on its own is correct.
   - The Referer header is on almost every request, so a reset or magic-link token leaks into every later call.
3. **Masking gap B: URL fragments.** `maskUrl` does not look at fragments: `#id_token=eyJ…&access_token=…` stays (OAuth implicit flow, `Location` headers, console URLs).
4. **Masking gap C: escaped JSON in text.** Double-encoded JSON in console text, `{"body":"{\"password\":\"Demo-Pass-1\"}"}`, keeps the password. The email and card are caught by value detectors.
5. **Default list.** The backend's "5 most recent" (`crates/testmate-core/src/api.rs` `select`) counts every poll, so a page polling once a second shows 5 identical polls and nothing else. The mock removes duplicates by path, so the mock UI looks better than the real one. The UI also ignores the backend `group` count (the total in the buffer) and counts only the rows it was given.
6. **Disconnect has no way back.** After Disconnect, the browser is refused until the app restarts (`nm.rs` `refused`). The popup's **Try again** reconnects and is refused again, in a loop (49).
7. **Load errors are overwritten.** `render()` clears `#api-state` whenever the status is "not connected", so the error from step 30 is replaced by the install text.
8. **Test hook ships in every install.** The loopback hook (`self.testmate`) is present in every real install, because every install is unpacked (the guard is "no `update_url`"). It can only be reached from the service worker's own DevTools by the same user, so the risk is low, but it is test code in production. Strip it in `extension_install`.
9. **Extra status calls while searching.** Search re-fetches `api_status` with every query (4 + 4 calls for one typed search). The debounce is 200 ms; the PRD says 150 ms.

**Performance (mock):**
- Fail → list ready: 47 ms.
- Search → result: 210 ms (mostly the debounce).
- Install modal: 39 ms.
- Ping → pong over loopback: about 1 ms.
- Backend `select` over 500 calls is linear and trivial.

### QA (functional, exploratory, basics checklist)

**Works:**
- Search by `4xx`, by status, and by body text (14, 16).
- Esc clears the search first.
- Duplicate attach is refused by the backend.
- The 3-DS style pop-up is recorded.
- Stop recording sends `stoppedByUser`.

**Basics failures:**
- **Error message for every failure:**
  - stopped and failed recordings are silent (27, 28);
  - a load error shows the wrong cause (30);
  - an install error leaves live buttons and a "…" path (09).
- **Confirm destructive actions:** Disconnect has no confirm and can only be undone by restarting the app (03); the popup's Stop recording has no confirm and no resume for this run (47).
- **No silent data loss or extra data:** console errors are attached with every Attach (`console: true` is hard-coded). The tester never sees or chooses them (21).
- **Empty state for every list:**
  - no match has no count and no Clear (15, EC-S7.04);
  - "no calls" doesn't say that calls before the run started are not recorded (25, EC-S7.02, EC-S7.03).
- **One item, one state:** attached calls look the same as unattached ones, and re-attaching gives an error (22).
- **Test asserting a bad state:** `ui-tests/tests/api-evidence.spec.js` "shows the recording state with the F1 time" checks mock-only field names. It must be rewritten against the contract shapes, and must fail on the current UI (★ rule).

### Real users

- **New tester, day one:**
  - Install is clear (05), but "Open the install guide" in the popup shows raw Markdown with garbled arrows (41).
  - Settings → How to install opens a `.md` file in whatever app owns `.md`.
- **Senior tester:**
  - Polling apps bury the useful calls; "5 most recent" becomes 5 polls in the real backend.
  - With no time column (26), the tester can't tell which call matches the screenshot.
- **QA lead:** needs to trust that what was recorded is the right tab. A silent wrong-tab recording (active tab at run start) gives a report with the wrong calls.
- **IT admin:** the For IT note and the extension ID allowlist are good. Developer mode being blocked is a real risk (hands-on check 1).
- **Developer reading the report:** gets the method, URL, status and masked bodies (45, 46), with `_maskedReasons`. Values hidden in the Referer or a URL fragment can still leak (gaps A and B).
- **Auditor:** "masked in the browser" is the right promise, but it is only as good as the corpus. Add the leak cases above to `pii-corpus.json`.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F11-1 | API tab reads mock field names (`recordingSince`, `tab`, `at`). The real backend sends `since`, `tabs[]`, `time`, so the real app shows no Recording since, no tab and no time (26) | Eng, QA, PO, Users | H | S | Read the contract fields. Align `mock-backend.js` `apiStatus`/`apiList` with the contract. Rewrite the api-evidence spec to assert the contract shape (★ must fail on old UI) | Fix now · **Fixed (UI batch A)**: contract fields; mock and api-evidence spec follow the contract |
| F11-2 | A recording that stopped (debugging bar closed, tab closed) or never started (`attachFailed`) is invisible: `recording`/`reason`/`error` are ignored (27, 28) | Users, QA, UI | H | S | Warning line: "Recording stopped: the debugging bar was closed." / "Could not record this tab: <error>". A list of older calls stays usable | Fix now · **Fixed (UI batch A)**: warning line for stopped (with `stoppedAt`, `lastTabs`) and attachFailed |
| F11-3 | Masking gap A: the first query parameter of a URL inside text or headers is kept (`Referer …?token=abc123`) | Eng (security), Auditor | H | S | Fix the `maskText` URL/param pattern to treat `?` like `&`. Add corpus rows (Referer, console URL) | Fix now |
| F11-4 | Masking gap B: URL fragments (`#id_token=…&access_token=…`) are not masked by `maskUrl` | Eng (security) | H | S | Parse the fragment as `k=v` pairs like the query. Add corpus rows | Fix now |
| F11-5 | Masking gap C: double-encoded JSON in console text keeps the password (`\"password\":\"…\"`) | Eng (security) | M | S | Let the name=value text rule accept `\"` quotes. Add corpus rows | Fix now |
| F11-6 | Wrong-cause messages: load error → "Install the browser extension" (30); installed but browser closed → same install text (24); Attach row shown with nothing to attach | UI, QA | M | S | Keep the error text. Use the browser detail ("Open Chrome; the extension connects by itself"). Hide the footer when not connected | Fix now · **Fixed (UI batch A)**: load error kept, browser detail shown, Attach row hidden when off |
| F11-7 | Console errors are always attached (`console: true`); the tester never sees or chooses them (21) | QA, Auditor, Users | M | S | Checkbox "Include console errors (n)", on by default, with a count. A Console tab is Later | Fix now · **Fixed (UI batch A)**: console include list from `api_console`, errors pre-ticked from `suggested`; `api_attach.consoleIds` |
| F11-8 | Attached calls are not marked; re-attaching fails with a backend error (22) | QA, UI | M | S | Mark rows of calls already on this step "Attached" and disable their checkbox (from `StepView.apiCalls`) | Fix now |
| F11-9 | Popup "Open the install guide" shows raw Markdown with garbled characters (41); Settings "How to install" opens `.md` in a random app | Users (new tester), UI | M | S | Ship `install.html` (UTF-8) in the extension and link it from the popup. Settings opens the user guide section 10 or the same HTML | Fix now |
| F11-10 | Disconnect: no confirm, the stale "✓ Test call arrived" line stays (03), refused until app restart; the popup then shows install steps and Try again loops (49) | UI, Eng, Users | M | S | Confirm. Clear `#browser-msg`. Add **Connect again** (un-refuse). Popup text: "Turned off in Testmate. Turn it on in Settings → API evidence." | Fix now |
| F11-11 | Empty states: no match has no count or Clear (15, EC-S7.04); "no calls" lacks the "calls before the run started are not recorded" tip (25, EC-S7.02) | UI, QA | M | S | "No calls match "checkout" in 240 recorded calls. [Clear]"; "Nothing recorded on Demo Store – Checkout since 14:32:05. Calls before the run started are not recorded." | Fix now |
| F11-12 | Backend default list: "5 most recent" counts every poll, and the UI ignores the backend `group` total (mock removes duplicates, so it differs) | Eng, Users | M | S | `select`: 5 most recent distinct method+path. UI shows `group` as ×N. Mock mirrors the backend | Fix now |
| F11-13 | Preview has no masked count or kinds, and no way to pick the call; the footer says "Tick the calls" (17) | UI, Users | M | S | "3 fields masked: password, email" from `_masked`/`_maskedReasons`; **Select this call** button | Fix now |
| F11-14 | 200% zoom: one row visible, Attach off-screen (32) | UI (a11y) | M | M | Let the panel scroll as a whole at small heights; keep the footer sticky | Later |
| F11-15 | Tab count "(20)" counts grouped calls and changes with search (10) | UI | L | S | Count rows shown, or "20 calls" in the status line only | Later |
| F11-16 | Group cannot collapse after Show each (13) | UI | L | S | Toggle with `aria-expanded` true/false | Later |
| F11-17 | Long URL end-elided (29) | UI | L | S | Middle-elide the path (PRD) | Later |
| F11-18 | Popup copy: "tab(s)", 12-hour locale time, Stop has no confirm or resume (47, 48) | UI | L | S | "1 tab opened from it"; app time format from `status`; Stop asks "Stop recording for this run?" | Later |
| F11-19 | Install modal copy: mixed Mac/Windows sentence (07); hint says browsers can't be opened (06); install error leaves live buttons (09) | UI | L | S | Platform-specific copy; hint "Opens Chrome and copies the address"; disable steps on error | Later |
| F11-20 | Status "●" is read aloud and grey | UI (a11y) | L | S | `aria-hidden` dot, red while recording | Later |
| F11-21 | Search re-fetches `api_status` on every query; 200 ms debounce vs PRD 150 ms | Eng | L | S | Fetch status once per panel open (and on focus); 150 ms | Later |
| F11-22 | Tab under test is picked silently (active tab of the last focused window at run start); PRD "Tab under test" / "Pick another tab" not built | PO, Users, QA lead | H | M | Popup **Record this tab** (S–M), or a Run setup picker (M) | Owner decision |
| F11-23 | Session IDs (`sessionid`, `session_id`, `sid`), OAuth `code` and person names are not masked | Eng (security), Auditor | M | S | Add `session`/`sid` and the OAuth `code` on callback URLs to the default names; names stay a documented gap | Owner decision |
| F11-24 | Loopback test hook ships in every real (unpacked) install | Eng (security) | L | S | Strip `self.testmate` when `extension_install` copies, or gate on a build flag | Later |
| F11-25 | PRD UX items not in the v1 slice: Console tab, pending spinner, list keys (↑↓/Space/Cmd+1/2), "body" match tag, live refresh while open, route dividers | PO | M | L | Keep in the PRD as v1.0 gate items or move to Later explicitly | Owner decision |

### Top 5 Fix now

1. **F11-1:** read the contract fields and fix the mock and the spec. The real app currently loses Recording since, the tab and the time.
2. **F11-3 + F11-4:** masking of the first URL parameter in text, and of URL fragments (token leaks through Referer and OAuth redirects).
3. **F11-2:** say when recording stopped or never started.
4. **F11-7:** let the tester see and choose the console errors that get attached.
5. **F11-6:** wrong-cause messages in the API tab (load error, browser closed).

### Owner decisions needed

- **F11-22:** how the tester picks the tab under test. My recommendation is **Record this tab** in the popup: small, and it works from where the tester already is.
- **F11-23:** whether to mask session IDs and OAuth codes by name (some false positives).
- **F11-25:** whether the remaining PRD UX items stay v1.0 gate items.

## Owner hands-on checks

1. **Managed (corporate) Chrome:**
   - Does Developer mode → Load unpacked work under your company policy (`DeveloperToolsAvailability`, `ExtensionInstallBlocklist`)?
   - Does the For IT allowlist route (`ExtensionInstallAllowlist` with ID `cbjepbfkmfpmphabpaohheklpgohmlfa`) work?
2. **The debugging bar:**
   - Start a run with a real Chrome. Confirm the "started debugging this browser" bar shows.
   - Close it, then open the Fail panel. Today nothing says recording stopped (F11-2).
3. **Edge on macOS and Windows:**
   - Load unpacked from the same folder.
   - Native host registration under the Edge `NativeMessagingHosts` folder or HKCU key.
   - Settings shows "Microsoft Edge · Connected".
4. **Wrong tab:** click Start run in Testmate while Chrome's front tab is `chrome://extensions` or Jira. Note which tab gets recorded (F11-22).
5. **Update flow:** install 0.1.0, update the app, then check "Extension updated — click Reload", Reload on the card, and that it connects again.
6. **Windows:** named pipe connect, the Test button, and the copy-path advice in the Load unpacked dialog.

## Metrics

| Measure | Value |
| --- | --- |
| Screenshots | 51 PNG: 38 app screens (mock UI) and 13 real extension (popup, demo page, 2 wire JSON views); 8 of them are dark |
| Videos | 2 MP4 (115 KB, 61 KB) + 2 GIF (1.2 MB, 140 KB) |
| Fail → API list ready (mock) | 47 ms |
| Search typed → result (mock) | 210 ms (200 ms debounce) |
| Invokes: open the API tab | `api_status` 1, `api_calls` 1 |
| Invokes: one typed search | `api_status` +3, `api_calls` +3 |
| Install modal open (mock) | 39 ms |
| Real extension, 5 demo actions | 8 calls + 3 console entries arrived, all masked as expected except the known name gap |
| Batch delay (extension → app) | up to 500 ms (`Batcher` `delayMs`) |
| Ping → pong (loopback) | about 1 ms |
| Forged `runEnded` (wrong key) | ignored |
| Extension unit tests | 35 / 35 pass (`cd extension && node --test`) |

Masking probes (direct `extension/mask.js` import, demo values):

| Input | Output | OK? |
| --- | --- | --- |
| `Referer: https://demo.store.test/reset?token=abc123&email=…` | `token=abc123` kept, email masked | No (F11-3) |
| `see https://d.test/r?token=abc123 now` (console) | unchanged | No (F11-3) |
| `https://d.test/cb#id_token=eyJ.x.y&session_id=abc` | unchanged | No (F11-4, F11-23) |
| `{"body":"{\"password\":\"Demo-Pass-1\",…}"}` (console) | password kept, email and card masked | No (F11-5) |
| GraphQL body `login(email: "…", password: "…")` | both masked | Yes |
| `username=demotester&passwd=…&dob=…` | `passwd`, `dob` masked | Yes |
| `X-Api-Key`, `Authorization`, `Set-Cookie` | masked (Set-Cookie is not exposed by CDP) | Yes |
| `{"fullName":"Demo Tester"}` | kept | Known gap (guide says so) |

Capture script: `scratchpad/review/f11.js` (`ONLY=ui|uivideo|ext`).

## Docs impact

The fixers use this list. Each Fix-now item and the docs that must change with it:

| Item | USER-GUIDE | PRD | CHANGELOG (Unreleased) | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F11-1 contract fields | §10 "Attach calls": status line text ("Recording since 14:32:05 · Chrome · Demo Store – Checkout"); retake `guide/images/fail-panel-api-calls.png` | none | Fixed: API tab shows recording time, tab and call times | none (UI follows it); note that the mock follows the contract | API tab rows: assert contract shapes (★) | none |
| F11-2 stopped / never started | §10 "What happens during a run": what you see when the bar is closed; §12 troubleshooting entry | SCR Fail panel empty states: add "Recording stopped" | Added: warning when recording stopped | `api_status.reason` values listed (`stoppedByUser`, `tabClosed`, `attachFailed`, `appRestarted`) | new rows for each reason | PROTOCOL.md `status.reason` list check |
| F11-3/4/5 masking | §10 "Masking": add "inside web addresses, including after # " | Appendix F Masking: query in any URL text, fragments, escaped JSON | Fixed: masking of tokens in Referer, URL fragments and escaped JSON | none | EC-S7.22 / AC-S07.N1 corpus rows added | PROTOCOL.md "Masking"; `test/pii-corpus.json`; bump manifest version → update `ui-tests/tests/extension.spec.js` pin and the guide/INSTALL "bundles version" line |
| F11-6 wrong-cause messages | §10 last paragraph ("If the extension is not connected…") | SCR Fail panel empty states | Fixed | none | rows for load error / browser closed | none |
| F11-7 console checkbox | §10 "Attach calls" step 6: "Include console errors" | Fail panel API tab spec; AC-M08.2 note | Added | `api_attach.console` now from the UI choice | row: console off → no `_console.txt` | none |
| F11-8 attached marking | §10 "Attach calls" | Fail panel API tab | Fixed | none (uses `StepView.apiCalls`) | row: re-open shows "Attached" | none |
| F11-9 install guide link | §10 "Install", §12 "not running or not installed" | Connect browser dialog | Fixed: install guide opens as a page | `open_link extensionHelp` target | none | INSTALL.md → `install.html` (keep .md for the repo), README |
| F11-10 disconnect | §10 Settings paragraph; §11 "API evidence" | I2 Settings row actions | Added: Connect again | `browser_connect {id}` (new) or `browser_disconnect` semantics | rows: confirm, reconnect | popup copy for `disconnected` |
| F11-11 empty states | §10 "Attach calls" step 4 | EC-S7.02/03/04 now built | Fixed | `api_status.calls` used for the count | rows | none |
| F11-12 default list | §10 "Attach calls" step 3 wording | Appendix F step 4 ("5 most recent distinct calls") | Fixed | `api_calls` empty-query rule | unit row in core `select` | none |
| F11-13 preview masked count | §10 step 5 | Preview side sheet spec | Added | `api_call` returns `_masked`/`_maskedReasons` (already in JSON) | row | none |

## Pass 2 (independent)

Reviewed 19 Dec 2026, 12:00–12:20 IST, as the security and privacy reviewer. A fix agent was changing `extension/mask.js` while I worked (12:06 and 12:08 versions). The masking results below are from the 12:08 version.

How it was checked:
- **Adversarial masking corpus:** 114 inputs run straight against `extension/mask.js` (URL, text, headers, JSON, bodies). Script: `scratchpad/review/f11p2/probe.mjs`, plus `p2.mjs`–`p4.mjs`.
- **Real extension end to end:** loaded unpacked in Playwright Chromium, with the loopback host and a demo page that fires the leak cases. The wire JSON is in `pass2-wire-leaks.png`.
- **Mock UI on port 4518:** fed the contract shapes, with an Arabic/Tamil tab title, an emoji query and a non-Latin path. Also checked the accessibility tree. Script: `scratchpad/review/p2f11.js`.

### F11-1 check: app and extension field names

The mismatch is only between the UI and the mock on one side and the app on the other. The extension and the app agree.

| Hop | Status fields | Call row fields |
| --- | --- | --- |
| Extension `background.js` `sendStatus` | `state, runId, reason, error, since (epoch ms), tabs[{id,title,url}], calls, console` | (wire calls) |
| `testmate-nm-host` | relays every message unchanged (crate doc, `lib.rs`) | same |
| `nm.rs` `StatusPayload` → `ApiStatus` | `connected, browser, recording, runId, since (formatted), tabs[], calls, console, dropped, reason, error` | `CallView`: `id, method, url, path, status, error, failed, time, durationMs, group` |
| `docs/dev/ipc-contract.md` | same as `ApiStatus` | same as `CallView` |
| `ui/apicalls.js` and `mock-backend.js` | reads **`recordingSince`, `tab`** | reads **`at`** |

With the contract shapes (`pass2-api-rtl-contract-light.png`), the status line shows only "Google Chrome". There is no Recording since and no tab title, and the time column is empty. **Confirmed.**

### Verification of pass 1

| ID | Verdict | Note |
| --- | --- | --- |
| F11-1 | Confirmed | Full chain traced above; pass-2 capture |
| F11-2 | Confirmed | `render()` never reads `recording`/`reason`/`error`. The extension also sends `reason: noTab` (no active tab), so add it to the list |
| F11-3 | Confirmed, **fix in progress, works** | 12:08: Referer, console URL and stack-trace `?token=` are now masked |
| F11-4 | Confirmed, **fix in progress, works** | `#access_token=`, `#id_token=` and the SPA form `#/reset?token=` are now masked |
| F11-5 | Confirmed, **fix in progress, works** | `{"body":"{\"password\":…}"}` is now masked |
| F11-6 | Confirmed | `apicalls.js` `render()` clears `#api-state` when not connected, so the error from `load()` is lost |
| F11-7 | Confirmed | `api_attach … console: true` hard-coded (`apicalls.js` `attach()`) |
| F11-8 | Confirmed | No `apiCalls` lookup in `apicalls.js` |
| F11-9 | Confirmed | `popup.html` links `INSTALL.md` |
| F11-10 | Confirmed | `nm.rs` `refused` lasts until restart |
| F11-11 | Confirmed | |
| F11-12 | Confirmed, slightly underrated | Also: failures from the last 60 s are not capped (`api.rs` `select`). A 500 polled every second gives 60 failed rows before anything else |
| F11-13 | Confirmed | Preview ignores `_masked`/`_maskedReasons` |
| F11-14 – F11-21 | Confirmed | Checked against code and pass-1 captures |
| F11-22 | Decided (owner): **Record this tab** in the popup | Popup not changed yet (`popup.*` dated 00:34) |
| F11-23 | Decided (owner): mask by name. **Fix partly works** | Masked now: `sessionid`, `session_id`, `sid`, `PHPSESSID`, `connect.sid`, and URL `code` next to `state`. Still leaks: the token request JSON body (P2-6), and a bare `session` (a deliberate choice, documented in the code) |
| F11-24 | Confirmed | `background.js` guard `!('update_url' in manifest)` |
| F11-25 | Decided (owner): Console tab and list keys stay v1.0 gates | |

Totals: 21 confirmed (3 of them with a fix in progress that works), 1 underrated (F11-12), 0 wrong, 3 decided by the owner.

**Fix status at 12:08:** the extension tests show 37 pass and 1 fail. `mask.test.js` "URL query: only sensitive values change…" still expects `#frag?token=keep`, which is the old behaviour. Update that test before marking F11-3/4/5 Fixed. The UI items (F11-1, 2, 6, 7, 8) and the popup items (F11-9, 10, 22) were not changed yet (`ui/apicalls.js` dated 03:20).

### New findings (missed by pass 1)

The corpus still leaked on 50 of 114 inputs at 12:08. Many of those are free-text cases that no masker can catch, such as "Login failed for password X". The real leak classes are below.

![What the real extension sent to the app: form name/value array with password and mobile, S3 presigned URL, team map keyed by email with empty _masked, base64 analytics body, rounded order ID, tab title with email, accented email partly masked](F11/pass2-wire-leaks.png)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **Name/value pairs in JSON are not masked:** `{"fields":[{"name":"password","value":"Demo-Pass-123"},{"name":"mobile","value":"9876543210"}]}`, `[["password","x"]]`, HAR-style `headers:[{name:"Authorization",value:…}]`. Form builders and CRM forms send this shape. Proved end to end with the real extension | Eng (security), Auditor | H | S | In `maskJsonNode`: an object whose `name`/`key`/`field`/`fieldName` string is a sensitive name has its `value`/`val` masked. Same for 2-item `[name, scalar]` arrays. Add corpus rows | Fix now |
| P2-2 | **Signed URLs and credential names are not masked:** `X-Amz-Signature` and `X-Amz-Credential` (with the `AKIA…` key ID), `X-Goog-Signature`, Azure `sig=`, `?key=` (Google API key), `?auth=`, `credential(s)`, `accessKey`/`access-key`, `privateKey`/`private_key`, `client_assertion`, `signature`. Headers `X-Auth`, `X-CSRF`, `Ocp-Apim-Subscription-Key`, `X-Hub-Signature-256`. Anyone with a presigned URL from the report can open the file until it expires | Eng (security) | H | S | Add fragments `signature`, `credential`, `accesskey`, `privatekey`, `assertion`, `csrf`, `xsrf`, `subscriptionkey`. Add whole words `sig`, `auth` everywhere, and `key` in query strings and headers only (not JSON: i18n and React keys) | Fix now |
| P2-3 | **Personal data in object keys and query names stays, and is copied into `_masked`:** `{"members":{"demo.tester@example.com":{…}}}` is kept, and `{"demo@example.com":{"password":…}}` gives `_masked: "request.body:$.demo@example.com.password"`, so the masking metadata itself carries the email. The same applies to a query name such as `?demo%40example.com=1` | Eng (security), Auditor | M | S | Run the value checks on JSON keys and form names. Replace a matching key with `•••` (plus `#n` if needed to keep keys unique) and build paths from the masked key | Fix now |
| P2-4 | **Base64-encoded JSON is not looked into:** analytics calls such as `data=eyJldmVudCI6…` (Mixpanel/Segment style) carry `distinct_id` email and phone in plain base64. The JWT rule needs 3 segments | Eng (security), Auditor | M | S | Base64 of `{"` always starts `eyJ`. For a single `eyJ[A-Za-z0-9+/_-]{16,}={0,2}` segment: decode it, and if the result parses as JSON and `maskJson` masks anything, replace the whole segment with `•••` | Fix now |
| P2-5 | **Accented and non-Latin emails leak:** `josé.garcía@example.com` → `josé.garcí•••`, `müller@example.de` → `mü•••` (the name prefix leaks), and the IDN address `राम@उदाहरण.भारत` is kept whole. The `EMAIL` local part is `[\w.%+-]` without the `u` flag | Eng (security), Users (non-English) | M | S | Use `/u` with `[\p{L}\p{N}._%+-]` for the local part and `\p{L}` labels for the domain. Add Tamil, Hindi and accented corpus rows | Fix now |
| P2-6 | **OAuth code in the token request JSON is kept:** `{"grant_type":"authorization_code","code":"…"}`. The `state`/`authorization_code` hint only works on URL and form text, and JSON keys never see it (the form body is masked) | Eng (security) | M | S | In `maskJsonNode`: when a sibling `grant_type` is `authorization_code` (or the object has `code_verifier`/`redirect_uri`), mask `code` | Fix now (part of the F11-23 decision) |
| P2-7 | **Tab title is sent unmasked:** `describeTabs` sends `tab.title` raw, for example "Account – demo.tester@example.com". The URL is masked but the title is not. Once F11-1 is fixed, the app shows it | Eng (security) | M | S | `title: maskText(tab.title ?? '').value` | Fix now |
| P2-8 | **Masking changes other data in the body:** when anything in a JSON body is masked, the body is re-serialised. Big IDs are rounded (`"orderId":12345678901234567891` → `12345678901234567000`) and formatting is lost. The developer then chases the wrong order | Eng, Users (developer) | M | S | Parse with a reviver that reads `context.source` and re-emit numbers with `JSON.rawJSON` (Chrome 114+). The `JSON.stringify` output then keeps the exact digits | Fix now |
| P2-9 | **XML/SOAP and HTML bodies:** `<password>x</password>`, `<input name="csrf_token" value="x">` and `<input name="password" value="x">` are kept. Document responses are recorded (`KEPT_TYPES` has `Document`), so prefilled account pages are included | Eng (security) | M | S | In `maskText`: an XML element whose tag is a sensitive name, and an HTML `name="<sensitive>" … value="…"` attribute pair | Fix now |
| P2-10 | **Known secret formats in free text:** `AKIA…` AWS key IDs, `ghp_…` GitHub tokens, `sk_live_…` Stripe keys, `xox…` Slack tokens, PEM `BEGIN PRIVATE KEY` blocks | Eng (security) | M | S | Add a small gitleaks-style prefix list to `maskValues` | Later |
| P2-11 | **Indian IDs without separators:** a 10-digit mobile starting 6–9 (`9876543210`) and a 12-digit Aadhaar written without spaces are kept in text, URL paths (`/users/9876543210`) and searches (`?q=`). Under a field name they are masked | Eng, Auditor | M | S | Mask 10 digits starting 6–9 with an optional `+91`/`0` prefix, and 12 digits that pass Verhoeff. False positives: order IDs | Owner decision |
| P2-12 | **Names in English only:** `passwort`, `contraseña`, `mot_de_passe`, `पासवर्ड` keys are kept | Eng | L | S | Add a few common translations of password, phone and email | Later |
| P2-13 | **Non-Latin URL paths are shown percent-encoded:** the row shows `/api/%E0%AE%A4…`, while the screen reader name is decoded | UI | L | S | `decodeURI` for display (keep the raw value in the title) | Later |

What masked well, so leave it alone:
- multipart bodies (summary only);
- GraphQL named arguments and URL `variables=`;
- `%2540` emails;
- `data=password%3D…`;
- `Cookie`;
- cards in Stripe iframe form names (`card[number]`, `card[cvc]`);
- JWTs in path segments;
- `+91` phones in paths;
- the corpus false-positive set.

### Updated top 5

1. **F11-1:** UI and mock read the contract fields. The real app shows no time, no tab and no since.
2. **Masking leaks still open:** finish F11-3/4/5 (tests green), then P2-1 name/value arrays and P2-2 signed URLs and credential names.
3. **F11-2:** say when recording stopped or never started (`stoppedByUser`, `tabClosed`, `attachFailed`, `noTab`).
4. **Metadata leaks:** P2-3 keys in `_masked`, P2-7 tab title, P2-6 OAuth code in JSON.
5. **F11-22 Record this tab** (owner decided), then F11-7 console checkbox.

### Final ranked Fix-now list (for the fixers)

1. F11-1 contract fields in `ui/apicalls.js` and `mock-backend.js`, plus a ★ spec on the contract shape.
2. F11-3/4/5: finish, and update `mask.test.js` fragment expectation.
3. P2-1: JSON name/value pairs.
4. P2-2: signed-URL and credential names, and the header names.
5. F11-2: recording stopped or never started.
6. F11-23 + P2-6: session and OAuth code names, including the token request JSON.
7. P2-3: personal data in keys and in `_masked` paths.
8. P2-7: mask the tab title.
9. P2-5: Unicode and IDN emails.
10. P2-4: base64 JSON.
11. P2-8: keep exact numbers when re-serialising.
12. P2-9: XML and HTML name/value.
13. F11-22: Record this tab in the popup.
14. F11-7: console errors checkbox.
15. F11-6: wrong-cause messages.
16. F11-10: Disconnect confirm and Connect again.
17. F11-8: mark attached calls.
18. F11-11: empty states.
19. F11-12: distinct default list, and cap the 60 s failures.
20. F11-13: masked count in the preview.
21. F11-9: install guide as HTML.

### Docs impact (new Fix-now items)

| Item | USER-GUIDE | PRD | CHANGELOG (Unreleased) | Extension docs and tests |
| --- | --- | --- | --- | --- |
| P2-1, P2-2, P2-3, P2-4, P2-5, P2-6, P2-9 masking | §10 "Masking": add form name/value lists, signed links, keys, base64 analytics data, non-English emails, XML/HTML forms | Appendix F masking rules; EC-S7.22 corpus classes | Fixed: masking of form field lists, signed links, keys, base64 data, accented emails, OAuth codes, XML/HTML forms | `PROTOCOL.md` "Masking"; one row per class in `test/pii-corpus.json`; manifest version bump → `ui-tests/tests/extension.spec.js` version pin and the INSTALL/guide "bundles version" line |
| P2-7 tab title | §10 "What happens during a run": the tab title is masked too | Appendix F | Fixed: tab title masked | `PROTOCOL.md` `status.tabs[].title` "masked" |
| P2-8 exact numbers | none | Appendix F: "masking never changes unmasked values" | Fixed: IDs keep every digit after masking | `mask.test.js` row with a >2^53 ID |

## Fix status: extension batch (19 Dec 2026)

Extension 0.1.2, `extension/` only. Tests: `cd extension && node --test` 53 pass (19 new ★ tests, each fails on the pre-F11 copy); extension e2e 5/5 on a private port.

| ID | Status | What changed |
| --- | --- | --- |
| F11-2 | **Fixed (extension side)** | `status` adds `stopped`, `stoppedAt`, `lastTabs` for `stoppedByUser`, `tabClosed`, `attachFailed`, `noTab`; the popup says why recording stopped. The app UI still has to show it (UI batch) |
| F11-3 | **Fixed** | Query of a web address inside header values and text masked by name, first `?param` included |
| F11-4 | **Fixed** | Fragments masked field by field (`#id_token`, `#access_token`, `#code`, `#refresh_token`, `#/route?token=`) |
| F11-5 | **Fixed** | `\"password\":\"…\"` (escaped JSON in text) |
| F11-7 | **Fixed (extension side)** | Console entries carry `id` and `suggested`; the `console: true` in `ui/apicalls.js` and the checkbox are the UI batch |
| F11-22 | **Fixed** (owner decision) | Popup **Record this tab** / **Record this tab instead**; `status.tabChosenBy` (`app`, `active`, `tester`) |
| F11-23 | **Fixed** (owner decision) | Session ID names and OAuth `code` (next to `state`, callback path, token request form or JSON). Bare `session` and `state` stay (documented) |
| F11-25 | Skipped (owner: stays a v1.0 gate) | No change |
| P2-1 | **Fixed** | `{name,value}` lists and `[name, value]` pairs |
| P2-2 | **Fixed** | Signed-link and credential names, header names; `key` only in query, form and headers |
| P2-3 | **Fixed** | Personal data in JSON keys and query names → `•••`, never in `_masked` |
| P2-4 | **Fixed** | Base64 JSON (`eyJ…` single segment) decoded and masked whole when it holds data |
| P2-5 | **Fixed** | Unicode/IDN emails (`\p{L}\p{M}\p{N}`, `u` flag) |
| P2-6 | **Fixed** | OAuth `code` in JSON token requests |
| P2-7 | **Fixed** | Tab titles masked in `tabs` and `lastTabs` |
| P2-8 | **Fixed** | Masked JSON keeps exact number text (`JSON.rawJSON` reviver, only on masked bodies) |
| P2-9 | **Fixed** | XML elements and HTML form fields with sensitive names |
| P2-11 | **Fixed** (owner decision) | 12-digit Aadhaar only with valid Verhoeff; unspaced Indian mobile only with `+91`/`91`/`0` or under a phone name; bare 10 digits stay |
| P2-10, P2-12, P2-13, F11-24 | Later | No change |

Masking speed, 1 MB, min of 15 interleaved runs (Node 26, M-series, machine under load): JSON with nothing to mask 16.5 → 22.2 ms; JSON with an email and token per item 13.0 → 23.2 ms (it now masks the tokens it used to miss); log text 9.2 → 13.6 ms; HTML full of links 6.1 → 15.0 ms; base64 blob 2.4 → 3.1 ms; digit groups 13.0 → 15.5 ms. Adversarial inputs (repeated `?a=1&`, `\":\"`, `<input …`, `eyJ…` segments, 12-digit runs) scale linearly from 0.25 MB to 1 MB.

## Fix status: items no batch took (final sweep, 19 Dec 2026)

| Item | Status | Reason |
| --- | --- | --- |
| F11-8 | **Fixed** (F10 batch, as F10-8) | Calls already on the step are marked Attached and can't be added twice (`ui/apicalls.js`; see F10 fix status) |
| F11-9 | **Later** | Needs a new `install.html` in the extension package plus popup and Settings link changes; no batch owned the popup after the masking batch. Until then the user guide's extension section is the install guide |
| F11-10 | **Later** | Needs a confirm, a backend "Connect again" (un-refuse) command and new popup text across app and extension |
| F11-11 | **Later** | Empty-state copy with counts and Clear needs the buffer total from `api_status`; UI batch A fixed F11-1/2/6/7 only |
| F11-12 | **Later** | Changes `testmate_core::api::select` (distinct method+path) and the mock; the UI already folds repeats into ×N rows |
| F11-13 | **Later** | Masked-field count and kinds and "Select this call" in the preview; the preview already says it is masked |

F11-9 to F11-13 were rated Fix now in pass 1, but no fix batch was given them. They are moved to Later here so the owner can schedule them (see [README](README.md)).


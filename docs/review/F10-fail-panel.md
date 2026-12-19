# F10 review: Fail panel and drafts

**Feature:** PRD Screens and UX "Fail panel", M6 statuses, M7 drafts (AC-M07.2), EC-5.03 / 5.10 / 5.11, S7 API calls tab (UI side). The 480 × 360 panel that opens on **Fail**, **Blocked** and **Skip**: actual result or reason, the Blocked reason category, the "No screenshot" nudge with Capture now, the API calls tab (list, search, grouping, masked preview, Attach), Log / Link bug entry points, Save / Save and stop run / Cancel, and drafts kept on Esc or Cancel. Extension internals and masking rules are reviewed in F11; the Log bug and Link bug dialogs in F19.
**Reviewed:** 19 Dec 2026, mock UI (`ui-tests/tests/mock-backend.js`) in Chrome through Playwright at the real panel size (480 × 360 CSS px), plus a read of `ui/app.js` (`openPanel`, `draftSaver`, `panelArgs`, the submit / Cancel / Stop handlers, `renderPanelBugs`), `ui/apicalls.js`, `ui/index.html`, `ui/styles.css` and the backend (`crates/testmate-core/src/run.rs` `set_status` / `save_draft`, `crates/testmate-desktop/src/session.rs` `save_draft` / `attach_api`, `commands/api.rs`, `commands/mod.rs` `set_window_mode`). Demo data only. Capture script: scratchpad `review/f10.js` (port 4500).

**Why it matters:** a failed step is the moment the report is for. The actual result, the failing API call and the bug link are what a developer reads first. If the panel makes typing slow, loses text, or attaches evidence to a step that did not fail, the report gets weaker exactly where it counts.

## Video

![The Fail panel: Fail on step 1, type the actual result, open API calls, preview the masked POST 500, tick it, Attach 1, then Save as Fail](F10/F10-fail-panel.gif)

[Watch the full video (MP4)](F10/F10-fail-panel.mp4) · Drafts and reasons: [Esc keeps the text, reopen, Save; then Skip and Blocked (MP4)](F10/F10-drafts-reasons.mp4) ([GIF](F10/F10-drafts-reasons.gif))

<video controls width="800" src="F10/F10-fail-panel.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Fail panel just opened (no text, no-screenshot nudge, tabs), light / dark | [01-fail-open-light](F10/01-fail-open-light.png), [01-…-dark](F10/01-fail-open-dark.png) |
| Actual result typed, Jira on (Log bug, Link bug) | [02-fail-typed-jira-light](F10/02-fail-typed-jira-light.png), [02-…-dark](F10/02-fail-typed-jira-dark.png) |
| API calls list (failed first, polling grouped ×14) | [03-api-list-light](F10/03-api-list-light.png), [03-…-dark](F10/03-api-list-dark.png) |
| Two calls ticked, "Attach 2" | [04-api-selected-light](F10/04-api-selected-light.png), [04-…-dark](F10/04-api-selected-dark.png) |
| Masked preview of POST 500 | [05-api-preview-light](F10/05-api-preview-light.png), [05-…-dark](F10/05-api-preview-dark.png) |
| Save as Fail with an empty box: error | [06-fail-empty-save-error-light](F10/06-fail-empty-save-error-light.png) |
| Blocked panel (category + actual result) | [07-blocked-light](F10/07-blocked-light.png), [07-…-dark](F10/07-blocked-dark.png) |
| Skip panel (reason) | [08-skip-light](F10/08-skip-light.png), [08-…-dark](F10/08-skip-dark.png) |
| Blocked without a category: error | [09-blocked-no-category-error-light](F10/09-blocked-no-category-error-light.png) |
| Bar after Esc with text (no draft cue) | [10-bar-after-esc-light](F10/10-bar-after-esc-light.png) |
| Draft restored: "Your unsaved note is back." | [11-draft-restored-light](F10/11-draft-restored-light.png) |
| Same step opened as Blocked: Fail draft not offered | [12-draft-other-status-light](F10/12-draft-other-status-light.png) |
| `draft_save` failed: text silently lost | [13-draft-save-failed-light](F10/13-draft-save-failed-light.png) |
| API tab, extension not connected | [14-api-not-connected-light](F10/14-api-not-connected-light.png) |
| API tab, connected, no calls | [15-api-no-calls-light](F10/15-api-no-calls-light.png) |
| Search, no match (dark) | [16-api-no-match-dark](F10/16-api-no-match-dark.png) |
| Search "4xx" (dark) | [17-api-search-4xx-dark](F10/17-api-search-4xx-dark.png) |
| Polling group expanded (dark) | [18-api-group-expanded-dark](F10/18-api-group-expanded-dark.png) |
| After Attach: toast covers the tabs, Note shows nothing attached | [19-api-attached-toast-light](F10/19-api-attached-toast-light.png) |
| Jira on, no token: bug buttons disabled with reason | [20-jira-no-token-light](F10/20-jira-no-token-light.png) |
| Long step text (2-line clamp, Expected only on hover) | [21-long-step-text-light](F10/21-long-step-text-light.png) |
| Counter at 90 % (4600 / 5000) | [22-counter-near-limit-light](F10/22-counter-near-limit-light.png) |
| Over 5000: refused | [23-over-limit-error-light](F10/23-over-limit-error-light.png) |
| Keyboard focus ring on the text box | [24-focus-textarea-light](F10/24-focus-textarea-light.png) |
| Keyboard: API tab then search | [25-focus-api-search-light](F10/25-focus-api-search-light.png) |
| Windows (same panel, no key hints) | [26-fail-open-windows-light](F10/26-fail-open-windows-light.png) |
| Save and stop run next to Save as Fail (dark) | [27-save-and-stop-dark](F10/27-save-and-stop-dark.png) |
| Review after Save and stop run (dark) | [28-review-after-stop-dark](F10/28-review-after-stop-dark.png) |
| 200 % zoom (240 × 180): buttons below the fold | [29-zoom-200-light](F10/29-zoom-200-light.png) |
| Slow `api_calls` (1.5 s): no loading cue | [30-api-loading-light](F10/30-api-loading-light.png) |

## Persona findings

### Product owner (PM, team lead)
- **Works:** one panel for three statuses, with the right fields for each. Save and stop run gives a clean "Blocked by failure at step 2" trail in Review (28). Drafts per step, the no-screenshot nudge as a reminder and not a rule, and Log / Link bug from the same place make this the core of the evidence story.
- **Problems:** the guide promises "your text is never lost", but a failed `draft_save` drops the text with no message (13). Evidence can be attached to a step that ends up not failed: Attach, then Cancel leaves 1 API call and a console file on a Not run step (metrics). There is no severity field: the report and the Jira bug have no way to say how bad the failure is.
- **Ideas:** decide whether a Fail needs a severity (Critical / Major / Minor) that flows into the report and the Jira bug priority. Show "1 call attached" on the Note tab so the tester sees the evidence they built.

### UI designer (visual, UX writer, accessibility)
- **Works:** clear layout at 480 × 360; consistent "Save as Fail / Blocked / Skipped" labels; the danger style on Save and stop run; the counter at 90 % (22); focus rings on the box and tabs (24, 25); dark theme readable (03, 07).
- **Problems:**
  - Focus lands on the heading when the panel opens. The text box is the 3rd Tab stop (after Note tab and Capture now). A tester who pressed Fail by hotkey has to Tab before typing.
  - The Expected result is only in a hover `title` on the step line (21). It is not visible, and not reachable by keyboard or a screen reader, exactly when the tester writes "what happened instead".
  - The empty-Save error (06, 09) appears after a round trip. The box gets no `aria-invalid` and no `aria-describedby` to the error, and focus stays on the button. "Blocked needs a reason category" is backend wording: the field is called "Why is this step blocked?".
  - The attach toast covers the Note / API tabs (19).
  - "API calls (20)" counts raw calls while the list shows 6 rows (03); the PRD says n is the rows listed.
  - The no-match state has no Clear button and sits above the search box (16).
  - Nothing shows while calls load (30).
  - At 200 % zoom the title and tabs wrap and the Save buttons are below the fold (29).
  - Dark theme: primary buttons use the accent with white text (3.08:1, a known global issue).
- **Ideas:** focus the text box on open; show "Expected: …" as one muted line under the step; say "Choose why the step is blocked." under the select.

### Engineer (frontend, backend, performance, security)
- **Works:** the panel opens in 8–20 ms. The draft is debounced (1 s) and sent only when it changed: 1 `draft_save` for a typed sentence. The backend skips unchanged drafts and refuses over-long text instead of cutting it. A stale search answer is dropped by `seq`. The real `attach_api` refuses a call already on the step. Masking happens in the extension, so the UI never holds raw secrets.
- **Problems:**
  - `draftSaver.keep()` swallows errors (`() => {}`, `ui/app.js` `draftSaver`), and the Cancel handler closes anyway, so the text is lost (13).
  - `api_attach` is allowed before the status is saved and is not rolled back on Cancel. It always sends `console: true`, so a console excerpt is attached without the tester seeing it (no Console tab).
  - Esc inside the API preview runs the document handler, which cancels the whole panel instead of going back to the list (only `#api-q` stops Esc).
  - Save and stop run is two commits (`run_set_status`, then `run_stop`): if the second fails, the Fail is saved but the run goes on, with the error shown in a panel that has already saved.
  - No client-side check for an empty required field: every empty Save is an IPC round trip.
  - No Cmd/Ctrl+Enter submit (PRD keys list).
- **Ideas:** surface draft failures and keep the panel open. Make Attach mark calls as "to attach" and commit them with Save (or keep it, but list them and allow Remove). Handle Esc in the preview. Add one `run_set_status { stopRun: true }` call, or make `run_stop` accept the actual result.

### QA (functional, exploratory, basics checklist)
- **Works:**
  - The required rules hold for each status: Fail and Blocked need an actual result, Blocked a category, and Skip a reason (06, 09).
  - Limits are refused, never cut (23).
  - A draft is per step and per status (11, 12), and a status Save clears it.
  - Reopening a saved Fail preloads its actual result.
  - Grouping and expand work (18), and search "4xx" works (17).
  - Not-connected (14) and no-calls (15) states exist.
- **Basics checklist:**
  - No silent data loss: fails, see 13 and attach-then-cancel.
  - An error for every failure: `draft_save` errors are hidden.
  - Confirm destructive actions: Save and stop run turns every later step Blocked in one click, with no confirm (27). It sits right next to Save as Fail.
  - Keyboard: no submit key, and focus starts on the heading.
  - Empty state for every list: yes.
  - Restart: drafts survive (the core test `drafts_are_kept_until_a_status_is_saved_u3`), with up to 1 s of typing lost on a crash (debounce).
- **Gaps in tests:** nothing covers a failed `draft_save`, attach-then-cancel, or Esc in the preview. The mock `api_attach` accepts duplicates while the real backend refuses them (mock drift).
- **Doc mismatch:** the guide says the API calls tab "appears when the browser extension is connected". It is always there for Fail and shows the install hint when not connected (14).

### Real users
- **New tester on day one:** "Where do I type?" Focus is not in the box. Save and stop run in red next to Save as Fail is easy to hit by mistake, and there is no undo.
- **Senior tester:** wants Fail → type → Cmd+Enter without the mouse, and the expected result in view. Also wants to see which calls are already attached, so they do not attach the same call twice and get an error.
- **QA lead:** needs severity on failures for triage. Wants consistent Blocked categories, which the panel gives.
- **Developer reading the report:** gets the actual result, the call and the console excerpt, which is good. But a call attached to a step that later turned Pass or stayed Not run is misleading.
- **Auditor:** "never lost" must be true. A silent draft failure breaks the claim. A console excerpt attached without being shown to the tester is an unreviewed data item, even if it passes the privacy check later.
- **IT admin:** nothing specific. The panel takes focus (by design), and the window is excluded from captures.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F10-1 | A failed `draft_save` is swallowed and Esc/Cancel still closes: typed text is lost with no message (13) | PO, Eng, QA, Auditor | H | S | On a `draft_save` error keep the panel open and show "Could not keep your note: <reason>. Copy it or try again."; also show the error for the 1 s autosave | Fix now |
| F10-2 | Focus lands on the heading; the text box is the 3rd Tab stop | UI (a11y), Senior tester, New tester | H | S | Focus `#panel-text` on open (caret at end); the heading keeps `aria-labelledby` for screen readers | Fix now |
| F10-3 | Attach is committed at once: Attach then Cancel leaves API calls and a console excerpt on a step that is not Fail (metrics `attachThenCancel`) | PO, Eng, Developer, Auditor | H | M | Hold the picked calls in the panel and send `api_attach` right after `run_set_status` on Save (and on Log/Link bug); Cancel drops them | Fix now |
| F10-4 | Save and stop run has no confirm and sits next to Save as Fail; it Blocks every later step (27, 28) | QA, New tester, UI | H | S | Inline confirm in the footer: "Stop the run? Steps 3–5 become Blocked." with Stop run / Keep testing (same pattern as the bar's Stop confirm) | Fix now |
| F10-5 | No Cmd/Ctrl+Enter submit (PRD Keys) | Senior tester, UI (a11y), Eng | M | S | Cmd/Ctrl+Enter = Save; Cmd/Ctrl+Shift+Enter = Save and stop run (still confirms); hint "⌘↩ Save" next to the button | Fix now |
| F10-6 | Expected result is only in a hover title (21) | UI, Senior tester, Developer | M | S | Show "Expected: …" as one muted, clamped line under the step text; full text on focus/click | Fix now |
| F10-7 | Empty or missing-category errors come after a round trip, focus stays on Save, no `aria-invalid`; "reason category" wording (06, 09) | UI (a11y, writer), Eng | M | S | Check required fields in the UI first; focus the field, set `aria-invalid` + `aria-describedby` to the error; text "Choose why the step is blocked." | Fix now |
| F10-8 | The Note tab shows nothing about attached calls; re-attaching the same call gets a backend error; the toast covers the tabs (19) | Senior tester, UI | M | S | Line under the box "API calls attached: 1 · console excerpt" with Remove; mark attached rows "Attached" and disable their checkbox; move the toast below the tabs | Fix now |
| F10-9 | Esc in the API preview closes the whole panel instead of going back to the list | QA, UI (a11y) | M | S | Handle Esc in `#api-preview` (stopPropagation, close preview, focus the row) | Fix now |
| F10-10 | `console: true` is always sent; the tester never sees or chooses the console excerpt (no Console tab) | Auditor, PO, Eng | M | M | Short term: a "Console errors (n)" checkbox in the API tab footer, off when n = 0; later the PRD Console tab | Fix now |
| F10-11 | Save and stop run is two commits; if `run_stop` fails the Fail is saved but the run continues | Eng | L | S | Retry `run_stop` from the error ("Stop failed: Try again"), or one backend call that does both | Later |
| F10-12 | No loading cue while calls load (30); tab count "(20)" counts raw calls, not rows (03) | UI, QA | L | S | "Loading calls…" in `#api-state`; count rows shown (or "6 · 20 calls") | Later |
| F10-13 | No-match state has no Clear and sits above the search box (16) | UI | L | S | Move under the box and add Clear (PRD empty state) | Later |
| F10-14 | 200 % zoom: buttons below the fold, title and tabs wrap (29) | UI (a11y, WCAG 1.4.10) | M | M | Sticky footer with the actions; tabs wrap below the title under 360 px | Later |
| F10-15 | A draft is per status: the Fail text is hidden when the step is opened as Blocked (12) | Senior tester | L | S | Offer "Use your Fail note" when another status has a draft for the step | Later |
| F10-16 | No severity on a Fail; the report and Jira bug have none | PO, QA lead | M | M | Optional Severity (Critical / Major / Minor / Trivial) on Fail, shown in report and mapped to Jira priority | Owner decision |
| F10-17 | Preview shows `•••` with no reason or count; PRD wants "••••• masked (token)" and "3 fields masked"; no duration column, grey "Recording" dot | UI, Auditor | L | M | Show the extension's reasons (`_maskedReasons`) and a count in the preview header; add duration (F11 owns the mask data) | Later |
| F10-18 | Mock drift: mock `api_attach` accepts duplicates; tests miss draft failure, attach-then-cancel, Esc in preview | QA | M | S | Mirror E11 refusal in the mock; add the three cases to the suite | Fix now |
| F10-19 | Guide says the API calls tab "appears when the browser extension is connected"; it is always there on Fail (14) | UI (writer) | L | S | Fix the guide sentence: "The API calls tab lists recorded calls; without the browser extension it shows how to install it." | Fix now |

## Metrics

| Measure | Value |
| --- | --- |
| Click Fail → panel visible (5 runs, mock) | 20, 10.3, 7.8, 9.9, 8.4 ms |
| Invokes on panel open | `window_mode` 1, `api_status` 1, `api_calls` 1 |
| Typing a 40-char sentence (40 ms/key) | `draft_save` 1, `limits` 1 (first focus) |
| Search "cart" typed (60 ms/key, 200 ms debounce) | `api_status` 1, `api_calls` 1 |
| Save as Fail | `run_set_status`, `run_go`, `window_mode` (3) |
| Slow `api_calls` (1.5 s) | panel still opens in 56 ms; tab shows no loading cue |
| Tab order from open | Note tab → Capture now → text box → Log bug → Link bug → Cancel → Save and stop run → Save as Fail → (body) |
| Attach then Cancel | step stays Not run with 1 API call + console file attached |
| Screenshots | 37 PNG (1.1 MB) |
| Videos | F10-fail-panel 13.0 s: MP4 92 KB, GIF 782 KB; F10-drafts-reasons 11.8 s: MP4 79 KB, GIF 630 KB (GIFs at native 480 px) |

## Docs impact

When each Fix-now item is fixed, change these docs:

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F10-1 | §5 "Drafts": add "If Testmate cannot keep your note, the panel stays open and says why." | M7 / EC-5.11: add the draft-save failure behaviour | Fixed: a failed draft save no longer loses text | `draft_save`: state that the UI shows its error | Add case: `draft_save` rejects → panel stays, message shown | – |
| F10-2 | §5 "The Fail panel": "The cursor starts in the text box." | Fail panel: "opens with focus in the actual result" | Changed: Fail panel focuses the text box | – | Add case: focus on open = `#panel-text` | – |
| F10-3 | §5 and §10 "What happens during a run": calls are attached when you save | S7 / Fail panel States: Attached happens on Save; Cancel drops picks | Fixed: API calls attach only when the step is saved | `api_attach`: called after `run_set_status`; note ordering | Add case: Attach → Cancel → no calls on the step | PROTOCOL.md only if the attach flow text changes |
| F10-4 | §5 Buttons: describe the confirm for **Save and stop run**; retake `guide/images/fail-panel.png` if the footer changes | Glossary "Stop run": add the confirm | Added: confirm before Save and stop run | – | Add case: Save and stop run → confirm → Keep testing does nothing | – |
| F10-5 | §5 Buttons: "⌘↩ / Ctrl+Enter saves." | Fail panel Keys (already stated; mark built) | Added: Cmd/Ctrl+Enter saves in the panel | – | Add case for both platforms (forcePlatform) | – |
| F10-6 | §5 "The Fail panel": "The panel shows the step's expected result."; retake `fail-panel.png` | Fail panel Header: add the Expected line | Added: expected result shown in the Fail panel | – | Add case: Expected visible, long text clamped | – |
| F10-7 | §5: "Save tells you which field is missing." | EC-5.03: client-side check and focus | Changed: clearer missing-field errors | Error strings table if the category wording changes | Add case: empty Save → focus + `aria-invalid` | – |
| F10-8 | §5 and §10: "Attached calls are listed under the box; you can remove one." | Fail panel States "Attached": list + Remove | Added: attached calls listed in the Fail panel | `api_detach` (new) if Remove is built | Add case: attached row disabled; duplicate attach impossible | – |
| F10-9 | §10: "Esc closes the preview." | Fail panel Keys: Esc order preview → search → close | Fixed: Esc in the API preview goes back to the list | – | Add case: Esc in preview keeps the panel open | – |
| F10-10 | §10: describe the Console errors checkbox | S7 Console: short-term checkbox until the Console tab | Added: choose whether to attach console errors | `api_attach.console` now user-chosen | Add case: console off → no `consoleFile` | PROTOCOL.md / README: console excerpt is opt-in per step |
| F10-18 | – | – | – | – | Add the three missing cases; note mock E11 parity | – |
| F10-19 | §5 last paragraph: fix the API calls tab sentence | – | – | – | – | – |

**Owner decision needed:** F10-16 (severity on Fail: add it, and map it to Jira priority?).

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass (owner rule: 2 passes). Mock UI on port 4511 with an invoke wrapper that logs every call and can delay or fail any command (script: scratchpad `review/p2f10.js`). Probes: Tamil + Arabic + emoji text, accessibility tree, Esc during a slow Save and a slow Save and stop run, autosave timer firing during Save, a failed `draft_save` followed by Esc, Tab order in Blocked, Windows labels with forced colours and reduced motion, whitespace-only text, `run_stop` failing after the Fail was saved, 200 % zoom on Blocked. Backend read for draft-loss paths: `crates/testmate-desktop/src/storage.rs` `append_line`, `crates/testmate-core/src/eventlog.rs` `EventWriter::append` / `read_log`, `crates/testmate-desktop/src/session.rs` `commit`, `save_draft`, `open` (log repair), `AppError::Log`.

**PO decisions already made (not re-opened):** F10-16 severity is in: an optional Severity (Critical / Major / Minor / Trivial, default none) on Fail, shown in the report and mapped to Jira priority in Log bug. F10-4: Save and stop run gets a confirm.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F10-1 | Confirmed, and worse | `ui/app.js` `draftSaver.keep()` sets `sent = keyOf(v)` **before** `draft_save` answers and swallows the error. A failed autosave is therefore never retried: Esc/Cancel sees "unchanged" and sends nothing (probe: 1 `draft_save` call in total, panel closed, no message). Fix must set `sent` only on success. |
| F10-2 | Confirmed | `openPanel` never focuses `#panel-text`; first Tab from open goes to Capture now (Blocked: Capture now → category → text). |
| F10-3 | Confirmed | `ui/apicalls.js:209` calls `api_attach` at once; Cancel has no rollback. |
| F10-4 | Confirmed (PO: confirm will be added) | `panel-stop` handler has no confirm. Add: Esc in the confirm = Keep testing (see F10-22). |
| F10-5 | Confirmed | No Meta/Ctrl+Enter handler in `ui/app.js`. |
| F10-6 | Confirmed | Expected only in `#panel-step.title` (`openPanel`); the accessibility tree shows the step text only. |
| F10-7 | Confirmed | `#panel-text` has no `required` / `aria-required`; empty and whitespace-only text are refused only by the backend ("Fail needs an actual result."). |
| F10-8 | Confirmed | Mock adds duplicates; real `attach_api` refuses them (E11). |
| F10-9 | Confirmed | Only `#api-q` stops Esc (`ui/apicalls.js:34`); the preview falls through to the document Esc handler. |
| F10-10 | Confirmed | `console: true` hard-coded (`ui/apicalls.js:209`). |
| F10-11 | **Underrated** (L → M, Fix now) | When `run_stop` fails the Fail is already saved, but the panel shows the generic commit error "The step could not be saved, so it was not applied: …" (`AppError::Log`) with a raw file path (pass2-05; path text injected). The message is wrong: the step **was** saved, the run just did not stop. Pressing Save as Fail again re-saves and returns to the bar, so the run silently goes on. |
| F10-12 | Confirmed | Tab name "API calls (20)" in the accessibility tree. |
| F10-13 | Confirmed | capture 16. |
| F10-14 | **Overrated** (M → L) | `#panel` has `overflow-y: auto`; at 240 × 180 the buttons are reachable by scrolling (pass2-06). Vertical scroll is allowed by WCAG 1.4.10. Still worth a sticky footer later. |
| F10-15 | Confirmed | `openPanel` uses the draft only when `d.status === kind`. |
| F10-16 | Confirmed, **decided** → Fix now | PO decision above. |
| F10-17 | Confirmed | capture 05. |
| F10-18 | Confirmed | mock `api_attach` (`ui-tests/tests/mock-backend.js:951`) concatenates without a duplicate check. |
| F10-19 | Confirmed | Guide text vs capture 14. |

**Counts:** 19 checked: 17 confirmed (F10-16 now decided), 2 re-rated (F10-11 underrated, F10-14 overrated), 0 wrong.

### New findings

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F10-20 | A failed append can make the **next** saved step vanish on restart. `append_line` (`testmate-desktop/src/storage.rs:228-240`) does `write_all` + `sync_all` with no rollback. On disk full a short write can leave a fragment with no newline; the live writer never repairs it (repair runs only in `Session::open`). The next successful event (e.g. the Fail saved after freeing space) is appended to that fragment, so on the next open `read_log` drops the whole glued line: "1 damaged line was dropped". Silent loss of a step the tester saw as saved. Also: if `sync_all` fails after `write_all` succeeded, the UI says "not applied" but the line is on disk and comes back on restart. | Eng, QA, Auditor | H (rare) | S | In `append_line`, take the file length before writing and `set_len(old_len)` on any error; or, before writing, add a `\n` if the file does not end in one. Add a storage test: failing write → next append → replay keeps the second event. | Fix now · **Fixed** (rollback + fresh-line guard + reader keeps a glued event; ★ storage tests) |
| F10-21 | Disk full during Save or draft shows a raw OS error with the full file path ("… events.jsonl: No space left on device (os error 28)"); `commit` maps every write error to `AppError::Log`, never to `AppError::DiskFull` (whose friendly message exists). `draft_save` and `run_set_status` do no `check_space`. | Real users, UI writer, Eng | M | S | Map `io::ErrorKind::StorageFull` (and ENOSPC) from `commit` to `AppError::DiskFull`; keep the panel open with the text (it already does on Save). | Fix now · **Fixed** (every disk-full `StorageError` → `AppError::DiskFull`; ★ session test) |
| F10-22 | Save, Save and stop run and Cancel each have their own `act()` guard. Esc (or Cancel) while a Save is in flight runs Cancel: it sends `draft_save` and closes the panel to the bar; Save and stop run then jumps to Review ~1 s later (probe log: `run_set_status` → `draft_save` → `window_mode` → `run_set_status:done` → `run_stop`). The 1 s autosave timer can also fire during the Save round trip, because `draft.stop()` runs only after `run_set_status` returns. In the real backend (sync commands, arrival order) that `draft_save` lands **after** `StatusSet`; `Run::apply(DraftSaved)` has no status check, so a stale draft is re-created on a saved step and comes back as "Your unsaved note is back." (the mock orders it the other way, so tests miss it). | Eng, QA, Senior tester | M | S | Call `draft.stop()` before `run_set_status`; one panel-wide busy flag so Esc/Cancel are ignored while a Save is in flight (Esc in the new stop confirm = Keep testing). Optionally drop a `draft_save` whose text equals the saved actual. Add a probe test with a delayed `run_set_status`. | Fix now |
| F10-23 | Accessibility tree: the actual-result box is not marked required (`aria-required` missing; only the label text says "(required)"); the `#panel-draft` status is empty and announced only for restore, so a failed draft is silent to screen readers too. | UI (a11y) | L | S | Add `aria-required="true"` for Fail/Blocked; announce draft errors in `#panel-draft` (part of F10-1). | Fix now (with F10-1/F10-7) |

Checked and fine: Tamil / Arabic / emoji text renders and wraps (`dir="auto"`, pass2-01); whitespace-only text is refused; double click on one button is guarded; forced colours keep the danger button outlined, Windows shows no key hints (pass2-03); a crash between a draft and a status save is safe (each is its own fsynced line), and only up to 1 s of typing is lost to the debounce.

### Updated top 5

1. **F10-1 + F10-23**: draft save failures are silent and never retried: text lost.
2. **F10-20**: a torn append can drop the next saved step on restart.
3. **F10-3**: API calls and console excerpt attached to steps that were not saved as Fail.
4. **F10-4 + F10-22**: Save and stop run needs a confirm, and Esc/Cancel must not race an in-flight Save.
5. **F10-2**: focus the text box on open.

### Final ranked Fix-now list (for the fixers)

| Rank | ID | Fix |
| --- | --- | --- |
| 1 | F10-1, F10-23 | `draftSaver`: set `sent` only after success; on error keep the panel open, show "Could not keep your note: <reason>." in `#panel-draft`/error; `aria-required` on the box |
| 2 | F10-20 | `append_line`: truncate back on error (or newline-guard); storage test |
| 3 | F10-3 | Hold picked calls; `api_attach` after `run_set_status` (and before Log/Link bug); Cancel drops them |
| 4 | F10-22 | `draft.stop()` before Save; panel-wide busy flag; Esc ignored while saving |
| 5 | F10-4 | Inline confirm for Save and stop run ("Stop the run? Steps 3–5 become Blocked." Stop run / Keep testing; Esc = Keep testing) |
| 6 | F10-2 | Focus `#panel-text` on open, caret at end |
| 7 | F10-16 | Optional Severity on Fail (none / Critical / Major / Minor / Trivial) → `run_set_status`, report, Jira priority in Log bug, mock |
| 8 | F10-11, F10-21 | Correct message when `run_stop` fails after the save ("Saved as Fail, but the run did not stop: <reason>. Try again."); map disk full to `AppError::DiskFull` |
| 9 | F10-5 | Cmd/Ctrl+Enter = Save (both platforms, forcePlatform test) |
| 10 | F10-7 | Client-side required check, focus + `aria-invalid` + `aria-describedby`; "Choose why the step is blocked." |
| 11 | F10-6 | Visible "Expected: …" line |
| 12 | F10-9 | Esc in the API preview returns to the list |
| 13 | F10-8 | Attached calls listed with Remove; attached rows disabled; toast below the tabs |
| 14 | F10-10 | "Console errors (n)" checkbox |
| 15 | F10-18 | Mock E11 parity + tests for draft failure, attach-then-cancel, Esc in preview, delayed Save + Esc, torn append |
| 16 | F10-19 | Guide sentence on the API calls tab |

### Docs impact for new Fix-now items

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan |
| --- | --- | --- | --- | --- | --- |
| F10-16 | §5 Fail panel: Severity field; report section shows it; §Jira: severity sets priority | Fail panel fields, report content, Jira field mapping | Added: optional severity on Fail | `run_set_status.severity?` (enum), step view `severity`, `jira_bug_prepare` priority | Cases: none by default, saved and shown in report, mapped priority, missing priority on the Jira screen |
| F10-20 | – | AC-M07.N1: a failed write never damages later lines | Fixed: a failed save can no longer drop the next step on restart | – | Storage test: failing append then good append → replay keeps it |
| F10-21 | Troubleshooting: disk full message | EC disk full: applies to step saves and drafts | Changed: clear disk-full message when saving a step | Error strings: disk full on `run_set_status` / `draft_save` | Case: disk full on Save → friendly message, text kept |
| F10-22 | – | Fail panel: Esc/Cancel ignored while saving | Fixed: Esc during Save no longer leaves a stale draft | – | Case: delayed `run_set_status` + Esc → no draft, one screen change |
| F10-23 | – | – | (with F10-1) | – | a11y case: `aria-required` on Fail/Blocked |

New screenshots: [pass2-01-mixed-script](F10/pass2-01-mixed-script.png), [pass2-03-forced-colors-api](F10/pass2-03-forced-colors-api.png), [pass2-05-stop-fails-raw-error](F10/pass2-05-stop-fails-raw-error.png), [pass2-06-zoom200-blocked](F10/pass2-06-zoom200-blocked.png).

## Fix status (F10 fix batch, 19 Dec)

| ID | Status | What changed |
| --- | --- | --- |
| F10-1, F10-23 | Fixed | `draftSaver` marks text kept only after success; a failed autosave says "Could not keep your note: <reason>." in `#panel-draft`; Cancel/Esc after a failure keeps the panel open (Cancel again closes without it); `aria-required` on Fail/Blocked |
| F10-20, F10-21 | Fixed | (earlier batch) rollback + fresh-line guard; disk full → `AppError::DiskFull` |
| F10-3 | Fixed | Attach only picks; `api_attach` runs after `run_set_status` (and before Log bug); Cancel drops picks; a failed attach keeps the panel and the picks ("Saved, but the API calls were not attached …") |
| F10-22 | Fixed | Draft timer stopped before Save; one panel busy flag; Esc/Cancel ignored while saving; no draft while busy |
| F10-4 | Fixed | Inline confirm "Stop the run? N steps not run yet become Blocked." Stop run / Keep testing; Esc = Keep testing |
| F10-2 | Fixed | Focus in the box on open, caret at the end |
| F10-16 | Fixed | Optional Severity (Critical / Major / Minor / Trivial, no default, radios) on Fail: event log + model (core, wasm32-safe, old logs read), Review, Word/PDF step block + summary "Fail severity: …", Jira upload comment, Log bug priority by name with a note |
| F10-11 | Fixed | "Saved as Fail, but the run did not stop: <reason>. Choose Stop run to try again." Retry calls only `run_stop` |
| F10-5 | Fixed | Cmd+Enter (Mac) / Ctrl+Enter (Windows) saves, Shift adds stop; hint and `aria-keyshortcuts` |
| F10-7 | Fixed | Client-side required check: focus, `aria-invalid`, `aria-describedby="panel-error"`; "Choose why the step is blocked." |
| F10-6 | Fixed | Visible "Expected: …" line (one line, opens on focus) |
| F10-9 | Fixed | Esc in the API preview returns to the list and focuses the row |
| F10-8 | Fixed | Picked/attached calls listed under the tabs with Remove; attached rows checked, disabled and tagged; attach toast removed; `apiCalls[].callId` in the step view |
| F10-10 | Fixed (by F11-7) | Console entries have their own checkboxes; ticked `consoleIds` are sent |
| F10-18 | Fixed | Mock: E11 duplicate refusal, `draftError`, `stopError`, `attachError`, severity; ★ specs in `ui-tests/tests/f10-fail-panel.spec.js` |
| F10-19 | Fixed | USER-GUIDE §10 sentence: calls are attached when the Fail is saved |
| F10-12, F10-13, F10-14, F10-15, F10-17 | Skipped (Later) | Not in this batch, as tagged |

Also found and fixed: the core `field_value` refused select values in the `{id}` shape the form sends ("Priority has a value Jira can't take."); it now takes `{id}` and a bare id (core test `select_values_in_the_form_shape_are_taken_f10_16`).


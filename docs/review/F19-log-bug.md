# F19 review: Log bug / Link bug

**Feature:** PRD S2 (AC-S02.1, .2, .N1, .N2), M10 privacy check before Log bug, EC-9.14 to 9.20, K4 / K-R2 / K-R3 bug rules. Covers Log bug in Jira and Link existing bug, opened from the Fail or Blocked panel and from a Review card. It covers the bug project and issue type, required fields read from createmeta, the "What will be sent" privacy rows, idempotent create (draft, then `postSent`, then a label search), the offline queue with Retry now, link by key or by search, edits kept on Cancel, the "Log another?" prompt, Remove from this step, and the rule that Blocked stays on its step and Fail moves on.
**Reviewed:** 19 Dec 2026, pass 1. Mock UI (`ui-tests/tests/mock-backend.js`, mock Jira only) in Chrome through Playwright on port 4522. The capture script is scratchpad `review/f19.js`. Its invoke wrapper adds a slow createmeta and injects 2 answer shapes that the real backend sends but the mock never does. Code read: `ui/bugs.js`, `ui/app.js` (`panelBug`, `bugEntry`, `bugsLine`, `reviewBugActs`, `bugQueueBits`), `ui/index.html` (bug and link modals), `crates/testmate-desktop/src/jira/bug.rs` (`prepare`, `create`, `deliver`, `finish`, `retry_item`, `search`, `link`), `crates/testmate-core/src/jira_bug.rs` (`preview`, `pick_issue_type`, `pick_link_type`, `summary_prefill`, strings), plus the memory notes on K4 idempotency, the unverified Jira API, and createmeta with no cache. Demo data only. No real Jira site and no token were used.

**Why it matters:** the bug is the thing the developer acts on. If the dialog says "linked" when nothing was linked, shows the tester's note twice, or quietly moves the tester past the failed step, the bug gets weaker or never gets logged. The duplicate-safe create and the offline queue are strong. Most of the problems are in the wording and the flow around them.

## Video

![Log bug from the Fail panel: type the actual result, Log bug in Jira, add a note and a priority, open the description, tick the privacy box, Create bug, Done, then step 2 on the bar shows Bug QA-210](F19/F19-log-bug.gif)

[Watch the full video (MP4)](F19/F19-log-bug.mp4) · Link existing bug: [search, link by key, Remove from this step (MP4)](F19/F19-link-bug.mp4) ([GIF](F19/F19-link-bug.gif)) · Error and fix: [offline, then queued, then Retry now from Home creates it (MP4)](F19/F19-bug-queued-retry.mp4) ([GIF](F19/F19-bug-queued-retry.gif))

<video controls width="800" src="F19/F19-log-bug.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Fail panel with actual result: Log bug in Jira / Link existing bug, light / dark | [01-…-light](F19/01-fail-panel-bug-buttons-light.png), [01-…-dark](F19/01-fail-panel-bug-buttons-dark.png) |
| Log bug form (summary prefilled, Priority, What will be sent, image of this step ticked), light / dark | [02-log-bug-form-light](F19/02-log-bug-form-light.png), [02-…-dark](F19/02-log-bug-form-dark.png), whole modal [02b-light](F19/02b-log-bug-form-full-light.png), [02b-dark](F19/02b-log-bug-form-full-dark.png) |
| Description that will be sent, opened | [03-…-light](F19/03-description-preview-light.png), [03-…-dark](F19/03-description-preview-dark.png) |
| Loading the form (createmeta 1.5 s): text only, focus on Cancel | [04-loading-form-light](F19/04-loading-form-light.png) |
| Required custom fields (select, text, number, multiselect, textarea, date) | [05-required-fields-light](F19/05-required-fields-light.png) |
| Required fields empty: inline errors, focus on the first | [06-required-validation-light](F19/06-required-validation-light.png) |
| Image of another step ticked: "Sending 2 of 2", privacy tick cleared | [07-other-image-added-tick-cleared-light](F19/07-other-image-added-tick-cleared-light.png) |
| Keyboard focus on the privacy tick | [08-focus-privacy-tick-light](F19/08-focus-privacy-tick-light.png) |
| Creating (buttons disabled, `aria-busy`) | [09-creating-light](F19/09-creating-light.png) |
| Created: "Bug QA-210 created and linked", Done (no Open link) | [10-created-light](F19/10-created-light.png) |
| Bar after Log bug from a Fail: moved on to step 3 | [11-bar-after-log-bug-light](F19/11-bar-after-log-bug-light.png) |
| Step 2 on the bar: "Bug QA-210" | [12-bar-bug-chip-light](F19/12-bar-bug-chip-light.png) |
| Review card: "Bugs: QA-210 (logged)" + Remove from this step | [13-review-card-logged-light](F19/13-review-card-logged-light.png) |
| "This step already has QA-210. Log another?" | [14-log-another-prompt-light](F19/14-log-another-prompt-light.png) |
| Link dialog: empty / results / key typed (button turns into Link) | [15](F19/15-link-empty-light.png), [16](F19/16-link-results-light.png), [17](F19/17-link-key-typed-light.png) |
| Linked toast; duplicate refused; "QA99" treated as words | [18](F19/18-linked-toast-light.png), [19](F19/19-link-duplicate-light.png), [20](F19/20-link-words-no-match-light.png) |
| Remove from this step: toast, no confirm, no Undo | [21-remove-from-step-toast-light](F19/21-remove-from-step-toast-light.png) |
| Review card with logged + linked bugs; link results (dark) | [22-review-card-bugs-dark](F19/22-review-card-bugs-dark.png), [23-link-results-dark](F19/23-link-results-dark.png) |
| Link search failed + Try again; bad key; 240-character query | [24](F19/24-link-search-error-light.png), [25](F19/25-link-bad-key-light.png), [26](F19/26-link-long-query-light.png) |
| Offline: queued message; bar "Bug queued (not created)"; Home row with Retry now / Remove | [27](F19/27-queued-light.png), [28](F19/28-bar-bug-queued-light.png), [29](F19/29-home-bug-queued-light.png) |
| Lost answer: "Jira shows no bug from the last try. Create it now?" | [30-needs-confirm-light](F19/30-needs-confirm-light.png) |
| Reopened with a pending draft: "Checking…" then found | [31-checking-light](F19/31-checking-light.png), [32-found-light](F19/32-found-light.png) |
| Refusals: no Labels field / field Testmate can't fill (+ Link existing bug) / linking off / no Bug type (+ Open Settings) | [33](F19/33-labels-refused-light.png), [34](F19/34-cantfill-light.png), [35](F19/35-nolink-light.png), [36](F19/36-no-bug-type-light.png) |
| No token: buttons disabled with the reason | [37-no-token-panel-light](F19/37-no-token-panel-light.png) |
| Jira off: no buttons in the panel; Review repeats a plain hint on every failed card | [38](F19/38-jira-off-panel-light.png), [39](F19/39-jira-off-review-light.png) |
| Quick run: "not linked" in the form, but "created and linked" after Create | [40](F19/40-quick-run-not-linked-light.png), [41](F19/41-quick-run-says-linked-light.png) |
| Real `create` answer "Bug … was created. Issue linking is turned off…" (injected): UI shows "created and linked" | [42-partial-success-hidden-light](F19/42-partial-success-hidden-light.png) |
| Reused draft: tester's note shown twice in the description (real `prepare` shape, injected) | [43-reused-draft-text-twice-light](F19/43-reused-draft-text-twice-light.png) |
| Blocked panel also offers the bug buttons | [44-blocked-panel-bug-buttons-light](F19/44-blocked-panel-bug-buttons-light.png) |
| Summary over 255 characters + long note | [45-summary-too-long-light](F19/45-summary-too-long-light.png) |
| Windows (same dialog) | [46-log-bug-windows-light](F19/46-log-bug-windows-light.png) |
| 200 % zoom (460 × 410): the modal scrolls | [47-zoom-200-light](F19/47-zoom-200-light.png) |

## Persona findings

### Product owner (PM, team lead)
- **Works:**
  - Defects get logged from the failure itself. The summary, steps 1..N, expected and actual, environment, first seen, "Reproduced k of n" and the run marker are filled in for the tester (03).
  - Duplicate safety is designed properly: the draft is logged before any request, a label search runs after a lost answer, and a second POST needs the tester's confirm (30, 31, 32).
  - Offline work is safe. The bug is queued, it is created in the background when the network returns, and it shows on the bar and on Home (27–29, queue video).
  - Every refusal names a way out: Link existing bug (34) or Settings (36).
- **Problems:**
  - The success message always says "created and linked", including when the bug was only found by the label search (32), when a Quick run has no tested issue (41), and when the backend reports that linking or attaching failed (42). The tester and the lead believe a link exists when it does not.
  - Cancel in Log bug, after Log bug from a Fail, still moves on to the next step (metrics). The Fail is already saved, so the tester is past the failure with no bug logged. The bar has no Log bug button, so getting back means ‹ and Fail again.
  - There is no severity. The PO has decided to add one (F10-16), and it plugs in here (see "Severity hook").
- **Ideas:** an "Open QA-210 in Jira" button on the success line. Say which step a queued bug belongs to on Home.

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - Clear sections (Details, What will be sent, Images of this step, Other steps, Files), and the tick sits next to Create bug (02).
  - Required fields are marked "(required)" or "(optional)", errors appear inline under each field, and focus moves to the first missing field (06).
  - Focus is managed: Cancel while loading, Summary when the form is ready, Done after the result. Focus stays inside the modal (Tab loops back: metrics). Buttons are disabled with the reason when there is no token (37).
  - Link turns "Search" into "Link" as soon as the text looks like a key (17).
- **Problems:**
  - A left-out image of another step is drawn in the danger style (red border, pink fill) (02, 07, 40). Leaving an image out is the safe default, but it looks like an error.
  - The success state is a single grey hint line, and the key is not a link or a button (10).
  - With Jira off, Review prints "Log bugs straight to Jira: set up Jira in Settings." in italics on every failed card, with no button (39). The PRD calls it a hint, so it should be shown once and be actionable.
  - "Priority (optional)" offers "None". The bug then gets Jira's default priority, which "None" does not say (02).
  - Loading shows only text, with no progress cue, and Cancel is the only control (04). At 200 % zoom Create bug is far below the fold, but it can be reached by scrolling (47).
  - The needs-confirm prompt hides the whole form, so the tester confirms a create without seeing what will be sent (30).
  - Dark theme: the primary Create bug button uses the accent with white text (3.08:1, the known global issue) (03 dark).
- **Ideas:** make the queued Home line say "Bug for step 2 queued (not created)". Use "Jira default" in place of "None".

### Engineer (frontend, backend, performance, security)
- **Works:**
  - Opening the form takes 55–62 ms (mock), 60 ms on the first open (lazy `bugs.js`) and 35 ms after that.
  - Create to Done takes 34–44 ms.
  - Opening sends 3 invokes and Create sends 2 (metrics).
  - The real `prepare` fetches the create screen and the link types side by side (`tokio::join!`). There is no createmeta cache, which is a deliberate trade-off.
  - `create` holds `bug_busy_guard`, logs the draft before any request, and never sends a second POST after an unknown outcome without `confirmCreate`. The background `retry_item` only searches after a POST may have been sent.
  - `finish` logs BugLinked first, then attaches (skipping files already there), then links (skipping a link that exists).
  - Text is refused when too long, never cut, and the include IDs are checked against the prepared set.
- **Problems:**
  - **The UI drops the backend's `reason` for created/found** (`ui/bugs.js` `create()`, which calls `finished(... T.done(key))`). The real `bug.rs create` returns `reason: "Bug X was created. <attach/link error>"` when `finish` fails. The UI shows "created and linked" anyway (42).
  - **The reused draft text shows twice in the preview.** The real `prepare` returns `description: desc.preview(&set.text)`, which already starts with the tester's text, and `updatePreview()` puts `#bug-text` in front of it again (43). When the tester edits the note, the old copy stays in the preview. The mock's description has no text, so the suite cannot see this.
  - **The issue type setting is ignored when the project has Bug or Defect.** `pick_issue_type` tries "Bug", then "Defect", and only then the configured type. But Settings shows the issue type dropdown whenever a value is stored (`ui/settings.js` `renderIssueTypes`, `|| !!s.jiraBugIssueType`). A tester can pick "Task", and the app still creates a Bug. The mock prefers the setting (`settings.jiraBugIssueType || …`), so the mock and the real backend disagree.
  - `panelBug`'s `onClose` ignores `done`, so after Fail it moves on even on Cancel (`barAfterFailCancel` = Step 3/5).
  - Mock drift (smaller):
    - mock summary "Quick run step 2 failed" vs real "Step 2 failed: …";
    - mock search matches any single word, while the real search is JQL `text ~` in the bug project;
    - mock `existing` drops queued bugs.
  - Security: the token stays in the backend. The bug label is `testmate-<uuid>` and carries no personal data. The description goes through the privacy tick, but the background retry sends the checked set again with no new check. That is by design (K-R3 rule 12), and it matches what the tester ticked.
- **Ideas:** return `description` without the tester's text (`preview("")`), so the UI is the one place that joins them. Return `linked: bool` and `attached: n` with created/found, and let the UI build the message from them.

### QA (functional, exploratory, basics checklist)
- **Works:**
  - Required fields are checked in the UI, and the backend checks the same rules (06).
  - The tick is cleared when an item is added, and it is never restored after reopening (07, metrics).
  - Edits survive Cancel and reopen in the same session (`editsKeptAfterCancel`).
  - The same bug twice is refused (19), and a bad key format is refused (25).
  - "Log another?" appears when the step already has a bug (14).
  - Blocked stays on its step after Log bug or Cancel (`barAfterBlockedCancel` = Step 2/5). The guide-gaps bug from 19 Dec is fixed.
  - Search errors give Try again (24).
  - The offline, queued, Retry now and created path works end to end (queue video).
- **Basics checklist:**
  - **An error for every failure:** fails. A partial success is reported as full success (42).
  - **No silent data loss:** Home **Remove** on a queued bug deletes it with no confirm, and the bug is then never created (29).
  - **Confirm destructive actions:** Remove from this step has no confirm and no Undo (21). It is local only, but the report loses the link.
  - **Uniqueness:** OK (one key per step).
  - **Empty states:** OK (20).
  - **Limits:** the summary (45) and the search (26) both have limits.
  - **Keyboard:** works, and focus stays inside the modal.
  - **Restart:** the queue is persisted (`queue.rs`). Edits made in the dialog last only for the session (`bugEdits` Map). That matches the spec (K-R3 16), but it is worth knowing.
- **Gaps in tests:** nothing covers created-but-link-failed, reused-draft preview text, or Cancel-after-Fail moving on. The mock cannot produce the first two.
- **Mock vs real:** see the Engineer section. Check any claim about the issue type or the preview against `bug.rs`, not the mock.

### Real users
- **New tester on day one:** "I pressed Cancel and it jumped to step 3, so where did my bug go?" Also: "the red box on the other image means something is wrong?"
- **Senior tester:** wants to open the new bug at once to add a video or a comment (10). Wants the summary to describe the problem and not the step ("TC-014 step 2 failed: Open a product…" says nothing about the coupon). Likes "Log another?" and the duplicate safety.
- **QA lead:** needs severity and priority set consistently (decided, not built). Needs to trust "linked": a bug that is not linked to QA-1423 is missing from the story's traceability.
- **Developer reading the bug:** gets clear steps, expected and actual, environment, and correlation IDs. The tester's note shown twice (43) looks sloppy. The summary is generic.
- **Auditor:** each bug carries `testmate-<uuid>` and the run marker, so it traces back to the run. The privacy tick is required before every create from the dialog. The background retry reuses the ticked set, and the PRD should say so in M10.
- **IT admin:** needs the Labels field on the Bug screen (33) and issue linking turned on (35). Both messages say exactly what to ask the Jira admin for.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F19-1 | Success always says "created and linked": found (32), Quick run with no tested issue (41), and created-but-link/attach-failed, where the backend `reason` is dropped (42) | PO, Eng, QA, QA lead | H | S | Show `r.reason` when present. Otherwise build the line from the facts: "Bug QA-210 created" + " and linked to QA-1423" only when linked; "Found QA-210 from the last try". Backend: return `linked`/`attached` (or keep a reason for every case) | Fix now |
| F19-2 | Cancel in Log bug / Link bug after a Fail still moves on; the tester leaves the failure with no bug and no bar button to come back (metrics) | PO, New tester, Eng | H | S | `panelBug` `onClose(done)`: move on only when `done` is true; on Cancel stay on the failed step (the Fail is saved) | Fix now |
| F19-3 | The tester's note shows twice in the description preview for a reused draft (queue Retry now, reopen after needs-confirm) because the real `prepare` already puts it in `description` (43) | Eng, Developer, UI | M | S | Backend returns `description` without the text (`preview("")`), or the UI stops putting it in front when `prep.text` is set. Fix the mock to match the real shape | Fix now |
| F19-4 | Home **Remove** on a queued bug deletes it with no confirm, and the line does not say which step (29) | QA, PO, UI | M | S | Inline confirm "Remove the queued bug for step 2? It will not be created in Jira." Line text "Bug for step 2 queued (not created)" | Fix now |
| F19-5 | No way to open the new bug from the result (10) | Senior tester, PO, UI | M | S | Make the key in the success line a link button ("Open QA-210 in Jira", `open_link jiraBug`) | Fix now |
| F19-6 | Jira off: Review repeats a plain italic hint on every failed card, with no action (39) | UI, New tester | L | S | One note above the cards: "Log bugs straight to Jira." + **Set up Jira** button (opens Settings → Jira); no per-card text | Fix now |
| F19-7 | A left-out image of another step is drawn in the danger style (red/pink) (02, 07) | UI | L | S | Muted style for left-out (dimmed thumbnail, "Not sent" label); keep danger only for errors | Fix now |
| F19-8 | Mock drift hides real bugs: preview without text, issue type precedence, Quick run summary, search matching, `existing`; no tests for the partial-success reason or Cancel-after-Fail | QA, Eng | M | S | Align `mock-backend.js` with `bug.rs`; add tests for F19-1/2/3 that fail on the old code | Fix now |
| F19-9 | Issue type setting ignored when the project has Bug/Defect, yet Settings shows the dropdown when a value is stored (tester picks Task, gets Bug) | Eng, IT admin | M | S | Decide the precedence: configured type first when the project has it (admin intent), or hide the dropdown whenever Bug/Defect exists and clear the stale value | Owner decision |
| F19-10 | "Priority: None" is ambiguous; Jira applies its default (02) | UI (writer) | L | S | Option label "Jira default" | Fix now |
| F19-11 | Needs-confirm prompt hides what will be created (30) | UI, Auditor | L | S | Keep the summary and "Sending n of m" visible under the prompt, read-only | Later |
| F19-12 | Remove from this step: no Undo (21) | QA, Senior tester | L | M | Toast with Undo (re-record locally; the Jira link was never removed) | Later |
| F19-13 | The summary prefill describes the step, not the defect ("TC-014 step 2 failed: Open a product…") | Senior tester, Developer | M | S | Prefill "TC-014 step 2: <actual result, first line>" and fall back to the step text; this is a K-R3 copy change | Owner decision |
| F19-14 | Fail severity (decided F10-16) is not in Log bug yet | PO, QA lead | M | M | See "Severity hook" below. Built in the "Next" batch | Later |
| F19-15 | Loading has no progress cue; 2–3 createmeta GETs on each open, by design (04) | UI, Eng | L | S | Skeleton rows or a small spinner after 300 ms; keep the no-cache decision | Later |
| F19-16 | "QA99" (no dash) is searched as words and finds nothing (20) | QA | L | S | When a search finds nothing and the text matches `^[A-Z]+\d+$`, suggest "Did you mean QA-99?" | Later |
| F19-17 | PRD M10 says the check runs before "every Retry"; the background bug retry reuses the ticked set without a new check (K-R3 rule 12) | Auditor, PO | L | S | PRD wording: the manual Retry shows the check; the automatic retry sends exactly the set the tester ticked | Fix now (docs) |

## Severity hook (PO decision F10-16, for the "Next" batch)

The optional Fail severity (Critical / Major / Minor / Trivial, default none) plugs into Log bug at these points:

- **Core:** `crates/testmate-core/src/jira_bug.rs`. Add a pure `priority_for(severity, options: &[FieldOption]) -> Option<String>` that matches by **option name**, because priority IDs differ per site:
  - Critical → Highest, then High;
  - Major → High;
  - Minor → Low;
  - Trivial → Lowest, then Low.

  Unit-test it against the default and custom priority schemes. Add a "Severity: Major" line to `BugDescription::preview` and `adf`.
- **Desktop:** `crates/testmate-desktop/src/jira/bug.rs` `prepare`. For a new bug (no draft), when `plan.fields` has `priority`, set `field_values["priority"] = {id}` from the step's severity. A reused draft keeps the tester's value. If the screen has no Priority field, the severity stays in the description only.
- **UI:** `ui/bugs.js` already prefills from `prep.fieldValues` (`prefill()`), so it needs no change. Optionally add "(from severity Major)" after the Priority label.
- **Mock:** `jira_bug_prepare` returns `fieldValues.priority` from the step's severity. Add a scenario `severity: 'major'`.
- **Contract:** `jira_bug_prepare.fieldValues` gains a default that comes from severity (ipc-contract §K).

## Metrics

| Measure | Value |
| --- | --- |
| Log bug click → form ready (5 runs, mock) | 57, 61, 55, 56, 62 ms; first open (lazy `bugs.js`) 60 ms, second 35 ms |
| Create bug → Done (5 runs) | 44, 34, 34, 39, 36 ms |
| Invokes on open (from the Fail panel) | `run_set_status` 1, `window_mode` 1, `jira_bug_prepare` 1 |
| Invokes on Create | `jira_bug_create` 1, `run_view` 1 |
| Invokes on Done | `window_mode` 1, `run_go` 1 (moves on after Fail), `run_view` 1 |
| Tab order in the form | Summary → note → Priority → Include (this step) → Include (other) → Description summary → privacy tick → Cancel → (loops; Create is skipped while disabled) |
| Focus after an empty required Create | first required field (`bugf-customfield_10010`) |
| Focus on a "can't fill" refusal | Link existing bug |
| Bar after Fail + Log bug → Done / Cancel | Step 3/5 / Step 3/5 (moves on both times) |
| Bar after Blocked + Log bug → Cancel | Step 2/5 (stays) |
| Privacy tick after ticking another step's image | cleared |
| Note kept after Cancel and reopen | yes ("Only with lower-case coupon codes.") |
| Partial success shown as | "Bug QA-210 created and linked" (backend reason dropped) |
| Reused-draft note in preview | shown 2 times |
| Screenshots | 52 PNG (about 1.8 MB) |
| Videos | F19-log-bug 16.9 s: MP4 162 KB, GIF 1.37 MB; F19-link-bug 14.0 s: MP4 188 KB, GIF 1.59 MB; F19-bug-queued-retry 15.6 s: MP4 230 KB, GIF 1.88 MB |

## Owner hands-on checks (real Jira, not done here)

These need a real Jira Cloud test site and a token. They are the facts from memory `jira-api-unverified.md` that only the mock has proven:

1. createmeta `/rest/api/3/issue/createmeta/{p}/issuetypes[/{id}]`: which array name the site returns. Check that required custom fields show up (EC-9.14).
2. Log bug on a project whose Bug screen has **no Labels field**: expect the refusal in screenshot 33, with nothing created.
3. A lost answer: cut the network right after Create (for example, turn Wi-Fi off during "Creating…"). Then reconnect and reopen. Expect "Checking whether the last try…" and **exactly one** bug with label `testmate-<uuid>` (AC-S02.N1). This covers search/jql eventual consistency.
4. Link direction: the bug is `outwardIssue`, and on QA-1423 it shows under the chosen link type, for example "relates to" / "is blocked by". Try a site where the link type is named differently (EC-9.15).
5. Offline: create with the network off, which queues the bug. Restart the app and go back online. The background retry creates it once, and the bar and Home update (EC-9.17).
6. Link existing bug by a key from another project, and by a text search (JQL `text ~`).
7. A priority scheme with custom names (for the severity mapping later).

## Docs impact

When each Fix-now item is fixed, change these docs:

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F19-1 | §9 "Log a bug": replace the single "Bug QA-124 created and linked" with the cases "created and linked to QA-1423", "created (this run has no Jira issue, so it is not linked)", "found from the last try", "created, but …: it is retried"; retake the F19-log-bug clip end frame if wording changes | S2 AC-S02.1: result message states link outcome; K-R3 copy table | Fixed: Log bug no longer says "linked" when nothing was linked | `jira_bug_create` result: `reason` always set (or new `linked`/`attached` fields) and the UI shows it | Cases: Quick run → "not linked"; found; created + link refused → reason shown | – |
| F19-2 | §5 "The Fail panel" / §9: "If you cancel Log bug, you stay on the failed step." | Glossary / K-R3 13: move on only after a bug is logged or linked | Fixed: cancelling Log bug keeps you on the failed step | – | Case: Fail → Log bug → Cancel → bar stays on the step (★ fails on old code) | – |
| F19-3 | – | – | Fixed: your note no longer appears twice in the bug description preview | `jira_bug_prepare.description`: no tester text (UI joins) | Case: reused draft → note once in the preview; mock returns the real shape | – |
| F19-4 | §9 "Things you may see" (queued) and §2 Home: Remove asks first; line names the step | AC-S02.N2 / Not uploaded queue: confirm before removing a queued bug | Changed: removing a queued bug asks first | `jira_queue_remove` unchanged (UI confirm) | Case: Remove → confirm → Keep does nothing | – |
| F19-5 | §9: "Click the bug key to open it in Jira." | S2: success line opens the bug | Added: open the new bug from the Log bug result | `open_link {what:'jiraBug'}` already exists | Case: key button calls `open_link` | – |
| F19-6 | §9 last paragraph: one note with **Set up Jira**; retake `guide/images` Review shot if it shows the hint | SCR Review: Jira-off hint once, actionable | Changed: one "Set up Jira" note in Review | – | Case: Jira off, 2 failed steps → 1 note | – |
| F19-7 | Retake `guide/images/log-bug.png` | – | Changed: left-out images are dimmed, not red | – | Visual check only | – |
| F19-8 | – | – | – | Mock parity note for `jira_bug_prepare` | New cases listed above; note mock parity in Section K | – |
| F19-10 | §9 step 3 if Priority is mentioned | – | Changed: "Jira default" priority label | – | – | – |
| F19-17 | §9 "The privacy check": automatic retry sends what you ticked | M10 AC-M10.3: manual Retry shows the check; automatic retry sends the ticked set | – | – | – | – |

**Owner decisions needed:** F19-9 (which issue type wins: the configured one, or Bug/Defect?), F19-13 (should the summary prefill use the actual result instead of the step text?).

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, pass 2 (the final pass). Mock UI in Chrome through Playwright on port 4531, mock Jira only. The probe script is scratchpad `review/p2f19.js` (`PROBES=i18n,utf16,double,cancel,a11y,zoom,checking,corr,partial,win`), and its results are in `review/p2f19-out.json`. A second invoke wrapper adds 3 things the mock never sends: the real summary limit (counted in UTF-16 units), the F17 `files[].correlationIds` shape, and the reason text. Code read again from the working tree at 12:18: `crates/testmate-desktop/src/jira/bug.rs` (changed by the F17 fixer at 12:14), `jira/commands.rs`, `jira/flow.rs` (`retry_queue`), `jira/queue.rs` (`due`, `upsert`), `crates/testmate-core/src/run.rs` (`BugDraft`/`BugLinked` replay, `resolved`), `crates/testmate-core/src/jira_bug.rs`, `ui/bugs.js`, `ui/app.js` (`panelBug`, `bugQueueBits`, `reviewBugActs`), `ui/dom.js` (`textLength`, `counter`). Backend tests: `cargo test -p testmate-desktop jira::bug` (result under "Re-checks").

**PO decisions already made (not reopened here):**
- The issue type chosen in Settings wins. Bug or Defect is used only when no type is set.
- The summary prefill uses the first line of the actual result, and falls back to the step text.
- Cancel in Log bug or Link bug never moves on. Only a completed create or link follows the advance setting, and Blocked stays on its step.
- The optional Fail severity maps to Jira priority.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F19-1 | **Confirmed, underrated (backend too)** | `ui/bugs.js` `create()` calls `finished(T.done(key))` and ignores `r.reason`. The backend's own success reason is also wrong: `bug.rs create` returns `reason: b::bug_done(&key)` ("created and linked") for `found`, and in a Quick run where `set.tested` is `None` and nothing is linked. Fixing only the UI is not enough. |
| F19-2 | **Confirmed** | Probe `cancel`: Fail → Log bug → **Esc** gives bar Step 2/5 → Step 3/5, and Fail → Link existing bug → Esc does the same (pass2-03). `panelBug` `onClose` ignores its `done` argument. The PO rule is now decided. |
| F19-3 | **Confirmed** | `bug.rs prepare` still returns `description: desc.preview(&set.text)` (and `description_no_test_data` does the same). `updatePreview()` puts `#bug-text` in front of it. |
| F19-4 | Confirmed | `bugQueueBits` Remove calls `jira_queue_remove` straight away, and the line has no step number. |
| F19-5 | Confirmed | `finished()` shows plain text. The backend already returns `url`. |
| F19-6 | Confirmed | `reviewBugActs` returns `<p class="hint jira-off">` on every failed card when Jira is off. |
| F19-7 | Confirmed | pass2-07: the unticked image of another step is red/pink, while the unticked **file** row next to it is plain. The two styles are inconsistent. |
| F19-8 | Confirmed, plus one more drift | The mock `bugQueued` scenario is broken. Home **Retry now** answers "Bugs can be logged only for a step that failed or was blocked.", and the title reads "Log a bug for step " with no number (`bugQueueBits` falls back to `''`). The mock also does not return `correlationIds`, `descriptionNoTestData` or `includeTestData` (see P2-4). |
| F19-9 | **Decided, so it is Fix now** | `jira_bug.rs pick_issue_type` is still Bug > Defect > configured. Per the PO it becomes configured (when the project has that type) > Bug > Defect. The mock already behaves like this. |
| F19-10 | Confirmed | A11y tree: `combobox "Priority (optional)"`, where "None" is selected. |
| F19-11 | Confirmed (Later) | The needs-confirm prompt hides the form. |
| F19-12 | Confirmed (Later) | – |
| F19-13 | **Decided, so it is Fix now** | `summary_prefill(case_id, n, &step.text)` is unchanged. Per the PO, use the first line of the attempt's `actual` (or `reason` for Blocked), and fall back to the step text. |
| F19-14 | Confirmed, re-rated to Fix now with F10-16 | The model has no severity yet (`grep severity crates/testmate-core/src/model.rs` finds nothing). The hook in "Severity hook" is right and ready. Build it in the same batch as F10-16. |
| F19-15 | Confirmed (Later) | – |
| F19-16 | Confirmed (Later) | – |
| F19-17 | Confirmed | `retry_item` sends the stored `DraftSet` with no new check. |

**Counts:** 17 checked. 13 confirmed as rated, 1 confirmed but underrated (F19-1), 3 re-rated by PO decisions (F19-9, F19-13 and F19-14 move to Fix now). None were wrong.

### Idempotency under races (code read of `bug.rs`, `flow.rs`, `run.rs`)

| Race | Result | Why |
| --- | --- | --- |
| Double submit (double click, Enter, Esc while creating) | **Safe** | Probe `double` (create delayed 900 ms): a double click, a forced third click and Enter make **1** `jira_bug_create`. Esc while creating keeps the modal open (`job.running`). Backend: `bug_busy_guard(uuid)` refuses a second concurrent create, and the `resolved` check refuses a create after success. |
| Retry after a lost answer | **Safe** | `deliver`: `postSent` is logged before the POST. `Created::Unknown` leads to 3 label searches, then `needsConfirm`. A second POST happens only with `confirmCreate`. `retry_item` passes `confirm_create=false`, so it only searches. |
| Background queue retry + manual Retry now at once | **Safe from duplicates, wrong message** | Both take `bug_busy_guard(uuid)`. A manual Create that loses the race gets `session::BUSY` = "This run is uploading. Try again when it's done." (wrong words: P2-5). If the background pass created the bug first, the manual Create is refused with "This bug was already created." (red error). The tester's edits in the Retry-now form are then dropped, which is acceptable. |
| App quit **between the POST and `BugLinked`** | **Not safe: orphan bug** | No queue item exists until `deliver` returns `Queued`, or `finish` fails. After a restart the draft is unresolved with `postSent=true`, but nothing lists it: no Home row, no bar chip (`queued_bugs` comes only from the queue), and the report shows no bug. It is found only if the tester happens to open Log bug again on that same step (P2-2). |
| App quit **between `BugLinked` and attach/link** | **Not safe: silent partial** | The step shows "Bug QA-210" and the draft is `resolved`, but no queue item exists. The files and the link to the tested issue are never sent, and nothing says so (P2-2). |
| Created, then attach/link fails (no quit) | **Not safe: offers a duplicate** | `create` queues the item (Queued, or NeedsAction for b.nolink or a too-large file). Home shows **"Bug queued (not created)"** although QA-210 exists. **Retry now** calls `retry_prepare`, then `prepare`. That finds no *unresolved* draft (the `BugLinked` replay set `resolved`), so it makes a **new uuid** with `existing: ["QA-210"]`. The UI asks "This step already has QA-210. Log another?", and **Log another** creates a second bug. The original item stays in the queue. NeedsAction items are never retried in the background (`due()` takes auto-retry states only) (P2-1). |

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | Created-but-files/link-failed: Home says "Bug queued (not created)", and **Retry now** leads to "already has QA-210. Log another?", which creates a duplicate. NeedsAction items (b.nolink, a file too large) have no working action (`bug.rs create` → `queue_bug`; `retry_prepare` → `prepare` with the draft resolved → new uuid) | QA lead, Developer, Eng | H | M | `retry_prepare`: when the item's draft is `resolved`, do not prepare a new bug. Run the finish step (attach + link) for the existing key, as `retry_item` already does for `draft.resolved`, and return `{status:'created', key, reason}`. Home row text by draft state: "Bug QA-210: files or link not sent yet" (resolved) vs "Bug queued (not created)" (unresolved). The queue item carries the key. | Fix now |
| P2-2 | A quit or crash during Create leaves (a) an orphan bug in Jira with no queue row, no bar chip and no report line, or (b) a recorded bug whose files and link are never sent. Recovery depends on the tester reopening Log bug on the same step | QA lead, Auditor, Eng | H | S | In `create`, upsert the Bug queue item (state Queued, reason "Sending…") right after the first `log_draft` and **before** `deliver`. Remove it only after `finish` succeeds. The busy guard already keeps `retry_item` out while the manual create runs. After a restart, the next background pass searches by label (`postSent`) or finishes (`resolved`). Test: kill after the POST, then restart, and expect exactly one bug, linked (★ fails on the old code). | Fix now |
| P2-3 | The summary limit is counted in different units: the UI counts code points (`dom.js textLength`) and the backend counts UTF-16 units (`jira_bug.rs check_summary`). "Coupon fails" + 200 emoji gives no counter in the UI, then after the tick the backend refuses "Summary is too long (413 / 255)." at the bottom of the modal. Focus goes to Create, not Summary (pass2-02) | QA, UI, Tamil/emoji users | M | S | Give the counter a unit: `bugSummary` counts `value.trim().split(/\s+/).join(' ').length` (UTF-16, as Jira does). Show the backend's length error inline under Summary. The mock `within('bugSummary')` must count the same way. | Fix now |
| P2-4 | The F17 change is only half done in the UI. The backend now sends correlation IDs only from ticked API files and can leave the test data out (`describe(..., test_data)`, `includeTestData`). But `ui/bugs.js` ignores `files[].correlationIds`, `descriptionNoTestData` and `includeTestData`, has no test-data switch, and never sends `includeTestData`. Unticking the API file leaves its ID in the preview, although it is not sent (pass2-07). In the reverse case (a reused draft with the file left out, then ticked again) an ID **is sent but never previewed** | Auditor, PO, Eng | M | S | `updatePreview()`: start from `descriptionNoTestData` or `description` per a new "Include test data" checkbox (default `prep.includeTestData`). Rebuild the "Correlation IDs" line from the ticked files' `correlationIds`. Turning test data back on clears the privacy tick (as ticking an item does). Send `includeTestData`. Update the mock to return the 3 fields. | Fix now (with the F17 batch) |
| P2-5 | The wrong busy message on Log bug: `bug_busy_guard` reuses `session::BUSY` "This run is uploading. Try again when it's done." while the *background bug retry* holds it | QA, New tester | L | S | A separate text for bug guards: "This bug is being sent in the background. Try again in a moment." | Fix now |
| P2-6 | "Checking whether the last try already created this bug…": Cancel is disabled and Esc is ignored for the whole check. The real backend makes up to 3 searches 5 s apart, plus request time (pass2-06) | UI, Senior tester | L | S | Allow **Close** while checking ("It keeps checking in the background"). The backend finishes on its own, and the bar and Home pick up the result. | Later |

Checks that found nothing:
- Tamil, Arabic and emoji text renders correctly in the summary and note (`dir=auto`, pass2-01).
- The a11y tree names every control. The dialog is named "Log a bug for step 2".
- Tab order matches the visual order.
- Forced colors and reduced motion are fine (pass2-05).
- The dialog has no key labels, so Mac and Windows are the same.
- At 200 % zoom, Create can be reached by scrolling (pass 1, 47).

### Re-checks

- No F19 item is marked Fixed yet. The code for F19-1, -2, -3, -9 and -13 is unchanged, and probe `cancel` reproduces F19-2.
- **F17 in Log bug (backend):** real. `prepare` and `create` build the description from `api_texts(..., include)`, so correlation IDs come from ticked API files only. `omit_test_data` drops `test_data` and `step_data` and is saved in the draft. Both are covered by `bug_tests.rs` `f17_11_correlation_ids_only_from_ticked_api_files` and `f17_12_test_data_can_be_left_out_of_the_description`. **Test run:** `cargo test -p testmate-desktop jira::bug` could not compile at 12:25 and 12:27. Other fixers were part-way through edits to `core/verify.rs`, `desktop/nm.rs` and `commands/verify.rs` (`NOT_A_RUN`, `ConsoleEntry` fields), and none of those errors are in bug code. Run these 2 tests again once the tree builds. **The UI and mock side is missing (P2-4).**

### Updated top 5

1. **P2-1:** Retry now on a created-but-not-linked bug offers a duplicate, and Home says "not created".
2. **P2-2:** A quit during Create leaves an orphan or half-finished bug with no queue row.
3. **F19-1:** The "created and linked" message is wrong for found, Quick run and partial results (backend and UI).
4. **F19-2:** Cancel or Esc after a Fail moves on (now decided: never move on).
5. **P2-4 + F19-3:** The preview does not match what is sent (correlation IDs of unticked files, no test-data switch, the note shown twice).

### Docs impact (new Fix-now items)

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan |
| --- | --- | --- | --- | --- | --- |
| P2-1 | §9 "Things you may see": "Bug QA-210: files or link not sent yet" with Retry now (sends only the files and link) | AC-S02.N1: a retry of a created bug never creates another | Fixed: Retry now on a bug whose link failed no longer offers a second bug | `jira_retry {bugUuid}` for a resolved draft returns a `jira_bug_create`-shaped result; queue Bug item gains `key` | Case: created + link refused → Retry now → no new form, link sent (★) |
| P2-2 | – | EC-9.16/9.17: a quit during Create is recovered on the next start | Fixed: a bug being created when the app closed is finished on the next start | Bug queue item exists while a create runs (state `queued`, reason "Sending…") | Backend case: kill after the POST → restart → exactly one bug, linked (★) |
| P2-3 | – | K-R3 limits: Summary 255 counted as Jira does (UTF-16) | Fixed: the summary counter now matches Jira's limit for emoji | `limits.bugSummary` unit note | Case: 200 emoji → counter shows over the limit before Create |
| P2-4 | §9 "The privacy check" / Log a bug: "Include test data" switch; IDs only from ticked files | AC-S02.1 already says it (F17) | Added: leave test data out of a bug; preview matches what is sent | `jira_bug_prepare` `files[].correlationIds`, `descriptionNoTestData`, `includeTestData`; `jira_bug_create.includeTestData` | Case: untick API file → ID leaves the preview and the create args |
| P2-5 | – | – | – | – | Case: background retry holds the guard → manual Create shows the bug text |
| F19-9 / F19-13 (decided) | §9 Log a bug: "the issue type from Settings is used; Bug when none is set"; "the summary starts from the actual result" | K-R3 UX 4 / copy table: precedence and prefill rule | Changed: issue type setting wins; summary prefill uses the actual result | – | Cases: project has Bug + setting Task → Task; actual first line in summary (★ both) |

### Final ranked Fix-now list (for the fixers)

| Rank | ID | Fix | Where |
| --- | --- | --- | --- |
| 1 | P2-1 | Retry now on a resolved draft finishes attach and link and never prepares a new bug. Home text by state | `jira/bug.rs` `retry_prepare`, queue item `key`; `ui/app.js` `bugQueueBits` |
| 2 | P2-2 | Queue the Bug item before `deliver`, and unqueue after `finish` succeeds | `jira/bug.rs` `create` |
| 3 | F19-1 | Correct result text: created and linked / created (not linked, Quick run) / found / created but … Backend reason per case, UI shows `r.reason` | `jira/bug.rs` `create`, `jira_bug.rs` `bug_done`; `ui/bugs.js` `create()` |
| 4 | F19-2 | Cancel or Esc never moves on. Only `done` (created, found, queued or linked) follows the advance setting. Blocked stays | `ui/app.js` `panelBug` `onClose(done)` |
| 5 | P2-4 | Wire the F17 fields into the preview and the create args. Add the test-data switch. Update the mock | `ui/bugs.js`, `ui/index.html`, `mock-backend.js` |
| 6 | F19-3 | `prepare` returns the description without the tester's text (`preview("")`) | `jira/bug.rs` `prepare` |
| 7 | F19-9 | Issue type: configured > Bug > Defect | `jira_bug.rs` `pick_issue_type` (+ unit test) |
| 8 | F19-13 | Summary prefill from the first line of the actual result (or reason), else the step text | `jira_bug.rs` `summary_prefill`, `bug.rs prepare` |
| 9 | P2-3 | Count the Summary limit in UTF-16 in the UI and mock. Show the error inline | `ui/dom.js` / `ui/bugs.js`, `mock-backend.js` |
| 10 | F19-4 | Confirm before Remove on a queued bug, and name the step | `ui/app.js` `bugQueueBits` |
| 11 | F19-5 | "Open QA-210 in Jira" on the result | `ui/bugs.js` `finished()` |
| 12 | F19-8 | Mock parity: preview shape, Quick run summary, `bugQueued` scenario on a failed step, F17 fields. Add ★ tests for the items above | `ui-tests/tests/mock-backend.js`, specs |
| 13 | F19-14 | Severity → priority, built with F10-16 | see "Severity hook" |
| 14 | P2-5 | Bug-specific busy text | `jira/bug.rs` / `session.rs` |
| 15 | F19-6, F19-7, F19-10 | One "Set up Jira" note; muted left-out style; "Jira default" | `ui/app.js`, CSS, `ui/bugs.js` |
| 16 | F19-17 | PRD M10 wording (docs only) | `docs/PRD.md` |

### Fix status (Jira fixer)

Jira fixer, 19 Dec 2026. Mock Jira only; real-site checks are listed in the hand-off.

| ID | Status | Where / note |
| --- | --- | --- |
| P2-1 | Fixed | Queue item `key`; `retry_prepare` on a resolved draft runs `finish` and returns a create result (`BugRetry::Finished`); Home "Bug K: files or link not sent yet" + **Finish sending** |
| P2-2 | Fixed | Bug item written (in flight) before any request; recovered as queued at start; label search, never a second POST |
| F19-1 | Fixed | `bug_done(key, tested, found)`, `bug_partial`; result `linked`/`partial`; UI shows `r.reason` |
| F19-2 | Fixed | `panelBug` `onClose(done)`: Cancel never advances |
| P2-4 | Fixed | Test-data switch, correlation IDs follow ticks, `omitTestData`; mock updated |
| F19-3 | Fixed | `preview("")` |
| F19-9 | Fixed | Configured type > Bug > Defect |
| F19-13 | Fixed | Summary from the first line of the actual result (or Blocked reason) |
| P2-3 | Fixed | UTF-16 count in `dom.js` and the mock (backend already counted UTF-16); length error under Summary |
| F19-4 | Fixed | Step named; Remove asks first (inline Keep / Remove) |
| F19-5 | Fixed | **Open K in Jira** on the result |
| F19-8 | Fixed | Mock: summary rule, `step` on bug items, honest results, `omitTestData`, site; ★ specs in `jira-f17-f19.spec.js` |
| F19-14 | Fixed (F10 batch) | Fail severity maps to Jira priority by name (Critical→Highest/Critical, Major→High, Minor→Low, Trivial→Lowest); no match keeps Jira's default and the form says so; "Severity: X" in the description; new bugs only. `field_value` now takes `{id}` select values |
| P2-5 | Fixed | "This bug is being sent in the background. Try again in a moment." |
| F19-6, F19-7, F19-10 | Fixed | One "Set up Jira" note with a button; muted dashed left-out style; "Jira default" |
| F19-17 | Fixed | PRD AC-M10.3 and USER-GUIDE: manual Retry shows the check; the automatic retry sends the ticked set |

# F18 review: Jira upload and offline queue

**Feature:** PRD M9 (AC-M09.1, AC-M09.N1), "Jira integration", D9 (EC-9.01 to EC-9.13, EC-9.19), spec J1/J2 and J-R1/J-R2 in `docs/dev/spec-bar-and-review-edit.md`. This review covers:

- **Connect** in Settings → Jira: token type, a token kept in the OS keychain, and an optional expiry date with a warning 14 days ahead.
- **Upload** after export: the issue key, the permission pre-check, progress, Cancel, and the result with Open in Jira and Copy link.
- **Idempotency**: the `testmate-run:<uuid> vN` comment marker, and files skipped by name and size.
- The **Not uploaded queue** on Home: queued, check again, needs action and reconnect, plus the background retry.
- **429 back-off** with `Retry-After`, and the **401/403/404/413/5xx** outcomes.

The privacy check itself is F17. Log bug is F19.

**Reviewed:** 19 Dec 2026, with the mock UI (`ui-tests/tests/mock-backend.js`) in Chrome through Playwright. I also read the code:

- UI: `ui/jira.js`, `ui/app.js` (`jiraBits`, `homeExtras`, `renderDoneJira`, `tokenExpired`), `ui/settings.js` (Jira tab).
- Backend: `crates/testmate-desktop/src/jira/` (`mod.rs` `push`, `client.rs`, `flow.rs`, `queue.rs`, `commands.rs`, `token.rs`) and `crates/testmate-core/src/jira.rs`.
- Tests: `jira/tests.rs`, `jira/flow_tests.rs` (42 Jira tests pass in 2.9 s).

Only the local mock Jira was used: no real site and no real token. Demo data only. The capture script is in the scratchpad at `review/f18.js` (port 4520).

**Why it matters:** the upload is how a QA lead and the developers see the evidence without asking for files. The tester has to trust two things: that a click on Upload either lands on the issue or waits safely, and that nothing is sent twice. If the queue gets stuck or says the wrong thing, runs silently never reach Jira. Then the audit trail on the issue is incomplete.

## Video

![Connect Jira in Settings (Use Jira, site, email, Classic token, Connect → Token saved, expiry date), then on Done: Upload to Jira, the privacy check, progress, Uploaded to QA-1423](F18/F18-connect-upload.gif)

[Watch the full video (MP4)](F18/F18-connect-upload.mp4) · Error and fix flow: [no network → Not uploaded → Home queue row → network back → Retry now → uploaded (MP4)](F18/F18-offline-queue-retry.mp4) ([GIF](F18/F18-offline-queue-retry.gif))

<video controls width="800" src="F18/F18-connect-upload.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Settings → Jira, nothing set up, light / dark | [01-settings-not-set-up-light](F18/01-settings-not-set-up-light.png), [01-…-dark](F18/01-settings-not-set-up-dark.png) |
| Scoped token chosen (scopes hint), token pasted, before Connect | [02-settings-scoped-token-pasted-light](F18/02-settings-scoped-token-pasted-light.png) |
| After Connect: "✓ Token saved", Test connection appears | [03-settings-connected-light](F18/03-settings-connected-light.png) |
| Test connection with QA-1423: OK | [04-settings-test-ok-light](F18/04-settings-test-ok-light.png) |
| Connect with a refused token (401) | [05-connect-401-light](F18/05-connect-401-light.png) |
| Connect while Jira is unreachable: Save anyway | [06-connect-unreachable-light](F18/06-connect-unreachable-light.png) |
| Test connection: no attach/comment permission | [07-test-no-permission-light](F18/07-test-no-permission-light.png) |
| Token expires in 7 days: Home banner, Settings warning | [08-home-token-expires-soon-light](F18/08-home-token-expires-soon-light.png), [09-settings-token-expires-soon-light](F18/09-settings-token-expires-soon-light.png) |
| Token expired: Done's Upload disabled, no way to Settings | [10-done-token-expired-light](F18/10-done-token-expired-light.png) |
| Quick run without a key: "Which Jira issue?" with a pasted browse URL refused | [11-which-issue-light](F18/11-which-issue-light.png) |
| Progress, light / dark | [12-progress-light](F18/12-progress-light.png), [12-…-dark](F18/12-progress-dark.png) |
| Cancel → "Stop the upload?" | [13-stop-confirm-light](F18/13-stop-confirm-light.png) |
| Stopping after the current file | [14-stopping-light](F18/14-stopping-light.png) |
| Cancelled: "the next try sends the rest" | [15-cancelled-light](F18/15-cancelled-light.png) |
| Home after Cancel: no Not uploaded chip | [16-home-after-cancel-light](F18/16-home-after-cancel-light.png) |
| Uploaded: link, Open in Jira, Copy link | [17-uploaded-light](F18/17-uploaded-light.png) |
| Copy link replaces the result line | [18-copy-link-replaces-result-light](F18/18-copy-link-replaces-result-light.png) |
| Done after upload: button still "Upload to Jira" | [19-done-after-upload-light](F18/19-done-after-upload-light.png) |
| Home: "Uploaded to QA-1423" (plain text) | [20-home-uploaded-light](F18/20-home-uploaded-light.png) |
| Result: offline, 429, 500 | [21-result-offline-light](F18/21-result-offline-light.png), [22-result-429-light](F18/22-result-429-light.png), [23-result-500-light](F18/23-result-500-light.png) |
| Result: 401 (Open Jira settings), 403, 404 | [24-result-401-light](F18/24-result-401-light.png), [25-result-403-light](F18/25-result-403-light.png), [26-result-404-light](F18/26-result-404-light.png) |
| Result: 413, attachments off | [27-result-413-light](F18/27-result-413-light.png), [28-result-attachments-off-light](F18/28-result-attachments-off-light.png) |
| Done after a queued upload: nothing says Not uploaded | [29-done-after-queued-light](F18/29-done-after-queued-light.png) |
| Home queue row: queued (light / dark), check again, needs action, reconnect | [30-home-queued-light](F18/30-home-queued-light.png), [30-…-dark](F18/30-home-queued-dark.png), [31-home-needs-check-light](F18/31-home-needs-check-light.png), [32-home-needs-action-light](F18/32-home-needs-action-light.png), [33-home-reconnect-light](F18/33-home-reconnect-light.png) |
| Keyboard focus on Retry now | [34-home-retry-focus-light](F18/34-home-retry-focus-light.png) |
| Upload and bug both queued on one run | [35-home-run-and-bug-queued-light](F18/35-home-run-and-bug-queued-light.png) |
| Needs action → Change issue key | [36-change-issue-key-light](F18/36-change-issue-key-light.png) |
| Windows, 560 px, long Rust 401 reason | [37-home-reconnect-narrow-windows-light](F18/37-home-reconnect-narrow-windows-light.png) |
| Retry now reopens the privacy check | [38-retry-now-opens-check-light](F18/38-retry-now-opens-check-light.png) |
| After Reconnect → Connect → Back: still "reconnect", no Retry now | [39-home-after-reconnect-still-stuck-light](F18/39-home-after-reconnect-still-stuck-light.png) |

## Persona findings

### Product owner (PM, team lead)
- **Works:**
  - Upload needs no admin install, and each tester uses their own token (01–03).
  - A failure never loses the run. It waits on Home with a reason and a next step (30–33).
  - Retry never duplicates: `push` skips files already on the issue (same name and size) and a comment with the same `testmate-run:<uuid> vN` marker. Rust tests `push_then_retry_creates_no_duplicates` and `a_dropped_upload_resumes_where_it_stopped` cover it.
  - 413 falls back to PDF only, then to JPEG images (`too_large_falls_back_to_pdf_only_then_jpeg_then_queues`).
- **Problems:**
  - **Reconnect is a dead end.** After a 401 or an expired token, the tester fixes the token, but the item stays "reconnect" forever. The backend never moves it back to auto-retry, and the row offers no Retry now (39). The run is never uploaded unless the tester finds Review → Upload to Jira. This breaks AC-M09.N1 ("retries on reconnect") and EC-9.19.
  - A stopped upload is **not queued**, yet the result says "the next try sends the rest" (15). Home shows nothing (16), and half the files sit on Jira with no comment.
  - Done does not reflect the outcome. After an upload the button still says "Upload to Jira" (19). After a queued upload nothing on Done says "Not uploaded" (29).
- **Ideas:**
  - Show the upload state on Done and Home ("Uploaded to QA-1423 ↗", "Waiting to upload to QA-1399").
  - Show a toast when the background retry finishes (owner decision, F18-20).
  - Later: "Retry all" when several runs are queued.

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - Clear modal structure: one row per file with a bar and "✓ Sent" (12, 17).
  - "Keep uploading" is the safe default and gets the focus (13). Esc during an upload only closes the Stop question.
  - Chips use colour plus text ("Not uploaded · needs action"), so colour is not the only cue.
  - Focus rings are visible (34). Dark mode is readable (12-dark, 30-dark).
  - Retry now has a full accessible name ("Retry now: upload Reset the password").
- **Problems:**
  - **Wrong headline for 5xx:** a 500 says "Can't reach Jira. It tries again when the network is back." (23). Jira was reachable.
  - **413 detail repeats the headline without a full stop:** "Too large for this Jira site It waits under Recent runs…" (27). The Rust constant `TOO_LARGE` has no period, so the real app shows the same text.
  - The queue row never names the **target issue** or **when** it was queued: "Not uploaded" with no QA-1399 (30, 31, 33). `since` is sent by the backend but not shown.
  - "Copy link" replaces the success line with "Link copied." (18).
  - Token expired on Done: the button is disabled and the hint points to Settings, but there is no button to go there (10). The Home banner has one (08).
  - The quiet "Remove" button reads as disabled in both themes (30, 35), though its contrast passes (#5b6070 on white, about 6.3:1).
  - "✓ Token saved" doesn't say for which account or token type (03). The expiry date is typed in the locale format (dd/mm/yyyy) but the warning shows ISO "2026-12-26" (08, 09).
  - Progress says only "Uploading…": no "file 1 of 2" and no bytes (12).
- **Ideas:**
  - "Not uploaded to QA-1399 · since 17 Dec, 09:40".
  - Show "Link copied" as a toast.
  - Add a "Jira settings" button beside the expired-token hint.
  - Use one date style everywhere.

### Engineer (frontend, backend, performance, security)
- **Works:**
  - **Security:**
    - The token is only in the keychain (`keyring`), never in settings or answers.
    - Redirects are off, so the token is never sent to a redirected host.
    - Requests are https-only.
    - Hosts that resolve to private, loopback or link-local addresses are refused, and the client is pinned to the checked addresses.
    - The test base URL exists only in debug builds.
  - **Order:**
    - Files first, then the comment.
    - `JiraUploaded` is logged after the push. A failed log write is reported, never queued (E10).
    - The busy guard blocks edits during an upload.
  - **429:** `retry_wait` honours `Retry-After` plus 0–1 s jitter, with at most 3 tries. A wait over 60 s queues the item instead.
  - **Queue file:** written atomically. A damaged file is kept as a timestamped `.bak`.
- **Problems:**
  - **No path from Reconnect back to Queued.** `Queue::due()` returns only `Queued`. `jira_connect`, `jira_token_save` and settings changes never touch queue items. The UI `jiraBits` shows only Reconnect and Remove for that state.
  - **Home is stale.**
    - Back from Settings makes **0 invokes** (metrics), so Home never re-reads `jira_queue` or `app_state`.
    - `start_retry_loop` ignores the result of `retry_queue` and emits no event, so a background success is invisible until the tester navigates.
    - Home has no timer (0 invokes in 3 s idle).
  - **Background retry is a flat 60 s loop.**
    - No backoff and no per-item next-try time.
    - The `Retry-After` of a queued 429 is not kept, so a 120 s `Retry-After` is retried after 60 s.
    - 5xx items retry every minute forever, with no attempt count or last-try time.
    - `Retry-After` in HTTP-date form is not parsed, so it falls back to 2^n s.
  - **One cancel flag for everything.** `svc.cancel` is shared:
    - `retry_queue` sets it to false before each item, which can wipe a tester's Stop during an interactive upload.
    - A tester's Stop can also cancel a background job instead.
  - **Cancel is slow.** It is checked only between requests. An in-flight attachment runs until done, with a timeout of 300 s, and the 429 sleep (up to about 61 s) can't be interrupted. "Stopping after the current file…" (14) can take minutes.
  - **No byte progress.** `push` emits (0, len) and then (len, len), so a large zip shows "0%" for its whole upload.
  - **401 on an attachment is read as "too large".** This handles the JRACLOUD-75756 quirk. But when a token is revoked mid-upload, the size fallback runs: it writes a new JPEG report version, then queues "Too large" as needs action instead of reconnect.
  - **Memory:**
    - `local_files` reads every file into RAM.
    - `images_zip` builds the zip in a `Vec`.
    - `attach` copies the bytes again (`to_vec`) on each try.
    - A 300 MB images set peaks above about 600 MB.
  - **Mock drift:** the mock's queue reasons, its site error ("use https://<your-site>…") and its 5xx wording differ from Rust. Shots 30–33 and 37 use the Rust wording through an invoke wrapper.
- **Performance (mock):**
  - Upload click to result: 14.7–15.4 ms (5 samples), with 2 Jira invokes (`jira_prepare`, `jira_upload`).
  - Home boot makes 1 `jira_queue` call. Connect takes 23 ms.
  - A double click on Upload sends 1 `jira_upload`.
  - Real network time dominates. The backend reuses one pinned client and connection for prepare and upload.

### QA (functional, exploratory, basics checklist)
- **Works:**
  - Every documented error code ends in the right state and the right button (21–28). For example, 401 shows "Open Jira settings" and reconnect; 403, 404, 413 and attachments off show needs action with Change issue key (36).
  - Retry now always reopens the privacy check (38).
  - Double click is guarded, and Esc is safe during an upload.
  - Focus returns to the opener (Done → `#done-jira`).
  - A queued bug and a queued upload on one run show apart (35).
- **Basics checklist:**
  - **Every state has a way out:** fails for reconnect (39).
  - **No silent data loss:** a stopped partial upload is not tracked (16).
  - **One message per meaning:** 5xx reads as "can't reach" (23).
  - **Screens show fresh data:** fails after Settings and after a background retry.
- **Test gaps:**
  - No test for "reconnect → Connect → item retries".
  - No test that a queued 429 waits its `Retry-After`.
  - No test of Stop during a background pass (cancel race).
  - No UI test that Home refreshes after Back from Settings.
  - The 413 and 500 result copy is untested.
  - A pasted browse URL in "Which Jira issue?" becomes "HTTPS://DEMO.ATLASSIAN.NET/BROWSE/QA-1423" with a format error (11). The same issue is in Run setup (F05 pass 2).
- **Exploratory:**
  - The guide says "Uploading again adds the new report version and a new comment". Uploading the **same** version again correctly adds nothing (idempotent), but Done still offers it as if it would (19).

### Real users
- **New tester, day one:**
  - Connect is clear (02, 03).
  - They don't know where to find the expiry date, and nothing asks for it at Connect.
  - "Can't reach Jira" on a 500 makes them check their Wi-Fi.
- **Senior tester:**
  - Uploads a 120 MB images zip and sees "0%" for minutes.
  - Clicks Stop, waits, then reads "the next try sends the rest", but no next try ever happens (15, 16).
- **QA lead:**
  - Fixed a teammate's expired token. The runs still say "reconnect" a day later (39), so they don't reach the issue.
  - Wants the target issue key on each queued row (30).
- **IT admin:**
  - Likes the keychain storage, the https-only rule, the private-address block and no redirects.
  - Will ask about proxy and TLS inspection (EC-9.13, owner check below).
- **Developer reading the issue:** sees one attachment per file and one comment per report version, even after retries. That works.
- **Auditor:**
  - The comment carries the manifest SHA-256 and the run marker. Older attachments are never deleted.
  - A stopped upload can leave report files on the issue with no comment (15), which looks like an incomplete record.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F18-1 | Reconnect is a dead end: after the token is fixed, items stay "reconnect" forever (`due()` = Queued only, nothing resets them) and the row has no Retry now (33, 39). | PO, QA lead, QA, Eng | H | S | On a successful `jira_connect` / `jira_token_save`, or a change of site or email, move Reconnect items (runs and bugs) to Queued and save. Show **Retry now** on reconnect rows too, beside Reconnect. Add a Rust test: 401 → reconnect → connect → due. | Fix now |
| F18-2 | Home is stale: Back from Settings makes 0 invokes, and the background retry emits no event, so "Not uploaded" stays after the run was sent. | Eng, QA, QA lead | H | S | Emit `jira-queue-changed` after every queue change (`retry_queue`, `upload`, `jira_queue_remove`, the F18-1 reset). Home listens and re-reads `app_state` + `jira_queue`. Call `homeExtras()` on Settings → Back. | Fix now |
| F18-3 | The Cancel result says "the next try sends the rest", but a cancelled upload is not queued (15, 16). | UX writer, senior tester | M | S | Truthful copy: "Upload stopped. 1 of 2 files is on QA-1423; no comment was added. Upload again to send the rest." (or "Nothing was sent."). Count the files from the progress rows. | Fix now |
| F18-4 | A stopped partial upload is not tracked anywhere: half the files are on Jira with no comment. | PO, auditor | M | S | Recommended: keep it on Home as "Not uploaded · stopped" (no auto-retry) with Retry now and Remove. The alternative is to leave it untracked, as now. | Owner decision |
| F18-5 | Wrong or garbled result copy: a 5xx shows "Can't reach Jira… network" (23). The 413 detail reads "Too large for this Jira site It waits…" (27, Rust `TOO_LARGE` has no period), and it repeats the headline. | UX writer, new tester | M | S | Add `Failure::Server` (or a `server` reasonCode for 5xx) → "Jira had a problem. It tries again by itself." Give `TOO_LARGE` a full stop. In `showResult`, drop a detail equal to the headline (ignoring the final period) and join sentences with ". ". Copy the Rust strings into the mock. | Fix now |
| F18-6 | The queue row doesn't show the target issue or the time (30–33). | UI, QA lead | M | S | Chip line: "Not uploaded to QA-1399 · since 17 Dec, 09:40" (`QueueView.since` already exists). | Fix now |
| F18-7 | The background retry is a flat 60 s loop: no backoff, a long `Retry-After` is not kept, 5xx retries forever, and the HTTP-date `Retry-After` is not parsed. | Eng | M | M | Per item: `nextTryMs`, `attempts`, `lastTryMs`. Exponential backoff (1, 2, 4… capped at 30 min) plus jitter. Store the `Retry-After` (seconds or HTTP-date) as `nextTryMs`. Retry now ignores `nextTryMs`. Unit-test it in core. | Fix now |
| F18-8 | Done doesn't show the outcome: after an upload the button still says "Upload to Jira" (19), and after a queued upload nothing says Not uploaded (29). | PO, new tester | M | S | Uploaded: the sub line "Uploaded to QA-1423" with **Open in Jira**, and the button becomes "Upload again" (secondary). Queued: a warn note "Not uploaded: <reason>. It waits on Home." | Fix now |
| F18-9 | Token expired on Done or Review: the button is disabled with a hint, but there is no way to Settings (10). | UI, new tester | M | S | Add a **Jira settings** button next to `#done-jira-off` / `#review-jira-off`, as on the Home banner. | Fix now |
| F18-10 | Copy link overwrites the result line (18). | UI | L | S | Put "Link copied." in its own `role=status` line (or a toast), and keep "✓ The report and one comment are on QA-1423." | Fix now |
| F18-11 | A pasted Jira browse URL in "Which Jira issue?" (and Change issue key) is uppercased and refused (11). | New tester, senior tester | M | S | In `normKey`, take the key from `…/browse/KEY-1`, `?selectedIssue=KEY-1` or any single `[A-Z][A-Z0-9_]+-\d+` match. Share the rule with Run setup (F05). | Fix now |
| F18-12 | Progress jumps 0% → ✓ Sent per file, with no "file k of n". 429 waits are silent. Cancel can't interrupt an in-flight file (300 s) or the back-off sleep (14). | Senior tester, Eng | M | M | Stream the multipart body with byte progress (about every 250 ms). Emit `jira-progress {waiting: s}` during a back-off ("Jira is busy. Trying again in 12 s"). `tokio::select!` the sleep and the send against a cancel `Notify`. Show "File 1 of 2". | Fix now |
| F18-13 | One `cancel` flag is shared by the interactive upload and the background retry: the background pass resets it (losing the tester's Stop), or a Stop cancels the background job. | Eng | M | S | Give each job its own cancel token (keyed by run ID). `jira_cancel` cancels only the interactive job. | Fix now |
| F18-14 | Files and the images zip are held in RAM, and `attach` copies them again on each try. | Eng (perf) | M | M | Stream from disk (a `tokio::fs::File` body). Build the zip to a temp file next to the report. | Later |
| F18-15 | A 401 on an attachment POST always means "too large" (JRACLOUD-75756). A token revoked mid-upload writes a JPEG report version and queues "Too large" as needs action. | Eng, auditor | M | S | After an attach 401, call `/myself` once. If that also fails, return `Auth` (reconnect) and skip the size fallback. | Fix now |
| F18-16 | "✓ Token saved" doesn't name the account or type. The expiry is not asked at Connect. The date shows as dd/mm/yyyy in the field but ISO in the warning (03, 08, 09). | UX writer, new tester | L | S | "✓ Token saved for demo.tester@example.test (Classic token)". After Connect, move focus to the expiry field with a hint ("Atlassian shows it next to the token"). Use the app's date style in warnings. | Later |
| F18-17 | The queue's Remove looks disabled (quiet style) and has no Undo. Removing drops the approved file set. | UI | L | S | Normal small button, plus an Undo toast for 5 s. | Later |
| F18-18 | Mock drift: queue reasons, the site error and the 5xx wording differ from Rust, so a UI test can pass against copy the real app never shows. | QA | L | S | Copy the Rust strings into `mock-backend.js` (QUEUE_REASON, the jira_upload fail table, the site check). | Later |
| F18-19 | Several queued runs need one Retry now each. | QA lead | L | M | "Retry all (3)" on the Recent runs header, with one privacy check per run. | Later |
| F18-20 | Nobody learns that the background retry sent a run. | PO, QA lead | M | S | Recommended: an in-app toast "Uploaded Reset the password to QA-1399" when the window is visible, and the row turns to "Uploaded to QA-1399". No OS notification. Builds on F18-2. | Owner decision |

## Owner hands-on checks (real Jira; not possible with the mock)

Run these on a real Jira Cloud test site with a throwaway token:

1. **Connect:** Connect with a classic token and with a scoped token, through the `api.atlassian.com` gateway and the fetched cloudId. Check that the scoped token needs exactly read:jira-user, read:jira-work and write:jira-work.
2. **Keychain:**
   - macOS: the first keychain access prompt, and "Always allow".
   - Windows: the token shows in Credential Manager under the Testmate service.
3. **Multipart attach:** field `file` and `X-Atlassian-Token: no-check`. The file names look right on the issue, including non-ASCII names.
4. **Comment:** the ADF comment renders (counts, tester, environment, manifest SHA-256, the `testmate-run:<uuid> v1` marker). The marker is found again on the second page of comments.
5. **Idempotency on a real site:**
   - Pull the network cable mid-upload, reconnect, and retry. Exactly one attachment per file and one comment (AC-M09.1).
   - Upload the same version twice: nothing new is added.
6. **Errors:**
   - **413:** upload over the site limit; also check the 401-as-too-large quirk (JRACLOUD-75756). Then check the PDF-only and JPEG fallbacks.
   - **429:** check the real `Retry-After` format from Atlassian (seconds or HTTP-date).
   - **403:** on an issue where you lack attach or comment permission.
   - **404:** a deleted or moved issue.
   - **Attachments off:** with attachments turned off in the admin settings.
7. **Network:** a corporate proxy or PAC file, and TLS inspection with a company root certificate in the OS store (EC-9.13).
8. **Queue after a restart:** quit with a queued item and reopen. The item is still there and is sent by the background retry within about 1 minute of the network coming back.
9. **Token expiry:** an expired or revoked token. Check the reconnect state, then F18-1 once it is fixed.
10. **Unverified API shapes:** the facts in the `jira-api-unverified` note (createmeta array names, `search/jql`, link direction). These are shared with F19.

## Metrics

| Metric | Value |
| --- | --- |
| Screenshots | 42 (39 states; light and dark where the theme shows; one Windows) |
| Videos | 2: F18-connect-upload (18.6 s), F18-offline-queue-retry (18.6 s) |
| Upload click → result shown (mock, 5 samples) | 14.7, 14.8, 15.3, 14.7, 15.4 ms |
| Invokes for one upload from Done | `jira_prepare` 1, `jira_upload` 1 |
| Home boot | `app_state` 1, `settings_get` 1, `jira_queue` 1 |
| Back from Settings to Home | 0 invokes (no queue refresh) |
| Home idle, 3 s | 0 invokes (no polling, no event) |
| Background retry interval (Rust) | fixed 60 s (`RETRY_EVERY`), no backoff |
| 429 policy (core) | `Retry-After` s + 0–1 s jitter; 3 tries; > 60 s → queue |
| Request timeouts (Rust) | connect 15 s, whole request 300 s |
| Connect (mock) | 23 ms |
| Double click on Upload | 1 `jira_upload` |
| Focus | Stop question → Keep uploading; result → Done; after close → `#done-jira` |
| Pasted browse URL in key prompt | "HTTPS://DEMO.ATLASSIAN.NET/BROWSE/QA-1423" + format error |
| Rust Jira tests | 42 pass in 2.94 s (`cargo test -p testmate-desktop jira::`) |
| Media sizes | F18-connect-upload.mp4 217 KB, .gif 1.32 MB; F18-offline-queue-retry.mp4 256 KB, .gif 1.79 MB |

## Docs impact (for the fixers)

| Fix-now item | Docs to change when it is fixed |
| --- | --- |
| F18-1 Reconnect → retry | **USER-GUIDE** §9 "The Not uploaded queue": the reconnect row's "What you can do" becomes **Reconnect**, **Retry now**, **Remove**. Add "After you connect again, Testmate sends it by itself." **PRD** AC-M09.N1 and EC-9.19: "items return to the queue after Connect". **CHANGELOG** Unreleased (fix). **test-plan** Section J: a new row (401 → Connect → retried). **ipc-contract**: note that `jira_connect` / `jira_token_save` re-queue reconnect items. |
| F18-2 Home refresh + event | **ipc-contract**: the new event `jira-queue-changed` (payload, when it fires). **USER-GUIDE** §9 queue: "The row updates by itself when the upload finishes." **CHANGELOG**. **test-plan** Section J: Home refresh after Settings Back and after the event. |
| F18-3 Cancel copy | **USER-GUIDE** §9 "Upload a run", the Cancel paragraph: the new result text. **CHANGELOG**. **test-plan**: the cancel row's expected text. |
| F18-5 Result copy (5xx, 413) | **USER-GUIDE** §9 "Jira error messages": add a 5xx row ("Jira had a problem. It tries again by itself.") and fix the 413 text. **ipc-contract**: the new `reasonCode` `server`, if added. **CHANGELOG**. **test-plan**: the 500 and 413 result rows. **PRD** EC-9.06 wording if the code changes. |
| F18-6 Issue key + since on the row | **USER-GUIDE** §9 queue table, Label column ("Not uploaded to QA-1399 · since …"). Re-take any guide image that shows a queue row. **CHANGELOG**. **test-plan**. |
| F18-7 Backoff + Retry-After | **PRD** "Failure handling" and EC-9.06/9.11: backoff schedule and the stored `Retry-After`. **USER-GUIDE** §9 queue: "Testmate tries again by itself, less often the longer Jira is down." **ipc-contract**: optional `nextTry` / `attempts` in `QueueView` if shown. **CHANGELOG**. **test-plan**: a core unit-test row. |
| F18-8 Done shows the outcome | **USER-GUIDE** §7 Done table and §9 "Upload a run" step 6. Re-take `guide/images/done.png` if it changes. **PRD** SCR-06 Done. **CHANGELOG**. **test-plan**. |
| F18-9 Jira settings button on expired token | **USER-GUIDE** §9 Jira error messages, last line ("…with **Jira settings**"). **CHANGELOG**. **test-plan**. |
| F18-10 Copy link keeps the result | **CHANGELOG** only (the guide text stays true). **test-plan**: the Copy link row. |
| F18-11 Key from a pasted URL | **USER-GUIDE** §9 "Upload a run" step 3 and §3 Run setup: "You can paste the issue link." **PRD** EC-3.x (the Jira key field) and EC-9.04. **CHANGELOG**. **test-plan**: a key-normalising row (shared with F05). |
| F18-12 Byte progress, wait, faster Cancel | **ipc-contract**: `jira-progress` gains `waiting` (seconds). **USER-GUIDE** §9 "Upload a run" step 6 and the Cancel paragraph ("stops within a few seconds"). **CHANGELOG**. **test-plan**. |
| F18-13 Per-job cancel | **CHANGELOG** (fix). **test-plan**: a Rust row for Stop during a background pass. |
| F18-15 401 on attach re-checks sign-in | **PRD** "Failure handling" / spec J-R2 item 5 note in `docs/dev/spec-bar-and-review-edit.md`. **CHANGELOG**. **test-plan**: a Rust row (revoked token mid-upload → reconnect, no new report version). |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass. I read the PRD M9 and D9 rows, the code in `crates/testmate-desktop/src/jira/` (`flow.rs`, `queue.rs`, `commands.rs`, `client.rs`, `mod.rs`) and `crates/testmate-core/src/jira.rs`, and I formed my own view before reading pass 1. Mock UI on port 4529 (script `review/p2f18.js` and `review/p2f18b.js` in the scratchpad). Mock Jira only: no real site and no real token.

I proved the backend races with 6 scratch tests in a copy of the workspace. They are saved as `review/p2f18/qa_p2f18_tests.rs` in the scratchpad, ready to append to `jira/flow_tests.rs`. All 6 pass on today's code, so each one shows a bug. A fixed build should turn each assertion around.

**A fix is in progress.** `QueueState::Stopped` (never auto-retried) is already in core (`testmate-core/src/jira.rs:296`), and `Failure::Cancelled` now maps to it. `flow.rs` doesn't queue a stopped interactive upload yet. Nothing on the Rust or UI side is marked Fixed, so I re-checked nothing as fixed.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F18-1 Reconnect dead end | Confirmed | `Queue::due()` returns `Queued` only (`testmate-desktop/src/jira/queue.rs:180`). The reconnect row has no Retry now (`ui/app.js:342`). A token-expiry date passing on the local clock leads here too (`creds_with` → `Auth` → `Reconnect`). |
| F18-2 Home stale, no event | Confirmed | `start_retry_loop` drops the `retry_queue` result and emits nothing (`testmate-desktop/src/jira/commands.rs:416`). |
| F18-3 Cancel copy promises a next try | Confirmed | `ui/jira.js:266`. With the PO decision, the copy should point to the Stopped row on Home. |
| F18-4 Stopped upload not tracked | Confirmed, now decided by the PO → **Fix now** | `upload()` returns `cancelled` without a queue item. See P2-1 for two traps in the fix. |
| F18-5 5xx says "Can't reach", 413 has no full stop | Confirmed, **Underrated** | `Failure::from_status` maps every code other than 401/403/404/413/429 to `Network` (`testmate-core/src/jira.rs:265`), not only 5xx. See P2-5. `TOO_LARGE` has no period (`testmate-core/src/jira.rs:25`). |
| F18-6 Row lacks the issue key and the time | Confirmed | `jiraBits` never reads `q.since` or `q.issueKey` for the label. |
| F18-7 Flat 60 s loop, no backoff | Confirmed, **Overrated** (M → L, **Later**) | One request a minute per queued item is negligible load. Honouring a stored `Retry-After` is the only useful part. P2-5 removes the "forever" case for permanent errors. |
| F18-8 Done doesn't show the outcome | Confirmed, with a nuance | On success Done's sub line does change ("Saved on this computer and uploaded to …", `ui/app.js:1526`). The button label and the queued case are as pass 1 says. |
| F18-9 No Settings button on expired token | Confirmed | `#done-jira-off` is plain text (`ui/index.html:668`). |
| F18-10 Copy link overwrites the result | Confirmed | `ui/jira.js:352`. |
| F18-11 Pasted browse URL refused | Confirmed | Capture 11. Same root cause as F05 pass 2. |
| F18-12 0% → ✓, slow Cancel | Confirmed | `push` emits only `(0,len)` and `(len,len)` (`testmate-desktop/src/jira/mod.rs`). |
| F18-13 Shared cancel flag | Confirmed (scratch test `p2_stop_flag_is_cleared_by_the_background_pass`), **Underrated** | A background pass resets the tester's Stop. Worse with the new `Stopped` state: a tester's Stop on run A also cancels background job B, and `retry_queue` now parks B as **Stopped** (`flow.rs:1181`, `Cancelled → Stopped`), though nobody stopped B. |
| F18-14 Files in RAM | Confirmed, Later | — |
| F18-15 Attach 401 read as too large | Confirmed (scratch test `p2_revoked_token_mid_upload_reads_as_too_large`: `reason_code: TooLarge`, run now v2), **Underrated** (M → H) | The background retry does the same unattended. It writes a JPEG report version that the tester never saw, and that new version then strands the item (P2-3). |
| F18-16 Token saved copy, dates | Confirmed, Later | — |
| F18-17 Remove looks disabled, no Undo | Confirmed | Also, Remove during a running background pass doesn't stop that send (P2-2). |
| F18-18 Mock drift | Confirmed | Mock `jira_upload` still has no `sent`/`fallback` shapes for every path. |
| F18-19 Retry all | Confirmed, Later | — |
| F18-20 Toast after a background send | Decided by the PO (in-app toast, no OS notification) → **Fix now** | `retry_queue` returns only a count. The toast needs each sent run's title and key. |

**Counts:** 20 checked. 20 confirmed, 0 wrong. Re-rated: 4 underrated (F18-5, F18-13, F18-15, F18-17) and 1 overrated (F18-7 → Later). Two owner decisions are now made (F18-4, F18-20 → Fix now).

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **Traps in the "Stopped" fix (F18-4).** (a) Quit or crash mid-upload leaves no trace. `upload()` writes the queue only after `run_job` returns (`flow.rs:1067`), so files sit on the issue with no comment, and Home shows nothing. That is the same state as a Stop, but untracked. (b) The new `Cancelled → Stopped` mapping also hits background jobs that a shared-flag Stop cancelled (F18-13). | PO, auditor, Eng | H | S | Write ahead: before `run_job`, upsert the item with state `uploading` (and the confirmed set). On success remove it. At start (`JiraService::new`), turn any `uploading` item into `stopped`. Fix F18-13 in the same change (per-job cancel), so only the job the tester stopped becomes Stopped. Rust test: drop the future mid-push → reload → item is `stopped`. | Fix now |
| P2-2 | **The background pass races the tester.** (a) It sends a queued item while the tester has its **Retry now** privacy check open. The tester may be unticking more images, and those images are already on Jira (scratch test `p2_background_sends_while_retry_check_is_open`: `retry_queue` = 1 with the check open). (b) It works from a snapshot (`let due = ctx.svc.queue().due()`, `flow.rs:1144`). An item the tester **Removed** or re-keyed (Change issue key) during the pass is still sent with the old key and set. | PO, auditor, QA lead | H | S | In `retry_queue`, after taking the busy guard, re-read the item from the queue and use its current key and files. Skip it when it is gone or not `Queued`. Skip runs that have an open prepared check (`svc.prepared` holds the run ID), or make `retry_prepare` take the item out of `Queued` until the check closes. Rust tests for both. | Fix now |
| P2-3 | **A background re-export strands the item.** When the left-out set differs from the latest manifest, `run_job` re-exports (`flow.rs:945`), which bumps `report_version`. If the push then fails (network, 5xx, 429), `retry_queue` updates only the reason and state, never `report_version`. The next pass sees run v2 ≠ item v1, so the item drops to **needsCheck** and is never sent by itself. The common path: offline at upload (preflight fails before the export), then a flaky network at retry. Scratch test `p2_background_reexport_then_failure_strands_the_item`: "run v2 item v1", next pass sent 0, state NeedsCheck. | PO, QA lead, Eng | H | S | On a failed job, set the item's `report_version` to the run's version when the job's own re-export made it (the job knows: compare before and after). Or key `current_state` on "changed since the confirmed check" rather than the raw version. Rust test as above. | Fix now |
| P2-4 | **A partly damaged queue is recovered only in memory.** `Queue::load` renames the file to `.bak` (`queue.rs:132`), but `JiraService::new` never saves the readable items. A quit before any queue change loses them, and the next start shows no notice (scratch test `p2_partial_queue_recovery_is_not_saved`: "items 0, lost-notice None"). Related: an older build reading a newer file (new `stopped` / `otherSite` states) counts those items as lost and renames the whole file. | Eng, QA lead | M | S | Save the queue right after a recovery that made a `.bak`. Later: accept unknown states as `needsAction` instead of dropping the item. | Fix now (save); Later (unknown states) |
| P2-5 | **Permanent HTTP errors retry forever as "Can't reach Jira".** `from_status` maps 400/405/409/415/422 (for example a rejected comment body or file name) to `Network`, so the item stays `Queued`. It is re-sent every minute forever, and the copy blames the tester's Wi-Fi. | Eng, new tester | M | S | `from_status`: 5xx → a new `Server` code (Queued, "Jira had a problem (503). It tries again by itself."). Any other 4xx → `NeedsAction` with "Jira answered 400: <first line of the body>". Do it together with F18-5. Core unit test per code. | Fix now |
| P2-6 | **Double click or held Enter starts 2–3 checks.** Retry now (`ui/app.js:347`, not wrapped in `act()`), Done "Upload to Jira" and Review "Export and upload" all call `startUpload`, which has no in-flight guard (`ui/jira.js:66`). Mock: double click on Retry now = 2 `jira_retry`; Enter ×3 = 3; double click on Done = 2 `jira_prepare`. In Rust each call does the preflight round trips and leaves a `prepared` entry behind. Two "Export and upload" prepares can each export, writing two report versions, because `prepare`'s export takes no busy guard. | QA, Eng | M | S | `startUpload`: return when a `job` is open, and wrap the three buttons in `act()`. Backend: `prepare(export: true)` takes `busy_guard` for the export. UI test: double click → 1 invoke. | Fix now |
| P2-7 | **After a size fallback, every file row says "✓ Sent".** `showResult` marks all rows sent (`ui/jira.js:281`), even when only the PDF went (`fallback: "pdfOnly"`, `sent: [pdf]`). The Word row shows ✓ Sent, and so would the images zip (pass2-03). | Auditor, senior tester | M | S | Mark only the rows named in `r.sent`. Show the others as "Not sent: too large for this site". Do it in the F17-5 result change. | Fix now |
| P2-8 | **Settings drift between the check and the background send.** The background job recomputes the file rows with the settings of that moment. If **Attach API files** is turned on after queueing, an API row the tester confirmed as "inside the report only" is attached as the raw file. | Eng-security | L | S | Store each confirmed row's `sentAs` in the queue item, and send nothing beyond it. If the settings now differ, set the item to needsCheck. | Later |
| P2-9 | A background re-export (`run_job` → `export_run`) holds the engine lock for the whole export, so the UI's commands stall for that time with nothing on screen. | Eng (perf) | L | M | Export outside the lock, as the interactive export does, or skip the re-export in the background and set the item to needsCheck. | Later |

**Checked and found fine:**
- **Clock changes:** the retry loop sleeps on tokio's monotonic clock. `sinceMs` is display only. `.bak` names stay unique when the clock goes back.
- **Two retry loops:** only one is started (`main.rs:178`). An interactive upload and the background retry are kept apart per run by `busy_guard` (E14 test).
- **Exploratory UI:** queue rows with Tamil, Arabic (RTL) and emoji titles render correctly (pass2-01). `dir=auto` gives the Arabic title RTL, and the accessible names carry the full title.
- **200% zoom:** no horizontal overflow at 460 px (pass2-02).

### Screenshots (pass 2)

| State | File |
| --- | --- |
| Queue rows with Tamil, Arabic RTL and emoji titles and Rust 401 wording | [pass2-01-queue-tamil-arabic-emoji-light](F18/pass2-01-queue-tamil-arabic-emoji-light.png) |
| The same rows at 200% zoom (460 × 360) | [pass2-02-queue-zoom200-light](F18/pass2-02-queue-zoom200-light.png) |
| PDF-only fallback: the Word row still says ✓ Sent | [pass2-03-fallback-all-rows-sent-light](F18/pass2-03-fallback-all-rows-sent-light.png) |

### Updated top 5

1. **F18-1** Reconnect dead end (H).
2. **P2-2** The background pass sends behind an open privacy check, or after Remove (H, privacy).
3. **F18-4 + P2-1 + F18-3:** Stopped is tracked, including quit or crash mid-upload, and the result copy is truthful (H).
4. **P2-3** A background re-export strands the item in needsCheck (H).
5. **F18-15** A revoked token reads as "too large" and writes a JPEG version unattended (H).

### Final ranked Fix-now list (for the fixers)

1. F18-1: reconnect → Queued after Connect, and Retry now on reconnect rows.
2. P2-2: re-read the item under the guard, and skip runs with an open check.
3. F18-4 + P2-1 + F18-3: write-ahead `uploading` → `stopped` at start, and truthful Stop copy.
4. F18-13: per-job cancel token (a prerequisite for P2-1b).
5. P2-3: update the item's `report_version` after the job's own re-export.
6. F18-15: on an attach 401, call `/myself`. If that fails, return Auth and skip the fallback.
7. F18-2 + F18-20: `jira-queue-changed` event, Home refresh, and the in-app toast "Uploaded <title> to <key>".
8. P2-4: save the queue after a recovery.
9. F18-5 + P2-5: a `Server` code for 5xx, other 4xx → needsAction, and a full stop on `TOO_LARGE`.
10. P2-6: guard `startUpload` and the three buttons; busy guard on `prepare(export)`.
11. P2-7 (with F17-5): mark rows from `sent`.
12. F18-8: show the outcome on Done.
13. F18-6: issue key and time on the queue row.
14. F18-9: Jira settings button beside the expired-token hint.
15. F18-12: byte progress, back-off wait text, and a Cancel that interrupts.
16. F18-11: take the key from a pasted URL (shared with F05).
17. F18-10: Copy link keeps the result line.

Later: F18-7, F18-14, F18-16 to F18-19, P2-4 (unknown states), P2-8, P2-9.

### Docs impact (new Fix-now items)

| Item | Docs to change when fixed |
| --- | --- |
| P2-1 Write-ahead / stopped after a quit | **USER-GUIDE** §9 queue table: "Not uploaded · stopped" also appears after the app was closed mid-upload. **PRD** EC-9.x (interrupted upload) and AC-M09.N1. **ipc-contract** `QueueView.state` gains `stopped` (and the internal `uploading` is never shown). **CHANGELOG**. **test-plan** Section J: a "quit mid-upload → stopped" row. |
| P2-2 Background vs open check / Remove | **PRD** Jira "Failure handling": "the background retry never sends a run whose check is open, or one removed from the queue". **CHANGELOG** (fix). **test-plan**: 2 Rust rows. |
| P2-3 Stranded after re-export | **CHANGELOG** (fix). **test-plan**: a Rust row (offline → re-export on retry → 503 → next pass sends). |
| P2-4 Save the recovered queue | **CHANGELOG** (fix). **test-plan** E5 row: "the recovered items survive a restart". |
| P2-5 4xx/5xx mapping | **USER-GUIDE** §9 "Jira error messages": a 5xx row and an "other Jira answer (4xx)" row. **ipc-contract** `reasonCode` gains `server`. **PRD** EC-9.06. **CHANGELOG**. **test-plan**: core unit rows. |
| P2-6 One check per click | **CHANGELOG** (fix). **test-plan**: a UI row (double click on Retry now / Upload / Export and upload → 1 invoke). |
| P2-7 Rows follow `sent` | **USER-GUIDE** §9 "Upload a run" step 6 (rows not sent say why). **CHANGELOG**. **test-plan**: a fallback result row. |

### Fix status (Jira fixer)

Jira fixer, 19 Dec 2026. Mock Jira only; real-site checks are listed in the hand-off.

| ID | Status | Where / note |
| --- | --- | --- |
| F18-1 | Fixed | `JiraService::requeue_reconnect` on Connect and token save, event; reconnect rows have Retry now |
| P2-2 | Fixed | `retry_queue_items` re-reads under the busy guard, skips open checks (`jira_check_close`, 15 min cap), removed or changed items |
| F18-4 + P2-1 + F18-3 | Fixed | Write-ahead `in_flight` item; `stopped` state (never auto); `recover_in_flight` at start; truthful Stop texts |
| F18-13 | Fixed | `jira::Cancel` (flag + Notify); interactive Stop vs a local Cancel per background job |
| P2-3 | Fixed | `report_version` follows the job's own re-export |
| F18-15 | Fixed | Attach 401 → `/myself`: Auth if refused, else too large |
| F18-2 + F18-20 | Fixed | `jira-queue-changed {sent}`; Home re-reads, toast; Home re-reads on Settings Back |
| P2-4 | Fixed | Queue saved after a `.bak` recovery |
| F18-5 + P2-5 | Fixed | `Failure::Server` (5xx, retried), `Failure::Rejected` (other 4xx, needs action) with Jira's reason; TOO_LARGE full stop |
| P2-6 | Fixed | `startUpload` returns while a job is open; Upload guarded; `prepare(export)` under busy guard |
| P2-7 | Fixed | With F17-5 |
| F18-8 | Fixed | Done says uploaded / waiting on Home / stopped; "Upload again" |
| F18-6 | Fixed | Row: "to QA-1399 · since …" |
| F18-9 | Fixed | **Jira settings** beside the expired-token hints (Done, Review) |
| F18-12 | Fixed | "Uploading file k of n…", 429 "Trying again in N s" (`waiting` progress), Stop interrupts the request in flight. Byte progress inside one file: Skipped (reqwest multipart has no upload progress; per-file is honest) |
| F18-11 | Fixed | `normKey` takes the key from a pasted `/browse/KEY` or `selectedIssue=` link |
| F18-10 | Fixed | Copy link status in its own line |

# F17 review: Privacy check (Check before upload)

**Feature:** PRD M10 "Pre-upload privacy check" (AC-M10.1, M10.2, M10.3, M10.N1; EC-4.20, EC-9.09, EC-9.10), plus the "What will be sent" part of Log bug (S2, AC-S02.1). This is the dialog before every Upload, Export and upload, Retry now and Log bug. Every image and file is a row with an Include tick, and the dialog shows "Sending k of n · size". The last Word or PDF report can't be left out. Upload waits for the "I checked for personal data" tick, and ticking an item back in clears that tick. The keyboard and error states are covered too. The Log bug form itself is reviewed in F19, and the upload, queue and Jira errors in F18.

**Reviewed:** 19 Dec 2026. Mock UI (`ui-tests/tests/mock-backend.js`) in Chrome through Playwright, with Demo Store thumbnails added through an invoke wrapper. I read `ui/jira.js`, `ui/picks.js`, `ui/bugs.js` (Include rows), `ui/styles.css` (`.pv-*`) and these backend paths:
- `crates/testmate-desktop/src/jira/commands.rs`: `jira_upload`, `jira_retry`;
- `crates/testmate-desktop/src/jira/flow.rs`: `prepare`, `split_include`, `run_job`, `local_files`, `images_zip`, `retry_queue`;
- `crates/testmate-desktop/src/jira/bug.rs`: `prepare`, `create`, `finish`, `describe`;
- `crates/testmate-core/src/report.rs`: `withhold`;
- `crates/testmate-desktop/src/export/docx.rs`: the API and console sections.

Demo data only. Capture script: scratchpad `review/f17.js` (port 4517).

**Why it matters:** this is the one promise Testmate makes about personal data: "nothing leaves your computer unless you see it and say yes". If an unticked item can still be sent, or if the tester can't actually see what is in a screenshot, the tick is a formality and the team carries the GDPR risk.

## Video

![Check before upload: untick a screenshot and the console file; the last report file can't be unticked; tick I checked for personal data; Upload; Uploaded to QA-1423](F17/F17-privacy-check.gif)

[Watch the full video (MP4)](F17/F17-privacy-check.mp4) · Log bug: [what will be sent, an image from another step ticked and unticked, the tick, then Create bug (MP4)](F17/F17-log-bug-check.mp4) ([GIF](F17/F17-log-bug-check.gif))

<video controls width="800" src="F17/F17-privacy-check.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Just opened: 3 images, docx, pdf, zip, API and console files; "Sending 8 of 8 · 1.6 MB"; Upload disabled (light / dark) | [01-check-open-light](F17/01-check-open-light.png), [01-…-dark](F17/01-check-open-dark.png) |
| One image and console.txt left out (red card, struck name); tick on; Upload enabled | [02-two-left-out-ticked-light](F17/02-two-left-out-ticked-light.png), [02-…-dark](F17/02-two-left-out-ticked-dark.png) |
| Image ticked back in: "I checked" cleared, Upload disabled | [03-readd-clears-tick-light](F17/03-readd-clears-tick-light.png) |
| Last report unticked: refused, "Keep the Word or PDF report." shown under the tick | [04-keep-report-refused-light](F17/04-keep-report-refused-light.png) |
| Two images left out: the zip row still says 1.1 MB, total unchanged | [05-images-out-zip-size-light](F17/05-images-out-zip-size-light.png) |
| Keyboard focus on the first Include box | [06-keyboard-focus-light](F17/06-keyboard-focus-light.png) |
| Loading: "Checking QA-1423 on Jira…" | [07-loading-light](F17/07-loading-light.png) |
| Run changed since export: "Export and upload" | [08-needs-export-light](F17/08-needs-export-light.png) |
| 401 at prepare: error, Open Jira settings, Close | [09-error-401-light](F17/09-error-401-light.png) |
| 404 at prepare: error and Close only | [10-error-404-light](F17/10-error-404-light.png) |
| 17 images, long API/console file names, site limit unknown (dark) | [11-many-images-long-names-dark](F17/11-many-images-long-names-dark.png), [12-…-scrolled-dark](F17/12-many-images-scrolled-dark.png) |
| Windows (no difference: the dialog has no key labels) | [13-windows-light](F17/13-windows-light.png) |
| 200 % zoom (460 × 360 CSS px): the dialog scrolls | [14-zoom-200-light](F17/14-zoom-200-light.png) |
| After Upload: per-file progress; result | [15-progress-light](F17/15-progress-light.png), [16-uploaded-light](F17/16-uploaded-light.png) |
| Retry now on a Home "check again" row: check reopens, all ticked | [17-retry-from-home-light](F17/17-retry-from-home-light.png) |
| Log bug "What will be sent" (step image ticked, other steps unticked, description preview, tick) | [18-logbug-what-sent-light](F17/18-logbug-what-sent-light.png), [18-…-dark](F17/18-logbug-what-sent-dark.png) |
| Log bug: ticking an image back clears "I checked these…" | [19-logbug-readd-clears-light](F17/19-logbug-readd-clears-light.png) |

## Can anything unticked still leave the machine? (security trace)

I followed the include set from the dialog to the HTTP calls, reading the code.

**Path that holds:**
1. `jira.js upload()` sends `include` with the ticked IDs and `confirmed: true`.
2. `jira_upload` refuses a call without `confirmed`.
3. `take_prepared` is single-use and tied to the run.
4. `split_include` refuses unknown IDs and enforces the report rule a second time.
5. `run_job` turns the unticked images into `ExportOptions.images` and the unticked API and console files into `ExportOptions.files`.
6. When the excluded set changed, the report is exported again. `withhold` puts a "Removed before upload" placeholder where each left-out image was and drops the left-out API rows and console excerpt.
7. `images_zip` skips left-out images.
8. `local_files` reads only the chosen IDs.

The automatic queue retry sends the stored `files` / `leave_out` set, and only while the run is unchanged (`current_state` → `needsCheck` otherwise). Log bug attaches only the `include` IDs (`bug.rs finish`), checks them against the prepared set, and refuses a create without `confirmed`.

**Leaks and gaps found:**

| # | What can leave without an Include tick | Where |
| --- | --- | --- |
| L1 | **The unticked PDF.** With "PDF unticked, Word kept" and a report over the site limit, the `PdfJpeg` fallback reloads `["pdf","docx"]` without checking the tester's choice, and `plan_files` picks the PDF first. | `crates/testmate-desktop/src/jira/flow.rs:803`, `crates/testmate-desktop/src/jira/mod.rs:58` |
| L2 | **A previously left-out image, after one careless click.** `prepare` always returns every row as `include: true`. Retry now ignores the queue item's `leave_out`, and a new upload from Done ignores the manifest's `excludedFromUpload`. If the tester only ticks "I checked", `run_job` sees the excluded set changed, exports again *with* the image, and sends it. | `flow.rs:416-428` (`figures` sets `include: true`), `flow.rs:658` (`retry_prepare`) |
| L3 | **Console text and API URLs inside the report.** The Word/PDF report prints the console excerpt and each call's method, URL and status. When Settings → Jira "API and console files" is off, those files are not rows, so they can't be unticked, and nothing says the report contains them. | `flow.rs:484` (rows only when `jira_attach_api`), `crates/testmate-desktop/src/export/docx.rs:242-279` |
| L4 | **Correlation IDs from an unticked API file** go into the bug description: `describe` reads every API file of the step, ticked or not. The IDs do show in the description preview, so they are visible, but unticking doesn't remove them. | `crates/testmate-desktop/src/jira/bug.rs:342`, `:412`, `:736` |
| L5 | Not itemised, but by design: the Jira comment includes the tester name, OS, app version and file names. The bug description includes steps 1..N with test data, the base URL and the environment. The comment is not previewed, and the description can't be trimmed. | `flow.rs:727`, `bug.rs:259` |

Not a leak: the backend can't prove the human ticked the box (`confirmed` is a flag from the UI), which is normal for a local app. The `prepareId`/`bugUuid` sets stop the UI from adding IDs that were never shown.

## Persona findings

### Product owner (PM, team lead)
- **Works:** the flow matches AC-M10.1, AC-M10.3 and AC-M10.N1. It runs before Upload, Export and upload, Retry now (17) and Log bug (18), shows "Sending k of n", Upload waits for the tick, and re-adding an item clears the tick (03, 19). Leaving out an image makes a new report version with a placeholder (AC-M10.2, code). Copy is short and plain.
- **Problems:**
  - The value promise ("see and leave out every file") breaks in three places: L1, L2 and L3.
  - AC-M10.1 lists HAR, attachments and recordings. These are Should features and not built yet, so there is nothing to do now. Keep the PRD line, marked as coming with S4/S7.
  - The success screen doesn't say what was left out, or that the size fallback sent only the PDF (16).
- **Ideas:** "Sending 6 of 8 · 2 left out" on the result, and remember choices per run (a tester who left out a customer's address once expects it to stay left out).

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - A left-out image gets a red border and a faded thumbnail, and a left-out file gets a struck-through name (02). Both cues are clear in light and dark.
  - The tick row is highlighted.
  - Focus starts on the first Include box (`focusOnOpen` = first image).
  - Tab order runs images → files → tick → Cancel → wrap, and skips the disabled Upload.
  - Esc closes and returns focus to the Upload button.
  - The dialog scrolls at 200 % zoom (14).
  - Every checkbox has a name ("Include Fig 1.1", "Include TC-014_report.docx"), and the total is a polite live region.
- **Problems:**
  - **The thumbnails are too small to check anything.** A 1280 × 800 screenshot is shown at 130 × 80 with `object-fit: cover`, which crops the edges where account names and emails usually sit. The Demo Store header line "Signed in as demo.user@example.test" can't be read (01, 11). There's no way to open a full-size view. A Retina capture is shrunk about 22×.
  - "Keep the Word or PDF report." appears under the tick, far from the row that was refused (04), and isn't tied to the checkbox.
  - No bulk actions: 17 images take 17 clicks (11).
  - Error states keep the title "Check before upload" over an empty body (09, 10). A 404 offers only Close, not **Change issue key**.
  - Real figure labels are bare: the backend sends `fig: "1.1"`, while the mock sends "Fig 1.1". So the real dialog reads "1.1", "Include 1.1" and "Screenshot 1.1", with no step name.
  - Log bug: an empty "Files" list is still in the accessibility tree when the step has no API files.
- **Ideas:**
  - Click, Enter or Space on a thumbnail opens a large preview, with ← → between images and the Include tick inside the preview.
  - Use `object-fit: contain`.
  - Add a "Step 2 · Fig 2.1" caption.

### Engineer (frontend, backend, performance, security)
- **Works:**
  - One `jira_prepare` per open.
  - Toggling makes no backend calls.
  - The backend repeats every rule: unknown IDs, the report rule, `confirmed`, a single-use prepare tied to its run, and the busy guard.
  - Queue items store the confirmed set.
  - The zip is built in memory from the kept images only.
- **Problems:**
  - L1 (size fallback ignores the choice), L2 (choices not restored), L3 (report content not itemised), L4 (correlation IDs).
  - The zip row's size counts every image, even left-out ones, so the size check in the UI is wrong (05).
  - `jira.js prepare` checks only `if (!job)`. After Esc during "Checking…" and a quick reopen, the old answer can land on the new job. The backend's run check refuses the upload ("This check is out of date"), so nothing leaks, but the tester sees a confusing error. Prepared entries are never removed on Cancel (a small map that only grows).
- **Performance:** opening the dialog with 17 images took 53 ms to rows (mock): 1 `jira_prepare` plus one `evidence_thumb` per image not already cached (14). The real `thumbnail_of` decodes each full PNG to make a 320 px thumbnail, so 50 Retina images means 50 full decodes on open. Lazy-load thumbnails off screen (`loading="lazy"` or an IntersectionObserver).

### QA (functional, exploratory, basics checklist)
- **Basics:**
  - Every list has an empty state. Yes: images heading hidden when 0.
  - Every failure has a message: yes (09, 10).
  - No silent data loss: yes.
  - Destructive action confirmed: Upload needs the tick.
  - Keyboard: yes.
  - Restart: the queue keeps its choice.
  - **Unique meaning of the tick:** in Upload, unticking an item doesn't clear "I checked", but re-adding does. Log bug behaves the same (19). Consistent.
- **Problems:**
  - L1 and L2 have no tests. `flow_tests.rs` covers leave-out and retry-without-duplicates, but not "fallback respects the choice" or "retry keeps the left-out rows".
  - The ★ test U10-1 checks only `include.length`.
  - The mock gives `fig: "Fig 1.1"` while Rust gives `"1.1"` (mock drift).
- **Tests to add:**
  - Fallback with the PDF unticked sends no PDF.
  - Retry now and re-upload show earlier left-out rows unticked.
  - The zip size follows the left-out images.
  - Log bug: correlation IDs come only from ticked files.

### Real users
- **New tester (day one):** understands it at once. "Untick anything that shows personal data" plus big Include labels. But they can't see the personal data in a 130 px thumbnail, so they tick "I checked" without really checking.
- **Senior tester:** wants "Untick all images" and keyboard preview. They also expect that something left out before stays left out on Retry now (L2).
- **QA lead:** wants a trustworthy promise for the team's data-protection review. L1 to L3 must be fixed before telling a DPO "nothing unchecked leaves".
- **IT admin:** no settings here. They would like to lock "API and console files" off *and* be sure console text doesn't go out inside the report (L3).
- **Developer reading the bug:** gets steps, expected vs actual and correlation IDs. Fine.
- **Auditor:** the manifest marks `excludedFromUpload` and the comment says "1 image removed before upload". But the run log's `JiraUploaded` event doesn't record that the check was confirmed or which IDs were left out.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F17-1 | Retry now and re-upload forget earlier left-out choices: every row comes back ticked, and ticking only "I checked" re-sends an excluded image (L2, 17) | Eng-security, QA, senior tester, QA lead | H | S | `prepare` marks rows `include: false` from the queue item's `files`/`leave_out` (Retry) or the latest manifest's `excludedFromUpload` (Done/Review upload). The UI already honours `include` | Fix now |
| F17-2 | The size fallback `PdfJpeg` can send the unticked PDF (L1) | Eng-security, QA | H | S | In `run_job`, reload only `["pdf","docx"] ∩ job.files`, and make `plan_files` pick from the chosen files only. Add a flow test | Fix now |
| F17-3 | Thumbnails are unreadable and cropped (130 × 80, `object-fit: cover`), with no full-size view, so the tester can't actually check (01, 11) | UI, new tester, PO | H | M | Click, Enter or Space on a thumbnail opens a large preview (← →, Esc, Include inside). Use `object-fit: contain`. Same in Log bug | Fix now |
| F17-4 | Console excerpts and API URLs are inside the Word/PDF report. With "API and console files" off they are not rows, so they can't be left out (L3) | Eng-security, IT admin, QA lead | M | M | Always list API/console evidence as rows. Unticking removes it from the report too (as `withhold` already does), labelled "in report" or "in report + file" | Owner decision |
| F17-5 | The result doesn't say what was left out or that only the PDF (or JPEG version) was sent (16) | PO, auditor, senior tester | M | S | `UploadResult` gains `leftOut` and `fallback` ("pdfOnly" / "pdfJpeg"), and the UI shows "2 items left out · Sent the PDF only: too large for this site" | Fix now |
| F17-6 | The zip row and total don't shrink when images are left out (05) | Eng, UI | M | S | `jira_prepare` images carry `bytes`. The UI recomputes the zip row and total from the kept images | Fix now |
| F17-7 | "Keep the Word or PDF report." shows under the tick, far from the refused row, and isn't tied to it (04) | UI (a11y) | M | S | Move it under the Files list and set `aria-describedby` on the report checkboxes | Fix now |
| F17-8 | No bulk actions with many images (11) | Senior tester, UI | M | S | "Leave out all images" / "Include all" link above the grid. Ticking back still clears "I checked" | Fix now |
| F17-9 | A 404/403 at prepare offers only Close, under a "Check before upload" title with an empty body (09, 10) | UI, new tester | M | S | Title "Can't upload yet". 404/403 adds **Change issue key** (reuses `askIssueKey`) | Fix now |
| F17-10 | Real figure labels are bare "1.1" (Rust `figures`), unlike the mock's "Fig 1.1". No step context | UI, QA (mock drift) | L | S | Caption "Step 2 · Fig 2.1", name "Include Step 2 figure 2.1". Align mock to Rust | Fix now |
| F17-11 | Log bug: correlation IDs from unticked API files still go in the description (L4) | Eng-security | L | S | `describe` reads only the API files in `include` (prepare: the default-ticked ones) | Fix now |
| F17-12 | Log bug description (steps with test data, base URL) can't be trimmed. Real data in test data forces Cancel | QA lead, PO | M | M | Option "Include test data" or an editable description | Owner decision |
| F17-13 | Stale prepare answer after Esc + quick reopen lands on the new job; prepared entries never dropped on Cancel | Eng | L | S | Per-job token in `jira.js`; `jira_cancel_prepare` or a TTL on `svc.prepared` | Later |
| F17-14 | Thumbnails: one full PNG decode per image on open (14 invokes for 17 images) | Eng-perf | L | S | Lazy-load off-screen thumbnails | Later |
| F17-15 | Comment content (tester, OS, file names) is not previewed | Auditor, QA lead | L | S | "…and one comment" line with a preview toggle | Later |
| F17-16 | Run log doesn't record the confirmation or the left-out IDs | Auditor | L | S | `JiraUploaded { leftOut, confirmedAt }` | Later |
| F17-17 | API/console rows give no hint of contents (no masked kinds from `_maskedReasons`, no preview) | Senior tester, IT admin | L | M | Badge "masked: email, card" and the masked preview from the Fail panel | Later |
| F17-18 | Log bug: empty "Files" list announced when there are no files | UI (a11y) | L | S | Hide the `ul` with its heading | Fix now |

**Top 5 Fix now:** F17-1, F17-2, F17-3, F17-5, F17-6.
**Owner decisions:** F17-4 (list in-report API/console evidence as rows even when files aren't attached) and F17-12 (let the tester trim test data from the bug description).

## Fix status (19 Dec 2026, security batch)

Rule enforced: nothing the tester left out, or never saw as a row, leaves the machine. Backend in `crates/testmate-desktop/src/jira/` (`flow.rs`, `bug.rs`, `queue.rs`), `crates/testmate-core/src/report.rs` and the two report writers; IPC changes in `docs/dev/ipc-contract.md` "Privacy check leaks (F17 review fixes)"; tests in `docs/dev/test-plan.md` "F17 privacy-check leak fixes".

| ID | Status | Notes |
| --- | --- | --- |
| L1 / F17-2 | **Fixed** | The JPEG fallback reloads only the kept reports; "too large" with the PDF left out stops with "Testmate sends only what you kept…". ★ test fails on the old code (it sent the PDF). |
| L2 / F17-1 | **Fixed** | Rows left out before come back `include: false` on Retry now, the queue and a new upload (last confirmed choice in `jira-left-out.json`, the queue item, the manifest's `excludedFromUpload`). Re-exports for upload keep the placeholders. ★ fails on the old code. The UI already honours `include`. |
| L3 / F17-4 | **Fixed** (backend) | API/console evidence printed in the report is always a row (`sentAs: "report"` when not attached). Unticking it puts "Left out by the tester" in the uploaded copy; local files and earlier versions unchanged. UI batch: show "in report" / "in report + file", and no progress row for `report` rows. |
| L4 / F17-11 | **Fixed** | Correlation IDs only from ticked API files; `files[].correlationIds` lets the UI update the preview. |
| F17-12 | **Fixed** (backend) | `jira_bug_create {includeTestData: false}`; prepare returns `descriptionNoTestData` and `includeTestData`. UI batch: the toggle. |
| F17-5 | **Fixed** (backend) | `jira_upload` result `leftOut`, `sent`, `fallback`. UI batch: the result text. |
| F17-6 | **Fixed** (backend) | Images carry `bytes`; zip row starts at the ticked images' sum; an all-left-out zip is not sent. UI batch: recompute the zip row and total on toggle. |
| L5 | Skipped | By design; documented in SECURITY.md (comment and bug description not itemised; test data can now be taken out). |
| F17-3, F17-7, F17-8, F17-9, F17-10, F17-18 | Not in this batch | UI fixes for the UI batch. |
| F17-13 to F17-17 | Not in this batch | Tagged Later. |

## Metrics

| Measure | Value |
| --- | --- |
| Click Upload → rows shown (mock, 17 images) | 53 ms |
| Invokes on open | 1 `jira_prepare`, 14 `evidence_thumb` (one per image not cached), 0 others |
| Invokes while ticking and unticking 17 rows | 0 |
| Thumbnail box vs source | 130 × 80 CSS px, `object-fit: cover`, from 1280 × 800 (Retina captures are ~2880 × 1800) |
| Tab order | 3 images → 5 files → tick → Cancel → wraps (disabled Upload skipped) |
| Esc | closes; focus back on the Done screen's Upload button |
| Media | `F17-privacy-check.mp4` 168 KB (13.7 s), `.gif` 1.36 MB; `F17-log-bug-check.mp4` 123 KB (9.0 s), `.gif` 1.22 MB; 22 PNGs |

## Docs impact

When each Fix-now item is fixed, change these docs:

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F17-1 | §"The privacy check" and §"The Not uploaded queue": "Items you left out stay unticked when you retry or upload again." | M10: add AC-M10.N2 "earlier left-out items stay left out on Retry and re-upload"; EC-9.10 | Fixed: Retry now and re-upload keep items you left out | `jira_prepare` / `jira_retry`: rows may come with `include: false` (from the queue item or the manifest) | Add: retry after leave-out → row unticked; re-upload from Done → row unticked; flow test in `flow_tests.rs` | – |
| F17-2 | §"Jira error messages" 413 row: "Testmate never sends a file you unticked, even when it falls back to a smaller report." | Jira "Failure handling": fallback stays within the confirmed files | Fixed: the size fallback no longer sends an unticked PDF | – | Add: PDF unticked + over limit → no PDF attached (Rust flow test) | – |
| F17-3 | §"The privacy check": "Click a screenshot to see it full size."; retake `guide/images/privacy-check.png` and `log-bug.png`; re-record `guide/videos/F17-privacy-check.*` | Screens "Pre-upload privacy check": full-size preview, keys | Added: full-size preview in the privacy check and Log bug | – (uses `evidence_thumb` / image path already) | Add: thumbnail opens preview, ← → Esc, Include inside preview, focus return | – |
| F17-5 | §"Upload a run" step 6: the result lists left-out items and any fallback | M10 / Jira upload steps: the result names left-out items and fallback | Added: upload result says what was left out and when only the PDF went | `jira_upload` result: `leftOut: number`, `fallback?: "pdfOnly" \| "pdfJpeg"` | Add: result text for leave-out and each fallback | – |
| F17-6 | §"The privacy check": the summary size updates when you leave out screenshots | AC-M10.1: the size follows the selection | Fixed: images zip size follows left-out screenshots | `jira_prepare` images: add `bytes` | Add: untick 2 images → zip row and total shrink | – |
| F17-7 | – (copy unchanged) | – | Changed: the "Keep the Word or PDF report." message sits by the files | – | a11y case: report checkbox `aria-describedby` → message | – |
| F17-8 | §"The privacy check": mention **Leave out all images** / **Include all** | Screens "Pre-upload privacy check": bulk actions | Added: leave out or include all screenshots at once | – | Add: bulk leave-out → "Sending k of n", re-include all clears the tick | – |
| F17-9 | §"Jira error messages": 404/403 → **Change issue key** from the check | Jira failure handling: 404/403 at check offer Change issue key | Changed: clearer check errors with Change issue key | – (reuses `jira_prepare` with `issueKey`) | Add: 404 at prepare → Change issue key → new key prepares | – |
| F17-10 | §"The privacy check": captions read "Step 2 · Fig 2.1"; retake `privacy-check.png` | – | Changed: screenshots in the check show their step | – (UI uses `step` already in the row) | Fix mock `fig` to Rust's "1.1"; assert caption and accessible name | – |
| F17-11 | §"Log a bug": "Correlation IDs come from the API calls you include." | S2 AC-S02.1: correlation IDs from included files | Fixed: correlation IDs only from included API files | `jira_bug_create`: description built from `include` | Rust bug test: unticked API file → its IDs absent | – |
| F17-18 | – | – | Fixed: no empty Files list read out in Log bug | – | a11y snapshot: no empty list | – |

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026, second and final pass. I formed my view from the code and my own runs before I read pass 1. Method:
- **Real wire capture.** Scratch tests `qa_f17_*` ran in a workspace copy, against the mock Jira server (`jira::mock`) only. Each test built a TC-014 run with personal data planted in places the tester may not look:
  - tester "Priya Sharma";
  - test account e-mail;
  - `?token=` in the base URL;
  - an API call whose URL query holds an e-mail and an invoice number;
  - a console line with an e-mail and a phone number;
  - two images.

  The tests then ran prepare → upload. I dumped every HTTP request, split the multipart bodies, and inspected the files that were actually sent: unzipped docx XML, PDF Info/XMP plus text (PDFKit), zip headers and PNG chunks. I ran the tests on the code before the fix batch (12:13) and again after it (12:29). The tests are kept in the scratchpad as `p2f17/qa_f17_tests.rs`.
- **Mock UI probes** with Playwright: scratchpad `review/p2f17.js`, port 4527. I tried Arabic and Tamil names with emoji, Rust-style figure labels, keyboard-only toggling, Enter on the tick, a double-click on Upload, Esc during upload, forced colours with reduced motion, and 200 % zoom with non-Latin names.
- **Tests after the fix batch:**

  | Suite | Result |
  | --- | --- |
  | `cargo test -p testmate-desktop jira::` | 54 passed |
  | `testmate-core` | 146 passed |
  | `export` | 17 passed |
  | UI specs (`jira-hotkeys-config`, `section-k-basics`, `-review`, `-bugs`) | 202 passed |

### Fix check: items the fix agent marked Fixed

| Item | Before the fix (real requests) | After the fix (real requests) | Verdict |
| --- | --- | --- | --- |
| L1 / F17-2 | Word kept, PDF unticked, two 413s: `…_v3.pdf` (653 KB) was attached | Only `…_v3.docx` went. The result lists the PDF under `leftOut` | **Fixed.** See P2-3 for the wrong fallback label |
| L2 / F17-1 | After a leave-out, the second `prepare` and `retry_prepare` returned every row `include: true`. The queue file held `leaveOut` but it was never used | Re-upload from Done and Retry now: the left-out image, API row and console row come back `include: false`. The report rule still holds (`f17_1_the_report_rule_survives_an_old_choice`) | **Fixed** |
| L3 / F17-4 | API files off: the check had 2 rows (docx, pdf). The uploaded docx and PDF printed `…/api/orders?customer=priya.sharma%40example.test&ref=INV-7781` and the console line with the e-mail and phone ([pass2-05](F17/pass2-05-uploaded-report-api-console-before-after.png), top) | API and console are rows (`sentAs: "report"`, bytes 0). Unticked, the uploaded docx and PDF read "Left out by the tester", and none of the planted strings are in the XML or the PDF text (pass2-05, bottom) | **Fixed in the backend.** The UI is not updated yet (P2-2) |
| L4 / F17-11 | `describe` read every API file of the step | `api_texts` keeps only the `include` IDs. `f17_11_correlation_ids_only_from_ticked_api_files` passes | **Fixed** |
| F17-12 | – | `includeTestData: false` takes test data and data values out of the description. `f17_12_…` passes | **Fixed in the backend.** The UI toggle is still to do |
| F17-5 | – | `jira_upload` returns `leftOut`, `sent` and `fallback`. Seen: `fallback: "pdfJpeg"`, `sent: [docx]` | **Fixed in the backend.** See P2-2 and P2-3 |
| F17-6 | Zip row = every image | Images carry `bytes`. The zip row starts at the ticked sum (18,016 = the one kept image). A zip with every image left out is not sent | **Fixed in the backend.** UI recompute is still to do |

### Verification of the pass-1 list

| ID | Verdict | Evidence |
| --- | --- | --- |
| F17-1 | Confirmed (H). Now fixed | Scratch tests A and D on the old code; fixed result above |
| F17-2 | Confirmed (H). Now fixed | Test C on the old code sent the PDF |
| F17-3 | Confirmed (H) | `styles.css` `.pv-thumb img {height:80px; object-fit:cover}`; no viewer |
| F17-4 | **Underrated**: M → H | Pass 1 inferred this from the code. The real upload proved it: the tester's e-mail, phone and an invoice number went in both reports with only 2 rows on screen. Owner decided; backend fixed |
| F17-5 | **Underrated**: M → H | Beyond "the result doesn't say": `showResult` marks every progress row "✓ Sent", including files the fallback dropped (P2-2) |
| F17-6 | Confirmed | Old `version_files` summed every image |
| F17-7 | Confirmed | `#privacy-error` sits after `#privacy-body`, with no `aria-describedby` |
| F17-8 | Confirmed | – |
| F17-9 | Confirmed | `privacyFailed` keeps the "Check before upload" title |
| F17-10 | Confirmed | a11y tree with Rust labels: `img "Screenshot 1.1"`, `checkbox "Include 1.1"` and a bare "1.1" caption ([pass2-01](F17/pass2-01-nonlatin-names-light.png)) |
| F17-11 | Confirmed (L). Now fixed | – |
| F17-12 | Confirmed. Backend fixed | – |
| F17-13 | Confirmed (Later) | – |
| F17-14 | Confirmed (Later) | – |
| F17-15 | Confirmed (Later) | The comment also carries the full OS build ("macOS 15.2 (24C101)") and the local UTC offset |
| F17-16 | Confirmed (Later) | – |
| F17-17 | Confirmed (Later) | – |
| F17-18 | Confirmed | `bugs.js:148` hides the heading, not the `ul` |
| Security trace: "the queue retry sends the stored set only while the run is unchanged" | Correct but incomplete | It also sends to whatever Jira site is set *now* (P2-1) |

**Counts:** 18 items. 16 confirmed, 2 underrated (F17-4, F17-5), 0 wrong, 0 overrated.

### Other ways data could leave: what I checked

| Path | Result |
| --- | --- |
| Word `docProps` | `core.xml`: creator/lastModifiedBy "unknown", dates 1970. `app.xml` and `custom.xml` are empty. No company, user name or path |
| PDF Info + XMP | Title, Author = tester name (also printed on the cover), CreatorTool/Producer "Testmate QA Evidence 0.1.0", UTC dates, random DocumentID. No user name, no path. Zero `/Users/` hits in the decompressed streams |
| Images zip | Stored entries named `images/step-<uuid>_N.png`, 1980 dates, mode 644, no extra fields, no zip comment |
| PNG files (zip, Log bug) | Only IHDR, IDAT and IEND: captures are re-encoded by the `image` crate, so no EXIF or tEXt |
| Attachment file names | Names from the file-name pattern (case ID + title + result + date). They are shown as rows. The multipart part has only `filename` |
| Jira comment | Tester, date with UTC offset, OS build, file names, manifest SHA-256 and marker. Not previewed: F17-15 / L5, documented in SECURITY.md |
| Bug description | Steps 1..N, expected/actual, environment (OS, app, browser, build, **base URL with its query**: P2-5), first seen, correlation IDs. Previewed; test data can now be removed |
| Labels | `testmate-<uuid>` only |
| HTTP headers | User-Agent `TestmateQAEvidence/0.1.0` and basic auth only. No OS or user name |
| manifest.json, session.jsonl | Never sent. Only the manifest hash is in the comment. A removed image keeps its path and SHA-256 in the report's Checksums table, by design for audit |
| Queue files on disk | `jira-queue.json` and the new `jira-left-out.json` (app data dir) hold titles, keys and IDs only. A bug item's `title` is the tester's summary |
| Crash and log files | None written. Errors go to stderr only. The Diagnostics zip is manual and holds more than its doc says (P2-6) |

### New findings (pass 1 missed these)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **Queued uploads and bugs are not tied to the Jira site or account they were checked for.** `QueueItem` has no site. `retry_queue` → `run_job` → `creds(&ctx.settings)` uses the site in Settings *now*. Scratch test E: queued under `your-team.atlassian.net`, then Settings switched to `other-team.atlassian.net` (E4 multi-account), and the background retry sent docx + pdf there (`sent=1`). This also applies to Retry now: the check reads "Uploading to QA-1" and never names the site. It applies to queued bugs too: `retry_item` searches the label on the new site, finds nothing and creates the bug there. Same key format on two teams' sites = one team's evidence on another team's Jira | Eng-security, QA lead, IT admin | H | S | Store `site` + `email` in `QueueItem` (and in `JiraUploaded`). In `retry_queue` / `retry_item`, a different site → state `needsCheck` with "Checked for your-team.atlassian.net; Settings now use other-team…". The check subtitle names the host ("Uploading to QA-1 on your-team.atlassian.net"). Prepare refuses a queued item for another site until the tester confirms | Fix now |
| P2-2 | **The result screen says "✓ Sent" for files that were not sent.** `showResult` sets every progress row to "✓ Sent" on success. Wrong rows: the Word file and zip dropped by the PDF-only fallback, the new `sentAs: "report"` rows (never attached), and a ticked zip whose images were all left out (not sent since F17-6). The progress list also adds those rows with "Waiting" and "0 B" | Auditor, QA lead, UI | H | S | Build progress rows only from `sentAs !== 'report'`. On success, mark from `r.sent`; other rows read "Not sent: too large" / "In the report only". Show `r.leftOut` and `r.fallback` (F17-5 UI). Label `report` rows "in report" / "in report + file", without "0 B" | Fix now |
| P2-3 | **Fallback labels and retries assume the PDF.** With the PDF left out, the fallback sends Word but reports `fallback: "pdfJpeg"` (test C). The `PdfOnly` step then re-sends the same Word file that just got a 413, which wastes one full upload | UI, Eng-perf | M | S | Name the fallback by the file sent (`reportOnly` / `reportJpeg`, or pass the kind). Skip `PdfOnly` when it would send the same set as `AsChosen` | Fix now |
| P2-4 | Under a left-out call, the report still prints "Full requests and responses (masked) are in the files folder." The same line shows on Jira when the API files are not attached, where there is no files folder | UI writer, developer reading the bug | L | S | Print the line only when a kept call has its file attached. Otherwise print "Request details stay with the tester" | Later |
| P2-5 | The base URL is printed in the report and in the bug Environment with its query unmasked (`?token=abc` went out). S7 masking covers API URLs only | Eng-security | L | S | Run the URL-query mask (`network.mask` names) on the base URL before the report and the bug description | Later |
| P2-6 | The Diagnostics zip ("logs only, no evidence") includes `testmate.yml` with the Jira e-mail and site, plus output folder paths that contain the macOS user name. It is shared by hand, often in public issues | IT admin, Eng-security | L | S | Drop or mask `jiraEmail`, home paths → `~`. Say what's inside next to the button | Later |
| P2-7 | A left-out row has no text cue: the label still reads "Include". In forced colours the red card disappears and only the faded thumbnail and empty box remain ([pass2-02](F17/pass2-02-forced-colors-left-out.png)) | UI (a11y) | L | S | Caption "Left out" on the card and row. `forced-colors` border style (dashed) for `.out` | Later (fold into F17-3/F17-10) |
| P2-8 | The desktop app trusts the extension's masking. API JSON and console text are written and printed exactly as received, so a gap in `mask.js` lands in the report | Eng-security | L | M | Re-run the core value detectors (e-mail, phone, card, JWT) on API/console text at `attach_api` and flag hits on the privacy row ("may contain: email") | Later (S7) |

Probes that held: Enter on "I checked" does nothing. Space works on every box, and re-adding by keyboard clears the tick. A double-click on Upload makes one `jira_upload`. Esc during upload is ignored as designed. Arabic and Tamil names wrap inside the row with no horizontal scroll at 200 % zoom ([pass2-04](F17/pass2-04-zoom200-nonlatin.png)). Every box has a name.

### Updated top 5

1. **P2-1**: tie queued uploads and bugs to their Jira site and account (backend).
2. **F17-3**: full-size preview, `object-fit: contain` (UI).
3. **P2-2 + F17-5 UI**: the result and progress show only what was really sent, what was left out and the fallback.
4. **F17-4 UI**: "in report" rows, with no "0 B" and no progress row (backend done).
5. **F17-6 UI**: zip row and total follow the image ticks (backend done).

### Final ranked Fix-now list (for the fixers)

| # | ID | Owner | What |
| --- | --- | --- | --- |
| 1 | P2-1 | Backend + UI | Site/email in `QueueItem` and `JiraUploaded`; another site → `needsCheck`; the check names the site |
| 2 | F17-3 | UI | Full-size preview (click/Enter/Space, ← →, Esc, Include inside), `contain`, also in Log bug |
| 3 | P2-2 / F17-5 | UI | Progress rows from attachable files only; success marks `r.sent`; show `leftOut` and `fallback` |
| 4 | F17-4 | UI | Render `sentAs` ("in report" / "in report + file"), hide size for `report` |
| 5 | F17-6 | UI | Recompute the zip row and total from `images[].bytes` on toggle |
| 6 | F17-12 | UI | "Include test data" toggle using `descriptionNoTestData`, sends `includeTestData` |
| 7 | F17-11 | UI | Description preview drops `files[].correlationIds` of unticked API files |
| 8 | P2-3 | Backend | Fallback named by the file sent; skip a `PdfOnly` that equals `AsChosen` |
| 9 | F17-9 | UI | Error title "Can't upload yet"; 404/403 → Change issue key |
| 10 | F17-7 | UI | "Keep the Word or PDF report." under Files + `aria-describedby` |
| 11 | F17-8 | UI | Leave out all / Include all images |
| 12 | F17-10 | UI + mock | "Step 2 · Fig 2.1" captions; mock `fig` aligned to Rust "1.1" |
| 13 | F17-18 | UI | Hide the empty Log bug Files list |

### Docs impact for the new Fix-now items

| ID | USER-GUIDE | PRD | CHANGELOG | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | §"The Not uploaded queue": "A waiting upload goes only to the Jira site it was checked for. If you switch site or account, it waits with **Check again**." §"The privacy check": the subtitle names the site | Jira failure handling + AC-M10.3: queued items keep their site and account; a different site → needs check, never sent | Fixed: queued uploads and bugs no longer go to another Jira site after you switch accounts | Queue item / `jira_queue` rows: `site`, `email`; `jira_prepare` / `jira_retry` view: `site`; `JiraUploaded` event: `site` | Queue under site A, switch to B: no request, item `needsCheck`; Retry now names site A; queued bug not created on B (Rust flow + bug tests) | – |
| P2-2 | §"Upload a run" step 6: the result marks each file Sent / Not sent (too large) / In the report only, and lists what you left out | M10: the result names left-out items, the fallback and unsent files | Fixed: the upload result no longer shows "Sent" for files that were not sent | `jira_upload` result: the UI uses `sent` and `leftOut` (already added) | 413 fallback → docx row "Not sent"; `report` row has no progress bar; all images out → zip "Not sent" | – |
| P2-3 | §"Jira error messages" 413 row: "Testmate falls back to the report you kept (PDF or Word)" | Jira failure handling: the fallback uses the kept report | Fixed: correct fallback label when only Word is sent; no repeat upload of the same file | `fallback`: `reportOnly` / `reportJpeg` (or add `fallbackFile`) | PDF left out + 413: one Word upload per plan step, label matches | – |

### Fix status (Jira fixer)

Jira fixer, 19 Dec 2026. Mock Jira only; real-site checks are listed in the hand-off.

| ID | Status | Where / note |
| --- | --- | --- |
| P2-1 | Fixed | `QueueItem.site/email`; `current_state` → `otherSite`; background, Retry now and bug retry skip it; "Send to <new site>" (`toNewSite`) moves it to the new site as needsCheck; the check names the site. Tests `f17_p2_1_*` (Rust), ★ UI. `JiraUploaded` event `site`: Skipped (the comment already names the site via the issue URL; no consumer) |
| F17-3 | Fixed | `ui/picks.js` full-size viewer (click/Enter/Space, ← →, Include inside, Esc back to the thumb, `contain`), also in Log bug |
| P2-2 / F17-5 | Fixed | Progress rows only for attachable files; "✓ Sent" from `r.sent`; left-out list and fallback text |
| F17-4 | Fixed | "in the report" / "… · in the report and as a file"; no size for `report` rows |
| F17-6 | Fixed | Zip row and total follow `images[].bytes` |
| F17-12 | Fixed | "Include test data in the description" switch; sends `omitTestData` (the real backend field; the contract said `includeTestData`, now corrected) |
| F17-11 | Fixed | Preview rebuilds the Correlation IDs line from the ticked files |
| P2-3 | Fixed | Fallback named by the file sent (`wordOnly`/`wordJpeg`); a `PdfOnly` equal to the refused set is skipped |
| F17-9 | Fixed | "Can't upload yet" + **Change issue key** on 403/404 |
| F17-7 | Fixed | Message under Files, `aria-describedby` on the report ticks |
| F17-8 | Fixed | Leave out all / Include all images |
| F17-10 | Fixed | "Step 2 · Fig 2.1" captions (UI normalises "1.1" and "Fig 1.1"); mock `fig` left as is (UI copes with both) |
| F17-18 | Fixed | Empty Log bug Files list hidden |

# F14 review: Export Word + PDF/A + images (PRD M8)

**Summary.** Export turns a finished run into a Word report, a PDF/A-2b report and the original PNGs, offline, in one click from Review. It is fast (200 Retina images in 0.74 s on an M5 Pro), all-or-nothing, and recovers from a failed attempt. The real report reads well: a clear cover, a summary table, one section per step and a checksum page.

**Why it matters.** The report is what developers, QA leads and auditors actually see. Its main gaps are in the files themselves: the Word images overflow the margin, the Word file properties are wrong (author "unknown", dated 1970), and neither format has any navigation. The app UI also lets you leave Review while an export is running, and some export errors use capture or raw OS wording.

Pass 1, 19 Dec 2026. Scope:
- Review → Export, with the G2 warning, the Not run confirm and the E3 Trash prompt;
- the Report saved (Done) screen, Settings → Output and reports, and versioned re-export;
- the real Word and PDF produced by the backend, and timings at 10, 50 and 200 images.

Capture script: `scratchpad/review/f14.js` (port 4514). Real reports: a scratch test in a workspace copy (`qa_f14_demo_report`, `qa_f14_bench*`) fed with Demo Store PNGs at Retina 2x.

## Video

![Export from Review, Report saved, Open report / Open folder, Review and edit, remove a screenshot, Export again → Version 2](F14/F14-export-main.gif)

[Watch the full video (MP4)](F14/F14-export-main.mp4)

<video controls width="800" src="F14/F14-export-main.mp4"></video>

Error and retry: the export is refused for low disk space (the message uses the backend's capture wording), then Export report again succeeds.

![Export refused with the disk message, then retried](F14/F14-export-retry.gif)

[Watch the full video (MP4)](F14/F14-export-retry.mp4)

<video controls width="800" src="F14/F14-export-retry.mp4"></video>

## Screenshots: app (mock UI)

| State | File |
| --- | --- |
| Review, Overall Failed, Export report focused (light / dark) | [01-review-ready-light.png](F14/01-review-ready-light.png) · [01-review-ready-dark.png](F14/01-review-ready-dark.png) |
| Report saved, Failed run (light / dark) | [02-done-failed-light.png](F14/02-done-failed-light.png) · [02-done-failed-dark.png](F14/02-done-failed-dark.png) |
| Keyboard focus ring on Open folder | [03-done-focus-open-folder-light.png](F14/03-done-focus-open-folder-light.png) |
| Back in Review after an export: "Export again" | [04-review-after-export-light.png](F14/04-review-after-export-light.png) |
| After an edit: "Changed since the last export…" | [05-review-changed-since-export-light.png](F14/05-review-changed-since-export-light.png) |
| Second export: "Version 2" | [06-done-version2-light.png](F14/06-done-version2-light.png) |
| Passed run: no Retest, no Jira button | [07-done-passed-light.png](F14/07-done-passed-light.png) |
| G2: "2 steps have a result but no screenshot…" | [08-warn-no-screenshot-light.png](F14/08-warn-no-screenshot-light.png) |
| "3 steps are Not run. Export anyway?" (light / dark) | [09-confirm-not-run-light.png](F14/09-confirm-not-run-light.png) · [09-confirm-not-run-dark.png](F14/09-confirm-not-run-dark.png) |
| Exported with Not run steps: Incomplete | [10-done-incomplete-light.png](F14/10-done-incomplete-light.png) |
| While exporting: only "Exporting…"; Home, Continue and step edits still enabled | [11-exporting-light.png](F14/11-exporting-light.png) |
| ← Home clicked mid-export (mock): Home shows "No run is open." | [12-left-during-export-light.png](F14/12-left-during-export-light.png) |
| Low-disk refusal, real backend text "free space to keep capturing" | [13-export-error-disk-light.png](F14/13-export-error-disk-light.png) |
| Checksum refusal, real backend text (lower-case, UUID file, no next step), dark | [14-export-error-checksum-dark.png](F14/14-export-error-checksum-dark.png) |
| Output folder not writable: raw "Permission denied (os error 13)" | [14b-export-error-permission-light.png](F14/14b-export-error-permission-light.png) |
| Windows, OneDrive path, long title, v12, low-disk warning | [15-done-long-path-win-light.png](F14/15-done-long-path-win-light.png) |
| Narrow window, 460 px (like 200% zoom) | [16-done-narrow-460-light.png](F14/16-done-narrow-460-light.png) |
| PDF "?" glyph notice (light / dark) | [17-done-glyph-warning-light.png](F14/17-done-glyph-warning-light.png) · [17-done-glyph-warning-dark.png](F14/17-done-glyph-warning-dark.png) |
| E3 prompt: Move older report to the Trash? | [18-trash-prompt-light.png](F14/18-trash-prompt-light.png) |
| E3 prompt, no Trash: Delete for good? (focus on red Delete) | [19-no-trash-prompt-light.png](F14/19-no-trash-prompt-light.png) |
| PDF only: "Report (PDF)" | [20-done-pdf-only-light.png](F14/20-done-pdf-only-light.png) |
| Settings → Output and reports (light / dark) | [21-settings-output-light.png](F14/21-settings-output-light.png) · [21-settings-output-dark.png](F14/21-settings-output-dark.png) |

## Screenshots: the real report

These come from the real backend. The run has 5 steps (Pass, Pass, Fail, Pass, Blocked) and 7 images, including one region capture and one tall full-page capture. PDF pages were rendered with PDFKit at 1.5×. The Word page is a QuickLook preview, not Word itself.

| Page | File |
| --- | --- |
| PDF p1: cover, environment, summary | [report-pdf-p1-cover.png](F14/report-pdf-p1-cover.png) |
| PDF p3: tall full-page image on its own page | [report-pdf-p3-tall-image.png](F14/report-pdf-p3-tall-image.png) |
| PDF p5: the Fail step, Actual wraps, full-screen image at width | [report-pdf-p5-fail-step.png](F14/report-pdf-p5-fail-step.png) |
| PDF p6: a small region capture, magnified about 2× compared with p5 | [report-pdf-p6-region-upscaled.png](F14/report-pdf-p6-region-upscaled.png) |
| PDF p9: checksums (audit) | [report-pdf-p9-checksums.png](F14/report-pdf-p9-checksums.png) |
| Word p1 (QuickLook): no font defined, image wider than the text column | [report-docx-p1-quicklook.png](F14/report-docx-p1-quicklook.png) |

Facts from the files:
- **PDF:** 9 A4 pages, PDF/A-2b XMP, an OutputIntent and Noto Sans embedded. Title, author and creator are set, but dc:description and Keywords are empty. There is no StructTreeRoot, /Lang, outline or link annotation (every page has `/Annots[]`).
- **Word, page:** `pgMar` left and right are 1701 twips (3 cm), so the text column is 15.0 cm. `MAX_W_EMU` 5 730 000 makes images 15.9 cm wide.
- **Word, styles:** `docDefaults` is empty, so no font is set. No paragraph styles and no headings are used.
- **Word, images and properties:** every `wp:docPr` has `id="1"` and none has `descr` (alt text). `core.xml` says creator "unknown", created and modified 1970-01-01T00:00:00Z, and has no title.
- **Folder:** `images/step-<full UUID>_K.png`, `manifest.json`, `session.jsonl`; v2 is written next to v1.

## Persona findings

### Product owner (PM, team lead)
- **Works:**
  - one click to export; offline; versioned re-export that never overwrites;
  - "Saved on this computer only. Nothing was uploaded." builds trust;
  - Retest is offered on Failed and Blocked runs;
  - all-or-nothing writes with recovery after a failure.
- **Problems:**
  - **AC-M08.2 is not built.** It calls for an API and console appendix that the tester can turn off at export. Today API calls print inline in each step, and there is no option (F14-18).
  - **Report layout differs from the PRD.** There is no landscape page for wide screenshots, the paper is always A4 (the PRD says A4 or Letter by locale), and the summary table is not linked (F14-11, F14-12).
  - **The Done screen reads "Report (Word and PDF)", but Open report opens only the PDF** (F14-7).
- **Ideas:**
  - a "Copy summary" button on Done (result, counts, folder path) for Slack or email;
  - link the summary rows in the PDF.

### UI designer (visual, UX writer, accessibility)
- **Works:**
  - the Done card is calm and centred, the result chip uses words as well as colour, and dark mode is consistent;
  - the warnings are short and honest;
  - focus goes to the h1 on Done, then Tab follows the visual order (`open-report → open-folder → done-review → retest → home-btn`).
- **Problems:**
  - Warnings on Done sit below **Back to Home**, after the actions, so people act before they read them (15, 17).
  - Error wording:
    - the disk message talks about capturing (13);
    - the checksum message starts lower-case and names a UUID file instead of "Fig 3.2 (step 3)" (14);
    - the OS error is raw (14b).
  - The no-Trash prompt puts focus on the red **Delete**, so Enter deletes the files for good (19).
  - `#export-confirm` and `#export-evidence` have no role and no `aria-describedby`. A screen reader hears only "Export anyway, button", without the reason.
  - At 460 px, the report name and folder path break mid-word (16). This is acceptable for paths, but a "Copy path" button would help.
  - The setting reads "JPEG 90 (smaller files)", but for UI screenshots it is not smaller (21, F14-9).
- **Ideas:** a small file-type icon next to each report name, and "Open PDF" / "Open Word" buttons.

### Engineer (frontend, backend, performance, security)
- **Works:**
  - parallel originals → renditions → Word and PDF side by side;
  - originals are checked against their capture SHA-256 before export;
  - the marker file is overwritten on retry;
  - the version number is not used up by a failed write;
  - `export_run` runs in `spawn_blocking`.
- **Problems:**
  - **The engine stays locked during the whole export, and Review's other controls stay enabled.** `go_home`, `run_view` and the edit commands are sync Tauri commands, so they run on the main thread and wait for that lock: the window freezes until the export ends. If you click Home, Done then flashes and Home replaces it (F14-3). In the mock, the export instead fails behind Home with "No run is open." (12).
  - **Word geometry:** `MAX_W_EMU` assumes 1-inch margins, but docx-rs writes 3 cm margins (F14-1).
  - **Word metadata** is left at docx-rs defaults: author "unknown", dated 1970 (F14-2).
  - **"JPEG 90" makes the PDF larger for UI screenshots.** At 200 images: 53 MB with JPEG against 42 MB with PNG, at 2× the peak RSS. The Jira 413 fallback (`ExportOptions.jpeg`) assumes JPEG is smaller (F14-9).
  - **Memory:** a stamped export of 200 Retina images peaks at 1.1 GB RSS, and a JPEG export at 650 MB (F14-19).
  - **Image scale:** `scale = CONTENT_W / wp` always fills the width, so small images are magnified (F14-10).
  - **The disk check ignores the export's size.** It only asks whether the disk is "almost full": a 200-image export writes about 125 MB (both reports plus the originals) and is still allowed with 150 MB free.
- **Ideas:**
  - make Review inert during an export, or make the read-only commands async;
  - add progress events (stage, n/N);
  - choose PNG or JPEG per image, whichever is smaller;
  - stream renditions one image at a time.

### QA (functional, exploratory, basics checklist)
- **Works:**
  - G2 and Not run confirms appear before anything is written, and Cancel or Back writes nothing;
  - v2 is created next to v1, with the same stem;
  - E3 Trash and no-Trash prompts work;
  - a PDF-only export is labelled "Report (PDF)";
  - retry after a failure works (video).
- **Basics checklist:**
  - **No silent data loss: ✗.** Leaving Review during an export closes the run, and the export's outcome is shown on the wrong screen (F14-3).
  - **Confirm destructive actions: ✓.** But the destructive button gets the default focus (F14-5).
  - **An error message for every failure: ✓,** though not plain language (F14-4).
  - **Keyboard: ✓.**
  - **Screen reader: partial** (F14-6).
  - **Limits: ✓.** Path budget and token cleaning are covered by M13.
  - **Restart: ✓.** Marker recovery is tested.
- **Mock drift:**
  - the mock `reportName` has no extension and uses `_` between words, while the real one is `…_1441.pdf` with `-` (so 02 shows a stem the real app never shows);
  - mock export never fails, so error states were injected.
- **Missing tests:**
  - Home or Continue during an export;
  - Word image width against the page's text width;
  - Word core properties;
  - focus in the no-Trash prompt.

### Real users
- **New tester, day one:** finds Export, understands Done, and Open report works. They don't know where the Word file is, and the disk message makes them think capture is broken (13).
- **Senior tester:** wants to re-export quickly and sees Version 2. They miss a way to open the Word file to fix wording, and progress for big runs.
- **QA lead:**
  - consistent layout and the counts on the cover are good;
  - Word looks different from the PDF (Times 10 pt against Noto Sans 11 pt), so two reports from the same run look like two products (F14-14);
  - wants bookmarks to jump to the failed steps (F14-12).
- **IT admin:** OneDrive paths work, and the cloud-folder warning is covered elsewhere. A raw "Permission denied (os error 13)" for a locked share gives them nothing to act on (14b).
- **Developer reading the report:**
  - the Fail step is clear: Actual wraps under its label, and the error banner is visible in the screenshot;
  - text inside a full-screen Retina screenshot lands at about 5 pt on A4 portrait, so they must zoom (p5);
  - the region capture (p6) is easier to read than the full screen. That is a happy accident of the scaling, but it means scale varies between figures;
  - file names with UUIDs (`step-ffda3206-…_1.png`) don't map to step numbers without the checksum page.
- **Auditor:**
  - **good:** the checksum page lists SHA-256 per figure with file names; the run ID and generated time are in every footer; PDF/A-2b metadata is present;
  - **bad, Word file properties:** author "unknown" and created 1970-01-01 look like a tampered or broken file (F14-2);
  - **bad, accessibility:** both reports are untagged, with no alt text in Word (F14-13);
  - **bad, missing provenance:** no tool version on the page itself (it is only in the PDF Producer), and no manifest hash.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F14-1 | Word report: every full-width image is 15.9 cm in a 15.0 cm text column (docx-rs default 3 cm margins and `MAX_W_EMU` for 1-inch margins), so images run 0.9 cm into the right margin and can clip when printed | Dev reader, auditor, UI | H | S | Set the page margins explicitly (2.54 cm) in docx.rs, or derive `MAX_W_EMU` from the real margins (5 400 000 at 3 cm). Add a test that image width ≤ text width | Fix now |
| F14-2 | Word file properties are docx-rs defaults: creator "unknown", created and modified 1970-01-01, no title | Auditor, QA lead, IT | H | S | Set core props: title "TC-014 · …", creator (tester), created and modified (export time), subject (Jira key), and the app version. Match the PDF metadata | Fix now |
| F14-3 | During an export, Home, Continue and the step edits stay enabled. Their sync commands block the main thread on the engine lock, so the window freezes until the export ends. Clicking Home closes the run and Done flashes up out of context (mock: Home shows "No run is open.") | QA, Eng, new tester | H | S | While `export_run` or `export_trash_answer` is pending: disable the Review header buttons, make the cards inert, and set `aria-busy` on #review. Longer term, make read-only commands async | Fix now |
| F14-4 | Export errors use capture or raw text: low disk says "free space to keep capturing"; IO says "<path>: Permission denied (os error 13)"; checksum says "image images/step-<uuid>_2.png changed after capture…" (lower-case, UUID, no next step) | New tester, IT admin, UX writer | M | S | Export-specific copy with a next step: "Not enough disk space to export. Free about N MB, then click Export report again." · "Testmate can't write to <folder>. Choose another folder in Settings → Output and reports." · "Fig 3.2 (step 3) was changed after capture, so it can't go in the report. Remove it in Review to export the rest." | Fix now |
| F14-5 | The no-Trash prompt puts focus on the red **Delete** (permanent), so Enter deletes the older reports for good | UI, QA | M | S | Focus **Keep** when `hasTrash` is false; keep **Move to Trash** focused when it is true | Fix now |
| F14-6 | The Not run and no-screenshot confirms have no role or `aria-describedby`: a screen reader hears "Export anyway, button" without the reason | Accessibility | M | S | `role="alertdialog"` (or group) with `aria-labelledby` pointing at the text, and `aria-describedby` on the focused button, as #export-trash already does | Fix now |
| F14-7 | Done says "Report (Word and PDF)" next to one name (the real backend sends the .pdf name), and **Open report** opens only the PDF. The Word file can only be found through the folder | PO, senior tester | M | S | Show both file names; buttons **Open PDF** and **Open Word** (or Open report with a format menu). Needs `open_output {what:'docx'}` | Fix now |
| F14-8 | Done warnings (low disk, "?" glyphs) sit below **Back to Home**, after the actions | UI, new tester | M | S | Move #done-warning above the actions and give it `role="status"` | Fix now |
| F14-9 | "JPEG 90 (smaller files)" is not smaller for UI screenshots: the PDF is 3.3 MB against 2.7 MB at 10 images and 53 MB against 42 MB at 200, it is lossy, and it doubles the RSS. The Jira 413 fallback relies on it shrinking. The PRD says JPEG 85 | Eng, PO | M | S (copy) / M (per image) | Now: change the hint to "(lossy; smaller for photos, can be larger for screenshots)". Later: per image, keep whichever of PNG and JPEG is smaller, and make the 413 fallback check the size it gets | Fix now (copy) |
| F14-10 | Every image is scaled to the full width, whatever its size: a 700-px region shows about 2× larger than a full screen (p6 against p5), and small or 1× captures are upscaled and blur | Dev reader, auditor | M | S–M | Scale by logical pixels (px ÷ display scale) at one points-per-pixel rate, capped at the content width; never upscale. Same rule in pdf.rs and docx.rs | Later |
| F14-11 | No landscape page for wide screenshots (PRD Report layout), so text in a Retina full screen is about 5 pt on A4 portrait. A4 only, while the PRD says A4 or Letter by locale | Dev reader, PO | M | M | Landscape section or page for images wider than tall (about 7.6 pt text). Paper size from the locale, or a setting | Owner decision |
| F14-12 | No navigation: PDF has no outline or link annotations; Word has no heading styles, bookmarks or TOC. The PRD says the summary links to each step | QA lead, dev reader | M | M | PDF outline (Cover, Step N · Status, Checksums) plus link annotations on summary rows; Word Heading 1/2 styles plus bookmarks and hyperlinks | Later |
| F14-13 | Accessibility of the reports: PDF untagged and no /Lang (tags deferred in the PRD); Word images have no alt text and all share `docPr id="1"` | Accessibility, auditor | M | S (quick wins) | Now: Word `descr` = caption ("Fig 3.1 · step 3 · Fail"), unique docPr ids, PDF `/Lang`. Tagged PDF stays tier 2 | Fix now (quick wins) |
| F14-14 | Word report sets no font (empty `docDefaults`), so Word falls back to Times New Roman 10 pt. The PDF is Noto Sans 11 pt, so the two formats look like different products | QA lead, UI | L–M | S | Set `rPrDefault` (Noto Sans or Calibri, 11 pt) and spacing to match the PDF | Fix now |
| F14-15 | No progress or Cancel: only "Exporting…". 200 images take 0.7–0.9 s on an M5 Pro, but probably 5–10 s on a 4-core laptop with the stamp on | Senior tester, Eng | M | M | Progress events (stage plus n/N) shown in #review-msg, and an elapsed-time hint after 2 s | Later |
| F14-16 | Image files are named by full step UUID (`step-ffda3206-0df0-…_1.png`); a person can't map them to step numbers without the report | Dev reader, auditor | L | S | Owner: keep the stable ID (PRD) but add a short prefix, or list number → file in the manifest or README | Owner decision |
| F14-17 | PDF dc:description and Keywords are empty | Auditor, IT | L | S | Fill them with case ID, Jira key, overall result and run ID, for document-system search | Later |
| F14-18 | AC-M08.2 (API and console appendix as an export option, on by default) has no toggle; API calls print inline per step | PO | M | M | Owner: update the PRD to the inline design, or add the option to Settings or an export menu | Owner decision |
| F14-19 | Peak RSS 1.1 GB (stamp) or 650 MB (JPEG) for 200 Retina images: risky on 8 GB Windows laptops | Eng | L | M | Stream renditions to the writers one image at a time; free each one after it is embedded | Later |
| F14-20 | Free-space check ignores the export's own size (about 125 MB for 200 images) | Eng | L | S | Estimate originals plus 2× rendition bytes; refuse with the needed MB | Later |

## Metrics

- **UI, mock (port 4514):**
  - export click → Done: 51 ms light, 28 ms dark;
  - invokes for the main flow: one `export_run`, no polling during the export;
  - focus after Done: `done-title` (h1); after an error: `export`; on the G2 warning: `evidence-back`; on the Not run confirm: `confirm-ok`; on the Trash prompts: `trash-ok` in both cases.
- **Real backend:** release build, Apple M5 Pro, 15 cores. Demo Store PNGs at 2880×1800, each one made unique, 5 steps.

| Images | PNG export ms | Re-export ms | Peak RSS | Word | PDF | JPEG 90 export ms / PDF / RSS | Stamp on export ms / PDF / RSS |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 10 | 66 | 68 | 43 MB | 2.1 MB | 2.7 MB | 134–152 / 3.3 MB / 177 MB | 122 / 5.3 MB / 353 MB |
| 50 | 180 | 92 | 108 MB | 10.5 MB | 11.1 MB | 306 / 13.8 MB / 327 MB | 242 / 23.9 MB / 657 MB |
| 200 | 737 | 190 | 345 MB | 42.0 MB | 42.3 MB | 934 / 53.3 MB / 652 MB | 660 / 93.7 MB / 1.1 GB |

- **Demo report** (7 images, 5 steps, 9 pages): 94 ms; Word 1.34 MB, PDF 1.94 MB; v2 written next to v1 with the same stem.
- **Caveats:**
  - Chrome-encoded PNGs compress better than the app's own encoder. The stamped renditions are encoded by the app, which is why the stamped PDF is about 2.2× larger.
  - Word "JPEG" sizes at 50 and 200 images are deduplicated by docx-rs: the 5 source pictures re-encode to identical JPEGs. They are not a real saving.
- **Text size in the report:** a 1440-pt-wide screen on A4 portrait (483 pt content width) renders 15 px UI text at about 5.0 pt. A landscape page would give about 7.6 pt.

## Docs impact (Fix-now items)

| Item | Docs to change when fixed |
| --- | --- |
| F14-1 Word image width | USER-GUIDE §7 "What is in the report" (no text change unless margins are stated) · PRD Report layout (state page margins) · CHANGELOG Unreleased · test-plan (new unit test: image width ≤ text width) |
| F14-2 Word core properties | PRD Report layout (metadata line for Word and PDF) · CHANGELOG · test-plan (core.xml check in selftest/read_docx) |
| F14-3 Review inert during export | USER-GUIDE §7 (one line: "While the report is being written, Review is locked") · PRD SCR-04 states / D8 (new EC: leaving during export) · CHANGELOG · test-plan (UI test: Home/Continue disabled while export pending) |
| F14-4 Export error copy | USER-GUIDE §7 "If an export fails" and §12 Troubleshooting ("Disk almost full") · PRD D8 / copy table · ipc-contract (export_run error strings) · CHANGELOG · test-plan (mock error strings, ui-tests mock-backend.js) |
| F14-5 Keep focused on no-Trash prompt | USER-GUIDE §7 "Removed screenshots and older reports" (mention Keep is the default) · PRD E3 · CHANGELOG · test-plan (section-k focus test) |
| F14-6 Confirm roles | PRD Accessibility · CHANGELOG · test-plan (a11y assertions) |
| F14-7 Open PDF / Open Word | USER-GUIDE §7 Done button table and done.png screenshot · PRD SCR-06 · ipc-contract (`open_output` what: `docx`/`pdf`) · CHANGELOG · test-plan · mock-backend.js (`open_output`, reportName with extension) |
| F14-8 Done warning placement | USER-GUIDE §7 done.png if retaken · CHANGELOG · test-plan |
| F14-9 JPEG hint copy | USER-GUIDE §7 Formats and §11 Output and reports (hint text) · PRD Report layout ("JPEG quality 85" → 90, and size note) · CHANGELOG · settings-output.png screenshot |
| F14-13 Word alt text, unique ids, PDF /Lang | PRD Report layout / Accessibility ("PDF/UA deferred; alt text in Word") · CHANGELOG · test-plan (docx descr check) |
| F14-14 Word default font | PRD Report layout ("Type" line covers Word too) · USER-GUIDE §7 "What is in the report" (same look) · CHANGELOG |

No extension docs are affected.

## Pass 2 (independent)

Pass 2, 19 Dec 2026. This is the final review pass (owner rule: two passes). No item from pass 1 had been marked Fixed, and the export code has not changed since pass 1 (`docx.rs` 09:46, `pdf.rs` 10:16), so this pass re-checks the open items.

How pass 2 checked:
- **Fresh workspace copy** with its own scratch tests (`qa_p2f14_*`). These export real reports:
  - a Tamil / Arabic / CJK / emoji run with 1, 2 and 5 images per step, a 1440×15000 page and a 5120×1440 ultrawide image;
  - a 200-image bench, with the stamp, JPEG 90 and the formats each turned on or off, and the number of workers set by hand.
- **App-encoded test images.** The bench images were re-encoded with the app's own `capture::encode_png`, so they have the same compression as real captures.
- **What was opened:**
  - the `.docx` XML (`document.xml`, `styles.xml`, `settings.xml`, `core.xml`);
  - the PDF objects and XMP;
  - PDF pages rendered with PDFKit.
- **Mock UI probes** on port 4528 (`scratchpad/review/p2f14.js`): the real `glyphNotice` on Done, a double click with a slow backend, Esc while exporting, forced colours with reduced motion, Windows labels, and the accessibility tree.

### Verification of pass 1

| ID | Verdict | Evidence (pass 2) |
| --- | --- | --- |
| F14-1 | **Confirmed** | `pgMar` left and right are 1701 twips, so the text column is 15.0 cm, about 5 400 000 EMU. Every full-width `wp:extent` has `cx="5730000"`. The top margin is also 1985 twips (3.5 cm): these are docx-rs's Japanese Word defaults (see P2-4) |
| F14-2 | **Confirmed** | `core.xml`: `dc:creator` is "unknown" and created and modified are 1970-01-01T00:00:00Z. There is no `dc:title`, and `app.xml` is empty. Owner decision: title, created date, and author = the run's tester |
| F14-3 | **Confirmed** | `go_home`, `run_view` and `step_edit` are sync `#[tauri::command]`s that call `lock(&state)`, so they block the main thread while `export_run` holds the engine. Probe with a 600 ms export: `#export` is disabled with `aria-busy`, but Back, Continue, ✎, the Result menus, Remove and "＋ Add a step here" all stay enabled. Esc does nothing |
| F14-4 | **Confirmed** | `check_space` returns `AppError::DiskFull`, whose text is "free space to keep capturing" (session/tests.rs:403) |
| F14-5 | **Confirmed** | `askTrash()` always focuses `#trash-ok`, which is the red "Delete" when `hasTrash` is false |
| F14-6 | **Confirmed** | `#export-confirm` and `#export-evidence` have no role and no aria-labelledby. `#export-trash` has `role="group"` |
| F14-7 | **Confirmed** | `output_of` picks the PDF whenever it exists. The real Done screen shows "Report (Word and PDF)" next to the `.pdf` name only (accessibility tree: `term: Report (Word and PDF)`, `definition: …1441.pdf`) |
| F14-8 | **Confirmed** | `#done-warning` is a plain `<p>` after Back to Home, with no `role` and no `aria-live` |
| F14-9 | **Wrong in part (re-rated M→L)** | Pass 1 fed Chrome/ffmpeg PNGs, which compress about 2.2× better than the app's encoder (image 0.25 `CompressionType::Fast`). With app-encoded originals, 200 images give a **PNG PDF of 90.4 MB and a JPEG 90 PDF of 53.3 MB, so JPEG is 41 % smaller**. Per image, JPEG is still larger for flat pages (171 KB PNG against 267 KB JPEG) and much smaller for busy ones (1.22 MB against 362 KB). "Smaller files" is mostly true, and the Jira 413 fallback mostly works. Pass 1's proposed hint, "(can be larger for screenshots)", would mislead. Keep the per-image smaller-of rule (Later) and change the hint to "JPEG 90 (smaller files, some loss of detail)" |
| F14-10 | **Confirmed** | `scale = CONTENT_W / wp` in pdf.rs and `w = MAX_W_EMU` in docx.rs: every image fills the width |
| F14-11 | **Confirmed; owner decided** | Every page is `PdfPage::new(Mm(210.0), Mm(297.0))` and `pgSz` is 11906×16838. Owner: landscape pages for wide screenshots automatically, and paper size A4 or Letter as a setting (default by locale). Now a build item (see the Fix-now list) |
| F14-12 | **Confirmed** | No `/Outlines`, every page has `/Annots[]`, and there are 0 `w:pStyle` in document.xml |
| F14-13 | **Confirmed** | Every `wp:docPr` is `id="1" name="Figure"`, none has `descr`, and the PDF has no `/StructTreeRoot`, `/MarkInfo` or `/Lang` |
| F14-14 | **Confirmed** | `styles.xml` has an empty `docDefaults` and only the "Normal" style. P2-4 widens this item |
| F14-15 | **Confirmed** | No progress events. Stamped 200-image exports take 0.7 s with 8 workers and 3.0 s with 1 |
| F14-16 | **Confirmed; owner decided** | Files are named `images/step-<uuid>_K.png` (naming.rs `image_name`). Owner: a short readable prefix, for example `step-03_fig-1.2_<short-id>.png` |
| F14-17 | **Confirmed** | `<dc:description>` is empty, and `/Subject()/Keywords()` are empty |
| F14-18 | **Confirmed; owner decided** | Owner: change AC-M08.2 in the PRD to the inline design (toggle Later). This is a docs-only fix |
| F14-19 | **Underrated (L→M); root cause below** | With app-encoded originals, a plain PNG export of 200 images already peaks at **556 MB**. With the stamp it peaks at **1.03 GB**, and with stamp + JPEG at 0.99 GB. On a 5K screen the per-worker buffers are about 2.8× larger. While this runs, the main thread is frozen (F14-3) |
| F14-20 | **Confirmed** | `check_space` only takes the `space_verdict` of the folder. It does not take the export's size into account |

Counts: 17 confirmed (3 of them now owner-decided), 1 wrong in part (F14-9, re-rated down), 1 underrated (F14-19), 0 overrated otherwise.

### Why the stamped export takes about 1 GB (F14-19)

Measured peak RSS, 200 images of 2880×1800, release build, M5 Pro, app-encoded originals unless noted:

| Run | Peak RSS | Export ms | PDF | Word |
| --- | --- | --- | --- | --- |
| PNG, both formats | 556 MB | 775 | 90.4 MB | 90.0 MB |
| PNG, Chrome-encoded originals: Word only / PDF only / both | 151 / 207 / 253 MB | 812 / 757 / 743 | 42.3 MB | 42.0 MB |
| JPEG 90 | 619 MB | 975 | 53.3 MB | (deduplicated) |
| Stamp, 8 workers (default) | **1 027 MB** | 690 | 93.7 MB | (deduplicated) |
| Stamp, 4 / 2 / 1 workers | 801 / 673 / 563 MB | 1357 / 2291 / 2999 | 93.7 MB | (deduplicated) |
| Stamp, PDF only / Word only (Chrome-encoded originals) | 956 / 769 MB | — | — | — |

There are three causes, and they add up:
1. **Up to 8 stamp workers, each holding about 4 full-frame buffers at once.** `rendition()` runs `decode_png` (RGB, 15.5 MB), then `.to_rgba8()` (+20.7 MB). `stamp::draw` in the default `Below` position allocates a new, taller canvas (+21 MB). Then `encode_png` converts back to RGB (+15.5 MB). That is about 55–70 MB per worker, and about 450 MB at 8 workers. Going from 8 workers to 1 saves 464 MB.
2. **Every image is in memory 4–5 times until both reports are written:**
   - `originals` stays alive until after the writers, even though stamped renditions no longer share it;
   - the `Renditions` map;
   - docx.rs `rd.png.to_vec()` for each `Pic`, plus docx-rs's build and zip buffers;
   - pdf.rs `png_parts` copies the IDAT into a new `Vec`, and printpdf's `save` builds the whole file in memory;
   - Word and PDF are rendered at the same time;
   - both finished byte buffers are held before either is written.
   
   With no stamp this is about 6× the image bytes (42 MB of images gives 253 MB).
3. **JPEG mode copies more.** `Rendition.jpeg` is kept, `j.clone()` goes into Word, `jpeg.to_vec()` goes into the PDF, and `name_jpeg_media` unzips and rezips the whole `.docx` in memory.

Fix, in two steps:
- **Fix now (S):** draw the stamp on the RGB8 buffer in place. For `Below`, decode into the final canvas once and drop `to_rgba8` and the RGB round trip. Set the worker count from a memory budget, about `min(cores, 256 MB / (w·h·3·2))`. Drop each original as soon as it is copied when a stamp is on. Expected peak: about 450–550 MB.
- **Later (M):**
  - write the Word media straight into the zip stream from the shared `Arc`s (the zip post-process already exists);
  - render PDF then Word one after the other when the image bytes pass a budget;
  - stream the PDF to the file.

### New findings (pass 1 missed these)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **The glyph notice is a wall of text with developer wording.** A real Tamil/Arabic/CJK run gives **12 repeated sentences** ("Some characters in step 0 (title)… step 0 (tester)… step 4 (expected)…"). "Step 0" means the cover, the field names are internal ("step text"), and the `<p>` has no role or live region, so a screen reader is not told. At 200 % zoom it fills the whole screen (pass2-done-glyphs-real-*.png) | New tester, UX writer, accessibility | M | S | One line: `The PDF can't show some characters (cover; steps 1–4) and prints "?" instead. The Word report shows them.` Say "cover" instead of step 0, group the steps into ranges, and put it in the warning slot above the actions with `role="status"` (F14-8) | Fix now |
| P2-2 | **The stamp makes the export peak at about 1 GB, and memory grows with the number of cores** (root cause above). The bigger the screen, the worse it gets: 5K buffers are 59 MB each | Eng, IT (8 GB Windows laptops) | M | S (quick part) | RGB stamp in place, worker count from a memory budget, drop originals early. Streaming comes later | Fix now (quick part) · Later (streaming) |
| P2-3 | **Very tall images are unreadable, and the step heading is left alone on a page.** A 1440×15000 page becomes a **2.0 cm-wide strip** in both formats: Word `cx=729600`, about 46 pt in the PDF. Because the image is sized to a full empty page, `ensure()` pushes it to the next page, so "Step 4 · Pass" sits on a page that is otherwise empty (pass2-pdf-tall-and-wide.png). Full-page capture is planned (S7, 20 000 px pages), and imported files can be any height | Developer reader, auditor | M | S (now) · M (slicing) | **Now:** cap the image height at the space left under the step heading on a new page, so the heading and the first image stay together. **Later, with full-page capture:** split tall images into page-height parts ("Fig 4.1 (part 2 of 6)"). This needs no new image bytes: in the PDF, draw the same XObject under a clip; in Word, use `a:srcRect` cropping | Fix now (cap) · Later (slicing) |
| P2-4 | **The Word file carries docx-rs's Japanese Word defaults:** top margin 3.5 cm (1985), sides 3 cm, `defaultTabStop` 840, and the compat flags `useFELayout` and `balanceSingleByteDoubleByteWidth`. The last one changes how Latin text is spaced in Word. So the Word page differs from the PDF page and from a normal Word document | QA lead, UI | L–M | S | Set the page explicitly: A4 or Letter from the new paper setting, 2.54 cm margins, `MAX_W_EMU` and `MAX_H_EMU` derived from them. Drop the East Asian compat flags and use a 1.27 cm tab. Do it with F14-1 and F14-14 in one change | Fix now (with F14-1) |
| P2-5 | **The PDF prints "?" for Tamil, Devanagari, Arabic, CJK and emoji.** Noto Sans covers only Latin, Greek and Cyrillic, and there is no shaping or bidi. Yet EC-2.08 ("Non-Latin text, emoji, right-to-left text: shown and exported correctly", P1) and EC-8.07 ("Fonts embedded so the PDF reads the same on every machine", P1) promise it. The real cover reads "TC-900 · ???????????? ?????? — ??? ???? — ?????" and "Tester: ???? ??????" (pass2-pdf-nonlatin-cover.png). Bundling fonts alone is not enough: Tamil and Devanagari need reordering, and Arabic needs joining and RTL | PO, QA lead, real users in India, the Middle East and East Asia | H | L | printpdf 0.13 already accepts shaped text (`TextItem::GlyphIds`). Add rustybuzz shaping and unicode-bidi line ordering, with fallback fonts per script: bundle Noto Sans Tamil and Devanagari (about 100 KB each) and Noto Naskh Arabic, and take CJK from the system (PingFang or Hiragino, Yu Gothic or Microsoft YaHei), subset at export. Or else change EC-2.08 and EC-8.07 to "Word shows them; the PDF prints ? and says where" | Owner decision |
| P2-6 | **Every PDF embeds both fonts whole: 621 + 631 KB, or 637 KB compressed.** printpdf subsets fonts only with its `text_layout` feature, which is off. A 1-image report is about half font | Eng, Jira upload size | L | S–M | Subset the two TTFs before `add_font` with a small subsetter that keeps glyph IDs, or enable subsetting if its binary cost is acceptable (memory pdfa-preflight-binary-cost) | Later |
| P2-7 | **Report names can pass 255 bytes.** The title token is capped at 80 *code points*, and a non-Latin character takes 3 bytes. A 100-character Tamil title gave a 258-byte `.pdf` name (262 with `_v10`). APFS accepted it, but ext4, many NAS SMB shares and some zip tools cap a name at 255 bytes, so the export fails with a raw OS error | IT admin, non-Latin users | L | S | Cap the stem by UTF-8 bytes as well (for example ≤ 200 bytes before the suffix), cutting at a grapheme boundary | Later |
| P2-8 | **Mixed-direction report names are reordered on Done:** the Arabic part of the name and its hyphens appear in a different order from the file on disk | Arabic users | L | S | Show names and paths in `<bdi dir="ltr">` with `unicode-bidi: isolate` | Later |
| P2-9 | **Reports are about 2.1× larger than they need to be:** captures use image 0.25's fastest PNG compression (a 2880×1800 page is 1.22 MB, against 510 KB from ffmpeg), and the report embeds those bytes as they are | Eng, Jira upload | L | M | Measure first. Re-compressing the PDF/Word renditions at level 6 on the export workers would halve the report size (originals stay byte-identical). Or encode captures at level 6 off the hot path | Later |
| P2-10 | In forced colours (Windows high contrast) `#done-warning` loses its box, so the warning no longer stands apart from the hint text (pass2-done-forced-colors.png) | Accessibility | L | S | `@media (forced-colors: active) { .note.warn { border: 1px solid CanvasText; } }` | Later |

Checked and fine in pass 2:
- a double click on Export sends one `export_run` (the `act()` guard plus `disabled`);
- `#review-msg` "Exporting…" is `aria-live="polite"`;
- the Done labels are the same on Windows and Mac;
- PDF/A-2b XMP (`pdfaid:part 2`, `conformance B`), the sRGB OutputIntent and `/ToUnicode` are present;
- the PDF Title and Author keep the non-Latin text correctly;
- the Word file keeps all non-Latin text, so the Word report is the readable one today;
- with 1, 2 and 5 images per step, the PDF places 1 image under the step heading and then 2 per page, and the caption always stays with its image.

### Updated top 5

1. **F14-1 + P2-4:** Word page geometry. Images run into the margin, and the page carries Japanese defaults. **Fix now.**
2. **F14-3:** Review stays live and the main thread freezes during an export. **Fix now.**
3. **P2-5:** the PDF shows "?" for Tamil, Devanagari, Arabic, CJK and emoji, which goes against the P1 cases EC-2.08 and EC-8.07. **Owner decision.**
4. **F14-2:** Word properties "unknown" and 1970, with the content now decided. **Fix now.**
5. **F14-7:** the Word file can't be opened from Done. **Fix now.**

### Docs impact (new and decided Fix-now items)

| Item | Docs to change when fixed |
| --- | --- |
| P2-1 Glyph notice copy | USER-GUIDE §7 (the glyph notice line and screenshot) · PRD K1 copy `pdf.glyph` · CHANGELOG · test-plan (ui-tests: one grouped line, "cover", `role="status"`) · mock-backend.js (`glyphNotice` with step 0) |
| P2-2 Stamp memory quick fix | docs/dev perf notes (peak RSS table: 200 images, stamp) · CHANGELOG · test-plan (bench: peak RSS budget with the stamp on) |
| P2-3 Heading and first image together | PRD Report layout ("A step starts on a new page rather than split an image": add "the first image fits under the step heading") · CHANGELOG · test-plan (unit: tall image on the same page as its heading) |
| P2-4 Word page setup | PRD Report layout (margins for both formats) · CHANGELOG · test-plan (`read_docx` check: `pgMar`, no East Asian compat flags) |
| F14-11 Landscape and paper setting (decided) | PRD Report layout and Settings → Output and reports (paper A4/Letter, default by locale) · USER-GUIDE §7 and §11 (new setting, screenshot) · ipc-contract (settings key, for example `paperSize`) · docs/dev/naming.md not affected · CHANGELOG · test-plan |
| F14-16 Image file names (decided) | PRD Configuration / folder layout · USER-GUIDE §7 "What is in the folder" · docs/dev/naming.md (`image_name`) · manifest and verify notes in ipc-contract · CHANGELOG · test-plan (naming unit tests, Verify on old and new names) |
| F14-18 AC-M08.2 (decided) | PRD M8 row: "API calls and console excerpts print inline in each step; an option to leave them out is Later" · CHANGELOG (docs) |
| F14-9 Hint copy (corrected) | USER-GUIDE §11 (hint text) · PRD Report layout (JPEG 90, "usually smaller; per image smaller-of is Later") · settings-output screenshot |

### Final ranked Fix-now list (for the fixers)

| # | Item | Effort | Note |
| --- | --- | --- | --- |
| 1 | F14-1 + P2-4: Word page setup (explicit margins from the paper setting, image size derived from them, no East Asian compat flags) | S | Add a test: image `cx` ≤ text width |
| 2 | F14-3: Review inert while `export_run` / `export_trash_answer` is pending | S | Disable Back, Continue, the cards and the menus; Esc does nothing |
| 3 | F14-2: Word core properties: title, created and modified (export time), creator = the run's tester | S | Owner decided; nothing else personal |
| 4 | F14-7: show both names; Open PDF and Open Word (`open_output {what:'pdf'/'docx'}`) | S | Mock `reportName` with its extension |
| 5 | F14-11: landscape page for wide images; paper A4/Letter setting, default by locale | M | Owner decided; one page-size helper for both writers |
| 6 | F14-4: export-specific error copy (disk, permission, checksum as "Fig 3.2 (step 3)") | S | |
| 7 | P2-1 + F14-8: one grouped glyph line above the actions, `role="status"` | S | |
| 8 | F14-5: focus Keep on the no-Trash prompt | S | |
| 9 | F14-6: roles and descriptions on the Not run and no-screenshot confirms | S | |
| 10 | F14-14: Word default font and size matching the PDF (Noto Sans or Calibri 11 pt) | S | |
| 11 | F14-13 quick wins: Word alt text (`descr` = caption), unique `docPr` ids, PDF `/Lang` | S | |
| 12 | P2-3: cap the image height so the step heading and the first image share a page | S | |
| 13 | P2-2: stamp memory quick fix (RGB in place, worker count from a memory budget, drop originals early) | S | Target ≤ 550 MB at 200 Retina images |
| 14 | F14-16: image files `step-03_fig-1.2_<short-id>.png` | S–M | Owner decided; Verify and the manifest must accept the old names |
| 15 | F14-18: PRD AC-M08.2 to the inline design | S (docs) | Owner decided |
| 16 | F14-9: hint "JPEG 90 (smaller files, some loss of detail)" | S (copy) | The per-image smaller-of rule stays Later |

New pass-2 screenshots: [pass2-done-glyphs-real-light.png](F14/pass2-done-glyphs-real-light.png) · [pass2-done-glyphs-real-dark.png](F14/pass2-done-glyphs-real-dark.png) · [pass2-done-glyphs-real-200pct.png](F14/pass2-done-glyphs-real-200pct.png) · [pass2-done-forced-colors.png](F14/pass2-done-forced-colors.png) · [pass2-pdf-nonlatin-cover.png](F14/pass2-pdf-nonlatin-cover.png) · [pass2-pdf-tall-and-wide.png](F14/pass2-pdf-tall-and-wide.png)

## Fix status: backend (19 Dec 2026)

Backend Fix-now items are fixed (code in `crates/testmate-desktop/src/export/`, `session.rs` export path, `settings.rs`, `testmate-core/src/naming.rs`; tests in test-plan "F14 export review fixes, backend"). UI items are listed for the UI batch.

| # | Item | Status |
| --- | --- | --- |
| 1 | F14-1 + P2-4 Word page setup | **Fixed.** Page from the paper setting, 2 cm margins (1120 twips) in both formats, image size derived from the real text column (★ test: `cx` ≤ text width), East Asian compat flags removed, 1.27 cm tab |
| 2 | F14-3 Review inert during export | UI batch |
| 3 | F14-2 Word core properties | **Fixed.** Title, creator = tester, created/modified = export time (UTC); nothing else |
| 4 | F14-7 Open PDF / Open Word | UI batch (backend: `ExportView` already carries `docx` and `pdf` names internally; `open_output {what:'docx'|'pdf'}` to be added with the UI change) |
| 5 | F14-11 Landscape + paper setting | **Fixed.** `paperSize: auto|a4|letter` (project-file key too); a step with an image wider than 1.4 : 1 gets landscape pages in both formats. Settings control: UI batch |
| 6 | F14-4 Export error copy | **Fixed.** Disk ("Free about N MB…", checked up front from the run's size, so F14-20 is fixed too), permission/read-only ("Choose another folder in Settings → Output and reports."), checksum ("Fig 3.2 (step 3) was changed after capture…") |
| 7 | P2-1 + F14-8 Glyph line | Backend part **fixed** (P2-5 PO decision): new `glyphWarning`, one plain line. Placement, `role="status"` and using `glyphWarning` instead of per-field sentences: UI batch |
| 8 | F14-5 Keep focused on no-Trash prompt | UI batch |
| 9 | F14-6 Confirm roles | UI batch |
| 10 | F14-14 Word default font | **Fixed.** Calibri 11 pt in `docDefaults` |
| 11 | F14-13 quick wins | **Fixed** for Word (unique `docPr` ids, `descr` = caption · step · status). PDF `/Lang`: printpdf 0.13 has no field for it; Later with tagging |
| 12 | P2-3 Heading with first image | **Fixed** in both formats (shrink to fit under the step text unless that halves it). Slicing tall images: Later |
| 13 | P2-2 Stamp memory quick fix | **Fixed.** Stamp drawn in place on RGB/RGBA (decoded straight into the taller canvas for Below), workers from a 256 MB budget, originals dropped once copied and rendered, JPEG made from the stamped pixels. 200 Retina images: stamp 1.11 GB → 732 MB, JPEG 681 → 373 MB, PNG unchanged (370 → 388 MB, noise); times equal or faster. The rest (Word media from shared buffers, sequential writers, streamed PDF) is Later |
| 14 | F14-16 Image file names | **Fixed** at capture: `images/step-03_fig-3.2_<8 hex>.png`. Chosen at capture (not export) so `Evidence.file`, the manifest, Verify and Jira stay one name; old runs keep their names |
| 15 | F14-18 AC-M08.2 | **Fixed** (PRD) |
| 16 | F14-9 JPEG hint | Backend: JPEG kept per image only when smaller (pulled forward from Later; 200-image PDF 53 → 33 MB). Hint copy "JPEG 90 (smaller files, some loss of detail)": UI batch |
| — | P2-5 non-Latin PDF | PRD EC-2.08 / EC-8.07 / Report layout "Type" updated to the PO decision; scripts in the PDF are Later |

New report pages (real backend, demo run, A4): [fix-report-pdf-p5-fail-step-landscape.png](F14/fix-report-pdf-p5-fail-step-landscape.png) (wide step on a landscape page, image sized to share the page with the heading) · [fix-report-pdf-p3-tall-on-landscape.png](F14/fix-report-pdf-p3-tall-on-landscape.png) (tall second image of a landscape step).

**IPC changes for the UI batch:** `SettingsView.paperSize` (`auto|a4|letter`); `ExportView.glyphWarning` (string or null); new export error strings (ipc-contract). Mock (`ui-tests/tests/mock-backend.js`) needs `paperSize: 'auto'`, `glyphWarning`, and the new error strings.

## Screen batch B fix status: UI (19 Dec 2026)

| # | Item | Status |
| --- | --- | --- |
| 2 | F14-3 Review inert during export | **Fixed.** Header buttons off, cards inert, `aria-busy` while `export_run` or the Trash question runs. |
| 4 | F14-7 Open PDF / Open Word | **Fixed.** `ExportView.docxName`/`pdfName`, `open_output {what:'docx'|'pdf'}`; Done lists both names. |
| 5 | F14-11 Paper size control | **Fixed.** Settings → Output: Paper size (Automatic, A4, Letter). |
| 7 | P2-1 + F14-8 Glyph line | **Fixed.** `#done-warning` above the actions, `role="status"`, `glyphWarning` plus "Where: cover; steps 1–3." |
| 8 | F14-5 Keep focused on no-Trash prompt | **Fixed.** |
| 9 | F14-6 Confirm roles | **Fixed.** `role="group"`, `aria-labelledby`, buttons described by the question. |
| 16 | F14-9 JPEG hint | **Fixed.** "JPEG 90 (smaller files, some loss of detail)". |

Tests: `batch-b-screens.spec.js` "F14 Export and Done" (★), `review-export.spec.js`. Guide: `guide/images/done.png`, `guide/images/settings-output.png`, `guide/videos/F14-export-main.*`.

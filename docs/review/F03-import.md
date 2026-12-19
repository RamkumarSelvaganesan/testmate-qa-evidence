# F03 Import test cases: 5-persona review

**Feature:** PRD M1 (AC-M01.1–N2, edge cases EC-2.01–2.13), Run setup case list (SCR-02), project `testmate.yml` trust prompt (spec J5).
**Reviewed:** 19 Dec 2026, mock UI (Playwright, Chrome, port 4493) plus a real Rust import bench on `testmate-core` (no code changed).

**Summary.** Importing is the first thing a scripted tester does, and it is fast: 5,000 Excel rows parse in 6 ms and 50,000 rows in 60 ms, about 50 times inside the PRD target. The weak points are the files real teams actually have. A CSV saved by Excel in Europe (`;`) or on Windows (ANSI or UTF-16) is refused as a whole. Excel numbers lose their display format (`007` becomes `7`, a date becomes `45658`). Error messages point to a column-mapping dialog that does not exist. At the 720 px minimum width the case list is unreadable.

![Import: open TC-014.csv, trust the project testmate.yml, pick the case, start the run](F03/F03-import-main.gif)

[Watch the full video (MP4)](F03/F03-import-main.mp4) · [Bad rows video (MP4)](F03/F03-import-bad-rows.mp4)

<video controls width="800" src="F03/F03-import-main.mp4"></video>

## Screenshots

| State | File |
| --- | --- |
| Home: "Open a test case file" card (light / dark) | [01-home-open-light.png](F03/01-home-open-light.png) · [dark](F03/01-home-open-dark.png) |
| Run setup after opening TC-014.csv, Start disabled | [02-setup-tc014-light.png](F03/02-setup-tc014-light.png) · [dark](F03/02-setup-tc014-dark.png) |
| Case picked: Start run enabled, Jira key filled from the file | [03-case-picked-light.png](F03/03-case-picked-light.png) · [dark](F03/03-case-picked-dark.png) |
| TC-bad-rows.csv: Rows skipped panel and 3 good cases | [04-bad-rows-light.png](F03/04-bad-rows-light.png) · [dark](F03/04-bad-rows-dark.png) |
| testmate.yml trust prompt (ignored keys and a typo key) | [05-trust-prompt-light.png](F03/05-trust-prompt-light.png) · [dark](F03/05-trust-prompt-dark.png) |
| Windows platform: same screen, no difference | [06-bad-rows-win-light.png](F03/06-bad-rows-win-light.png) |
| After "Ignore it": back to Run setup with no confirmation | [07-after-ignore.png](F03/07-after-ignore.png) |
| Markup in titles and reasons shown as text (escaped, nothing ran) | [08-xss-escaped.png](F03/08-xss-escaped.png) |
| File with no cases | [09-no-cases.png](F03/09-no-cases.png) |
| Error: missing Title column (same for `;` CSV and a header on row 2) | [10-error-missing-column.png](F03/10-error-missing-column.png) · [dark](F03/14-error-missing-column-dark.png) |
| Error: legacy .xls | [11-error-xls.png](F03/11-error-xls.png) |
| Error: Latin-1 / UTF-16 CSV | [12-error-encoding.png](F03/12-error-encoding.png) |
| Error: password-protected .xlsx (real backend text) | [13-error-password.png](F03/13-error-password.png) |
| 40 skipped rows push the case list off screen | [15-many-bad-rows.png](F03/15-many-bad-rows.png) |
| Long case title | [16-long-title.png](F03/16-long-title.png) |
| 1,000 cases: no search or filter | [17-1000-cases.png](F03/17-1000-cases.png) |
| 10,000 cases, scrolled to the end: Start run is far away | [18-10000-cases-end.png](F03/18-10000-cases-end.png) |
| Keyboard focus on Open test cases… | [19-focus-open-button.png](F03/19-focus-open-button.png) |
| Arrow keys in the case radio group | [20-keyboard-case-radio.png](F03/20-keyboard-case-radio.png) |
| 720 px minimum width: titles break into 4-letter columns | [21-min-width-720.png](F03/21-min-width-720.png) |
| Slow import (3 s): only the button greys out | [22-import-in-progress.png](F03/22-import-in-progress.png) |

The error screens use the exact strings the Rust importer returned in the bench (below), injected into the mock.

## Persona findings

### Product owner (PM, team lead)
- **Works:** one click from Home to a case list; good rows still load when some are bad (AC-M01.N1); the Jira key comes from the file; the trust prompt keeps a shared file from silently changing settings. Speed is far inside the target.
- **Problems:**
  - Several P0/P1 edge cases from PRD D2 are not built, while the status table says "M1 Import | Done":
    - EC-2.04 column mapping;
    - EC-2.02 sheet choice (only the first sheet is read, silently);
    - EC-2.03 header row not on row 1;
    - EC-2.07 `;` separator and encodings;
    - EC-2.10 displayed text (AC-M01.3, P0);
    - EC-2.05 duplicate IDs (dropped, not suffixed);
    - EC-2.12 search and cancel.
  - A team whose Excel uses `;` or ANSI CSV cannot start at all ([10](F03/10-error-missing-column.png), [12](F03/12-error-encoding.png)).
- **Ideas:** mark M1 as "Done: core; D2 gaps open" in the PRD. Treat the "first file fails" path as the top churn risk: a failed import on day one loses the user.

### UI designer (visual, UX writer, accessibility)
- **Works:** a clean two-column layout; dark mode is consistent ([04 dark](F03/04-bad-rows-dark.png)); case ID in bold with the step count on the right; long titles wrap without overlap at 920 px ([16](F03/16-long-title.png)); escaped text.
- **Problems:**
  - At 720 px the case title column collapses to about 4 characters and words break mid-letter ([21](F03/21-min-width-720.png)).
  - The Rows skipped panel uses the error red even though the import succeeded. It has no count and no folding (SCR-02 says "folded panel"). With 40 rows it fills the screen ([15](F03/15-many-bad-rows.png)).
  - Errors start in lower case and show no file name. They also contain parser jargon ("CSV parse error: record 1 … byte: 19", "Zip error … EOCD") and point to a "column mapping dialog" that does not exist ([10](F03/10-error-missing-column.png), [12](F03/12-error-encoding.png), [13](F03/13-error-password.png)).
  - The .xls message says "save as" twice ([11](F03/11-error-xls.png)).
  - The "No test cases were found" state gives no reason and no next step ([09](F03/09-no-cases.png)).
  - The Rows skipped panel has no live region, so a screen reader hears only the heading. Focus goes to the heading, which is good.
  - After Trust or Ignore, nothing confirms the choice ([07](F03/07-after-ignore.png)).
- **Ideas:**
  - Use an amber "2 rows skipped · Show" disclosure.
  - Give errors one shape: "TC-014.csv: no Title column. Found: ID, Name, Step. Rename one header to Title and open the file again."
  - Make the Start run bar sticky.

### Engineer (frontend, backend, performance, security)
- **Works:**
  - Parsing is fast and linear (see Metrics).
  - Formulas stay as text and macros never run.
  - The file dialog and parsing run in `spawn_blocking`.
  - All text is escaped (no `__pwned` in [08](F03/08-xss-escaped.png)).
  - `testmate.yml` can only set allowed keys.
- **Problems:**
  - Encoding: `from_csv` uses UTF-8 `StringRecord`s, so one non-UTF-8 byte fails the whole file. There is no BOM-based UTF-16 support and no delimiter sniffing (`testmate-qa-evidence/crates/testmate-core/src/import.rs:286`).
  - Excel: the `text` closure prints `Data::Float` and `DateTime` raw and ignores number formats: `007` (format `000`) becomes `7`, 1 Jan 2025 becomes `45658`, 15% becomes `0.15` (`testmate-qa-evidence/crates/testmate-core/src/import.rs:323`).
  - Password-protected .xlsx files are OLE/CFB containers, not zip, so the `password` branch never matches and the user gets "Zip error: invalid Zip archive" (`testmate-qa-evidence/crates/testmate-core/src/import.rs:309`). This was simulated with a CFB header file; confirm with a real protected workbook.
  - The file is read and parsed while the AppState mutex is held (`lock(&state).import_file(&path)` in `testmate-qa-evidence/crates/testmate-desktop/src/commands/run.rs:23`). A slow network drive would freeze every other command.
  - The UI renders every case as DOM: 10,000 cases make 50,000 nodes and take 229 ms to paint. That is fine today but has no headroom.
- **Ideas:**
  - Use `encoding_rs` to detect BOMs, fall back to Windows-1252, and sniff `,`/`;`/tab from the header line.
  - Read cells through calamine's number format and the `as_datetime` helper.
  - Check the CFB magic bytes `D0 CF 11 E0` before opening the zip.
  - Read and parse outside the lock.
  - Show only the first 200 cases plus a search box.

### QA (functional, exploratory, basics checklist)
- **Works:**
  - Bad rows show the row number and reason, and the good rows load.
  - The .xls refusal works.
  - Duplicate IDs are reported.
  - XSS inputs are inert.
  - Keyboard use: Enter opens the file, 2 Tabs reach the case radios and arrow keys move between them ([20](F03/20-keyboard-case-radio.png)).
  - Focus goes to the screen title after import and returns there after the trust dialog.
- **Problems (bench files in the Metrics table):**
  - `dup-ids.csv` (`TC-01` used again later): every row of the second block is listed as a bad row and dropped. EC-2.05 says load both and suffix the second one.
  - `semicolon.csv` and `header-row-2.csv` both fail with "required column not found: Title".
  - `notes.md`: ordinary prose lines are listed as bad rows, which is noisy for real Markdown.
  - The CSV row number is the record index + 2, so it is off when a quoted cell contains a line break.
  - **Basics:**
    - There is no limit and no folding on the bad-row list.
    - There is no empty-state guidance.
    - Neither the mock nor the UI tests cover a single import *error* scenario (mock `importView` has no error key).
- **Ideas:**
  - Add mock `importError` scenarios.
  - Add a property test: any CSV saved by Excel (UTF-8 BOM, ANSI, UTF-16, `;`) imports.

### Real users
- **New tester (day one):** "I saved my sheet as CSV from Excel and it said *invalid utf-8 in field 1 near byte index 3*." That tester is lost. Sample files help, but the error doesn't link to them.
- **Senior tester:** wants search across 1,000 cases ([17](F03/17-1000-cases.png)), priority shown, and the last file remembered.
- **QA lead:** needs a column mapping once per project (EC-2.04, saved to `testmate.yml`), not a request that every team rename its headers. The trust prompt is clear and shows ignored keys and typos ([05](F03/05-trust-prompt-light.png)).
- **IT admin:** satisfied that the project file cannot change Jira or masking settings.
- **Developer reading the report / auditor:** `Test Data` showing `45658` instead of `1/1/2025`, or `7` instead of `007`, makes the evidence disagree with the source sheet. That is an audit finding.

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F03-1 | Non-UTF-8 CSV (Excel ANSI or UTF-16 "Unicode text") is refused as a whole with parser jargon ([12](F03/12-error-encoding.png)) | Eng, QA, new tester | H | S | Detect the BOM (UTF-8/16), fall back to Windows-1252 with `encoding_rs`; never fail the whole file on one cell | Fix now · **Fixed** (backend) |
| F03-2 | `;`-separated CSV (European Excel) fails as "required column not found" | PO, QA, new tester | H | S | Sniff `,` `;` tab from the header line (EC-2.07) | Fix now · **Fixed** (backend) |
| F03-3 | Excel display text lost: `007`→`7`, date→`45658`, 15%→`0.15` (AC-M01.3, P0); the guide's "007 stays 007" claim is wrong | Eng, auditor, dev reader | H | M | Format numbers by their numFmt (en-US), dates as `as_datetime`; add unit tests per format | Fix now · **Fixed** (backend) |
| F03-4 | Missing-column error points to a column-mapping dialog that does not exist; lower case; no file name or found headers ([10](F03/10-error-missing-column.png)) | UX writer, new tester | H | S | "TC.csv: no Title column. Found: ID, Name, Step. Rename one header to Title (or Test Case, Scenario) and open the file again." | Fix now · **Fixed** (backend wording; mapping dialog in UI batch) |
| F03-5 | Case list unreadable at 720 px minimum width ([21](F03/21-min-width-720.png)) | UI | H | S | Stack the two columns below ~820 px, or give the title a `min-width` and wrap the step count | Fix now · Open (UI batch) · **Fixed (UI batch A)**: split stacks below 820 px; title keeps its width at 720 and 920 px |
| F03-6 | Rows skipped panel: red error style, no count, no folding, unbounded ([15](F03/15-many-bad-rows.png)); not announced | UI, a11y, QA | M | S | Amber `<details>` "N rows skipped · Show", max-height with scroll, `role=status` summary (SCR-02 "folded panel") | Fix now · Open (UI batch) · **Fixed (UI batch A)**: neutral folded `<details>` with counts, max height, announced |
| F03-7 | Password-protected .xlsx shows "Zip error … EOCD", not the save-as message (AC-M01.N2) ([13](F03/13-error-password.png)) | Eng, QA | M | S | Check CFB magic `D0 CF 11 E0` on .xlsx/.xlsm → protected message | Fix now · **Fixed** (backend) |
| F03-8 | Duplicate case ID later in the file: the second case is dropped row by row (EC-2.05 says load both, suffix `(2)`) | QA, senior tester | M | S | Suffix and warn once per case, as the PRD says | Fix now · **Fixed** (backend; UI shows the note in UI batch) · **Fixed (UI batch A)**: the duplicate-ID note shows in the import panel |
| F03-9 | File read and parsed while holding the AppState lock | Eng | M | S | Read bytes and parse outside `lock()`, then lock only to store the view | Fix now · **Fixed** |
| F03-10 | Error wording: .xls says "save as" twice; unsupported list omits .md; empty file has no next step ([09](F03/09-no-cases.png), [11](F03/11-error-xls.png)) | UX writer | M | S | One sentence each; empty state links "Get sample files" and the format help | Fix now · **Fixed** (backend wording); empty-state next step: UI batch · **Fixed (UI batch A)**: no-cases state names the file and offers Get sample files |
| F03-11 | No search or filter in the case list; priority not shown; Start run far away with many cases ([17](F03/17-1000-cases.png), [18](F03/18-10000-cases-end.png)) | Senior tester, QA lead | M | M | Search box (UI-only filter), sticky Start bar; priority needs `CaseView.priority` | Later |
| F03-12 | Only the first sheet is read, silently (EC-2.02) | PO, QA lead | M | M | Ask which sheet when there are several; remember per file | Later |
| F03-13 | Header row not on row 1 (title row above) fails (EC-2.03) | QA | M | S | Scan the first 10 rows for a row containing Title + Step | Later → Fix now (pass 2) · **Fixed** (backend) |
| F03-14 | No progress or Cancel during import (AC-M01.2) ([22](F03/22-import-in-progress.png)) | PO | L | M | Parsing is 60 ms for 50k rows, so only slow drives matter; show "Reading file…" after 300 ms | Later |
| F03-15 | No confirmation after Trust / Ignore; Run setup doesn't show that project settings apply ([07](F03/07-after-ignore.png)) | UI, QA lead | L | S | Toast "Using settings from testmate.yml" + a chip on Run setup | Later |
| F03-16 | CSV row numbers drift when a quoted cell has line breaks | QA | L | S | Use `csv::Position::line()` for the row number | Later |
| F03-17 | Column-mapping dialog (EC-2.04, P0) not built: ship v0.9 with "rename the header" or build the dialog first? | PO, QA lead | H | L | Owner: decide for v0.9; F03-4 covers the gap either way | Owner decision · **Decided**: build a simple column-mapping dialog in the UI batch · **Fixed (UI batch A)**: column-mapping dialog on `missingColumn` (`import_open {mapping}`, core `ColumnMapping`) |
| F03-18 | `.md` prose lines listed as bad rows | PO, new tester | L | S | Owner: ignore non-list prose in .md silently (keep it for .txt)? | Owner decision · **Decided and fixed**: prose ignored in .md and .txt, counted as `ignoredLines` |

## Fix status (19 Dec 2026, backend batch)

Backend items are fixed in `testmate-core` (`import.rs`, `import/decode.rs`, `import/display.rs`) and the desktop import command. Every fix has a unit test that fails on the old code (★, checked by running the same inputs through the old build).

| File (bench) | Before | After |
| --- | --- | --- |
| semicolon.csv | "required column not found: Title" | 2 cases, 10 steps |
| utf16.csv, latin1-cafe.csv | "CSV parse error … invalid utf-8" | load; `Café` kept |
| displayed-text.xlsx | ID `7`, data `45658` | ID `007`, data `2025-01-01` |
| displayed dates (P2-10) | `2025-01-01` (batch 1) | `1/1/2025`, as the cell shows it |
| dup-ids.csv | second TC-01 dropped (2 bad rows) | 3 cases: TC-01, TC-02, TC-01 (2) + note |
| encrypted.xlsx (real OLE with EncryptedPackage) | "this file type is not supported: password-protected workbook (…)" | "This workbook is password-protected. Save a copy without a password and import that." |
| encrypted.xlsx (header only, as in the review) | "Zip error … EOCD" | the .xls message (an OLE file without EncryptedPackage is an old .xls) |
| no-title-col.csv, header-row-2.csv | "required column not found: Title. Map it once in the column mapping dialog." | "no-title-col.csv: no Title column. Found: ID, Name, Step. Rename one header to Title (or Test Case or Scenario) and open the file again." |
| notes.md | prose line 2 is a bad row | ignored, `ignoredLines: 1` |
| old.xls, cases.ods | "save as" twice; list omits .md | one "Save As"; list includes .md |

Speed (same bench, p50, old → new, alternating runs on a busy machine): 50,000-row .xlsx 63–96 → 59–85 ms, 5,000-row .xlsx 6–9 → 6–9 ms, 50,000-row .csv 12.5–13.9 → 13.8–14.0 ms, .txt unchanged. No slowdown beyond noise; the workbook is no longer copied before parsing.

Batch 2 (pass 2 items): P2-1, P2-2, P2-5, P2-6 and P2-10 fixed in core, each with a ★ test that fails on both the pre-F03 build and batch 1. Bench after batch 2 (p50, alternating with the old build): 50k .xlsx 59–80 ms vs old 64 ms, 50k .csv 12.9–14.8 vs 12.6–13.7 ms; no slowdown beyond noise.

IPC change for the UI batch: `ImportView` gains `notes: {row, text}[]` (row 0 = the whole file) and `ignoredLines: number` (see `docs/dev/ipc-contract.md`). The UI does not show them yet (P2-4).

Batch 3: F03-13 fixed (header row searched in the first 20 filled rows, note "Headers found on row N"), and `import_open` now rejects with `{code, message, details}` (shape in `docs/dev/ipc-contract.md`) so the UI batch can open the column-mapping dialog.

## Docs impact (when each Fix-now item lands)

| ID | Docs to change |
| --- | --- |
| F03-1 | USER-GUIDE §3 "Test case file formats" (state supported encodings); PRD EC-2.07 status; CHANGELOG; test-plan (encoding cases) |
| F03-2 | USER-GUIDE §3 "Test case file formats" (`;` works); PRD EC-2.07; CHANGELOG; test-plan |
| F03-3 | USER-GUIDE §3 (the "007 stays 007" sentence becomes true; add the date and percent example); PRD AC-M01.3 / EC-2.10 status; CHANGELOG; test-plan |
| F03-4 | USER-GUIDE §3 "required column not found" paragraph (new wording); USER-GUIDE error table if listed; PRD EC-2.04 note; CHANGELOG; ipc-contract (import error strings, if listed); test-plan |
| F03-5 | CHANGELOG; test-plan (720 px layout check); USER-GUIDE §3 Run setup screenshot `guide/images/run-setup.png` only if the layout changes at the default width |
| F03-6 | USER-GUIDE §3 "Rows skipped" sentence (folded, with count); PRD SCR-02 status; CHANGELOG; test-plan |
| F03-7 | USER-GUIDE §3 (password message); PRD AC-M01.N2 status; CHANGELOG; test-plan |
| F03-8 | USER-GUIDE §3 (duplicate IDs get `(2)`); PRD EC-2.05 status; CHANGELOG; test-plan |
| F03-9 | CHANGELOG only (internal) |
| F03-10 | USER-GUIDE §3 (.xls sentence, empty file); CHANGELOG; ipc-contract (error strings, if listed) |

No extension docs are affected: the side-panel import (P1) is not built yet.

## Metrics

**Real Rust import** (`testmate_core::import::import_bytes`, release build, Apple M5 Pro). This is parse only: it excludes the native file dialog, the disk read and IPC. Scratch bench: `/private/tmp/claude-501/s/013641708248/scratchpad/f03/` (`gen.py` makes the files, `bench/` times 20 runs, 10 for files over 2 MB).

| File | Size | Cases / steps | p50 | p95 | PRD target |
| --- | --- | --- | --- | --- | --- |
| rows-05000.xlsx | 136 KB | 1,000 / 5,000 | 5.9 ms | 6.9 ms | under 3 s (AC-M01.1) |
| rows-05000.csv | 571 KB | 1,000 / 5,000 | 1.9 ms | 3.4 ms | under 3 s |
| rows-05000.txt | 164 KB | 1,000 / 5,000 | 0.5 ms | 0.5 ms | n/a |
| rows-50000.xlsx | 1.35 MB | 10,000 / 50,000 | 59.3 ms | 62.7 ms | UI under 200 ms (AC-M01.2) |
| rows-50000.csv | 5.8 MB | 10,000 / 50,000 | 11.9 ms | 14.2 ms | same |

**Edge files** (same bench):

| File | Result |
| --- | --- |
| semicolon.csv | ERR "required column not found: Title…" |
| utf16.csv, latin1-cafe.csv | ERR "the file could not be read: CSV parse error … invalid utf-8" |
| header-row-2.csv, no-title-col.csv | ERR "required column not found: Title…" |
| displayed-text.xlsx | case ID `7` (shown `007` in Excel), test data `45658` (a date) |
| dup-ids.csv | 2 cases, rows 5 and 6 "duplicate case ID TC-01" (second TC-01 dropped) |
| encrypted.xlsx (CFB header) | ERR "Zip error: invalid Zip archive: Could not find EOCD" |
| old.xls | ERR "…legacy .xls (… Save As → .xlsx). Save it as .xlsx, .csv or .txt." |
| cases.ods | ERR "…not supported: .ods. Save it as .xlsx, .csv or .txt." (omits .md) |
| formula.csv | Formulas kept as text, none evaluated |
| notes.md | 1 case; prose line 2 listed as a bad row |

**UI (mock, Chrome):**
- Click → Run setup painted:
  - TC-014: 52–65 ms (5 runs);
  - 1,000 cases: 75 ms (5,000 nodes);
  - 10,000 cases: 229 ms (50,000 nodes).
- Picking the last of 10,000 cases enables Start in 42 ms.
- Invoke counts from boot → open → pick: `import_open` 1, `run_setup_defaults` 2, `settings_get` 2, `app_state` 1, `plugin:event|listen` 3. There are no repeat imports.
- Focus:
  - after import: `#setup-title`;
  - trust dialog: opens on "Ignore it" (safe default);
  - after closing the dialog: back to `#setup-title`.
- 2 Tabs reach the first case radio.

**Media:**
- 27 screenshots.
- 2 videos:
  - main flow: MP4 91 KB, GIF 874 KB;
  - bad rows: MP4 63 KB, GIF 563 KB.
- User-facing copies are in `docs/guide/videos/`.

## Pass 2 (independent)

**Reviewed:** 19 Dec 2026. Mock UI with Playwright on Chrome (port 4503, Mac and Windows platform forced), plus the real `testmate_core::import::import_bytes` on the **current tree**, where a fix agent is changing the core importer (`import/decode.rs` and `import/display.rs` are new). I ran 57 real-world files (my own plus pass 1's edge set): hidden and cover sheets, a header on row 3, empty first rows, merged cells, hidden rows, formulas with and without a cached value, `#DIV/0!`, multi-line and 5,000-character cells, an Excel table part, a 300-column sheet, a value in cell `XFD1048576`, header variants, CSV files with BOM, CRLF, UTF-16 tab, `sep=;`, quoted line breaks, Tamil, Arabic and emoji text, and real Markdown. The scratch bench and generator are in `/private/tmp/claude-501/s/013641708248/scratchpad/f03p2/` (`gen.py`, `bench/`, `run1.txt`, `run2.txt`). Core unit tests: `cargo test -p testmate-core --all-features import` gives 19 passed. Pass 2 is the final pass (owner rule: 2 passes).

### Verification of pass 1

"Fixed in tree" means I checked the fix myself on the current tree with the bench. The fixes are in core only; no UI file has changed for F03 yet.

| ID | Verdict | Evidence |
| --- | --- | --- |
| F03-1 encoding | Confirmed. **Fixed in tree** | `utf16.csv`, `latin1-cafe.csv`, UTF-16LE with tab, and BOM + CRLF all import. One gap is left: see P2-6. |
| F03-2 `;` separator | Confirmed. **Fixed in tree** | `semicolon.csv`, tab and `sep=;` files import. A `;` file with commas inside cells keeps those commas. |
| F03-3 display text | Confirmed. **Fixed in tree** | `007` stays `007`, a date shows as `2025-01-01`, and `0.00%` shows `15.00%`. Dates come out as ISO, not the en-US display `1/1/2025` (P2-10). Integers over 15 digits lose precision (`…789` becomes `…768`), which is an f64 limit like Excel's. |
| F03-4 missing-column wording | Confirmed. **Fixed in tree** | The message is now "x.csv: no Title column. Found: … Rename one header…". The "Found" list prints a raw line break when a header cell wraps (P2-7). |
| F03-5 720 px layout | **Underrated** | The same flex bug breaks the default 920 px too. A 54-character case ID takes 303 px, leaving the title column 0 px wide, so the row grows to 2,152 px and its radio and ID scroll off screen ([pass2-01](F03/pass2-01-nonlatin-rtl-long.png), [pass2-07](F03/pass2-07-long-id-row.png)). Not fixed. |
| F03-6 Rows skipped panel | Confirmed | Not fixed. It is still `note bad` with no count and no `<details>`. |
| F03-7 password .xlsx | Confirmed. **Fixed in tree** | A CFB file that holds an `EncryptedPackage` entry now gets "This workbook is password-protected…". Pass 1's synthetic file had no such entry, so it now correctly gets the "old .xls" message. |
| F03-8 duplicate IDs | Confirmed. **Partly fixed** | Core loads `TC-01 (2)` and adds a `Note`, but the UI never shows notes (P2-4) ([pass2-04](F03/pass2-04-dup-suffix-no-warning.png)). |
| F03-9 lock held during parse | Confirmed. **Fixed in tree** | `Engine::parse_file` now runs before `lock()` (`testmate-qa-evidence/crates/testmate-desktop/src/commands/run.rs:24`). |
| F03-10 error wording | Confirmed. **Partly fixed** | The .xls message is one sentence and the .ods message lists .md. The UI empty state still gives no next step. |
| F03-11 search / sticky Start | Confirmed | |
| F03-12 only the first sheet | **Underrated (M → H)** | The first sheet in the workbook is used **even when it is hidden**. A hidden "Lists" sheet (used for drop-downs) or a visible cover sheet makes the whole file fail with "Found: Priority" or "Found: Demo Store regression suite", which tells the user nothing (`x01`, `x02`, [pass2-05](F03/pass2-05-second-import-error.png)). calamine 0.40 has `sheets_metadata()` with `SheetVisible`. |
| F03-13 header not on row 1 | Confirmed, **re-tagged Fix now** | `x03` still fails. Empty rows above the header are fine (`x04`). The fix shares code with the sheet scan in P2-2, so it is cheap. |
| F03-14 progress / cancel | Confirmed L | A rapid double or triple click sends only 1 `import_open` (the `act()` guard). |
| F03-15 no confirmation after trust | Confirmed L | Esc closes the prompt without choosing. Focus goes back to `#setup-title`, and the prompt comes back at the next launch. |
| F03-16 CSV row drift | **Wrong** | Row numbers count CSV records, so they match the row number Excel shows when the user opens the CSV. Line numbers only help in a text editor. Keep the current numbers and drop the item. |
| F03-17 column mapping | Confirmed (owner decision) | |
| F03-18 `.md` prose as bad rows | Confirmed. **Fixed, but overcorrected** | Prose is now skipped and counted in `ignored_lines`. The same rule now hides real mistakes (P2-3), and the count never reaches the UI (P2-4). |

Score: 14 confirmed (6 of them fixed in the tree and 2 partly fixed), 1 wrong (F03-16), 2 underrated (F03-5, F03-12), 1 re-tagged (F03-13). None was overrated.

**Also confirmed:**
- Tamil, Arabic (`dir=auto`, computed `rtl`) and ZWJ emoji render correctly, and each radio's accessible name is "ID title N steps".
- The case list sits in a `fieldset`.
- At 200 % zoom at the 720 px minimum (360 CSS px), the layout stacks into one column and does not scroll sideways ([pass2-02](F03/pass2-02-zoom200-720.png)).
- In forced colours, the picked radio and the buttons stay visible ([pass2-03](F03/pass2-03-forced-colors.png)).
- Windows and Mac show the same text.
- A value in cell `XFD1048576` does not blow up memory: RSS stays at 3 MB, and the cell becomes one bad row, 1048576.
- A 300-column sheet takes 0.4 ms.
- Multi-line cells and 5,000-character cells are kept whole (EC-2.06).
- An Excel table part is fine.
- After the fixes, 50k-row xlsx parses in 72 ms (pass 1: 60 ms) and 50k-row CSV in 16 ms (pass 1: 12 ms). Both are still far inside the targets.

### New findings (pass 1 missed these)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **Silent loss in .txt/.md.** A step typed `1.Open page` (no space), a line `Step three` with no marker, and a `# TC-1 Login` heading with no steps all disappear with no bad row and no note (`t06`, `t07`, `m03`). In real Markdown, the sub-headings `### Steps` and `### Expected` become cases named "Steps" and "Expected", and the real case "TC-1 Login works" is lost ([pass2-08](F03/pass2-08-md-subheadings.png), `m01`). This breaks the basics rule "no silent data loss". | QA, new tester, PO | H | S | Report as bad rows any line that looks like a step (`^\d+[.)]\S`, `^[*+]\s`) and any heading with no steps, saying "heading has no steps". In .md, a heading below a case whose first word is not an ID is a section label, not a new case. The full .md grammar is an owner decision. | Fix now · **Fixed** (backend) |
| P2-2 | **The hidden or cover sheet is chosen.** See F03-12. Workbooks with a hidden lookup sheet first are common. | PO, QA lead, new tester | H | S | Skip hidden sheets (`sheets_metadata`), use the first visible sheet whose header maps (Title + Step), and say which sheet was used. Keep the full sheet picker (EC-2.02) as Later. | Fix now · **Fixed** (backend; sheet picker stays Later) |
| P2-3 | **Long unbroken case ID or URL breaks the case list at every width.** A row becomes 2,152 px tall and the ID and radio scroll off screen ([pass2-07](F03/pass2-07-long-id-row.png)). | UI, real tester | H | S | `.cid { max-width: 16ch }`, `.grow { flex: 1 1 12ch; min-width: 12ch }`, ID with ellipsis plus `title`. Fix this together with F03-5. | Fix now · **Fixed (UI batch A)**: long IDs wrap in their own row, `title` keeps the full ID |
| P2-4 | **Import notes and the skipped-line count never reach the screen.** `ImportView.notes` and `ignoredLines` exist, but `ui/app.js` never reads them, so the duplicate-ID warning (EC-2.05) and "4 lines skipped" are invisible ([pass2-04](F03/pass2-04-dup-suffix-no-warning.png)). | UI, QA | M | S | Show them in the same folded amber panel as F03-6: "2 notes · 4 lines skipped · Show". | Fix now · **Fixed (UI batch A)**: notes and ignored lines in the same panel |
| P2-5 | **Header cells with a line break, a non-breaking space, a double space or a trailing `*` are not recognised.** "Test Case⏎ID", "Title *", "Test Step" with NBSP and "Expected  Result" all fail (`x14`). Wrapped and starred headers are normal in Excel templates. | QA lead, new tester | M | S | In `norm`, fold all Unicode whitespace to one space and strip trailing `*` `:` `(s)`. Print the "Found" list with line breaks shown as spaces. | Fix now · **Fixed** (backend) |
| P2-6 | **One non-UTF-8 byte garbles the whole file.** The whole file is then decoded as Windows-1252, so every Tamil and accented title becomes mojibake (`à®‰à®³à¯…`) with no warning (`u01`). | Eng, non-Latin users | M | S | If the bytes are almost all valid UTF-8, decode as UTF-8 lossy and add a note with the row. Use Windows-1252 only when UTF-8 is clearly wrong. | Fix now · **Fixed** (backend) |
| P2-7 | Hidden rows are imported (EC-2.03 says to ignore them and say so), so a hidden, retired step is run and evidenced (`x07`). | QA, auditor | M | M | calamine does not expose row `hidden`. Read `<row hidden="1">` from the sheet XML in the same zip, skip those rows and add a note. | Later |
| P2-8 | A formula with no cached value is reported as "No step text", not "formula has no saved value" (EC-2.09). `#DIV/0!` and `#REF!` are accepted as expected-result text without comment. | QA | L | S | Give a specific bad-row reason and add a note for error values. | Later |
| P2-9 | Exports from common tools are not recognised: TestRail "Steps (Step)" / "Steps (Expected Result)", Azure DevOps "Step Action" / "Step Expected", Zephyr "Test Script (Step-by-Step) - Step". Verify the exact names against real exports. | Real users, QA lead | M | S | Add these aliases. This is cheaper than the mapping dialog (F03-17) for most teams. | Later |
| P2-10 | Dates show as ISO `2025-01-01`, but AC-M01.3 says "text Excel displays in en-US" (`1/1/2025`). | PO | L | S | Owner: keep ISO, which is unambiguous in reports, and change AC-M01.3; or follow the cell's date format. | Owner decision · **Decided and fixed**: dates show as the cell displays them (`1/1/2025`), not ISO |
| P2-11 | In .txt, `@jira` inside an email in a heading cuts the title and sets the Jira key to `.example.com` (`t08`). | QA | L | S | Accept `@jira` only as a whole word followed by `ABC-123`. | Later |
| P2-12 | The file dialog filter omits `.xlsm` and `.tsv`, which the importer reads. | QA | L | S | Add both to `add_filter` (`testmate-qa-evidence/crates/testmate-desktop/src/commands/run.rs:16`). | Later |

That is 6 new High/Medium Fix-now items (P2-1 to P2-6). Pass 2 is the final pass.

### Updated top 5

1. **P2-3 + F03-5:** case list layout (long IDs at any width, 720 px).
2. **P2-1:** silent drops in .txt/.md.
3. **P2-2 + F03-12 + F03-13:** pick the visible sheet with the header, and find the header row.
4. **P2-4 + F03-6:** one folded amber panel for skipped rows, notes and ignored lines.
5. **P2-5:** header normalisation.

### Docs impact (new Fix-now items)

| ID | Docs to change |
| --- | --- |
| P2-1 | USER-GUIDE §3 "Test case file formats" (.txt/.md rules: what is a step, what is reported); PRD "Test case input formats" (Markdown headings); test-plan; CHANGELOG |
| P2-2 | USER-GUIDE §3 (which sheet is read: first visible sheet with the columns, named in Run setup); PRD EC-2.02 status; test-plan; CHANGELOG |
| P2-3 | test-plan (long ID / URL title row check at 720 and 920 px); CHANGELOG |
| P2-4 | USER-GUIDE §3 "Rows skipped" (notes and skipped lines in the same panel); PRD SCR-02 status; ipc-contract (`ImportView.notes`, `ignoredLines`); test-plan; CHANGELOG |
| P2-5 | USER-GUIDE §3 column names (wrapped and starred headers accepted); test-plan; CHANGELOG |
| P2-6 | USER-GUIDE §3 encodings sentence; PRD EC-2.07; test-plan; CHANGELOG |
| F03-13 | USER-GUIDE §3 (a title row above the header is fine); PRD EC-2.03 status; test-plan; CHANGELOG |

### Final ranked Fix-now list for the fixers

| # | Item | Layer | Effort | Status |
| --- | --- | --- | --- | --- |
| 1 | P2-3 + F03-5: case list layout (long IDs and URLs, 720 px) | UI (`ui/styles.css`) | S | **Fixed** (UI batch A) |
| 2 | P2-1: .txt/.md silent drops (step-like lines, heading without steps, .md sub-headings) | Core `import.rs` `from_text` | S | **Fixed** |
| 3 | P2-2 + F03-13: first visible sheet whose header maps; scan the first 10 rows for the header (xlsx and CSV) | Core | S–M | **Fixed** (P2-2 visible sheet; F03-13 header row in the first 20 filled rows, xlsx and CSV) |
| 4 | P2-4 + F03-6: folded amber panel with count, notes and ignored lines; `role=status` summary | UI (`ui/app.js`, `ui/index.html`) | S | **Fixed** (UI batch A) |
| 5 | P2-5: header normalisation and a clean "Found" list | Core `norm` | S | **Fixed** |
| 6 | P2-6: mostly-UTF-8 files decoded as UTF-8 lossy, with a note | Core `decode.rs` | S | **Fixed** |
| 7 | F03-10 (rest): empty-state next step ("Get sample files" and the format help) | UI | S | **Fixed** (UI batch A) |
| 8 | F03-8 (rest): show the duplicate-ID note (comes with #4) | UI | S | **Fixed** (UI batch A) |
| — | F03-1, F03-2, F03-3, F03-4, F03-7, F03-9 | Core / desktop | — | Fixed in tree, checked by pass 2. Still uncommitted; the full Playwright suite passed against it in the final sweep (19 Dec). |

**New screenshots:** [pass2-01 non-Latin, RTL, long ID](F03/pass2-01-nonlatin-rtl-long.png) · [pass2-02 200 % zoom at 720 px](F03/pass2-02-zoom200-720.png) · [pass2-03 forced colours](F03/pass2-03-forced-colors.png) · [pass2-04 duplicate suffix, no warning](F03/pass2-04-dup-suffix-no-warning.png) · [pass2-05 hidden-sheet error on Home](F03/pass2-05-second-import-error.png) · [pass2-06 720 px on Windows](F03/pass2-06-720-win.png) · [pass2-07 2,152 px row](F03/pass2-07-long-id-row.png) · [pass2-08 Markdown sub-headings become cases](F03/pass2-08-md-subheadings.png)

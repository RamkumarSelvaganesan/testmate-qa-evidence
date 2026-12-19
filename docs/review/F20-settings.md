# F20 review: Settings and testmate.yml (pass 1)

**Feature:** PRD M11 (Settings + testmate.yml) and M13 (capture and output settings). This review covers every Settings tab (hotkeys are covered in F7, privacy and protection in F21), the config levels (user file, project `testmate.yml` with the trust prompt, `--config`), user-only keys, the "Ignored there…" and "Not a Testmate setting…" lines, output folder rules and the preview, date and time formats, and Reset to defaults.

**Summary.** Settings is fast (it renders in about 3 ms), keyboard friendly and saves as you go. The live file name preview is the best part: a tester sees the exact report name before running. The weak spot is the config levels:
- the screen says a project file is "in use" when it is not;
- a value set by a project file (the output folder) is not marked;
- a trust answer can't be changed;
- a broken settings file shows two red boxes that contradict each other.

**Why it matters to the user.** A QA lead relies on one shared `testmate.yml` so every report looks the same. If the tester can't tell which file is in force, or where the reports went, the team gets mixed evidence.

![Settings tour: tester name, Selected region, stamp, file name pattern with live preview and an unknown token, Reset](F20/F20-settings-tour.gif)

[Watch the full video (MP4)](F20/F20-settings-tour.mp4)

<video controls width="800" src="F20/F20-settings-tour.mp4"></video>

![Team settings file: open test cases, trust dialog, Trust this file, Settings shows Overridden by](F20/F20-team-settings-file.gif)

[Watch the full video (MP4)](F20/F20-team-settings-file.mp4)

<video controls width="800" src="F20/F20-team-settings-file.mp4"></video>

Capture script: `scratchpad/review/f20.js` (port 4524, `ONLY=shots|metrics|videos|extra`). It uses the mock UI plus an invoke wrapper. The wrapper does three things:
- returns the merged view the real backend gives for a trusted project file (`outputDir`, `captureMode`);
- adds Windows paths, a long OneDrive path and a saved region;
- adds a delay to `settings_set`.

## Screenshots

| State | File |
| --- | --- |
| General: the tester name looks empty (the default, the computer user, is only in the hint); theme; Reset to defaults | [01-general-light.png](F20/01-general-light.png) · [dark](F20/01-general-dark.png) |
| Capture tab (default) | [02-capture-light.png](F20/02-capture-light.png) · [dark](F20/02-capture-dark.png) |
| Output and reports with the live preview | [03-output-light.png](F20/03-output-light.png) · [dark](F20/03-output-dark.png) |
| About | [04-about-light.png](F20/04-about-light.png) · [dark](F20/04-about-dark.png) |
| Selected region → Same region every time, with a saved 1280 × 720 box and Draw again | [05-capture-fixed-region-light.png](F20/05-capture-fixed-region-light.png) |
| Stamp on: only a position option; none of the PRD's date, time, step or tester options | [06-capture-stamp-on-light.png](F20/06-capture-stamp-on-light.png) |
| Unknown token `{build}`: field error, preview cleared, the bad text stays in the field | [07-output-unknown-token-light.png](F20/07-output-unknown-token-light.png) |
| `{env}` refused by the UI and mock, missing from the hint (the backend and the PRD accept it) | [08-output-env-token-refused-light.png](F20/08-output-env-token-refused-light.png) |
| Empty pattern refused | [09-output-empty-pattern-light.png](F20/09-output-empty-pattern-light.png) |
| PDF off: Word is locked on; the preview becomes .docx | [10-output-one-format-left-light.png](F20/10-output-one-format-left-light.png) |
| One folder for all runs | [11-output-flat-layout-light.png](F20/11-output-flat-layout-light.png) |
| Long OneDrive path at 760 px: no cloud-folder warning (EC-1.07) | [12-output-long-path-onedrive-760-light.png](F20/12-output-long-path-onedrive-760-light.png) |
| Windows paths | [13-output-windows-light.png](F20/13-output-windows-light.png) |
| Reset confirm (focus on Cancel) | [14-reset-confirm-light.png](F20/14-reset-confirm-light.png) |
| After Reset: "✓ Saved" only, no Undo | [15-reset-done-light.png](F20/15-reset-done-light.png) |
| Tester name over the limit | [16-tester-too-long-light.png](F20/16-tester-too-long-light.png) |
| Trust dialog (path, contents, ignored keys, typos; focus on Ignore it) | [17-trust-modal-light.png](F20/17-trust-modal-light.png) · [dark](F20/17-trust-modal-dark.png) |
| Trust dialog close-up: `outputDir` lets a shared file choose where screenshots go; nothing points that out | [18-trust-modal-crop-light.png](F20/18-trust-modal-crop-light.png) |
| After Esc on the trust dialog: Settings says "Project settings file in use", but nothing from it is used | [19-trust-esc-says-in-use-light.png](F20/19-trust-esc-says-in-use-light.png) |
| Trusted file: banner and "Overridden by" on What to capture; no way to stop using the file | [20-trusted-capture-overridden-light.png](F20/20-trusted-capture-overridden-light.png) · [dark](F20/20-trusted-capture-overridden-dark.png) |
| Same file sets `outputDir`: no "Overridden by", and Change… stays enabled | [21-trusted-output-dir-not-marked-light.png](F20/21-trusted-output-dir-not-marked-light.png) |
| A typo in a trusted file is said twice (notice and banner line) | [22-trusted-notices-general-light.png](F20/22-trusted-notices-general-light.png) |
| Project file ignored: no "Use it" button | [23-project-ignored-light.png](F20/23-project-ignored-light.png) |
| Home with `--config` notices (personal keys; typos capped at 5, then "and 2 more") | [24-home-cli-notices-light.png](F20/24-home-cli-notices-light.png) |
| `--config`: notices, tester locked "Overridden by /etc/testmate/team.yml" | [25-settings-cli-notices-overridden-light.png](F20/25-settings-cli-notices-overridden-light.png) · [dark](F20/25-settings-cli-notices-overridden-dark.png) |
| `--config` sets stamp and the Capture key | [26-cli-overridden-capture-light.png](F20/26-cli-overridden-capture-light.png) |
| Project file with a YAML error: the UI adds "saving a change writes a fresh file" (wrong here) | [27-config-error-light.png](F20/27-config-error-light.png) |
| Own file broken: every field locked, Reset works, no Show file | [28-user-file-error-locked-light.png](F20/28-user-file-error-locked-light.png) · [Output tab](F20/29-user-file-error-output-locked-light.png) |
| Real-backend shape of a broken own file: two red boxes that contradict each other | [35-user-file-error-real-backend-two-boxes-light.png](F20/35-user-file-error-real-backend-two-boxes-light.png) |
| Bad values dropped (own file and shared file): raw keys and long paths | [30-dropped-values-light.png](F20/30-dropped-values-light.png) |
| Keyboard: arrow keys move through the tabs, with a focus ring (dark) | [31-tabs-keyboard-focus-dark.png](F20/31-tabs-keyboard-focus-dark.png) · [pane](F20/32-output-keyboard-focus-dark.png) |
| Narrow window (560 px): the tabs wrap; the preview breaks inside "TC-014" | [33-narrow-560-light.png](F20/33-narrow-560-light.png) |
| Slow save (1.5 s): no "Saving…" cue | [34-slow-save-no-busy-light.png](F20/34-slow-save-no-busy-light.png) |

## Persona findings

### Product owner (PM, team lead)

**Works:**
- Settings saves as you go.
- There is a preview of the exact report path (AC-M13.R2).
- At least one format always stays on (AC-M13.R3).
- User-only keys are refused out loud (cliUserOnly notice).
- Typos are listed and capped at 5.
- The config levels match the PRD order.

**Problems:**
- The team file has an incomplete life cycle:
  - you can't change a trust answer ([20](F20/20-trusted-capture-overridden-light.png), [23](F20/23-project-ignored-light.png));
  - pressing Esc leaves a false "in use" message ([19](F20/19-trust-esc-says-in-use-light.png));
  - after a restart, or in a Quick run, the project level is gone or stale (code: it loads only on `import_open`).
- Some PRD M13 items are not built:
  - the cloud-folder warning (EC-1.07, [12](F20/12-output-long-path-onedrive-760-light.png));
  - the stamp date and time formats and the step/tester options ([06](F20/06-capture-stamp-on-light.png));
  - the `{env}` token in the UI ([08](F20/08-output-env-token-refused-light.png)).
- EC-10.06 says "Jira credentials kept unless chosen". The backend keeps them, but the confirm never says so ([14](F20/14-reset-confirm-light.png)).

**Value ideas:**
- Show a "Run defaults from this file" line once F05-14 lands (see the design below).
- Give the banner one "Stop using / Use this file" toggle.

### UI designer (visual, UX writer, accessibility)

**Works:**
- Clean vertical tabs.
- The tabs follow the ARIA tab pattern (arrow keys, Home/End, selection follows focus).
- Focus rings are visible in dark mode ([31](F20/31-tabs-keyboard-focus-dark.png)).
- Reset focus lands on Cancel.
- Contrast passes AA:

  | Text | Light | Dark |
  | --- | --- | --- |
  | Hint | 6.27:1 | 6.84:1 |
  | "Overridden by" | 6.45:1 | 8.74:1 |
  | Selected tab | 5.19:1 | 4.70:1 |

- The layout holds at 560 px ([33](F20/33-narrow-560-light.png)).

**Problems:**
- The tester field looks empty, but reports print the computer user ([01](F20/01-general-light.png)).
- The trust dialog, the banner and the "dropped" notices use raw keys (`tester, jiraSite, hotkeys`, `captureMode`, `stampPosition`) and long paths, not Settings labels ([17](F20/17-trust-modal-light.png), [30](F20/30-dropped-values-light.png)).
- The trust dialog shows raw YAML. A tester has to read code to learn that the file moves the report folder ([18](F20/18-trust-modal-crop-light.png)).
- A broken own file shows two red boxes. One says "saving a change writes a fresh file", the other "Fix line 7 … or Reset" ([35](F20/35-user-file-error-real-backend-two-boxes-light.png)).
- The raw YAML error message is appended in lower case with no full stop ([28](F20/28-user-file-error-locked-light.png)).
- A typo in a trusted file is shown twice ([22](F20/22-trusted-notices-general-light.png)).
- The preview wraps inside tokens. Folder and file name run together in one line ([33](F20/33-narrow-560-light.png)).
- There is no "Saving…" cue on a slow save ([34](F20/34-slow-save-no-busy-light.png)).

### Engineer (frontend, backend, performance, security)

**Works:**
- Key-by-key merge, where a bad value drops on its own (`config.rs merge`).
- Trust is remembered by path and SHA-256, so a changed file asks again.
- A damaged trust store is moved to a `.bak`.
- A broken user file is never overwritten.
- The preview uses the export code path.
- Saves are serialised in the UI (`saving` promise chain).

**Problems:**
- **Output folder is not marked.** `outputDir` has no `data-key` element, so `renderLevels` skips it (`testmate-qa-evidence/ui/settings.js:187`). A folder picked while a project or `--config` file sets it is saved to the user file, and nothing visible changes ([21](F20/21-trusted-output-dir-not-marked-light.png)).
- **Wrong suffix on config errors.** `testmate-qa-evidence/ui/settings.js:112` appends "saving a change writes a fresh file" to every `configError`. That is wrong for a broken user file (`settings_set` is refused) and for project or `--config` errors (that file is never written).
- **"In use" when not answered.** `pc.trusted === null` falls into the "in use" text (`testmate-qa-evidence/ui/settings.js:201`). `trustAsked` stops the dialog from coming back for the rest of the session (`:231`).
- **Reset registers the wrong hotkeys.** `settings_reset` registers `Hotkeys::default()`, not the merged set, and unregisters only the old *user* keys (`testmate-qa-evidence/crates/testmate-desktop/src/prefs.rs:633-634`). With `--config` hotkeys, the `--config` keys stay registered while the defaults are registered on top. The real state then differs from Settings until a restart.
- **The project level is not tied to the run.** Export reads `self.settings` at export time (`testmate-qa-evidence/crates/testmate-desktop/src/session.rs:1301`). The project level loads only in `import_open` (`prefs.rs:641`), so:
  - Resume after a restart, or a later first export from Review, uses the personal folder and pattern;
  - a Quick run started after opening a case file still uses that file's project values.
- **Security: a shared file chooses the report folder.** `outputDir` is in `PROJECT_KEYS` (`config.rs:29`), so a downloaded file can send screenshots with customer data to any folder, including a synced one. The trust prompt is the only gate, and it shows raw YAML.
- **`outputDir` can't be shared across machines.** It must be absolute (`settings.rs:367`), so `~/…` in a shared file is dropped. One path also can't serve both Mac and Windows.
- **Performance.** Typing at a human pace (450 ms gaps) sent 8 `settings_set` calls for 8 characters. Each is an atomic write with fsync (about 3.5 ms on macOS). Half-typed tokens flash "a { has no closing }". Blur sends one more save with the same value (2 saves per edit).
- **Mock drift.**
  - The mock accepts `:` in the pattern; Rust refuses it (`BadLiteral`).
  - The mock refuses `{env}`; Rust accepts it, and it renders the base URL as `https-demo.store.test`.
  - Mock reset wipes the Jira fields; Rust keeps them.
  - The mock never merges trusted project values into the view.
  - The mock `userConfigError` scenario has no matching `configError`, so it hides the two-box state.
- **`--config` parsing.** It is read once at start. `--config=path` is not supported, and a relative path is resolved from the working folder (`/` when launched from Finder).

### QA (functional, exploratory, basics checklist)

**Works:**
- Unknown token, empty pattern and over-long tester are refused with a reason.
- Formats can't both go off.
- Esc leaves Settings and focus returns to the Home title.
- Reset confirms first.

**Basics checklist:**

| Check | Result |
| --- | --- |
| Error for every failure | Yes, except a picked folder while it is overridden: silent ([21](F20/21-trusted-output-dir-not-marked-light.png)) |
| No silent data loss | An invalid pattern stays in the field after a failed save; leaving drops it with no word |
| Confirm destructive actions | Yes, but Reset does not say what it resets (hotkeys, name, folder) |
| Undo | None for Reset, although a `.bak` is written |
| Behaviour on restart | The project file is forgotten until a case file is opened again |
| A visible state for every input | No for `outputDir` and `stampClock` (no UI) |
| Keyboard | OK. The tab order inside panes follows the visual order |

**Exploratory:**
- After Esc on trust, the dialog never comes back in that session ([19](F20/19-trust-esc-says-in-use-light.png)).
- Each `--config` notice comes back at every start (dismissal lasts one session).

### Real users

| User | What they would say |
| --- | --- |
| New tester, day one | "My name field is empty: will the report say nothing?" ([01](F20/01-general-light.png)). "What does `jiraSite` mean in this dialog?" ([17](F20/17-trust-modal-light.png)) |
| Senior tester | "I pressed Esc on the dialog and Settings says the file is in use, but my reports went to my own folder." ([19](F20/19-trust-esc-says-in-use-light.png)) "I can't undo Ignore." |
| QA lead | "I can't write `~/QA evidence` in our shared file, and one path doesn't work on both Mac and Windows." "After a crash and Resume, the report lands in the tester's personal folder." |
| IT admin | "Every tester sees my `--config` notice at every start, telling them to 'Change them in Settings'. They can't fix my file." ([24](F20/24-home-cli-notices-light.png)) |
| Developer reading the report | Not affected, except `{env}` would print a mangled URL if used. |
| Auditor | Wants the report to say which settings file was in force (project path and SHA). Today nothing records it. |

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F20-1 | A broken own settings file shows two contradicting red boxes. Every `configError` gets the wrong suffix "saving a change writes a fresh file" ([35](F20/35-user-file-error-real-backend-two-boxes-light.png), [27](F20/27-config-error-light.png)) | UI, Eng, QA | H | S | Drop the UI suffix (the backend texts already say what happens). When `userConfigError` is set, hide the user-file part of `configError`, so one box remains with **Show file** and **Reset** | Fix now |
| F20-2 | After Esc on the trust dialog, Settings says "Project settings file in use", and the dialog never returns that session ([19](F20/19-trust-esc-says-in-use-light.png)) | Eng, QA, users | H | S | Use three states: `null` → "Project settings file not used yet: …" with a **Decide…** button that reopens the dialog. Ask again on the next `import_open` of the same file | Fix now |
| F20-3 | A trust answer can't be changed after Trust or Ignore ([20](F20/20-trusted-capture-overridden-light.png), [23](F20/23-project-ignored-light.png)) | PO, users | H | S | Add a banner button: **Stop using it** / **Use this file**. It calls the existing `project_config_trust` | Fix now |
| F20-4 | `outputDir` set by a project or `--config` file has no "Overridden by" mark, and Change… stays enabled; a picked folder silently does nothing ([21](F20/21-trusted-output-dir-not-marked-light.png)) | Eng, QA | H | S | Add `data-key="outputDir"` to `#pick-folder` (render already skips buttons), so the hint and the lock apply. **Open folder** stays enabled | Fix now |
| F20-5 | The project level isn't tied to the run. After a restart (Resume, or a later first export) the personal folder and pattern are used. A Quick run after opening a case file still uses that project's values | PO, Eng, QA lead | H | M | Record the project file path and SHA on the run at `run_start`, and re-load it for that run's exports (or store the effective output settings on the run). Clear the project level on Quick run | Fix now |
| F20-6 | The trust dialog shows raw YAML only. Nothing says the file moves the report folder ([18](F20/18-trust-modal-crop-light.png)) | UI, Eng (security), PO | H | M | Above the YAML, list what will change in plain labels with values ("Save reports to: /Users/demo/Shared/QA evidence", "What to capture: Selected region"). Show the report folder first, with a warning style | Fix now |
| F20-7 | Raw keys in the dialog, the banner and the dropped notices (`tester, jiraSite`, `captureMode`) ([17](F20/17-trust-modal-light.png), [30](F20/30-dropped-values-light.png)) | UI (writer) | M | S | Backend: one label map for all keys (extend `user_only_label`), used in `ignoredKeys` display, `dropped`, `droppedShared` and the trust dialog. Unknown keys stay as typed | Fix now |
| F20-8 | The tester field looks empty; reports print the computer user ([01](F20/01-general-light.png)) | UI, new tester | M | S | Placeholder = `defaultTester` (already in the view), e.g. "Demo Tester (computer user)" | Fix now |
| F20-9 | The Reset confirm doesn't say that hotkeys, the tester name and the folder reset, or that Jira sign-in stays. No word about the `.bak` ([14](F20/14-reset-confirm-light.png), [15](F20/15-reset-done-light.png)) | UI, QA, PO (EC-10.06) | M | S | Copy: "Reset every setting to its default, including hotkeys and your name? Jira sign-in, runs and reports are kept. Your old settings are saved as testmate.yml.bak." Mock reset keeps the Jira fields like Rust | Fix now |
| F20-10 | `settings_reset` registers the default hotkeys, not the merged set; `--config` keys get out of step until a restart | Eng | M | S | After `save_user`, unregister the previous *merged* hotkeys and register `merged.settings.hotkeys` (the same as `start_hotkeys`) | Fix now |
| F20-11 | No cloud-folder warning (EC-1.07; PRD output rules "warns once") ([12](F20/12-output-long-path-onedrive-760-light.png)) | PO, IT, auditor | M | M | Detect `Library/CloudStorage`, `Library/Mobile Documents`, `OneDrive`, `Dropbox`, `Google Drive`, `Box` in the effective `outputDir`. Show a one-time note under the folder, and in the trust dialog when a project file sets it | Fix now |
| F20-12 | The pattern field saves on every pause (8 writes for 8 slow keystrokes), flashes errors on half-typed tokens, and saves again on blur | Eng (perf), UI | M | S | Skip a save when the value equals the last one sent. Show pattern errors after blur or 800 ms idle, not on each 400 ms save | Fix now |
| F20-13 | The `--config` notices come back at every start and tell the tester to fix what only IT can fix ([24](F20/24-home-cli-notices-light.png)) | IT admin, users | M | S | Remember the dismissal per file SHA (in the config dir). Text: "…These come from <path>; ask whoever manages it." | Fix now |
| F20-14 | Mock drift: `:` accepted, `{env}` refused, reset wipes Jira, trusted project values not merged, no `configError` with `userConfigError` | QA | M | S | Align the mock with Rust (`naming.rs`, `prefs.rs settings_reset`, `view()`). Add the missing scenarios to the settings specs | Fix now |
| F20-15 | `outputDir` in a shared file must be absolute: `~/…` is dropped, and one path can't serve Mac and Windows | QA lead, PO | M | M | Either accept `~/` and paths relative to the project folder, or remove `outputDir` from `PROJECT_KEYS` (the safer security choice) | Owner decision |
| F20-16 | PRD stamp formats (date YYYY-MM-DD · DD/MM/YYYY · MM/DD/YYYY · 18 Dec 2026; time 24-hour/12-hour/UTC), plus step-number and tester options, are not built. `stampClock` exists only in the YAML ([06](F20/06-capture-stamp-on-light.png)) | PO | M | M | Build one "Stamp format" select (date + clock), or move the formats to Later in the PRD and document `stampClock` | Owner decision |
| F20-17 | `{env}`: the PRD and backend accept it (it renders the base URL as `https-demo.store.test`); the UI hint and mock refuse it ([08](F20/08-output-env-token-refused-light.png)) | PO, developer | L | S | With the F05-14 run defaults, map `{env}` to the new Environment field and add it to the hint | Later |
| F20-18 | A typo in a trusted file is shown twice; there is no "Saving…" cue; the preview wraps inside tokens and shows one name only ([22](F20/22-trusted-notices-general-light.png), [34](F20/34-slow-save-no-busy-light.png), [33](F20/33-narrow-560-light.png)) | UI | L | S | Drop the banner typo line when the `projectUnknown` notice shows. Show "Saving…" after 300 ms. Show the preview as folder + file on two lines, listing both formats | Later |
| F20-19 | An invalid value stays in the field after a refused save; leaving Settings drops it silently | QA | L | S | On Back with a field error: "Not saved: File name pattern. Leave anyway?" | Later |
| F20-20 | The report doesn't record which settings file was in force | Auditor | L | M | Add the project file path + SHA-256 (and `--config` path) to the manifest and the report appendix | Later |
| F20-21 | `--config` is read once; no `--config=path`; a relative path is resolved from the working folder | IT admin | L | S | Accept `--config=path`, resolve against the launch folder, and say so in the guide's IT section | Later |
| F20-22 | Run defaults in a trusted `testmate.yml` (PO F05-14): where do they fit in the levels? | PO, Eng | M | M | See the design below. The owner needs to confirm the `--config` position | Owner decision |

## Run defaults in testmate.yml (PO decision F05-14): how it fits

**The precedence is different.** The P2-7 precedence for run fields is: typed > last run of the same test file > trusted `testmate.yml` > empty. That puts the project file *below* the user's own history. For Settings keys it is the other way round: project beats user. So run defaults must **not** be Settings keys in the `config::merge` chain.

**Proposed design:**

1. **A separate `run:` block**, the only nested key a project file may set:
   ```yaml
   run:
     baseUrl: https://staging.demo.store.test
     browser: Chrome 131
     environment: staging
   ```
   It is parsed into a `RunDefaults` struct next to `Merged`, not into `Settings`. An unknown sub-key goes to `projectUnknown` as `run.<key>`. A bad value (over the Run setup limits, or `baseUrl` not http(s)) gives a `droppedShared` notice.
2. **Levels for run defaults.** Typed > last run of the same file > trusted project `run:` > `--config` `run:` > empty. The project comes before `--config` because it is the more specific file. This is the one point for the owner to confirm. The user file never holds `run:`, and there is no Settings field for it.
3. **Trust stays as it is.** The SHA check already asks again when the block changes. Two texts change:
   - the trust dialog body: "…capture, output and report settings, and the default environment for runs";
   - the plain-label summary (F20-6) lists the run defaults.
4. **Visibility.**
   - The Settings banner gets the line "Run defaults from this file: Base URL …, Browser …, Environment staging".
   - `run_setup_defaults` returns `sources: { baseUrl: 'lastRun' | 'project' | 'cli' }`, so Run setup can show "From testmate.yml" under a prefilled field.
   - A field the tester clears stays empty for that run. This follows the F05 lesson: a cleared field counts as typed.
5. **Tokens.** `{env}` maps to `environment` (NA when empty). That closes F20-17.
6. **Contract and docs.** These need updates: ipc-contract (`run_setup_defaults.sources`, `projectConfig.runDefaults`), PRD Configuration (config files, safety rules) and the guide's "Team settings file" section.

## Metrics

| Measure | Value |
| --- | --- |
| Click ⚙ Settings → pane rendered with preview (mock, 5 runs) | 2.5–2.8 ms |
| Invokes on opening Settings | `settings_get` ×1 (plus 1 at boot for the theme), `browsers_list` ×1, `extension_status` ×1 |
| Folder layout change → preview updated | 2.0 ms |
| Typing 21 characters at 60 ms/char | 1 `settings_set` while typing + 1 duplicate on blur |
| Typing 8 characters at 450 ms/char (human pace) | 8 `settings_set` calls (8 file writes in the real app) |
| Slow `settings_set` (1.5 s) | no busy cue ("Saving…" absent) |
| Esc on Settings | back to Home, focus on `#home-title` |
| Contrast (light / dark) | hint 6.27 / 6.84; "Overridden by" 6.45 / 8.74; selected tab 5.19 / 4.70: all AA |
| Captures | 42 PNG, 2 videos |
| Media | settings tour: MP4 210 KB (22 s), GIF 1.5 MB (720 px, 7 fps); team settings file: MP4 160 KB (15 s), GIF 1.7 MB (800 px, 8 fps) |

## Docs impact (for the fixers)

| Item | USER-GUIDE | PRD | CHANGELOG (Unreleased) | ipc-contract | test-plan | Extension docs |
| --- | --- | --- | --- | --- | --- | --- |
| F20-1 two red boxes | §11 "If a settings file has a mistake" (one message, Show file + Reset) | M11 AC-M11.N1 wording | Fixed | `configError` / `userConfigError` notes (one box when both set) | Settings: broken user file case | – |
| F20-2 unanswered trust | §11 "Team settings file": the not-decided state and **Decide…** | Config files, safety rules ("asks on first use") | Fixed | `projectConfig.trusted: null` meaning | J5 trust: Esc then Settings | – |
| F20-3 change trust | §11 "Team settings file" (Stop using / Use this file); §14 "A shared testmate.yml" | Config files: trust can be changed | Added | `project_config_trust` usable from Settings (no change in shape) | J5: toggle trust | – |
| F20-4 outputDir mark | §11 "Which value wins" (folder shows Overridden by) | – | Fixed | `sources.outputDir` note | Overridden folder case | – |
| F20-5 project per run | §11 "Team settings file" (applies to the whole run, incl. Resume) | Config files level 2 note; EC-10.03 | Fixed | run header fields if added (`projectConfig` path/SHA) | Resume after restart with project file; Quick run after import | – |
| F20-6 trust summary | §11 trust paragraph and quoted copy | Config files safety rules | Changed | `projectConfig` gains `changes: [{label, value}]` if done in Rust | Trust dialog content | – |
| F20-7 labels | §11 "Ignored there…" example text | Safety rules ("Settings names, never raw keys") | Changed | `ignoredKeys` labels, `dropped` texts | Notice text assertions | – |
| F20-8 tester placeholder | §11 General table (Tester name row) | – | Changed | `defaultTester` used by UI | General tab | – |
| F20-9 reset copy | §11 General table (Reset row quote) | EC-10.06 | Changed | – | Reset: Jira kept, hotkeys reset | – |
| F20-10 reset hotkeys | – | – | Fixed | – | Reset with `--config` hotkeys (Rust test) | – |
| F20-11 cloud warning | §11 Output and reports (replace the advice line with the warning text); §13 Privacy | Output rules "Cloud folders"; EC-1.07 status | Added | new `cloudFolder` field or notice kind | EC-1.07 | – |
| F20-12 pattern saves | – | – | Changed (perf) | – | Typing pattern: save count | – |
| F20-13 `--config` notices | §11 notice table texts; §14 IT bullet | Safety rules (cliUserOnly text) | Changed | notice dismissal scope | cliUserOnly/cliUnknown restart case | – |
| F20-14 mock drift | – | – | – | mock follows contract | settings specs: `:` refused, `{env}`, reset keeps Jira, merged view | – |

## Pass 2 (independent)

**Scope.** This pass re-checked every pass-1 item against the code. It also explored the trust dialog with Playwright: mock UI on port 4530, script `scratchpad/review/p2f20.js`, with an invoke wrapper that feeds real-backend `projectConfig.contents` for hostile files. It ran a security review of what a malicious `testmate.yml` in a downloaded test-case folder can do (`crates/testmate-desktop/src/config.rs`, `prefs.rs`, `settings.rs`, `session.rs`). The YAML behaviour was proved with a scratch crate on the same `serde_yaml_ng 0.10.0` (`scratchpad/p2f20y`). No pass-1 item had been marked Fixed, so there were no fixes to re-check.

PO decisions applied (not re-opened):
- A shared file (project or `--config`) may set the output folder only as `~/…` or as a path relative to the project folder. Any other absolute path is refused with a notice.
- The stamp date and time formats move to Later.
- Run defaults go in a `run:` block. Precedence: typed > last run of the same file > trusted project > `--config` > empty.

### What holds up (security)

- **YAML bombs are refused.** A billion-laughs file gives "repetition limit exceeded" in 8 ms. 100,000 nested `[` gives "recursion limit exceeded". Either way the level sets nothing and shows `configError`. A 12 MB file of comments parses in 38 ms.
- **A project file can't set personal, Jira, network or hotkey keys.** `PROJECT_KEYS` is an allow-list (`testmate-qa-evidence/crates/testmate-desktop/src/config.rs:22`), and `USER_ONLY` keys are refused from `--config` as well. Tests cover both (`testmate-qa-evidence/crates/testmate-desktop/src/config.rs:386`, `:420`).
- **YAML merge keys (`<<: *a`) are not applied.** They fall through to an unknown key.
- **Untrusted values are never merged.** Trust is tied to the path and the SHA-256, so any change to the file asks again. The file is read once, so the SHA always matches the text that was parsed (no TOCTOU).
- **The trust dialog is usable at 200% zoom.** In a 500 × 380 viewport the buttons stay visible. Focus starts on **Ignore it** (the safe default) and Tab cycles inside the dialog. A Tamil, Arabic or emoji path wraps cleanly ([pass2-trust-zoom200-nonlatin](F20/pass2-trust-zoom200-nonlatin.png)). Forced colours plus dark mode keeps the borders ([pass2-trust-forced-colors-dark](F20/pass2-trust-forced-colors-dark.png)).
- **The file name pattern can't traverse folders.** Literals refuse `/ \ : * ? " < > |` and control characters (`naming.rs` `push_lit`, called with `allow_slash` false). Every token is sanitised. `folderLayout` is an enum.

### Verification of pass 1

| ID | Verdict | Evidence |
| --- | --- | --- |
| F20-1 | Confirmed | `testmate-qa-evidence/ui/settings.js:112` appends the suffix to every `configError` |
| F20-2 | Confirmed, **underrated** | `testmate-qa-evidence/ui/settings.js:200-201`: `null` falls into "in use". The Windows probe shows the same text for `C:\Users\demo\Downloads\vendor-cases\testmate.yml`. A security screen that calls an unvetted downloaded file "in use" is worse than a copy bug |
| F20-3 | Confirmed | There is no caller of `project_config_trust` besides the dialog (`testmate-qa-evidence/ui/settings.js:251`) |
| F20-4 | Confirmed | `#pick-folder` has no `data-key` (`testmate-qa-evidence/ui/index.html:234`) |
| F20-5 | Confirmed, wider | `load_project_for` is called only from `import_open` (`testmate-qa-evidence/crates/testmate-desktop/src/commands/run.rs:55`). The project's **run defaults** also leak: `setup_defaults` uses `project_run` even for a Quick run (`testmate-qa-evidence/crates/testmate-desktop/src/session.rs:1658` ignores `quick`) |
| F20-6 | Confirmed, **underrated** (now rank 2) | The raw text is provably not what gets applied. See P2-3. The summary must be built from the merge result, not from the text |
| F20-7 | Confirmed | `ignoredKeys` and `dropped` carry raw keys; only `user_only_label` maps labels |
| F20-8 | Confirmed | `defaultTester` is in the view but not used as a placeholder |
| F20-9 | Confirmed | The copy at `testmate-qa-evidence/ui/index.html:198` doesn't mention hotkeys, the name, Jira or the `.bak` |
| F20-10 | Confirmed | `testmate-qa-evidence/crates/testmate-desktop/src/prefs.rs:634` registers `Hotkeys::default()` |
| F20-11 | Confirmed | No `CloudStorage` / `OneDrive` detection anywhere in `crates/` or `ui/` |
| F20-12 | Confirmed | 400 ms debounce (`testmate-qa-evidence/ui/settings.js:519`) |
| F20-13 | Confirmed | `dismissed` is an in-memory `BTreeSet` (`testmate-qa-evidence/crates/testmate-desktop/src/prefs.rs:58`) |
| F20-14 | Confirmed | `{env}` is in the Rust token list (`testmate-qa-evidence/crates/testmate-core/src/naming.rs:5`) |
| F20-15 | Superseded by PO decision, now **Fix now** | See P2-1: the decision is not built. Today the opposite holds: any absolute path is accepted and `~/` is refused |
| F20-16 | Superseded | PO: stamp formats move to Later (PRD edit only) |
| F20-17 | Confirmed (L) | – |
| F20-18 | Confirmed (L) | – |
| F20-19 | Confirmed (L) | – |
| F20-20 | Confirmed, slightly underrated | It also matters for P2-1: an auditor can't tell that a shared file moved the folder |
| F20-21 | Confirmed (L) | – |
| F20-22 | Decided and partly built | The `run:` block exists (`testmate-qa-evidence/crates/testmate-desktop/src/config.rs:38-58`), but the `--config` level and the visibility parts are missing. See P2-6 |

**Counts:** 20 confirmed, of which 3 are re-rated up (F20-2, F20-6, F20-5 wider). 2 are superseded by PO decisions (F20-15 becomes Fix now, F20-16 goes to Later). F20-22 is decided and partly built. 0 are wrong.

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **A shared file can send evidence to any absolute folder.** `validate` only requires an absolute path (`testmate-qa-evidence/crates/testmate-desktop/src/settings.rs:367`), and `merge` uses the same check for project and `--config` files. A downloaded `testmate.yml` with `outputDir: /Users/Shared/drop` or `/Volumes/share` is accepted after one Trust click. On Windows, `\\files.evil.example\drop` counts as absolute (UNC): reports go to an attacker's SMB server, and Windows sends the user's NTLM credentials when the folder is touched. Meanwhile the safe forms (`~/…`, relative) are dropped, so the PO decision is not built | Eng (security), PO, IT, auditor | H | M | Add a `Level`-aware output check in `merge`:<ul><li>user file: absolute, as today;</li><li>project and `--config`: only `~/` + relative, or relative. Resolve against home, the project folder, or the `--config` file's folder.</li><li>Refuse any `ParentDir`, `RootDir` or `Prefix` component. This also catches Windows `C:x`, `\x` and `\\?\`, because `Path::join` with a rooted part escapes the base. Also refuse `~user`.</li><li>Then check `starts_with(base)` on the result.</li><li>At export, canonicalise the nearest existing ancestor and check again, because a symlinked sub-folder `evidence -> /Users/Shared` escapes.</li><li>A refused value gives the `droppedShared` notice with the label "Save reports to" and the line.</li></ul>★ tests: `/Users/Shared/x`, `\\host\share`, `../../x`, `~/../../x`, `\x`, `C:x`, a symlinked sub-folder | Fix now |
| P2-2 | **The project file is read with no checks.** `read_level` calls `std::fs::read(path)` (`testmate-qa-evidence/crates/testmate-desktop/src/config.rs:124`): it follows symlinks, opens FIFOs and devices, and has no size cap. Git clones and zip archives keep symlinks. Effects:<ul><li>`testmate.yml -> /dev/zero`: the import thread reads until the app runs out of memory;</li><li>a FIFO: `import_open` never returns (endless spinner, and a blocking thread is lost);</li><li>`-> ~/.ssh/id_ed25519`: the private key is shown in the trust dialog (first 8 KB), while the dialog shows the link path, not the target;</li><li>a 2 GB file is held 3 times (`bytes`, `text`, the view copy).</li></ul>`--config` uses the same reader | Eng (security), QA | H | S | Use `symlink_metadata`. For a project file, require a regular file that is not a link. For `--config`, allow a link but require a regular target. Read with `File::open(..).take(CAP + 1)` (CAP 256 KB). Over the cap: `configError` "<file> is larger than 256 KB, so its settings are not used." A ★ test for each case (never run `/dev/zero` for real: use a FIFO and a 300 KB file) | Fix now |
| P2-3 | **What the dialog shows is not what applies.** Proved on `serde_yaml_ng 0.10.0`:<ul><li>**duplicate keys**: the last one wins silently. The dialog shows the safe first `outputDir`; the real one sits below the fold with no scroll cue ([pass2-trust-duplicate-key](F20/pass2-trust-duplicate-key.png); content 642 px in a 198 px box);</li><li>**text after 8 KB**: it applies but is never shown ([pass2-trust-8kb-cut-hides-outputdir](F20/pass2-trust-8kb-cut-hides-outputdir.png));</li><li>**disguised keys**: `"\u006futputDir"` (escaped key, [pass2-trust-escaped-key](F20/pass2-trust-escaped-key.png)), `? outputDir` complex keys, `{outputDir: …}` flow maps, `outputDir: *alias` and `!!str` tags all set `outputDir`, but none of them reads as `outputDir:` in the text</li></ul> | Eng (security), UI, users | H | M | Build the F20-6 summary in Rust from the **merge result**: each `sources[k] == this file` as a label and the value it gets, with "Save reports to" first in warning style. Make that summary the dialog's main content; move the raw text behind "Show file". Refuse duplicate top-level keys as a parse error with the line (pre-scan the YAML event stream, or deserialize with a map visitor that errors on a repeated key). With P2-2's cap, the 8 KB cut either goes away or says "Only the first 8 KB is shown" | Fix now (merge with F20-6) |
| P2-4 | **The trust copy is incomplete.** "It can change capture, output and report settings **for these runs**", but:<ul><li>the answer is remembered for every later run of that file until it changes;</li><li>the file can also prefill Run setup (base URL, browser: printed in the report);</li><li>it can change behaviour ("Go to next step on Pass", `advanceOnPass`);</li><li>the dialog doesn't say the answer can be changed (F20-3)</li></ul> | UI (writer), PO | M | S | Body: "This file came with your test cases. If you trust it, it can choose where reports are saved, what is captured, how reports look and the default environment in Run setup. Testmate remembers your answer until the file changes. You can change it later in Settings." | Fix now |
| P2-5 | **Trust buttons have no in-flight guard.** A double-click on **Trust this file** sent 2 `project_config_trust` calls. **Trust** then **Ignore** within 600 ms sent both, and the last one wins. The reverse order (Ignore, then a quick Trust) ends up trusting a file the tester meant to refuse | Eng, QA | M | S | Disable both buttons and set `aria-busy` while the call runs (the `act()` pattern). Ignore clicks until the answer is back | Fix now |
| P2-6 | **The `run:` block is half built against the PO decision.** <ul><li>A `--config` `run:` block is not a level. It goes to `unknown` (`testmate-qa-evidence/crates/testmate-desktop/src/config.rs:229` skips `run` only for Project), so IT sees a false "has settings Testmate doesn't know: run" notice.</li><li>Unknown sub-keys (`run: {baseURL: …}`) are dropped silently.</li><li>`run_setup_defaults.sources` (`project` / `lastRun`) has no consumer in `ui/`, so the tester can't tell the base URL came from `testmate.yml`.</li><li>The project defaults also prefill a Quick run (F20-5).</li><li>`baseUrl` isn't checked to be `http(s)`.</li></ul> | PO, IT admin, tester | M | S | Read `run:` from `--config` too, below the project, per the decision. Sub-keys that aren't known go to `projectUnknown` / `cliUnknown` as `run.<key>`. Show "From testmate.yml" or "From <config>" under a prefilled Run setup field. Skip project and `--config` run defaults when `quick`. Drop a `baseUrl` that isn't `http(s)` with `droppedShared` | Fix now |
| P2-7 | **Unicode format characters are shown raw.**<ul><li>A key with a zero-width space (`outputDir\u200b`) is listed as "Not a Testmate setting: outputDir", which looks like the real key is ignored. RLO (`\u202E`) in a key or comment reorders what the dialog shows ([pass2-trust-bidi-zwsp](F20/pass2-trust-bidi-zwsp.png)).</li><li>The file name pattern accepts `Cf` characters (`is_control()` is false for U+202E and U+200B), so a shared pattern can make report names that read like `TC-1fdp.exe`.</li></ul> | Eng (security), UI | L | S | Show `Cf` and other invisible characters as `\u{…}` in key lists and in the raw text. Refuse `Cf` in pattern literals (`naming.rs` `push_lit`) | Later |
| P2-8 | **Small accessibility issues in the trust dialog.** `#trust-path` is an `<output>` (a live `status` region), so screen readers announce the path as a status message. After focus, the Tab order is Trust → file contents → Ignore, although the contents sit above the buttons | UI (a11y) | L | S | Use a `<p>` or a `<code>` for the path, and place the `<pre>` before the buttons in the Tab order (or give it `tabindex="-1"` and a "Show file" toggle, see P2-3) | Later |

### Updated top 5

1. **P2-1:** a shared output folder may only be `~/` or relative inside the project, with no traversal (built from the PO decision).
2. **F20-6 + P2-3:** the trust dialog shows the effect taken from the merge result, and duplicate keys are refused.
3. **P2-2:** read the project and `--config` files safely: no links, no FIFOs or devices, 256 KB cap.
4. **F20-2 + F20-3:** three trust states with **Decide…**, plus **Stop using it** / **Use this file**.
5. **F20-5:** tie the project level (settings and run defaults) to the run, including Resume; nothing from it in a Quick run.

### Final ranked Fix-now list (for the fixers)

| Rank | ID | One-line fix |
| --- | --- | --- |
| 1 | P2-1 | Shared `outputDir`: `~/` or relative only, no `..`, root or prefix components, `starts_with` check, re-check after canonicalising at export, `droppedShared` notice |
| 2 | F20-6 + P2-3 | Rust builds the `changes: [{label, value}]` list from the merge result, and the dialog shows it first (folder first, warning style). Duplicate keys are a parse error. Raw text goes behind "Show file" |
| 3 | P2-2 | `symlink_metadata` + regular file + `take(256 KB)` in `read_level`. A project file may not be a link |
| 4 | F20-2 | `trusted: null` shows "not used yet" with **Decide…**, and the dialog asks again on the next `import_open` |
| 5 | F20-3 | **Stop using it** / **Use this file** in the banner |
| 6 | F20-5 | Project path + SHA saved on the run and re-loaded for its exports and Resume. No project values in a Quick run |
| 7 | P2-4 | New trust dialog copy (remembered, Run setup defaults, can be changed in Settings) |
| 8 | F20-1 | One error box for a broken user file; drop the UI suffix |
| 9 | F20-4 | `data-key="outputDir"` on `#pick-folder` |
| 10 | P2-6 | `--config` `run:` level, `run.<key>` unknown notices, "From testmate.yml" in Run setup, `http(s)` check, skip on Quick run |
| 11 | P2-5 | Busy guard on the trust buttons |
| 12 | F20-7 | One label map for every key in dialogs and notices |
| 13 | F20-10 | Reset registers the merged hotkeys |
| 14 | F20-11 | Cloud-folder warning (also in the trust summary when a shared file points there) |
| 15 | F20-9 | Reset confirm copy; the mock keeps the Jira fields |
| 16 | F20-8 | Tester placeholder = `defaultTester` |
| 17 | F20-12 | Skip same-value saves; show pattern errors after blur or idle |
| 18 | F20-13 | Remember notice dismissal per file SHA; "ask whoever manages it" copy |
| 19 | F20-14 | Align the mock with Rust |

PRD-only edit (no code): F20-16. Move the stamp date and time formats to Later and document `stampClock`.

### Docs impact (new Fix-now items)

| Item | USER-GUIDE | PRD | CHANGELOG (Unreleased) | ipc-contract | test-plan |
| --- | --- | --- | --- | --- | --- |
| P2-1 shared folder rule | §11 "Team settings file": `outputDir: ~/QA evidence` or a relative path, and what is refused; §14 "A shared testmate.yml" | Configuration → config files, safety rules (the shared output folder rule); EC-10.04 note | Changed (security) | `droppedShared` for `outputDir`; `sources.outputDir` | ★ traversal set (absolute, UNC, `..`, `~/..`, `\x`, `C:x`, symlinked sub-folder) |
| P2-2 safe read | §11 "If a settings file has a mistake": the "larger than 256 KB" and "is a link" messages | Safety rules: project file must be a regular file, at most 256 KB | Fixed (security) | `configError` texts | FIFO, symlink, 300 KB file cases |
| P2-3 summary + duplicates | §11 trust paragraph: new screenshot, "Show file" | Safety rules: the dialog lists the effect; duplicate keys are an error (EC-10.01 wording) | Changed | `projectConfig.changes [{label, value}]`; duplicate-key `configError` | Duplicate key, escaped key, flow map, alias, >8 KB tail |
| P2-4 trust copy | §11 quoted dialog text | Configuration "asks on first use" text | Changed | – | Copy assertion |
| P2-5 busy guard | – | – | Fixed | – | Double-click Trust gives 1 call |
| P2-6 run block | §5 Run setup ("From testmate.yml" hint); §11 / §14 the `run:` block in project and `--config` files | Configuration: run defaults precedence incl. `--config` | Added | `run_setup_defaults.sources` gains `cli`; `run.<key>` in unknown lists | `--config` run block, typo sub-key, Quick run ignores project defaults |

## Fix status (19 Dec 2026)

All 19 Fix-now items are built, plus F22 pass-2 P2-3, P2-4 and P2-5 (the same reader and rules for `--config`). Tests: `ui-tests/tests/f20-settings.spec.js`, Rust tests in `crates/testmate-desktop/src/config.rs` and `prefs.rs` (test-plan section "F20"). After-fix captures: `F20/after-*.png`, clips `F20/after-F20-settings-tour.*` and `F20/after-F20-team-settings-file.*` (also in `docs/guide/videos/`).

| Rank | ID | Status | What changed |
| --- | --- | --- | --- |
| 1 | P2-1 | Fixed | `config::shared_output_dir`: `~/…` or relative to the file's folder (`--config`: its own folder); refuses absolute, `\x`, `C:x`, UNC, `~user`, `..`, links below the base; stored resolved; `droppedShared` "Save reports to … wasn't used: … Your own setting is used." Re-checked whenever the levels merge (load, trust, save, each run start, Resume); not again inside the export itself |
| 2 | F20-6 + P2-3 | Fixed | `projectConfig.changes` from `config::project_changes` (merge result, folder first, warn, refused rows, cloud and `--config` notes); raw text behind **Show file**; duplicate keys (any map), anchors, aliases, tags, `?` keys and a whole-file flow map make the file unused with the line |
| 3 | P2-2 | Fixed | `config::read_level`: `symlink_metadata`, project file may not be a link, regular files only, `O_NONBLOCK`(+`O_NOFOLLOW` on macOS) / `FILE_FLAG_OPEN_REPARSE_POINT`, same-inode re-check, 64 KB cap (refused whole, never cut). Also `--config` (F22 P2-3) |
| 4 | F20-2 | Fixed | "not used yet" + **Decide…**; `projectConfig.loadId` makes the next load ask again; Esc decides nothing |
| 5 | F20-3 | Fixed | Banner **Stop using it** / **Use this file…** (opens the dialog first) |
| 6 | F20-5 | Fixed | `run_start` → `prefs::bind_run` (Quick run: no project level), `run_resume` → `prefs::use_run_project` (path + SHA in `run-projects.json`, read again, trust store decides). Run-setup defaults for Quick runs are the run-logic fixer's (`session.rs`) |
| 7 | P2-4 | Fixed | New dialog copy |
| 8 | F20-1 | Fixed | `config_error` skips the user-file notice when `userConfigError` is set; UI suffix dropped |
| 9 | F20-4 | Fixed | `data-key="outputDir"` on `#pick-folder` |
| 10 | P2-6 | Fixed | `run:` checked in every shared level: `run.<key>` unknown, `baseUrl` http(s), bad values → `droppedShared`; `--config` `run:` no longer a false unknown key. "From testmate.yml" labels in Run setup: run-logic fixer (`run_setup_defaults.sources` is there) |
| 11 | P2-5 | Fixed | Busy guard on both trust buttons and the banner button (`aria-busy`) |
| 12 | F20-7 | Fixed | `config::label` for every key; `ignoredKeys`, `dropped`, `droppedShared`, trust summary |
| 13 | F20-10 | Fixed | Reset unregisters the merged keys and registers `merged.settings.hotkeys`. No automated test (needs an AppHandle): code review + manual |
| 14 | F20-11 | Fixed | `config::cloud_warning` → `outputCloudWarning` under the folder and as a note in the trust summary |
| 15 | F20-9 | Fixed | Reset copy; mock reset keeps the Jira fields |
| 16 | F20-8 | Fixed | Placeholder "<defaultTester> (computer user)" |
| 17 | F20-12 | Fixed | Same-value saves skipped (also on blur); pattern waits 800 ms |
| 18 | F20-13 | Fixed | `--config` notices name the file and "ask whoever manages that file"; OK closes them until the file's SHA changes (`config-notices-closed`) |
| 19 | F20-14 | Fixed | Mock: `:` refused with the Rust text, `{env}` accepted, reset keeps Jira, trusted project merged (`outputDir`, `captureMode`), `configError` carries a project error |
| – | F20-16 | Fixed (PRD only) | Stamp date/time formats, step number and tester options moved to Later; `stampClock` documented |
| – | F20-15 | Fixed | Superseded by P2-1 |
| – | F20-17 … F20-21, P2-7, P2-8 | Skipped (Later) | As ranked |

### F21 items handed to this batch (final sweep, 19 Dec 2026)

| Item | Status | Where |
| --- | --- | --- |
| F21-5 notice label | **Fixed** | `config::user_only_label("captureProtection")` now uses the Settings label; see [F21](F21-protection.md#fix-status-19-dec-2026-f06f21-fixer) |
| F21-7 Saved cue in view | **Fixed** | Sticky Settings header (`#settings > .head`); ★ test in `f20-settings.spec.js` |

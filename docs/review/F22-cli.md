# F22 — Command line: help, version, `--config`, unknown commands, Windows `testmate-verify.cmd` — review pass 1

**Summary.** The installed app answers `--help` / `-h` / `help`, `--version` / `-V` and a typo such as `verfy` in about 10 ms. It never opens a window for these, prints to the right stream (help to stdout, errors to stderr), and uses exit codes 0 and 3 as documented. `verify` itself was reviewed in F15 and is not covered here. The weak spots are where the CLI meets real deployment. Any other flag, such as `-v` or `--config=team.yml`, silently opens the app, so a CI job waits forever. A missing or broken team `--config` file is silent on the terminal and on Home, and Settings explains it with text written for a different case.

**Why it matters.** Three groups depend on this surface. CI engineers script `verify` and `--version`, IT admins push one `--config` file to every tester, and auditors need to tie evidence to an exact build. For all three, a silent failure is the worst outcome: a job that hangs, or a team policy that is never applied while nobody can tell.

![Terminal: --version, --help, a typo (exit 3), verify with no folder (exit 3), verify --help (exit 2), a non-ASCII folder (exit 0), then -v, which opens a window and never returns](F22/F22-cli.gif)

[Watch the full video (MP4)](F22/F22-cli.mp4)

<video controls width="800" src="F22/F22-cli.mp4"></video>

The user guide uses a shorter cut that ends before the `-v` step: [F22-cli-guide.mp4](F22/F22-cli-guide.mp4).

## How it was tested

- **Real binary.** Everything was run against `~/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence` (0.1.0, built 19 Dec 11:26). Script: `scratchpad/f22/run.sh <label> -- <args>`. It records the exit code, stdout, stderr and duration, and kills the app if it is still running after 5 s (that means a window opened). Every case that opens a window ran with `HOME=scratchpad/f22/home`, so the tester's real app data was never touched.
- **Terminal clip.** Real output captured with `spawnSync` from the installed app, typed into a terminal-styled page and recorded (`scratchpad/review/f22.js`, `ONLY=term`). The last `-v` step is a comment, because that command opens a window.
- **In-app notices.** The mock UI on port 4522 (`ONLY=shots`, `ONLY=ov`), fed with the exact strings the backend builds (`prefs.rs` load_notice, `config.rs` read_level, `cli_user_only_text`). The real GUI was not screenshotted: capture protection is on by default, and a screen grab would include the tester's own desktop.
- **Code read.** `crates/testmate-desktop/src/main.rs` (`cli_config`, `main`), `crates/testmate-desktop/src/commands/verify.rs` (`early`, `early_main`, `usage_for`, `program_name`, `console::attach`), `crates/testmate-desktop/testmate-verify.cmd`, `crates/testmate-desktop/src/prefs.rs` (`Prefs::load`, `config_error`), `crates/testmate-desktop/src/config.rs` (`read_level`, `USER_ONLY`), `ui/settings.js` (`settings-config-error`, `renderLevels`), and `crates/testmate-desktop/tauri.windows.conf.json` (the `.cmd` ships next to the exe).

### Probe results (installed app, macOS)

| argv | stdout | stderr | Exit | Verdict |
| --- | --- | --- | --- | --- |
| `--help`, `-h`, `help` | version line + usage | — | 0 | OK, ~12 ms |
| `--version`, `-V` | `Testmate QA Evidence 0.1.0` | — | 0 | OK, ~9 ms. No commit, date or target (F22-12) |
| `verfy /x`, `Help` | — | `Unknown command: verfy` + usage | 3 | OK |
| `verify` / `verify a b` | — | `Usage: "Testmate QA Evidence" verify <run folder>` | 3 | Code is right. The name shown can't be typed as is (F22-5) |
| `verify --help` | — | `This isn't a run folder. Choose the folder with manifest.json.` | 2 | Wrong: this should print usage (F22-4) |
| `verify "Résultats/தமிழ் 测试 🧪/TC-014 Commande"` (NFC and NFD, relative and absolute) | rows + "All 6 files are unchanged since export." | — | 0 | OK |
| `--verify <same>` | same | — | 0 | OK, but the alias is not documented |
| `verify … \| head -1` | first row | — | (pipe) | OK: no panic on a broken pipe (`let _ = write!`) |
| **`-v`, `--Version`, `-help`, `--verbose`** | — | — | **window opens, never exits** | F22-1 |
| **`--config=team.yml`** | — | — | **window opens; the file is ignored with no notice at all** | F22-1, F22-3 |
| **`team.yml`** (forgot `--config`), **`vérifier`**, `/?`, `"verify --help"` as a single argument | — | — | **window opens** | F22-1 |
| `-psn_0_12345` | — | — | window opens | By design (macOS Finder launch) |
| `--config /nope.yml` | — | **nothing** | window opens | F22-2: no hint on the terminal |
| `--selftest` | JSON | — | 0 (1.2 s) | OK; writes only to the temp folder |
| `--version`, `verify`, a typo, **while a GUI instance is open** | normal | normal | 0 / 0 / 3 | OK: the CLI is independent |
| `--config /nope.yml` while a GUI is open | — | — | a **second** GUI starts | Known: no single-instance guard (F12) |

## Screenshots

| State | File |
| --- | --- |
| Full CLI session (real output) | [01-cli-session](F22/01-cli-session.png) |
| Typo → exit 3, nothing on stdout | [02-cli-typo-and-usage](F22/02-cli-typo-and-usage.png) |
| Home after starting with a missing `--config` file: no notice | [light](F22/03-home-missing-config-silent-light.png) · [dark](F22/03-home-missing-config-silent-dark.png) |
| Settings: the only mention of the missing file, with misleading text | [light](F22/04-settings-missing-config-light.png) · [dark](F22/04-settings-missing-config-dark.png) |
| Settings: invalid YAML in the `--config` file (line number) | [light](F22/05-settings-invalid-yaml-light.png) · [dark](F22/05-settings-invalid-yaml-dark.png) |
| Home: `cliUserOnly` + `cliUnknown` notices, each with OK | [light](F22/06-home-user-only-and-unknown-light.png) · [dark](F22/06-home-user-only-and-unknown-dark.png) |
| Settings: "Overridden by" on Folder for each run; none on Save reports to | [07-settings-overridden-by](F22/07-settings-overridden-by.png) |

## Persona findings

**Product owner (PM, team lead).**
- *Works:* help, version and typo handling are fast and safe. Personal settings such as Hide from screenshots can't be pushed by `--config`, and the app says so instead of failing silently ([06](F22/06-home-user-only-and-unknown-light.png)). Non-ASCII run folders work.
- *Problems:* the deployment story is fragile. A team file with a typo in its path or a bad YAML line leaves every tester on personal settings, and nobody sees it unless they open Settings ([03](F22/03-home-missing-config-silent-light.png), [04](F22/04-settings-missing-config-light.png)). The user guide still says the usage names `testmate-desktop`, which is no longer true (F22-6).
- *Ideas:* a "Team settings" line in About (path and number of values applied). A `config check` command so IT can lint the file before pushing it (F22-8, owner decision).

**UI designer / UX writer / accessibility.**
- *Works:* the usage text is short and aligned, and the exit-code meanings sit next to the command. The notices use Settings labels, never raw keys. Light and dark notices are legible.
- *Problems:*
  - [04](F22/04-settings-missing-config-light.png) reads "team.yml (--config) could not be read. The app started with default settings; saving a change writes a fresh file." Both halves are false for `--config`: the tester's own settings still apply, and the team file is never written. The suffix comes from the user-file error (`ui/settings.js:111-112`). The path is relative and gives no reason (not found, or no permission?).
  - The usage line `"Testmate QA Evidence" verify <folder>` can't be pasted: the program isn't on PATH, so it gives "command not found" (F22-5).
  - "Save reports to" set by `--config` shows no "Overridden by", and **Change…** stays active ([07](F22/07-settings-overridden-by.png), F22-9).
- *Ideas:* one notice style for every team-file problem, with the absolute path, the reason and a **Show file** button.

**Engineer (backend, security, performance).**
- *Works:* `early()` runs before TLS, the browser host and Tauri, so help, version and typos cost ~10 ms and no window. Errors go to stderr. Broken pipes are ignored. `console::attach` only attaches when stdout has no handle, so redirects keep working on Windows. `--config` can't set `USER_ONLY` keys (`crates/testmate-desktop/src/config.rs:47`). The `.cmd` ships through `tauri.windows.conf.json` resources, and its pass-through list is pinned by a unit test.
- *Problems:*
  - `early()` returns `None` for **any** argument starting with `-`, and for any word with a non-`[A-Za-z0-9_-]` character (`crates/testmate-desktop/src/commands/verify.rs:270-283`). So `-v`, `--verbose`, `--config=team.yml`, `team.yml` and `vérifier` all fall through to the GUI (F22-1).
  - `cli_config` (`crates/testmate-desktop/src/main.rs:114-118`) supports only `--config <path>`. A missing value or the `=` form is silently ignored, and a second `--config` is ignored too (F22-3).
  - A missing file only sets `load_notice` (`crates/testmate-desktop/src/prefs.rs:152-154`). That **replaces** any user-file notice, is cleared by the next settings save (`prefs.rs:176`), and prints nothing on stderr (F22-2).
  - The relative `--config` path is not made absolute. A Dock, `open --args` or launchd start has cwd `/`, so `team.yml` fails there (F22-11).
- *Performance:* `--version` median 9 ms, `--help` 12 ms, `verify /nope` 10 ms (15 runs each, including spawn). `--selftest` 1.2 s.

**QA (functional, exploratory, basics checklist).**
- *Basics:*
  - "An error message for every failure": fails for `--config` with a missing file (no stderr), a missing value or the `=` form (no message anywhere), and unknown flags (no message; the app opens).
  - "Limits for every input": `--config` has no size or type check before YAML. That's acceptable, because the file is IT-owned.
  - "Behaviour on restart": OK. The file is read at every start.
- *Found:*
  - `verify --help` gives exit 2 "not a run folder" (F22-4).
  - A help request inside a wrapper on Windows (`testmate-verify /?`) becomes `verify /?`, which also gives exit 2 "not a run folder".
  - The guide's table misses `help`, `--selftest` and `--verify` (F22-6).
- *Windows, not run (no Windows machine):* in `"C:\Run folder\"` the trailing `\"` is read by the Windows argument parser as an escaped quote. Verify then gets `C:\Run folder"` and says "not a run folder". PowerShell tab-completion produces exactly this form (F22-10).

**Real users.**
- *CI engineer:* "I typed `-v` out of habit and my pipeline hung for 6 hours until the runner timed out." That is F22-1. They also want `verify --json` and `--version` with a commit hash (F22-12).
- *IT admin deploying team settings:* "I pushed `--config=/Library/Testmate/team.yml` in the launch agent and nothing happened, with no error anywhere." That is F22-1 and F22-3. "When the file is wrong, I want testers to see it on Home, and I want to lint it before I push it" (F22-2, F22-8). They also need an absolute-path rule in the docs (F22-11).
- *Auditor:* help and version are clear, and verify works on non-ASCII folders. But `--version` says only `0.1.0`, so evidence can't be tied to an exact build (F22-12). Exit codes are documented and match the code.
- *New tester:* never sees the CLI. They only see the effect of a broken team file, and it's invisible to them (F22-2).

## Ranked list

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| F22-1 | Unknown flags (`-v`, `--verbose`, `-help`), `--config=FILE`, a bare file name (`team.yml`) and non-ASCII words silently open the app. In CI or a script, the command never returns ([01](F22/01-cli-session.png), probe table). | CI eng, IT admin, QA | H | S | In `early()`, answer `Unknown` (exit 3, usage on stderr) for any first argument that is not a known command or flag. Known flags: `--config`, `--selftest`, `--verify`. Still open the app for macOS `-psn_*`, Cocoa `-NS*` / `-Apple*` defaults, `chrome-extension://` origins, and anything with `/` or `\` (a browser's manifest path). Add a ★ test with `-v`, `--verbose`, `team.yml`, `vérifier`. | Fix now |
| F22-2 | A missing, unreadable or invalid `--config` file is silent on the terminal and on Home. Settings is the only place it shows, and its text says "started with default settings; saving a change writes a fresh file", which is false for `--config`. The path is relative and no reason is given. The notice also replaces any user-file notice and disappears after the next settings save ([03](F22/03-home-missing-config-silent-light.png), [04](F22/04-settings-missing-config-light.png), [05](F22/05-settings-invalid-yaml-light.png)). | IT admin, PO, designer, new tester | H | S–M | Add a separate `cliConfigError` notice on Home and Settings with the absolute path and the reason, for example: "The team settings file /Users/Shared/Testmate/team.yml can't be read (not found). Team settings are not applied; your own settings are used." Add a **Show file** action, and print the same line to stderr at start. Keep `load_notice` for the user file only, and don't append the user-file suffix to it. | Fix now |
| F22-3 | `--config` with no value, the `--config=FILE` form, and a second `--config` are all silently ignored (`main.rs:114-118`). | IT admin | M | S | Accept `--config=FILE`. If `--config` has no value, answer exit 3 with "--config needs a file path." For two `--config` flags, use the last one, as most CLIs do, and say so in the help. Check this in `early()` so it fails before any window. | Fix now |
| F22-4 | `verify --help` / `verify -h` give "This isn't a run folder…", exit 2. | CI eng, QA | M | S | In `verify::cli`, treat `--help` / `-h` after `verify` as a request for usage: print it on stdout and exit 0. | Fix now |
| F22-5 | The usage and the verify usage error name `"Testmate QA Evidence"`. It is not on PATH, so pasting it gives "command not found" ([01](F22/01-cli-session.png)). | CI eng, auditor | M | S | On macOS and Linux, print the full `current_exe()` path in usage (quoted), or add a `Program: <full path>` line. Keep `testmate-verify` on Windows. | Fix now |
| F22-6 | The user guide (§8 "From the command line") is stale. It says `testmate-verify.cmd` "only runs verify" (it now passes `--help` / `-h` / `help` / `--version` / `-V` through), and that the usage "calls the program testmate-desktop" (it no longer does). The table misses `help`, `--selftest`, the `--verify` alias, help on stdout vs errors on stderr, and what happens with unknown flags. | All CLI users | M | S | Docs only: correct the two sentences and complete the table. | Fix now |
| F22-7 | There is no `testmate` command on PATH. Scripts hard-code `/Applications/…app/Contents/MacOS/…`, which breaks for per-user installs in `~/Applications` (as on this machine) and for Windows per-user installs. | CI eng, IT admin | M | M | Settings → About → "Install command-line tool" (symlink to `/usr/local/bin/testmate` or `~/.local/bin`), and an opt-in "add to PATH" in the Windows installer. | Owner decision |
| F22-8 | There is no way to check a `--config` file without launching the GUI. IT can't lint `team.yml` in its MDM pipeline. | IT admin | M | M | Add `config check <file>`. It prints the values applied, the personal keys refused, the unknown keys and any parse error with its line, and exits 0 / 1 / 2. It reuses `config::read_level` + `merge`. | Owner decision |
| F22-9 | "Save reports to" (`outputDir`) set by `--config` shows no "Overridden by", and **Change…** stays active. The tester picks a folder, it is saved to the user file, and it never takes effect ([07](F22/07-settings-overridden-by.png); mock, the code path is the same). | Tester, IT admin | M | S | Give the `outputDir` display and **Change…** a `data-key="outputDir"` (or handle it in `renderLevels`), so the hint shows and the button is disabled. Check every key in `config.rs` against a `data-key`. | Fix now |
| F22-10 | Windows (not run): `testmate-verify "C:\Run folder\"` loses the folder to the `\"` escape, so the app sees `C:\Run folder"` and says "not a run folder". PowerShell tab-completion produces this form. | CI eng (Windows) | M | S | On Windows, trim a trailing `"` (and whitespace) from the verify path, and add a test with a trailing backslash. Verify on Windows CI. | Later |
| F22-11 | A relative `--config` path resolves against cwd. Started from the Dock, by `open --args` or by launchd, cwd is `/`, so `team.yml` fails. | IT admin | L | S | Make the path absolute at start (fold this into the F22-2 notice). Docs: "use an absolute path". | Later |
| F22-12 | `--version` prints only `0.1.0`: no commit, build date or target. An auditor can't tie a report to an exact build, and there is no `--version --json` for scripts. | Auditor, CI eng | L | S | `Testmate QA Evidence 0.1.0 (abc1234, 2026-12-19, aarch64-apple-darwin)` from `build.rs` env vars. | Later |
| F22-13 | `verify` has no machine-readable output (`--json`). CI has to parse padded text columns. | CI eng | L | M | `verify --json <folder>` printing the existing `VerifyView` serde shape. | Later |
| F22-14 | No visible sign that a team file is active: Home and Settings → General look the same with or without `--config`. | IT admin, tester | L | S | Add a line in Settings → About: "Team settings: <path> (N values)". | Later |

## Metrics

| What | Value |
| --- | --- |
| `--version` (spawn + exit, median of 15) | 9 ms (min 6, max 30) |
| `--help` | 12 ms (min 7, max 28) |
| `verify /nope` (error path) | 10 ms |
| `--selftest` | 1.2 s |
| Arguments probed on the real binary | about 30 (10 of them open a window) |
| Screenshots | 11 (1 terminal session, 1 terminal crop, 9 mock UI in light and dark) |
| Clip | F22-cli.mp4 157 KB / GIF 923 KB (22 s); guide cut F22-cli-guide.mp4 89 KB / GIF 111 KB (16 s) |

## Docs impact (for the fixers)

| Fix-now item | Docs to change when fixed |
| --- | --- |
| F22-1 | USER-GUIDE §8 "From the command line" (the unknown-command row: flags now give exit 3 too); CHANGELOG; test-plan (new negative CLI cases); PRD S3b / deployment note only if the accepted-flag list is written down |
| F22-2 | USER-GUIDE §11 settings levels (new notice text and where it shows); ipc-contract (new notice kind `cliConfigError` in `notices`); mock-backend.js flag; CHANGELOG; test-plan |
| F22-3 | USER-GUIDE §8 command table (`--config=FILE`, a missing value gives exit 3) and §11 levels; CHANGELOG; test-plan |
| F22-4 | USER-GUIDE §8 (`verify --help`); CHANGELOG |
| F22-5 | USER-GUIDE §8 (the usage sample now shows the full path); CHANGELOG |
| F22-6 | USER-GUIDE §8 only (this item is the docs fix) |
| F22-9 | USER-GUIDE §11 "Overridden by" note (covers Save reports to); CHANGELOG; test-plan |

## Pass 2 (independent)

**How it was checked.** The CLI parser was re-derived from the code before reading pass 1: `crates/testmate-desktop/src/commands/verify.rs` (`early`, `wanted`, `cli`, `usage_for`, `program_name`, the ★ tests), `crates/testmate-desktop/src/main.rs` (`cli_config`, `main`), `crates/testmate-desktop/src/config.rs` (`read_level`, `merge`, `run_defaults`, `USER_ONLY`), `crates/testmate-desktop/src/prefs.rs` (`load`, `notices`), `crates/testmate-desktop/src/settings.rs` (`validate`) and `ui/settings.js`. About 25 new argument lists were run on the installed app (0.1.0, built 19 Dec 11:26) with the same 5 s guard as pass 1. Every case that opened a window used a throwaway `HOME`. A FIFO `--config` case was checked with `sample(1)` to see where the main thread blocks. No screenshot of the real screen was taken: the terminal images show real output rendered into a page, and the notice shots come from the mock UI on port 4533. Script: `scratchpad/review/p2f22.js`; probe output: `scratchpad/p2f22/probes2.txt`. Nothing had been marked Fixed when this pass ran, and the code matched the installed build.

### Verification of pass 1

| ID | Verdict | Evidence / note |
| --- | --- | --- |
| F22-1 | **Confirmed, underrated** | `early()` (`verify.rs`) checks only `args[1]`, and returns `None` for anything that starts with `-` or contains a non-`[A-Za-z0-9_-]` character. The scope is wider than pass 1 found: see P2-1 and P2-2. Pass 1 proposed keeping `-NS*`, `-Apple*` and paths as exceptions. The PO has overruled that: only `-psn_*` opens the app. The browser host start (`chrome-extension://…`) must also keep working: it is neither a flag nor a bare word, but see P2-9. |
| F22-2 | Confirmed | `prefs.rs:152-154` sets only `load_notice` (replaced, cleared by `save_user_file` at `prefs.rs:176`). `ui/settings.js:111-112` appends the user-file suffix. Nothing goes to stderr (probe: empty stderr). |
| F22-3 | Confirmed | `cli_config` (`main.rs:114-118`) uses `position(== "--config")`, so the first one wins. `--config` with no value opened the app with no message (probe). |
| F22-4 | **Confirmed, underrated** | `verify --help`, `verify -h` **and `verify --version`** all give exit 2 "This isn't a run folder." `verify ""` also gives exit 2 where it should give 3 ([pass2-01](F22/pass2-01-verify-help-and-extra-args.png)). |
| F22-5 | **Partly wrong** | Right for the Mac. Wrong to "keep `testmate-verify` on Windows": the installer adds nothing to PATH (`tauri.windows.conf.json` only ships the `.cmd` as a resource), so `testmate-verify <folder>` is just as untypeable there. The Windows usage should show the full path of the `.cmd`, `"%LOCALAPPDATA%\…\testmate-verify.cmd"` (from `current_exe()`'s folder). |
| F22-6 | Confirmed | `docs/USER-GUIDE.md:758` ("only runs verify") and `:767` ("calls the program testmate-desktop") are both stale. |
| F22-7 | Decided (PO): Later | There is no `testmate` on PATH for now. |
| F22-8 | Decided (PO): **Fix now** | `config check <file>`, exits 0/1/3. Design traps: P2-3, P2-4, P2-5 and the note below. |
| F22-9 | Confirmed | `ui/index.html` has `data-key="folderLayout"` but no `outputDir` key. `#set-outdir` is filled at `ui/settings.js:95`. |
| F22-10 | Confirmed (code and Windows argv rules only, not run) | Stays Later. |
| F22-11 | Confirmed | Fold into F22-2: show `canonicalize`/`absolute` of the path in the new notice. Stays Later as a separate item. |
| F22-12, F22-13, F22-14 | Confirmed | Later. Also `--version --json` prints plain text and exits 0, because the extra argument is ignored (P2-1). |
| Metrics | Confirmed | `--version` median 10.0 ms, `--help` 8.6 ms, `verify /nope` 8.8 ms (15 runs each, Python `subprocess`). |

Counts: 9 confirmed as rated, 2 underrated (F22-1, F22-4), 1 partly wrong (F22-5, the Windows half), 2 decided by the PO (F22-7, F22-8). None was overrated.

### New findings (missed by pass 1)

| ID | Problem | Persona(s) | Impact | Effort | Proposal | Tag |
| --- | --- | --- | --- | --- | --- | --- |
| P2-1 | **Only the first argument is ever checked.** `--config team.yml -v` opens the app and ignores `-v`. `--help extra`, `-h verify` and `--version --json` exit 0 and ignore the rest, so a script that asks for `--json` silently gets text. `--config team.yml verify x` opens a GUI instead of verifying. | CI eng, IT admin | M | S | Parse the whole argv once, in a single function. Accept: no args; `-psn_*` (anywhere); `--config <file>` / `--config=<file>`, which may be followed only by `-psn_*`; `verify`/`--verify <folder>`; `config check <file>`; `--selftest`; `--help`/`-h`/`help`; `--version`/`-V`. Anything else, at any position, gives exit 3 with "Unknown option: …" and the usage. | Fix now (same change as F22-1/F22-3) |
| P2-2 | An **empty argument** (`"$UNSET_VAR"`) and case variants (`--HELP`, `--Help`) open the app and never return ([pass2-01](F22/pass2-01-verify-help-and-extra-args.png)). `early()` treats an empty word as "not a bare word". | CI eng | M | S | Empty → exit 3 "Empty argument." Add `""`, `--HELP`, `-v`, `--some-tauri-flag` and `சரிபார்` to the ★ test. All of these open the app on the old code. | Fix now |
| P2-3 | **A `--config` that points at a FIFO or a device freezes the app at start, with no message.** `read_level` calls `std::fs::read` on the main thread inside `setup`. `sample(1)` shows the main thread blocked in `open()` under `_postDidFinishNotification`. There is also no size cap: the whole file is read and kept as `LevelFile.text`. The same reader would hang `config check` in CI. | IT admin, CI eng | M | S | Before reading, require `symlink_metadata(...).is_file()` (or a link to a regular file) and `len <= 1 MiB`. Otherwise give a plain error: "… is not a regular file" or "… is larger than 1 MB". Use this for both the app start and `config check`. Never run a `/dev/zero` case (OOM). | Fix now (with F22-8) |
| P2-4 | **The PO's output-folder rule contradicts the code.** The rule is that only `~/…` or project-relative is allowed. `settings::validate` (`settings.rs:367`) accepts only an **absolute** `outputDir`, so `outputDir: ~/Evidence` in a team file is dropped today. The only shared value that works is a path such as `/Users/Shared/…`. The refusal notice (`droppedShared`, `prefs.rs`) also uses the raw key `outputDir`. It says "so the default is used", but `merge` keeps the tester's own value (`config.rs:245-254`). It is styled neutral grey while `cliUnknown` is amber ([pass2-03 light](F22/pass2-03-home-team-outputdir-tilde-light.png) · [dark](F22/pass2-03-home-team-outputdir-tilde-dark.png)). | IT admin, tester, designer | H | S–M | Have one shared function `resolve_output_dir(value, home, case_dir)`. It expands `~/` and resolves a relative path against the test-case file's folder at run start. Use it from `merge`, `validate` (for shared levels), the project file and `config check`, so check and app can never disagree. Notice text: "Save reports to in team.yml, line 2, isn't allowed: use a folder that starts with ~/ or a folder next to the test cases. Your own setting is used." Add `droppedShared` to the warn kinds in `ui/settings.js:131`. Decide whether project-relative in a `--config` file means the case file's folder (recommended: yes, the same as `testmate.yml`). | Fix now |
| P2-5 | **The `run:` block is ignored silently.** In `run_defaults` (`config.rs`), a value over the limit, a value of the wrong type and an unknown key (a typo such as `baseURL`) all become `None` with no notice. This breaks the basics rule "every refusal is visible" (`basics-before-spec`). | IT admin | M | S | Report them in `config check` and in a `cliUnknown`/`droppedShared` notice ("run.baseURL"). | Fix now (with F22-8) |
| P2-6 | **The full-path usage (PO decision) wraps badly and can mislead.** Today the longest usage line is 139 columns. With the real path it becomes **203**, so every row wraps in an 80-column Terminal ([pass2-02](F22/pass2-02-usage-width.png)). `quoted()` wraps the name in double quotes, so a folder name with `$`, `` ` `` or `"` breaks when pasted. If Gatekeeper App Translocation runs the app, `current_exe()` is a random `/private/var/folders/…/AppTranslocation/…` path that changes at every launch. | CI eng, auditor | M | S | Print `Program: '<full path>'` once, in single quotes with `'` escaped, then keep the rows short (`<program> verify <folder>`), or put the description on its own line. If the path contains `/AppTranslocation/`, add: "Move Testmate QA Evidence to Applications first; this path changes every launch." | Fix now (with F22-5) |
| P2-7 | Once F22-1 is fixed, "Unknown command: <arg>" will echo **any** argument back, including ESC, newline and RLO characters. That allows the same output forgery F15 pass 2 found in verify (a fake last line). | Security, CI eng | L | S | Escape control characters and bidi marks (`char::escape_debug` style), and cap the echoed argument at about 60 characters. | Fix now (with F22-1) |
| P2-8 | On Windows, `/?` is the usual help flag. After F22-1 it becomes "Unknown command: /?". `testmate-verify /?` turns into `verify /?`, which gives exit 2. | CI eng (Windows) | L | S | Treat `/?` as Help on Windows, and add `/?` to the `.cmd` pass-through list (the unit test pins that list). | Fix now |
| P2-9 | **The ★ test asserts the bad state.** `help_version_and_unknown_commands` (`verify.rs`) expects `early()` = `None` (open the app) for `--some-tauri-flag` and `/Users/demo/cases.csv`. The app has no file association and never reads a path argument (`env::args` is used only in `main.rs` and `verify.rs`), so `app cases.csv` opens the app and drops the file. Also, `started_by_browser` runs **after** `early()` in `main`. A stricter parser that rejects any `:`/`/` word would break the extension host. | Eng, QA | M | S | Flip those test rows to exit 3. A path gets "Testmate can't open a file from the command line. Open the app and choose Open test cases…". Move `started_by_browser` above the argv check (or allow `chrome-extension://` explicitly), and keep a test with `chrome-extension://<id>/ --parent-window=0` (the Windows form). | Fix now |
| P2-10 | `verify ""` gives exit 2 "not a run folder" instead of 3. `verify --version` also gives 2. | CI eng | L | S | Fold into F22-4: in `verify::cli`, an empty or `-`-prefixed folder argument gives usage (3), and `--help`/`-h` gives usage on stdout (0). | Fix now (with F22-4) |
| P2-11 | A UTF-16 team file (Windows Notepad "Unicode") goes through `String::from_utf8_lossy` and then YAML. The admin gets a libyaml "control characters…" error instead of "save as UTF-8" (code read only). | IT admin (Windows) | L | S | Detect a UTF-16 BOM or invalid UTF-8 and say "Save … as UTF-8." in the notice and in `config check`. | Later |

**`config check` design notes for the fixer (PO decision F22-8).**
- It must reuse the same safe reader, `read_level`, `merge` and output-dir resolver as the app start (P2-3, P2-4). Otherwise the check and the app will drift apart.
- Exit codes: 0 = every key applies; 1 = any problem (unreadable or missing file, not a regular file, YAML error with line, unknown key, USER_ONLY key by its Settings label, invalid value, bad output folder, bad `run:` value); 3 = usage (no file, extra arguments).
- `config` is a bare word, so the parser must handle it before the "Unknown command" path. Call `console::attach()` as `verify` does.
- The Windows `.cmd` adds `verify` to everything, so the docs must say to call the exe for `config check`, or the wrapper must pass `config` through.

**Overlap with the verify fix agent (now editing `commands/verify.rs`).** `early`, `early_main`, `usage_for`, `program_name`, `quoted`, `wanted`, `cli` and the ★ CLI tests all live in `crates/testmate-desktop/src/commands/verify.rs`. F22-1, F22-3, F22-4, F22-5, P2-1, P2-2, P2-6, P2-7, P2-8, P2-9 and P2-10 all edit that file. Either give them to the same agent, or start them only after the verify fix lands. Moving the argv parser into a new `commands/cli.rs` (with `main.rs` calling it) after that merge would separate the two areas for later work. F22-2, P2-3, P2-4 and P2-5 touch `config.rs`, `prefs.rs`, `settings.rs` and `ui/settings.js`, which don't overlap with verify.

### Updated top 5

1. **F22-1 + P2-1 + P2-2**: a strict parser for the whole argv. Any unknown flag, empty word or extra argument gives exit 3. Only `-psn_*` and the browser host open the app or the host. (CI hang.)
2. **F22-2 + P2-4**: a team-file problem is visible on stderr, Home and Settings with the absolute path, the reason and truthful text. `~/` output folders work.
3. **F22-8 + P2-3 + P2-5**: `config check` on a safe reader, with the same rules as the app.
4. **F22-5 + P2-6**: usage with a pasteable full path that doesn't wrap (Mac, and the `.cmd` path on Windows).
5. **F22-4 + P2-10**: `verify --help`, `--version` and `""` give usage, not "not a run folder".

### Docs impact (new Fix-now items)

| Item | Docs to change when fixed |
| --- | --- |
| P2-1, P2-2, P2-8, P2-9 | USER-GUIDE §8 command table: one row "Anything else (an unknown option, an empty argument, a file name, extra words)" → exit 3, `/?` on Windows, and a note that the app can't open a file from the command line. CHANGELOG. test-plan: negative argv cases, including the browser host form. |
| P2-3 | USER-GUIDE §11: the team file must be a regular UTF-8 file under 1 MB. CHANGELOG. |
| P2-4 | USER-GUIDE §11 (allowed `outputDir` forms: `~/…`, relative to the test cases, absolute), and the new notice text in the notice table. PRD J5 / deployment note: the output-folder rule. ipc-contract: no shape change, wording only. CHANGELOG. test-plan. |
| P2-5 | USER-GUIDE §11 `run:` block: bad values are reported. CHANGELOG. |
| P2-6 | USER-GUIDE §8 usage sample (`Program:` line), and an App Translocation note in the Mac install section. |
| P2-7, P2-10 | CHANGELOG only. |
| F22-8 (now Fix now) | USER-GUIDE §8 and §11: a `config check <file>` section with exit codes 0/1/3 and a sample output. PRD S3b/J5. test-plan. CHANGELOG. |

### Final ranked Fix-now list (for the fixers)

| # | Items | Files | Note |
| --- | --- | --- | --- |
| 1 | F22-1, P2-1, P2-2, P2-7, P2-8, P2-9, F22-3 | `commands/verify.rs` (or the new `commands/cli.rs`), `main.rs`, `testmate-verify.cmd` | One whole-argv parser. Flip the ★ test rows. The browser host goes first. |
| 2 | F22-2 (+F22-11 absolute path) | `prefs.rs`, `main.rs` (stderr line), `ui/settings.js`, `ui-tests/tests/mock-backend.js`, ipc-contract | A `cliConfigError` notice separate from `load_notice`, with no user-file suffix. |
| 3 | P2-4 | `settings.rs`, `config.rs`, `prefs.rs` (`droppedShared` text), `ui/settings.js:131` | A shared output-dir resolver. Truthful text that uses the Settings label. |
| 4 | F22-8 + P2-3 + P2-5 | new `config check` path, `config.rs` | The same reader and merge as the app start. Exit 0/1/3. |
| 5 | F22-4 + P2-10 | `commands/verify.rs` (`cli`) | Coordinate with the verify fix agent. |
| 6 | F22-5 + P2-6 | `commands/verify.rs` (`usage_for`, `program_name`) | Full path on the Mac, the `.cmd` path on Windows, single quotes, a Translocation hint. |
| 7 | F22-9 | `ui/index.html`, `ui/settings.js` | `data-key="outputDir"` on the display and on **Change…**. |
| 8 | F22-6 | `docs/USER-GUIDE.md` §8 | Do this after items 1–6 so the guide shows the final behaviour. |

## Fix status (19 Dec 2026, CLI argv batch)

Code: `crates/testmate-desktop/src/commands/cli.rs` (new: the whole-argv parser, usage, `config check`, console attach), `main.rs` (browser host first, then the parser; `--config` problem on stderr), `commands/verify.rs` (CLI parts moved out, `cli_main` kept), `prefs.rs` (`cliConfigError` notice, `cli_problem`), `testmate-verify.cmd` (`/?`), `ui/settings.js` (warn style). Tests: `commands/cli/tests.rs`, `tests/cli.rs` (built binary, 10 s no-window guard), `prefs.rs`, `ui-tests/tests/f22-cli.spec.js`. Checked on `target/release/testmate-desktop` with every non-window case from the probe tables above.

| ID | Status | Note |
| --- | --- | --- |
| F22-1 | Fixed | Only no args, `--config`, `-psn_…` open the app; every other argument is exit 3 with the reason and usage on stderr. The PO rule replaced the pass-1 `-NS*` / path exceptions. |
| P2-1 | Fixed | Every argument is checked; `--help extra`, `--version --json`, `--config f -v`, `--config f verify x` → 3. |
| P2-2 | Fixed | `""` → "Empty argument (is a variable unset?)."; `--HELP`, `--Help` → "Unknown option". |
| P2-7 | Fixed | Echoed arguments escaped with Verify's `escaped()` and cut at 60 characters. |
| P2-8 | Fixed | `/?` = help on Windows (and `verify /?`); the `.cmd` passes it through (pinned by a test). |
| P2-9 | Fixed | The old ★ rows that expected "open the app" now expect exit 3; a path gets "Testmate can't open a file from the command line…"; `started_by_browser` runs before the parser (checked with `chrome-extension://…/ --parent-window=0` on the release binary). |
| F22-3 | Fixed | `--config=FILE` accepted; missing value and a second `--config` → exit 3 (PO: twice is an error, not last-wins). |
| F22-2 | Fixed | `cliConfigError` notice on Home and Settings with the absolute path and the truth; the same line on stderr at start; no longer the user-file text, not replaced by a user-file notice, not cleared by a save. |
| F22-11 | Fixed (with F22-2) | The `--config` path is made absolute at parse time. |
| F22-8 | Fixed | `config check <file>`: the app's own `read_level` + `merge` (F20's reader and rules), rows with lines, verdict last; exit 0 / 1 / 3. |
| P2-3, P2-4, P2-5 | Fixed by F20 | Used by `config check` through the shared reader and merge. |
| F22-4, P2-10 | Fixed | `verify --help` → usage on stdout (0), `verify --version` → version (0), `verify ""` / `verify -x` → 3. |
| F22-5, P2-6 | Fixed | Short name in rows (≤ 80 columns on the Mac), one shell-safe `Full path:` line; Windows adds the `testmate-verify.cmd` path; App Translocation hint in the output and the guide. |
| F22-6 | Fixed | USER-GUIDE §8 rewritten; §11 has the `cliConfigError` rows and "For IT: check a team settings file"; guide clip retaken from the fixed binary. |
| F22-9 | Fixed by F20 | `data-key="outputDir"` in `ui/index.html` (F20-4). |
| F22-7, F22-10, F22-12, F22-13, F22-14, P2-11 | Skipped (Later) | As decided. |

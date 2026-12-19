# Product name (owner decision, 2026-12-18)

| Where | Use |
|---|---|
| Product name (window title, Dock, installer, About, reports, README, PRD) | **Testmate QA Evidence** |
| Short form, only inside sentences where the full name was already used | **Testmate** |
| Results folder | `~/Testmate QA Evidence Results` |
| App process and bundle | `Testmate QA Evidence` (`Testmate QA Evidence.app`, `Testmate QA Evidence.exe`) |
| Bundle identifier | `io.github.testmate.qaevidence` |
| Code repo (private) | `testmate-qa-evidence` |
| Public releases repo | `RamkumarSelvaganesan/testmate-qa-evidence-releases` (installers; pre-release tag `dev`) |
| Rust crates | `testmate-core`, `testmate-desktop`, `testmate-nm-host` (planned: `testmate-mcp`) |
| Native messaging host | `io.github.testmate.qaevidence` |
| Browser extension | **Testmate QA Evidence** (companion extension, ID `cbjepbfkmfpmphabpaohheklpgohmlfa`); the UI calls it the "browser extension" |
| Verify on the command line | `<app executable> verify <folder>`; on Windows `testmate-verify.cmd` |
| Settings file | `testmate.yml` (user file in `io.github.testmate.qaevidence` app data; project file next to the test cases) |

Never use the pre-rename working name ("DocGen", "Testmate DocGen", "docgen-desktop") in anything a user can see or in repo docs. It survives only in history: old commits, and `scripts/install-local.sh`, which removes a pre-rename install. UI tests assert it never appears on screen.

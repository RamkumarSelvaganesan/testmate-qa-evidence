# Project status and restart plan

**Paused:** 19 Dec 2026. **Work restarts:** about 21 Dec 2026.

Read this first when work restarts. It says what is built and checked, what is still open, and what to do in which order.

## 1. Where things stand

| Area | State |
| --- | --- |
| Code | All work is on `main` (latest `28044ce`). The repo is public since 19 Dec 2026. |
| Features | 22 features built. Each had a 5-persona review in 2 passes: 390 Fix-now items, 383 fixed, 7 moved to Later with a reason. See [review/README.md](review/README.md). |
| Tests | Rust 479 passed. Playwright (mock backend) 689 passed and 1 skipped. Extension 53 passed. Release self-test passed. |
| CI | Green on Linux, macOS and Windows for core tests, lint and WebAssembly. See the latest run in GitHub Actions for the desktop jobs. |
| Local install | `~/Applications/Testmate QA Evidence.app`, version 0.1.0, includes the bar status-line fix. |
| Releases | Public releases repo `testmate-qa-evidence-releases`, tag `dev`. The `RELEASES_TOKEN` secret is set on the code repo (18 Dec 2026). |
| User guide | [USER-GUIDE.md](USER-GUIDE.md), with a screenshot and clip for each feature in [guide/](guide/). |
| Demo video | [video/testmate-walkthrough-tanglish.mp4](video/testmate-walkthrough-tanglish.mp4): 7:57, Tanglish voice, approved by the owner on 19 Dec 2026. To rebuild it, see [video/build.sh](video/build.sh). |
| PRD | [PRD.md](PRD.md) in the repo. The Claude Doc copy of the PRD is being brought in line with the review fixes. |

## 2. Restart order

1. **Owner hands-on checks** (owner). There are 77 checks that need a real Mac, a Windows PC, real screen sharing or a real Jira site. The full list is in [review/README.md, "Owner hands-on checks"](review/README.md#owner-hands-on-checks). Start with these:
   1. Real Jira: upload a run, Log bug from a failed step, and Link bug. Use a test project.
   2. The bar: typing stays in the app under test when you click Pass. Check multiple monitors, Spaces and full-screen apps.
   3. Screen sharing in Zoom, Teams and Meet: the bar is hidden with protection on and shown with it off.
   4. Windows 10 and 11: install, hotkeys, capture, export, and the Verify `.cmd` wrapper.
   5. The extension in Chrome and Edge: install it yourself and record API calls.
   6. Delete a run (Mac Trash prompt), and open the app twice.
2. **Fix what the checks find** (team). Raise one item per problem with the check ID (for example `F06 #4`). Each fix gets a test that fails on the old code.
3. **MCP server, section L** (team; the owner said it starts about 2 days after 19 Dec). The spec is ready in [dev/spec-mcp.md](dev/spec-mcp.md); build from sections L-E3 and L-D3.
4. **Decisions for the owner** (not started):
   - Logs for any app (not only the browser): see [dev/proposal-app-logs.md](dev/proposal-app-logs.md).
   - Non-Latin scripts in the PDF. Today export warns when it finds them.
   - Whether to publish the user guide to the public releases repo.
   - `testmate` on the PATH (Later in F22).

## 3. Known limits today

- Nothing has been tested against a real Jira site yet: Jira was checked with a mock server only.
- The Windows build only gets checks in CI: nobody has run it by hand yet.
- An export of about 500 MB per report peaks at 3–4 GB of memory.
- The PDF is PDF/A-2b checked by the built-in preflight. veraPDF has not been run.
- Builds are unsigned: macOS and Windows show a first-run warning (see the README).

## 4. How to pick up the work

```sh
export PATH="$(brew --prefix rustup)/bin:$HOME/.cargo/bin:$PATH"
cargo test --workspace                     # Rust tests
cd ui-tests && npx playwright test         # UI tests (mock backend)
node --test extension/test                 # extension tests
scripts/install-local.sh --no-launch       # build, self-test and install the app locally
```

Commit with the personal identity already set in this repo. Never commit or push without the owner's yes.

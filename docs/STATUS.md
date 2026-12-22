# Project status and restart plan

**Updated:** 23 Dec 2026. Section L (AI apps over MCP) is built.

Read this first when you pick the work up. It says what is built and checked, what is still open, and what to do in which order.

## 1. Where things stand

| Area | State |
| --- | --- |
| Code | `main` was at `5db80c1` before section L. Section L (AI apps, MCP) is built and lands as one commit on top of it. The repo is public since 19 Dec 2026. |
| Features | 22 features built, plus section L: AI apps can use Testmate over MCP (15 tools, 2 prompts), with the tester's permission and confirmation. Each had a 5-persona review in 2 passes: 390 Fix-now items, 383 fixed, 7 moved to Later with a reason. See [review/README.md](review/README.md). |
| Tests | All pass on 23 Dec 2026: Rust core 198 + 2 size guards, nm-host 23, desktop 435 (1 release-only ignored), CLI 5, MCP harness 8 read + 3 write, desktop size guard 1; Playwright 784 (1 skipped), including the `agents-*` suites; extension 53. Release `__text` 11.72 MB, under the 12.32 MB gate. Release self-test (`--selftest` on a release build of the section L tree, 23 Dec 2026): passed, exit 0, no PDF/A notes. |
| CI | Green on `main` at `5db80c1` on Linux, macOS and Windows, including the desktop jobs. Section L adds an `mcp-conformance` job (MCP Inspector) and a `deny` job. |
| Local install | `~/Applications/Testmate QA Evidence.app`, version 0.1.0, includes section L (reinstalled 23 Dec 2026). |
| Releases | Public releases repo `testmate-qa-evidence-releases`, tag `dev`. The `RELEASES_TOKEN` secret is set on the code repo (18 Dec 2026). |
| User guide | [USER-GUIDE.md](USER-GUIDE.md), with a screenshot and clip for each feature in [guide/](guide/). |
| Demo video | [video/testmate-walkthrough-tanglish.mp4](video/testmate-walkthrough-tanglish.mp4): 7:57, Tanglish voice, approved by the owner on 19 Dec 2026. It was recorded before section L and does not show AI apps. To rebuild it, see [video/build.sh](video/build.sh). |
| PRD | [PRD.md](PRD.md) in the repo. The Claude Doc copy of the PRD is being brought in line with the review fixes. |

## 2. Restart order

1. **Owner hands-on checks** (owner). There are 89 checks that need a real Mac, a Windows PC, real screen sharing, a real Jira site or a real AI app (12 of them for AI apps). The full list is in [review/README.md, "Owner hands-on checks"](review/README.md#owner-hands-on-checks). Start with these:
   1. Real Jira: upload a run, Log bug from a failed step, and Link bug. Use a test project.
   2. The bar: typing stays in the app under test when you click Pass. Check multiple monitors, Spaces and full-screen apps.
   3. Screen sharing in Zoom, Teams and Meet: the bar is hidden with protection on and shown with it off.
   4. Windows 10 and 11: install, hotkeys, capture, export, and the Verify `.cmd` wrapper.
   5. The extension in Chrome and Edge: install it yourself and record API calls.
   6. Delete a run (Mac Trash prompt), and open the app twice.
2. **Fix what the checks find** (team). Raise one item per problem with the check ID (for example `F06 #4`). Each fix gets a test that fails on the old code.
3. **AI apps (section L)** (owner): built, see [dev/spec-mcp.md](dev/spec-mcp.md). Hands-on checks with real AI apps are in [review/README.md, "AI apps (section L)"](review/README.md#ai-apps-section-l): the Claude Desktop `.mcpb` on an unsigned build, Claude Code, VS Code and Cursor setup, the prompts on Mac and Windows.
4. **Decisions for the owner** (not started):
   - Logs for any app (not only the browser): see [dev/proposal-app-logs.md](dev/proposal-app-logs.md).
   - Non-Latin scripts in the PDF. Today export warns when it finds them.
   - Publish the user guide to the public releases repo, and list Testmate in the MCP Registry (`server.json`). Decided: yes at the first release with AI apps, with the owner's yes at that moment.
   - `testmate` on the PATH (Later in F22).

## 3. Known limits today

- Nothing has been tested against a real Jira site yet: Jira was checked with a mock server only.
- The Windows build only gets checks in CI: nobody has run it by hand yet.
- AI apps are tested with a stand-in client and the MCP Inspector, not yet with every real AI app.
- An export of about 500 MB per report peaks at 2–3 GB of memory.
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

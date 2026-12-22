// Section L P6 (AI apps and Jira): spec-mcp.md L-E3 §3 `jira_upload_prepare` and `bug_prepare`, L-P2 B6,
// L-S 9b. An AI app can only ask Testmate to open its own Jira screen (the privacy check, or Log bug); the
// tester sends from there. The app hears `check_opened` only when the screen really opened (`ag-jira-open`,
// answered with `ag_jira_opened`). ★ = must fail on the UI before P6.
const { test, expect } = require('@playwright/test');
const { boot, calls, startRun, finish, expectOnly } = require('./helpers');
const VECTORS = require('../../testdata/sanitize-vectors.json');

const NAME = Object.fromEntries(VECTORS.clientDisplay.map((r) => [r.id, { short: r.short, full: r.full, hash4: r.hash4 || undefined, unverified: r.unverified }]));
const HELPER = NAME.plain;
const BAR = { width: 480, height: 134 };

const write = (page, tool, args) => page.evaluate(([t, a, c]) => window.__MOCK_AGENT__.write(t, a, c), [tool, args, HELPER]);
const jiraOpen = (page, kind, args) => page.evaluate(([k, a, c]) => window.__MOCK_AGENT__.jiraOpen(k, a, c), [kind, args, HELPER]);
const runView = (page) => page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
const windowMode = (page) => page.evaluate(() => window.__MOCK_WINDOW_MODE__);
// Listeners the old UI has too, so on old code a ★ fails at the feature, not at setup.
const booted = (page) => page.waitForFunction(() => (window.__MOCK_LISTENERS__().hotkey ?? 0) > 0);

async function barRunWithFailedStep(page) {
  await boot(page, { jira: true, agents: { allow: true } });
  await page.setViewportSize(BAR);
  await startRun(page);
  await booted(page);
  expect(await write(page, 'step_set_status', { step: 1, status: 'fail', actual: 'The total is wrong' })).toEqual({ ok: true });
  const v = await runView(page);
  return { runId: v.runId, stepId: v.steps[0].id };
}

test.describe('AI apps open Testmate\'s Jira screens; the tester sends', () => {
  test('★ bug_prepare from the bar opens Log bug for the failed step, then goes back to the bar', async ({ page }) => {
    const { runId, stepId } = await barRunWithFailedStep(page);
    expect(await jiraOpen(page, 'bug', { runId, stepId })).toEqual({ code: 'check_opened' });
    await expect(page.locator('#bug-modal')).toBeVisible();
    await expect(page.locator('#bug-title')).toHaveText('Log a bug for step 1');
    expect(await windowMode(page)).toBe('full');
    await expect(page.locator('#toast')).toHaveText('“Helper App” opened this check. Nothing is sent to Jira until you confirm.');
    // Nothing reaches Jira by itself: no create until the tester ticks and presses Create bug.
    await expect(page.locator('#bug-create')).toBeDisabled();
    await page.click('#bug-cancel');
    await expect(page.locator('#bug-modal')).toBeHidden();
    await expect.poll(() => windowMode(page)).toBe('bar');
    await expectOnly(page, 'bar');
    expect(await calls(page, 'jira_bug_create')).toEqual([]);
  });

  test('jira_upload_prepare in Review opens the check; nothing is uploaded until the tester confirms', async ({ page }) => {
    await boot(page, { jira: true, agents: { allow: true } });
    await startRun(page);
    await finish(page);
    const { runId } = await runView(page);
    expect(await jiraOpen(page, 'upload', { runId })).toEqual({ code: 'check_opened' });
    await expect(page.locator('#privacy-modal, #jira-key-modal').locator('visible=true')).toHaveCount(1);
    expect(await calls(page, 'jira_upload')).toEqual([]);
    // One Jira screen at a time: a second ask while it is open is `busy`, and nothing else opens.
    expect(await jiraOpen(page, 'bug', { runId, stepId: (await runView(page)).steps[0].id })).toEqual({ code: 'unknown_id' });
    expect(await jiraOpen(page, 'upload', { runId })).toEqual({ code: 'busy' });
    await expect(page.locator('#bug-modal')).toBeHidden();
    await page.keyboard.press('Escape');
    await expect(page.locator('#privacy-modal')).toBeHidden();
    await expect(page.locator('#jira-key-modal')).toBeHidden();
    await expectOnly(page, 'review');
    expect(await calls(page, 'jira_upload')).toEqual([]);
  });

  test('the Fail panel or a bar row being open refuses (busy); the tester\'s panel stays as it was', async ({ page }) => {
    const { runId, stepId } = await barRunWithFailedStep(page);
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    expect(await jiraOpen(page, 'bug', { runId, stepId })).toEqual({ code: 'busy' });
    await expectOnly(page, 'panel');
    await expect(page.locator('#bug-modal')).toBeHidden();
  });

  test('★ value review #16: a refused ask is told to the tester (toast, or the strip on the bar); nothing opens', async ({ page }) => {
    const { runId, stepId } = await barRunWithFailedStep(page);
    // On the bar with a row open (Stop asks first): the strip says it, the row stays.
    await page.click('#btn-more');
    await page.click('#m-stop');
    await expect(page.locator('#bar-stop')).toBeVisible();
    expect(await jiraOpen(page, 'bug', { runId, stepId })).toEqual({ code: 'busy' });
    await expect(page.locator('#bar-agent-text')).toHaveText('“Helper App” asked to open Log bug for step 1. Finish this first, then use Log bug in Jira.');
    await expect(page.locator('#bar-stop')).toBeVisible();
    await page.click('#stop-no');
    // In the Fail panel: a toast.
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    expect(await jiraOpen(page, 'upload', { runId })).toEqual({ code: 'busy' });
    await expect(page.locator('#toast')).toHaveText('“Helper App” asked to open the Jira check. Finish this first, then use Upload to Jira.');
    await expectOnly(page, 'panel');
    await expect(page.locator('#bug-modal')).toBeHidden();
    expect(await calls(page, 'jira_upload')).toEqual([]);
  });

  test('a step that did not fail opens nothing', async ({ page }) => {
    const { runId } = await barRunWithFailedStep(page);
    const v = await runView(page);
    expect(await jiraOpen(page, 'bug', { runId, stepId: v.steps[1].id })).toEqual({ code: 'unknown_id' });
    await expect(page.locator('#bug-modal')).toBeHidden();
    expect(await calls(page, 'ag_jira_opened')).toEqual([]);
  });
});

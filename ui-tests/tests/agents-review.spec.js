// Section L (AI apps) in Review: spec-mcp.md L-D3 FD-21 (Confirm and Reject are human and UI-only), FD-22
// (focus after Confirm and Confirm all), FD-23 (Agent activity), FD-24 (Export anyway), D4 marks for notes,
// added steps and figures, and "every code has UI copy" against docs/dev/mcp-codes.json.
// ★ = must fail on the UI before section L.
const { test, expect } = require('@playwright/test');
const { boot, calls, startRun, finish, expectOnly } = require('./helpers');
const VECTORS = require('../../testdata/sanitize-vectors.json');
const CODES = require('../../docs/dev/mcp-codes.json');

const NAME = Object.fromEntries(VECTORS.clientDisplay.map((r) => [r.id, { short: r.short, full: r.full, hash4: r.hash4 || undefined, unverified: r.unverified }]));
const HELPER = NAME.plain;
const TWO = [{ step: 1, client: HELPER, status: 'pass', capture: true }, { step: 3, client: HELPER, status: 'fail', note: true }];

async function review(page, agentResults = TWO, scenario = {}) {
  await boot(page, { agents: { allow: true }, agentResults, ...scenario });
  await startRun(page);
  await finish(page);
  await expectOnly(page, 'review');
}
const card = (page, n) => page.locator('#review-steps > li.stepcard').nth(n - 1);

test.describe('Review: results set by AI apps', () => {
  test('★ marked steps show the tag, Confirm and Reject, and the count to check', async ({ page }) => {
    await review(page);
    await expect(page.locator('#review-ag-count')).toHaveText('2 results set by AI apps need your check');
    await expect(card(page, 1).locator('.tag.ag-tag')).toHaveText('◆ Set by AI app “Helper App”, not confirmed');
    await expect(card(page, 1).getByRole('button', { name: 'Confirm step 1 result' })).toBeVisible();
    await expect(card(page, 1).getByRole('button', { name: 'Reject step 1 result' })).toBeVisible();
    await expect(card(page, 2).locator('.ag-acts')).toHaveCount(0);
    await expect(card(page, 3).locator('.ag-note-by')).toHaveText('Note from AI app “Helper App”');
    // D4: an AI app's capture says so in the caption and the alt text.
    await expect(card(page, 1).locator('.thumb .hint')).toHaveText(/ · captured by AI app “Helper App”$/);
    await expect(card(page, 1).locator('.thumb img')).toHaveAttribute('alt', /captured by AI app “Helper App”$/);
  });

  test('★ P5: the note an AI app wrote shows as text under its label; Reject takes it away', async ({ page }) => {
    await review(page, [{ step: 2, client: HELPER, status: 'pass', note: 'Checked on the staging site' }]);
    await expect(card(page, 2).locator('.ag-note-by')).toHaveText('Note from AI app “Helper App”');
    await expect(card(page, 2).locator('.ag-note')).toHaveText('Note: Checked on the staging site');
    await expect(card(page, 1).locator('.ag-note')).toHaveCount(0);
    await card(page, 2).getByRole('button', { name: 'Reject step 2 result' }).click();
    await expect(card(page, 2).locator('.ag-note')).toHaveCount(0);
  });

  test('no marks, no row and no activity when no AI app acted', async ({ page }) => {
    await review(page, []);
    await expect(page.locator('#review-ag')).toBeHidden();
    await expect(page.locator('#review-activity')).toBeHidden();
    await expect(page.locator('#review-steps .ag-acts')).toHaveCount(0);
  });

  test('FD-22: Confirm says so, then focus goes to the next Confirm, then to the summary', async ({ page }) => {
    await review(page);
    await card(page, 1).getByRole('button', { name: 'Confirm step 1 result' }).click();
    await expect(card(page, 1).locator('.tag.ag-tag-ok')).toHaveText('Set by AI app “Helper App”, confirmed in Testmate');
    await expect(page.locator('#review-live')).toHaveText('Step 1 result confirmed.');
    await expect(card(page, 3).getByRole('button', { name: 'Confirm step 3 result' })).toBeFocused();
    await expect(page.locator('#review-ag-count')).toHaveText('1 result set by AI apps needs your check');
    await page.keyboard.press('Enter');
    await expect(page.locator('#review-live')).toHaveText('Step 3 result confirmed.');
    await expect(page.locator('#review-sub')).toBeFocused();
    await expect(page.locator('#review-ag')).toBeHidden();
    expect((await calls(page, 'review_confirm')).length).toBe(2);
  });

  test('FD-21: Reject puts the earlier result back with an 8 s Undo; Undo makes it not confirmed again', async ({ page }) => {
    await review(page);
    await card(page, 3).getByRole('button', { name: 'Reject step 3 result' }).click();
    await expect(page.locator('#toast')).toContainText('Step 3 back to Not run');
    await expect(card(page, 3).locator('.status-menu')).toBeFocused();
    await expect(card(page, 3).locator('.tag.ag-tag')).toHaveCount(0);
    await expect(card(page, 3).locator('.ag-note-by')).toHaveCount(0);
    await page.locator('#toast').getByRole('button', { name: "Undo: put back the AI app's result for step 3" }).click();
    await expect(page.locator('#review-live')).toHaveText("Step 3 is back to the AI app's result, not confirmed.");
    await expect(card(page, 3).locator('.tag.ag-tag')).toHaveText('◆ Set by AI app “Helper App”, not confirmed');
    await expect(card(page, 3).getByRole('button', { name: 'Confirm step 3 result' })).toBeFocused();
    expect((await calls(page)).filter((c) => /^review_(reject|unreject)$/.test(c.cmd)).map((c) => c.cmd)).toEqual(['review_reject', 'review_unreject']);
  });

  test('FD-22: Confirm all… lists the steps with focus on Cancel; Esc keeps them; Confirm all confirms every one', async ({ page }) => {
    await review(page);
    await page.getByRole('button', { name: 'Confirm all…' }).click();
    const group = page.getByRole('group', { name: 'Confirm these 2 results set by AI apps?' });
    await expect(group).toBeVisible();
    await expect(page.locator('#review-ag-list li')).toHaveText(['Step 1 · Pass · no note · set by “Helper App”', 'Step 3 · Fail · no screenshot · note: “Seen by the AI app” · set by “Helper App”']);
    await expect(page.locator('#review-ag-cancel')).toBeFocused();
    expect(await page.locator('#review-ag-list').evaluate((n) => getComputedStyle(n).overflowY)).toBe('auto');
    await page.keyboard.press('Escape');
    await expect(group).toBeHidden();
    await expect(page.getByRole('button', { name: 'Confirm all…' })).toBeFocused();
    expect(await calls(page, 'review_confirm_all')).toEqual([]);
    await page.getByRole('button', { name: 'Confirm all…' }).click();
    await page.click('#review-ag-ok');
    await expect(page.locator('#review-live')).toHaveText('2 results confirmed.');
    await expect(page.locator('#review-sub')).toBeFocused();
    const all = await calls(page, 'review_confirm_all');
    expect(all).toHaveLength(1);
    expect(all[0].args.stepIds).toHaveLength(2);
  });

  test('★ value review #12: Confirm all shows each result\'s note (cut to 80) and says when there is no screenshot', async ({ page }) => {
    const long = `The order page loaded and the total matched the cart ${'x'.repeat(60)} END`;
    await review(page, [
      { step: 1, client: HELPER, status: 'pass', capture: true, note: 'Checked on the staging site' },
      { step: 2, client: HELPER, status: 'pass', note: long },
      { step: 3, client: HELPER, status: 'fail', actual: '<b>Total</b> was wrong' },
    ]);
    await page.getByRole('button', { name: 'Confirm all…' }).click();
    const rows = page.locator('#review-ag-list li');
    await expect(rows).toHaveText([
      'Step 1 · Pass · note: “Checked on the staging site” · set by “Helper App”',
      `Step 2 · Pass · no screenshot · note: “${long.slice(0, 79)}…” · set by “Helper App”`,
      'Step 3 · Fail · no screenshot · note: “<b>Total</b> was wrong” · set by “Helper App”',
    ]);
    await expect(rows.nth(2).locator('b')).toHaveCount(0); // the AI app's words are text, never markup
    await expect(rows.nth(1).locator('.ag-noshot')).toHaveText('no screenshot');
  });

  test('★ value review #11: Next to check goes to each result still to check in order, then starts again', async ({ page }) => {
    await review(page, [
      { step: 1, client: HELPER, status: 'pass', capture: true },
      { step: 3, client: HELPER, status: 'fail' },
      { step: 5, client: HELPER, status: 'pass' },
    ]);
    const next = page.getByRole('button', { name: 'Next to check' });
    await expect(next).toHaveAccessibleDescription('3 results set by AI apps need your check');
    await next.click();
    await expect(card(page, 1).getByRole('button', { name: 'Confirm step 1 result' })).toBeFocused();
    await expect(page.locator('#review-live')).toHaveText('Step 1: result 1 of 3 to check.');
    await next.click();
    await expect(card(page, 3).getByRole('button', { name: 'Confirm step 3 result' })).toBeFocused();
    await expect(card(page, 3).getByRole('button', { name: 'Confirm step 3 result' })).toBeInViewport();
    await next.click();
    await expect(card(page, 5).getByRole('button', { name: 'Confirm step 5 result' })).toBeFocused();
    await expect(page.locator('#review-live')).toHaveText('Step 5: result 3 of 3 to check.');
    await next.click();
    await expect(card(page, 1).getByRole('button', { name: 'Confirm step 1 result' })).toBeFocused();
    // From a Confirm the tester reached another way, Next goes on from there; a confirmed step drops out.
    await card(page, 3).getByRole('button', { name: 'Confirm step 3 result' }).click();
    await expect(card(page, 5).getByRole('button', { name: 'Confirm step 5 result' })).toBeFocused();
    await next.click();
    await expect(card(page, 1).getByRole('button', { name: 'Confirm step 1 result' })).toBeFocused();
    await expect(page.locator('#review-live')).toHaveText('Step 1: result 1 of 2 to check.');
  });

  test('a status the tester sets is the tester\'s: the mark goes', async ({ page }) => {
    await review(page, [{ step: 1, client: HELPER, status: 'pass' }]);
    await card(page, 1).locator('.status-menu').click();
    await page.getByRole('option', { name: /Skipped/ }).click();
    await card(page, 1).locator('textarea, input').first().fill('Not needed today');
    await card(page, 1).getByRole('button', { name: /Save/ }).click();
    await expect(card(page, 1).locator('.tag.ag-tag')).toHaveCount(0);
    await expect(page.locator('#review-ag')).toBeHidden();
  });

  test('a step an AI app added is marked', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await startRun(page);
    await page.waitForFunction(() => (window.__MOCK_LISTENERS__()['run-changed'] ?? 0) > 0);
    await page.evaluate((c) => window.__MOCK_AGENT__.write('step_add', { text: 'Check the email' }, c), HELPER);
    await finish(page);
    await expect(card(page, 6).locator('.tag')).toContainText(['Added by AI app “Helper App”']);
  });
});

test.describe('FD-24: export with results not confirmed', () => {
  test('Export asks first; Back to review returns; Export anyway exports with confirmAgents', async ({ page }) => {
    await review(page, [{ step: 1, client: HELPER, status: 'pass', capture: true }, { step: 2, client: HELPER, status: 'pass', capture: true }, { step: 3, client: HELPER, status: 'pass', capture: true }, { step: 4, client: HELPER, status: 'pass', capture: true }, { step: 5, client: HELPER, status: 'pass', capture: true }]);
    await page.click('#export');
    await expect(page.locator('#confirm-text')).toHaveText('5 results from AI apps are not confirmed. The report will mark them "not confirmed".');
    await expect(page.getByRole('button', { name: 'Back to review' })).toBeFocused();
    await page.getByRole('button', { name: 'Back to review' }).click();
    await expect(page.locator('#export-confirm')).toBeHidden();
    await expect(card(page, 1).getByRole('button', { name: 'Confirm step 1 result' })).toBeFocused();
    await page.click('#export');
    await page.getByRole('button', { name: 'Export anyway' }).click();
    await expectOnly(page, 'done');
    expect((await calls(page, 'export_run')).map((c) => c.args.confirmAgents)).toEqual([false, false, true]);
  });

  test('Not run first, then results from AI apps, then the report', async ({ page }) => {
    await review(page, [{ step: 1, client: HELPER, status: 'pass', capture: true }]);
    await page.click('#export');
    await expect(page.locator('#confirm-text')).toHaveText('4 steps are Not run. Export anyway?');
    await page.click('#confirm-ok');
    await expect(page.locator('#confirm-text')).toHaveText('1 result from AI apps is not confirmed. The report will mark it "not confirmed".');
    await page.click('#confirm-ok');
    await expectOnly(page, 'done');
    expect((await calls(page, 'export_run')).map((c) => [c.args.confirmNotRun, c.args.confirmAgents])).toEqual([[false, false], [true, false], [true, true]]);
  });
});

test.describe('FD-23: Agent activity', () => {
  test('closed by default, newest first, refusals merged ×k with UI words, no tool names', async ({ page }) => {
    await review(page, [{ step: 1, client: HELPER, status: 'pass' }], {
      agentActivity: [
        { client: HELPER, action: 'step_set_status', code: 'editing', count: 3, at: '14:44' },
        { client: HELPER, action: 'run_capture', code: null, count: 1, at: '14:42' },
        { client: NAME.xss, action: 'step_set_status', code: 'limit', count: 50, at: '14:41' },
      ],
    });
    const box = page.locator('#review-activity');
    await expect(box).toBeVisible();
    expect(await box.evaluate((d) => d.open)).toBe(false);
    await expect(page.locator('#review-activity-h')).toHaveText('AI app activity (3)');
    await page.click('#review-activity-h');
    await expect(box.locator('caption')).toHaveText('Newest first');
    const rows = box.locator('tbody tr');
    await expect(rows.nth(0)).toContainText('Refused: “Helper App” tried to change this step while you were editing. Your text is kept. ×3');
    await expect(rows.nth(1)).toContainText('Took a screenshot');
    await expect(rows.nth(1)).toContainText('Done');
    await expect(rows.nth(2)).toContainText('×50');
    await expect(box.locator('img')).toHaveCount(0); // the XSS name stays text
    const text = await box.textContent();
    expect(text).not.toMatch(/step_set_status|run_capture/);
  });

  test('every refusal code in docs/dev/mcp-codes.json has UI copy', async ({ page }) => {
    await boot(page);
    const map = await page.evaluate(async () => (await import('/dom.js')).AG_CODE_TEXT);
    for (const c of CODES) expect(map[c.code], c.code).toBeTruthy();
  });

  test('FD-1: no client or MCP words in Review', async ({ page }) => {
    await review(page, TWO, { agentActivity: [{ client: HELPER, action: 'step_set_status', code: 'editing', count: 1, at: '14:44' }] });
    const t = await page.locator('#review').textContent();
    expect(t).not.toMatch(/\bclients?\b/i);
    expect(t).not.toMatch(/\bMCP\b/);
    expect(t).not.toMatch(/\bconnection\b/i);
  });

  for (const theme of ['light', 'dark']) {
    test(`the not-confirmed tag keeps AA contrast (${theme})`, async ({ page }) => {
      await review(page, TWO, { settings: { theme } });
      const ratio = await card(page, 1).locator('.tag.ag-tag').evaluate((el) => {
        const rgb = (c) => c.match(/\d+(\.\d+)?/g).slice(0, 3).map(Number);
        const lum = ([r, g, b]) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
        const a = lum(rgb(getComputedStyle(el).color));
        const b = lum(rgb(getComputedStyle(el).backgroundColor));
        return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      });
      expect(ratio).toBeGreaterThanOrEqual(4.5);
    });
  }
});

test.describe('P5: runs an AI app starts and finishes', () => {
  test('★ a run the app started opens in the bar from Home; finished by the app, the bar goes to Review', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await expectOnly(page, 'home');
    const started = await page.evaluate((c) => window.__MOCK_AGENT__.startRun(c), HELPER);
    await expectOnly(page, 'bar');
    expect((await calls(page, 'run_resume')).map((c) => c.args.runId)).toEqual([started.runId]);
    // A Quick run needs a capture to finish: the app adds a step and captures it.
    await page.evaluate((c) => { window.__MOCK_AGENT__.write('step_add', { text: 'Open the shop' }, c); window.__MOCK_AGENT__.write('run_capture', { step: 1 }, c); }, HELPER);
    await page.evaluate((c) => window.__MOCK_AGENT__.finishRun(c), HELPER);
    await expectOnly(page, 'review');
  });

  test('a run the app started leaves Settings alone', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await expectOnly(page, 'home');
    await page.click('#open-settings');
    await expectOnly(page, 'settings');
    await page.evaluate((c) => window.__MOCK_AGENT__.startRun(c), HELPER);
    await page.waitForTimeout(200);
    await expectOnly(page, 'settings');
    expect(await calls(page, 'run_resume')).toEqual([]);
  });
});

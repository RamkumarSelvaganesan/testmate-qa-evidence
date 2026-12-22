// Section L (AI apps) on the capture bar: spec-mcp.md L-D3 FD-12 (the bar stays on the tester's step),
// FD-13 (the strip and the reserved height), FD-14 (one announcement), FD-15 (conflict line), FD-16
// (capture toast), FD-18 (pause), and the bar status line rules (memory bar-status-line: toasts never
// cover the step text, the count, Finish or row 2). ★ = must fail on the UI before section L.
const { test, expect } = require('@playwright/test');
const { boot, calls, startRun, expectOnly } = require('./helpers');
const VECTORS = require('../../testdata/sanitize-vectors.json');

const NAME = Object.fromEntries(VECTORS.clientDisplay.map((r) => [r.id, { short: r.short, full: r.full, hash4: r.hash4 || undefined, unverified: r.unverified }]));
const HELPER = NAME.plain;
// BAR_H (112) + 22 while AI apps are allowed during a run (FD-13; the window height is Rust's).
const BAR = { width: 480, height: 134 };

const write = (page, tool, args, client = HELPER) => page.evaluate(([t, a, c]) => window.__MOCK_AGENT__.write(t, a, c), [tool, args, client]);
const listening = (page) => page.waitForFunction(() => ['run-changed', 'ag-state', 'ag-conflict', 'hotkey'].every((e) => (window.__MOCK_LISTENERS__()[e] ?? 0) > 0));

async function barRun(page, scenario = {}, wait = listening) {
  await boot(page, { agents: { allow: true }, ...scenario });
  await page.setViewportSize(BAR);
  await startRun(page);
  await wait(page);
}
// For ★ tests: listeners the old UI has too, so on old code the test fails at the feature, not at setup.
const oldListeners = (page) => page.waitForFunction(() => (window.__MOCK_LISTENERS__().hotkey ?? 0) > 0);

const hit = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
async function boxes(page) {
  return page.evaluate(() => {
    const out = {};
    const add = (name, e) => {
      if (!e) return;
      const r = e.getBoundingClientRect();
      // position: fixed parts (toast, strip) have no offsetParent: check the box and visibility instead.
      if (r.width && r.height && getComputedStyle(e).visibility !== 'hidden') out[name] = { x: r.x, y: r.y, width: r.width, height: r.height };
    };
    add('step text', document.querySelector('#bar .stxw'));
    add('image count', document.getElementById('bar-imgs'));
    add('Finish', document.getElementById('btn-finish'));
    document.querySelectorAll('#bar .r2:not([hidden]) button').forEach((b) => add(`row 2 ${b.id}`, b));
    add('toast', document.querySelector('#toast:not([hidden])'));
    add('strip', document.querySelector('#bar-agent:not([hidden])'));
    return out;
  });
}

test.describe('the bar while AI apps are allowed', () => {
  test('★ FD-12: an AI app marking step 4 keeps the bar on step 2 and says what changed', async ({ page }) => {
    await barRun(page, {}, oldListeners);
    await page.click('#btn-next');
    await expect(page.locator('#bar-title')).toHaveText('Step 2/5');
    const goes = (await calls(page, 'run_go')).length;
    expect(await write(page, 'step_set_status', { step: 4, status: 'fail', actual: 'Pay button missing' })).toEqual({ ok: true });
    await expect(page.locator('#bar-agent-text')).toHaveText('“Helper App” set step 4 to Fail');
    await expect(page.locator('#bar-title')).toHaveText('Step 2/5');
    await expect(page.locator('#bar-step')).toHaveText('Open a product and add it to the cart');
    await expect(page.locator('#bar-chip')).toHaveText('Not run');
    expect((await calls(page, 'run_go')).length).toBe(goes); // the UI never moves the tester
    // After 5 s the strip goes back to its state line.
    await expect(page.locator('#bar-agent-text')).toHaveText('● “Helper App” is controlling this run', { timeout: 7000 });
  });

  test('a mark on the step on screen updates its chip in place', async ({ page }) => {
    await barRun(page);
    await write(page, 'step_set_status', { step: 1, status: 'pass' });
    await expect(page.locator('#bar-chip')).toHaveText('Pass');
    await expect(page.locator('#bar-title')).toHaveText('Step 1/5');
  });

  test('FD-13: the strip and the status line share the reserved height and cover nothing', async ({ page }) => {
    await barRun(page);
    await expect(page.locator('body')).toHaveClass(/ag-reserve/);
    await page.evaluate(() => window.__MOCK_AGENT__.connect({ short: 'Helper App', full: 'Helper App', unverified: false }));
    await expect(page.locator('#bar-agent-text')).toHaveText('● “Helper App” connected');
    await page.click('#btn-more');
    await page.click('#m-retry');
    await expect(page.locator('#toast')).toContainText('New attempt started');
    const b = await boxes(page);
    expect(b.toast && b.strip).toBeTruthy();
    for (const [name, r] of Object.entries(b)) {
      if (name === 'toast' || name === 'strip') continue;
      expect(hit(b.toast, r), `toast covers ${name}`).toBe(false);
      expect(hit(b.strip, r), `strip covers ${name}`).toBe(false);
    }
    expect(hit(b.toast, b.strip), 'toast covers the strip').toBe(false);
    expect(b.strip.y + b.strip.height).toBeLessThanOrEqual(BAR.height);
  });

  test('FD-13: with AI apps off there is no strip and no reserved line', async ({ page }) => {
    await boot(page, { agents: { allow: false } });
    await startRun(page);
    await listening(page);
    await expect(page.locator('#bar-agent')).toBeHidden();
    await expect(page.locator('body')).not.toHaveClass(/ag-reserve/);
  });

  test('strip states: several connected, controlling, long names cut with the whole name kept', async ({ page }) => {
    await barRun(page, { agents: { allow: true, apps: [{ name: NAME['len-41'], connected: true }, { name: HELPER, connected: true }] } });
    await expect(page.locator('#bar-agent-text')).toHaveText(`● “${'A'.repeat(39)}…” and 1 more connected`);
    await expect(page.locator('#bar-agent-text .ag-name')).toHaveAttribute('title', `“${NAME['len-41'].full}”`);
    const text = page.locator('#bar-agent-text');
    expect(await text.evaluate((n) => getComputedStyle(n).textOverflow)).toBe('ellipsis');
    await page.evaluate((c) => window.__MOCK_AGENT__.control(c), HELPER);
    await expect(text).toHaveText('● “Helper App” is controlling this run');
    await expect(page.getByRole('button', { name: 'Pause AI apps' })).toBeVisible();
  });

  test('FD-18: Pause AI apps on the strip pauses at once; Resume brings them back', async ({ page }) => {
    await barRun(page, { agents: { allow: true, apps: [{ name: HELPER, connected: true }] } });
    await page.getByRole('button', { name: 'Pause AI apps' }).click();
    await expect(page.locator('#bar-agent-text')).toHaveText('‖ AI apps paused');
    await expect(page.locator('#bar-agent-live')).toHaveText('AI apps paused.');
    expect(await write(page, 'step_set_status', { step: 1, status: 'pass' })).toEqual({ code: 'paused' });
    await page.getByRole('button', { name: 'Resume AI apps' }).click();
    await expect(page.locator('#bar-agent-text')).toHaveText('● “Helper App” connected');
    expect((await calls(page)).filter((c) => /^agents_(pause|resume)$/.test(c.cmd)).map((c) => c.cmd)).toEqual(['agents_pause', 'agents_resume']);
  });

  test('FD-18: the Pause AI apps key on the bar', async ({ page }) => {
    await barRun(page, { agents: { allow: true, apps: [{ name: HELPER, connected: true }] } });
    await page.evaluate(() => window.__MOCK_HOTKEY__('pauseAgents'));
    await expect(page.locator('#bar-agent-text')).toHaveText('‖ AI apps paused');
    await expect(page.locator('#toast')).toHaveText('AI apps paused.');
  });

  test('FD-14: 3 changes within a second are announced once', async ({ page }) => {
    await barRun(page);
    await page.evaluate(() => {
      window.__said = [];
      new MutationObserver(() => { const t = document.getElementById('bar-agent-live').textContent; if (t) window.__said.push(t); })
        .observe(document.getElementById('bar-agent-live'), { childList: true, characterData: true, subtree: true });
    });
    await page.evaluate(() => {
      const c = { short: 'Helper App', full: 'Helper App', unverified: false };
      for (const step of [3, 4, 5]) window.__MOCK_AGENT__.write('step_set_status', { step, status: 'pass' }, c);
    });
    await expect.poll(() => page.evaluate(() => window.__said.length)).toBe(1);
    await page.waitForTimeout(1500);
    expect(await page.evaluate(() => window.__said)).toEqual(['“Helper App” set 3 steps']);
    await expect(page.locator('#bar-agent-live')).toHaveAttribute('aria-live', 'polite');
  });

  test('FD-15: a change to the step open in the Fail panel is refused, the panel says so, the text is kept', async ({ page }) => {
    await barRun(page);
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await page.locator('#panel textarea').fill('Cart stays 0');
    await expect.poll(async () => (await calls(page, 'ui_editing')).map((c) => c.args.panel)).toContain('fail');
    expect(await write(page, 'step_set_status', { step: 1, status: 'pass' })).toEqual({ code: 'editing' });
    await expect(page.locator('#panel-agconflict')).toHaveText('“Helper App” tried to change this step while you were editing. Your text is kept.');
    await expect(page.locator('#panel-agconflict')).toHaveAttribute('role', 'status');
    await expect(page.locator('#panel textarea')).toHaveValue('Cart stays 0');
  });

  test('FD-16: an AI app capture shows Saved … by “name” with Remove for 8 s', async ({ page }) => {
    await barRun(page);
    await page.click('#btn-next');
    expect(await write(page, 'run_capture', { step: 2 })).toEqual({ ok: true });
    await expect(page.locator('#toast')).toContainText('Saved Fig 2.1 · by “Helper App”');
    await page.locator('#toast').getByRole('button', { name: 'Remove Fig 2.1, captured by “Helper App”' }).click();
    await expect(page.locator('#toast')).toHaveText('Removed Fig 2.1');
    expect((await calls(page, 'evidence_remove')).length).toBe(1);
  });

  test('a step added by an AI app before the tester keeps the tester on their step', async ({ page }) => {
    await barRun(page);
    await page.click('#btn-next');
    await write(page, 'step_add', { afterStepId: null, text: 'Check the email' });
    await expect(page.locator('#bar-agent-text')).toHaveText('“Helper App” added step 6');
    await expect(page.locator('#bar-title')).toHaveText('Step 2/6');
    await expect(page.locator('#bar-step')).toHaveText('Open a product and add it to the cart');
  });

  test('the bar rows tell the backend what is open (ui_editing), only while AI apps are allowed', async ({ page }) => {
    await barRun(page);
    await page.click('#btn-more');
    await page.click('#m-stop');
    await page.click('#stop-no');
    await expect.poll(async () => (await calls(page, 'ui_editing')).map((c) => c.args.panel)).toEqual(['barStop', null]);
  });

  test('no ui_editing while AI apps are off', async ({ page }) => {
    await boot(page, { agents: { allow: false } });
    await startRun(page);
    await page.click('#btn-more');
    await page.click('#m-stop');
    await page.click('#stop-no');
    await page.waitForTimeout(200);
    expect(await calls(page, 'ui_editing')).toEqual([]);
  });

  for (const theme of ['light', 'dark']) {
    test(`the paused strip keeps AA contrast (${theme})`, async ({ page }) => {
      await barRun(page, { settings: { theme }, agents: { allow: true, paused: true } });
      await expect(page.locator('#bar-agent-text')).toHaveText('‖ AI apps paused');
      const ratio = await page.locator('#bar-agent').evaluate((el) => {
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

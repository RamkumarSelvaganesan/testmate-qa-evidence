// F10 Fail panel review fixes (docs/review/F10-fail-panel.md, final ranked Fix-now list) and the
// Fail severity (F10-16, PO decision) — test plan section "F10". ★ rows fail on the build reviewed
// (old ui/ with this mock) and pass after the fix. Backend rules are proven in Rust
// (core run/report/jira_bug tests, desktop session/f10_tests.rs and jira/bug_tests.rs).
const { test, expect } = require('@playwright/test');
const K = require('./section-k-helpers');
const { JIRA, boot, calls, count, lastCall, expectOnly, startRun, invoke } = K;

const panel = (page) => page.locator('#panel');
const text = (page) => page.locator('#panel-text');
const view = (page) => page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
const cmds = (page) => page.evaluate(() => window.__MOCK_CALLS__.map((c) => c.cmd));

/** Wrap the mock's invoke (installed before boot): fn(cmd, args, inner). */
async function wrapInvoke(page, fn) {
  await page.addInitScript((src) => {
    const wrap = new Function(`return (${src})`)();
    let inner;
    const outer = (cmd, a) => wrap(cmd, a, inner);
    window.__TAURI_INTERNALS__ = {};
    Object.defineProperty(window.__TAURI_INTERNALS__, 'invoke', { configurable: true, get: () => outer, set: (f) => { inner = f; } });
  }, fn.toString());
}

/** Force the platform dom.js IS_MAC sees. */
async function forcePlatform(page, platform) {
  await page.addInitScript((p) => {
    Object.defineProperty(navigator, 'userAgentData', { get: () => ({ platform: p, mobile: false, brands: [] }), configurable: true });
    Object.defineProperty(navigator, 'platform', { get: () => (p === 'macOS' ? 'MacIntel' : 'Win32'), configurable: true });
  }, platform);
}

async function openFail(page, scenario = {}) {
  await boot(page, scenario);
  await startRun(page);
  await page.click('#btn-fail');
  await expectOnly(page, 'panel');
}

async function apiTab(page) {
  await panel(page).getByRole('tab', { name: /API calls/ }).click();
  await expect(page.locator('#api-list .api-row').first()).toBeVisible();
}
const callBox = (page, name) => panel(page).getByRole('checkbox', { name });
const POST500 = /^Attach POST .*\/api\/cart\/items, 500$/;

// ---------------------------------------------------------------- F10-2, F10-6, F10-23

test.describe('F10 opening the panel', () => {
  test('★ F10-2 the cursor starts in the text box, at the end of a saved actual result', async ({ page }) => {
    await openFail(page);
    await expect(text(page)).toBeFocused();
    await page.keyboard.type('Cart stays 0');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    await page.click('#btn-prev');
    await page.click('#btn-fail');
    await expect(text(page)).toBeFocused();
    expect(await text(page).evaluate((t) => [t.selectionStart, t.value.length])).toEqual([12, 12]);
  });

  test('★ F10-6 the expected result is a visible line, not only a hover title', async ({ page }) => {
    await openFail(page);
    const v = await view(page);
    const exp = page.locator('#panel-exp');
    await expect(exp).toBeVisible();
    await expect(exp).toHaveText(`Expected: ${v.steps[0].expected}`);
    await expect(page.locator('#panel-step')).not.toHaveAttribute('title', /Expected/);
  });

  test('★ F10-23 the box is aria-required for Fail and Blocked', async ({ page }) => {
    await openFail(page);
    await expect(text(page)).toHaveAttribute('aria-required', 'true');
    await page.keyboard.press('Escape');
    await page.click('#btn-blocked');
    await expect(text(page)).toHaveAttribute('aria-required', 'true');
  });
});

// ---------------------------------------------------------------- F10-1, F10-22

test.describe('F10 drafts', () => {
  test('★ F10-1 a failed autosave is said, retried, and Esc keeps the panel open with the text', async ({ page }) => {
    await openFail(page, { draftError: 'Disk is full.' });
    await text(page).fill('Coupon refused');
    await expect(page.locator('#panel-draft')).toContainText('Could not keep your note: Disk is full');
    await page.keyboard.press('Escape');
    await expectOnly(page, 'panel');
    await expect(text(page)).toHaveValue('Coupon refused');
    await expect(page.locator('#panel-draft')).toContainText('press Cancel again to close without it');
    // The failed text was not marked as kept: Esc tried again (2 draft_save calls, not 1).
    expect(await count(page, 'draft_save')).toBe(2);
    // Storage back: the next Cancel keeps it and closes.
    await page.evaluate(() => { window.__MOCK__.draftError = null; });
    await page.click('#panel-cancel');
    await expectOnly(page, 'bar');
    const v = await view(page);
    expect(v.steps[0].draft).toMatchObject({ status: 'fail', text: 'Coupon refused' });
  });

  test('★ F10-22 Esc while Save is running does nothing: no late draft, one trip back to the bar', async ({ page }) => {
    await wrapInvoke(page, (cmd, a, inner) => (cmd === 'run_set_status'
      ? new Promise((r) => setTimeout(r, 700)).then(() => inner(cmd, a)) : inner(cmd, a)));
    await openFail(page);
    await text(page).fill('Total is wrong');
    await page.click('#panel-save');
    await page.keyboard.press('Escape');
    await page.click('#panel-cancel', { force: true }).catch(() => {});
    await expectOnly(page, 'panel');
    await expectOnly(page, 'bar');
    const seq = await cmds(page);
    const at = seq.lastIndexOf('run_set_status');
    expect(seq.slice(at).filter((c) => c === 'draft_save')).toEqual([]);
    expect(seq.filter((c) => c === 'draft_save')).toEqual([]);
    const modes = (await calls(page, 'window_mode')).map((c) => c.args.mode);
    expect(modes.filter((m) => m === 'bar')).toHaveLength(1);
    expect((await view(page)).steps[0].draft).toBeNull();
  });
});

// ---------------------------------------------------------------- F10-7, F10-5

test.describe('F10 saving', () => {
  test('★ F10-7 an empty Save is checked here: focus, aria-invalid, the error described; no round trip', async ({ page }) => {
    await openFail(page);
    await page.click('#panel-save');
    await expect(page.locator('#panel-error')).toHaveText('Fail needs an actual result.');
    await expect(text(page)).toBeFocused();
    await expect(text(page)).toHaveAttribute('aria-invalid', 'true');
    await expect(text(page)).toHaveAttribute('aria-describedby', 'panel-error');
    expect(await count(page, 'run_set_status')).toBe(0);
    await page.keyboard.type('x');
    await expect(text(page)).not.toHaveAttribute('aria-invalid', 'true');
  });

  for (const [platform, key] of [['macOS', 'Meta+Enter'], ['Windows', 'Control+Enter']]) {
    test(`★ F10-5 ${key} saves on ${platform}, with the hint`, async ({ page }) => {
      await forcePlatform(page, platform);
      await openFail(page);
      await expect(page.locator('#panel-keyhint')).toHaveText(platform === 'macOS' ? '⌘↩ saves' : 'Ctrl+Enter saves');
      await text(page).fill('Search shows nothing');
      await text(page).press(key);
      await expectOnly(page, 'bar');
      expect((await lastCall(page, 'run_set_status')).args).toMatchObject({ status: 'fail', actual: 'Search shows nothing' });
    });
  }
});

// ---------------------------------------------------------------- F10-4, F10-11

test.describe('F10 Save and stop run', () => {
  test('★ F10-4 asks first; Keep testing and Esc change nothing; Stop run saves and stops', async ({ page }) => {
    await openFail(page);
    await text(page).fill('Checkout button missing');
    await page.click('#panel-stop');
    const q = page.locator('#panel-stop-confirm');
    await expect(q).toBeVisible();
    await expect(q).toContainText('Stop the run? 4 steps not run yet become Blocked.');
    await expect(page.locator('#panel-stop-no')).toBeFocused();
    await page.click('#panel-stop-no');
    await expect(q).toBeHidden();
    await page.click('#panel-stop');
    await page.keyboard.press('Escape');
    await expect(q).toBeHidden();
    await expectOnly(page, 'panel');
    expect(await count(page, 'run_set_status')).toBe(0);
    expect(await count(page, 'run_stop')).toBe(0);
    await page.click('#panel-stop');
    await page.click('#panel-stop-yes');
    await expectOnly(page, 'review');
    expect((await lastCall(page, 'run_stop')).args).toEqual({ fromFailAt: 1 });
  });

  test('★ F10-11 the stop fails after the save: the message says it was saved; Stop run retries only the stop', async ({ page }) => {
    await openFail(page, { stopError: 'Could not write the run log.' });
    await text(page).fill('Checkout button missing');
    await page.click('#panel-stop');
    await page.click('#panel-stop-yes');
    await expect(page.locator('#panel-error')).toHaveText('Saved as Fail, but the run did not stop: Could not write the run log. Choose Stop run to try again.');
    await expectOnly(page, 'panel');
    await page.evaluate(() => { window.__MOCK__.stopError = null; });
    await page.click('#panel-stop-yes');
    await expectOnly(page, 'review');
    expect(await count(page, 'run_set_status')).toBe(1);
    expect(await count(page, 'run_stop')).toBe(2);
  });
});

// ---------------------------------------------------------------- F10-3, F10-8, F10-9, F10-18

test.describe('F10 API calls', () => {
  test('★ F10-3 Attach then Cancel attaches nothing', async ({ page }) => {
    await openFail(page);
    await apiTab(page);
    await callBox(page, POST500).check();
    await page.click('#api-attach');
    await page.click('#panel-cancel');
    await expectOnly(page, 'bar');
    expect(await count(page, 'api_attach')).toBe(0);
    const v = await view(page);
    expect(v.steps[0].apiCalls).toEqual([]);
    expect(v.steps[0].consoleFile).toBeNull();
  });

  test('★ F10-8 picked calls are listed with Remove; attached rows are marked and cannot be picked again', async ({ page }) => {
    await openFail(page);
    await apiTab(page);
    await callBox(page, POST500).check();
    await page.click('#api-attach');
    await expect(page.locator('#panel-att')).toContainText('To attach on Save: 1 API call');
    await page.click('#panel-att-remove');
    await expect(page.locator('#panel-att')).toBeHidden();
    await apiTab(page);
    await callBox(page, POST500).check();
    await page.click('#api-attach');
    await text(page).fill('Add to cart fails');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    await page.click('#btn-prev');
    await page.click('#btn-fail');
    await expect(page.locator('#panel-att')).toContainText('Attached: 1 API call');
    await apiTab(page);
    const row = callBox(page, /^Attached: POST .*\/api\/cart\/items, 500$/);
    await expect(row).toBeDisabled();
    await expect(row).toBeChecked();
  });

  test('★ F10-9 Esc in the preview goes back to the list and keeps the panel', async ({ page }) => {
    await openFail(page);
    await apiTab(page);
    await panel(page).getByRole('button', { name: /^Preview POST .*\/api\/cart\/items, 500$/ }).click();
    await expect(page.locator('#api-preview')).toBeVisible();
    await page.keyboard.press('Escape');
    await expectOnly(page, 'panel');
    await expect(page.locator('#api-preview')).toBeHidden();
    await expect(panel(page).getByRole('button', { name: /^Preview POST .*\/api\/cart\/items, 500$/ })).toBeFocused();
  });

  test('★ F10-18 the mock refuses a call already on the step (E11, like Rust; ★ against the old mock)', async ({ page }) => {
    await openFail(page);
    const v = await view(page);
    await invoke(page, 'api_attach', { stepId: v.steps[0].id, callIds: ['c2'], consoleIds: [] });
    const e = await page.evaluate((id) => window.__TAURI_INTERNALS__.invoke('api_attach', { stepId: id, callIds: ['c2'], consoleIds: [] }).then(() => 'ok', (x) => String(x)), v.steps[0].id);
    expect(e).toBe('That call is already attached to this step.');
  });

  test('★ F10-3 a failed attach after the save keeps the panel and the picks; Save again sends them', async ({ page }) => {
    await openFail(page, { attachError: 'The extension went away.' });
    await apiTab(page);
    await callBox(page, POST500).check();
    await page.click('#api-attach');
    await text(page).fill('Add to cart fails');
    await page.click('#panel-save');
    await expect(page.locator('#panel-error')).toContainText('Saved, but the API calls were not attached: The extension went away.');
    await expectOnly(page, 'panel');
    await page.evaluate(() => { window.__MOCK__.attachError = null; });
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    const v = await view(page);
    expect(v.steps[0].status).toBe('fail');
    expect(v.steps[0].apiCalls.map((c) => c.callId)).toEqual(['c2']);
  });
});

// ---------------------------------------------------------------- F10-16

test.describe('F10-16 Fail severity', () => {
  test('★ none by default, keyboard reachable, saved, shown in Review and kept on reopen', async ({ page }) => {
    await openFail(page);
    const group = page.locator('#sev-wrap');
    await expect(group).toBeVisible();
    await expect(group.getByRole('radio', { name: 'None' })).toBeChecked();
    await text(page).fill('Price shows 0');
    await page.keyboard.press('Tab');
    await expect(group.getByRole('radio', { name: 'None' })).toBeFocused();
    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('ArrowRight');
    await expect(group.getByRole('radio', { name: 'Major' })).toBeChecked();
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    expect((await lastCall(page, 'run_set_status')).args).toMatchObject({ status: 'fail', severity: 'major' });
    await page.click('#btn-prev');
    await page.click('#btn-fail');
    await expect(group.getByRole('radio', { name: 'Major' })).toBeChecked();
    await page.click('#panel-stop');
    await page.click('#panel-stop-yes');
    await expectOnly(page, 'review');
    await expect(page.locator('#review')).toContainText('Severity: Major');
  });

  test('no severity sends none; Blocked and Skip have no severity choice', async ({ page }) => {
    await openFail(page);
    await text(page).fill('Price shows 0');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    expect((await lastCall(page, 'run_set_status')).args.severity).toBeUndefined();
    for (const id of ['#btn-blocked', '#btn-skip']) {
      await page.click(id);
      await expect(page.locator('#sev-wrap')).toBeHidden();
      await page.keyboard.press('Escape');
      await expectOnly(page, 'bar');
    }
  });

  for (const [sev, label, prio, note] of [
    ['major', 'Major', '2', 'Priority High comes from severity Major.'],
    ['critical', 'Critical', '', "No Jira priority matches severity Critical, so Jira's default priority is used."],
  ]) {
    test(`★ Log bug: severity ${label} → ${prio ? 'Priority High' : 'Jira default'}, said in the form`, async ({ page }) => {
      await openFail(page, JIRA);
      await text(page).fill('Price shows 0');
      await page.locator('#sev-wrap').getByRole('radio', { name: label }).check();
      await page.locator('#panel-logbug').click();
      expect((await lastCall(page, 'run_set_status')).args).toMatchObject({ severity: sev });
      const form = page.locator('#bug-modal');
      await expect(form.locator('#bug-prio-note')).toHaveText(note);
      await expect(form.locator('#bugf-priority')).toHaveValue(prio);
      await form.locator('summary', { hasText: 'Description that will be sent' }).click();
      await expect(form.locator('#bug-preview')).toContainText(`Severity: ${label}`);
    });
  }
});

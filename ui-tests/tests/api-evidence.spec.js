// docs/dev/spec-bar-and-review-edit.md I: Fail panel "API calls" tab (I4) and Settings → API evidence (I2, I6),
// against the mock. The extension's own e2e lives in tests/extension*.spec.js (owned by the extension agent).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun } = require('./helpers');

const panel = (page) => page.locator('#panel');
const apiTab = (page) => panel(page).getByRole('tab', { name: /API calls/ });
const callBox = (page, re) => panel(page).getByRole('checkbox', { name: re });
const search = (page) => panel(page).getByRole('searchbox', { name: 'Search API calls' });

async function openApiTab(page, scenario = {}) {
  await boot(page, scenario);
  await startRun(page);
  await page.click('#btn-fail');
  await expectOnly(page, 'panel');
  await apiTab(page).click();
  await expect(apiTab(page)).toHaveAttribute('aria-selected', 'true');
}

test.describe('I4. Fail panel API calls', () => {
  test('only the Fail panel has the API calls tab', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-blocked');
    await expect(apiTab(page)).toBeHidden();
  });

  test('shows the recording state with the F1 time and the count', async ({ page }) => {
    await openApiTab(page);
    await expect(panel(page)).toContainText('● Recording since 14:32:05 IST');
    await expect(panel(page)).toContainText('Google Chrome · Demo Store – Cart');
    expect((await calls(page, 'api_calls')).pop().args).toEqual({ query: '' });
  });

  test('lists recent failures first (500 and network error), then recent calls', async ({ page }) => {
    await openApiTab(page);
    const labels = await panel(page).getByRole('checkbox').evaluateAll((els) => els.map((e) => e.getAttribute('aria-label')));
    expect(labels[0]).toMatch(/^Attach POST .*\/api\/cart\/items, 500$/);
    expect(labels[1]).toMatch(/^Attach GET .*\/api\/stock, network error$/);
    await expect(panel(page).locator('#api-list')).toContainText('Failed');
  });

  test('polls of the same path are grouped "×N", and members can be shown and picked', async ({ page }) => {
    await openApiTab(page);
    await expect(panel(page).locator('#api-list')).toContainText(/×\d+/);
    await panel(page).getByRole('button', { name: /api\/cart\/count, \d+ calls\. Show each/ }).click();
    await expect(callBox(page, /^Attach GET .*\/api\/cart\/count, 200$/).nth(1)).toBeVisible();
  });

  test('search filters by status class, status, URL and body text', async ({ page }) => {
    await openApiTab(page);
    const box = search(page);
    await box.fill('4xx');
    await expect(callBox(page, /\/api\/login/)).toBeVisible();
    await expect(callBox(page, /\/api\/cart\/items/)).toHaveCount(0);
    expect((await calls(page, 'api_calls')).pop().args).toEqual({ query: '4xx' });
    await box.fill('500');
    await expect(callBox(page, /\/api\/cart\/items/)).toBeVisible();
    await expect(callBox(page, /\/api\/login/)).toHaveCount(0);
    await box.fill('recommendations');
    await expect(callBox(page, /\/api\/recommendations/)).toBeVisible();
    await box.fill('stock service');
    await expect(callBox(page, /\/api\/cart\/items/)).toBeVisible();
  });

  test('no match says so; Esc clears the search', async ({ page }) => {
    await openApiTab(page);
    await search(page).fill('nothing-matches-this');
    await expect(panel(page)).toContainText('No calls match "nothing-matches-this".');
    await search(page).press('Escape');
    await expect(search(page)).toHaveValue('');
    await expect(callBox(page, /\/api\/cart\/items/)).toBeVisible();
    await expectOnly(page, 'panel');
  });

  test('preview shows the masked call and goes back to the list', async ({ page }) => {
    await openApiTab(page);
    await panel(page).getByRole('button', { name: /^Preview POST .*\/api\/cart\/items, 500$/ }).click();
    expect((await calls(page, 'api_call')).pop().args).toEqual({ id: 'c2' });
    const pv = panel(page).locator('#api-pv-body');
    await expect(pv).toContainText('Authorization: •••');
    await expect(pv).toContainText('Set-Cookie: •••');
    await expect(pv).toContainText('stock service unavailable');
    await panel(page).getByRole('button', { name: 'Back to list' }).click();
    await expect(callBox(page, /\/api\/cart\/items/)).toBeVisible();
  });

  test('select calls and Attach: they are attached with the console when the Fail is saved (F10-3)', async ({ page }) => {
    await openApiTab(page);
    const attach = panel(page).locator('#api-attach');
    await expect(attach).toBeDisabled();
    await callBox(page, /^Attach POST .*\/api\/cart\/items, 500$/).check();
    await callBox(page, /^Attach GET https:\/\/demo\.store\.test\/api\/cart, 200$/).check();
    await expect(panel(page)).toContainText('2 selected');
    await expect(attach).toHaveText('Attach 2');
    await attach.click();
    await expect(panel(page).getByRole('tab', { name: 'Note' })).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('#panel-att')).toContainText('To attach on Save: 2 API calls, 2 console entries');
    expect(await calls(page, 'api_attach')).toHaveLength(0);
    await page.locator('#panel textarea').fill('Add to cart fails with 500.');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    const seq = (await page.evaluate(() => window.__MOCK_CALLS__.map((c) => c.cmd)));
    expect(seq.lastIndexOf('run_set_status')).toBeLessThan(seq.lastIndexOf('api_attach'));
    const a = (await calls(page, 'api_attach')).pop().args;
    const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
    expect(a).toEqual({ stepId: v.steps[0].id, callIds: ['c2', 'c3'], consoleIds: ['r/console/3', 'r/console/1'] });
    expect(v.steps[0].apiCalls.map((c) => c.id)).toEqual(['c2', 'c3']);
  });

  test('connected with an empty buffer: the empty state names the tab', async ({ page }) => {
    await openApiTab(page, { apiCalls: 'none' });
    await expect(panel(page)).toContainText('No API calls recorded on Demo Store – Cart yet.');
  });

  test('no browser connected: the empty state asks to install the extension', async ({ page }) => {
    await openApiTab(page, { apiPaired: false, browsers: [{ id: 'chrome', name: 'Google Chrome', state: 'notInstalled' }, { id: 'edge', name: 'Microsoft Edge', state: 'notInstalled' }] });
    await expect(panel(page)).toContainText('Install the browser extension to record API calls.');
    await expect(search(page)).toBeHidden();
    await panel(page).getByRole('button', { name: 'How to install' }).click();
    expect((await calls(page, 'open_link')).pop().args).toEqual({ what: 'extensionHelp' });
  });

  test('Save as Fail still works after using the API tab', async ({ page }) => {
    await openApiTab(page);
    await panel(page).getByRole('tab', { name: 'Note' }).click();
    await page.locator('#panel textarea').fill('Add to cart fails with 500.');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
  });
});

test.describe('I2 / I6. Settings → API evidence', () => {
  async function apiSettings(page, scenario) {
    await boot(page, scenario);
    await page.locator('#home').getByRole('button', { name: /Settings/ }).click();
    await page.locator('#settings').getByRole('tab', { name: 'API evidence' }).click();
    return page.locator('#settings').getByRole('tabpanel');
  }

  test('lists each browser with its state; no pairing code', async ({ page }) => {
    const p = await apiSettings(page, { apiPaired: true });
    await expect(p.locator('#browser-list')).toContainText('Google Chrome');
    await expect(p.locator('#browser-list')).toContainText('Connected');
    await expect(p.locator('#browser-list')).toContainText('Microsoft Edge');
    await expect(p.locator('#browser-list')).toContainText('Extension not installed');
    await expect(p).not.toContainText(/pairing code|6-digit/i);
  });

  test('Test sends a test call to a connected browser', async ({ page }) => {
    const p = await apiSettings(page, { apiPaired: true });
    await p.getByRole('button', { name: 'Test Google Chrome' }).click();
    expect((await calls(page, 'browser_test')).pop().args).toEqual({ id: 'chrome' });
    await expect(p).toContainText('✓ Test call arrived from Google Chrome (masked).');
  });

  test('Disconnect updates the row', async ({ page }) => {
    const p = await apiSettings(page, { apiPaired: true });
    await p.getByRole('button', { name: 'Disconnect Google Chrome' }).click();
    expect((await calls(page, 'browser_disconnect')).pop().args).toEqual({ id: 'chrome' });
    await expect(p.locator('#browser-list')).toContainText('Not connected');
    await expect(p.getByRole('button', { name: 'Test Google Chrome' })).toHaveCount(0);
  });

  test('a browser that is not connected has no Test or Disconnect', async ({ page }) => {
    const p = await apiSettings(page, { apiPaired: false });
    await expect(p.locator('#browser-list')).toContainText('Not connected');
    await expect(p.getByRole('button', { name: /^Test / })).toHaveCount(0);
  });

  test('Install browser extension opens the guide with the folder and links', async ({ page }) => {
    const p = await apiSettings(page, { apiPaired: false });
    await p.getByRole('button', { name: 'Install browser extension' }).click();
    const modal = page.locator('#ext-modal');
    await expect(modal).toBeVisible();
    await expect(modal).toContainText('/Users/demo/Library/Application Support/Testmate QA Evidence/extension');
    expect((await calls(page, 'extension_install')).length).toBe(1);
    await page.locator('#ext-open-chrome').click();
    await page.locator('#ext-open-edge').click();
    await page.locator('#ext-open-folder').click();
    expect((await calls(page, 'open_link')).map((c) => c.args.what)).toEqual(['chromeExtensions', 'edgeExtensions']);
    expect((await calls(page, 'open_path')).pop().args.path).toContain('/extension');
    await page.keyboard.press('Escape');
    await expect(modal).toBeHidden();
  });

  test('the install guide is an opaque dialog, readable over the page behind it', async ({ page }) => {
    for (const scheme of ['light', 'dark']) {
      await page.emulateMedia({ colorScheme: scheme });
      const p = await apiSettings(page, { apiPaired: false });
      await p.getByRole('button', { name: 'Install browser extension' }).click();
      const dialog = page.locator('#ext-modal [role=dialog]');
      await expect(dialog).toBeVisible();
      const bg = await dialog.evaluate((n) => getComputedStyle(n).backgroundColor);
      expect(bg, `${scheme} dialog background`).not.toMatch(/rgba\(0, 0, 0, 0\)|transparent/);
      expect(bg.startsWith('rgb(') || /rgba\(.*, 1\)$/.test(bg), `${scheme}: ${bg}`).toBe(true);
      // The dialog sits on top: its centre is the dialog, not the page behind it.
      const box = await dialog.boundingBox();
      const hit = await page.evaluate(([x, y]) => !!document.elementFromPoint(x, y)?.closest('#ext-modal [role=dialog]'),
        [box.x + box.width / 2, box.y + 20]);
      expect(hit).toBe(true);
      if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/ext-modal-${scheme}.png` });
      await page.keyboard.press('Escape');
    }
  });

  test('How to install the extension opens the help link', async ({ page }) => {
    const p = await apiSettings(page, { apiPaired: false });
    await p.getByRole('button', { name: 'How to install the extension' }).click();
    expect((await calls(page, 'open_link')).pop().args).toEqual({ what: 'extensionHelp' });
  });
});

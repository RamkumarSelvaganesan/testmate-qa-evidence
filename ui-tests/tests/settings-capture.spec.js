// docs/dev/spec-bar-and-review-edit.md H: Settings (H1), region capture (H2), capture safety (H3).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun } = require('./helpers');

const settingsScreen = (page) => page.locator('#settings');
const tab = (page, name) => settingsScreen(page).getByRole('tab', { name });
const lastSet = async (page) => (await calls(page, 'settings_set')).pop()?.args.patch;

async function openSettings(page, scenario = {}) {
  await boot(page, scenario);
  await expectOnly(page, 'home');
  await page.locator('#home').getByRole('button', { name: /Settings/ }).click();
  await expect(settingsScreen(page)).toBeVisible();
  await expect(page.locator('#home')).toBeHidden();
}

// ---------- H1. Settings ----------

test.describe('H1. Settings', () => {
  test('opens from Home next to Run the pre-check, with one h1 and the tabs', async ({ page }) => {
    await openSettings(page);
    await expect(settingsScreen(page).locator('h1')).toHaveCount(1);
    for (const name of ['General', 'Capture', 'Output and reports', 'About']) {
      await expect(tab(page, new RegExp(name))).toBeVisible();
    }
    expect((await calls(page, 'settings_get')).length).toBeGreaterThan(0);
  });

  test('each tab shows its panel', async ({ page }) => {
    await openSettings(page);
    const expectations = [
      ['General', /Tester name/],
      ['Capture', /What to capture/],
      ['Output and reports', /File name pattern/],
      ['About', /0\.9\.0/],
    ];
    for (const [name, text] of expectations) {
      await tab(page, new RegExp(name)).click();
      await expect(tab(page, new RegExp(name))).toHaveAttribute('aria-selected', 'true');
      await expect(settingsScreen(page).getByRole('tabpanel')).toContainText(text);
    }
  });

  test('tabs work with the arrow keys', async ({ page }) => {
    await openSettings(page);
    await tab(page, /General/).focus();
    await page.keyboard.press('ArrowDown');
    await expect(tab(page, /Capture/)).toBeFocused();
  });

  test('tester name saves as you go and shows "Saved"', async ({ page }) => {
    await openSettings(page);
    const f = settingsScreen(page).getByLabel(/Tester name/);
    await expect(f).toHaveValue('');
    await f.fill('Asha');
    await f.blur();
    await expect.poll(() => lastSet(page)).toMatchObject({ tester: 'Asha' });
    await expect(settingsScreen(page)).toContainText(/Saved/);
  });

  test('the file name preview updates with the pattern', async ({ page }) => {
    await openSettings(page);
    await tab(page, /Output and reports/).click();
    const panel = settingsScreen(page).getByRole('tabpanel');
    await expect(panel.locator('#set-preview')).toHaveText('/Users/demo/Testmate QA Evidence Results/2026-12-19/TC-014/TC-014_place-an-order-as-a-guest_Passed_2026-12-19_1405.docx');
    const f = panel.getByLabel(/File name pattern/);
    await f.fill('{case}_{tester}_{date}');
    await f.blur();
    await expect(panel.locator('#set-preview')).toHaveText(/\/TC-014_demo\.tester_2026-12-19\.docx$/);
    await expect.poll(() => lastSet(page)).toMatchObject({ fileNamePattern: '{case}_{tester}_{date}' });
  });

  test('an unknown token is blocked with the reason', async ({ page }) => {
    await openSettings(page);
    await tab(page, /Output and reports/).click();
    const panel = settingsScreen(page).getByRole('tabpanel');
    const f = panel.getByLabel(/File name pattern/);
    await f.fill('{case}_{nope}');
    await f.blur();
    await expect(panel.locator('.field-error[data-for=fileNamePattern]')).toHaveText('Unknown token {nope}.');
    const saved = await page.evaluate(() => window.__MOCK_SETTINGS__());
    expect(saved.fileNamePattern).toBe('{case}_{title}_{result}_{date}_{time}');
  });

  test('turning both Word and PDF off is refused', async ({ page }) => {
    await openSettings(page);
    await tab(page, /Output and reports/).click();
    const panel = settingsScreen(page).getByRole('tabpanel');
    await panel.getByLabel('Word (.docx)').uncheck();
    await expect.poll(async () => (await page.evaluate(() => window.__MOCK_SETTINGS__())).formatDocx).toBe(false);
    const pdf = panel.getByLabel('PDF');
    await expect(pdf).toBeChecked();
    await expect(pdf).toBeDisabled();
    // The backend refuses it too, and the UI shows the field error.
    await pdf.evaluate((e) => { e.disabled = false; });
    await pdf.click();
    await expect(panel.locator('.field-error[data-for=formats]')).toContainText('keep at least one format on');
    expect((await page.evaluate(() => window.__MOCK_SETTINGS__())).formatPdf).toBe(true);
    // F21-4: the refused box goes back to the value in force.
    await expect(pdf).toBeChecked();
  });

  test('Theme switches the page', async ({ page }) => {
    await openSettings(page);
    const panel = settingsScreen(page).getByRole('tabpanel');
    await panel.getByRole('radio', { name: 'Dark' }).check();
    await expect.poll(() => lastSet(page)).toMatchObject({ theme: 'dark' });
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await panel.getByRole('radio', { name: 'Light' }).check();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
    await panel.getByRole('radio', { name: 'Follow system' }).check();
    await expect(page.locator('html')).not.toHaveAttribute('data-theme', /./);
  });

  test('Reset to defaults asks first; Cancel keeps the values, confirm resets', async ({ page }) => {
    await openSettings(page, { settings: { tester: 'Asha', theme: 'dark' } });
    let native = false;
    page.on('dialog', (d) => {
      native = true;
      d.dismiss();
    });
    await settingsScreen(page).getByRole('button', { name: /Reset to defaults/ }).click();
    const confirm = page.locator('#reset-confirm');
    await expect(confirm).toBeVisible();
    await expect(confirm).toContainText('Reset every setting to its default, including hotkeys and your name? Jira sign-in, runs and reports are kept.');
    await expect(confirm.getByRole('button', { name: 'Cancel' })).toBeFocused();
    await confirm.getByRole('button', { name: 'Cancel' }).click();
    await expect(confirm).toBeHidden();
    await settingsScreen(page).getByRole('button', { name: /Reset to defaults/ }).click();
    await page.keyboard.press('Escape');
    await expect(confirm).toBeHidden();
    expect(await calls(page, 'settings_reset')).toEqual([]);
    await expect(settingsScreen(page).getByLabel(/Tester name/)).toHaveValue('Asha');
    await settingsScreen(page).getByRole('button', { name: /Reset to defaults/ }).click();
    await confirm.getByRole('button', { name: 'Reset', exact: true }).click();
    expect((await calls(page, 'settings_reset')).length).toBe(1);
    await expect(settingsScreen(page).getByLabel(/Tester name/)).toHaveValue('');
    await expect(page.locator('html')).not.toHaveAttribute('data-theme', /./);
    expect(native).toBe(false);
  });

  test('Save reports to: Change calls pick_folder and saves the folder', async ({ page }) => {
    await openSettings(page);
    await tab(page, /Output and reports/).click();
    await settingsScreen(page).getByRole('tabpanel').getByRole('button', { name: /Change|Choose/ }).click();
    expect((await calls(page, 'pick_folder')).length).toBe(1);
    await expect.poll(() => lastSet(page)).toMatchObject({ outputDir: '/Users/demo/Evidence' });
    await expect(settingsScreen(page).locator('#set-outdir')).toHaveText('/Users/demo/Evidence');
  });

  test('Settings has a way back to Home', async ({ page }) => {
    await openSettings(page);
    await settingsScreen(page).getByRole('button', { name: 'Back' }).click();
    await expectOnly(page, 'home');
  });
});

// ---------- H2. region capture ----------

test.describe('H2. region capture', () => {
  test('⋯ "Capture region once" captures in region mode', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-more');
    await page.locator('#bar-menu').getByRole('menuitem', { name: /Capture region once/ }).click();
    const overlay = page.locator('#region-overlay');
    if (await overlay.count()) {
      await expect(overlay).toBeVisible();
      const box = await overlay.boundingBox();
      await page.mouse.move(box.x + 20, box.y + 20);
      await page.mouse.down();
      await page.mouse.move(box.x + 200, box.y + 120);
      await page.mouse.up();
    }
    await expect.poll(async () => (await calls(page, 'run_capture')).map((c) => c.args.mode)).toEqual(['region']);
    await expect(page.locator('#toast')).toContainText('Saved Fig 1.1');
  });

  test('Esc cancels a region capture and nothing is saved', async ({ page }) => {
    await boot(page, { regionCancel: true });
    await startRun(page);
    await page.click('#btn-more');
    await page.locator('#bar-menu').getByRole('menuitem', { name: /Capture region once/ }).click();
    const overlay = page.locator('#region-overlay');
    if (await overlay.count()) {
      await expect(overlay).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(overlay).toBeHidden();
    }
    await expectOnly(page, 'bar');
    await expect(page.locator('#toast')).not.toContainText('Saved Fig');
    await expect(page.locator('#bar .error')).toBeEmpty();
    const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
    expect(v.imageCount).toBe(0);
  });
});

// ---------- H3. capture safety ----------

test.describe('H3. capture toast', () => {
  test('Undo within 5 s removes the image', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    const id = (await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'))).steps[0].images[0].evidenceId;
    await page.waitForTimeout(2000);
    await page.locator('#toast').getByRole('button', { name: /Undo/ }).click();
    expect((await calls(page, 'evidence_remove')).map((c) => c.args)).toEqual([{ evidenceId: id }]);
    await expect(page.locator('#bar-imgs')).toContainText('0');
  });

  test('the toast shows a thumbnail', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await expect(page.locator('#toast img')).toHaveAttribute('src', /^data:image\/png;base64,/);
  });

  test('an almost-black image shows the warning with Remove and Keep', async ({ page }) => {
    await boot(page, { blackCapture: true });
    await startRun(page);
    await page.click('#btn-capture');
    const t = page.locator('#toast');
    await expect(t).toContainText('This screenshot is almost all black. Protected video (Netflix, Prime Video) and some apps block screenshots.');
    await expect(t.getByRole('button', { name: /^Keep/ })).toBeVisible();
    await t.getByRole('button', { name: /^Remove/ }).click();
    expect((await calls(page, 'evidence_remove')).length).toBe(1);
  });

  test('Keep on the black-image warning keeps the image', async ({ page }) => {
    await boot(page, { blackCapture: true });
    await startRun(page);
    await page.click('#btn-capture');
    await page.locator('#toast').getByRole('button', { name: /^Keep/ }).click();
    await expect(page.locator('#toast')).toBeHidden();
    expect(await calls(page, 'evidence_remove')).toEqual([]);
  });
});

// ---------- H2b. Selected region: draw every time or keep one box ----------

test.describe('H2b. Selected region options', () => {
  test('the two region options show only while Selected region is chosen', async ({ page }) => {
    await openSettings(page);
    await tab(page, /Capture/).click();
    const s = settingsScreen(page);
    await expect(s.getByLabel('Draw the region every time')).toBeHidden();
    await s.getByLabel('Selected region').check();
    await expect.poll(() => lastSet(page)).toEqual({ captureMode: 'region' });
    await expect(s.getByLabel('Draw the region every time')).toBeVisible();
    await expect(s.getByLabel('Draw the region every time')).toBeChecked();
    await expect(s.getByLabel(/Same region every time/)).toBeVisible();
  });

  test('Same region every time saves the mode and explains the first capture', async ({ page }) => {
    await openSettings(page);
    await tab(page, /Capture/).click();
    const s = settingsScreen(page);
    await s.getByLabel('Selected region').check();
    await s.getByLabel(/Same region every time/).check();
    await expect.poll(() => lastSet(page)).toEqual({ regionMode: 'fixed' });
    await expect(page.locator('#region-saved')).toContainText('next capture asks you to draw one');
    await expect(s.getByRole('button', { name: 'Draw again' })).toBeHidden();
  });

  test('a saved box shows its size, and Draw again clears it', async ({ page }) => {
    await openSettings(page, {
      settings: {
        captureMode: 'region',
        regionMode: 'fixed',
        fixedRegion: { displayId: '1', x: 10, y: 20, w: 1280, h: 720, scale: 2 },
      },
    });
    await tab(page, /Capture/).click();
    await expect(page.locator('#region-saved')).toContainText('1280 × 720 px');
    await settingsScreen(page).getByRole('button', { name: 'Draw again' }).click();
    await expect.poll(() => lastSet(page)).toEqual({ fixedRegion: null });
    await expect(page.locator('#region-saved')).toContainText('next capture asks you to draw one');
  });
});

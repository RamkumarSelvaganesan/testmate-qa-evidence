// UI fix batch 2 (settings that did nothing, found by the guide writer).
// Each test here failed on the code before the fix.
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, failStep, finish, exportAll } = require('./helpers');

const cursor = (page) => page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke('run_view')).cursor);
const emit = (page, event, payload) => page.evaluate(([e, p]) => window.__MOCK_EMIT__(e, p), [event, payload]);

test.describe('1. Move to the next step after Pass or Fail (advanceOnPass)', () => {
  test('off: Pass stays on the step', async ({ page }) => {
    await boot(page, { settings: { advanceOnPass: false } });
    await startRun(page);
    await page.click('#btn-pass');
    await expect.poll(() => calls(page, 'run_set_status').then((c) => c.length)).toBe(1);
    expect(await cursor(page)).toBe(0);
    expect(await calls(page, 'run_go')).toEqual([]);
  });

  test('off: a saved Fail stays on the step', async ({ page }) => {
    await boot(page, { settings: { advanceOnPass: false } });
    await startRun(page);
    await failStep(page, 'Cart stays empty');
    await expectOnly(page, 'bar');
    expect(await cursor(page)).toBe(0);
  });

  test('on: a saved Fail moves to the next step (PRD: after Pass or Fail)', async ({ page }) => {
    await boot(page, { settings: { advanceOnPass: true } });
    await startRun(page);
    await failStep(page, 'Cart stays empty');
    await expectOnly(page, 'bar');
    await expect.poll(() => cursor(page)).toBe(1);
  });

  test('off: the Pass hotkey and Result menu P follow the same rule', async ({ page }) => {
    await boot(page, { settings: { advanceOnPass: false } });
    await startRun(page);
    await emit(page, 'hotkey', { action: 'pass' });
    await expect.poll(() => calls(page, 'run_set_status').then((c) => c.length)).toBe(1);
    await emit(page, 'hotkey', { action: 'resultMenu' });
    await page.keyboard.press('p');
    await expect.poll(() => calls(page, 'run_set_status').then((c) => c.length)).toBe(2);
    expect(await cursor(page)).toBe(0);
  });

  test('off: Skip still moves on', async ({ page }) => {
    await boot(page, { settings: { advanceOnPass: false } });
    await startRun(page);
    await page.click('#btn-skip');
    await page.locator('#panel textarea').fill('No test data');
    await page.click('#panel-save');
    await expect.poll(() => cursor(page)).toBe(1);
  });
});

test.describe('2. Ask each time', () => {
  test('Capture asks Full screen or Region; F captures full screen', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'ask' } });
    await startRun(page);
    await page.click('#btn-capture');
    const ask = page.locator('#bar-ask');
    await expect(ask).toBeVisible();
    await expect(ask.getByRole('button', { name: 'Full screen [F]' })).toBeFocused();
    await expect(ask.getByRole('button', { name: 'Region [R]' })).toBeVisible();
    expect(await calls(page, 'run_capture')).toEqual([]);
    await page.keyboard.press('f');
    await expect.poll(async () => (await calls(page, 'run_capture')).map((c) => c.args)).toEqual([{ mode: 'full' }]);
    await expect(ask).toBeHidden();
  });

  test('R captures a region', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'ask' } });
    await startRun(page);
    await page.click('#btn-capture');
    await page.keyboard.press('r');
    await expect.poll(async () => (await calls(page, 'run_capture')).map((c) => c.args)).toEqual([{ mode: 'region' }]);
  });

  test('Esc cancels: nothing is captured', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'ask' } });
    await startRun(page);
    await page.click('#btn-capture');
    await page.keyboard.press('Escape');
    await expect(page.locator('#bar-ask')).toBeHidden();
    await expect(page.locator('#btn-capture')).toBeFocused();
    expect(await calls(page, 'run_capture')).toEqual([]);
  });

  test('the capture-ask event (hotkey) shows the chooser; Esc hands focus back to the app under test', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'ask' } });
    await startRun(page);
    await emit(page, 'capture-ask', {});
    await expect(page.locator('#bar-ask')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('#bar-ask')).toBeHidden();
    await expect.poll(() => calls(page, 'bar_release_focus').then((c) => c.length)).toBeGreaterThan(0);
    expect(await calls(page, 'run_capture')).toEqual([]);
  });

  test('Full screen mode still captures at once', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'full' } });
    await startRun(page);
    await page.click('#btn-capture');
    await expect.poll(() => calls(page, 'run_capture').then((c) => c.length)).toBe(1);
    await expect(page.locator('#bar-ask')).toBeHidden();
  });
});

test('3. one older report reads "1 older report here still shows…"', async ({ page }) => {
  await boot(page, { trashPrompt: 'trash' });
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await finish(page);
  await exportAll(page);
  await page.click('#done-review');
  await page.getByRole('button', { name: 'Remove Fig 1.2' }).click();
  await page.click('#export');
  for (let i = 0; i < 40 && !(await page.locator('#export-trash').isVisible()); i++) {
    for (const id of ['#evidence-ok', '#confirm-ok']) if (await page.locator(id).isVisible()) await page.click(id);
    await page.waitForTimeout(50);
  }
  await expect(page.locator('#trash-text')).toHaveText('1 older report here still shows a screenshot you removed. Move it to the Trash?');
});

test('4. the PDF option says "archive-safe" (K-R3 UX 12)', async ({ page }) => {
  await boot(page);
  await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'Output and reports' }).click();
  const pdf = page.getByRole('checkbox', { name: /^PDF/ });
  await expect(pdf).toBeVisible();
  await expect(page.locator('#pdf-hint')).toHaveText('archive-safe');
});

test('5. Done offers "Retest this case" (PRD S5, F16-10)', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await failStep(page, 'Cart stays empty');
  await finish(page);
  await exportAll(page);
  await expect(page.locator('#retest')).toHaveText('Retest this case');
  await expect(page.locator('#retest')).toHaveAccessibleDescription(/^Starts a new run of all 5 steps, linked to this one\./);
});

// docs/dev/spec-bar-and-review-edit.md D (decisions after QA) and E (Continue testing from Review).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, startQuick, exportAll, leaveUnmarked } = require('./helpers');

const card = (page, n) => page.locator('#review-steps > li:not(.add-slot)').nth(n - 1);
const banner = (page) => page.locator('#review-banner');
const stepOf = (page, n, total) => expect(page.locator('#bar-title')).toHaveText(new RegExp(`Step ${n}${total ? `\\s*/\\s*${total}` : ''}`));
const option = (scope, name) => scope.locator('[role=option],[role=menuitem]').filter({ hasText: name });

async function stopFromBar(page) {
  await page.click('#btn-more');
  await page.click('#m-stop');
  await page.click('#stop-yes');
  await expectOnly(page, 'review');
}

/** TC-014: step 1 Pass, then Stop run → Review (Incomplete, steps 2–5 Not run). */
async function stoppedRun(page) {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await stepOf(page, 2, 5);
  await stopFromBar(page);
  await expect(banner(page)).toContainText(/Incomplete/);
}

/** TC-014: step 1 Fail with "Save and stop run" → Review (Failed, rest Blocked). */
async function failedRun(page) {
  await boot(page);
  await startRun(page);
  await page.click('#btn-fail');
  await page.locator('#panel textarea').fill('Search shows no results.');
  await page.click('#panel-stop');
  await page.click('#panel-stop-yes'); // F10-4: confirm
  await expectOnly(page, 'review');
}

async function exportToDone(page) {
  await exportAll(page);
}

// ---------- E. Continue testing ----------

test('Review always shows Continue testing next to Export', async ({ page }) => {
  await stoppedRun(page);
  await expect(page.locator('#review-continue')).toBeVisible();
  await expect(page.locator('#review-continue')).toHaveText(/Continue testing/);
});

test('Continue testing on an ended planned run reopens it on the first Not run step', async ({ page }) => {
  await stoppedRun(page);
  await page.click('#review-continue');
  await expectOnly(page, 'bar');
  await stepOf(page, 2, 5);
  expect((await calls(page, 'run_reopen')).length).toBe(1);
  const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
  expect(v.state).toBe('active');
  expect(v.reopenedAt.length).toBe(1);
});

test('Continue testing on a planned run with no Not run step adds a new step', async ({ page }) => {
  await failedRun(page);
  await page.click('#review-continue');
  await expectOnly(page, 'bar');
  await stepOf(page, 6, 6);
  await expect(page.locator('#step-text-input')).toBeFocused();
});

test('Continue testing on an ended Quick run adds a new step and focuses the step text', async ({ page }) => {
  await boot(page);
  await startQuick(page);
  await page.click('#btn-capture');
  await page.click('#btn-finish');
  await leaveUnmarked(page);
  await expectOnly(page, 'review');
  await page.click('#review-continue');
  await expectOnly(page, 'bar');
  await stepOf(page, 2);
  await expect(page.locator('#step-text-input')).toBeVisible();
  await expect(page.locator('#step-text-input')).toBeFocused();
});

test('Continue testing on an active run (Review so far) just goes back to the bar', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-pass');
  await page.click('#btn-more');
  await page.click('#m-review');
  await expectOnly(page, 'review');
  await page.click('#review-continue');
  await expectOnly(page, 'bar');
  await stepOf(page, 2, 5);
  const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
  expect(v.steps.length).toBe(5);
  expect(v.reopenedAt).toEqual([]);
});

async function addHere(page, n, text) {
  const ids = (await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'))).steps.map((s) => s.id);
  const slot = page.locator(`#review-steps [data-after="${ids[n - 1]}"]`);
  const btn = slot.locator('.add-after');
  await expect(btn).toHaveAccessibleName(`Add a step after step ${n}`);
  await btn.click();
  const input = slot.locator('input');
  await expect(input).toBeFocused();
  await input.fill(text);
  await input.press('Enter');
  await expectOnly(page, 'bar');
  expect((await calls(page, 'run_add_step')).pop().args).toMatchObject({ afterStepId: ids[n - 1], text });
}

test('＋ Add a step here adds after that card and opens the bar on it', async ({ page }) => {
  await stoppedRun(page);
  await addHere(page, 2, 'Check the cart badge');
  await stepOf(page, 3, 6);
  await expect(page.locator('#bar-step')).toHaveText('Check the cart badge');
});

test('＋ Add a step here on a run with no Not run step adds exactly one step', async ({ page }) => {
  await failedRun(page);
  await addHere(page, 1, 'Retry the search with a typo');
  await stepOf(page, 2, 6);
  const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
  expect(v.steps.map((s) => s.text)).not.toContain('Step 7');
  expect(v.steps.length).toBe(6);
});

test('after export, Continue testing shows the changed-after-export note and Export again', async ({ page }) => {
  await stoppedRun(page);
  await exportToDone(page);
  await page.click('#done-review');
  await expectOnly(page, 'review');
  await page.click('#review-continue');
  await expectOnly(page, 'bar');
  await page.click('#btn-capture');
  await page.click('#btn-finish');
  await leaveUnmarked(page);
  await expectOnly(page, 'review');
  await expect(page.locator('#review')).toContainText('Changed since the last export. Export again to update the report.');
  await expect(page.locator('#export')).toHaveText(/Export again/);
});

test('the overall result recalculates after reopen and new statuses', async ({ page }) => {
  await stoppedRun(page);
  await page.click('#review-continue');
  await expectOnly(page, 'bar');
  for (let n = 2; n <= 5; n++) {
    await stepOf(page, n, 5);
    if (n > 2) await page.waitForTimeout(420); // F09-2: Pass waits 400 ms after a Pass that moved on
    await page.click('#btn-pass');
  }
  await page.click('#btn-finish');
  await leaveUnmarked(page);
  await expectOnly(page, 'review');
  await expect(banner(page)).toContainText(/Passed/);
});

// ---------- D. decisions after the first QA pass ----------

test('Done → Review and edit (#done-review) opens Review', async ({ page }) => {
  await failedRun(page);
  await exportToDone(page);
  await expect(page.locator('#done-review')).toHaveText(/Review and edit/);
  await page.click('#done-review');
  await expectOnly(page, 'review');
  await expect(page.locator('#review-continue')).toBeVisible();
});

test('a new status starts with an empty form; the same status keeps the current values', async ({ page }) => {
  await failedRun(page);
  // Step 1 is Fail; choosing Blocked starts empty.
  let c = card(page, 1);
  await c.locator('.status-menu').click();
  await option(c, 'Blocked').click();
  await expect(c.locator('textarea')).toHaveValue('');
  await expect(c.locator('select')).toHaveValue('');
  await c.getByRole('button', { name: /^Cancel$/ }).click();
  // Step 2 is Blocked ("Blocked by failure at step 1"); choosing Skipped starts empty.
  c = card(page, 2);
  await c.locator('.status-menu').click();
  await option(c, 'Skipped').click();
  await expect(c.locator('textarea')).toHaveValue('');
  await c.getByRole('button', { name: /^Cancel$/ }).click();
  // Step 1 again with Fail keeps the actual result.
  c = card(page, 1);
  await c.locator('.status-menu').click();
  await option(c, 'Fail').click();
  await expect(c.locator('textarea')).toHaveValue('Search shows no results.');
});

for (const [status, label] of [
  ['Fail', 'Save as Fail'],
  ['Blocked', 'Save as Blocked'],
  ['Skipped', 'Save as Skipped'],
]) {
  test(`Review form button reads "${label}"`, async ({ page }) => {
    await stoppedRun(page);
    const c = card(page, 3);
    await c.locator('.status-menu').click();
    await option(c, status).click();
    await expect(c.locator('form button[type=submit]')).toHaveText(label);
  });
}

test('＋ Add a step here in an ended Quick run adds one step and no extra empty step', async ({ page }) => {
  await boot(page);
  await startQuick(page);
  await page.click('#btn-capture');
  await page.click('#btn-finish');
  await leaveUnmarked(page);
  await expectOnly(page, 'review');
  await addHere(page, 1, 'Check the order total');
  expect(await calls(page, 'run_reopen')).toEqual([]);
  const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
  // F04-1: a captured Quick-run step is unnamed ("Step 1" is only shown, never stored).
  expect(v.steps.map((s) => s.text)).toEqual(['', 'Check the order total']);
  expect(v.state).toBe('active');
});

test('the "Add and capture" button of ＋ Add a step here can be clicked with the mouse', async ({ page }) => {
  await stoppedRun(page);
  const slot = page.locator('#review-steps .add-slot').nth(1);
  await slot.locator('.add-after').click();
  await slot.locator('input').fill('Check the cart badge');
  await slot.getByRole('button', { name: /^Add/ }).click({ timeout: 3000 });
  await expectOnly(page, 'bar');
});

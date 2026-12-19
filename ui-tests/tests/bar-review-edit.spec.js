// docs/dev/spec-bar-and-review-edit.md: A (capture bar layout) and B (edit in Review).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, startQuick, finish, failStep, exportAll } = require('./helpers');

const card = (page, n) => page.locator('#review-steps > li:not(.add-slot)').nth(n - 1);
const banner = (page) => page.locator('#review-banner');
const menuItem = (scope, name) =>
  scope.locator('[role=menuitem],[role=menuitemradio],[role=option]').filter({ hasText: name });

/** Open the status dropdown of step n and return its options scope. */
async function openStatus(page, n) {
  const c = card(page, n);
  await c.locator('.status-menu').click();
  return c;
}

/** Ended run of TC-014: step 1 Failed via "Save and stop run" (rest Blocked). */
async function failedRun(page) {
  await boot(page);
  await startRun(page);
  await failStep(page, 'Search shows no results.', true);
  await expectOnly(page, 'review');
  await expect(banner(page)).toContainText(/Failed/);
}

// ---------- A. capture bar ----------

test.describe('A. capture bar', () => {
  test('Finish is in row 1 of a planned run and not in the ⋯ menu', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await expect(page.locator('#bar .r1 #btn-finish')).toBeVisible();
    await expect(page.locator('#bar-menu #btn-finish')).toHaveCount(0);
    await expect(page.locator('#btn-add-step')).toBeHidden();
  });

  test('Quick run: Finish in row 1, disabled with a visible reason until the first capture (U12)', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    const fin = page.locator('#bar .r1 #btn-finish');
    await expect(fin).toBeVisible();
    await expect(fin).toBeDisabled();
    await expect(fin).toHaveAttribute('title', 'Capture at least one screenshot first.');
    // U12: the reason is visible text under the bar, not only a tooltip.
    await expect(page.locator('#bar').getByText('Capture at least one screenshot first.')).toBeVisible();
    await expect(page.locator('#btn-add-step')).toBeVisible();
    await page.click('#btn-capture');
    await expect(fin).toBeEnabled();
    await expect(page.locator('#bar').getByText('Capture at least one screenshot first.')).toBeHidden();
    await fin.click();
    // F04-8: one captured step with no result: Finish asks first.
    await expect(page.locator('#fin-q')).toHaveText('1 step has screenshots but no result.');
    await page.click('#fin-leave');
    await expectOnly(page, 'review');
  });

  test('⋯ menu order is Retry, Add step, Region, Review, Show in shares, separator, Stop; no Finish or ✕', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-more');
    const menu = page.locator('#bar-menu');
    await expect(menu).toBeVisible();
    await expect(page.locator('#btn-more')).toHaveAttribute('aria-expanded', 'true');
    const items = await menu.locator(':scope > *').evaluateAll((els) =>
      els.filter((e) => e.offsetParent !== null || e.getAttribute('role') === 'separator').map((e) => e.id || e.getAttribute('role') || e.className),
    );
    // F21-9: the run-only "Show Testmate in screen shares" item follows Review.
    await expect(page.locator('#m-share')).toBeVisible();
    expect(await menu.locator(':scope > *').evaluateAll((els) =>
      els.filter((e) => e.offsetParent !== null || e.getAttribute('role') === 'separator').map((e) => e.id || e.getAttribute('role') || e.className),
    )).toEqual(['m-retry', 'm-add', 'm-region', 'm-review', 'm-share', 'separator', 'm-stop']);
    expect(items.filter((i) => i !== 'm-share')).toEqual(['m-retry', 'm-add', 'm-region', 'm-review', 'separator', 'm-stop']);
    const names = await menu.getByRole('menuitem').evaluateAll((els) => els.map((e) => e.getAttribute('aria-label')));
    expect(names).toEqual(['Retry step: start a new attempt', 'Add step after this', 'Capture region once', 'Review so far, without ending the run', 'Stop run']);
    await expect(menu).not.toContainText(/Finish/);
    await expect(menu.locator('#m-close')).toHaveCount(0);
  });

  test('Quick run ⋯ menu has no Add step after this (＋ Step replaces it)', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-more');
    await expect(page.locator('#m-add')).toBeHidden();
    await expect(page.locator('#m-review')).toBeVisible();
  });

  test('Esc closes the ⋯ menu', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-more');
    await expect(page.locator('#bar-menu')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('#bar-menu')).toBeHidden();
    await expect(page.locator('#bar-main')).toBeVisible();
    await expect(page.locator('#btn-more')).toHaveAttribute('aria-expanded', 'false');
  });

  test('a click outside closes the ⋯ menu', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-more');
    await page.locator('#bar-title').click();
    await expect(page.locator('#bar-menu')).toBeHidden();
  });

  test('Stop run asks first: Keep testing does nothing', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-more');
    await page.click('#m-stop');
    await expect(page.locator('#bar-stop')).toBeVisible();
    await expect(page.locator('#bar-stop')).toContainText('Stop the run? Steps not done stay Not run.');
    await page.click('#stop-no');
    await expect(page.locator('#bar-stop')).toBeHidden();
    await expectOnly(page, 'bar');
    expect(await calls(page, 'run_stop')).toEqual([]);
  });

  test('Stop run → Stop run reaches Review with the rest Not run', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-more');
    await page.click('#m-stop');
    await page.click('#stop-yes');
    await expectOnly(page, 'review');
    expect((await calls(page, 'run_stop')).map((c) => c.args)).toEqual([{ fromFailAt: null }]);
    await expect(banner(page)).toContainText(/Incomplete/);
    // U2 / K-R3 UX 7: an ended run offers "← Home", never "Back to run".
    await expect(page.locator('#review-back')).toHaveText('← Home');
  });

  test('Review so far keeps the run active and offers a way back to the bar', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-more');
    await page.click('#m-review');
    await expectOnly(page, 'review');
    // U2 / K-R3 UX 7: while the run is active, review-back reads "← Back to run".
    const back = page.locator('#review-back');
    await expect(back).toHaveText('← Back to run');
    expect(await calls(page, 'run_stop')).toEqual([]);
    expect(await calls(page, 'run_finish')).toEqual([]);
    await back.click();
    await expectOnly(page, 'bar');
    await expect(page.locator('#bar')).toContainText(/Step 1\s*\/\s*5/);
  });

  test('Quick run: ＋ Step adds a step, moves to it and focuses the step text field', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    await page.click('#btn-add-step');
    const input = page.locator('#step-text-input');
    await expect(input).toBeVisible();
    await expect(input).toBeFocused();
    await expect(input).toHaveAttribute('placeholder', 'Step 2: what are you checking? (optional)');
    await expect(page.locator('#bar-title')).toHaveText(/Step 2/);
    expect((await calls(page, 'run_add_step')).length).toBe(1);
  });

  test('Quick run: Enter in the step text saves it with step_edit', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    const input = page.locator('#step-text-input');
    await input.fill('Open the Demo Store cart');
    await input.press('Enter');
    const edits = await calls(page, 'step_edit');
    expect(edits.pop().args.text).toBe('Open the Demo Store cart');
    await expect(input).toHaveValue('Open the Demo Store cart');
  });

  test('Quick run: Esc in the step text puts back the old text and saves nothing', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    const input = page.locator('#step-text-input');
    const old = await input.inputValue();
    await input.fill('Something else');
    await input.press('Escape');
    await expect(input).toHaveValue(old);
    expect(await calls(page, 'step_edit')).toEqual([]);
  });

  test('planned run shows the step text read-only', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await expect(page.locator('#step-text-input')).toBeHidden();
    await expect(page.locator('#bar-step')).toHaveText('Search for wireless headphones');
  });
});

// ---------- B. Review edit ----------

test.describe('B. edit in Review', () => {
  test('✎ edits the step name: Enter saves via step_edit, tag "Edited in review"', async ({ page }) => {
    await failedRun(page);
    const c = card(page, 2);
    await expect(c.locator('.edit-text')).toHaveAttribute('aria-label', 'Edit step 2 name');
    await c.locator('.edit-text').click();
    const field = c.locator('input[type=text], input:not([type])').first();
    await expect(field).toBeFocused();
    await field.fill('Open a product and add two to the cart');
    await field.press('Enter');
    await expect(c).toContainText('2. Open a product and add two to the cart');
    await expect(c).toContainText('Edited in review');
    expect((await calls(page, 'step_edit')).pop().args.text).toBe('Open a product and add two to the cart');
  });

  test('✎ an empty name is refused and Esc cancels', async ({ page }) => {
    await failedRun(page);
    const c = card(page, 2);
    await c.locator('.edit-text').click();
    const field = c.locator('input[type=text], input:not([type])').first();
    await field.fill('   ');
    await c.getByRole('button', { name: /^Save/ }).click();
    await expect(c.locator('.error, [role=alert]').first()).not.toBeEmpty();
    await expect(c).not.toContainText('Edited in review');
    await field.press('Escape');
    await expect(c).toContainText('2. Open a product and add it to the cart');
  });

  test('status dropdown lists 4 statuses; Not run is shown but cannot be chosen', async ({ page }) => {
    await failedRun(page);
    const c = await openStatus(page, 3);
    for (const s of ['Pass', 'Fail', 'Blocked', 'Skipped']) await expect(menuItem(c, s)).toBeEnabled();
    const notRun = menuItem(c, 'Not run');
    await expect(notRun).toBeVisible();
    await expect(notRun).toBeDisabled();
    expect((await calls(page, 'review_set_status')).length).toBe(0);
  });

  test('status dropdown is keyboard operable', async ({ page }) => {
    await failedRun(page);
    const btn = card(page, 3).locator('.status-menu');
    await btn.focus();
    await page.keyboard.press('Enter');
    await expect(btn).toHaveAttribute('aria-expanded', 'true');
    // Move to Pass with the arrow keys and choose it.
    for (let i = 0; i < 6; i++) {
      const name = await page.evaluate(() => {
        const a = document.activeElement;
        const id = a && a.getAttribute('aria-activedescendant');
        const o = id ? document.getElementById(id) : a;
        return o ? o.textContent : '';
      });
      if (/^\W*Pass/.test((name || '').trim())) break;
      await page.keyboard.press('ArrowDown');
    }
    await page.keyboard.press('Enter');
    // F13-2: Blocked → Pass asks why; the reason field has the focus.
    const why = card(page, 3).locator('.edit-status textarea');
    await expect(why).toBeFocused();
    await page.keyboard.type('Unblocked: sandbox is back');
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    const last = (await calls(page, 'review_set_status')).pop();
    expect(last.args).toMatchObject({ status: 'pass', reviewReason: 'Unblocked: sandbox is back' });
    await expect(btn).toBeFocused();
  });

  test('Esc closes the status dropdown without saving', async ({ page }) => {
    await failedRun(page);
    const btn = card(page, 3).locator('.status-menu');
    await btn.click();
    await page.keyboard.press('Escape');
    await expect(btn).toHaveAttribute('aria-expanded', 'false');
    expect(await calls(page, 'review_set_status')).toEqual([]);
  });

  // F13-2 (PO): Fail → Pass in Review needs a reason; with one the result recalculates.
  test('Fail → Pass needs a reason; with one the overall result recalculates', async ({ page }) => {
    await failedRun(page);
    const c = await openStatus(page, 1);
    await menuItem(c, 'Pass').click();
    expect(await calls(page, 'review_set_status')).toEqual([]);
    const why = c.locator('.edit-status textarea');
    await expect(why).toBeFocused();
    await c.getByRole('button', { name: 'Save as Pass' }).click();
    await expect(c.locator('.edit-status')).toContainText('Say why the result changed.');
    await expect(why).toHaveAttribute('aria-invalid', 'true');
    expect(await calls(page, 'review_set_status')).toEqual([]);
    await why.fill('Retested by hand');
    await c.getByRole('button', { name: 'Save as Pass' }).click();
    await expect(banner(page)).toContainText(/Blocked/);
    const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
    expect((await calls(page, 'review_set_status')).pop().args).toMatchObject({ status: 'pass', reviewReason: 'Retested by hand' });
    await expect(card(page, 1)).toContainText(/Changed in review: Fail → Pass, .* \(was: Search shows no results; reason: Retested by hand\)\./);
    // Steps 2–5 are still Blocked (by the failure), so the run is now Blocked.
    expect(v.overall).toBe('blocked');
    expect(v.steps[0].changes.pop()).toMatchObject({ from: 'fail', to: 'pass', source: 'review', was: 'Search shows no results.', reason: 'Retested by hand' });
  });

  test('Fail needs the actual result: empty shows the error inline, text saves', async ({ page }) => {
    await failedRun(page);
    const c = await openStatus(page, 2);
    await menuItem(c, 'Fail').click();
    const ta = c.locator('textarea');
    await expect(ta).toBeVisible();
    await ta.fill('');
    await c.getByRole('button', { name: /^Save/ }).click();
    await expect(c.locator('.error, [role=alert]').first()).toHaveText('Fail needs an actual result.');
    await ta.fill('Cart count shows 0.');
    await c.getByRole('button', { name: /^Save/ }).click();
    await expect(c.locator('textarea')).toBeHidden();
    expect((await calls(page, 'review_set_status')).pop().args).toMatchObject({ status: 'fail', actual: 'Cart count shows 0.' });
  });

  test('Fail again on a failed step opens the form filled with the current actual result', async ({ page }) => {
    await failedRun(page);
    const c = await openStatus(page, 1);
    await menuItem(c, 'Fail').click();
    await expect(c.locator('textarea')).toHaveValue('Search shows no results.');
    await c.getByRole('button', { name: /^Cancel$/ }).click();
    await expect(c.locator('textarea')).toBeHidden();
    expect(await calls(page, 'review_set_status')).toEqual([]);
  });

  test('Blocked needs a chosen reason ("Choose a reason…") and the actual result', async ({ page }) => {
    await failedRun(page);
    const c = await openStatus(page, 1);
    await menuItem(c, 'Blocked').click();
    const sel = c.locator('select');
    await expect(sel.locator('option').first()).toHaveText('Choose a reason…');
    await sel.selectOption({ index: 0 });
    await c.locator('textarea').fill('Search service is down.');
    await c.getByRole('button', { name: /^Save/ }).click();
    await expect(c.locator('.error, [role=alert]').first()).toHaveText('Blocked needs a reason category.');
    await sel.selectOption('thirdParty');
    await c.getByRole('button', { name: /^Save/ }).click();
    expect((await calls(page, 'review_set_status')).pop().args).toMatchObject({ status: 'blocked', category: 'thirdParty', actual: 'Search service is down.' });
    await expect(banner(page)).toContainText(/Blocked/);
  });

  test('Skipped needs a reason', async ({ page }) => {
    await failedRun(page);
    const c = await openStatus(page, 2);
    await menuItem(c, 'Skipped').click();
    await c.locator('textarea').fill('');
    await c.getByRole('button', { name: /^Save/ }).click();
    await expect(c.locator('.error, [role=alert]').first()).toHaveText('Skipped needs a reason.');
  });

  test('editing does not add an attempt', async ({ page }) => {
    await failedRun(page);
    const c = await openStatus(page, 1);
    await menuItem(c, 'Pass').click();
    const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
    expect(v.steps[0].attempts).toBe(1);
    await expect(c).not.toContainText(/Attempt 2/);
  });

  test('editing works from Review so far while the run is active', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-pass');
    await page.click('#btn-more');
    await page.click('#m-review');
    const c = await openStatus(page, 1);
    await menuItem(c, 'Skipped').click();
    await c.locator('textarea, input').last().fill('Covered elsewhere.');
    await c.getByRole('button', { name: /^Save/ }).click();
    expect((await calls(page, 'review_set_status')).pop().args).toMatchObject({ status: 'skipped', reason: 'Covered elsewhere.' });
  });

  test('after an export, an edit shows the note and "Export again"', async ({ page }) => {
    await failedRun(page);
    // Export behind the UI's back so this does not depend on a Done → Review path.
    await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('export_run', { confirmNotRun: true }));
    // A change that needs no extra reason (F13-2): Blocked → Skipped with its skip reason.
    const c = await openStatus(page, 2);
    await menuItem(c, 'Skipped').click();
    await c.locator('textarea, input').last().fill('Covered elsewhere.');
    await c.getByRole('button', { name: /^Save/ }).click();
    await expect(page.locator('#review')).toContainText('Changed since the last export. Export again to update the report.');
    await expect(page.locator('#export')).toHaveText(/Export again/);
    await exportAll(page);
    await expect(page.locator('#done')).toContainText('_v2');
  });
});

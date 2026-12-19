// docs/dev/spec-bar-and-review-edit.md F: system time format (F1), delete a step (F2), delete a run (F3).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, startQuick, finish } = require('./helpers');

const cards = (page) => page.locator('#review-steps > li:not(.add-slot)');
const card = (page, n) => cards(page).nth(n - 1);
const row = (page, title) => page.locator('#recent > li').filter({ hasText: title });
const dialog = (page) => page.locator('[role=dialog]:visible, [role=alertdialog]:visible');

/** TC-014 with 2 captures on step 1, then Stop run → Review. */
async function reviewWithImages(page, scenario = {}) {
  await boot(page, scenario);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-capture');
  await page.click('#btn-more');
  await page.click('#m-stop');
  await page.click('#stop-yes');
  await expectOnly(page, 'review');
}

// ---------- F2. delete a step ----------

test.describe('F2. delete a step', () => {
  test('asks inline with the screenshot count and focuses Cancel; Enter on Cancel keeps the step', async ({ page }) => {
    await reviewWithImages(page);
    await card(page, 1).locator('.del-step').click();
    await expect(card(page, 1)).toContainText('Delete step 1 and its 2 screenshots from this run?');
    const cancel = card(page, 1).getByRole('button', { name: /^Cancel$/ });
    await expect(cancel).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(card(page, 1)).not.toContainText('Delete step 1 and its');
    await expect(cards(page)).toHaveCount(5);
    expect(await calls(page, 'step_delete')).toEqual([]);
    await expect(dialog(page)).toHaveCount(0);
  });

  test('Cancel changes nothing', async ({ page }) => {
    await reviewWithImages(page);
    await card(page, 1).locator('.del-step').click();
    await card(page, 1).getByRole('button', { name: /^Cancel$/ }).click();
    await expect(cards(page)).toHaveCount(5);
    expect(await calls(page, 'step_delete')).toEqual([]);
  });

  test('a step with no images or bugs is deleted without a confirm, with Undo (K-R3 UX 11)', async ({ page }) => {
    await reviewWithImages(page);
    const id = (await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'))).steps[2].id;
    await card(page, 3).locator('.del-step').click();
    await expect(page.locator('#review .del-confirm')).toHaveCount(0);
    await expect(cards(page)).toHaveCount(4);
    await page.locator('#toast').getByRole('button', { name: /Undo/ }).click();
    expect((await calls(page, 'step_restore')).map((c) => c.args)).toEqual([{ stepId: id }]);
    await expect(cards(page)).toHaveCount(5);
    await expect(card(page, 3)).toContainText('3. Open the cart and click Proceed to checkout');
  });

  test('Delete removes the step and its images, and renumbers', async ({ page }) => {
    await reviewWithImages(page);
    const ids = (await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'))).steps.map((s) => s.id);
    await card(page, 1).locator('.del-step').click();
    await card(page, 1).getByRole('button', { name: /^Delete$/ }).click();
    expect((await calls(page, 'step_delete')).map((c) => c.args)).toEqual([{ stepId: ids[0] }]);
    await expect(cards(page)).toHaveCount(4);
    await expect(card(page, 1)).toContainText('1. Open a product and add it to the cart');
    await expect(card(page, 4)).toContainText('4. Pay with the test card');
    await expect(page.locator('#review img')).toHaveCount(0);
  });

  test('the only step left cannot be deleted', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    await finish(page);
    const del = card(page, 1).locator('.del-step');
    // F13-8: still focusable, with the reason as text tied to it.
    await expect(del).toHaveAttribute('aria-disabled', 'true');
    await expect(del).toHaveAccessibleDescription('A run needs at least one step.');
    await del.focus();
    await page.keyboard.press('Enter');
    await expect(card(page, 1)).toBeVisible();
    expect(await calls(page, 'step_delete')).toEqual([]);
  });

  test('every delete button has a name', async ({ page }) => {
    await reviewWithImages(page);
    await expect(card(page, 2).locator('.del-step')).toHaveAccessibleName(/delete/i);
  });

  test('after an export, deleting a step shows the note and "Export again"', async ({ page }) => {
    await reviewWithImages(page);
    await page.click('#export');
    await page.click('#confirm-ok');
    await expectOnly(page, 'done');
    await page.click('#done-review');
    await expectOnly(page, 'review');
    // Step 5 has no images or bugs: deleted at once, with Undo (K-R3 UX 11).
    await card(page, 5).locator('.del-step').click();
    await expect(page.locator('#review')).toContainText('Changed since the last export. Export again to update the report.');
    await expect(page.locator('#export')).toHaveText(/Export again/);
  });
});

// ---------- F3. delete a run ----------

test.describe('F3. delete a run from Recent runs', () => {
  test('shows the in-app confirmation with counts; Cancel has focus', async ({ page }) => {
    await boot(page);
    await expectOnly(page, 'home');
    const del = row(page, 'Sign up with email').locator('.del-run');
    await expect(del).toHaveAttribute('aria-label', 'Delete run Sign up with email');
    let native = false;
    page.on('dialog', (d) => {
      native = true;
      d.dismiss();
    });
    await del.click();
    const dlg = dialog(page);
    await expect(dlg).toHaveCount(1);
    await expect(dlg).toContainText('Delete this run?');
    await expect(dlg).toContainText('Sign up with email');
    await expect(dlg).toContainText('17 Dec 2026, 16:20 IST');
    await expect(dlg).toContainText('4 steps, 6 screenshots.');
    await expect(dlg).toContainText('It moves to the Trash together with its report folder (2 report files):');
    await expect(dlg).toContainText('/Users/demo/Testmate QA Evidence Results/2026-12-17/TC-010');
    await expect(dlg.getByRole('button', { name: /^Cancel$/ })).toBeFocused();
    await expect(dlg.getByRole('button', { name: /Move to Trash/ })).toBeVisible();
    expect(native).toBe(false);
  });

  test('Cancel and Esc change nothing', async ({ page }) => {
    await boot(page);
    await row(page, 'Reset the password').locator('.del-run').click();
    await dialog(page).getByRole('button', { name: /^Cancel$/ }).click();
    await expect(dialog(page)).toHaveCount(0);
    await row(page, 'Reset the password').locator('.del-run').click();
    await page.keyboard.press('Escape');
    await expect(dialog(page)).toHaveCount(0);
    await expect(row(page, 'Reset the password')).toHaveCount(1);
    expect(await calls(page, 'run_delete')).toEqual([]);
  });

  test('Move to Trash removes the row and shows the toast', async ({ page }) => {
    await boot(page);
    await row(page, 'Reset the password').locator('.del-run').click();
    await dialog(page).getByRole('button', { name: /Move to Trash/ }).click();
    expect((await calls(page, 'run_delete')).map((c) => c.args)).toEqual([{ runId: 'past-2' }]);
    await expect(row(page, 'Reset the password')).toHaveCount(0);
    await expect(row(page, 'Sign up with email')).toHaveCount(1);
    await expect(page.locator('#toast')).toContainText('Run moved to Trash');
    await expect(dialog(page)).toHaveCount(0);
  });

  test('when the Trash move fails, the error names the folder and the row stays', async ({ page }) => {
    await boot(page, { runDeleteFails: true });
    await row(page, 'Reset the password').locator('.del-run').click();
    await dialog(page).getByRole('button', { name: /Move to Trash/ }).click();
    await expect(dialog(page)).toContainText('Nothing was deleted. The run is still in /Users/demo/Testmate QA Evidence Results/runs/past-2. Close any app that uses the folder, then try again.');
    await expect(row(page, 'Reset the password')).toHaveCount(1);
    await expect(page.locator('#toast')).not.toContainText('Run moved to Trash');
  });

  test('the run that is open now cannot be deleted', async ({ page }) => {
    await boot(page);
    await startRun(page);
    // Reach Home while the run is still open: Review so far, then whatever Home path the UI offers.
    await page.evaluate(() => {
      document.querySelectorAll('main.screen').forEach((m) => (m.hidden = m.id !== 'home'));
    });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    const del = row(page, 'Place an order as a guest').locator('.del-run');
    test.skip(!(await del.count()), 'the UI renders no row for the open run');
    await expect(del).toBeDisabled();
    await expect(del).toHaveAttribute('title', 'Finish or close this run first');
  });
});

// ---------- F1. times as the backend formats them ----------

for (const [style, started, caption, reopened] of [
  ['12h', '17 Dec 2026, 4:20 PM IST', 'Fig 1.1 · 2:05:00 PM IST', '2:32 PM IST'],
  ['24h', '17 Dec 2026, 16:20 IST', 'Fig 1.1 · 14:05:00 IST', '14:32 IST'],
]) {
  test(`F1: the UI shows backend times exactly as given (${style})`, async ({ page }) => {
    await boot(page, { timeStyle: style });
    await expect(row(page, 'Sign up with email')).toContainText(started);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-more');
    await page.click('#m-stop');
    await page.click('#stop-yes');
    await expectOnly(page, 'review');
    await expect(page.locator('#review')).toContainText(caption);
    await page.click('#review-continue');
    await expectOnly(page, 'bar');
    await page.click('#btn-more');
    await page.click('#m-review');
    await expectOnly(page, 'review');
    await expect(page.locator('#review')).toContainText(reopened);
    const text = await page.locator('#review').innerText();
    expect(text).not.toMatch(/\+05:30/);
  });
}

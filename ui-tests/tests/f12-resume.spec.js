// F12 review fixes: crash-safe auto-save and Resume (PRD M7, docs/review/F12-autosave-resume.md).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly } = require('./helpers');

const NOTICE = 'Run restored after an unexpected close. 1 change could not be read and was skipped; everything else is back. Your unsaved note on step 2 is kept.';

async function resumeCrashed(page) {
  await boot(page, { crashedRun: true, crashedNotice: true });
  const row = page.locator('#recent > li').filter({ hasText: 'Place an order as a guest' });
  await row.getByRole('button', { name: 'Resume Place an order as a guest' }).click();
  await expectOnly(page, 'bar');
}

test.describe('F12-3 / P2-3: the restore notice stays until OK', () => {
  test('★ on the bar it survives a Pass and a capture; OK hides it and tells the backend', async ({ page }) => {
    test.setTimeout(30_000);
    await resumeCrashed(page);
    const n = page.locator('#run-notice');
    await expect(n).toBeVisible();
    await expect(page.locator('#run-notice-text')).toHaveText(NOTICE);
    await page.click('#btn-pass');
    await expect.poll(() => calls(page, 'run_set_status').then((c) => c.length)).toBe(1);
    // The Pass toast takes the status line; the notice comes back after it.
    await expect(page.locator('#toast')).toBeHidden({ timeout: 7000 });
    await expect(n).toBeVisible();
    await page.click('#btn-capture');
    await expect(page.locator('#toast')).toContainText('Saved Fig');
    await expect(n).toBeHidden(); // the toast takes the status line; the notice comes back after it
    // Finish and row 2 stay visible above it: the notice is in the status line under row 2.
    await expect(page.locator('#btn-finish')).toBeVisible();
    await expect(page.locator('#toast')).toBeHidden({ timeout: 7000 });
    await expect(n).toBeVisible();
    const box = await n.boundingBox();
    const fin = await page.locator('#btn-finish').boundingBox();
    const r2 = await page.locator('#bar-main').boundingBox();
    expect(box.y).toBeGreaterThanOrEqual(fin.y + fin.height);
    expect(box.y).toBeGreaterThanOrEqual(r2.y + r2.height);
    await page.locator('#run-notice-ok').click();
    await expect(n).toBeHidden();
    expect((await calls(page, 'run_notice_dismiss')).map((c) => c.args)).toEqual([{ runId: 'past-0' }]);
    await page.click('#btn-pass');
    await expect(n).toBeHidden();
  });

  test('★ F12-6: the kept draft is named and its step shows a Draft tag', async ({ page }) => {
    await resumeCrashed(page);
    await expect(page.locator('#bar-draft')).toBeHidden(); // step 3 has no draft
    await page.click('#btn-prev');
    await expect(page.locator('#bar-title')).toHaveText('Step 2/5');
    await expect(page.locator('#bar-draft')).toBeVisible();
    await expect(page.locator('#bar-draft')).toHaveText('Draft');
  });

  test('★ in Review the note stays after an edit, with OK', async ({ page }) => {
    await resumeCrashed(page);
    await page.click('#btn-finish');
    await page.getByRole('button', { name: 'Finish anyway' }).click();
    await expectOnly(page, 'review');
    const note = page.locator('#review-notice');
    await expect(note).toBeVisible();
    await expect(page.locator('#review-notice-text')).toHaveText(NOTICE);
    await page.getByRole('button', { name: 'Edit step 1 name' }).click();
    await page.getByLabel('Step 1 name').fill('Search for wired headphones');
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect.poll(() => calls(page, 'step_edit').then((c) => c.length)).toBe(1);
    await expect(note).toBeVisible();
    await page.locator('#review-notice-ok').click();
    await expect(note).toBeHidden();
    await expect(page.locator('#run-notice')).toBeHidden();
  });

  test('★ P2-5: in forced colours the notice and the toast have a border', async ({ page }) => {
    await page.emulateMedia({ forcedColors: 'active' });
    await resumeCrashed(page);
    const width = (sel) => page.locator(sel).evaluate((e) => getComputedStyle(e).borderTopWidth);
    expect(await width('#run-notice')).toBe('1px');
    await page.click('#btn-capture');
    await expect(page.locator('#toast')).toBeVisible();
    expect(await width('#toast')).toBe('1px');
  });
});

test.describe('F12-7 / F12-1: Home rows', () => {
  test('★ an unfinished row shows its step, screenshots and last save', async ({ page }) => {
    await boot(page, { crashedRun: true });
    const row = page.locator('#recent > li').filter({ hasText: 'Place an order as a guest' });
    await expect(row).toContainText(/In progress · Step 3 of 5 · 2 screenshots · last saved 08:47 IST/);
  });

  test('★ a run with a damaged save file is listed with Show folder, never hidden', async ({ page }) => {
    await boot(page, { damagedRun: true });
    const row = page.locator('#recent > li').filter({ hasText: 'damaged' });
    await expect(row).toContainText('Unreadable run');
    await expect(row).toContainText('Can’t open — damaged · 3 screenshots');
    await expect(row.getByRole('button', { name: /^(Resume|Review)/ })).toHaveCount(0);
    await row.getByRole('button', { name: /Show the folder of the unreadable run/ }).click();
    await expect.poll(async () => (await calls(page, 'run_show_folder')).map((c) => c.args)).toEqual([{ runId: 'dmg-1' }]);
    await expect(row.getByRole('button', { name: 'Delete run unreadable run' })).toBeEnabled();
  });
});

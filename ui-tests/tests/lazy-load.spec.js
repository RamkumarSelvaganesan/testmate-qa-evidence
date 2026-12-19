// Dialogs whose module loads on first use (bugs.js, verify.js, extension.js) on a slow first load.
// Each module request is held back with page.route, so the click happens while it loads.
// Rule (ui/dom.js openLazy): one pending open at a time, the latest click wins; Esc, a new screen
// or a gone opener drops it; the opener is aria-busy and the cursor waits after 150 ms.
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, finish, failStep, exportAll } = require('./helpers');

const JIRA = { jira: true };
const DELAY = 1500;

/** Holds back requests for `file` by `ms`; `failFirst` aborts the first one (a failed import). */
async function slow(page, file, ms = DELAY, failFirst = false) {
  let n = 0;
  await page.route(`**/${file}`, async (route) => {
    n += 1;
    if (failFirst && n === 1) { await route.abort(); return; }
    await new Promise((r) => setTimeout(r, ms));
    await route.continue();
  });
}

/** TC-014: capture, Fail step 1, Finish → Review (Jira on). */
async function failedReview(page) {
  await boot(page, JIRA);
  await startRun(page);
  await page.click('#btn-capture');
  await failStep(page, 'The cart stays empty.');
  await expectOnly(page, 'bar');
  await finish(page);
}
const card1 = (page) => page.locator('#review-steps > li.stepcard').first();
const logBug = (page) => card1(page).getByRole('button', { name: 'Log bug in Jira' });
const linkBug = (page) => card1(page).getByRole('button', { name: 'Link existing bug' });
const settle = (page) => page.waitForTimeout(DELAY + 700);

test.describe('Slow first load of a dialog module', () => {
  test('Log bug, then "← Home" while bugs.js loads: no dialog over Home', async ({ page }) => {
    await slow(page, 'bugs.js');
    await failedReview(page);
    await logBug(page).click();
    await page.click('#review-back');
    await expectOnly(page, 'home');
    await settle(page);
    await expect(page.locator('#bug-modal')).toBeHidden();
    expect(await calls(page, 'jira_bug_prepare')).toHaveLength(0);
  });

  test('Verify, then Settings while verify.js loads: no dialog over Settings', async ({ page }) => {
    await slow(page, 'verify.js');
    await boot(page, { verify: 'ok' });
    await expectOnly(page, 'home');
    await page.click('#verify-folder');
    await page.click('#open-settings');
    await expect(page.locator('#settings')).toBeVisible();
    await settle(page);
    await expect(page.locator('#verify-modal')).toBeHidden();
    expect(await calls(page, 'verify_run')).toHaveLength(0);
  });

  test('Install browser extension, then Back while extension.js loads: no guide over Home', async ({ page }) => {
    await slow(page, 'extension.js');
    await boot(page);
    await page.click('#open-settings');
    await page.click('#tab-api');
    await page.click('#ext-install');
    await page.click('#settings-back');
    await expectOnly(page, 'home');
    await settle(page);
    await expect(page.locator('#ext-modal')).toBeHidden();
    expect(await calls(page, 'extension_install')).toHaveLength(0);
  });

  test('Esc while extension.js loads cancels the guide and stays on Settings (the guide would have taken it)', async ({ page }) => {
    await slow(page, 'extension.js');
    await boot(page);
    await page.click('#open-settings');
    await page.click('#tab-api');
    await page.click('#ext-install');
    await page.keyboard.press('Escape');
    await settle(page);
    await expect(page.locator('#ext-modal')).toBeHidden();
    await expect(page.locator('#settings')).toBeVisible();
    expect(await calls(page, 'extension_install')).toHaveLength(0);
  });

  test('Esc while bugs.js loads cancels Log bug', async ({ page }) => {
    await slow(page, 'bugs.js');
    await failedReview(page);
    await logBug(page).click();
    await page.keyboard.press('Escape');
    await settle(page);
    await expect(page.locator('#bug-modal')).toBeHidden();
    await expectOnly(page, 'review');
  });

  test('Log bug, then Link existing bug while bugs.js loads: only the latest dialog opens', async ({ page }) => {
    await slow(page, 'bugs.js');
    await failedReview(page);
    await logBug(page).click();
    await linkBug(page).click();
    await expect(page.locator('#link-modal')).toBeVisible({ timeout: DELAY + 2000 });
    await page.waitForTimeout(500);
    await expect(page.locator('#bug-modal')).toBeHidden();
  });

  test('double-click on "Verify files" while verify.js loads runs one verify', async ({ page }) => {
    await slow(page, 'verify.js');
    await boot(page, { verify: 'ok' });
    await expectOnly(page, 'home');
    await page.locator('#recent > li').filter({ hasText: 'Sign up with email' }).getByRole('button', { name: /Verify files/ }).dblclick();
    await expect(page.locator('#verify-modal')).toBeVisible({ timeout: DELAY + 2000 });
    await page.waitForTimeout(500);
    expect(await calls(page, 'verify_run')).toHaveLength(1);
  });

  test('busy cue while loading: the opener is aria-busy and the cursor waits; both end when the dialog opens', async ({ page }) => {
    await slow(page, 'bugs.js');
    await failedReview(page);
    await logBug(page).click();
    await expect(logBug(page)).toHaveAttribute('aria-busy', 'true');
    await expect(page.locator('html')).toHaveClass(/loading-wait/);
    expect(await page.evaluate(() => getComputedStyle(document.body).cursor)).toBe('wait');
    await expect(page.locator('#bug-modal')).toBeVisible({ timeout: DELAY + 2000 });
    await expect(page.locator('html')).not.toHaveClass(/loading-wait/);
    await page.click('#bug-cancel');
    await expect(logBug(page)).not.toHaveAttribute('aria-busy', /.*/);
  });

  test('a failed module load is not kept: the next click tries again and opens the dialog', async ({ page }) => {
    await slow(page, 'bugs.js', 0, true);
    await failedReview(page);
    await logBug(page).click();
    await page.waitForTimeout(500);
    await expect(page.locator('#bug-modal')).toBeHidden();
    await logBug(page).click();
    await expect(page.locator('#bug-modal')).toBeVisible();
  });
});

test('a refused untick (last report file) keeps the "I checked" tick', async ({ page }) => {
  await boot(page, JIRA);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await finish(page);
  await exportAll(page);
  await page.getByRole('button', { name: /^(Upload to Jira|Export and upload)$/ }).locator('visible=true').click();
  const dlg = page.getByRole('dialog').filter({ has: page.getByRole('checkbox', { name: /I checked for personal data/ }) });
  await expect(dlg).toBeVisible();
  const tick = dlg.getByRole('checkbox', { name: /I checked for personal data/ });
  await tick.check();
  await dlg.getByRole('checkbox', { name: /\.docx/ }).first().click(); // leaving one report out is allowed
  await expect(tick).toBeChecked();
  await dlg.getByRole('checkbox', { name: /\.pdf/ }).first().click(); // the last one: refused
  await expect(dlg).toContainText('Keep the Word or PDF report.');
  await expect(dlg.getByRole('checkbox', { name: /\.pdf/ }).first()).toBeChecked();
  await expect(tick).toBeChecked();
  await expect(dlg.getByRole('button', { name: /^Upload$/ })).toBeEnabled();
});

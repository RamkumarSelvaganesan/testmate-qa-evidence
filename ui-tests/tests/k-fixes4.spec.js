// UI fix batch 4 (final QA).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, finish, exportAll } = require('./helpers');

const cursor = (page) => page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke('run_view'))?.cursor);

test.describe('1. Link existing bug from the Fail panel follows "after Pass or Fail"', () => {
  async function linkFromPanel(page, advanceOnPass) {
    await boot(page, { jira: true, settings: { advanceOnPass } });
    await startRun(page);
    await page.click('#btn-fail');
    await page.locator('#panel textarea').fill('Cart stays empty');
    await page.locator('#panel-linkbug').click();
    await expect(page.locator('#link-modal')).toBeVisible();
    await page.locator('#link-q').fill('qa-120');
    await page.locator('#link-go').click();
    await expect(page.locator('#link-modal')).toBeHidden();
    await expectOnly(page, 'bar');
  }

  test('on: Link moves to the next step, like Save and Log bug', async ({ page }) => {
    await linkFromPanel(page, true);
    await expect.poll(() => cursor(page)).toBe(1);
  });

  test('off: Link stays on the step', async ({ page }) => {
    await linkFromPanel(page, false);
    expect(await cursor(page)).toBe(0);
  });
});

test.describe('2. an upload that fails never shows a file as sent', () => {
  async function failingUpload(page, jiraError) {
    await boot(page, { jira: true, jiraError });
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await exportAll(page);
    await page.getByRole('button', { name: /^(Upload to Jira|Export and upload)$/ }).locator('visible=true').click();
    const dlg = page.getByRole('dialog').filter({ has: page.getByRole('checkbox', { name: /I checked for personal data/ }) });
    await expect(dlg).toBeVisible();
    await dlg.getByRole('checkbox', { name: /I checked for personal data/ }).check();
    await dlg.getByRole('button', { name: /^Upload$/ }).click();
    await expect(page.locator('#jira-progress-title')).toHaveText('Not uploaded');
  }

  test('offline: no row reads "✓ Sent"', async ({ page }) => {
    await failingUpload(page, 'offline');
    await expect(page.locator('#jira-progress-modal')).not.toContainText('✓ Sent');
  });

  test('file too large: the refused file is not marked sent', async ({ page }) => {
    await failingUpload(page, 413);
    await expect(page.locator('#jira-progress-modal')).not.toContainText('✓ Sent');
  });
});

test.describe('3. Resume a run left open by a crash', () => {
  test('Home shows it In progress; Resume opens the bar on the step where it stopped', async ({ page }) => {
    await boot(page, { crashedRun: true });
    const row = page.locator('#recent > li').filter({ hasText: 'Place an order as a guest' });
    await expect(row).toContainText('In progress');
    await row.getByRole('button', { name: 'Resume Place an order as a guest' }).click();
    await expectOnly(page, 'bar');
    expect((await calls(page, 'run_resume')).map((c) => c.args)).toEqual([{ runId: 'past-0' }]);
    await expect(page.locator('#bar')).toContainText('Open the cart and click Proceed to checkout');
    await page.click('#btn-capture');
    await expect.poll(() => calls(page, 'run_capture').then((c) => c.length)).toBe(1);
  });

  test('the left run can be discarded from Home (Delete run)', async ({ page }) => {
    await boot(page, { crashedRun: true });
    const row = page.locator('#recent > li').filter({ hasText: 'Place an order as a guest' });
    await row.getByRole('button', { name: 'Delete run Place an order as a guest' }).click();
    const confirm = page.getByRole('button', { name: /^(Delete|Move to Trash)$/ }).last();
    if (await confirm.isVisible().catch(() => false)) await confirm.click();
    await expect.poll(async () => (await calls(page, 'run_delete')).map((c) => c.args)).toEqual([{ runId: 'past-0' }]);
    await expect(page.locator('#recent')).not.toContainText('Place an order as a guest');
  });
});

test.describe('5-1. a bug from the Blocked panel never moves on (Blocked stays)', () => {
  for (const which of ['logbug', 'linkbug']) {
    test(`${which === 'logbug' ? 'Log bug' : 'Link bug'} on Blocked, setting on: stays on the step`, async ({ page }) => {
      await boot(page, { jira: true, settings: { advanceOnPass: true } });
      await startRun(page);
      await page.click('#btn-blocked');
      await page.locator('#panel-cat').selectOption('environment');
      await page.locator('#panel textarea').fill('Staging is down');
      await page.locator(`#panel-${which}`).click();
      const modal = page.locator(which === 'logbug' ? '#bug-modal' : '#link-modal');
      await expect(modal).toBeVisible();
      await page.keyboard.press('Escape');
      await expectOnly(page, 'bar');
      expect((await calls(page, 'run_set_status')).pop().args.status).toBe('blocked');
      expect(await cursor(page)).toBe(0);
      expect(await calls(page, 'run_go')).toEqual([]);
    });
  }
});

test('5-2. Settings → API evidence says personal data is masked too', async ({ page }) => {
  await boot(page);
  await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'API evidence' }).click();
  await expect(page.locator('#settings')).toContainText('Passwords, tokens, cookies and personal data (emails, phone and card numbers, IDs, addresses) are masked before anything leaves the browser.');
});

test('5-3. report names carry {result} as the backend writes it ("_Failed")', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-fail');
  await page.locator('#panel textarea').fill('Cart stays empty');
  await page.click('#panel-save');
  await finish(page);
  await exportAll(page);
  await expect(page.locator('#done-report')).toContainText('_Failed');
  await expect(page.locator('#done-report')).not.toContainText('_failed');
});

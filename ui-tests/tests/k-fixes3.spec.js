// UI fix batch 3 (QA rerun), plus checks that three batch-1 fixes hold.
const { test, expect } = require('@playwright/test');
const { boot, calls, startRun, failStep, finish } = require('./helpers');

const JIRA = { jira: true };
const card = (page, n) => page.locator('#review-steps > li.stepcard').nth(n - 1);

test.describe('1. Log bug draft keeps choices', () => {
  test('Priority and a left-out image come back; the "I checked" tick does not', async ({ page }) => {
    await boot(page, { ...JIRA, settings: { advanceOnPass: false } });
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    await failStep(page, 'Cart stays empty');
    await finish(page);
    const open = async () => {
      await card(page, 1).getByRole('button', { name: /^Log bug in Jira/ }).click();
      await expect(page.locator('#bug-form')).toBeVisible();
    };
    await open();
    await page.locator('#bugf-priority').selectOption({ label: 'High' });
    await page.getByRole('checkbox', { name: 'Include Fig 1.1' }).uncheck();
    await page.getByRole('checkbox', { name: /I checked these/ }).check();
    await page.locator('#bug-cancel').click();
    await open();
    await expect(page.locator('#bugf-priority')).toHaveValue('2');
    await expect(page.getByRole('checkbox', { name: 'Include Fig 1.1' })).not.toBeChecked();
    await expect(page.getByRole('checkbox', { name: 'Include Fig 1.2' })).toBeChecked();
    await expect(page.getByRole('checkbox', { name: /I checked these/ })).not.toBeChecked();
    await expect(page.locator('#bug-sending')).toContainText('Sending 1 of');
  });
});

test.describe('2. focus after an image comes back in Review', () => {
  async function removeFig12(page) {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await page.getByRole('button', { name: 'Remove Fig 1.2' }).click();
  }

  test('Undo in the toast puts focus on the restored image\'s Remove', async ({ page }) => {
    await removeFig12(page);
    await page.locator('#toast').getByRole('button', { name: /Undo/ }).click();
    await expect(page.getByRole('button', { name: 'Remove Fig 1.2' })).toBeFocused();
  });

  test('Restore in Removed puts focus on the restored image\'s Remove', async ({ page }) => {
    await removeFig12(page);
    await page.getByRole('button', { name: 'Restore Step 1 image · 14:05:01 IST', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Remove Fig 1.2' })).toBeFocused();
  });

  test('6b. after Remove, focus stays in the card (F13-4) and the removal is announced', async ({ page }) => {
    await removeFig12(page);
    await expect(page.getByRole('button', { name: 'Remove Fig 1.1', exact: true })).toBeFocused();
    await expect(page.locator('#review-live')).toHaveText('Fig 1.2 removed. Undo with Restore in Removed.');
  });
});

test('3. the setting reads "after Pass or Fail" and says what Blocked and Skip do', async ({ page }) => {
  await boot(page);
  await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'Capture' }).click();
  const box = page.getByRole('checkbox', { name: 'Move to the next step after Pass or Fail' });
  await expect(box).toBeVisible();
  await expect(box).toHaveAccessibleDescription('Blocked stays on the step. Skip always moves on.');
});

test('4. "Log another?" shows only its own Cancel', async ({ page }) => {
  await boot(page, { ...JIRA, stepBugs: { 1: [{ key: 'QA-99', summary: 'x', status: 'Open', created: false, at: '', queued: false }] } });
  await startRun(page);
  await page.click('#btn-capture');
  await failStep(page, 'Cart stays empty');
  await finish(page);
  await card(page, 1).getByRole('button', { name: /^Log bug in Jira/ }).click();
  const dlg = page.locator('#bug-modal [role=dialog]');
  await expect(dlg).toContainText('This step already has QA-99. Log another?');
  await expect(dlg.getByRole('button', { name: 'Cancel' })).toHaveCount(1);
  await dlg.locator('#bug-again-yes').click();
  await expect(page.locator('#bug-cancel')).toBeVisible();
});

test('5. the protection hint is one sentence pair, said once', async ({ page }) => {
  await boot(page);
  await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'Capture' }).click();
  await expect(page.locator('#protect-help')).toHaveText('On by default: Testmate stays on your screen but is left out of your screenshots and screen shares. Turn it off to demo or share Testmate.');
});

test('6a. double-clicking "Check against Jira" sends one call', async ({ page }) => {
  await boot(page, { ...JIRA, verify: 'ok' });
  await page.getByRole('button', { name: 'Verify files of Sign up with email' }).click();
  await page.getByRole('button', { name: 'Check against Jira' }).dblclick();
  await page.waitForTimeout(300);
  expect((await calls(page, 'verify_against_jira')).length).toBe(1);
});

test.describe('6c. the busy note clears', () => {
  async function busyReview(page) {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    await page.evaluate(() => { window.__MOCK__.busy = true; }); // an upload starts
    await page.click('#btn-more');
    await page.click('#m-review');
    await expect(page.locator('#review-msg')).toHaveText("This run is uploading. Try again when it's done.");
  }

  test('when the upload finishes', async ({ page }) => {
    await busyReview(page);
    await page.evaluate(() => { window.__MOCK__.busy = false; });
    await expect(page.locator('#review-msg')).toHaveText('', { timeout: 5000 });
  });

  test('F13-7: while busy the edit controls are off and point to the note; they come back after', async ({ page }) => {
    await busyReview(page);
    const rm = page.getByRole('button', { name: 'Remove Fig 1.1' });
    await expect(rm).toBeDisabled();
    await expect(rm).toHaveAccessibleDescription("This run is uploading. Try again when it's done.");
    await page.evaluate(() => { window.__MOCK__.busy = false; });
    await expect(page.locator('#review-msg')).toHaveText('', { timeout: 5000 });
    await expect(rm).toBeEnabled();
  });
});

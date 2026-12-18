// AC-M14.1, AC-M14.2, AC-M14.3: pre-check screen and first launch.
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly } = require('./helpers');

test('first launch shows the pre-check; Continue clears it and opens Home', async ({ page }) => {
  await boot(page, { firstLaunch: true });
  await expectOnly(page, 'precheck');
  const cont = page.locator('#continue');
  await expect(cont).toBeEnabled();
  await cont.click();
  await expectOnly(page, 'home');
  expect((await calls(page, 'precheck_passed')).length).toBe(1);
});

test('a later launch opens Home directly', async ({ page }) => {
  await boot(page, { firstLaunch: false });
  await expectOnly(page, 'home');
});

test('ready: banner says ready and Continue is enabled', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheck: 'ready' });
  await expect(page.locator('#precheck')).toContainText(/all set/i);
  await expect(page.locator('#continue')).toBeEnabled();
});

test('blocking: a Required item opens the pre-check even after first launch and blocks Continue', async ({ page }) => {
  await boot(page, { firstLaunch: false, precheck: 'blocking', fixResolves: false });
  await expectOnly(page, 'precheck');
  await expect(page.locator('#precheck')).toContainText('Screen Recording permission');
  await expect(page.locator('#continue')).toBeDisabled();
});

test('features off: still ready, banner names the feature that is off', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheck: 'featuresOff' });
  await expect(page.locator('#precheck')).toContainText(/API evidence/);
  await expect(page.locator('#continue')).toBeEnabled();
});

test('Fix calls precheck_fix with the check id, shows the message and re-checks', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheck: 'blocking', fixResolves: true });
  await expect(page.locator('#continue')).toBeDisabled();
  await page.locator('#precheck').getByRole('button', { name: /Open Settings/ }).click();
  const fix = await calls(page, 'precheck_fix');
  expect(fix).toEqual([{ cmd: 'precheck_fix', args: { id: 'screenRecordingPermission' } }]);
  await expect(page.locator('#precheck')).toContainText('Opened the settings for: Screen Recording permission.');
  await expect(page.locator('#continue')).toBeEnabled();
  expect((await calls(page, 'precheck_run')).length).toBeGreaterThanOrEqual(2);
});

test('Home → Run the pre-check opens the pre-check screen', async ({ page }) => {
  await boot(page);
  await expectOnly(page, 'home');
  await page.click('#run-precheck');
  await expectOnly(page, 'precheck');
});

test('Screen Recording: after Open Settings the row asks for a restart', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheck: 'blocking' });
  await page.locator('#precheck').getByRole('button', { name: /Open Settings/ }).click();
  const restart = page.locator('#precheck').getByRole('button', { name: /Restart Testmate QA Evidence/ });
  await expect(restart).toBeVisible();
  await expect(restart).toHaveText('Restart Testmate QA Evidence');
  await expect(page.locator('#precheck')).toContainText('Turned it on? Restart Testmate QA Evidence to apply it.');
  await expect(page.locator('#continue')).toBeDisabled();
  await restart.click();
  expect((await calls(page, 'precheck_fix')).map((c) => c.args.id)).toEqual(['screenRecordingPermission', 'screenRecordingPermission']);
});

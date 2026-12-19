// M1 (import view), M2 (quick run), M5.5 (toast), M6 (statuses), Stop run.
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, openCases, startRun, startQuick, barAction, finish, failStep, leaveUnmarked } = require('./helpers');

const barError = (page) => page.locator('#bar .error');
const panelError = (page) => page.locator('#panel .error');

test('Open test cases → Setup lists the case with its step count', async ({ page }) => {
  await boot(page);
  await openCases(page);
  const setup = page.locator('#setup');
  await expect(setup).toContainText('TC-014');
  await expect(setup).toContainText('Place an order as a guest');
  await expect(setup).toContainText(/5 steps/);
  await expect(page.locator('#bad-rows')).toBeHidden();
});

test('bad rows show in the bad-rows box with row number and reason; good cases load (AC-M01.N1)', async ({ page }) => {
  await boot(page, { importView: 'badRows' });
  await openCases(page);
  for (const id of ['TC-021', 'TC-022', 'TC-023']) await expect(page.locator('#setup')).toContainText(id);
  const box = page.locator('#bad-rows');
  await expect(box).toBeVisible();
  await expect(box).toContainText(/Row 4\b.*no step text/);
  await expect(box).toContainText(/Row 7\b.*duplicate case ID TC-021/);
});

test('cancelling the file dialog stays on Home', async ({ page }) => {
  await boot(page, { importView: 'cancel' });
  await page.click('#open-cases');
  await expectOnly(page, 'home');
});

test('a file with one case picks it (F05-4), then Start opens the bar at Step 1/5', async ({ page }) => {
  await boot(page);
  await openCases(page);
  await expect(page.locator('#case-list input[type=radio]')).toBeChecked();
  await expect(page.locator('#start-run')).toBeEnabled();
  await page.locator('#setup').getByText('TC-014', { exact: true }).click();
  await page.click('#start-run');
  await expectOnly(page, 'bar');
  await expect(page.locator('#bar')).toContainText(/Step 1\s*(\/|of)\s*5/);
  await expect(page.locator('#bar')).toContainText('Search for wireless headphones');
  const start = (await calls(page, 'run_start'))[0].args;
  expect(start.caseId).toBe('TC-014');
  expect(start.tester).toBe('demo.tester');
});

test('Pass marks the step and advances to Step 2/5', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-pass');
  const set = await calls(page, 'run_set_status');
  expect(set[0].args.status).toBe('pass');
  await expect(page.locator('#bar')).toContainText(/Step 2\s*(\/|of)\s*5/);
});

test('Capture shows the toast "Saved Fig 1.1"', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await expect(page.locator('#toast')).toBeVisible();
  await expect(page.locator('#toast')).toContainText('Saved Fig 1.1');
});

test('low disk: the capture warning is shown to the tester', async ({ page }) => {
  // F08-7: the warning is part of the Saved toast (it used to hide under it).
  await boot(page, { captureWarning: 'Low disk space: 80 MB free. Free some space soon.' });
  await startRun(page);
  await page.click('#btn-capture');
  await expect(page.locator('#toast .toast-text')).toHaveText('Saved Fig 1.1 · Disk low: 80 MB free');
  await expect(page.locator('#toast')).toContainText('Low disk space: 80 MB free. Free some space soon.');
});

test('disk full: capture is refused with the backend message', async ({ page }) => {
  // F08-6: the capture error banner, kept until the next action, with Retry.
  await boot(page, { diskFull: true });
  await startRun(page);
  await page.click('#btn-capture');
  await expect(page.locator('#bar-perm-text')).toHaveText('Disk almost full: free space to keep capturing; nothing was lost.');
  await expect(page.locator('#capture-retry')).toBeVisible();
  await expect(page.locator('#toast')).toBeHidden();
});

test('Fail: Save with an empty actual shows the backend error and keeps the panel open', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-fail');
  await expectOnly(page, 'panel');
  await page.click('#panel-save');
  await expect(panelError(page)).toHaveText('Fail needs an actual result.');
  await expectOnly(page, 'panel');
});

test('Fail: Save with text returns to the bar with the step failed', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await failStep(page, 'Search shows no results.');
  await expectOnly(page, 'bar');
  const set = (await calls(page, 'run_set_status')).pop().args;
  expect(set).toMatchObject({ status: 'fail', actual: 'Search shows no results.' });
  const modes = (await calls(page, 'window_mode')).map((c) => c.args.mode);
  expect(modes.slice(-2)).toEqual(['panel', 'bar']);
});

test('Blocked needs a category: the error shows (no round trip) until one is chosen (F10-7)', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-blocked');
  await expectOnly(page, 'panel');
  const cat = page.locator('#panel select');
  await expect(cat).toBeVisible();
  // Force the empty-category case through the backend rule.
  await cat.evaluate((s) => {
    s.insertAdjacentHTML('afterbegin', '<option value="">—</option>');
    s.value = '';
  });
  await page.locator('#panel textarea').fill('Payment sandbox is down.');
  const before = (await calls(page, 'run_set_status')).length;
  await page.click('#panel-save');
  await expect(panelError(page)).toHaveText('Choose why the step is blocked.');
  await expect(cat).toBeFocused();
  await expect(cat).toHaveAttribute('aria-invalid', 'true');
  expect((await calls(page, 'run_set_status')).length).toBe(before);
  await expectOnly(page, 'panel');
  await cat.selectOption('environment');
  await page.click('#panel-save');
  await expectOnly(page, 'bar');
  const set = (await calls(page, 'run_set_status')).pop().args;
  expect(set).toMatchObject({ status: 'blocked', category: 'environment', actual: 'Payment sandbox is down.' });
});

test('Blocked offers the 5 Glossary categories', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-blocked');
  const values = await page.locator('#panel select option').evaluateAll((o) => o.map((x) => x.value).filter(Boolean));
  expect(values.sort()).toEqual(['environment', 'otpCaptcha', 'other', 'testData', 'thirdParty'].sort());
});

test('Skip needs a reason', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-skip');
  await expectOnly(page, 'panel');
  await page.click('#panel-save');
  await expect(panelError(page)).toHaveText('Skipped needs a reason.');
  await page.locator('#panel textarea').fill('Covered by TC-015.');
  await page.click('#panel-save');
  await expectOnly(page, 'bar');
  const set = (await calls(page, 'run_set_status')).pop().args;
  expect(set).toMatchObject({ status: 'skipped', reason: 'Covered by TC-015.' });
});

test('Fail → Save and stop run → Review shows Failed and the rest Blocked', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await failStep(page, 'Search shows no results.', true);
  await expectOnly(page, 'review');
  expect((await calls(page, 'run_stop')).pop().args).toEqual({ fromFailAt: 1 });
  await expect(page.locator('#review')).toContainText(/Failed/);
  await expect(page.locator('#review')).toContainText('Blocked by failure at step 1');
});

test('Quick run: Finish disabled until a capture, then enabled (AC-M02.N1, AC-M02.2)', async ({ page }) => {
  await boot(page);
  await startQuick(page);
  expect((await calls(page, 'run_start'))[0].args.caseId).toBeNull();
  let fin = await barAction(page, 'btn-finish');
  await expect(fin).toBeDisabled();
  const close = page.locator('#m-close');
  if (await close.isVisible()) await close.click();
  await page.click('#btn-capture');
  await expect(page.locator('#toast')).toContainText('Saved Fig 1.1');
  await expect(page.locator('#bar')).toContainText('Step 1');
  fin = await barAction(page, 'btn-finish');
  await expect(fin).toBeEnabled();
  await fin.click();
  await leaveUnmarked(page);
  await expectOnly(page, 'review');
});

test('Previous and Next move the cursor', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await expect(page.locator('#btn-prev')).toBeDisabled();
  await page.click('#btn-next');
  await expect(page.locator('#bar')).toContainText(/Step 2\s*(\/|of)\s*5/);
  await page.click('#btn-prev');
  await expect(page.locator('#bar')).toContainText(/Step 1\s*(\/|of)\s*5/);
});

test('Finish before the last step reaches Review as Incomplete', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await finish(page);
  await expect(page.locator('#review')).toContainText(/Incomplete/);
});

test('run_view returning null (run dropped by the backend) goes to Home', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('go_home'));
  await expectOnly(page, 'home');
});

test('bar buttons are disabled while a call is pending', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.evaluate(() => {
    const real = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = (c, a) =>
      c === 'run_capture' ? new Promise((r) => setTimeout(() => r(real(c, a)), 800)) : real(c, a);
  });
  await page.click('#btn-capture');
  await expect(page.locator('#btn-capture')).toBeDisabled();
  await expect(page.locator('#toast')).toContainText('Saved Fig 1.1');
  await expect(page.locator('#btn-capture')).toBeEnabled();
});

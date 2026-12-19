// Review (SCR-04), Export (AC-M08.N1), Done (SCR-06, Retest).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, finish, failStep, exportAll } = require('./helpers');

/** Pass every step of TC-014 with one capture each, then go to Review. */
async function passAll(page, n = 5) {
  for (let i = 0; i < n; i++) {
    await expect(page.locator('#bar')).toContainText(new RegExp(`Step ${i + 1}\\s*(/|of)\\s*${n}`));
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    // The UI may move on by itself; if not, use Next (except after the last step).
    if (i < n - 1 && !(await page.locator('#bar').textContent()).match(new RegExp(`Step ${i + 2}\\s*(/|of)`))) {
      await page.click('#btn-next');
    }
  }
  if (!(await page.locator('#review').isVisible())) await finish(page);
  await expectOnly(page, 'review');
}

test('Review shows the overall result and one thumbnail per image; Remove image drops it', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await finish(page);
  await expect(page.locator('#review')).toContainText(/Incomplete/);
  const thumbs = page.locator('#review-steps img'); // step thumbnails (Removed rows have their own, F13-13)
  await expect(thumbs).toHaveCount(2);
  await expect(thumbs.first()).toHaveAttribute('src', /^data:image\/png;base64,/);
  await expect(page.locator('#review')).toContainText('Fig 1.2');
  await page.locator('#review').getByRole('button', { name: /remove/i }).first().click();
  await expect(thumbs).toHaveCount(1);
  expect((await calls(page, 'evidence_remove')).length).toBe(1);
});

test('Export with Not run steps asks to confirm, then exports with confirmNotRun', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await finish(page);
  let dialogText = null;
  page.on('dialog', (d) => {
    dialogText = d.message();
    d.accept();
  });
  await page.click('#export');
  if (dialogText === null) {
    const box = page.locator('#export-confirm');
    await expect(box).toBeVisible();
    await expect(box).toContainText('4');
    await expectOnly(page, 'review');
    await page.click('#confirm-ok');
  } else {
    expect(dialogText).toContain('4');
  }
  await expectOnly(page, 'done');
  const ex = (await calls(page, 'export_run')).map((c) => c.args.confirmNotRun);
  expect(ex).toEqual([false, true]);
});

test('Export with Not run steps: Cancel keeps Review and exports nothing', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await finish(page);
  await page.click('#export');
  await expect(page.locator('#export-confirm')).toBeVisible();
  await page.click('#confirm-cancel');
  await expectOnly(page, 'review');
  expect((await calls(page, 'export_run')).length).toBe(1);
});

test('Done after a Passed run: report shown, Retest hidden, Open PDF/folder call open_output', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await passAll(page);
  await expect(page.locator('#review')).toContainText(/Passed/);
  await page.click('#export');
  await expectOnly(page, 'done');
  await expect(page.locator('#done')).toContainText('TC-014_Place_an_order_as_a_guest_Passed');
  await expect(page.locator('#retest')).toBeHidden();
  await page.click('#open-report');
  await page.click('#open-folder');
  const what = (await calls(page, 'open_output')).map((c) => c.args.what);
  expect(what).toEqual(['pdf', 'folder']); // F14-7: one button per report file
});

test('Done after a Failed run: Retest shown and starts a linked run in the bar', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await failStep(page, 'Search shows no results.', true);
  await expectOnly(page, 'review');
  await exportAll(page);
  await expect(page.locator('#done')).toContainText(/Failed/i);
  await expect(page.locator('#retest')).toBeVisible();
  await page.click('#retest');
  // F16-7: the Build sheet first; Start creates the run.
  await page.click('#retest-go');
  await expectOnly(page, 'bar');
  await expect(page.locator('#bar')).toContainText(/Step 1\s*(\/|of)\s*5/);
});

test('Back to Home from Done calls go_home and shows Home', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await failStep(page, 'x', true);
  await exportAll(page);
  await page.click('#home-btn');
  await expectOnly(page, 'home');
  expect((await calls(page, 'go_home')).length).toBe(1);
});

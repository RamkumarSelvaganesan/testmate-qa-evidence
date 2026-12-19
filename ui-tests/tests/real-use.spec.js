// docs/dev/spec-bar-and-review-edit.md G: improvements from real-use review.
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, startQuick, leaveUnmarked } = require('./helpers');

const toast = (page) => page.locator('#toast');
const cards = (page) => page.locator('#review-steps > li:not(.add-slot)');

async function stopFromBar(page) {
  await page.click('#btn-more');
  await page.click('#m-stop');
  await page.click('#stop-yes');
  await expectOnly(page, 'review');
}

// ---------- G1. the toast never outlives its step (regression) ----------

test.describe('G1. capture toast', () => {
  // G1 says 2.5 s; H3 says Undo stays for 5 s. Accept either, but it must go by itself.
  test('hides by itself', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await expect(toast(page)).toBeVisible();
    await page.waitForTimeout(1500);
    await expect(toast(page)).toBeVisible({ timeout: 100 });
    await expect(toast(page)).toBeHidden({ timeout: 4500 });
  });

  test('hides at once when the step changes (Pass)', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await expect(toast(page)).toContainText('Saved Fig 1.1');
    await page.click('#btn-pass');
    await expect(page.locator('#bar-title')).toHaveText(/Step 2/);
    // F09-1: the mark's own toast (with Undo) replaces the capture toast.
    await expect(toast(page)).not.toContainText('Saved Fig 1.1', { timeout: 300 });
    await expect(toast(page)).toContainText('Step 1 Pass');
  });

  test('hides at once on Next', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-next');
    await expect(toast(page)).toBeHidden({ timeout: 300 });
  });

  test('hides at once when the Fail panel opens', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await expect(toast(page)).toBeHidden({ timeout: 300 });
  });

  test('hides at once on Review', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-more');
    await page.click('#m-review');
    await expectOnly(page, 'review');
    await expect(toast(page)).toBeHidden({ timeout: 300 });
  });

  test('a new capture replaces the toast', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    await expect(toast(page)).toContainText('Saved Fig 1.2');
    await expect(toast(page)).not.toContainText('Fig 1.1');
  });
});

// ---------- G2. a result without evidence gets a nudge ----------

test.describe('G2. result without a screenshot', () => {
  test('Fail panel with 0 images offers Capture now, which captures and returns to the panel', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await expect(page.locator('#panel').getByText('No screenshot for this step yet.')).toBeVisible();
    await page.locator('#panel').getByRole('button', { name: /Capture now/ }).click();
    await expect.poll(async () => (await calls(page, 'run_capture')).length).toBe(1);
    await expectOnly(page, 'panel');
    await expect(page.locator('#panel').getByText('No screenshot for this step yet.')).toBeHidden();
  });

  test('Fail panel with an image shows no nudge', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await expect(page.locator('#panel').getByText('No screenshot for this step yet.')).toBeHidden();
  });

  test('Blocked panel with 0 images also offers Capture now', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-blocked');
    await expect(page.locator('#panel').getByRole('button', { name: /Capture now/ })).toBeVisible();
  });

  /** Step 1 Pass and step 2 Fail, both without screenshots, then Stop → Review. */
  async function noEvidenceRun(page) {
    await boot(page);
    await startRun(page);
    await page.click('#btn-pass');
    await expect(page.locator('#bar-title')).toHaveText(/Step 2/);
    await page.click('#btn-fail');
    await page.locator('#panel textarea').fill('Cart count shows 0.');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    await stopFromBar(page);
    const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
    expect(v.stepsWithoutEvidence.map((s) => s.number)).toEqual([1, 2]);
  }

  test('Export warns about steps with a result but no screenshot; Back to review writes nothing', async ({ page }) => {
    await noEvidenceRun(page);
    await page.click('#export');
    await expect(page.locator('#review').getByText('2 steps have a result but no screenshot: Step 1 (Pass), Step 2 (Fail).')).toBeVisible();
    await page.locator('#review').getByRole('button', { name: /Back to review/ }).click();
    await expectOnly(page, 'review');
    await expect(page.locator('#review').getByText(/have a result but no screenshot/)).toBeHidden();
    expect(await calls(page, 'export_run')).toEqual([]);
  });

  test('Export anyway goes on with the export', async ({ page }) => {
    await noEvidenceRun(page);
    await page.click('#export');
    await page.locator('#review').getByRole('button', { name: /Export anyway/ }).first().click();
    if (await page.locator('#export-confirm').isVisible()) await page.click('#confirm-ok');
    await expectOnly(page, 'done');
    expect((await calls(page, 'export_run')).length).toBeGreaterThan(0);
  });

  test('no warning when every step with a result has a screenshot', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await stopFromBar(page);
    await page.click('#export');
    await expect(page.locator('#review').getByText(/have a result but no screenshot/)).toBeHidden();
  });
});

// ---------- G3. duplicate capture ----------

test('G3: a duplicate capture says so in the toast, and Remove calls evidence_remove', async ({ page }) => {
  await boot(page, { duplicateCaptures: true });
  await startRun(page);
  await page.click('#btn-capture');
  await expect(toast(page)).not.toContainText('Same as the previous screenshot');
  await page.click('#btn-capture');
  await expect(toast(page)).toContainText('Same as the previous screenshot');
  const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
  const second = v.steps[0].images[1].evidenceId;
  await toast(page).getByRole('button', { name: /^Remove/ }).click();
  expect((await calls(page, 'evidence_remove')).map((c) => c.args)).toEqual([{ evidenceId: second }]);
  await expect(page.locator('#bar-imgs')).toContainText('1');
});

// ---------- G4. no empty placeholder steps in a Quick run ----------

test('G4: Finish drops empty Quick-run steps and Review says so', async ({ page }) => {
  await boot(page);
  await startQuick(page);
  await page.click('#btn-capture');
  await page.click('#btn-add-step');
  await expect(page.locator('#bar-title')).toHaveText(/Step 2/);
  await page.click('#btn-finish');
  await leaveUnmarked(page);
  await expectOnly(page, 'review');
  await expect(page.locator('#review')).toContainText('Removed 1 empty step');
  await expect(cards(page)).toHaveCount(1);
});

test('G4: a planned run keeps its Not run steps', async ({ page }) => {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await stopFromBar(page);
  await expect(cards(page)).toHaveCount(5);
  await expect(page.locator('#review')).not.toContainText('empty step');
});

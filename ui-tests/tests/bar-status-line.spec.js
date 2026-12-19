// Owner bug (19 Dec 2026): the green "Saved" toast and the restore notice covered the step
// text on the bar. PO decision: on the bar they show in one status line under row 2 and never
// cover the step text, the image count, Finish or a row-2 button (follow-up to F06-4).
// ★ = fails on the code before this fix.
const { test, expect } = require('@playwright/test');
const { boot, startRun, expectOnly } = require('./helpers');

const NOTICE = 'Run restored after an unexpected close. 1 change could not be read and was skipped; everything else is back. Your unsaved note on step 2 is kept.';
const SIZES = { default: { width: 480, height: 112 }, narrow: { width: 400, height: 112 } };

const hit = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

/** The status element is on screen and covers none of the bar's working parts. */
async function expectClear(page, sel) {
  const box = await page.locator(sel).boundingBox();
  expect(box, `${sel} is visible`).not.toBeNull();
  const vp = page.viewportSize();
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(vp.width);
  expect(box.y + box.height).toBeLessThanOrEqual(vp.height);
  const parts = await page.evaluate(() => {
    const out = [];
    const add = (name, e) => {
      const r = e.getBoundingClientRect();
      if (r.width && r.height && e.offsetParent !== null) out.push({ name, x: r.x, y: r.y, width: r.width, height: r.height });
    };
    add('step text', document.querySelector('#bar .stxw'));
    add('image count', document.getElementById('bar-imgs'));
    add('Finish', document.getElementById('btn-finish'));
    document.querySelectorAll('#bar .r2:not([hidden]) button').forEach((b) => add(`row 2 ${b.id}`, b));
    return out;
  });
  expect(parts.length).toBeGreaterThan(5);
  for (const p of parts) expect(hit(box, p), `${sel} covers ${p.name}`).toBe(false);
}

async function barRun(page, size, scenario = {}) {
  await boot(page, scenario);
  await page.setViewportSize(size);
  await startRun(page);
}

async function resumeCrashed(page, size) {
  await boot(page, { crashedRun: true, crashedNotice: true });
  const row = page.locator('#recent > li').filter({ hasText: 'Place an order as a guest' });
  await row.getByRole('button', { name: 'Resume Place an order as a guest' }).click();
  await expectOnly(page, 'bar');
  await page.setViewportSize(size);
}

for (const [name, size] of Object.entries(SIZES)) {
  test.describe(`bar status line at the ${name} size (${size.width}×${size.height})`, () => {
    test('★ a plain toast stays off the step text, count, Finish and row 2', async ({ page }) => {
      await barRun(page, size);
      await page.click('#btn-more');
      await page.click('#m-retry');
      await expect(page.locator('#toast')).toContainText('New attempt started');
      await expectClear(page, '#toast');
    });

    test('★ the Saved toast with thumbnail and Undo stays clear, keeps its full text and hover-pause', async ({ page }) => {
      test.setTimeout(30_000);
      await barRun(page, size);
      await page.click('#btn-capture');
      const toast = page.locator('#toast');
      await expect(toast).toContainText('Saved Fig 1.1');
      await expect(toast.locator('.toast-thumb')).toBeVisible();
      await expect(toast.getByRole('button', { name: /Undo/ })).toBeVisible();
      await expectClear(page, '#toast');
      await expect(toast).toHaveAttribute('title', /Saved Fig 1\.1/);
      await expect(toast).toHaveAttribute('aria-live', /polite|off/);
      await toast.hover();
      await page.waitForTimeout(5600);
      await expect(toast).toBeVisible();
      await page.mouse.move(5, 5);
      await expect(toast).toBeHidden({ timeout: 6000 });
    });

    test('★ a warn toast stays clear', async ({ page }) => {
      await barRun(page, size, { captureWarning: 'Low disk space: 1.2 GB left on the evidence drive.' });
      await page.click('#btn-capture');
      const toast = page.locator('#toast');
      await expect(toast).toHaveClass(/\bwarn\b/);
      await expectClear(page, '#toast');
    });

    test('★ the restore notice stays clear', async ({ page }) => {
      await resumeCrashed(page, size);
      await expect(page.locator('#run-notice-text')).toHaveText(NOTICE);
      await expectClear(page, '#run-notice');
      await expect(page.locator('#run-notice')).toHaveAttribute('title', NOTICE);
    });

    test('★ toast and notice together: the toast takes the line, the notice comes back after it', async ({ page }) => {
      await resumeCrashed(page, size);
      const n = page.locator('#run-notice');
      await page.click('#btn-capture');
      const toast = page.locator('#toast');
      await expect(toast).toContainText('Saved Fig');
      await expectClear(page, '#toast');
      if (await n.isVisible()) {
        await expectClear(page, '#run-notice');
        expect(hit(await toast.boundingBox(), await n.boundingBox())).toBe(false);
      }
      await page.evaluate(() => document.querySelector('#toast .toast-btn')?.blur());
      await page.mouse.move(5, 5);
      await expect(toast).toBeHidden({ timeout: 7000 });
      await expect(n).toBeVisible();
      await expectClear(page, '#run-notice');
    });
  });
}

test('★ with the full step text open, the status line still covers nothing', async ({ page }) => {
  await boot(page);
  await page.setViewportSize(SIZES.default);
  await startRun(page);
  await page.click('#bar-step');
  await expect(page.locator('#bar-step')).toHaveAttribute('aria-expanded', 'true');
  await page.click('#btn-capture');
  await expect(page.locator('#toast')).toContainText('Saved Fig');
  await expectClear(page, '#toast');
});

test('the Result menu keys hint keeps the status line while that menu is open', async ({ page }) => {
  await boot(page);
  await page.setViewportSize(SIZES.default);
  await startRun(page);
  await page.evaluate(() => window.__MOCK_EMIT__('hotkey', { action: 'resultMenu' }));
  await expect(page.locator('#bar')).toHaveClass(/result-mode/);
  await page.keyboard.press('p');
  await expect(page.locator('#bar-keys')).toBeVisible();
  expect(await page.locator('#toast').evaluate((e) => e.hidden || getComputedStyle(e).visibility === 'hidden')).toBe(true);
  await page.keyboard.press('Escape');
  await expect(page.locator('#bar')).not.toHaveClass(/result-mode/);
});

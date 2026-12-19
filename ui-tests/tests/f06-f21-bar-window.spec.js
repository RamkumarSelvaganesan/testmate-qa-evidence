// Reviews F06 (docs/review/F06-capture-bar.md) and F21 (docs/review/F21-protection.md) Fix-now
// items the mock UI can show: focus given back after the Fail panel (F06-1) and Focus bar + Esc
// (F06-2), the focus ring in keyboard mode (N5), the toast that waits under the pointer and leaves
// the count and Finish visible (F06-4), errors that stay (N6), Finish contrast (F06-5), the
// empty-step Capture hint (F06-7), the full step text (F06-8), Try again on the permission banner
// (F06-9), the live step announcement (N7), forced colours (N8), text fields that ask for the
// keyboard; F21: the run-only "Show Testmate in screen shares" item (F21-9 / P2-2), a refused
// protection save that reverts (F21-4) and the honest hint on old Windows (P2-3).
// Native window behaviour (non-activating panel, SW_SHOWNOACTIVATE, Spaces, position memory,
// protection itself) is covered by Rust unit tests and the owner's hands-on checks.
// ★ = fails on the code before these fixes.
const { test, expect } = require('@playwright/test');
const { installMockBackend } = require('./mock-backend');
const { boot, calls, startRun, startQuick, expectOnly, leaveUnmarked } = require('./helpers');

const BAR = { width: 480, height: 112 };
const emit = (page, action) => page.evaluate((a) => window.__MOCK_EMIT__('hotkey', { action: a }), action);
const count = async (page, cmd) => (await calls(page, cmd)).length;

async function barRun(page, scenario = {}) {
  await boot(page, scenario);
  await startRun(page);
  await page.setViewportSize(BAR);
}

test.describe('F06 focus is given back to the app under test', () => {
  test('★ F06-1: Save and Cancel in the Fail panel call bar_release_focus', async ({ page }) => {
    await barRun(page);
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await page.locator('#panel-text').fill('The cart stays empty.');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    await expect.poll(() => count(page, 'bar_release_focus')).toBe(1);
    await page.click('#btn-blocked');
    await expectOnly(page, 'panel');
    await page.click('#panel-cancel');
    await expectOnly(page, 'bar');
    await expect.poll(() => count(page, 'bar_release_focus')).toBe(2);
  });

  test('★ F06-2 + N5: Focus bar shows a focus ring; Esc gives the keyboard back', async ({ page }) => {
    await barRun(page);
    await page.click('#btn-next'); // the last input was the mouse
    await emit(page, 'focusBar');
    const focused = page.locator('#bar button:focus');
    await expect(focused).toHaveId('btn-capture');
    await expect(page.locator('#bar')).toHaveClass(/\bkbd\b/);
    expect(await focused.evaluate((e) => getComputedStyle(e).outlineStyle)).not.toBe('none');
    await page.keyboard.press('Escape');
    await expect.poll(() => count(page, 'bar_release_focus')).toBe(1);
    await expect(page.locator('#bar')).not.toHaveClass(/\bkbd\b/);
    await expect(page.locator('#bar button:focus')).toHaveCount(0);
  });

  test('★ the Quick-run step field asks for the keyboard and gives it back on Enter', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    const field = page.locator('#step-text-input');
    await field.click();
    await expect.poll(() => count(page, 'bar_take_focus')).toBe(1);
    await field.fill('Open the cart');
    await field.press('Enter');
    await expect.poll(() => count(page, 'bar_release_focus')).toBe(1);
  });
});

test.describe('F06 bar feedback', () => {
  test('★ F06-4: the toast waits under the pointer and leaves the count and Finish visible', async ({ page }) => {
    test.setTimeout(30_000);
    await barRun(page);
    await page.click('#btn-capture');
    const toast = page.locator('#toast');
    await expect(toast).toContainText('Saved Fig 1.1');
    // Owner fix (19 Dec): the toast shows in the status line under row 2 (bar-status-line.spec.js).
    const t = await toast.boundingBox();
    const imgs = await page.locator('#bar-imgs').boundingBox();
    const fin = await page.locator('#btn-finish').boundingBox();
    const r2 = await page.locator('#bar-main').boundingBox();
    expect(t.y).toBeGreaterThanOrEqual(imgs.y + imgs.height);
    expect(t.y).toBeGreaterThanOrEqual(fin.y + fin.height);
    expect(t.y).toBeGreaterThanOrEqual(r2.y + r2.height);
    expect(t.y + t.height).toBeLessThanOrEqual(BAR.height);
    await toast.hover();
    await page.waitForTimeout(6000);
    await expect(toast).toBeVisible();
    await page.mouse.move(5, 100);
    await expect(toast).toBeHidden({ timeout: 6000 });
  });

  test('★ N6: a bar error stays after 6 s; a click closes it', async ({ page }) => {
    test.setTimeout(30_000);
    await barRun(page);
    await page.click('#btn-more');
    await page.click('#m-add');
    await page.click('#add-ok'); // empty text
    const err = page.locator('#bar .error');
    await expect(err).toHaveText('Type the step text first.');
    await page.waitForTimeout(6500);
    await expect(err).toHaveText('Type the step text first.');
    await err.click();
    await expect(err).toHaveText('');
  });

  test('★ F06-5: Finish is #1a7a43 (5.37:1 with white text)', async ({ page }) => {
    await barRun(page);
    await page.click('#btn-capture');
    await expect(page.locator('#btn-finish')).toBeEnabled();
    expect(await page.locator('#btn-finish').evaluate((e) => getComputedStyle(e).backgroundColor)).toBe('rgb(26, 122, 67)');
  });

  test('★ F06-7: a planned step with no image says "Press Capture or <key>"; the first capture clears it', async ({ page }) => {
    await barRun(page);
    const exp = page.locator('#bar-exp');
    await expect(exp).toContainText(/Press Capture or .*F8/);
    await expect(exp).toContainText('Expected:');
    await page.click('#btn-capture');
    await expect(exp).not.toContainText('Press Capture');
  });

  test('★ F06-8: click or Enter on the step text shows all of it; Esc closes', async ({ page }) => {
    await barRun(page);
    const stx = page.locator('#bar-step');
    await expect(stx).toHaveAttribute('aria-expanded', 'false');
    await stx.click();
    await expect(stx).toHaveAttribute('aria-expanded', 'true');
    expect(await stx.evaluate((e) => getComputedStyle(e).whiteSpace)).toBe('normal');
    await stx.press('Escape');
    await expect(stx).toHaveAttribute('aria-expanded', 'false');
    await stx.press('Enter');
    await expect(stx).toHaveAttribute('aria-expanded', 'true');
    await page.click('#btn-next'); // a new step closes it
    await expect(stx).toHaveAttribute('aria-expanded', 'false');
  });

  test('★ F06-9: the Screen Recording banner has Try again and keeps "Step N/M" visible', async ({ page }) => {
    await barRun(page, { captureError: 'Screen Recording is off for Testmate QA Evidence. Open the pre-check to turn it on.' });
    await page.click('#btn-capture');
    await expect(page.locator('#bar-perm')).toBeVisible();
    const retry = page.locator('#capture-retry');
    await expect(retry).toHaveText('Try again');
    const title = await page.locator('#bar-title').boundingBox();
    const banner = await page.locator('#bar-perm').boundingBox();
    expect(banner.x).toBeGreaterThanOrEqual(title.x + title.width);
    await retry.click();
    await expect.poll(() => count(page, 'run_capture')).toBe(2);
  });

  test('★ N7: a step change is announced and the image count has a text name', async ({ page }) => {
    await barRun(page);
    await expect(page.locator('#bar-live')).toHaveText('Step 1 of 5, Not run');
    await expect(page.locator('#bar-imgs')).toContainText('0 images for this step');
    await page.click('#btn-pass');
    await expect(page.locator('#bar-live')).toHaveText('Step 2 of 5, Not run');
  });

  test('★ N8: bar buttons keep an outline in Windows High Contrast', async ({ browser }) => {
    const ctx = await browser.newContext({ forcedColors: 'active', viewport: BAR });
    const page = await ctx.newPage();
    await page.addInitScript(installMockBackend, {});
    await page.goto('/');
    await page.setViewportSize({ width: 1280, height: 720 });
    await startRun(page);
    expect(await page.locator('#btn-pass').evaluate((e) => getComputedStyle(e).borderTopStyle)).toBe('solid');
    await ctx.close();
  });
});

test.describe('F21-9: "Show Testmate in screen shares (this run)"', () => {
  test('★ the ⋯ item turns the run override on, and it is gone after the run ends', async ({ page }) => {
    await barRun(page);
    await page.click('#btn-more');
    const item = page.locator('#m-share');
    await expect(item).toBeVisible();
    await expect(item).toHaveAttribute('role', 'menuitemcheckbox');
    await expect(item).toHaveAttribute('aria-checked', 'false');
    await item.click();
    await expect.poll(async () => (await calls(page, 'protection_override')).pop()?.args).toEqual({ showInShares: true });
    await expect(page.locator('#toast')).toContainText('until this run ends');
    await page.click('#btn-more');
    await expect(item).toHaveAttribute('aria-checked', 'true');
    await page.keyboard.press('Escape');
    await page.click('#btn-capture');
    await page.click('#btn-finish');
    await leaveUnmarked(page);
    await expectOnly(page, 'review');
    const again = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('protection_override', {}));
    expect(again.showInShares).toBe(false);
  });

  test('★ the item is hidden when protection is off', async ({ page }) => {
    await barRun(page, { settings: { captureProtection: false } });
    await page.click('#btn-more');
    await expect.poll(() => count(page, 'protection_override')).toBeGreaterThan(0);
    await expect(page.locator('#m-retry')).toBeVisible();
    await expect(page.locator('#m-share')).toBeHidden();
  });

  test('★ old Windows (no WDA_EXCLUDEFROMCAPTURE): no ⋯ item', async ({ page }) => {
    await barRun(page, { protectionSupported: false });
    await page.click('#btn-more');
    await expect.poll(() => count(page, 'protection_override')).toBeGreaterThan(0);
    await expect(page.locator('#m-share')).toBeHidden();
  });
});

test.describe('F21 Settings → Capture', () => {
  async function openCapture(page, scenario = {}, failOnce = false) {
    await page.addInitScript(installMockBackend, scenario);
    if (failOnce) {
      await page.addInitScript(() => {
        const real = window.__TAURI_INTERNALS__.invoke;
        let fail = 1;
        window.__SETS__ = [];
        window.__TAURI_INTERNALS__.invoke = (cmd, args) => {
          if (cmd === 'settings_set' && args?.patch && 'captureProtection' in args.patch) {
            window.__SETS__.push(args.patch.captureProtection);
            if (fail-- > 0) return Promise.reject('Could not save the settings file: the disk is full.');
          }
          return real(cmd, args);
        };
      });
    }
    await page.goto('/');
    await expectOnly(page, 'home');
    await page.locator('#home').getByRole('button', { name: /Settings/ }).click();
    await page.locator('#settings').getByRole('tab', { name: /Capture/ }).click();
    return page.getByLabel('Hide Testmate from screenshots and screen sharing');
  }

  test('★ F21-4: a refused save puts the box back, and a second click sends the right value', async ({ page }) => {
    const box = await openCapture(page, {}, true);
    await expect(box).toBeChecked();
    await box.click();
    await expect.poll(() => page.evaluate(() => window.__SETS__.length)).toBe(1);
    await expect(box).toBeChecked(); // reverted: the value in force is still on
    await box.click();
    await expect(box).not.toBeChecked();
    await expect.poll(() => page.evaluate(() => window.__SETS__)).toEqual([false, false]);
    await expect.poll(async () => (await page.evaluate(() => window.__MOCK_SETTINGS__())).captureProtection).toBe(false);
  });

  test('★ P2-3: on old Windows the hint says Testmate still shows in screen shares', async ({ page }) => {
    await openCapture(page, { protectionSupported: false, platform: 'win' });
    await expect(page.locator('#protect-help')).toContainText('hidden only while it captures');
    await expect(page.locator('#protect-help')).toContainText('still shows in screen shares');
  });

  test('the usual hint on systems that can hide Testmate', async ({ page }) => {
    await openCapture(page);
    await expect(page.locator('#protect-help')).toContainText('left out of your screenshots and screen shares');
  });
});

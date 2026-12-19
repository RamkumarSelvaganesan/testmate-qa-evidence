// Review F08 (docs/review/F08-capture.md) Fix-now items: hotkey capture feedback (F08-1, 18, 20),
// the Fail panel's Capture now (F08-2, 19), the capture error banner (F08-6), low disk and black
// warnings (F08-7, 8), region Esc focus (F08-10), "Start a quick run?" (F08-22) and the region
// overlay: frozen frame (F08-12), arrow keys (F08-4), display changed (F08-5).
// ★ = fails on the code before the F08 fixes.
const { test, expect } = require('@playwright/test');
const { boot, calls, startRun, expectOnly } = require('./helpers');

const hotkey = (page, action) => page.evaluate((a) => window.__MOCK_HOTKEY__(a), action);
const view = (page) => page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
const activeId = (page) => page.evaluate(() => document.activeElement?.id || document.activeElement?.tagName);

test.describe('F08-1 hotkey captures give the same feedback as the button', () => {
  test('★ a hotkey capture shows its own toast and the image count', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await expect(page.locator('#toast')).toContainText('Saved Fig 1.1');
    await hotkey(page, 'capture');
    await expect(page.locator('#toast')).toContainText('Saved Fig 1.2');
    await expect(page.locator('#bar-imgs')).toContainText('2');
  });

  test('★ F08-18: the Undo hotkey removes the image the hotkey just saved', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await hotkey(page, 'capture');
    await expect(page.locator('#toast')).toContainText('Saved Fig 1.2');
    const ids = (await view(page)).steps[0].images.map((i) => i.evidenceId);
    await hotkey(page, 'undo');
    await expect.poll(async () => (await calls(page, 'evidence_remove')).map((c) => c.args.evidenceId)).toEqual([ids[1]]);
    await expect(page.locator('#bar-imgs')).toContainText('1');
  });

  test('★ a hotkey capture with Screen Recording off shows the pre-check row without taking focus', async ({ page }) => {
    await boot(page, { captureError: 'Screen Recording is off for Testmate QA Evidence. Open the pre-check to turn it on.' });
    await startRun(page);
    const before = await activeId(page);
    await hotkey(page, 'capture');
    await expect(page.locator('#bar-perm')).toBeVisible();
    await expect(page.locator('#bar-perm-text')).toContainText('Screen Recording is off');
    await expect(page.locator('#open-precheck')).toBeVisible();
    // F06-9: Try again (the permission may have been granted meanwhile).
    await expect(page.locator('#capture-retry')).toHaveText('Try again');
    expect(await activeId(page)).toBe(before);
  });

  test('★ a failed Region key shows the error with Retry, and Retry draws a region again', async ({ page }) => {
    await boot(page, { captureError: 'The screen could not be captured: BitBlt failed. Try again, or open the pre-check.' });
    await startRun(page);
    await hotkey(page, 'region');
    await expect(page.locator('#bar-perm-text')).toHaveText('The screen could not be captured: BitBlt failed. Try again, or open the pre-check.');
    await page.click('#capture-retry');
    await expect.poll(async () => (await calls(page, 'run_capture')).map((c) => c.args)).toEqual([{ mode: 'region' }]);
  });

  test('a capture-result for another run is ignored', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.evaluate(() => window.__MOCK_EMIT__('capture-result', {
      ok: true, region: false, outcome: { run: { runId: 'someone-else', steps: [], cursor: 0, state: 'active' }, toast: 'Saved Fig 9.9' },
    }));
    await page.waitForTimeout(100);
    await expect(page.locator('#toast')).toBeHidden();
    await expect(page.locator('#bar-title')).toHaveText('Step 1/5');
  });

  test('★ F08-20: a hotkey capture with the Fail panel open hides the "No screenshot" nudge', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await expect(page.locator('#panel-noimg')).toBeVisible();
    await hotkey(page, 'capture');
    await expect(page.locator('#panel-noimg')).toBeHidden();
    await expect(page.locator('#toast')).toContainText('Saved Fig 1.1');
  });

  test('★ a black image from the hotkey gets the warning with Remove and Keep', async ({ page }) => {
    await boot(page, { blackCapture: true });
    await startRun(page);
    await hotkey(page, 'capture');
    const t = page.locator('#toast');
    await expect(t.locator('.toast-text')).toHaveText('Almost all black: protected content?');
    await expect(t.getByRole('button', { name: /^Keep/ })).toBeVisible();
    await expect(t.getByRole('button', { name: /^Remove/ })).toBeVisible();
  });
});

test.describe('F08-2 Fail panel Capture now', () => {
  test('★ with Ask each time it asks Full screen or Region, and F captures the full screen', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'ask' } });
    await startRun(page);
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await page.click('#panel-capture');
    await expect(page.locator('#panel-ask')).toBeVisible();
    await expect(page.locator('#panel-ask-full')).toBeFocused();
    await page.keyboard.press('f');
    await expect.poll(async () => (await calls(page, 'run_capture')).map((c) => c.args)).toEqual([{ mode: 'full' }]);
    await expect(page.locator('#panel-ask')).toBeHidden();
    await expect(page.locator('#panel-noimg')).toBeHidden();
    await expect(page.locator('#panel .error')).toBeEmpty();
  });

  test('★ a region cancelled with Esc is no error; focus goes back to Capture now', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'region' }, regionCancel: true });
    await startRun(page);
    await page.click('#btn-fail');
    await page.click('#panel-capture');
    await expect.poll(async () => (await calls(page, 'run_capture')).length).toBe(1);
    await expect(page.locator('#panel .error')).toBeEmpty();
    await expect(page.locator('#panel-capture')).toBeFocused();
    expect((await view(page)).imageCount).toBe(0);
  });

  test('★ F08-19: the Capture key with Ask each time asks inside the panel', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'ask' } });
    await startRun(page);
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await hotkey(page, 'capture');
    await expect(page.locator('#panel-ask')).toBeVisible();
    await page.keyboard.press('r');
    await expect.poll(async () => (await calls(page, 'run_capture')).map((c) => c.args)).toEqual([{ mode: 'region' }]);
  });

  test('★ Esc closes only the choice; the panel and its text stay', async ({ page }) => {
    await boot(page, { settings: { captureMode: 'ask' } });
    await startRun(page);
    await page.click('#btn-fail');
    await page.locator('#panel-text').fill('Cart total is wrong');
    await page.click('#panel-capture');
    await expect(page.locator('#panel-ask-full')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.locator('#panel-ask')).toBeHidden();
    await expectOnly(page, 'panel');
    await expect(page.locator('#panel-text')).toHaveValue('Cart total is wrong');
    await expect(page.locator('#panel-capture')).toBeFocused();
    expect(await calls(page, 'run_capture')).toEqual([]);
  });
});

test.describe('F08-6 capture errors', () => {
  test('★ an OS error stays until the next action and offers Retry', async ({ page }) => {
    await page.clock.install();
    await boot(page, { captureError: 'The screen could not be captured: BitBlt failed. Try again, or open the pre-check.' });
    await startRun(page);
    await page.click('#btn-capture');
    await expect(page.locator('#bar-perm')).toBeVisible();
    await expect(page.locator('#capture-retry')).toBeFocused();
    await page.clock.runFor(10_000);
    await expect(page.locator('#bar-perm')).toBeVisible();
    await page.click('#capture-retry');
    await expect.poll(async () => (await calls(page, 'run_capture')).length).toBe(2);
    await expect(page.locator('#bar-perm')).toBeVisible();
    await page.click('#btn-pass');
    await expect(page.locator('#bar-perm')).toBeHidden();
  });
});

test.describe('F08-10 region cancelled', () => {
  test('★ Esc on a region from the ⋯ menu puts focus back on Capture', async ({ page }) => {
    await boot(page, { regionCancel: true });
    await startRun(page);
    await page.click('#btn-more');
    await page.click('#m-region');
    await expect.poll(async () => (await calls(page, 'run_capture')).length).toBe(1);
    await expect(page.locator('#btn-capture')).toBeFocused();
    await expect(page.locator('#bar-perm')).toBeHidden();
  });
});

test.describe('F08-22 Capture or Region key with no run open', () => {
  test('★ asks "Start a quick run?"; Cancel captures nothing and gives focus back', async ({ page }) => {
    await boot(page);
    await expectOnly(page, 'home');
    await hotkey(page, 'capture');
    const dlg = page.getByRole('dialog', { name: 'Start a quick run?' });
    await expect(dlg).toBeVisible();
    await expect(page.locator('#quick-ask-start')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(dlg).toBeHidden();
    expect(await calls(page, 'run_start')).toEqual([]);
    expect(await calls(page, 'run_capture')).toEqual([]);
    await expect.poll(async () => (await calls(page, 'bar_release_focus')).length).toBe(1);
    await expectOnly(page, 'home');
  });

  test('★ Start begins a quick run and captures the screen', async ({ page }) => {
    await boot(page);
    await hotkey(page, 'capture');
    await page.getByRole('dialog', { name: 'Start a quick run?' }).getByRole('button', { name: 'Start' }).click();
    await expectOnly(page, 'bar');
    const start = (await calls(page, 'run_start'))[0].args;
    expect(start.caseId).toBeNull();
    expect(start.tester).toBe('demo.tester');
    await expect(page.locator('#toast')).toContainText('Saved Fig 1.1');
    expect((await calls(page, 'run_capture')).map((c) => c.args)).toEqual([{}]);
  });

  test('★ the Region key with no run starts the quick run with a region', async ({ page }) => {
    await boot(page);
    await hotkey(page, 'region');
    await expect(page.locator('#quick-ask-body')).toContainText('The region you select');
    await page.click('#quick-ask-start');
    await expect.poll(async () => (await calls(page, 'run_capture')).map((c) => c.args)).toEqual([{ mode: 'region' }]);
  });
});

// ---------- the region overlay (ui/region.html) with a fake backend ----------

async function overlay(page, info = {}, opts = {}) {
  await page.addInitScript(([info, opts]) => {
    window.__CALLS__ = [];
    async function jpeg() {
      const c = document.createElement('canvas');
      c.width = 320; c.height = 200;
      const g = c.getContext('2d');
      g.fillStyle = '#c03030'; g.fillRect(0, 0, 320, 200);
      const blob = await new Promise((ok) => c.toBlob(ok, 'image/jpeg', 0.8));
      return blob.arrayBuffer();
    }
    window.__TAURI_INTERNALS__ = {
      invoke: async (cmd, args) => {
        window.__CALLS__.push({ cmd, args: args ?? null, frameLoaded: !!document.getElementById('frame')?.naturalWidth });
        if (cmd === 'region_info') return Object.assign({ lastRect: null, lastMatches: false, displayChanged: false }, info);
        if (cmd === 'region_frame') { if (opts.noFrame) throw 'No frame'; return jpeg(); }
        return null;
      },
    };
  }, [info, opts]);
  await page.setViewportSize({ width: 800, height: 600 });
  await page.goto('/region.html');
  await expect.poll(() => page.evaluate(() => window.__CALLS__.some((c) => c.cmd === 'region_ready'))).toBe(true);
}
const overlayCalls = (page, cmd) => page.evaluate((c) => window.__CALLS__.filter((x) => x.cmd === c), cmd);

test.describe('F08-12 the overlay shows the frozen image', () => {
  test('★ the frozen frame is painted before the window asks to be shown', async ({ page }) => {
    await overlay(page);
    const frame = page.locator('#frame');
    await expect(frame).toBeVisible();
    expect(await frame.evaluate((i) => i.naturalWidth)).toBe(320);
    const box = await frame.boundingBox();
    expect([box.width, box.height]).toEqual([800, 600]);
    const [ready] = await overlayCalls(page, 'region_ready');
    expect(ready.frameLoaded).toBe(true);
  });

  test('without a frame the overlay still opens over the live screen', async ({ page }) => {
    await overlay(page, {}, { noFrame: true });
    await expect(page.locator('#frame')).toBeHidden();
    await expect(page.locator('#region-help')).toContainText('Drag to select the area');
  });
});

test.describe('F08-4 arrow keys on the overlay', () => {
  test('★ an arrow key starts a box, Shift moves 10 px, Alt resizes, Enter captures it', async ({ page }) => {
    await overlay(page);
    await page.keyboard.press('ArrowRight');
    await expect(page.locator('#box')).toBeVisible();
    await expect(page.locator('#region-help')).toContainText('Arrow keys move the box');
    await page.keyboard.press('Shift+ArrowRight');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Alt+ArrowLeft');
    await page.keyboard.press('Enter');
    await expect.poll(async () => (await overlayCalls(page, 'region_select')).map((c) => c.args.rect))
      .toEqual([{ x: 210, y: 151, width: 399, height: 300 }]);
  });

  test('★ the first arrow starts from the last box when it may be reused', async ({ page }) => {
    await overlay(page, { lastRect: { x: 40, y: 50, width: 200, height: 100 }, lastMatches: true });
    await page.keyboard.press('ArrowLeft');
    await page.keyboard.press('Shift+ArrowLeft');
    await page.keyboard.press('Enter');
    await expect.poll(async () => (await overlayCalls(page, 'region_select')).map((c) => c.args.rect))
      .toEqual([{ x: 30, y: 50, width: 200, height: 100 }]);
  });
});

test.describe('F08-5 the screen changed', () => {
  test('★ the pill asks to draw the region again', async ({ page }) => {
    await overlay(page, { displayChanged: true });
    await expect(page.locator('#region-help')).toHaveText('The screen changed. Draw the region again. Esc cancels.');
  });
});

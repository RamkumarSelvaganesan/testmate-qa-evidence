// F01 review fixes for the pre-check (docs/review/F01-precheck.md, PRD M14).
// ★ = fails on the code before the fix (old ui/ or the old 6-row mock).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly } = require('./helpers');

// WCAG contrast of an element's text colour on its background.
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    window.__contrast = (el) => {
      const cs = getComputedStyle(el);
      const rgb = (c) => c.match(/\d+(\.\d+)?/g).slice(0, 3).map(Number);
      const lum = ([r, g, b]) => {
        const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
        return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
      };
      const a = lum(rgb(cs.color));
      const b = lum(rgb(cs.backgroundColor));
      return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    };
  });
});

const row = (page, id) => page.locator(`#precheck li.row[data-id="${id}"]`);
const LOW_DISK = { diskSpace: { state: 'missing', detail: 'Only 64 MB free; 100 MB recommended' } };
const OFFLINE = 'Could not download WebView2 Runtime (Evergreen). Check the network and try again. (error sending request)';

// ★ P15 (fails with the old 6-row mock): the mock has the real backend’s 10 rows per platform.
test('P15: the pre-check lists the 10 real checks on Mac and on Windows', async ({ page }) => {
  await boot(page, { firstLaunch: true, platform: 'mac' });
  await page.click('#pc-toggle');
  await expect(page.locator('#rows li.row')).toHaveCount(10);
  await expect(row(page, 'hotkeysFree')).toContainText('Capture hotkeys are free');
  await expect(row(page, 'nativeHostRegistered')).toContainText('Browser connection registered');
  await expect(page.locator('#os')).toHaveText('macOS 15.2 · Apple silicon');
});

test('P15: Windows shows the WebView2 row and no Screen Recording row', async ({ page }) => {
  await boot(page, { firstLaunch: true, platform: 'win' });
  await page.click('#pc-toggle');
  await expect(page.locator('#rows li.row')).toHaveCount(10);
  await expect(row(page, 'webView2Runtime')).toContainText('Microsoft Edge WebView2 Runtime');
  await expect(row(page, 'screenRecordingPermission')).toHaveCount(0);
});

// ★ P4: a warning that does not block stays visible on the all-set card.
test('P4: low disk space shows one line on the all-set card; it opens the details', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: LOW_DISK });
  await expect(page.locator('#pc-title')).toHaveText("You're all set to capture");
  const advice = page.locator('#pc-advice');
  await expect(advice).toBeVisible();
  await expect(advice).toHaveText('⚠ 1 thing to look at: Low disk space (64 MB free)');
  await expect(page.locator('#continue')).toBeEnabled();
  await expect(page.locator('#rows')).toBeHidden();
  await advice.click();
  await expect(row(page, 'diskSpace')).toBeVisible();
});

test('P4: two warnings are counted and named', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: LOW_DISK, hotkeyConflict: ['F9'] });
  await expect(page.locator('#pc-advice')).toHaveText(/^⚠ 2 things to look at: Low disk space \(64 MB free\) · Hotkey in use by another app \(Region ⇧⌘F9\)$/);
});

test('P4: nothing to look at: no warning line', async ({ page }) => {
  await boot(page, { firstLaunch: true });
  await expect(page.locator('#pc-title')).toHaveText("You're all set");
  await expect(page.locator('#pc-advice')).toBeHidden();
});

// ★ P14: a Recommended row is amber, never red; the card does not claim "everything".
test('P14: low disk is an amber "Low" chip and the card says capture is ready', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: LOW_DISK });
  await page.click('#pc-toggle');
  const chip = row(page, 'diskSpace').locator('.chip');
  await expect(chip).toHaveText('Low');
  await expect(chip).toHaveClass(/warn/);
  await expect(page.locator('#pc-sub')).toHaveText('Capture is ready on this computer. Let’s start testing.');
});

// ★ P5 / AC-M14.N1: no network → the error shows on the row and the button is Retry.
test('P5 AC-M14.N1: offline WebView2 install shows the error on its row and offers Retry', async ({ page }) => {
  await boot(page, { firstLaunch: true, platform: 'win', precheck: 'blocking', precheckFixError: { webView2Runtime: { message: OFFLINE, times: 1 } } });
  const r = row(page, 'webView2Runtime');
  await r.getByRole('button', { name: /^Install latest/ }).click();
  await expect(r.getByRole('alert')).toHaveText(OFFLINE);
  const retry = r.getByRole('button', { name: /^Retry/ });
  await expect(retry).toBeVisible();
  await expect(page.locator('#continue')).toBeDisabled();
  await retry.click();
  await expect(page.locator('#continue')).toBeEnabled();
  expect((await calls(page, 'precheck_fix')).map((c) => c.args.id)).toEqual(['webView2Runtime', 'webView2Runtime']);
  await expect(page.locator('#precheck [role=alert]').filter({ hasText: 'Check the network' })).toHaveCount(0);
});

test('P5: Check again clears a row error', async ({ page }) => {
  await boot(page, { firstLaunch: true, platform: 'win', precheck: 'blocking', precheckFixError: { webView2Runtime: OFFLINE } });
  const r = row(page, 'webView2Runtime');
  await r.getByRole('button', { name: /^Install latest/ }).click();
  await expect(r.getByRole('alert')).toBeVisible();
  await page.click('#again');
  await expect(r.getByRole('alert')).toHaveCount(0);
  await expect(r.getByRole('button', { name: /^Install latest/ })).toBeVisible();
});

// ★ P13: the fix note stays until the next action (WCAG 2.2.1).
test('P13: the fix note is still there after 6 s and goes on Check again', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheck: 'blocking' });
  await page.locator('#precheck').getByRole('button', { name: /^Open Settings/ }).click();
  const n = row(page, 'screenRecordingPermission').locator('.fixnote');
  await expect(n).toHaveText('Opened System Settings.');
  await page.waitForTimeout(6000);
  await expect(n).toBeVisible();
  await page.click('#again');
  await expect(row(page, 'screenRecordingPermission').locator('.fixnote')).toHaveCount(0);
});

// ★ P24: focus stays on the row after a fix redraws it.
test('P24: after a fix with the keyboard, focus is on the same row’s next button', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheck: 'blocking' });
  const open = page.locator('#precheck').getByRole('button', { name: /^Open Settings/ });
  await open.focus();
  await page.keyboard.press('Enter');
  await expect(row(page, 'screenRecordingPermission').getByRole('button', { name: /^Restart/ })).toBeVisible();
  const focused = await page.evaluate(() => ({
    row: document.activeElement?.closest('li.row')?.dataset.id ?? null,
    text: document.activeElement?.textContent,
  }));
  expect(focused).toEqual({ row: 'screenRecordingPermission', text: 'Restart Testmate QA Evidence' });
});

test('P24: when the fixed row passes, focus moves to Let’s go', async ({ page }) => {
  await boot(page, { firstLaunch: true, platform: 'win', precheck: 'blocking' });
  await row(page, 'webView2Runtime').getByRole('button', { name: /^Install latest/ }).focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#continue')).toBeEnabled();
  await expect(page.locator('#continue')).toBeFocused();
});

// ★ P18 + N1: a folder that cannot be written has one button, Choose folder…
// (the probe already tried to create it, so Create folder would only fail again).
const DENIED = { outputFolderWritable: { state: 'missing', detail: '/Volumes/Old/Evidence cannot be written: Permission denied (os error 13)' } };

test('P18 N1: folder not writable → Choose folder… is the main button; it saves the folder and the row passes', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: DENIED });
  const r = row(page, 'outputFolderWritable');
  await expect(page.locator('#continue')).toBeDisabled();
  await expect(r.locator('.fix-main')).toHaveText('Choose folder…');
  await expect(r.locator('.fix-main')).toHaveClass(/primary/);
  await expect(r.getByRole('button', { name: /^Create folder/ })).toHaveCount(0);
  await r.getByRole('button', { name: /^Choose folder…/ }).click();
  expect(await calls(page, 'precheck_fix')).toEqual([{ cmd: 'precheck_fix', args: { id: 'outputFolderWritable' } }]);
  await expect(page.locator('#continue')).toBeEnabled();
  await expect(r).toContainText('/Users/demo/Evidence');
  await expect(r.locator('.fixnote')).toHaveText('Reports now go to /Users/demo/Evidence.');
});

test('P18: Cancel in the folder picker changes nothing', async ({ page }) => {
  await boot(page, { firstLaunch: true, pickCancel: true, precheckStatus: DENIED });
  const r = row(page, 'outputFolderWritable');
  await r.getByRole('button', { name: /^Choose folder…/ }).click();
  await expect(r.getByRole('button', { name: /^Choose folder…/ })).toBeVisible();
  await expect(r.locator('.fixnote, [role=alert]')).toHaveCount(0);
  await expect(page.locator('#continue')).toBeDisabled();
});

test('N5: a drive that is not connected says so on the folder row', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: { outputFolderWritable: { state: 'missing', detail: 'The drive for /Volumes/Team/Evidence is not connected. Connect it, or choose another folder.' } } });
  const r = row(page, 'outputFolderWritable');
  await expect(r).toContainText('is not connected');
  await expect(r.getByRole('button', { name: /^Choose folder…/ })).toBeVisible();
});

test('P18: a failed save from the picker shows on the row with Retry', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: DENIED, precheckFixError: { outputFolderWritable: 'outputDir: Choose a folder with the folder picker.' } });
  const r = row(page, 'outputFolderWritable');
  await r.getByRole('button', { name: /^Choose folder…/ }).click();
  await expect(r.getByRole('alert')).toHaveText('outputDir: Choose a folder with the folder picker.');
  await expect(r.getByRole('button', { name: /^Retry/ })).toBeVisible();
});

// ★ N3: a re-check that fails keeps the last good state and shows plain text.
test('N3: a failed re-check after "all set" keeps Let’s go and never shows the internal error', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: LOW_DISK, precheckRunFailAfter: 1 });
  await expect(page.locator('#continue')).toBeEnabled();
  await page.click('#again');
  await expect(page.locator('#banner')).toHaveText('Couldn’t check again. Try Check again.');
  await expect(page.locator('#pc-title')).toHaveText("You're all set to capture");
  await expect(page.locator('#continue')).toBeEnabled();
  await expect(page.locator('#precheck')).not.toContainText('panicked');
});

test('N3: a first run that fails shows the plain could-not-run state', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckRunFailAfter: 0 });
  await expect(page.locator('#banner')).toHaveText('The pre-check could not run. Try Check again.');
  await expect(page.locator('#continue')).toBeDisabled();
  await expect(page.locator('#precheck')).not.toContainText('panicked');
});

// ★ N2: on the all-set card, Tab goes top to bottom.
test('N2: Tab order on the all-set card follows the screen (Let’s go before the details)', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: LOW_DISK });
  await page.click('#pc-toggle');
  await page.locator('#pc-title').focus();
  const ys = [];
  // One pass through the screen: stop when focus comes back round.
  await page.evaluate(() => { window.__seen = new Set(); });
  for (let i = 0; i < 12; i++) {
    await page.keyboard.press('Tab');
    const y = await page.evaluate(() => {
      const e = document.activeElement;
      if (!e || !e.closest('#precheck')) return null;
      if (window.__seen.has(e)) return 'again';
      window.__seen.add(e);
      return e.getBoundingClientRect().top + window.scrollY;
    });
    if (y === 'again') break;
    if (y !== null) ys.push(Math.round(y));
  }
  expect(ys.length).toBeGreaterThan(3);
  expect(ys).toEqual([...ys].sort((a, b) => a - b));
});

// ★ N4: one action at a time; focus stays on the pressed button.
test('N4: during a slow fix the other actions wait, and focus returns to the pressed button', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheck: 'blocking', precheckFixDelayMs: 800 });
  const r = row(page, 'screenRecordingPermission');
  await r.getByRole('button', { name: /^Open Settings/ }).click();
  await expect(r.getByRole('button', { name: /^Reset permission/ })).toBeVisible();
  const reset = r.getByRole('button', { name: /^Reset permission/ });
  await reset.focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#again')).toBeDisabled();
  await expect(r.locator('.fix-main')).toBeDisabled();
  await expect(r.locator('.fix-second')).toHaveAttribute('aria-busy', 'true');
  await expect(r.locator('.fix-second')).toBeFocused();
  await expect(page.locator('#again')).toBeEnabled();
  await expect(r.locator('.fix-second')).not.toHaveAttribute('aria-busy', 'true');
  await expect(r.locator('.fix-second')).toBeFocused();
  expect((await calls(page, 'precheck_fix')).length).toBe(2);
});

test('N4: a double click on a fix sends one precheck_fix', async ({ page }) => {
  await boot(page, { firstLaunch: true, platform: 'win', precheck: 'blocking', precheckFixDelayMs: 300 });
  await row(page, 'webView2Runtime').getByRole('button', { name: /^Install latest/ }).dblclick();
  await expect(page.locator('#continue')).toBeEnabled();
  expect((await calls(page, 'precheck_fix')).length).toBe(1);
});

// ★ P10: Let's go does not probe again through app_state.
test('P10: Let’s go opens Home without another app_state call', async ({ page }) => {
  await boot(page, { firstLaunch: true });
  await page.click('#continue');
  await expectOnly(page, 'home');
  expect((await calls(page, 'app_state')).length).toBe(1);
  expect((await calls(page, 'precheck_passed')).length).toBe(1);
});

// ★ P6: low disk opens the OS storage settings (no help page that does not exist).
test('P6: low disk offers Free up space, which opens the storage settings', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: LOW_DISK });
  await page.click('#pc-toggle');
  await row(page, 'diskSpace').getByRole('button', { name: /^Free up space/ }).click();
  expect(await calls(page, 'precheck_fix')).toEqual([{ cmd: 'precheck_fix', args: { id: 'diskSpace' } }]);
  await expect(row(page, 'diskSpace').locator('.fixnote')).toHaveText('Opened the storage settings.');
});

// ★ P20: the dark tick meets 3:1 (WCAG 1.4.11).
test('P20: dark theme tick icon has at least 3:1 contrast', async ({ page }) => {
  await boot(page, { firstLaunch: true, settings: { theme: 'dark' } });
  await expect(page.locator('#pc-check')).toBeVisible();
  const ratio = await page.evaluate(() => window.__contrast(document.getElementById('pc-check')));
  expect(ratio).toBeGreaterThanOrEqual(3);
});

// ★ P3: the hotkey row opens Settings → Capture (Hotkeys); Back returns to the pre-check.
test('P3: Change keys opens the Hotkeys settings and Back returns to the pre-check', async ({ page }) => {
  await boot(page, { firstLaunch: true, hotkeyConflict: ['F9'] });
  await page.click('#pc-toggle');
  const r = row(page, 'hotkeysFree');
  await expect(r).toContainText('In use by another app: Region ⇧⌘F9');
  await r.getByRole('button', { name: /^Change keys/ }).click();
  await expectOnly(page, 'settings');
  await expect(page.locator('#tab-capture')).toHaveAttribute('aria-selected', 'true');
  expect(await calls(page, 'precheck_fix')).toEqual([]);
  await page.click('#settings-back');
  await expectOnly(page, 'precheck');
});

// ★ P6: help-only rows get a "How to fix" button.
test('P6: OS too old shows How to fix, which opens the help page', async ({ page }) => {
  await boot(page, { firstLaunch: true, precheckStatus: { osVersion: { state: 'outdated', found: 'macOS 12.7', minimum: 'macOS 13.0' } } });
  const r = row(page, 'osVersion');
  await expect(page.locator('#fix-box')).toBeVisible();
  await r.getByRole('button', { name: /^How to fix/ }).click();
  expect(await calls(page, 'precheck_fix')).toEqual([{ cmd: 'precheck_fix', args: { id: 'osVersion' } }]);
  await expect(r.locator('.fixnote')).toHaveText('Opened the help page.');
});

// ★ P11: verb labels.
test('P11: buttons say what they do: Register, Get Chrome, Change keys', async ({ page }) => {
  await boot(page, {
    firstLaunch: true,
    hotkeyConflict: ['F9'],
    precheckStatus: {
      nativeHostRegistered: { state: 'needsAction', detail: 'Not registered for this copy of the app. Fix registers it for Chrome and Edge.' },
      supportedBrowser: { state: 'missing', detail: 'Neither Chrome nor Edge was found. API evidence needs one of them.' },
    },
  });
  await page.click('#pc-toggle');
  await expect(row(page, 'nativeHostRegistered').getByRole('button', { name: /^Register/ })).toBeVisible();
  await expect(row(page, 'hotkeysFree').getByRole('button', { name: /^Change keys/ })).toBeVisible();
  await expect(row(page, 'supportedBrowser').getByRole('button', { name: /^Get Chrome/ })).toBeVisible();
});

// ★ P7: dark theme primary button text meets WCAG 1.4.3 (4.5:1).
test('P7: dark theme Let’s go button has at least 4.5:1 contrast', async ({ page }) => {
  await boot(page, { firstLaunch: true, settings: { theme: 'dark' } });
  await expect(page.locator('#continue')).toBeEnabled();
  const ratio = await page.evaluate(() => window.__contrast(document.getElementById('continue')));
  expect(ratio).toBeGreaterThanOrEqual(4.5);
});

// ★ P9: at the minimum window width the Required/Recommended label stays.
test('P9: at 720 px the need label is visible on each row', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 680 });
  await boot(page, { firstLaunch: true, precheck: 'blocking' });
  await expect(row(page, 'screenRecordingPermission').locator('.need')).toBeVisible();
  await expect(row(page, 'screenRecordingPermission').locator('.need')).toHaveText('Required');
});

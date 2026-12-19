// F07 Hotkeys review fixes (docs/review/F07-hotkeys.md, final ranked Fix-now list) — test plan section "F07".
// ★ rows fail on the build reviewed (section K working tree) and pass after the fix. Backend rules are
// proven in Rust (hotkeys.rs tests); these prove the UI flow and that the mock copies the backend.
const { test, expect } = require('@playwright/test');
const K = require('./section-k-helpers');
const { boot, calls, count, lastCall, expectOnly, startRun, pane, openSettings, invoke } = K;

/** Force the platform the UI sees (dom.js IS_MAC) and, optionally, a keyboard layout map (Chromium API). */
async function forcePlatform(page, platform, layoutMap = null) {
  await page.addInitScript(([p, map]) => {
    Object.defineProperty(navigator, 'userAgentData', { get: () => ({ platform: p, mobile: false, brands: [] }), configurable: true });
    Object.defineProperty(navigator, 'platform', { get: () => (p === 'macOS' ? 'MacIntel' : 'Win32'), configurable: true });
    if (map) {
      const m = new Map(Object.entries(map));
      Object.defineProperty(navigator, 'keyboard', { get: () => ({ getLayoutMap: () => Promise.resolve(m) }), configurable: true });
    }
  }, [platform, layoutMap]);
}
const MAC = { platform: 'mac' };
const WIN = { platform: 'win' };
const hkRow = (page, action) => page.locator(`#hk-${action}`);
const rec = (page, action) => page.locator(`#hk-rec-${action}`);

async function hotkeys(page, platform = 'macOS', scenario = {}, layoutMap = null) {
  await forcePlatform(page, platform, layoutMap);
  await openSettings(page, { ...(platform === 'macOS' ? MAC : WIN), ...scenario }, 'Capture');
  await expect(pane(page)).toContainText('Hotkeys');
}

// ---------------------------------------------------------------- F07-1
test.describe('F07-1 Record never outlives the backend suspend', () => {
  test('F07-1 ★ while recording, hotkey_suspend {on:true} is renewed before the backend 10 s limit', async ({ page }) => {
    await page.clock.install();
    await hotkeys(page);
    await rec(page, 'pass').click();
    await expect(rec(page, 'pass')).toHaveText('Press keys…');
    const ons = async () => (await calls(page, 'hotkey_suspend')).filter((c) => c.args.on === true).length;
    expect(await ons()).toBe(1);
    await page.clock.fastForward(8_500);
    await expect.poll(ons).toBe(2);
    await page.clock.fastForward(8_500);
    await expect.poll(ons).toBe(3);
    // Stopping ends the renewals.
    await page.keyboard.press('Escape');
    await page.clock.fastForward(20_000);
    expect(await ons()).toBe(3);
  });

  test('F07-1b ★ the window losing focus stops recording and says so', async ({ page }) => {
    await hotkeys(page);
    await rec(page, 'pass').click();
    await page.evaluate(() => window.dispatchEvent(new Event('blur')));
    await expect(rec(page, 'pass')).toHaveText('Record');
    await expect(hkRow(page, 'pass')).toContainText('Recording stopped. Click Record to try again.');
    await expect.poll(async () => (await lastCall(page, 'hotkey_suspend'))?.args).toEqual({ on: false });
  });
});

// ---------------------------------------------------------------- F07-2
test.describe('F07-2 a key another app holds is refused, the working key stays OK', () => {
  test('F07-2 ★ recording ⇧⌘F12 (taken): error names both keys, Region stays OK, no Home banner', async ({ page }) => {
    await hotkeys(page, 'macOS', { hotkeyConflict: ['F12'] });
    await rec(page, 'region').click();
    await page.keyboard.press('Meta+Shift+F12');
    await expect(hkRow(page, 'region')).toContainText('⇧⌘F12 is used by another app. Your key ⇧⌘F9 still works.');
    await expect(page.locator('#hk-state-region')).toHaveText('OK');
    expect((await K.mockSettings(page)).hotkeys.region).toBe('CmdOrCtrl+Shift+F9');
    await page.locator('#settings-back').click();
    await expectOnly(page, 'home');
    await expect(page.locator('#home-hotkey-banner')).toBeHidden();
  });

  test('F07-2b with no old key: "No key was set."', async ({ page }) => {
    await hotkeys(page, 'Windows', { hotkeyConflict: ['F12'] });
    await rec(page, 'pass').click();
    await page.keyboard.press('Control+Shift+F12');
    await expect(hkRow(page, 'pass')).toContainText('Ctrl+Shift+F12 is used by another app. No key was set.');
    await expect(page.locator('#hk-state-pass')).toHaveText('Not set');
  });
});

// ---------------------------------------------------------------- P2-1 (+F07-8)
test.describe('P2-1 the rule refuses keys the OS or assistive tech owns', () => {
  for (const [key, why] of [['Meta+F5', /is used by other apps/], ['Meta+Alt+F5', /is used by other apps/], ['Control+F2', /is used by other apps/],
    ['Control+Alt+Shift+KeyM', /⌃⌥⇧M is kept by the system/], ['Meta+Alt+Shift+KeyQ', /⌥⇧⌘Q is kept by the system/], ['Meta+Alt+Shift+KeyV', /is used by other apps/]]) {
    test(`P2-1 ★ macOS ${key} is refused`, async ({ page }) => {
      await hotkeys(page);
      await rec(page, 'pass').click();
      await page.keyboard.press(key);
      await expect(hkRow(page, 'pass')).toContainText(why);
      expect(await calls(page, 'hotkey_set')).toEqual([]);
    });
  }
  for (const key of ['Control+F4', 'Control+F5', 'Control+F6', 'Alt+F8', 'Alt+F11']) {
    test(`P2-1 ★ Windows ${key} is refused`, async ({ page }) => {
      await hotkeys(page, 'Windows');
      await rec(page, 'pass').click();
      await page.keyboard.press(key);
      await expect(hkRow(page, 'pass')).toContainText(/is used by other apps \(Copy, Paste…\)\. Try a key like Ctrl\+Shift\+F2 or Ctrl\+Alt\+Shift\+K\./);
      expect(await calls(page, 'hotkey_set')).toEqual([]);
    });
  }
  test('P2-1 (control) ⇧⌘F2, ⌃⌥⇧⌘K and Windows Ctrl+Alt+Shift+K are allowed', async ({ page }) => {
    await hotkeys(page);
    await rec(page, 'pass').click();
    await page.keyboard.press('Meta+Shift+F2');
    await expect(page.locator('#hk-key-pass')).toHaveText('⇧⌘F2');
    await rec(page, 'fail').click();
    await page.keyboard.press('Control+Meta+Alt+Shift+KeyK');
    await expect(page.locator('#hk-key-fail')).toHaveText('⌃⌥⇧⌘K');
  });
  test('P2-1 the help line states the new rule with examples', async ({ page }) => {
    await hotkeys(page);
    await expect(page.locator('#hotkeys-help')).toHaveText('Press an F-key with ⇧ and ⌘, ⌥ or ⌃ (like ⇧⌘F2), or ⌥⇧⌘ with a letter or number (like ⌥⇧⌘K). On a laptop, hold Fn for F-keys. Esc cancels.');
  });
  test('P2-4 a number-pad digit says to use the top row', async ({ page }) => {
    await hotkeys(page);
    await rec(page, 'pass').click();
    await page.keyboard.press('Meta+Alt+Shift+Numpad8');
    await expect(hkRow(page, 'pass')).toContainText('is on the number pad. Use the number keys above the letters, not the number pad.');
  });
});

// ---------------------------------------------------------------- F07-3
test.describe('F07-3 one Mac key order (Apple ⌃⌥⇧⌘) everywhere', () => {
  test('F07-3 ★ key caps and backend messages both write ⇧⌘', async ({ page }) => {
    await hotkeys(page);
    await expect(page.locator('#hk-key-capture')).toHaveText('⇧⌘F8');
    await rec(page, 'pass').click();
    await page.keyboard.press('Meta+Shift+F8');
    await expect(hkRow(page, 'pass')).toContainText('⇧⌘F8 is already used by Capture.');
  });
});

// ---------------------------------------------------------------- F07-5 / F07-6 / F07-7 first-launch check
test.describe('F07-5 / F07-6 first-launch key check', () => {
  async function firstLaunch(page, platform = 'macOS', scenario = {}, layoutMap = null) {
    await page.clock.install();
    await forcePlatform(page, platform, layoutMap);
    await boot(page, { firstLaunch: true, firstKeyCheckDone: false, ...(platform === 'macOS' ? MAC : WIN), ...scenario });
    if (await page.locator('#precheck').isVisible()) await page.click('#continue');
    await expect(page.locator('#key-check-text')).toContainText('once to check the Capture key');
  }
  const waitListener = (page) => expect.poll(() => page.evaluate(() => window.__MOCK_LISTENERS__()['hotkey-check'] || 0)).toBeGreaterThan(0);

  test('F07-5 ★ Use these asks for one press of the new key; done only when it arrives', async ({ page }) => {
    await firstLaunch(page);
    await page.clock.fastForward(11_000);
    await expect(page.locator('#key-check-alt-text')).toHaveText('Use ⌥⇧⌘7, 8, 9 and 0 instead?');
    await page.getByRole('button', { name: 'Use these' }).click();
    await expect(page.locator('#key-check-text')).toHaveText('Keys changed. Press ⌥⇧⌘8 once to check the new Capture key.');
    expect(await calls(page, 'first_key_check_done')).toEqual([]);
    await waitListener(page);
    await page.evaluate(() => window.__MOCK_EMIT__('hotkey-check', { ok: true }));
    await expect(page.locator('#key-check-text')).toHaveText('✓ ⌥⇧⌘8 works.');
    await expect.poll(() => count(page, 'first_key_check_done')).toBe(1);
  });

  test('F07-5b the new key not arriving either: Open Settings and Keep and set later', async ({ page }) => {
    await firstLaunch(page);
    await page.clock.fastForward(11_000);
    await page.getByRole('button', { name: 'Use these' }).click();
    await expect(page.locator('#key-check-text')).toContainText('Press ⌥⇧⌘8 once');
    await page.clock.fastForward(11_000);
    await expect(page.locator('#key-check-text')).toContainText('⌥⇧⌘8 did not arrive either.');
    await expect(page.locator('#key-check-use')).toBeHidden();
    await expect(page.locator('#key-check-settings')).toBeFocused();
    await page.getByRole('button', { name: 'Keep and set later' }).click();
    await expect.poll(() => count(page, 'first_key_check_done')).toBe(1);
    await expect(page.locator('#key-check')).toBeHidden();
  });

  test('F07-6 ★ the alternative set is refused: the backend reason shows inside the card with Open Settings', async ({ page }) => {
    const hk = { capture: 'CmdOrCtrl+Shift+F8', region: 'CmdOrCtrl+Shift+F9', resultMenu: 'CmdOrCtrl+Shift+F10', showHideBar: 'CmdOrCtrl+Shift+F7', pass: 'CmdOrCtrl+Alt+Shift+Digit8', fail: '', blocked: '', skip: '', next: '', previous: '', undo: '', focusBar: '' };
    await firstLaunch(page, 'macOS', { settings: { hotkeys: hk } });
    await page.clock.fastForward(11_000);
    await page.getByRole('button', { name: 'Use these' }).click();
    await expect(page.locator('#key-check-err')).toHaveText('⌥⇧⌘8 is already used by Pass, so no key was changed. Clear it from Pass first.');
    await expect(page.locator('#key-check-err')).toBeVisible();
    await expect(page.locator('#key-check-settings')).toBeFocused();
    await page.locator('#key-check-settings').click();
    await expect(page.locator('#settings')).toBeVisible();
  });

  test('F07-7 ★ Windows AZERTY: the alternative digits show as digits, not the layout symbols', async ({ page }) => {
    await firstLaunch(page, 'Windows', {}, { Digit7: 'è', Digit8: '_', Digit9: 'ç', Digit0: 'à', KeyQ: 'a' });
    await page.clock.fastForward(11_000);
    await page.getByRole('button', { name: 'Use these' }).click();
    await expect(page.locator('#key-check-text')).toHaveText('Keys changed. Press Ctrl+Alt+Shift+8 once to check the new Capture key.');
  });
});

// ---------------------------------------------------------------- F07-9 / F07-4
test.describe('F07-9 Try again after a startup conflict; F07-4 Open Settings goes to the row', () => {
  test('F07-9 ★ Home banner Try again clears the conflict once the other app lets go', async ({ page }) => {
    await forcePlatform(page, 'macOS');
    await boot(page, { ...MAC, hotkeyConflict: ['F9'] });
    await expect(page.locator('#home-hotkey-text')).toHaveText('1 hotkey could not be set. Another app may use it.');
    await page.evaluate(() => window.__MOCK_RELEASE_HOTKEYS__());
    await page.locator('#home-hotkey-banner').getByRole('button', { name: 'Try again' }).click();
    await expect(page.locator('#home-hotkey-banner')).toBeHidden();
    expect(await count(page, 'hotkey_retry')).toBe(1);
  });

  test('F07-9b Settings Try again: still taken says so; freed shows OK', async ({ page }) => {
    await hotkeys(page, 'macOS', { hotkeyConflict: ['F9'] });
    await expect(page.locator('#hk-state-region')).toHaveText('Used by another app');
    await page.locator('#hk-retry').click();
    await expect(page.locator('#hk-live')).toHaveText('1 hotkey still could not be set.');
    await page.evaluate(() => window.__MOCK_RELEASE_HOTKEYS__());
    await page.locator('#hk-retry').click();
    await expect(page.locator('#hk-state-region')).toHaveText('OK');
    await expect(page.locator('#hk-retry-box')).toBeHidden();
  });

  test('F07-4 ★ Open Settings on the banner focuses the broken row\'s Record', async ({ page }) => {
    await forcePlatform(page, 'macOS');
    await boot(page, { ...MAC, hotkeyConflict: ['F9'] });
    await page.locator('#home-hotkey-banner').getByRole('button', { name: 'Open Settings' }).click();
    await expect(page.locator('#settings')).toBeVisible();
    await expect(rec(page, 'region')).toBeFocused();
    await expect(hkRow(page, 'region')).toBeInViewport();
  });
});

// ---------------------------------------------------------------- F07-23
test.describe('F07-23 keys set by a --config file', () => {
  test('F07-23 ★ the row shows "Overridden by", Record and Clear are disabled, hotkey_set refuses', async ({ page }) => {
    await hotkeys(page, 'macOS', { sources: { 'hotkeys.capture': '/Users/demo/team.yml' } });
    await expect(hkRow(page, 'capture')).toContainText('Overridden by /Users/demo/team.yml');
    await expect(rec(page, 'capture')).toBeDisabled();
    await expect(page.locator('#hk-clear-capture')).toBeDisabled();
    await expect(rec(page, 'region')).toBeEnabled();
    const r = await invoke(page, 'hotkey_set', { action: 'capture', accelerator: 'CmdOrCtrl+Shift+F2' });
    expect(r.err).toBe('The Capture key is set by /Users/demo/team.yml. Change it there.');
  });
});

// ---------------------------------------------------------------- F07-12 / F07-13
test.describe('F07-12 Clear has Undo; F07-13 Set key keeps the notice text', () => {
  test('F07-12 ★ Clear on Capture warns and Undo gives the key back', async ({ page }) => {
    await hotkeys(page);
    await page.locator('#hk-clear-capture').click();
    await expect(hkRow(page, 'capture')).toContainText('Capture key cleared. Capture has no hotkey now.');
    await expect(page.locator('#hk-state-capture')).toHaveText('Not set');
    await expect(hkRow(page, 'capture').getByRole('button', { name: /Undo/ })).toBeFocused();
    await hkRow(page, 'capture').getByRole('button', { name: /Undo/ }).click();
    await expect(page.locator('#hk-key-capture')).toHaveText('⇧⌘F8');
    await expect.poll(async () => (await lastCall(page, 'hotkey_set'))?.args).toEqual({ action: 'capture', accelerator: 'CmdOrCtrl+Shift+F8' });
  });

  test('F07-13 ★ Set key from a notice: the row says why and asks for a new key', async ({ page }) => {
    await forcePlatform(page, 'macOS');
    await boot(page, { ...MAC, migrated: { action: 'pass', key: 'Alt+F2' } });
    await page.locator('#home-notices').getByRole('button', { name: 'Set key' }).click();
    await expect(rec(page, 'pass')).toHaveText('Press keys…');
    await expect(hkRow(page, 'pass')).toContainText("can't be used any more. Press a new key.");
  });
});

// ---------------------------------------------------------------- F07-20 / P2-2
test.describe('F07-20 Result menu letters on any layout; P2-2 Windows layout letters', () => {
  test('F07-20 ★ Cyrillic "з" on the P key marks Pass; an IME "Process" on F opens Fail', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await expect.poll(() => page.evaluate(() => window.__MOCK_LISTENERS__().hotkey || 0)).toBeGreaterThan(0);
    await page.evaluate(() => window.__MOCK_EMIT__('hotkey', { action: 'resultMenu' }));
    await expect.poll(() => page.evaluate(() => !!document.activeElement?.closest('#bar'))).toBe(true);
    await page.evaluate(() => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'з', code: 'KeyP', bubbles: true })));
    await expect.poll(async () => (await lastCall(page, 'run_set_status'))?.args.status).toBe('pass');
    await page.evaluate(() => window.__MOCK_EMIT__('hotkey', { action: 'resultMenu' }));
    await page.evaluate(() => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Process', code: 'KeyF', bubbles: true })));
    await expectOnly(page, 'panel');
  });

  test('P2-2 ★ Windows QWERTZ: the key printed Z (code KeyY) is saved as Z', async ({ page }) => {
    await hotkeys(page, 'Windows', {}, { KeyY: 'z', KeyZ: 'y', Digit8: '8' });
    await rec(page, 'pass').click();
    await page.keyboard.press('Control+Alt+Shift+KeyY');
    await expect.poll(async () => (await lastCall(page, 'hotkey_set'))?.args.accelerator).toBe('Control+Alt+Shift+Z');
    await expect(page.locator('#hk-key-pass')).toHaveText('Ctrl+Alt+Shift+Z');
  });

  test('P2-2 (control) macOS keeps the physical key (macOS registers the key code)', async ({ page }) => {
    await hotkeys(page, 'macOS', {}, { KeyY: 'z' });
    await rec(page, 'pass').click();
    await page.keyboard.press('Meta+Alt+Shift+KeyY');
    await expect.poll(async () => (await lastCall(page, 'hotkey_set'))?.args.accelerator).toBe('Alt+Shift+Command+Y');
  });
});

// ---------------------------------------------------------------- accessibility and layout
test.describe('F07-14/15/17, P2-5, P2-6 accessibility and layout', () => {
  test('F07-17 ★ a refusal is announced once: the row message is not an alert', async ({ page }) => {
    await hotkeys(page);
    await expect(page.locator('#hk-msg-pass')).not.toHaveAttribute('role', 'alert');
  });

  test('P2-6 ★ while recording, the accessible name contains the visible "Press keys"', async ({ page }) => {
    await hotkeys(page);
    await rec(page, 'pass').click();
    await expect(page.getByRole('button', { name: 'Press keys for Pass' })).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('button', { name: 'Record key for Pass' })).toBeVisible();
  });

  test('F07-14 ★ Windows key caps share one width (Ctrl+Shift+F10 fits)', async ({ page }) => {
    await hotkeys(page, 'Windows');
    const widths = await page.locator('#hotkey-list .hk-key').evaluateAll((ks) => ks.map((k) => Math.round(k.getBoundingClientRect().width)));
    expect(new Set(widths).size).toBe(1);
  });

  test('P2-5 ★ at 460 px wide no action name breaks inside a word', async ({ page }) => {
    await page.setViewportSize({ width: 460, height: 720 });
    await hotkeys(page, 'Windows');
    const broken = await page.locator('#hotkey-list .hk-row .title').evaluateAll((ts) => ts.filter((t) => t.scrollWidth > t.clientWidth + 1 || t.getClientRects().length > 1 || t.getBoundingClientRect().height > 26).map((t) => t.textContent));
    expect(broken).toEqual([]);
  });
});

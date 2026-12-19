// Section K E1/E2/E5 + K-R3 UX 2: the UI shows the backend's settings notices and their actions.
// The rules themselves (drop one key, .bak, first action keeps a duplicate key) are Rust tests (E1-1, E2-2, E5-1).
const { test, expect } = require('@playwright/test');
const K = require('./section-k-helpers');
const { boot, lastCall, openSettings, pane, invoke } = K;
// The alternative-key set (7, 8, 9, 0) is covered by KC-03 in jira-hotkeys-config.spec.js.

const N = {
  dropped: { id: 'n1', kind: 'dropped', text: 'Theme in /Users/demo/.testmate/settings.yml, line 4, wasn\'t valid, so the default is used. A copy is in /Users/demo/.testmate/settings.yml.2026-12-19T0805.bak.', actions: [{ id: 'remove', label: 'Remove it' }, { id: 'show', label: 'Show file' }] },
  hkDup: { id: 'n2', kind: 'hkDup', action: 'pass', text: 'Pass and Capture had the same key (⌘⇧F8). Capture keeps it.', actions: [{ id: 'setKey', label: 'Set a key for Pass' }] },
  hkMigrated: { id: 'n3', kind: 'hkMigrated', action: 'pass', text: 'Your key for Pass (⌘P) can\'t be used any more.', actions: [{ id: 'setKey', label: 'Set key' }] },
  queueLost: { id: 'n4', kind: 'queueLost', text: '2 queued uploads couldn\'t be read. The runs are safe: upload them again from Recent runs.', actions: [] },
};

test.describe('Settings notices (contract SettingsView.notices)', () => {
  test('set.dropped: the notice text is shown as given, with Remove it and Show file', async ({ page }) => {
    await openSettings(page, { notices: [N.dropped] });
    await expect(page.getByText(N.dropped.text)).toBeVisible();
    await page.getByRole('button', { name: 'Remove it' }).click();
    await expect.poll(async () => (await lastCall(page, 'notice_action'))?.args).toEqual({ noticeId: 'n1', actionId: 'remove' });
  });

  test('hk.dup: "Set a key for Pass" opens Record on the Pass row', async ({ page }) => {
    await openSettings(page, { notices: [N.hkDup] });
    await page.getByRole('button', { name: 'Set a key for Pass' }).click();
    await expect.poll(async () => (await lastCall(page, 'hotkey_suspend'))?.args).toEqual({ on: true });
    await page.keyboard.press('Escape');
  });

  test('hk.migrated is never silent: Home shows it with Set key', async ({ page }) => {
    await boot(page, { notices: [N.hkMigrated] });
    await expect(page.getByText(/Your key for Pass .* can't be used any more\./)).toBeVisible();
    await expect(page.getByRole('button', { name: 'Set key' }).locator('visible=true')).toBeVisible();
  });

  test('e5.queue: the count notice shows on Home', async ({ page }) => {
    await boot(page, { notices: [N.queueLost] });
    await expect(page.getByText(N.queueLost.text)).toBeVisible();
  });

  test('cli.userOnly ★: personal keys a --config file tried to set are named on Home and in Settings, and OK dismisses', async ({ page }) => {
    const text = "/Users/demo/IT/team.yml (--config) can't change these personal settings: Hide Testmate from screenshots and screen sharing, Fixed region, Jira token type. Your own values are used; ask whoever manages that file to remove them.";
    await boot(page, { cliUserOnly: ['Hide Testmate from screenshots and screen sharing', 'Fixed region', 'Jira token type'] });
    const home = page.locator('#home-notices');
    await expect(home.getByText(text)).toBeVisible();
    await expect(home).not.toContainText('captureProtection');
    await openSettings(page, { cliUserOnly: ['Hide Testmate from screenshots and screen sharing', 'Fixed region', 'Jira token type'] });
    const list = page.locator('#settings-notices');
    await expect(list.getByText(text)).toBeVisible();
    await list.getByRole('button', { name: 'OK' }).click();
    await expect.poll(async () => (await lastCall(page, 'notice_action'))?.args).toEqual({ noticeId: 'cliUserOnly', actionId: 'dismiss' });
    await expect(list.getByText(text)).toBeHidden();
  });

  test('cli.unknown ★: a typo in a --config file is named as typed (5 names, then "and N more"), and OK dismisses', async ({ page }) => {
    const keys = ['formatPfd', 'a1', 'a2', 'a3', 'a4', 'a5', 'a6'];
    const text = "/Users/demo/IT/team.yml (--config) has settings Testmate doesn't know: formatPfd, a1, a2, a3, a4 and 2 more. Ask whoever manages that file to check the spelling.";
    await boot(page, { cliUnknown: keys });
    await expect(page.locator('#home-notices').getByText(text)).toBeVisible();
    await openSettings(page, { cliUnknown: keys });
    const list = page.locator('#settings-notices');
    await expect(list.getByText(text)).toBeVisible();
    await list.getByRole('button', { name: 'OK' }).click();
    await expect.poll(async () => (await lastCall(page, 'notice_action'))?.args).toEqual({ noticeId: 'cliUnknown', actionId: 'dismiss' });
    await expect(list.getByText(text)).toBeHidden();
  });

  test('project.unknown ★: a typo in a trusted project file shows on Home', async ({ page }) => {
    await boot(page, { projectUnknown: ['formatPfd'] });
    await expect(page.locator('#home-notices').getByText("The project settings file has settings Testmate doesn't know: formatPfd. Check the spelling.")).toBeVisible();
  });

  test('settings_set never carries a hotkeys patch from the UI', async ({ page }) => {
    await openSettings(page, {}, 'Capture');
    const r = await invoke(page, 'settings_set', { patch: { hotkeys: { pass: 'CmdOrCtrl+Shift+F8' } } });
    expect(r.err).toMatch(/Change keys in the Hotkeys list\.$/); // Rust: "hotkeys: Change keys in the Hotkeys list."
    const sets = await page.evaluate(() => window.__MOCK_CALLS__.filter((c) => c.cmd === 'settings_set' && c.args.patch && 'hotkeys' in c.args.patch).length);
    expect(sets).toBe(1); // only the one above
  });
});

test.describe('Settings → Jira bug project (K4, K-R3 UX 4)', () => {
  test('Bug project is optional and the Link type is a dropdown from link_types', async ({ page }) => {
    await openSettings(page, { jira: true }, 'Jira');
    const proj = pane(page).getByLabel(/Bug project/);
    await expect(proj).toBeVisible();
    await expect(proj).not.toHaveAttribute('required', /.*/);
    const lt = pane(page).getByLabel(/Link type/);
    await expect(lt).toBeVisible();
    await expect.poll(async () => (await K.calls(page, 'link_types')).length).toBeGreaterThan(0);
  });

  test('a lower-case bug project is saved in capitals', async ({ page }) => {
    await openSettings(page, { jira: true }, 'Jira');
    const proj = pane(page).getByLabel(/Bug project/);
    await proj.fill(' qa ');
    await proj.blur();
    await expect.poll(async () => (await K.mockSettings(page)).jiraBugProject).toBe('QA');
  });
});

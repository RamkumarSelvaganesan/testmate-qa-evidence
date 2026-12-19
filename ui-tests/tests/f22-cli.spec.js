// F22-2: a --config (team settings) file that can't be used is shown on Home and in Settings,
// with the absolute path and the truth (your own settings are used), never the user-file text.
// The text itself is built in Rust (prefs.rs cli_problem, ★ test a_missing_or_broken_cli_file_shows_on_home_f22_2).
const { test, expect } = require('@playwright/test');
const { boot, lastCall, openSettings } = require('./section-k-helpers');

const MISSING = "The team settings file /Library/Testmate/team.yml (--config) was not found. Team settings are not applied; your own settings are used.";

test.describe('F22 --config problems', () => {
  test('cli.configError ★: a missing team file shows on Home (amber), with OK only', async ({ page }) => {
    await boot(page, { cliConfigError: 'missing', cliPath: '/Library/Testmate/team.yml' });
    const row = page.locator('#home-notices li', { hasText: MISSING });
    await expect(row).toBeVisible();
    await expect(row).toHaveClass(/warn/);
    await expect(row.getByRole('button', { name: 'Show file' })).toHaveCount(0);
    await expect(page.locator('#home-notices')).not.toContainText('saving a change writes a fresh file');
  });

  test('cli.configError ★: a broken team file shows in Settings with Show file, and OK dismisses', async ({ page }) => {
    const err = '/Library/Testmate/team.yml line 2 could not be read: found a tab character. Its settings are not used.';
    await openSettings(page, { cliConfigError: err, cliPath: '/Library/Testmate/team.yml' });
    const list = page.locator('#settings-notices');
    const text = `The team settings file (--config) can't be used: ${err} Team settings are not applied; your own settings are used.`;
    await expect(list.getByText(text)).toBeVisible();
    await list.getByRole('button', { name: 'Show file' }).click();
    await expect.poll(async () => (await lastCall(page, 'notice_action'))?.args).toEqual({ noticeId: 'cliConfigError', actionId: 'showFile' });
    await list.getByRole('button', { name: 'OK' }).click();
    await expect.poll(async () => (await lastCall(page, 'notice_action'))?.args).toEqual({ noticeId: 'cliConfigError', actionId: 'dismiss' });
  });
});

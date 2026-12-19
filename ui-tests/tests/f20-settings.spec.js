// F20 Settings and testmate.yml fixes (docs/review/F20-settings.md, pass 2 Fix-now list).
// ★ = fails on the code before the fix. Backend rules (shared output folder, safe read,
// duplicate keys, run: block, --config notice dismissal per SHA, Reset hotkeys) are proved
// by Rust tests in crates/testmate-desktop/src/config.rs and prefs.rs.
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly } = require('./helpers');

const PATH = '/Users/demo/Test cases/testmate.yml';
const settingsScreen = (page) => page.locator('#settings');
const tab = (page, name) => settingsScreen(page).getByRole('tab', { name });
const trustDialog = (page) => page.getByRole('dialog').filter({ has: page.getByRole('button', { name: 'Trust this file' }) });
const banner = (page) => page.locator('#settings-project');

async function toSettings(page) {
  await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(settingsScreen(page)).toBeVisible();
}

/** Boot, open the case file (the project file loads), leave Run setup, open Settings. */
async function settingsAfterImport(page, scenario) {
  await boot(page, scenario);
  await expectOnly(page, 'home');
  await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('import_open'));
  await toSettings(page);
}

/** Slow one command down in the page (a real backend answers in ms, not 0). */
const slow = (page, cmd, ms) => page.evaluate(([c, d]) => {
  const inner = window.__TAURI_INTERNALS__.invoke;
  window.__TAURI_INTERNALS__.invoke = async (name, args, opts) => {
    if (name === c) await new Promise((r) => setTimeout(r, d));
    return inner(name, args, opts);
  };
}, [cmd, ms]);

test.describe('F20 Settings and testmate.yml', () => {
  test('F20-1 ★ a config error shows the backend text only, without the "writes a fresh file" suffix', async ({ page }) => {
    const text = '/Users/demo/Test cases/testmate.yml line 7 could not be read: expected a value. Its settings are not used.';
    await boot(page, { configError: text });
    await toSettings(page);
    await expect(page.locator('#settings-config-error')).toHaveText(text);
  });

  test('F20-2 ★ Esc on the trust dialog leaves the file "not used yet", with Decide…, and the next load asks again', async ({ page }) => {
    await boot(page, { projectConfig: 'untrusted' });
    await page.click('#open-cases');
    await expect(trustDialog(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(trustDialog(page)).toBeHidden();
    expect(await calls(page, 'project_config_trust')).toEqual([]);
    await page.click('#setup-back');
    await toSettings(page);
    await expect(page.locator('#settings-project-text')).toHaveText(`Project settings file not used yet: ${PATH}. You haven't decided whether to trust it.`);
    await expect(trustDialog(page)).toBeHidden(); // opening Settings does not nag
    await banner(page).getByRole('button', { name: 'Decide…' }).click();
    await expect(trustDialog(page)).toBeVisible();
    await page.keyboard.press('Escape');
    // Opening the case file again asks again.
    await page.click('#settings-back');
    await page.click('#open-cases');
    await expect(trustDialog(page)).toBeVisible();
  });

  test('F20-3 ★ the answer can be changed later: Stop using it, then Use this file… (through the dialog)', async ({ page }) => {
    await settingsAfterImport(page, { projectConfig: 'trusted' });
    await expect(page.locator('#settings-project-text')).toContainText('Project settings file in use');
    await banner(page).getByRole('button', { name: 'Stop using it' }).click();
    await expect.poll(async () => (await calls(page, 'project_config_trust')).pop()?.args).toEqual({ path: PATH, trust: false });
    await expect(page.locator('#settings-project-text')).toHaveText(`Project settings file ignored: ${PATH}. Its values are not used.`);
    await banner(page).getByRole('button', { name: 'Use this file…' }).click();
    const dlg = trustDialog(page);
    await expect(dlg).toBeVisible();
    await dlg.getByRole('button', { name: 'Trust this file' }).click();
    await expect.poll(async () => (await calls(page, 'project_config_trust')).pop()?.args).toEqual({ path: PATH, trust: true });
    await expect(page.locator('#settings-project-text')).toContainText('Project settings file in use');
    await expect(banner(page).getByRole('button', { name: 'Stop using it' })).toBeFocused();
  });

  test('F20-4 ★ a report folder set by the project file is marked, and Change… is disabled (Open folder stays)', async ({ page }) => {
    await settingsAfterImport(page, { projectConfig: 'trusted' });
    await tab(page, /Output and reports/).click();
    await expect(page.locator('#set-outdir')).toHaveText('/Users/demo/Shared QA evidence');
    await expect(page.locator('#pick-folder')).toBeDisabled();
    await expect(page.locator('#pick-folder').locator('xpath=ancestor::div[contains(@class,"f")][1]')).toContainText(`Overridden by ${PATH}`);
    await expect(page.locator('#open-outdir')).toBeEnabled();
    // Ignored again: the folder is the tester's own and Change… works.
    await banner(page).getByRole('button', { name: 'Stop using it' }).click();
    await expect(page.locator('#pick-folder')).toBeEnabled();
    await expect(page.locator('#set-outdir')).toHaveText('/Users/demo/Testmate QA Evidence Results');
  });

  test('F20-6 / P2-3 / P2-4 ★ the dialog lists what applies (report folder first, warning style); the text is behind Show file', async ({ page }) => {
    await boot(page, { projectConfig: 'untrusted' });
    await page.click('#open-cases');
    const dlg = trustDialog(page);
    await expect(dlg.locator('#trust-body')).toHaveText('This file came with your test cases. If you trust it, it can choose where reports are saved, what is captured, how reports look and the default environment in Run setup. Testmate remembers your answer until the file changes. You can change it later in Settings.');
    const rows = dlg.locator('#trust-changes li');
    await expect(rows).toHaveCount(2);
    await expect(rows.nth(0)).toHaveClass(/warn/);
    await expect(rows.nth(0).locator('.tc-label')).toHaveText('Save reports to');
    await expect(rows.nth(0).locator('.tc-value')).toHaveText('/Users/demo/Shared QA evidence');
    await expect(rows.nth(1)).toHaveText('What to capture' + 'Selected region');
    await expect(dlg.locator('#trust-contents')).toBeHidden();
    await dlg.getByText('Show file').click();
    await expect(dlg.locator('#trust-contents')).toBeVisible();
    await expect(dlg.locator('#trust-contents')).toContainText('outputDir: ~/Shared QA evidence');
    // The safe default keeps focus.
    await expect(dlg.getByRole('button', { name: 'Ignore it' })).toBeVisible();
  });

  test('F20-6 refused values and notes are listed too', async ({ page }) => {
    await boot(page, {
      projectConfig: 'untrusted',
      projectChanges: [
        { key: 'outputDir', label: 'Save reports to', value: 'Not used: a full path isn\'t allowed: use a folder that starts with ~/ or a folder inside the one that holds this file.', warn: true, refused: true },
        { key: 'stamp', label: 'Date and time stamp on report images', value: 'On', warn: false, refused: false, note: 'Your --config file sets this instead.' },
      ],
    });
    await page.click('#open-cases');
    const rows = trustDialog(page).locator('#trust-changes li');
    await expect(rows.nth(0)).toContainText('Not used: a full path isn\'t allowed');
    await expect(rows.nth(1).locator('.tc-note')).toHaveText('Your --config file sets this instead.');
  });

  test('P2-5 ★ a double-click on Trust this file sends one answer', async ({ page }) => {
    await boot(page, { projectConfig: 'untrusted' });
    await page.click('#open-cases');
    await slow(page, 'project_config_trust', 300);
    const dlg = trustDialog(page);
    await dlg.getByRole('button', { name: 'Trust this file' }).dblclick();
    await dlg.getByRole('button', { name: 'Ignore it' }).click({ force: true }).catch(() => {});
    await expect(dlg).toBeHidden();
    await page.waitForTimeout(400);
    const sent = (await calls(page, 'project_config_trust')).map((c) => c.args.trust);
    expect(sent).toEqual([true]);
  });

  test('P2-2 a project file that can\'t be read is named, and no trust dialog opens', async ({ page }) => {
    const err = `${PATH} is a link to another file, so its settings are not used.`;
    await boot(page, { projectConfig: 'untrusted', projectError: err });
    await page.click('#open-cases');
    await expectOnly(page, 'setup');
    await expect(trustDialog(page)).toHaveCount(0);
    await page.click('#setup-back');
    await toSettings(page);
    await expect(page.locator('#settings-config-error')).toHaveText(err);
    await expect(page.locator('#settings-project-text')).toContainText('Project settings file not used');
    await expect(page.locator('#settings-project-act')).toBeHidden();
  });

  test('F20-7 (labels come from Rust: ★ there) keys the project may not set are shown with Settings labels', async ({ page }) => {
    await settingsAfterImport(page, { projectConfig: 'trusted' });
    await expect(page.locator('#settings-project-ignored')).toHaveText('Ignored there (only your own settings can set them): Tester name, Jira site, Hotkeys');
  });

  test('F20-8 ★ the empty tester field says who reports will show', async ({ page }) => {
    await boot(page);
    await toSettings(page);
    await expect(settingsScreen(page).locator('input[data-key=tester]')).toHaveAttribute('placeholder', 'demo.tester (computer user)');
  });

  test('F20-9 / F20-14 ★ Reset says what it resets and keeps the Jira sign-in, like the backend', async ({ page }) => {
    await boot(page, { jira: true, settings: { tester: 'Asha' } });
    await toSettings(page);
    await page.click('#settings-reset');
    await expect(page.locator('#reset-q')).toHaveText('Reset every setting to its default, including hotkeys and your name? Jira sign-in, runs and reports are kept. Your old settings are saved as testmate.yml.bak.');
    await page.click('#reset-yes');
    await expect.poll(async () => (await page.evaluate(() => window.__MOCK_SETTINGS__())).tester).toBe('');
    const s = await page.evaluate(() => window.__MOCK_SETTINGS__());
    expect([s.useJira, s.jiraSite, s.jiraEmail]).toEqual([true, 'https://demo.atlassian.net', 'demo.tester@example.com']);
  });

  test('F20-11 ★ a report folder in a synced cloud folder shows a warning', async ({ page }) => {
    await boot(page, { settings: { outputDir: '/Users/demo/Library/CloudStorage/OneDrive-DemoStore/QA evidence' } });
    await toSettings(page);
    await tab(page, /Output and reports/).click();
    await expect(page.locator('#set-outdir-cloud')).toHaveText('This folder is synced by OneDrive. Reports may hold customer data: check that your team allows it there.');
  });

  test('F20-11 no warning for a local folder', async ({ page }) => {
    await boot(page);
    await toSettings(page);
    await tab(page, /Output and reports/).click();
    await expect(page.locator('#set-outdir-cloud')).toBeHidden();
  });

  test('F20-12 ★ typing the pattern at a human pace saves once, and leaving the field does not save it again', async ({ page }) => {
    await boot(page);
    await toSettings(page);
    await tab(page, /Output and reports/).click();
    const f = settingsScreen(page).getByLabel(/File name pattern/);
    await f.fill('{case}');
    await page.waitForTimeout(1000);
    const before = (await calls(page, 'settings_set')).length;
    for (const ch of '_{date}') {
      await f.press(ch === '{' ? 'Shift+BracketLeft' : ch === '}' ? 'Shift+BracketRight' : ch === '_' ? 'Shift+Minus' : ch);
      await page.waitForTimeout(450);
    }
    await page.waitForTimeout(900);
    await f.blur();
    await page.waitForTimeout(300);
    const sets = (await calls(page, 'settings_set')).slice(before);
    expect(sets.map((c) => c.args.patch.fileNamePattern)).toEqual(['{case}_{date}']);
    await expect(settingsScreen(page).locator('.field-error[data-for=fileNamePattern]')).toHaveText('');
  });

  test('F20-14 the mock refuses ":" in the pattern and accepts {env}, like Rust naming.rs', async ({ page }) => {
    await boot(page);
    await toSettings(page);
    await tab(page, /Output and reports/).click();
    const f = settingsScreen(page).getByLabel(/File name pattern/);
    await f.fill('{case}:{date}');
    await f.blur();
    await expect(settingsScreen(page).locator('.field-error[data-for=fileNamePattern]')).toHaveText("The pattern contains a character not allowed in file names: ':'.");
    await f.fill('{case}_{env}');
    await f.blur();
    await expect(page.locator('#set-preview')).toHaveText(/TC-014_https-demo\.store\.test\.docx$/);
  });

  test('F20-14 the mock merges a trusted project file into the view (Capture shows Selected region)', async ({ page }) => {
    await settingsAfterImport(page, { projectConfig: 'trusted' });
    await tab(page, 'Capture').click();
    await expect(settingsScreen(page).getByRole('radio', { name: 'Selected region' })).toBeChecked();
    await expect(settingsScreen(page).getByRole('radio', { name: 'Selected region' })).toBeDisabled();
  });

  test('F20-13 --config notices name the file and say who can fix it', async ({ page }) => {
    await boot(page, { cliUnknown: ['formatPfd'], cliPath: '/Library/Testmate/team.yml' });
    await expect(page.locator('#home-notices')).toContainText("/Library/Testmate/team.yml (--config) has settings Testmate doesn't know: formatPfd. Ask whoever manages that file to check the spelling.");
  });

  test('droppedShared notices are amber, like the other refusals', async ({ page }) => {
    const n = { id: 'droppedShared:/Users/demo/IT/team.yml:outputDir', kind: 'droppedShared', text: "Save reports to in /Users/demo/IT/team.yml, line 2, wasn't used: a full path isn't allowed. A shared settings file may only use a folder that starts with ~/ or one inside its own folder. Your own setting is used.", actions: [{ id: 'showFile', label: 'Show file' }, { id: 'dismiss', label: 'OK' }] };
    await boot(page, { notices: [n] });
    await toSettings(page);
    await expect(page.locator('#settings-notices li').first()).toHaveClass(/warn/);
  });

  test('F21-7 ★ "✓ Saved" stays in view after a change far down the Capture tab', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 320 });
    await boot(page);
    await toSettings(page);
    await tab(page, 'Capture').click();
    const box = page.getByLabel('Hide Testmate from screenshots and screen sharing');
    await box.scrollIntoViewIfNeeded();
    expect(await page.evaluate(() => window.scrollY)).toBeGreaterThan(0);
    await box.uncheck();
    const cue = page.locator('#settings-saved');
    await expect(cue).toHaveText('✓ Saved');
    await expect(cue).toBeInViewport();
    await expect(page.locator('#settings-back')).toBeInViewport();
  });
});

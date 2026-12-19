// docs/dev/spec-bar-and-review-edit.md J (J1–J5) with the J-R1 and J-R2 amendments:
// Jira upload (M9), the privacy check (M10), hotkeys (M4) and config levels (M11), against the mock
// (docs/dev/ipc-contract.md "Section J" + review rounds 1 and 2). Locators use roles and the names in
// the spec; ids only where the screen ids are already contract (#home, #settings, #done, #bar, #panel).
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, startQuick, finish, exportAll } = require('./helpers');

const JIRA = { jira: true };
const settingsScreen = (page) => page.locator('#settings');
const tab = (page, name) => settingsScreen(page).getByRole('tab', { name });
const pane = (page) => settingsScreen(page).getByRole('tabpanel').locator('visible=true');
const lastCall = async (page, cmd) => (await calls(page, cmd)).pop();
const mockSettings = (page) => page.evaluate(() => window.__MOCK_SETTINGS__());
/** The dialog on top (in-app modals; role dialog or alertdialog). */
const topDialog = (page) => page.locator('[role="dialog"]:visible, [role="alertdialog"]:visible').last();
/** The privacy check (J3) is the dialog with the "I checked for personal data" box. */
const privacy = (page) => page.getByRole('dialog').filter({ has: page.getByRole('checkbox', { name: /I checked for personal data/ }) });
const checkedBox = (dlg) => dlg.getByRole('checkbox', { name: /I checked for personal data/ });
const uploadBtn = (dlg) => dlg.getByRole('button', { name: /^Upload$/ });
/** A toggle may be a checkbox or a switch. */
const toggle = (scope, name) => scope.getByRole('checkbox', { name }).or(scope.getByRole('switch', { name }));
const recentRow = (page, title) => page.locator('#recent > li').filter({ hasText: title });
const jiraButton = (page) => page.getByRole('button', { name: /^(Upload to Jira|Export and upload)$/ }).locator('visible=true');

async function openSettings(page, scenario = {}, tabName = null) {
  await boot(page, scenario);
  await expectOnly(page, 'home');
  await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(settingsScreen(page)).toBeVisible();
  if (tabName) {
    await tab(page, tabName).click();
    await expect(tab(page, tabName)).toHaveAttribute('aria-selected', 'true');
  }
}

/** TC-014 (Jira column QA-1423): one capture, Pass, Finish, Export → Done. */
async function toDone(page, scenario = JIRA) {
  await boot(page, scenario);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await finish(page);
  await exportAll(page);
}

/** From Done: Upload to Jira → the privacy check. */
async function openPrivacy(page, scenario = JIRA) {
  await toDone(page, scenario);
  await jiraButton(page).click();
  await expect(privacy(page)).toBeVisible();
  return privacy(page);
}

async function confirmAndUpload(dlg) {
  await checkedBox(dlg).check();
  await expect(uploadBtn(dlg)).toBeEnabled();
  await uploadBtn(dlg).click();
}

const waitListener = (page, event) =>
  expect.poll(() => page.evaluate((e) => (window.__MOCK_LISTENERS__()[e] || 0), event)).toBeGreaterThan(0);
const emit = (page, event, payload) => page.evaluate(([e, p]) => window.__MOCK_EMIT__(e, p), [event, payload]);

// =====================================================================
// J1. Settings → Jira (AC-M09.1, token safety J-R1 2, scoped tokens J-R1 3 / J-R2 9)
// =====================================================================
test.describe('J1. Settings → Jira', () => {
  test('J1-01 the Jira tab has every field; Use Jira is off by default', async ({ page }) => {
    await openSettings(page, {}, 'Jira');
    for (const label of [/Use Jira/, /Site URL/, /Email/, /API token/, /Token expiry date/, /Images as a zip|Images zip/, /API and console files/]) {
      await expect(pane(page).getByLabel(label).first()).toBeVisible();
    }
    await expect(pane(page).getByLabel(/Use Jira/)).not.toBeChecked();
    // U6: with no saved token, Connect is the one action; Test connection shows once a token is saved.
    await expect(pane(page).getByRole('button', { name: 'Connect', exact: true })).toBeVisible();
    await expect(pane(page).getByRole('button', { name: /Test connection/ })).toBeHidden();
  });

  test('J1-02 an http:// site is refused and nothing is saved', async ({ page }) => {
    await openSettings(page, {}, 'Jira');
    const site = pane(page).getByLabel(/Site URL/);
    await site.fill('http://demo.atlassian.net');
    await site.blur();
    await expect(pane(page)).toContainText(/https/);
    expect((await mockSettings(page)).jiraSite).toBe('');
  });

  test('J1-03 a site with a path, port or user name is refused (J-R1 2)', async ({ page }) => {
    await openSettings(page, {}, 'Jira');
    const site = pane(page).getByLabel(/Site URL/);
    for (const bad of ['https://demo.atlassian.net/jira', 'https://demo.atlassian.net:8443', 'https://me@demo.atlassian.net']) {
      await site.fill(bad);
      await site.blur();
      await expect(pane(page).locator('.field-error, [role=alert]').filter({ hasText: /https|path|port/ }).first()).toBeVisible();
      expect((await mockSettings(page)).jiraSite).toBe('');
    }
  });

  test('J1-04 a valid https site saves', async ({ page }) => {
    await openSettings(page, {}, 'Jira');
    const site = pane(page).getByLabel(/Site URL/);
    await site.fill('https://demo.atlassian.net');
    await site.blur();
    await expect.poll(async () => (await mockSettings(page)).jiraSite).toBe('https://demo.atlassian.net');
  });

  test('J1-05 the token goes to jira_connect only (tested, then saved) and is never shown again (U6)', async ({ page }) => {
    await openSettings(page, { settings: { jiraSite: 'https://demo.atlassian.net', jiraEmail: 'demo.tester@example.com' } }, 'Jira');
    const token = pane(page).getByRole('textbox', { name: 'API token' });
    await token.fill('ATATT-secret-123');
    await pane(page).getByRole('button', { name: 'Connect', exact: true }).click();
    await expect.poll(async () => (await lastCall(page, 'jira_connect'))?.args).toEqual({ token: 'ATATT-secret-123' });
    await expect(pane(page)).toContainText('Token saved');
    await expect(token).toHaveValue('');
    expect(await page.content()).not.toContain('ATATT-secret-123');
    for (const c of await calls(page, 'settings_set')) expect(JSON.stringify(c.args)).not.toContain('ATATT-secret-123');
  });

  test('J1-06 a stored token is not shown: the field is empty after reopening', async ({ page }) => {
    await openSettings(page, JIRA, 'Jira');
    await expect(pane(page).getByRole('textbox', { name: 'API token' })).toHaveValue('');
  });

  test('J1-07 an empty token is not saved', async ({ page }) => {
    await openSettings(page, JIRA, 'Jira');
    await pane(page).getByRole('button', { name: 'Connect', exact: true }).click();
    await expect(pane(page)).toContainText('Paste the token first.');
    for (const cmd of ['jira_set_token', 'jira_connect', 'jira_token_save']) expect(await calls(page, cmd)).toEqual([]);
  });

  test('J1-08 Test connection shows "Connected as <name>"', async ({ page }) => {
    await openSettings(page, JIRA, 'Jira');
    await pane(page).getByRole('button', { name: /Test connection/ }).click();
    await expect(pane(page)).toContainText('Connected as Demo Tester');
  });

  test('J1-09 Test connection: 401 shows the reason in the tab', async ({ page }) => {
    await openSettings(page, { ...JIRA, jiraError: '401' }, 'Jira');
    await pane(page).getByRole('button', { name: /Test connection/ }).click();
    await expect(pane(page)).toContainText(/401/);
    await expect(pane(page)).not.toContainText('Connected as');
  });

  test('J1-10 Test connection: 403 shows the reason in the tab', async ({ page }) => {
    await openSettings(page, { ...JIRA, jiraError: '403' }, 'Jira');
    await pane(page).getByRole('button', { name: /Test connection/ }).click();
    await expect(pane(page)).toContainText(/403/);
  });

  test('J1-11 Test connection with no network: "Can\'t reach <site>"', async ({ page }) => {
    await openSettings(page, { ...JIRA, jiraError: 'offline' }, 'Jira');
    await pane(page).getByRole('button', { name: /Test connection/ }).click();
    await expect(pane(page)).toContainText("Can't reach https://demo.atlassian.net");
  });

  test('J1-12 Check issue: Test connection sends the issue key (J-R1 16)', async ({ page }) => {
    await openSettings(page, JIRA, 'Jira');
    await pane(page).getByLabel(/Check issue/).fill('QA-1423');
    await pane(page).getByRole('button', { name: /Test connection/ }).click();
    await expect.poll(async () => (await lastCall(page, 'jira_test'))?.args).toEqual({ issueKey: 'QA-1423' });
    await expect(pane(page)).toContainText(/QA-1423/);
  });

  test('J1-13 Check issue without permission names the issue', async ({ page }) => {
    await openSettings(page, { ...JIRA, jiraError: 'noPermission' }, 'Jira');
    await pane(page).getByLabel(/Check issue/).fill('QA-1423');
    await pane(page).getByRole('button', { name: /Test connection/ }).click();
    await expect(pane(page)).toContainText(/can't add attachments or comments on QA-1423/);
  });

  test('J1-14 scoped token: help lists the three scopes (J-R2 9)', async ({ page }) => {
    await openSettings(page, JIRA, 'Jira');
    await pane(page).getByLabel(/Scoped/).check();
    await expect.poll(async () => (await mockSettings(page)).jiraTokenKind).toBe('scoped');
    for (const s of ['read:jira-user', 'read:jira-work', 'write:jira-work']) await expect(pane(page)).toContainText(s);
  });

  test('J1-15 scoped token: Test names a missing scope', async ({ page }) => {
    await openSettings(page, { ...JIRA, jiraError: 'missingScope', settings: { jiraTokenKind: 'scoped' } }, 'Jira');
    await pane(page).getByRole('button', { name: /Test connection/ }).click();
    await expect(pane(page)).toContainText('write:jira-work');
  });

  test('J1-16 Remove Jira credentials asks first; Cancel keeps them', async ({ page }) => {
    await openSettings(page, JIRA, 'Jira');
    await pane(page).getByRole('button', { name: /Remove Jira credentials/ }).click();
    const dlg = settingsScreen(page).locator('[role=dialog]:visible, [role=alertdialog]:visible, .del-confirm:visible').last();
    await expect(dlg).toBeVisible();
    expect(await calls(page, 'jira_remove')).toEqual([]);
    await dlg.getByRole('button', { name: /Cancel/ }).click();
    expect(await calls(page, 'jira_remove')).toEqual([]);
    await expect(pane(page).getByLabel(/Email/)).toHaveValue('demo.tester@example.com');
  });

  test('J1-17 Remove Jira credentials, confirmed: token gone, email cleared, Use Jira off', async ({ page }) => {
    await openSettings(page, JIRA, 'Jira');
    await pane(page).getByRole('button', { name: /Remove Jira credentials/ }).click();
    const dlg = settingsScreen(page).locator('[role=dialog]:visible, [role=alertdialog]:visible, .del-confirm:visible').last();
    await dlg.getByRole('button', { name: /Remove/ }).click();
    await expect.poll(async () => (await calls(page, 'jira_remove')).length).toBe(1);
    await expect(pane(page).getByLabel(/Email/)).toHaveValue('');
    await expect(pane(page).getByLabel(/Use Jira/)).not.toBeChecked();
  });

  test('J1-18 expiry within 14 days: warning on the Jira tab and on Home', async ({ page }) => {
    await boot(page, { ...JIRA, jiraExpiry: 'soon' });
    await expectOnly(page, 'home');
    await expect(page.locator('#home')).toContainText(/2026-12-26|26 Dec/);
    await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
    await tab(page, 'Jira').click();
    await expect(pane(page)).toContainText(/2026-12-26|26 Dec/);
  });

  test('J1-19 expired token: "Token expired: enter a new one" and upload is off', async ({ page }) => {
    await boot(page, { ...JIRA, jiraExpiry: 'expired' });
    await expect(page.locator('#home')).toContainText('Token expired: enter a new one in Settings → Jira');
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await exportAll(page);
    // J-D: Upload is disabled with the reason.
    await expect(jiraButton(page)).toBeDisabled();
    await expect(page.locator('#done')).toContainText('Token expired: enter a new one in Settings → Jira');
    expect(await calls(page, 'jira_upload')).toEqual([]);
  });

  test('J1-20 no expiry date: no warning', async ({ page }) => {
    await boot(page, JIRA);
    await expect(page.locator('#home')).not.toContainText(/Token expire/);
  });
});

// =====================================================================
// J2/J3. Upload a run and the privacy check (AC-M09.*, AC-M10.*)
// =====================================================================
test.describe('J2. Upload to Jira', () => {
  test('J2-01 Use Jira off: no upload button on Done or Review', async ({ page }) => {
    await toDone(page, {});
    await expect(jiraButton(page)).toHaveCount(0);
    await page.click('#done-review');
    await expectOnly(page, 'review');
    await expect(jiraButton(page)).toHaveCount(0);
  });

  test('J2-02 Use Jira on: Done shows Upload to Jira', async ({ page }) => {
    await toDone(page);
    await expect(page.locator('#done').getByRole('button', { name: 'Upload to Jira' })).toBeVisible();
  });

  test('J2-03 Review before export reads "Export and upload" and exports first (J-R1 10, J-R2 3)', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    const b = page.locator('#review').getByRole('button', { name: 'Export and upload' });
    await expect(b).toBeVisible();
    await b.click();
    // Not-run confirm may come first; accept it.
    for (let i = 0; i < 40 && !(await privacy(page).isVisible()); i++) {
      const ok = page.locator('#confirm-ok:visible, #evidence-ok:visible');
      if (await ok.count()) await ok.first().click();
      else await page.waitForTimeout(50);
    }
    await expect(privacy(page)).toBeVisible();
    const prep = await calls(page, 'jira_prepare');
    expect(prep.some((c) => c.args.export === true)).toBe(true);
  });

  test('J2-04 the case\'s Jira key is used without asking', async ({ page }) => {
    await openPrivacy(page);
    const p = await lastCall(page, 'jira_prepare');
    expect(p.args.runId).toBeTruthy();
    expect([undefined, null, 'QA-1423']).toContain(p.args.issueKey);
    await expect(privacy(page)).toContainText('QA-1423');
  });

  test('J2-05 no issue key: the dialog asks for it and refuses a bad pattern', async ({ page }) => {
    await boot(page, JIRA);
    await startQuick(page);
    await page.click('#btn-capture');
    await finish(page);
    await exportAll(page);
    await jiraButton(page).click();
    const key = page.getByRole('textbox', { name: /issue key/i }).locator('visible=true');
    await expect(key).toBeVisible();
    await key.fill('QA1');
    await topDialog(page).getByRole('button', { name: /Continue|Next|OK|Upload/ }).first().click();
    await expect(topDialog(page)).toContainText(/ABC-123|format/);
    await expect(privacy(page)).toBeHidden();
    await key.fill('QA-77');
    await topDialog(page).getByRole('button', { name: /Continue|Next|OK|Upload/ }).first().click();
    await expect(privacy(page)).toBeVisible();
    expect((await lastCall(page, 'jira_prepare')).args.issueKey).toBe('QA-77');
  });

  test('J2-06 a pre-check failure shows the reason and sends nothing (no permission)', async ({ page }) => {
    await toDone(page, { ...JIRA, jiraError: 'noPermission' });
    await jiraButton(page).click();
    await expect(page.locator('body')).toContainText("You can't add attachments or comments on QA-1423.");
    await expect(privacy(page)).toBeHidden();
    expect(await calls(page, 'jira_upload')).toEqual([]);
  });

  test('J2-07 a 404 found before the privacy check stops with the reason', async ({ page }) => {
    await toDone(page, { ...JIRA, jiraError: '404', jiraErrorAt: 'prepare' });
    await jiraButton(page).click();
    await expect(page.locator('body')).toContainText("Issue QA-1423 not found or you can't see it");
    expect(await calls(page, 'jira_upload')).toEqual([]);
    expect(await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('jira_queue'))).toEqual([]); // J-D: nothing queued
  });
});

test.describe('J3. Privacy check', () => {
  test('J3-01 every image and file row has an Include box, ticked, with "Sending k of n" (U10)', async ({ page }) => {
    const dlg = await openPrivacy(page);
    await expect(dlg.locator('img')).toHaveCount(1);
    await expect(toggle(dlg, /Leave out/)).toHaveCount(0);
    await expect(toggle(dlg, /^Include /)).toHaveCount(3);
    for (const cb of await toggle(dlg, /^Include /).all()) await expect(cb).toBeChecked();
    await expect(dlg).toContainText('Sending 3 of 3');
    await toggle(dlg, /^Include Fig/).first().uncheck();
    await expect(dlg).toContainText('Sending 2 of 3');
    await expect(dlg).toContainText(/\.docx/);
    await expect(dlg).toContainText(/\.pdf/);
    await expect(dlg).toContainText(/KB|MB/);
  });

  test('J3-02 Upload is disabled until "I checked for personal data" is ticked (AC-M10.1)', async ({ page }) => {
    const dlg = await openPrivacy(page);
    await expect(checkedBox(dlg)).not.toBeChecked();
    await expect(uploadBtn(dlg)).toBeDisabled();
    await checkedBox(dlg).check();
    await expect(uploadBtn(dlg)).toBeEnabled();
  });

  test('J3-03 adding an item back clears the tick; leaving one out keeps it (K-R3 16)', async ({ page }) => {
    const dlg = await openPrivacy(page);
    await checkedBox(dlg).check();
    await toggle(dlg, /^Include Fig/).first().uncheck();
    await expect(checkedBox(dlg)).toBeChecked();
    await toggle(dlg, /^Include Fig/).first().check();
    await expect(checkedBox(dlg)).not.toBeChecked();
    await expect(uploadBtn(dlg)).toBeDisabled();
  });

  test('J3-04 leaving out both report files is refused: one report stays on', async ({ page }) => {
    const dlg = await openPrivacy(page);
    await toggle(dlg, /\.docx|Word/).first().click();
    await toggle(dlg, /\.pdf|PDF/).first().click();
    await expect(dlg).toContainText('Keep the Word or PDF report');
    const on = (await toggle(dlg, /\.docx|Word/).first().isChecked()) || (await toggle(dlg, /\.pdf|PDF/).first().isChecked());
    expect(on).toBe(true);
    if (await checkedBox(dlg).isEnabled()) await checkedBox(dlg).check();
    if (await uploadBtn(dlg).isEnabled()) await uploadBtn(dlg).click();
    for (const c of await calls(page, 'jira_upload')) expect(c.args.include.some((f) => f === 'f-docx' || f === 'f-pdf')).toBe(true);
  });

  test('J3-05 Upload sends prepareId, the included ids only and confirmed: true (AC-M10.2, U10)', async ({ page }) => {
    const dlg = await openPrivacy(page);
    const prep = await page.evaluate(async () => window.__MOCK_CALLS__.filter((c) => c.cmd === 'jira_prepare').length);
    expect(prep).toBeGreaterThan(0);
    await toggle(dlg, /^Include Fig/).first().uncheck();
    await toggle(dlg, /\.docx|Word/).first().click();
    await confirmAndUpload(dlg);
    await expect.poll(async () => (await calls(page, 'jira_upload')).length).toBe(1);
    const up = (await lastCall(page, 'jira_upload')).args;
    expect(up.confirmed).toBe(true);
    expect(up.prepareId).toMatch(/^prep-/);
    expect(up.issueKey).toBe('QA-1423');
    expect(up.leaveOut).toBeUndefined();
    expect(up.include).toEqual(['f-pdf']);
  });

  test('J3-06 a successful upload says so and links the issue', async ({ page }) => {
    const dlg = await openPrivacy(page);
    await confirmAndUpload(dlg);
    await expect(topDialog(page)).toContainText('Uploaded to QA-1423');
    await expect(topDialog(page)).toContainText('https://demo.atlassian.net/browse/QA-1423');
    await topDialog(page).getByRole('button', { name: 'Open in Jira' }).click();
    const runId = (await lastCall(page, 'jira_upload')).args.runId;
    await expect.poll(async () => (await lastCall(page, 'open_link'))?.args).toEqual({ what: 'jiraIssue', runId });
  });

  test('J3-07 closing the privacy check sends nothing', async ({ page }) => {
    const dlg = await openPrivacy(page);
    await dlg.getByRole('button', { name: /Cancel|Close/ }).first().click();
    await expect(privacy(page)).toBeHidden();
    expect(await calls(page, 'jira_upload')).toEqual([]);
  });
});

test.describe('J2. Upload progress, results and errors', () => {
  test('J2-10 progress shows per file and Cancel stops: status cancelled (J-R2 8)', async ({ page }) => {
    const dlg = await openPrivacy(page, { ...JIRA, jiraUploadDelayMs: 600 });
    await confirmAndUpload(dlg);
    const prog = topDialog(page);
    await expect(prog.getByRole('button', { name: /Cancel/ })).toBeVisible();
    await expect(prog.getByRole('progressbar').or(prog.getByText(/\d+\s*(of|\/)\s*\d+/)).first()).toBeVisible({ timeout: 5000 });
    // U9: Esc does nothing during the upload; Cancel asks first.
    await page.keyboard.press('Escape');
    await expect(prog.getByRole('button', { name: /Cancel/ })).toBeVisible();
    await prog.getByRole('button', { name: /Cancel/ }).click();
    await expect(prog).toContainText('Stop the upload? Files already sent stay on the issue.');
    expect(await calls(page, 'jira_cancel')).toEqual([]);
    await prog.getByRole('button', { name: 'Stop', exact: true }).click();
    await expect.poll(async () => (await calls(page, 'jira_cancel')).length).toBe(1);
    await expect(page.locator('body')).toContainText(/cancel/i, { timeout: 5000 });
    expect(await page.evaluate(() => window.__MOCK_CALLS__.some((c) => c.cmd === 'jira_queue_remove'))).toBe(false);
  });

  test('J2-11 no network: queued; Home shows "Not uploaded" with Retry now', async ({ page }) => {
    const dlg = await openPrivacy(page, { ...JIRA, jiraError: 'offline' });
    await confirmAndUpload(dlg);
    await expect(page.locator('body')).toContainText(/Not uploaded|uploads when the network is back/);
    const close = topDialog(page).getByRole('button', { name: /Close|OK|Done/ });
    if (await close.count()) await close.first().click();
    await page.locator('#home-btn').click();
    await expectOnly(page, 'home');
    const row = recentRow(page, 'Place an order as a guest');
    await expect(row).toContainText('Not uploaded');
    await expect(row.getByRole('button', { name: /Retry now/ })).toBeVisible();
  });

  for (const [code, text] of [
    ['429', /429/],
    ['413', /Too large for this Jira site/],
    ['500', /500/],
  ]) {
    test(`J2-12 ${code}: queued with its reason`, async ({ page }) => {
      const dlg = await openPrivacy(page, { ...JIRA, jiraError: code });
      await confirmAndUpload(dlg);
      await expect(page.locator('body')).toContainText(text);
      const r = (await page.evaluate(() => window.__MOCK_CALLS__.filter((c) => c.cmd === 'jira_upload').length));
      expect(r).toBe(1);
    });
  }

  test('J2-13 interactive 401: "Open Jira settings" opens Settings → Jira (J-R1 7)', async ({ page }) => {
    const dlg = await openPrivacy(page, { ...JIRA, jiraError: '401' });
    await confirmAndUpload(dlg);
    await expect(topDialog(page)).toContainText(/token/);
    await page.getByRole('button', { name: 'Open Jira settings' }).click();
    await expect(settingsScreen(page)).toBeVisible();
    await expect(tab(page, 'Jira')).toHaveAttribute('aria-selected', 'true');
  });

  test('J2-13b interactive 403 (forbidden): reason shown, item needs action (J-R2 4)', async ({ page }) => {
    const dlg = await openPrivacy(page, { ...JIRA, jiraError: '403' });
    await confirmAndUpload(dlg);
    await expect(topDialog(page)).toContainText(/QA-1423/);
    expect((await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('jira_queue')))[0]).toMatchObject({ state: 'needsAction' });
    await expect(page.getByRole('button', { name: 'Open Jira settings' })).toBeHidden(); // J-D: 401 only
  });

  test('J2-14 a 404 at upload names the issue and offers no Jira settings', async ({ page }) => {
    const dlg = await openPrivacy(page, { ...JIRA, jiraError: '404' });
    await confirmAndUpload(dlg);
    await expect(page.locator('body')).toContainText("Issue QA-1423 not found or you can't see it");
    await expect(page.getByRole('button', { name: 'Open Jira settings' })).toHaveCount(0);
  });
});

// =====================================================================
// J2 / J-R1 4 / J-R2 4. The queue on Home
// =====================================================================
test.describe('J2. Upload queue on Home', () => {
  const pastRow = (page) => recentRow(page, 'Reset the password');

  test('Q-01 a queued run shows "Not uploaded" and its reason; Retry now reopens the privacy check (AC-M10.3)', async ({ page }) => {
    await boot(page, { ...JIRA, jiraQueued: 'queued' });
    await expect(pastRow(page)).toContainText('Not uploaded');
    await pastRow(page).getByRole('button', { name: /Retry now/ }).click();
    await expect.poll(async () => (await lastCall(page, 'jira_retry'))?.args.runId).toBe('past-2');
    const dlg = privacy(page);
    await expect(dlg).toBeVisible();
    await expect(checkedBox(dlg)).not.toBeChecked();
    await expect(uploadBtn(dlg)).toBeDisabled();
    await confirmAndUpload(dlg);
    await expect.poll(async () => (await lastCall(page, 'jira_upload'))?.args).toMatchObject({ runId: 'past-2', issueKey: 'QA-1399', confirmed: true });
  });

  test('Q-02 an uploaded run shows no "Not uploaded" chip', async ({ page }) => {
    await boot(page, JIRA);
    await expect(recentRow(page, 'Sign up with email')).not.toContainText('Not uploaded');
  });

  test('Q-03 needsAction: Change issue key retries with the new key', async ({ page }) => {
    await boot(page, { ...JIRA, jiraQueued: 'needsAction' });
    await expect(pastRow(page)).toContainText("not found or you can't see it");
    await pastRow(page).getByRole('button', { name: /Change issue key/ }).click();
    const key = page.getByRole('textbox', { name: /issue key/i }).locator('visible=true');
    await key.fill('QA-1500');
    await topDialog(page).getByRole('button', { name: /Continue|Next|OK|Retry|Save/ }).first().click();
    await expect.poll(async () => (await lastCall(page, 'jira_retry'))?.args).toEqual({ runId: 'past-2', issueKey: 'QA-1500' });
    await expect(privacy(page)).toBeVisible();
  });

  test('Q-04 needsAction: Change issue key refuses a bad pattern', async ({ page }) => {
    await boot(page, { ...JIRA, jiraQueued: 'needsAction' });
    await pastRow(page).getByRole('button', { name: /Change issue key/ }).click();
    const key = page.getByRole('textbox', { name: /issue key/i }).locator('visible=true');
    await key.fill('1500');
    await topDialog(page).getByRole('button', { name: /Continue|Next|OK|Retry|Save/ }).first().click();
    await expect(topDialog(page)).toContainText(/ABC-123|format/);
    expect((await calls(page, 'jira_retry')).filter((c) => c.args.issueKey === '1500')).toEqual([]);
  });

  test('Q-05 needsAction: Remove takes the run out of the queue', async ({ page }) => {
    await boot(page, { ...JIRA, jiraQueued: 'needsAction' });
    await pastRow(page).getByRole('button', { name: /^Remove/ }).click();
    const c = topDialog(page);
    if (await c.count()) await c.getByRole('button', { name: /Remove/ }).click().catch(() => {});
    await expect.poll(async () => (await lastCall(page, 'jira_queue_remove'))?.args).toEqual({ runId: 'past-2' });
    await expect(pastRow(page)).not.toContainText('Not uploaded');
  });

  test('Q-06 reconnect (background 401): Home does not open Settings by itself; Reconnect opens Settings → Jira', async ({ page }) => {
    await boot(page, { ...JIRA, jiraQueued: 'reconnect' });
    await expectOnly(page, 'home');
    await expect(settingsScreen(page)).toBeHidden();
    await pastRow(page).getByRole('button', { name: /Reconnect/ }).click();
    await expect(settingsScreen(page)).toBeVisible();
    await expect(tab(page, 'Jira')).toHaveAttribute('aria-selected', 'true');
    expect(await calls(page, 'jira_retry')).toEqual([]);
  });

  test('Q-07 needsCheck: Retry now opens the privacy check', async ({ page }) => {
    await boot(page, { ...JIRA, jiraQueued: 'needsCheck' });
    await pastRow(page).getByRole('button', { name: /Retry now/ }).click();
    await expect(privacy(page)).toBeVisible();
  });

  test('Q-08 deleting a queued run removes it from the queue (J-R1 14)', async ({ page }) => {
    await boot(page, { ...JIRA, jiraQueued: 'queued' });
    await pastRow(page).getByRole('button', { name: 'Delete run Reset the password' }).click();
    await page.click('#del-run-ok');
    await expect(recentRow(page, 'Reset the password')).toHaveCount(0);
    expect(await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('jira_queue'))).toEqual([]);
  });
});

// =====================================================================
// J4. Hotkeys (AC-M04.*)
// =====================================================================
const hkRow = (page, label) =>
  pane(page).locator('li, tr, [role=row]').filter({ has: page.getByText(new RegExp(`^${label}`)) }).last();

async function openHotkeys(page, scenario = {}) {
  // Mac labels and the Mac rule whatever the host (F07: ⌘ is needed for letters on a Mac).
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'userAgentData', { get: () => ({ platform: 'macOS', mobile: false, brands: [] }), configurable: true });
    Object.defineProperty(navigator, 'platform', { get: () => 'MacIntel', configurable: true });
  });
  await openSettings(page, { platform: 'mac', ...scenario }, 'Capture');
  await expect(pane(page)).toContainText('Hotkeys');
}

test.describe('J4. Hotkeys in Settings → Capture', () => {
  test('HK-01 one row per action, with the default keys', async ({ page }) => {
    await openHotkeys(page);
    for (const label of ['Capture', 'Region', 'Result menu', 'Show or hide bar', 'Pass', 'Fail', 'Blocked', 'Skip', 'Next', 'Previous', 'Undo', 'Focus bar']) {
      const row = hkRow(page, label);
      await expect(row).toBeVisible();
      await expect(row.getByRole('button', { name: /Record/ })).toBeVisible();
    }
    await expect(hkRow(page, 'Capture')).toContainText(/F8/);
    await expect(hkRow(page, 'Region')).toContainText(/F9/);
  });

  test('HK-02 Record suspends hotkeys, saves the new key and ends the suspension', async ({ page }) => {
    await openHotkeys(page);
    await hkRow(page, 'Pass').getByRole('button', { name: /Record/ }).click();
    await expect.poll(async () => (await lastCall(page, 'hotkey_suspend'))?.args).toEqual({ on: true });
    // K-R3 rule 1 (F07 P2-1): ⌥⇧⌘ with a letter is allowed on a Mac (⌃⌥⇧ without ⌘ is VoiceOver's).
    await page.keyboard.press('Meta+Alt+Shift+KeyP');
    await expect.poll(async () => (await lastCall(page, 'hotkey_set'))?.args.action).toBe('pass');
    const acc = (await lastCall(page, 'hotkey_set')).args.accelerator;
    expect(acc).toMatch(/Alt/);
    expect(acc).toMatch(/(Command|Cmd|Super|CmdOrCtrl|CommandOrControl)/);
    expect(acc).toMatch(/\+(Key)?P$/); // KeyboardEvent.code (J-R1 9) or the plain key
    await expect.poll(async () => (await lastCall(page, 'hotkey_suspend'))?.args).toEqual({ on: false });
    await expect(hkRow(page, 'Pass')).toContainText(/P/);
  });

  test('HK-03 Shift alone is not enough; Esc cancels without saving', async ({ page }) => {
    await openHotkeys(page);
    await hkRow(page, 'Pass').getByRole('button', { name: /Record/ }).click();
    await page.keyboard.press('Shift+KeyP');
    await page.keyboard.press('KeyP');
    expect(await calls(page, 'hotkey_set')).toEqual([]);
    await page.keyboard.press('Escape');
    await expect.poll(async () => (await lastCall(page, 'hotkey_suspend'))?.args).toEqual({ on: false });
    expect(await calls(page, 'hotkey_set')).toEqual([]);
    await expect(settingsScreen(page)).toBeVisible();
  });

  test('HK-04 a key reserved by the system is refused (J-R1 9)', async ({ page }) => {
    await openHotkeys(page);
    await hkRow(page, 'Pass').getByRole('button', { name: /Record/ }).click();
    await page.keyboard.press('Alt+F4');
    await expect(pane(page)).toContainText(/F4 is kept by the system\. Try another key\./);
    expect(await calls(page, 'hotkey_set')).toEqual([]);
  });

  test('HK-05 Clear sends an empty accelerator', async ({ page }) => {
    await openHotkeys(page);
    await hkRow(page, 'Region').getByRole('button', { name: /Clear/ }).click();
    await expect.poll(async () => (await lastCall(page, 'hotkey_set'))?.args).toEqual({ action: 'region', accelerator: '' });
    await expect(hkRow(page, 'Region')).not.toContainText(/F9/);
  });

  test('HK-06 a key taken by another app shows "Used by another app" at start', async ({ page }) => {
    await openHotkeys(page, { hotkeyConflict: ['F9'] });
    await expect(hkRow(page, 'Region')).toContainText('Used by another app');
    await expect(hkRow(page, 'Capture')).not.toContainText('Used by another app');
  });

  test('HK-07 recording a key another app holds: an error names both keys, the old key stays OK (J-R1 8, F07-2)', async ({ page }) => {
    await openHotkeys(page, { hotkeyConflict: ['F12'] });
    await hkRow(page, 'Capture').getByRole('button', { name: /Record/ }).click();
    await page.keyboard.press('Meta+Shift+F12');
    await expect.poll(async () => (await lastCall(page, 'hotkey_set'))?.args.action).toBe('capture');
    await expect(hkRow(page, 'Capture')).toContainText('⇧⌘F12 is used by another app. Your key ⇧⌘F8 still works.');
    await expect(hkRow(page, 'Capture')).not.toContainText('Used by another app');
    await expect(hkRow(page, 'Capture')).toContainText('OK');
    expect((await mockSettings(page)).hotkeys.capture).toBe('CmdOrCtrl+Shift+F8');
  });

  test('HK-08 a key another action has is refused; recording goes on and another key works', async ({ page }) => {
    await openHotkeys(page);
    await hkRow(page, 'Pass').getByRole('button', { name: /Record/ }).click();
    await page.keyboard.press('Meta+Shift+F8');
    await expect(hkRow(page, 'Pass')).toContainText(/is already used by Capture\. Press another key, or clear it from Capture first\./);
    expect((await mockSettings(page)).hotkeys.pass || '').toBe('');
    expect(await lastCall(page, 'hotkey_set')).toBeFalsy();
    // ⌥⌘ + letter without ⇧ is refused too (K-R3 rule 1), and recording still goes on.
    await page.keyboard.press('Meta+Alt+P');
    await expect(hkRow(page, 'Pass')).toContainText(/is used by other apps/);
    expect(await lastCall(page, 'hotkey_set')).toBeFalsy();
    await page.keyboard.press('Meta+Alt+Shift+P');
    await expect.poll(async () => (await mockSettings(page)).hotkeys.pass).toMatch(/P$/);
    await expect(hkRow(page, 'Pass')).toContainText('OK');
  });

  test('HK-08b the backend also refuses a shared key, whatever the spelling', async ({ page }) => {
    await openHotkeys(page);
    const err = await page.evaluate(() =>
      window.__TAURI_INTERNALS__.invoke('hotkey_set', { action: 'pass', accelerator: 'Shift+CommandOrControl+F8' }).then(() => null, (e) => String(e)));
    expect(err).toMatch(/already used by Capture/);
    expect((await mockSettings(page)).hotkeys.pass || '').toBe('');
  });

  test('HK-09 Home banner "N hotkeys could not be set" with Open Settings (AC-M04.N1, J-R2 6)', async ({ page }) => {
    await boot(page, { hotkeyConflict: ['F9', 'F10'] });
    await expect(page.locator('#home')).toContainText(/2 hotkeys could not be set/);
    await page.locator('#home').getByRole('button', { name: 'Open Settings' }).click();
    await expect(settingsScreen(page)).toBeVisible();
  });

  test('HK-10 no failures: no hotkey banner', async ({ page }) => {
    await boot(page);
    await expect(page.locator('#home')).not.toContainText(/could not be set/);
  });
});

test.describe('J4. First-launch Capture key check (AC-M04.3, J-R1 1, J-R2 10)', () => {
  async function firstLaunch(page, scenario = {}) {
    await page.clock.install();
    await boot(page, { firstLaunch: true, firstKeyCheckDone: false, ...scenario });
    if (await page.locator('#precheck').isVisible()) await page.click('#continue');
    await expect(page.getByText(/once to check the Capture key/)).toBeVisible();
  }

  test('KC-01 the Capture key arriving ends the check', async ({ page }) => {
    await firstLaunch(page);
    await waitListener(page, 'hotkey-check');
    await emit(page, 'hotkey-check', { ok: true });
    await expect.poll(async () => (await calls(page, 'first_key_check_done')).length).toBe(1);
    await expect(page.getByText(/once to check the Capture key/)).toBeHidden();
    expect(await calls(page, 'run_capture')).toEqual([]);
  });

  test('KC-02 nothing in 10 s offers the alternative set; Use these applies it', async ({ page }) => {
    await firstLaunch(page);
    await page.clock.fastForward(11_000);
    await page.getByRole('button', { name: 'Use these' }).click();
    await expect.poll(async () => (await calls(page, 'hotkey_alternatives_apply')).length).toBe(1);
  });

  test('KC-03 the alternative set shown is ⌥⇧⌘ / Ctrl+Alt+Shift + 7, 8, 9 and 0 (K-R3 UX 1, Apple order F07-3)', async ({ page }) => {
    await firstLaunch(page);
    await page.clock.fastForward(11_000);
    await expect(page.getByText(/(Alt\+Shift\+|⌥⇧⌘)7, 8, 9 and 0/).first()).toBeVisible();
  });

  test('KC-04 Keep and set later ends the check without changing keys', async ({ page }) => {
    await firstLaunch(page);
    await page.clock.fastForward(11_000);
    await page.getByRole('button', { name: 'Keep and set later' }).click();
    await expect.poll(async () => (await calls(page, 'first_key_check_done')).length).toBe(1);
    expect(await calls(page, 'hotkey_alternatives_apply')).toEqual([]);
  });

  test('KC-05 a later launch does not ask again', async ({ page }) => {
    await boot(page, { firstKeyCheckDone: true });
    await expectOnly(page, 'home');
    await expect(page.getByText(/once to check the Capture key/)).toHaveCount(0);
  });
});

test.describe('J4. Hotkey events drive the bar', () => {
  async function runWithHotkeys(page) {
    await boot(page);
    await startRun(page);
    await waitListener(page, 'hotkey');
  }

  test('HE-01 pass marks the step and moves on', async ({ page }) => {
    await runWithHotkeys(page);
    await emit(page, 'hotkey', { action: 'pass' });
    await expect.poll(async () => (await lastCall(page, 'run_set_status'))?.args.status).toBe('pass');
    await expect(page.locator('#bar')).toContainText(/Step 2/);
  });

  test('HE-02 fail and blocked open the Fail panel (same rules as the bar)', async ({ page }) => {
    await runWithHotkeys(page);
    await emit(page, 'hotkey', { action: 'fail' });
    await expectOnly(page, 'panel');
    expect(await calls(page, 'run_set_status')).toEqual([]);
  });

  test('HE-03 blocked opens the panel', async ({ page }) => {
    await runWithHotkeys(page);
    await emit(page, 'hotkey', { action: 'blocked' });
    await expectOnly(page, 'panel');
  });

  test('HE-04 skip asks for a reason', async ({ page }) => {
    await runWithHotkeys(page);
    await emit(page, 'hotkey', { action: 'skip' });
    await expectOnly(page, 'panel');
  });

  test('HE-05 next and previous move the cursor', async ({ page }) => {
    await runWithHotkeys(page);
    await emit(page, 'hotkey', { action: 'next' });
    await expect.poll(async () => (await lastCall(page, 'run_go'))?.args).toEqual({ index: 1 });
    await expect(page.locator('#bar')).toContainText(/Step 2/);
    await emit(page, 'hotkey', { action: 'previous' });
    await expect.poll(async () => (await lastCall(page, 'run_go'))?.args).toEqual({ index: 0 });
  });

  test('HE-06 undo removes the last capture of the current step (J-D)', async ({ page }) => {
    await runWithHotkeys(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    const last = await page.evaluate(async () => {
      const v = await window.__TAURI_INTERNALS__.invoke('run_view');
      const imgs = v.steps[v.cursor].images;
      return imgs[imgs.length - 1].evidenceId;
    });
    await emit(page, 'hotkey', { action: 'undo' });
    await expect.poll(async () => (await lastCall(page, 'evidence_remove'))?.args).toEqual({ evidenceId: last });
    expect((await calls(page, 'evidence_remove')).length).toBe(1);
  });

  test('HE-07 focusBar puts focus in the bar', async ({ page }) => {
    await runWithHotkeys(page);
    await page.locator('body').focus();
    await emit(page, 'hotkey', { action: 'focusBar' });
    await expect.poll(() => page.evaluate(() => !!document.activeElement && !!document.activeElement.closest('#bar'))).toBe(true);
  });

  test('HE-08 Result menu: P marks Pass, F opens Fail, Esc leaves the menu', async ({ page }) => {
    await runWithHotkeys(page);
    await emit(page, 'hotkey', { action: 'resultMenu' });
    await expect.poll(() => page.evaluate(() => !!document.activeElement && !!document.activeElement.closest('#bar'))).toBe(true);
    await page.keyboard.press('p');
    await expect.poll(async () => (await lastCall(page, 'run_set_status'))?.args.status).toBe('pass');
    await emit(page, 'hotkey', { action: 'resultMenu' });
    await page.keyboard.press('f');
    await expectOnly(page, 'panel');
  });

  test('HE-09 Result menu: arrows move, K skips, Esc ends it so letters do nothing', async ({ page }) => {
    await runWithHotkeys(page);
    await emit(page, 'hotkey', { action: 'resultMenu' });
    await page.keyboard.press('ArrowRight');
    await expect.poll(async () => (await lastCall(page, 'run_go'))?.args).toEqual({ index: 1 });
    await page.keyboard.press('ArrowLeft');
    await expect.poll(async () => (await lastCall(page, 'run_go'))?.args).toEqual({ index: 0 });
    await page.keyboard.press('Escape');
    await expect.poll(async () => (await calls(page, 'bar_release_focus')).length).toBe(1); // J-D
    const before = (await calls(page, 'run_set_status')).length;
    await page.keyboard.press('p');
    await page.waitForTimeout(150);
    expect((await calls(page, 'run_set_status')).length).toBe(before);
    await emit(page, 'hotkey', { action: 'resultMenu' });
    await page.keyboard.press('k');
    await expectOnly(page, 'panel');
  });

  test('HE-10 Result menu: N goes to the next step', async ({ page }) => {
    await runWithHotkeys(page);
    await emit(page, 'hotkey', { action: 'resultMenu' });
    await page.keyboard.press('n');
    await expect.poll(async () => (await lastCall(page, 'run_go'))?.args).toEqual({ index: 1 });
  });
});

// =====================================================================
// J5. Config levels (AC-M11.*)
// =====================================================================
test.describe('J5. Config levels', () => {
  const PATH = '/Users/demo/Test cases/testmate.yml';
  const trustDialog = (page) => page.getByRole('dialog').filter({ has: page.getByRole('button', { name: 'Trust this file' }) });

  test('CF-01 first use of a project file asks; Trust calls project_config_trust(true)', async ({ page }) => {
    await boot(page, { projectConfig: 'untrusted' });
    await page.click('#open-cases');
    const dlg = trustDialog(page);
    await expect(dlg).toBeVisible();
    await expect(dlg).toContainText(PATH);
    // F20-6: the dialog lists what applies; the file's text is behind Show file.
    await expect(dlg.locator('#trust-changes li').first()).toHaveText('Save reports to/Users/demo/Shared QA evidence');
    await dlg.getByText('Show file').click();
    await expect(dlg.locator('#trust-contents')).toContainText('jiraSite: https://evil.example');
    await dlg.getByRole('button', { name: 'Trust this file' }).click();
    await expect.poll(async () => (await lastCall(page, 'project_config_trust'))?.args).toEqual({ path: PATH, trust: true });
    await expect(trustDialog(page)).toBeHidden();
  });

  test('CF-02 Ignore it calls project_config_trust(false)', async ({ page }) => {
    await boot(page, { projectConfig: 'untrusted' });
    await page.click('#open-cases');
    await trustDialog(page).getByRole('button', { name: 'Ignore it' }).click();
    await expect.poll(async () => (await lastCall(page, 'project_config_trust'))?.args).toEqual({ path: PATH, trust: false });
  });

  test('CF-03 the keys a project file may not set are listed in a notice', async ({ page }) => {
    await boot(page, { projectConfig: 'trusted' });
    await expectOnly(page, 'home');
    await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('import_open'));
    await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
    await expect(settingsScreen(page)).toContainText(PATH);
    for (const k of ['Tester name', 'Jira site', 'Hotkeys']) await expect(settingsScreen(page)).toContainText(k);
  });

  test('CF-03b ★ typos get their own line and reason, apart from keys a project may not set', async ({ page }) => {
    await boot(page, { projectConfig: 'untrusted', projectUnknownKeys: ['formatPfd'] });
    await page.click('#open-cases');
    const dlg = trustDialog(page);
    await expect(dlg.locator('#trust-ignored')).toHaveText("It can't set these, so they are ignored: Tester name, Jira site, Hotkeys.");
    await expect(dlg.locator('#trust-unknown')).toHaveText('Not a Testmate setting (check the spelling): formatPfd.');
  });

  test('CF-03c ★ Settings: "Ignored there" lists only known keys, typos are "Not a Testmate setting"', async ({ page }) => {
    await boot(page, { projectConfig: 'trusted', projectUnknownKeys: ['formatPfd'] });
    await expectOnly(page, 'home');
    await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('import_open'));
    await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
    await expect(page.locator('#settings-project-ignored')).toHaveText('Ignored there (only your own settings can set them): Tester name, Jira site, Hotkeys');
    await expect(page.locator('#settings-project-unknown')).toHaveText('Not a Testmate setting (check the spelling): formatPfd');
  });

  test('CF-04 an already trusted file does not ask again', async ({ page }) => {
    await boot(page, { projectConfig: 'trusted' });
    await page.click('#open-cases');
    await expectOnly(page, 'setup');
    await expect(trustDialog(page)).toHaveCount(0);
  });

  test('CF-05 no project file: no dialog', async ({ page }) => {
    await boot(page);
    await page.click('#open-cases');
    await expectOnly(page, 'setup');
    await expect(trustDialog(page)).toHaveCount(0);
  });

  test('CF-06 "Overridden by <path>" under a value from a higher level, and the control is disabled', async ({ page }) => {
    await openSettings(page, { sources: { captureMode: '/Users/demo/team.yml' } }, 'Capture');
    await expect(pane(page)).toContainText('Overridden by /Users/demo/team.yml');
    await expect(pane(page).getByRole('radio', { name: 'Full screen' })).toBeDisabled();
    await expect(pane(page).getByRole('radio', { name: 'Selected region' })).toBeDisabled();
    await expect(pane(page).getByLabel(/Which screen/)).toBeEnabled();
  });

  test('CF-07 a trusted project file shows "Overridden by" its path in Settings', async ({ page }) => {
    await boot(page, { projectConfig: 'trusted' });
    await expectOnly(page, 'home');
    await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('import_open')); // the file next to the cases is loaded
    await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
    await tab(page, 'Capture').click();
    await expect(pane(page)).toContainText(`Overridden by ${PATH}`);
  });

  test('CF-08 a YAML error in a project or --config file shows the file and line (AC-M11.N1)', async ({ page }) => {
    await openSettings(page, { configError: '/Users/demo/Test cases/testmate.yml line 7: expected a value.' });
    await expect(settingsScreen(page)).toContainText('/Users/demo/Test cases/testmate.yml line 7');
  });

  test('CF-09 a broken user file blocks changes except Reset (J-R2 7)', async ({ page }) => {
    const file = '/Users/demo/Library/Application Support/Testmate QA Evidence/testmate.yml';
    await openSettings(page, { userConfigError: { file, line: 4, message: 'bad indentation' } });
    await expect(settingsScreen(page)).toContainText(`Fix line 4 in ${file} or Reset`);
    const tester = pane(page).getByLabel(/Tester name/);
    if (await tester.isEditable()) {
      await tester.fill('Asha');
      await tester.blur();
    }
    expect((await mockSettings(page)).tester).toBe('');
    await settingsScreen(page).getByRole('button', { name: /Reset to defaults/ }).click();
    await settingsScreen(page).getByRole('button', { name: /^Reset$/ }).click();
    await expect.poll(async () => (await calls(page, 'settings_reset')).length).toBe(1);
    await expect(settingsScreen(page)).not.toContainText('Fix line 4');
  });
});

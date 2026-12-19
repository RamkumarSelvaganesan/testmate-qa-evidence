// Section K, K5 basics fixes (UI rows U1–U13, E8, E9, X-1) — docs/dev/test-plan.md section K.
// ★ rows must fail on 2de3510 and pass after the build. Backend rules are proven in Rust; these tests prove
// the UI shows the backend's result and that the flow is right for a real user.
const { test, expect } = require('@playwright/test');
const K = require('./section-k-helpers');
const { boot, calls, count, lastCall, expectOnly, startRun, finish, exportAll, failStep, topDialog, reviewCard, recentRow, pane, openSettings, invoke } = K;
const { openCases } = require('./helpers');

/** Force the platform the UI sees (dom.js IS_MAC reads userAgentData.platform / navigator.platform). */
async function forcePlatform(page, platform) {
  await page.addInitScript((p) => {
    Object.defineProperty(navigator, 'userAgentData', { get: () => ({ platform: p, mobile: false, brands: [] }), configurable: true });
    Object.defineProperty(navigator, 'platform', { get: () => (p === 'macOS' ? 'MacIntel' : 'Win32'), configurable: true });
  }, platform);
}

// ---------------------------------------------------------------- U1
test.describe('U1. Run setup starts clean for each run', () => {
  test('U1-1 ★ a new run of another case clears title/key/account/build and fills the case\'s own key; tester stays', async ({ page }) => {
    await boot(page, { importView: 'badRows' });
    await openCases(page);
    await page.locator('#setup').getByText('TC-021', { exact: true }).click();
    // The case's own key is filled from the case (U1).
    await expect(page.locator('#f-jira')).toHaveValue('QA-1501');
    await page.locator('#f-jira').fill('QA-777');
    await page.locator('#f-build').fill('build-41');
    await page.locator('#f-account').fill('alice@example.com');
    await page.locator('#f-tester').fill('ram.tester');
    await page.click('#start-run');
    await expectOnly(page, 'bar');
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await exportAll(page);
    await page.click('#home-btn');
    await expectOnly(page, 'home');

    await openCases(page);
    await page.locator('#setup').getByText('TC-022', { exact: true }).click();
    await expect(page.locator('#f-jira')).toHaveValue(''); // TC-022 has no key: run A's key must not leak
    await expect(page.locator('#f-build')).toHaveValue('');
    await expect(page.locator('#f-account')).toHaveValue('');
    await expect(page.locator('#f-tester')).toHaveValue('ram.tester'); // tester keeps the last value
    await page.click('#start-run');
    await expect.poll(async () => (await lastCall(page, 'run_start'))?.args).toMatchObject({ caseId: 'TC-022', jiraKey: '' });
    expect((await lastCall(page, 'run_start')).args.env.build).toBe('');
  });

  test('U1-1b Quick run after a planned run: the title is empty again', async ({ page }) => {
    await boot(page);
    await page.click('#quick-run');
    await page.locator('#f-title').fill('Exploratory checkout');
    await page.locator('#f-jira').fill('QA-5');
    await page.click('#start-run');
    await expectOnly(page, 'bar');
    await page.click('#btn-capture');
    await finish(page);
    await exportAll(page);
    await page.click('#home-btn');
    await page.click('#quick-run');
    await expect(page.locator('#f-title')).toHaveValue('');
    await expect(page.locator('#f-jira')).toHaveValue('');
  });

  test('U1-1c ★ Retest keeps the case and Jira key; the build comes from the Build sheet, and Cancel creates no run (K-R2 17, F16-7)', async ({ page }) => {
    await boot(page);
    await openCases(page);
    await page.locator('#setup').getByText('TC-014', { exact: true }).click();
    await page.locator('#f-build').fill('build-41');
    await page.click('#start-run');
    await page.click('#btn-capture');
    await failStep(page, 'Cart is empty');
    await finish(page);
    await exportAll(page);
    await page.click('#retest');
    await expect(page.locator('#retest-build')).toBeFocused();
    await expect(page.locator('#retest-build')).toHaveValue('');
    await page.click('#retest-cancel');
    await expectOnly(page, 'done');
    expect(await calls(page, 'retest_start')).toEqual([]);
    await page.click('#retest');
    await page.locator('#retest-build').fill('build-42');
    await page.keyboard.press('Enter');
    await expectOnly(page, 'bar');
    const v = (await invoke(page, 'run_view')).ok;
    expect(v.caseId).toBe('TC-014');
    expect(v.jiraKey).toBe('QA-1423');
    expect(v.env.build).toBe('build-42');
  });

  test('U1-1d leaving setup and coming back does not clear what was typed (K-R2 17)', async ({ page }) => {
    await boot(page);
    await openCases(page);
    await page.locator('#setup').getByText('TC-014', { exact: true }).click();
    await page.locator('#f-build').fill('build-41');
    await page.click('#setup-back');
    await openCases(page);
    await expect(page.locator('#f-build')).toHaveValue('build-41');
  });
});

// ---------------------------------------------------------------- U2
test.describe('U2. Review has Back', () => {
  test('U2-1 ★ an old run opened in Review shows "← Home" and it works by keyboard', async ({ page }) => {
    await boot(page);
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /^Review/ }).click();
    await expectOnly(page, 'review');
    const back = page.locator('#review-back');
    await expect(back).toBeVisible();
    await expect(back).toHaveText(/Home/);
    await back.focus();
    await page.keyboard.press('Enter');
    await expectOnly(page, 'home');
    // Looking never forced Continue testing or Export.
    expect(await count(page, 'run_reopen')).toBe(0);
    expect(await count(page, 'export_run')).toBe(0);
  });

  test('U2-1b while the run is active Review shows "← Back to run" and it returns to the bar', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    const review = page.locator('#m-review');
    if (!(await review.isVisible())) await page.click('#btn-more');
    await review.click();
    await expectOnly(page, 'review');
    await expect(page.locator('#review-back')).toHaveText(/Back to run/);
    await page.locator('#review-back').click();
    await expectOnly(page, 'bar');
  });
});

// ---------------------------------------------------------------- U3
test.describe('U3. Typed text is never lost', () => {
  test('U3-2 ★ Esc keeps the Fail text as a draft, the status stays Not run, and reopening brings it back', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-fail');
    await expectOnly(page, 'panel');
    await page.locator('#panel textarea').fill('Half-typed: the cart icon');
    await page.keyboard.press('Escape');
    await expectOnly(page, 'bar');
    await expect.poll(async () => (await lastCall(page, 'draft_save'))?.args).toMatchObject({ status: 'fail', text: 'Half-typed: the cart icon' });
    expect(await count(page, 'run_set_status')).toBe(0); // Esc never changes the status (K-R3 8)
    await page.click('#btn-fail');
    await expect(page.locator('#panel textarea')).toHaveValue('Half-typed: the cart icon');
  });

  test('U3-2b Cancel keeps the Skip reason too; Save clears the draft', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-skip');
    await page.locator('#panel textarea').fill('Waiting for test data');
    await page.click('#panel-cancel');
    await expectOnly(page, 'bar');
    await page.click('#btn-skip');
    await expect(page.locator('#panel textarea')).toHaveValue('Waiting for test data');
    await page.click('#panel-save');
    await expect.poll(async () => (await lastCall(page, 'run_set_status'))?.args).toMatchObject({ status: 'skipped', reason: 'Waiting for test data' });
    const step = (await invoke(page, 'run_view')).ok.steps[0];
    expect(step.draft).toBeFalsy();
  });

  test('U3-2c drafts are per status: a Fail draft does not show in Blocked', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-fail');
    await page.locator('#panel textarea').fill('fail words');
    await page.keyboard.press('Escape');
    await page.click('#btn-blocked');
    await expect(page.locator('#panel textarea')).toHaveValue('');
  });
});

// ---------------------------------------------------------------- U5
test.describe('U5. Done labels follow the real format', () => {
  for (const [fmt, label, notLabel] of [
    [{ formatDocx: false, formatPdf: true }, 'Report (PDF)', 'Report (Word)'],
    [{ formatDocx: true, formatPdf: false }, 'Report (Word)', 'Report (PDF)'],
  ]) {
    test(`U5-1 ${label} only`, async ({ page }) => {
      await boot(page, { settings: fmt });
      await startRun(page);
      await page.click('#btn-capture');
      await page.click('#btn-pass');
      await finish(page);
      await exportAll(page);
      await expect(page.locator('#done').getByText(label, { exact: false })).toBeVisible();
      await expect(page.locator('#done').getByText(notLabel)).toBeHidden();
    });
  }

  test('U5-1 ★ Word and PDF: "Report (Word and PDF)" (contract labels.report), not just PDF', async ({ page }) => {
    await boot(page, { settings: { formatDocx: true, formatPdf: true } });
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await exportAll(page);
    await expect(page.locator('#done').getByText('Report (Word and PDF)')).toBeVisible();
  });
});

// ---------------------------------------------------------------- U7
test.describe('U7. Blocked reopens with its category', () => {
  test('U7-1 ★ reopening Blocked keeps the saved reason category and text', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-blocked');
    await page.locator('#panel-cat').selectOption('testData');
    await page.locator('#panel textarea').fill('No test card available');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    await expect.poll(async () => (await lastCall(page, 'run_set_status'))?.args.category).toBe('testData');
    const prev = page.locator('#btn-prev');
    if ((await prev.isVisible()) && (await prev.isEnabled())) await prev.click();
    await page.click('#btn-blocked');
    await expect(page.locator('#panel-cat')).toHaveValue('testData');
    await expect(page.locator('#panel textarea')).toHaveValue('No test card available');
  });
});

// ---------------------------------------------------------------- U8
test.describe('U8. One Jira key rule everywhere', () => {
  test('U8-1 ★ " qa-12 " in setup becomes QA-12', async ({ page }) => {
    await boot(page);
    await page.click('#quick-run');
    await page.locator('#f-jira').fill(' qa-12 ');
    await page.click('#start-run');
    await expect.poll(async () => (await lastCall(page, 'run_start'))?.args.jiraKey).toBe('QA-12');
  });

  test('U8-1b ★ "QA-0" is refused under the field, focus moves there, no run starts', async ({ page }) => {
    await boot(page);
    await page.click('#quick-run');
    await page.locator('#f-jira').fill('QA-0');
    await page.click('#start-run');
    await expect(page.locator('#f-jira')).toBeFocused();
    await expect(page.locator('#setup')).toContainText(/ABC-123/);
    expect(await count(page, 'run_start')).toBe(0);
    await expectOnly(page, 'setup');
  });

  test('U8-1c the core refuses QA-0 even if the UI is bypassed', async ({ page }) => {
    await boot(page);
    const r = await invoke(page, 'run_start', { caseId: null, tester: 'x', env: {}, jiraKey: 'QA-0' });
    expect(r.err).toBeTruthy();
  });

  test('U8-1d "QA_X-7" (underscore) is accepted', async ({ page }) => {
    await boot(page);
    await page.click('#quick-run');
    await page.locator('#f-jira').fill('qa_x-7');
    await page.click('#start-run');
    await expect.poll(async () => (await lastCall(page, 'run_start'))?.args.jiraKey).toBe('QA_X-7');
  });
});

// ---------------------------------------------------------------- E9
test.describe('E9. Retry now checks the key first', () => {
  test('E9-1 ★ Change issue key to "QA-0" (old regex accepted it): the error shows under the field and the queue item is unchanged', async ({ page }) => {
    await boot(page, { jira: true, jiraQueued: 'needsAction' });
    const row = recentRow(page, 'Reset the password');
    await row.getByRole('button', { name: /Change issue key/ }).click();
    const key = page.getByRole('textbox', { name: /issue key/i }).locator('visible=true');
    await key.fill('QA-0');
    await topDialog(page).getByRole('button', { name: /Continue|Next|OK|Retry|Save/ }).first().click();
    await expect(topDialog(page)).toContainText(/ABC-123/);
    await expect(key).toBeFocused();
    const q = (await invoke(page, 'jira_queue')).ok;
    expect(q[0].issueKey).toBe('QA-1399');
  });
});

// ---------------------------------------------------------------- U9
test.describe('U9. Esc never stops an upload', () => {
  async function uploading(page) {
    await boot(page, { jira: true, jiraUploadDelayMs: 800 });
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await exportAll(page);
    await page.getByRole('button', { name: /^(Upload to Jira|Export and upload)$/ }).locator('visible=true').click();
    const dlg = page.getByRole('dialog').filter({ has: page.getByRole('checkbox', { name: /I checked/ }) });
    await dlg.getByRole('checkbox', { name: /I checked/ }).check();
    await dlg.getByRole('button', { name: /^Upload$/ }).click();
  }

  test('U9-1 ★ Esc during an upload does nothing; it keeps uploading', async ({ page }) => {
    await uploading(page);
    await expect(topDialog(page).getByRole('button', { name: /Cancel|Stop/ }).first()).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(topDialog(page)).toBeVisible();
    expect(await count(page, 'jira_cancel')).toBe(0);
  });

  test('U9-1b Cancel asks first; "Keep uploading" goes on, "Stop" cancels', async ({ page }) => {
    await uploading(page);
    await topDialog(page).getByRole('button', { name: /Cancel/ }).click();
    await expect(page.getByText('Stop the upload? Files already sent stay on the issue.')).toBeVisible();
    await page.getByRole('button', { name: 'Keep uploading' }).click();
    expect(await count(page, 'jira_cancel')).toBe(0);
    await topDialog(page).getByRole('button', { name: /Cancel/ }).click();
    await page.getByRole('button', { name: 'Stop', exact: true }).click();
    await expect.poll(() => count(page, 'jira_cancel')).toBe(1);
  });
});

// ---------------------------------------------------------------- U10
test.describe('U10. One checkbox meaning in the privacy check', () => {
  test('U10-1 ★ every image and file row is an Include box, ticked; unticking shows "Sending k of n" and sends include ids', async ({ page }) => {
    await boot(page, { jira: true });
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await page.click('#btn-capture');
    await finish(page);
    await exportAll(page);
    await page.getByRole('button', { name: /^(Upload to Jira|Export and upload)$/ }).locator('visible=true').click();
    const dlg = page.getByRole('dialog').filter({ has: page.getByRole('checkbox', { name: /I checked/ }) });
    await expect(dlg).toBeVisible();
    await expect(dlg.getByRole('checkbox', { name: /Leave out/ })).toHaveCount(0);
    const inc = dlg.getByRole('checkbox', { name: /Include/ });
    const n = await inc.count();
    expect(n).toBeGreaterThanOrEqual(3); // 2 images + report files
    for (let i = 0; i < n; i++) await expect(inc.nth(i)).toBeChecked();
    await expect(dlg).toContainText(`Sending ${n} of ${n}`);
    await inc.first().uncheck();
    await expect(dlg).toContainText(`Sending ${n - 1} of ${n}`);
    await dlg.getByRole('checkbox', { name: /I checked/ }).check();
    await dlg.getByRole('button', { name: /^Upload$/ }).click();
    await expect.poll(async () => (await lastCall(page, 'jira_upload'))?.args.include?.length).toBe(n - 1);
    expect((await lastCall(page, 'jira_upload')).args.leaveOut).toBeUndefined();
  });
});

// ---------------------------------------------------------------- U11 / E8
test.describe('U11 / E8. Trim, empty and length limits (never cut)', () => {
  test('U11-1 ★ a whitespace-only tester is refused with a visible reason and no run starts', async ({ page }) => {
    await boot(page);
    await page.click('#quick-run');
    await page.locator('#f-tester').fill('    ');
    await page.click('#start-run');
    await expect(page.locator('#setup')).toContainText(/Tester can.t be empty/);
    expect(await count(page, 'run_start')).toBe(0);
  });

  test('E8-1 ★ 6,000 characters pasted into Actual: a counter, a refusal, and nothing is cut', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-fail');
    const ta = page.locator('#panel textarea');
    await expect(ta).not.toHaveAttribute('maxlength', /.*/); // K-R3 7: no maxlength anywhere
    const long = 'x'.repeat(6000);
    await ta.fill(long);
    await expect(ta).toHaveValue(long);
    await expect(page.locator('#panel')).toContainText(/6,?000\s*\/\s*5,?000/); // live counter
    await page.click('#panel-save');
    await expect(page.locator('#panel')).toContainText(/Actual[^.]* is too long \(6,?000 \/ 5,?000\)/i);
    await expectOnly(page, 'panel');
    await expect(ta).toHaveValue(long);
    const st = (await invoke(page, 'run_view')).ok.steps[0];
    expect(st.status).toBe('notRun');
  });

  test('E8-1b the bar step text accepts 2,000 characters (was 500)', async ({ page }) => {
    await boot(page);
    await startRun(page);
    const input = page.locator('#step-text-input');
    if (await input.count()) {
      const max = await input.getAttribute('maxlength');
      expect(max === null || Number(max) >= 2000).toBe(true);
    }
  });

  test('E8-1c the counter counts emoji as one character each (Unicode scalars)', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-fail');
    await page.locator('#panel textarea').fill('😀'.repeat(4600));
    await expect(page.locator('#panel')).toContainText(/4,?600\s*\/\s*5,?000/);
  });
});

// ---------------------------------------------------------------- U12
test.describe('U12. Visible reasons and Esc on Settings', () => {
  test('U12-1 ★ a disabled Finish shows its reason as visible text', async ({ page }) => {
    await boot(page);
    await page.click('#quick-run');
    await page.click('#start-run');
    await expectOnly(page, 'bar');
    const fin = page.locator('#btn-finish');
    if (!(await fin.isVisible())) await page.click('#btn-more');
    await expect(fin).toBeDisabled();
    await expect(page.getByText('Capture at least one screenshot first.')).toBeVisible();
  });

  test('U12-1b ★ Esc on Settings goes back to Home', async ({ page }) => {
    await openSettings(page, {}, 'General');
    await page.keyboard.press('Escape');
    await expectOnly(page, 'home');
  });

  test('U12-1c Esc while recording a hotkey cancels the recording only, not Settings', async ({ page }) => {
    await openSettings(page, {}, 'Capture');
    const row = pane(page).locator('li, tr, [role=row]').filter({ has: page.getByText(/^Pass/) }).last();
    await row.getByRole('button', { name: /Record/ }).click();
    await page.keyboard.press('Escape');
    await expect(page.locator('#settings')).toBeVisible();
  });
});

// ---------------------------------------------------------------- U4 (UI part) + U13
const hkRow = (page, label) => pane(page).locator('li, tr, [role=row]').filter({ has: page.getByText(new RegExp(`^${label}`)) }).last();
const REFUSED = /is used by other apps \(Copy, Paste…\)|types a character on your keyboard|is kept by the system/;

for (const platform of ['Windows', 'macOS']) {
  test.describe(`U4 / U13. Hotkey rule in Record (${platform} labels)`, () => {
    test.beforeEach(async ({ page }) => {
      await forcePlatform(page, platform);
      await openSettings(page, { platform: platform === 'macOS' ? 'mac' : 'win' }, 'Capture');
    });

    for (const key of ['Control+KeyC', 'Meta+KeyC', 'Alt+KeyE', 'Control+Alt+KeyQ', 'Control+Shift+KeyP', 'Shift+F6', 'Control+Alt+Shift+Space']) {
      test(`U4-1 ★ ${key} is refused with the reason and not saved`, async ({ page }) => {
        await hkRow(page, 'Pass').getByRole('button', { name: /Record/ }).click();
        await page.keyboard.press(key);
        await expect(hkRow(page, 'Pass')).toContainText(REFUSED);
        expect((await calls(page, 'hotkey_set')).filter((c) => c.args.action === 'pass')).toEqual([]);
        expect((await K.mockSettings(page)).hotkeys.pass || '').toBe('');
        await page.keyboard.press('Escape');
      });
    }

    test('U4-1 (control) ⌘/Ctrl+Alt+Shift+P and ⌘/Ctrl+Shift+F6 are allowed', async ({ page }) => {
      await hkRow(page, 'Pass').getByRole('button', { name: /Record/ }).click();
      await page.keyboard.press((platform === 'macOS' ? 'Meta' : 'Control') + '+Alt+Shift+KeyP');
      await expect.poll(async () => (await lastCall(page, 'hotkey_set'))?.args.action).toBe('pass');
      await hkRow(page, 'Fail').getByRole('button', { name: /Record/ }).click();
      await page.keyboard.press((platform === 'macOS' ? 'Meta' : 'Control') + '+Shift+F6');
      await expect.poll(async () => (await lastCall(page, 'hotkey_set'))?.args.action).toBe('fail');
    });

    test('U4-1b Record calls hotkey_check before hotkey_set', async ({ page }) => {
      await hkRow(page, 'Pass').getByRole('button', { name: /Record/ }).click();
      await page.keyboard.press((platform === 'macOS' ? 'Meta' : 'Control') + '+Alt+Shift+KeyP');
      await expect.poll(() => count(page, 'hotkey_set')).toBe(1);
      const seq = (await calls(page)).map((c) => c.cmd).filter((c) => c === 'hotkey_check' || c === 'hotkey_set');
      expect(seq.indexOf('hotkey_check')).toBeGreaterThanOrEqual(0);
      expect(seq.indexOf('hotkey_check')).toBeLessThan(seq.indexOf('hotkey_set'));
    });

    test(`U13-1 the Capture key shows ${platform} labels`, async ({ page }) => {
      if (platform === 'macOS') await expect(hkRow(page, 'Capture')).toContainText('⇧⌘F8'); // Apple order (F07-3)
      else await expect(hkRow(page, 'Capture')).toContainText('Ctrl+Shift+F8');
    });

    test('U13-1b the help line is the K-R3 hk.help text', async ({ page }) => {
      await expect(pane(page)).toContainText('On a laptop, hold Fn for F-keys.');
    });

    test('U4-1c a key another action has is refused with hk.used', async ({ page }) => {
      await hkRow(page, 'Pass').getByRole('button', { name: /Record/ }).click();
      await page.keyboard.press((platform === 'macOS' ? 'Meta' : 'Control') + '+Shift+F8');
      await expect(hkRow(page, 'Pass')).toContainText(/is already used by Capture\. Press another key, or clear it from Capture first\./);
      expect((await calls(page, 'hotkey_set')).filter((c) => c.args.action === 'pass')).toEqual([]);
    });
  });
}

// ---------------------------------------------------------------- U6
test.describe('U6. Connect tests the pasted token first', () => {
  const JIRA_NO_TOKEN = { jira: true, jiraHasToken: false };

  test('U6-1 ★ a good token: Connect saves it and clears the field', async ({ page }) => {
    await openSettings(page, JIRA_NO_TOKEN, 'Jira');
    const token = pane(page).getByRole('textbox', { name: 'API token' });
    await token.fill('ATATT-good');
    await pane(page).getByRole('button', { name: 'Connect' }).click();
    await expect.poll(async () => (await lastCall(page, 'jira_connect'))?.args).toEqual({ token: 'ATATT-good' });
    await expect(token).toHaveValue('');
    expect(await count(page, 'jira_set_token')).toBe(0); // no save before the test
    expect(await page.content()).not.toContain('ATATT-good');
  });

  test('U6-1b ★ a bad token: nothing saved, the field keeps it, the reason shows', async ({ page }) => {
    await openSettings(page, { ...JIRA_NO_TOKEN, jiraConnect: 'bad' }, 'Jira');
    const token = pane(page).getByRole('textbox', { name: 'API token' });
    await token.fill('ATATT-bad');
    await pane(page).getByRole('button', { name: 'Connect' }).click();
    await expect(pane(page)).toContainText(/401/);
    await expect(token).toHaveValue('ATATT-bad');
    expect((await K.mockSettings(page)).jiraHasToken).toBeFalsy();
  });

  test('U6-1c "Can\'t reach" offers Save anyway', async ({ page }) => {
    await openSettings(page, { ...JIRA_NO_TOKEN, jiraConnect: 'unreachable' }, 'Jira');
    await pane(page).getByRole('textbox', { name: 'API token' }).fill('ATATT-x');
    await pane(page).getByRole('button', { name: 'Connect' }).click();
    await expect(pane(page)).toContainText("Can't reach Jira right now.");
    await pane(page).getByRole('button', { name: 'Save anyway' }).click();
    await expect.poll(async () => (await lastCall(page, 'jira_token_save'))?.args).toEqual({ token: 'ATATT-x' });
  });

  test('U6-1d ★ leaving Settings with an untested token asks; Discard leaves and saves nothing', async ({ page }) => {
    await openSettings(page, JIRA_NO_TOKEN, 'Jira');
    await pane(page).getByRole('textbox', { name: 'API token' }).fill('ATATT-untested');
    await page.locator('#settings-back').click();
    await expect(page.getByText("Your new token isn't saved.")).toBeVisible();
    await page.getByRole('button', { name: 'Discard' }).click();
    await expectOnly(page, 'home');
    expect(await count(page, 'jira_connect') + await count(page, 'jira_token_save') + await count(page, 'jira_set_token')).toBe(0);
  });

  test('U6-1e Esc with an untested token also asks (not a silent loss)', async ({ page }) => {
    await openSettings(page, JIRA_NO_TOKEN, 'Jira');
    await pane(page).getByRole('textbox', { name: 'API token' }).fill('ATATT-untested');
    await page.locator('#settings-title').click();
    await page.keyboard.press('Escape');
    await expect(page.getByText("Your new token isn't saved.")).toBeVisible();
    await page.getByRole('button', { name: 'Save without testing' }).click();
    await expect.poll(async () => (await lastCall(page, 'jira_token_save'))?.args).toEqual({ token: 'ATATT-untested' });
  });

  test('BASIC double-click Connect sends one jira_connect', async ({ page }) => {
    await openSettings(page, JIRA_NO_TOKEN, 'Jira');
    await pane(page).getByRole('textbox', { name: 'API token' }).fill('ATATT-good');
    await pane(page).getByRole('button', { name: 'Connect' }).dblclick();
    await page.waitForTimeout(300);
    expect(await count(page, 'jira_connect')).toBe(1);
  });

  test('E4 an unused token for an old email is offered for removal (e4.unused)', async ({ page }) => {
    await openSettings(page, { jira: true, unusedTokens: ['old.me@example.com'] }, 'Jira');
    await expect(page.getByText("A saved token for old.me@example.com isn't used any more.").locator('visible=true')).toBeVisible();
    await page.getByRole('button', { name: 'Remove it' }).locator('visible=true').first().click();
    await expect(page.getByText("A saved token for old.me@example.com isn't used any more.")).toHaveCount(0);
  });
});

// ---------------------------------------------------------------- X-1
test.describe('X-1. The Undo hotkey never undoes a Review removal', () => {
  test('X-1 ★ remove Fig 1.2 in Review, back to the bar, Undo hotkey: Fig 1.2 stays removed', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    const review = page.locator('#m-review');
    if (!(await review.isVisible())) await page.click('#btn-more');
    await review.click();
    await expectOnly(page, 'review');
    await reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' }).click();
    await page.locator('#review-back').click();
    await expectOnly(page, 'bar');
    await K.waitListener(page, 'hotkey');
    await K.emit(page, 'hotkey', { action: 'undo' });
    await page.waitForTimeout(300);
    expect(await count(page, 'evidence_restore')).toBe(0);
    const v = (await invoke(page, 'run_view')).ok;
    expect(v.removed.map((r) => r.label)).toContain('Step 1 image · 14:05:01 IST'); // Fig 1.2, labelled as session.rs does (F13-13)
  });
});

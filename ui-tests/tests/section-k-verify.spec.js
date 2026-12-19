// Section K3 + K-R3: Verify run screen states (UI shows what verify_run returns). The hashing, path
// safety and exit codes are proven in Rust (K3-1..K3-3); these tests cover entry points and states.
const { test, expect } = require('@playwright/test');
const K = require('./section-k-helpers');
const { boot, count, lastCall, expectOnly, startRun, finish, exportAll, recentRow, emit } = K;

const verifyView = (page) => page.getByRole('dialog', { name: 'Verify a run folder' });
const folderLink = (page) => page.locator('#home').getByRole('link', { name: 'Verify a run folder…' }).or(page.locator('#home').getByRole('button', { name: 'Verify a run folder…' }));

test.describe('K3 Verify entry points', () => {
  test('each Recent runs row has "Verify files"; it calls verify_run with that runId', async ({ page }) => {
    await boot(page, { verify: 'ok' });
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
    await expect.poll(async () => (await lastCall(page, 'verify_run'))?.args).toEqual({ runId: 'past-1' });
    await expect(verifyView(page)).toBeVisible();
  });

  test('"Verify a run folder…" under Recent runs opens the folder picker (verify_run with no args)', async ({ page }) => {
    await boot(page, { verify: 'ok' });
    await folderLink(page).click();
    await expect.poll(async () => (await lastCall(page, 'verify_run'))?.args).toEqual({});
  });

  test('picker cancelled (null): nothing shows, no error', async ({ page }) => {
    await boot(page, { verify: 'cancel' });
    await folderLink(page).click();
    await expect.poll(() => count(page, 'verify_run')).toBe(1);
    await expectOnly(page, 'home');
    await expect(page.locator('#home .error:visible, [role=alert]:visible')).toHaveCount(0);
  });

  test('Done has no Verify (K-R3 cut)', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await exportAll(page);
    await expect(page.locator('#done').getByRole('button', { name: /Verify/ })).toHaveCount(0);
  });

  test('a run never exported has no "Verify files" (nothing to verify)', async ({ page }) => {
    await boot(page);
    await expect(recentRow(page, 'Reset the password').getByRole('button', { name: /Verify files/ })).toHaveCount(0);
  });
});

test.describe('K3 Verify results', () => {
  test('all unchanged: v.ok summary and v.note', async ({ page }) => {
    await boot(page, { verify: 'ok' });
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
    await expect(verifyView(page)).toContainText(/All \d+ files are unchanged since export\./);
    await expect(verifyView(page)).toContainText("This compares files with the run's file list. Edits to both can't be caught here. Check against Jira can.");
  });

  test('one changed: v.bad names the file; each row shows its state', async ({ page }) => {
    await boot(page, { verify: 'changed' });
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
    await expect(verifyView(page)).toContainText(/1 changed: \S+\.png/);
    await expect(verifyView(page)).toContainText('Changed');
    await expect(verifyView(page)).toContainText('Unchanged');
  });

  test('every row state uses the v.rows wording', async ({ page }) => {
    await boot(page, { verify: 'mixed' });
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
    for (const w of ['Unchanged', 'Changed', 'Missing', "Can't read", 'Extra file', 'Not a regular file', 'Name clash', 'Removed (as recorded)', 'Removed but still here', 'Not checked: points outside the folder']) {
      await expect(verifyView(page)).toContainText(w);
    }
  });

  test('not a run folder: names the folder, no app-only "Choose" wording (F15-8)', async ({ page }) => {
    await boot(page, { verify: 'notRun' });
    await folderLink(page).click();
    await expect(page.getByText("No manifest.json in /Users/demo/Testmate QA Evidence Results/2026-12-17/TC-010. This isn't an exported run folder.")).toBeVisible();
  });

  test('export unfinished: v.unfinished', async ({ page }) => {
    await boot(page, { verify: 'unfinished' });
    await folderLink(page).click();
    await expect(page.getByText("This export didn't finish. Export the run again.")).toBeVisible();
  });

  test('a progress line while it hashes (verify-progress events)', async ({ page }) => {
    await boot(page, { verify: 'ok', verifyDelayMs: 1500 });
    await K.waitListener(page, 'verify-progress');
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
    await emit(page, 'verify-progress', { done: 3, total: 14 });
    await expect(page.getByText(/3\s*(of|\/)\s*14/)).toBeVisible();
  });

  test('BASIC double-click "Verify files" runs one verify', async ({ page }) => {
    await boot(page, { verify: 'ok', verifyDelayMs: 500 });
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).dblclick();
    await page.waitForTimeout(800);
    expect(await count(page, 'verify_run')).toBe(1);
  });

  test('BASIC Esc closes the result and focus returns to the row\'s "Verify files"', async ({ page }) => {
    await boot(page, { verify: 'ok' });
    const btn = recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ });
    await btn.click();
    await expect(verifyView(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(verifyView(page)).toBeHidden();
    await expect(btn).toBeFocused();
  });

  test('a long, RTL file name shows whole and does not break the layout', async ({ page }) => {
    await boot(page, { verify: 'changed' });
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
    await expect(verifyView(page)).toContainText(/changed: /);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
    expect(overflow).toBe(false);
  });
});

test.describe('K3 Check against Jira (UI only)', () => {
  for (const [mode, text] of [
    ['match', /Jira record: manifest\.json matches the upload record for v2 on QA-1388/],
    ['differs', /Jira record: manifest\.json differs from the upload record for v2 on QA-1388: the file list was changed after upload/],
    ['notFound', /Jira record: No Testmate upload record for this run on QA-1388\./],
    ['olderVersion', /Jira record: Matches an earlier version \(v2\), not the latest \(v3\) on QA-1388/],
    ['noRecordForVersion', /Jira record: No matching upload for this report version \(v2\) on QA-1388/],
    ['edited', /was edited after it was posted, so it can't be trusted/],
  ]) {
    test(`${mode}: v.jira`, async ({ page }) => {
      await boot(page, { jira: true, verify: 'ok', verifyJira: mode });
      await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
      await verifyView(page).getByRole('button', { name: 'Check against Jira' }).click();
      await expect(verifyView(page)).toContainText(text);
      expect(await count(page, 'jira_prepare')).toBe(0); // sends nothing, no privacy check
    });
  }

  test('Jira off: no "Check against Jira"', async ({ page }) => {
    await boot(page, { verify: 'ok' });
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
    await expect(verifyView(page).getByRole('button', { name: 'Check against Jira' })).toHaveCount(0);
  });
});

// F15 review fixes (docs/review/F15-verify.md). ★ = fails on the code before the fix.
test.describe('F15 Verify fixes', () => {
  const openRow = async (page) => {
    await recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ }).click();
    await expect(verifyView(page)).toBeVisible();
  };

  test('★ F15-1: Jira "differs" turns the files verdict red; one verdict, labelled Files / Jira record', async ({ page }) => {
    await boot(page, { jira: true, verify: 'ok', verifyJira: 'differs' });
    await openRow(page);
    await expect(page.locator('#verify-summary')).toHaveText(/^Files: All \d+ files are unchanged since export\.$/);
    await verifyView(page).getByRole('button', { name: 'Check against Jira' }).click();
    await expect(page.locator('#verify-jira-result')).toHaveText(/^Jira record: /);
    await expect(page.locator('#verify-summary')).toHaveClass(/\bbad\b/);
    await expect(page.locator('#verify-summary')).toContainText("can't be relied on");
  });

  test('★ F15-1: Jira "match" next to a changed file says what matched (manifest.json), files stay warn', async ({ page }) => {
    await boot(page, { jira: true, verify: 'changed', verifyJira: 'match' });
    await openRow(page);
    await verifyView(page).getByRole('button', { name: 'Check against Jira' }).click();
    await expect(page.locator('#verify-jira-result')).toContainText('manifest.json matches');
    await expect(page.locator('#verify-summary')).toHaveClass(/\bwarn\b/);
  });

  test('★ F15-2: no issue recorded: a plain sentence, never "… on " with an empty key', async ({ page }) => {
    await boot(page, { jira: true, verify: 'ok', verifyJira: 'noKey' });
    await openRow(page);
    await verifyView(page).getByRole('button', { name: 'Check against Jira' }).click();
    await expect(page.locator('#verify-jira-result')).toHaveText('Jira record: No Jira issue is recorded for this run, so there is nothing to compare.');
    await expect(verifyView(page)).not.toContainText(/on \s*$/);
  });

  test('★ F15-3: at 200% zoom (500×380) the file list keeps a usable height', async ({ page }) => {
    await page.setViewportSize({ width: 500, height: 380 });
    await boot(page, { verify: 'mixed' });
    await openRow(page);
    const h = await page.locator('#verify-rows').evaluate((n) => n.getBoundingClientRect().height);
    expect(h).toBeGreaterThanOrEqual(100);
  });

  test('★ F15-5: the verdict is in the live region; the folder path is not', async ({ page }) => {
    await boot(page, { verify: 'changed' });
    await openRow(page);
    const live = await page.locator('#verify-summary').evaluate((n) => n.closest('[role="status"],[aria-live]')?.id ?? null);
    expect(live).toBe('verify-verdict');
    const path = await page.locator('#verify-folder-path').evaluate((n) => ({ tag: n.tagName, live: !!n.closest('[role="status"],[aria-live],output') }));
    expect(path).toEqual({ tag: 'P', live: false });
    await expect(verifyView(page)).toHaveAttribute('aria-describedby', /verify-verdict/);
  });

  test('★ F15-6/F15-15: Copy result copies the Rust result block (manifest SHA-256, verdict last) plus the Jira line', async ({ page }) => {
    await page.addInitScript(() => {
      window.__copied = [];
      Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (t) => { window.__copied.push(t); } }, configurable: true });
    });
    await boot(page, { jira: true, verify: 'changed', verifyJira: 'match' });
    await openRow(page);
    await verifyView(page).getByRole('button', { name: 'Check against Jira' }).click();
    await expect(page.locator('#verify-jira-result')).toContainText('matches');
    await verifyView(page).getByRole('button', { name: 'Copy result' }).click();
    await expect(verifyView(page).getByRole('button', { name: 'Copied' })).toBeVisible();
    const text = await page.evaluate(() => window.__copied[0]);
    expect(text).toContain('manifest.json SHA-256: 674a8ff6');
    expect(text).toContain('Run: past-1 · report version 2 · manifest version 1');
    const lines = text.trim().split('\n');
    expect(lines.at(-2)).toBe('Result: 1 changed: images/fig-3.png');
    expect(lines.at(-1)).toMatch(/^Jira record: manifest\.json matches/);
    await expect(page.locator('#verify-meta')).toContainText('exported 2026-12-18 14:41 UTC by Testmate 0.1.0');
  });

  test('F15-4: a manifest from an older Testmate says the export time is not recorded', async ({ page }) => {
    await boot(page, { verify: 'old' });
    await openRow(page);
    await expect(page.locator('#verify-meta')).toContainText('export time not recorded');
  });

  test('★ P2-2: planted names show escaped with a flag; no bidi or newline reaches the screen', async ({ page }) => {
    await boot(page, { verify: 'odd' });
    await openRow(page);
    await expect(verifyView(page)).toContainText('images/evil\\u{202e}gnp.exe');
    await expect(verifyView(page).getByText('Hidden characters in name')).toHaveCount(2);
    const raw = await page.locator('#verify-modal').evaluate((n) => n.innerText);
    expect(raw.includes('\u202e')).toBe(false);
    expect(raw).not.toMatch(/^Result: All 14 files are unchanged/m);
  });

  test('★ F15-11: the error state has "Choose another folder…", which opens the picker again', async ({ page }) => {
    await boot(page, { verify: 'notRun' });
    await folderLink(page).click();
    const choose = verifyView(page).getByRole('button', { name: 'Choose another folder…' });
    await expect(choose).toBeFocused();
    await choose.click();
    await expect.poll(() => count(page, 'verify_run')).toBe(2);
    expect((await lastCall(page, 'verify_run')).args).toEqual({});
  });

  for (const [mode, text] of [['newer', 'This run was exported by a newer Testmate (manifest version 2). Update Testmate to verify it.'], ['nothing', 'manifest.json lists no files, so there is nothing to verify.']]) {
    test(`F15-10 / P2-7 (${mode}): the Rust sentence is shown (★ in Rust)`, async ({ page }) => {
      await boot(page, { verify: mode });
      await folderLink(page).click();
      await expect(page.locator('#verify-error')).toHaveText(text);
    });
  }

  test('★ F15-20: Cancel stops a long check (verify_cancel), closes, and focus returns', async ({ page }) => {
    await boot(page, { verify: 'ok', verifyDelayMs: 400 });
    const btn = recentRow(page, 'Sign up with email').getByRole('button', { name: /Verify files/ });
    await btn.click();
    const cancel = verifyView(page).getByRole('button', { name: 'Cancel' });
    await expect(cancel).toBeVisible();
    await cancel.click();
    await expect(verifyView(page)).toBeHidden();
    await expect.poll(() => count(page, 'verify_cancel')).toBe(1);
    await expect(btn).toBeFocused();
  });
});

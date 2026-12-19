// F17 (privacy check, UI side), F18 (upload and offline queue) and F19 (Log bug / Link bug)
// Fix-now items, against the mock (docs/review/F17-privacy-check.md, F18-jira-upload.md,
// F19-log-bug.md). ★ tests fail on the ui/ from before the fixes.
const { test, expect } = require('@playwright/test');
const K = require('./section-k-helpers');

const { JIRA, boot, calls, count, expectOnly, startRun, finish, exportAll, failStep, bugDialog, logBugBtn, emit, waitListener, recentRow, tickAndCreate, failedRunInReview, openBugFromReview } = K;

const privacy = (page) => page.getByRole('dialog').filter({ has: page.getByRole('checkbox', { name: /I checked for personal data/ }) });
const progress = (page) => page.locator('#jira-progress-modal [role=dialog]');
const pastRow = (page) => recentRow(page, 'Reset the password');

async function openPrivacyFromDone(page, scenario = JIRA) {
  await boot(page, scenario);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await finish(page);
  await exportAll(page);
  await page.getByRole('button', { name: /^(Upload to Jira|Export and upload)$/ }).locator('visible=true').click();
  await expect(privacy(page)).toBeVisible();
  return privacy(page);
}

async function upload(dlg) {
  await dlg.getByRole('checkbox', { name: /I checked for personal data/ }).check();
  await dlg.getByRole('button', { name: /^Upload$/ }).click();
}

test.describe('F17 privacy check, UI side', () => {
  test('★ F17-5: the result lists what was left out and names the site in the check (P2-1)', async ({ page }) => {
    const dlg = await openPrivacyFromDone(page);
    await expect(dlg).toContainText('on demo.atlassian.net');
    await dlg.getByRole('checkbox', { name: /^Include Fig/ }).first().uncheck();
    await upload(dlg);
    await expect(progress(page)).toContainText(/Uploaded to QA-1423/);
    await expect(progress(page)).toContainText(/Left out: Fig 1\.1\./);
    await expect(progress(page)).toContainText(/2 files and one comment are on QA-1423/);
  });

  test('★ F17-6: the images zip row follows the image ticks', async ({ page }) => {
    const dlg = await openPrivacyFromDone(page, { ...JIRA, settings: { jiraAttachImagesZip: true } });
    const zip = dlg.locator('#privacy-files li').filter({ hasText: /_images\.zip/ });
    const before = await zip.locator('.hint').textContent();
    await dlg.getByRole('checkbox', { name: /^Include Fig/ }).first().uncheck();
    await expect(zip.locator('.hint')).not.toHaveText(before);
  });
});

test.describe('F17 privacy check, more', () => {
  test('★ F17-3: a thumbnail opens full size; arrows move, Include inside is the row tick, Esc closes back to it', async ({ page }) => {
    const dlg = await openPrivacyFromDone(page);
    await dlg.getByRole('button', { name: /^View .*Fig 1\.1 full size$/ }).click();
    const v = page.getByRole('dialog', { name: 'Screenshot full size' });
    await expect(v).toContainText('Fig 1.1 (1 of 2)');
    await page.keyboard.press('ArrowRight');
    await expect(v).toContainText('Fig 1.2 (2 of 2)');
    await v.getByRole('checkbox', { name: 'Include' }).uncheck();
    await page.keyboard.press('Escape');
    await expect(v).toHaveCount(0);
    await expect(privacy(page)).toBeVisible();
    await expect(dlg.getByRole('checkbox', { name: /^Include Fig 1\.2/ })).not.toBeChecked();
    await expect(dlg.getByRole('button', { name: /^View .*Fig 1\.2 full size$/ })).toBeFocused();
  });

  test('★ F17-8 / F17-7: Leave out all images, Include all images; the report rule shows under Files', async ({ page }) => {
    const dlg = await openPrivacyFromDone(page);
    await dlg.getByRole('button', { name: 'Leave out all images' }).click();
    await expect(dlg).toContainText('Sending 2 of 4');
    await dlg.getByRole('checkbox', { name: /I checked for personal data/ }).check();
    await dlg.getByRole('button', { name: 'Include all images' }).click();
    await expect(dlg).toContainText('Sending 4 of 4');
    await expect(dlg.getByRole('checkbox', { name: /I checked for personal data/ })).not.toBeChecked();
    await dlg.getByRole('checkbox', { name: /\.docx/ }).click();
    await dlg.getByRole('checkbox', { name: /\.pdf/ }).click();
    await expect(page.locator('#privacy-files-error')).toHaveText('Keep the Word or PDF report.');
  });

  test('★ F17-9: a missing issue reads "Can\'t upload yet" with Change issue key', async ({ page }) => {
    await boot(page, { ...JIRA, pastRuns: true, jiraQueued: 'queued', jiraError: '404', jiraErrorAt: 'prepare' });
    await pastRow(page).getByRole('button', { name: /Retry now/ }).click();
    const dlg = page.locator('#privacy-modal [role=dialog]');
    await expect(dlg).toContainText("Can't upload yet");
    await dlg.getByRole('button', { name: 'Change issue key' }).click();
    await expect(page.locator('#jira-key-input')).toBeVisible();
  });
});

test.describe('F18 upload and queue', () => {
  test('★ F18-4: Stop after one file reached the issue says so and the run stays as "stopped"', async ({ page }) => {
    const dlg = await openPrivacyFromDone(page, { ...JIRA, jiraUploadDelayMs: 500, pastRuns: true });
    await upload(dlg);
    // Stop once the first file is through.
    await expect(progress(page)).toContainText(/Uploading file 2 of 2/, { timeout: 4000 });
    await page.locator('#jira-cancel').click();
    await page.locator('#jira-stop-yes').click();
    await expect(progress(page)).toContainText('Stopping…');
    await expect(progress(page)).toContainText('Upload stopped. 1 of 2 files is on QA-1423; no comment was added. Retry now sends the rest.', { timeout: 4000 });
    await expect(progress(page)).toContainText('It stays on Home as "Not uploaded · stopped".');
  });

  test('★ F18-4: a stopped item on Home reads "Not uploaded · stopped" with Retry now', async ({ page }) => {
    await boot(page, { ...JIRA, pastRuns: true, jiraQueued: 'stopped' });
    await expect(pastRow(page)).toContainText('Not uploaded · stopped');
    await expect(pastRow(page).getByRole('button', { name: /Retry now/ })).toBeVisible();
  });

  test('★ F18-1: a Reconnect row also has Retry now', async ({ page }) => {
    await boot(page, { ...JIRA, pastRuns: true, jiraQueued: 'reconnect' });
    await expect(pastRow(page).getByRole('button', { name: 'Reconnect' })).toBeVisible();
    await expect(pastRow(page).getByRole('button', { name: /Retry now/ })).toBeVisible();
  });

  test('★ F17 P2-1: an item checked for another site offers "Send to <new site>" and no Retry now', async ({ page }) => {
    await boot(page, { ...JIRA, pastRuns: true, jiraQueued: 'queued', jiraQueuedSite: 'other' });
    await expect(pastRow(page)).toContainText('Not uploaded · other Jira site');
    await expect(pastRow(page)).toContainText('Was for old.atlassian.net');
    await expect(pastRow(page).getByRole('button', { name: /Retry now/ })).toHaveCount(0);
    await pastRow(page).getByRole('button', { name: /^Send .*to demo\.atlassian\.net$/ }).click();
    await expect(privacy(page)).toBeVisible();
    const c = (await calls(page, 'jira_retry')).pop();
    expect(c.args.toNewSite).toBe(true);
    expect(await count(page, 'jira_upload')).toBe(0);
  });

  test('★ F18-2 / F18-20: a background send refreshes Home and shows a toast', async ({ page }) => {
    await boot(page, { ...JIRA, pastRuns: true, jiraQueued: 'queued' });
    await expect(pastRow(page)).toContainText('Not uploaded');
    await waitListener(page, 'jira-queue-changed');
    const before = await count(page, 'app_state');
    await emit(page, 'jira-queue-changed', { sent: [{ kind: 'run', runId: 'past-2', title: 'Reset the password', issueKey: 'QA-1399' }] });
    await expect(page.getByText('Uploaded Reset the password to QA-1399')).toBeVisible();
    await expect.poll(() => count(page, 'app_state')).toBeGreaterThan(before);
  });

  test('★ F18 P2-6: a double click on Retry now opens one check', async ({ page }) => {
    await boot(page, { ...JIRA, pastRuns: true, jiraQueued: 'queued' });
    await pastRow(page).getByRole('button', { name: /Retry now/ }).dblclick();
    await expect(privacy(page)).toBeVisible();
    await page.waitForTimeout(200);
    expect(await count(page, 'jira_retry')).toBe(1);
  });

  test('★ F18-5: a 500 is a Jira problem, not "can\'t reach"', async ({ page }) => {
    const dlg = await openPrivacyFromDone(page, { ...JIRA, jiraError: '500' });
    await upload(dlg);
    await expect(progress(page)).toContainText('Jira had a problem. It tries again by itself.');
    await expect(progress(page)).not.toContainText("Can't reach");
  });

  test('★ F18-11: a pasted issue link gives its key', async ({ page }) => {
    await boot(page, { ...JIRA, pastRuns: true, jiraQueued: 'needsAction' });
    await pastRow(page).getByRole('button', { name: 'Change issue key' }).click();
    await page.locator('#jira-key-input').fill('https://demo.atlassian.net/browse/qa-77');
    await page.locator('#jira-key-input').press('Enter');
    await expect.poll(async () => (await calls(page, 'jira_retry')).pop()?.args?.issueKey).toBe('QA-77');
  });
});

test.describe('F18 Done and Review', () => {
  test('★ F18-8: Done says the run was uploaded and offers Upload again', async ({ page }) => {
    const dlg = await openPrivacyFromDone(page);
    await upload(dlg);
    await expect(progress(page)).toContainText(/Uploaded to QA-1423/);
    await page.locator('#jira-progress-close').click();
    await expect(page.locator('#done-sub')).toHaveText('Saved on this computer and uploaded to QA-1423.');
    await expect(page.locator('#done-jira')).toHaveText('Upload again');
  });

  test('★ F18-9: an expired token offers Jira settings beside the hint', async ({ page }) => {
    await boot(page, { ...JIRA, jiraExpiry: 'expired' });
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await exportAll(page);
    await page.locator('#done-jira-settings').click();
    await expect(page.locator('#settings')).toBeVisible();
  });
});

test.describe('F19 Log bug / Link bug', () => {
  test('★ F19-6: with Jira off, one "Set up Jira" note for the whole Review', async ({ page }) => {
    await boot(page, {});
    await startRun(page);
    await failStep(page, 'one');
    await failStep(page, 'two');
    await finish(page);
    await expect(page.locator('#review-steps .jira-off')).toHaveCount(1);
    await page.locator('#review-steps .jira-off').getByRole('button', { name: 'Set up Jira' }).click();
    await expect(page.locator('#settings')).toBeVisible();
  });

  test('★ F19-1 / F19-5: the result says what happened and opens the bug in Jira', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    await tickAndCreate(dlg);
    await expect(dlg).toContainText(/Bug [A-Z]+-\d+ created and linked to QA-1423\./);
    const open = dlg.getByRole('button', { name: /^Open [A-Z]+-\d+ in Jira$/ });
    await open.click();
    const c = (await calls(page, 'open_link')).pop();
    expect(c.args.what).toBe('jiraBug');
    expect(c.args.key).toMatch(/^[A-Z]+-\d+$/);
  });

  test('★ F19-2: Cancel in Log bug from the Fail panel never moves to the next step', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await page.click('#btn-fail');
    await page.locator('#panel textarea').fill('Cart empty after add');
    await logBugBtn(page.locator('#panel')).click();
    await expect(bugDialog(page)).toBeVisible();
    await bugDialog(page).getByRole('button', { name: 'Cancel' }).click();
    await expectOnly(page, 'bar');
    await expect(page.locator('#bar')).toContainText(/Step 1 of/);
  });

  test('★ F19 P2-3: the summary is counted in UTF-16 units, as Jira counts it', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    await dlg.getByLabel(/Summary/).fill('😀'.repeat(128));
    await K.bugTick(dlg).check();
    await K.createBugBtn(dlg).click();
    await expect(dlg).toContainText('Summary is too long (256 / 255).');
    expect(await count(page, 'jira_bug_create')).toBe(0);
  });

  test('★ F19 P2-4: Create sends the test-data choice; an optional field reads "Jira default"', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    await expect(dlg.locator('#bug-fields option').first()).toHaveText('Jira default');
    await K.bugTick(dlg).check();
    await K.createBugBtn(dlg).click();
    await expect.poll(() => count(page, 'jira_bug_create')).toBe(1);
    const c = (await calls(page, 'jira_bug_create')).pop();
    expect(c.args.omitTestData).toBe(false);
  });

  test('★ F19-4: a queued bug names its step and Remove asks first', async ({ page }) => {
    await boot(page, { ...JIRA, pastRuns: true, bugQueued: true });
    await expect(pastRow(page)).toContainText('Bug for step 2 queued (not created)');
    await pastRow(page).getByRole('button', { name: /^Remove the queued bug for step 2/ }).click();
    await expect(pastRow(page)).toContainText('Remove the queued bug for step 2? It will not be created.');
    expect(await count(page, 'jira_queue_remove')).toBe(0);
    await pastRow(page).getByRole('button', { name: 'Keep' }).click();
    expect(await count(page, 'jira_queue_remove')).toBe(0);
  });
});

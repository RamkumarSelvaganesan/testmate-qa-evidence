// Section K: Review restore (E6), the E3 trash prompt inside export, step delete with Undo (K-R3 UX 11),
// X-2, and the Jira-off line (b.jiraoff). docs/dev/test-plan.md section K.
const { test, expect } = require('@playwright/test');
const K = require('./section-k-helpers');
const { boot, calls, count, lastCall, expectOnly, startRun, finish, exportAll, failStep, reviewCard, topDialog, invoke, includeBoxes } = K;

const removedList = (page) => page.locator('#review').getByRole('region', { name: /Removed \(\d+\)/ })
  .or(page.locator('#review').locator('section, details, div').filter({ has: page.getByText(/^Removed \(\d+\)/) }).last());

/** Export, remove Fig 1.2 in Review, then press Export again (older reports now show a removed image). */
async function exportAgainAfterRemoval(page, scenario) {
  await reviewWithTwoImages(page, scenario);
  await exportAll(page);
  await page.locator('#done-review').click();
  await reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' }).click();
  await page.click('#export');
  const prompt = page.getByRole('button', { name: /^(Move to Trash|Delete)$/ }).locator('visible=true');
  for (let i = 0; i < 60 && !(await prompt.count()); i++) {
    if (await page.locator('#evidence-ok').isVisible()) await page.click('#evidence-ok');
    else if (await page.locator('#confirm-ok').isVisible()) await page.click('#confirm-ok');
    else await page.waitForTimeout(50);
  }
}

async function reviewWithTwoImages(page, scenario = {}) {
  await boot(page, scenario);
  await startRun(page);
  await page.click('#btn-capture');
  await page.click('#btn-capture');
  await page.click('#btn-pass');
  await finish(page);
}

test.describe('E6. Undo and Restore', () => {
  test('E6-0 Remove needs no confirm and shows "Removed Fig 1.2 · Undo"; Undo brings it back', async ({ page }) => {
    await reviewWithTwoImages(page);
    await reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' }).click();
    await expect(page.getByText(/Removed Fig 1\.2/)).toBeVisible();
    await page.getByRole('button', { name: 'Undo' }).click();
    await expect.poll(async () => (await lastCall(page, 'evidence_restore'))?.args.evidenceId).toBeTruthy();
    await expect(reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' })).toBeVisible();
  });

  test('E6-1 ★ remove after export, Restore from "Removed (N)" after the toast is gone: image back, run marked changed', async ({ page }) => {
    await page.clock.install();
    await reviewWithTwoImages(page);
    await exportAll(page);
    await page.locator('#done-review').click();
    await expectOnly(page, 'review');
    await reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' }).click();
    await page.clock.fastForward('00:31'); // the 8 s Undo toast is long gone
    await expect(page.getByRole('button', { name: 'Undo' })).toBeHidden();
    const removed = removedList(page);
    await expect(removed).toContainText('Removed (1)');
    await removed.getByRole('button', { name: /Restore/ }).first().click();
    await expect.poll(() => count(page, 'evidence_restore')).toBe(1);
    await expect(reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' })).toBeVisible();
    await expect(page.getByText('Changed since the last export. Export again to update the report.')).toBeVisible();
    await expect(page.locator('#review').getByText(/^Removed \(\d+\)/)).toBeHidden();
  });

  test('E6-2 after Restore, the upload privacy check lists the image again', async ({ page }) => {
    await reviewWithTwoImages(page, { jira: true });
    await reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' }).click();
    await page.getByRole('button', { name: 'Undo' }).click();
    await expect(reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' })).toBeVisible();
    await page.getByRole('button', { name: /^(Upload to Jira|Export and upload)$/ }).locator('visible=true').click();
    for (let i = 0; i < 20; i++) {
      if (await page.getByRole('checkbox', { name: /I checked/ }).locator('visible=true').count()) break;
      if (await page.locator('#evidence-ok').isVisible()) await page.click('#evidence-ok');
      else if (await page.locator('#confirm-ok').isVisible()) await page.click('#confirm-ok');
      else await page.waitForTimeout(50);
    }
    const dlg = page.getByRole('dialog').filter({ has: page.getByRole('checkbox', { name: /I checked/ }) });
    await expect(dlg).toContainText('Fig 1.2');
    await expect(dlg.locator('img')).toHaveCount(2);
  });

  test('E6-3 Review "Removed (N)" also lists a deleted step with Restore (K-R3 6)', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-pass');
    await finish(page);
    const before = await page.locator('#review-steps > li.stepcard').count();
    // Step 2 has no images and no bugs: deleted with Undo only, no confirm (K-R3 UX 11).
    await reviewCard(page, 2).getByRole('button', { name: 'Delete step 2' }).click();
    await expect.poll(async () => (await lastCall(page, 'step_delete'))?.args.stepId).toBeTruthy();
    await expect(page.getByText(/Step 2 deleted/)).toBeVisible();
    const removed = removedList(page);
    await expect(removed).toContainText('Removed (1)');
    await removed.getByRole('button', { name: /Restore/ }).first().click();
    await expect.poll(() => count(page, 'step_restore')).toBe(1);
    await expect(page.locator('#review-steps > li.stepcard')).toHaveCount(before);
  });

  test('E6-4 a step with images still asks before delete (K-R3 UX 11), then offers Undo', async ({ page }) => {
    await reviewWithTwoImages(page);
    await reviewCard(page, 1).getByRole('button', { name: 'Delete step 1' }).click();
    expect(await count(page, 'step_delete')).toBe(0);
    await expect(reviewCard(page, 1)).toContainText(/Delete step 1 and its 2 screenshots/);
    await reviewCard(page, 1).getByRole('button', { name: /^Delete/ }).last().click();
    await expect.poll(() => count(page, 'step_delete')).toBe(1);
    await page.getByRole('button', { name: 'Undo' }).click();
    await expect.poll(() => count(page, 'step_restore')).toBe(1);
  });

  test('BASIC focus after Remove lands somewhere sensible (not lost to <body>)', async ({ page }) => {
    await reviewWithTwoImages(page);
    await reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' }).click();
    await expect.poll(() => page.evaluate(() => document.activeElement && document.activeElement !== document.body)).toBe(true);
  });
});

test.describe('X-2. Delete a step with a draft and a queued bug, then Undo', () => {
  test('X-2 the confirm names the queued bug; Undo brings back the bug and the draft', async ({ page }) => {
    await boot(page, { jira: true, bugError: 'offline' });
    await startRun(page);
    await page.click('#btn-capture');
    await failStep(page, 'Cart is empty');
    await finish(page);
    const dlg = await K.openBugFromReview(page, 1);
    await K.tickAndCreate(dlg);
    await expect(page.getByText(/No connection\. The bug is saved and will be created when you're back online\./)).toBeVisible();
    await topDialog(page).getByRole('button', { name: /Close|OK|Done/ }).first().click().catch(() => {});
    await expect(reviewCard(page, 1)).toContainText('Bug queued (not created)');
    // A Skip draft on step 1 (kept in the session).
    const stepId = (await invoke(page, 'run_view')).ok.steps[0].id;
    await invoke(page, 'draft_save', { stepId, status: 'skipped', text: 'skip draft words' });

    await reviewCard(page, 1).getByRole('button', { name: 'Delete step 1' }).click();
    await expect(reviewCard(page, 1)).toContainText(/queued|Bug/); // K-R2 14: the confirm names bugs and queued items
    await reviewCard(page, 1).getByRole('button', { name: /^Delete/ }).last().click();
    await expect.poll(() => count(page, 'step_delete')).toBe(1);
    await page.getByRole('button', { name: 'Undo' }).click();
    await expect.poll(() => count(page, 'step_restore')).toBe(1);
    await expect(reviewCard(page, 1)).toContainText('Bug queued (not created)');
    const st = (await invoke(page, 'run_view')).ok.steps[0];
    expect(st.draft).toMatchObject({ status: 'skipped', text: 'skip draft words' });
    const q = (await invoke(page, 'jira_queue')).ok;
    expect(q.filter((x) => x.kind === 'bug')).toHaveLength(1);
  });
});

test.describe('E3. Trash prompt inside export', () => {
  test('E3 one older report: exact singular text; Move to Trash is the default and answers trash', async ({ page }) => {
    await exportAgainAfterRemoval(page, { trashPrompt: 'trash' });
    await expect(page.getByText('1 older report here still shows a screenshot you removed. Move it to the Trash?', { exact: true })).toBeVisible({ timeout: 5000 });
    const trash = page.getByRole('button', { name: 'Move to Trash' });
    await expect(trash).toBeFocused();
    await page.keyboard.press('Enter');
    await expect.poll(async () => (await lastCall(page, 'export_trash_answer'))?.args.choice).toBe('trash');
    await expectOnly(page, 'done');
  });

  test('E3 Keep answers keep; nothing is moved', async ({ page }) => {
    await exportAgainAfterRemoval(page, { trashPrompt: 'trash' });
    await page.getByRole('button', { name: 'Keep' }).click();
    await expect.poll(async () => (await lastCall(page, 'export_trash_answer'))?.args.choice).toBe('keep');
  });

  test('E3 two older reports: exact plural text', async ({ page }) => {
    await exportAgainAfterRemoval(page, { trashPrompt: 'trash' });
    await page.getByRole('button', { name: 'Keep' }).click();
    await expectOnly(page, 'done');
    await page.locator('#done-review').click();
    await reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.1' }).click();
    await page.click('#export');
    const prompt = page.getByRole('button', { name: 'Move to Trash' }).locator('visible=true');
    for (let i = 0; i < 60 && !(await prompt.count()); i++) {
      if (await page.locator('#evidence-ok').isVisible()) await page.click('#evidence-ok');
      else if (await page.locator('#confirm-ok').isVisible()) await page.click('#confirm-ok');
      else await page.waitForTimeout(50);
    }
    await expect(page.getByText('2 older reports here still show a screenshot you removed. Move them to the Trash?', { exact: true })).toBeVisible();
  });

  test('E3 a drive with no Trash asks "Delete the N older reports for good?"', async ({ page }) => {
    await exportAgainAfterRemoval(page, { trashPrompt: 'noTrash' });
    await expect(page.getByText('This drive has no Trash. Delete the 1 older report for good?', { exact: true })).toBeVisible({ timeout: 5000 });
    await expect(page.getByRole('button', { name: 'Move to Trash' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Delete', exact: true }).click();
    await expect.poll(async () => (await lastCall(page, 'export_trash_answer'))?.args.choice).toBe('delete');
  });

  test('E3 Esc on the trash prompt is "Keep", never a silent delete', async ({ page }) => {
    await exportAgainAfterRemoval(page, { trashPrompt: 'trash' });
    await expect(page.getByRole('button', { name: 'Move to Trash' })).toBeVisible({ timeout: 5000 });
    await page.keyboard.press('Escape');
    const ans = await calls(page, 'export_trash_answer');
    expect(ans.every((c) => c.args.choice === 'keep')).toBe(true);
  });
});

test.describe('b.jiraoff. Jira off', () => {
  test('a Review Fail step shows one quiet line and no bug buttons', async ({ page }) => {
    const card = await K.failedRunInReview(page, {});
    await expect(card.getByText('Log bugs straight to Jira: set up Jira in Settings.')).toBeVisible();
    await expect(K.logBugBtn(card)).toHaveCount(0);
    await expect(K.linkBugBtn(card)).toHaveCount(0);
    await expect(page.getByText('Log bugs straight to Jira: set up Jira in Settings.')).toHaveCount(1);
  });

  test('a Pass step shows no Jira-off line', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-pass');
    await finish(page);
    await expect(reviewCard(page, 1).getByText('Log bugs straight to Jira')).toHaveCount(0);
  });

  test('Jira on without a token: bug buttons disabled with b.notoken as visible text', async ({ page }) => {
    const card = await K.failedRunInReview(page, { jira: true, jiraHasToken: false });
    await expect(K.logBugBtn(card)).toBeDisabled();
    await expect(card.getByText('Add your Jira token in Settings to log bugs.')).toBeVisible();
  });
});

test.describe('F13-13 Removed rows', () => {
  test('★ a deleted step is named (not numbered), its label survives other restores, and an image row has a thumbnail', async ({ page }) => {
    await reviewWithTwoImages(page);
    await reviewCard(page, 1).getByRole('button', { name: 'Remove Fig 1.2' }).click();
    const rows = page.locator('#removed-list > li');
    await expect(rows).toHaveCount(1);
    await expect(rows.first()).toContainText('Step 1 image · 14:05:01 IST');
    await expect(rows.first().locator('img.removed-thumb')).toHaveAttribute('src', /^data:image\//);
    const name3 = (await reviewCard(page, 3).locator('.steptext').first().innerText()).trim().replace(/^\d+\.\s*/, '');
    await reviewCard(page, 2).getByRole('button', { name: 'Delete step 2' }).click();
    await expect(rows).toHaveCount(2);
    await reviewCard(page, 2).getByRole('button', { name: 'Delete step 2' }).click(); // the old step 3
    await expect(rows).toHaveCount(3);
    const old3 = rows.filter({ hasText: `Step: ${name3}` });
    await expect(old3).toHaveCount(1);
    await expect(page.locator('#removed-list')).not.toContainText(/Step \d+: /);
    await rows.filter({ hasNotText: name3 }).filter({ hasNotText: 'image' }).getByRole('button', { name: /^Restore/ }).click();
    await expect(rows).toHaveCount(2);
    await expect(rows.filter({ hasText: `Step: ${name3}` })).toHaveCount(1);
    await expect(rows.first().locator('img.removed-thumb')).toHaveCount(1);
  });
});

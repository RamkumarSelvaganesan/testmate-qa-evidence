// Screen batch B: Quick run (F04), Run setup (F05), marking (F09), Review (F13),
// Export and Done (F14) and Retest (F16), UI side. ★ tests fail on the ui/ before the batch.
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, openCases, startRun, startQuick, finish, failStep, exportAll } = require('./helpers');

const card = (page, n) => page.locator('#review-steps > li.stepcard').nth(n - 1);
const invoke = (page, cmd, args = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const hotkey = (page, action) => page.evaluate((a) => window.__MOCK_HOTKEY__(a), action);
const order = (page) => page.evaluate(() => window.__MOCK_CALLS__.map((c) => c.cmd));

/** Quick run Setup screen (no tester yet, so the form opens). */
async function quickSetup(page, scenario = {}) {
  await boot(page, { tester: '', ...scenario });
  await page.click('#quick-run');
  await expectOnly(page, 'setup');
}

/** TC-014 step 1 Fail (with a screenshot) → Finish (rest Not run) → Review. */
async function failedReview(page) {
  await boot(page);
  await startRun(page);
  await page.click('#btn-capture');
  await failStep(page, 'Cart stays empty');
  await finish(page);
}

// ---------------------------------------------------------------- F04 Quick run
test.describe('F04 Quick run', () => {
  test('★ F04-8: Finish with captured steps and no result asks; Mark Passed passes them', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    await page.click('#btn-finish');
    await expect(page.locator('#bar-fin')).toBeVisible();
    await expect(page.locator('#fin-q')).toHaveText('1 step has screenshots but no result.');
    await expect(page.locator('#fin-pass')).toBeFocused();
    await page.click('#fin-pass');
    await expectOnly(page, 'review');
    expect((await calls(page, 'run_finish')).pop().args).toEqual({ capturedUnmarked: 'pass' });
    await expect(page.locator('#review-banner')).toContainText('Passed');
  });

  test('★ F04-8: Esc on the question keeps testing and ends nothing', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    await page.click('#btn-finish');
    await page.keyboard.press('Escape');
    await expect(page.locator('#bar-fin')).toBeHidden();
    await expect(page.locator('#btn-finish')).toBeFocused();
    expect(await calls(page, 'run_finish')).toEqual([]);
  });

  test('★ F04-6: the title hint names the default title with the time', async ({ page }) => {
    await quickSetup(page);
    await expect(page.locator('#f-title-hint')).toHaveText(/^Leave empty to use "Quick run \d\d:\d\d"\.$/);
  });

  test('★ F04 P2-1: a typed step name is saved before a hotkey marks the step', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    await page.locator('#step-text-input').fill('Log in page loads');
    await hotkey(page, 'pass');
    await expect.poll(async () => (await invoke(page, 'run_view')).steps[0].status).toBe('pass');
    const seq = (await order(page)).filter((c) => c === 'step_edit' || c === 'run_set_status');
    expect(seq.slice(0, 2)).toEqual(['step_edit', 'run_set_status']);
    expect((await invoke(page, 'run_view')).steps[0].text).toBe('Log in page loads');
  });
});

// ---------------------------------------------------------------- F05 Run setup
test.describe('F05 Run setup', () => {
  test('★ F05-3: every error shows at once under its field, and focus goes to the first', async ({ page }) => {
    await quickSetup(page);
    await page.locator('#f-tester').fill('');
    await page.locator('#f-build').fill('b'.repeat(300));
    await page.locator('#f-jira').fill('not a key');
    await page.click('#start-run');
    await expect(page.locator('#f-tester-error')).toHaveText("Tester can't be empty.");
    await expect(page.locator('#f-build-error')).not.toHaveText('');
    await expect(page.locator('#f-jira-error')).not.toHaveText('');
    for (const id of ['f-tester', 'f-build', 'f-jira']) await expect(page.locator(`#${id}`)).toHaveAttribute('aria-invalid', 'true');
    await expect(page.locator('#f-tester')).toBeFocused();
    await expect(page.locator('#f-tester')).toHaveAccessibleDescription(/Tester can't be empty\./);
    expect(await calls(page, 'run_start')).toEqual([]);
  });

  test('★ F05-13/14: environment is sent, the auto line names OS, screen and locale, and a file value says where it came from', async ({ page }) => {
    await quickSetup(page, { cliRun: { baseUrl: 'https://staging.demo.test', environment: 'staging', file: 'team.yml' } });
    await expect(page.locator('#f-url')).toHaveValue('https://staging.demo.test');
    await expect(page.locator('#f-url-src')).toHaveText('From team.yml');
    await expect(page.locator('#f-env')).toHaveValue('staging');
    await expect(page.locator('#setup-auto')).toContainText('macOS 15.2');
    await expect(page.locator('#setup-auto')).toContainText('en-US');
    // A typed value is the tester's own: the label goes.
    await page.locator('#f-url').fill('https://qa.demo.test');
    await expect(page.locator('#f-url-src')).toHaveText('');
    await page.locator('#f-tester').fill('asha');
    await page.click('#start-run');
    await expectOnly(page, 'bar');
    const a = (await calls(page, 'run_start')).pop().args;
    expect(a.env).toMatchObject({ baseUrl: 'https://qa.demo.test', environment: 'staging', locale: 'en-US' });
    expect(a.env.screen).not.toBe('');
  });

  test('★ F05-6: a late defaults answer never overwrites what the tester typed', async ({ page }) => {
    await page.addInitScript(() => {
      const wrap = () => {
        const inner = window.__TAURI_INTERNALS__.invoke;
        window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
          if (cmd === 'run_setup_defaults') await new Promise((r) => setTimeout(r, 400));
          return inner(cmd, args);
        };
      };
      if (window.__TAURI_INTERNALS__?.invoke) wrap(); else document.addEventListener('DOMContentLoaded', wrap);
    });
    await quickSetup(page, { cliRun: { baseUrl: 'https://staging.demo.test', file: 'team.yml' } });
    await page.locator('#f-url').fill('https://mine.test');
    await page.waitForTimeout(700);
    await expect(page.locator('#f-url')).toHaveValue('https://mine.test');
  });

  test('★ F05-1: picking a case fills its key, but never over a key the tester typed', async ({ page }) => {
    await boot(page, { importView: 'badRows' });
    await openCases(page);
    await page.locator('#setup').getByText('TC-021', { exact: true }).click();
    await expect(page.locator('#f-jira')).toHaveValue('QA-1501');
    await page.locator('#setup').getByText('TC-022', { exact: true }).click();
    await expect(page.locator('#f-jira')).toHaveValue('');
    await page.locator('#f-jira').fill('QA-9');
    await page.locator('#setup').getByText('TC-021', { exact: true }).click();
    await expect(page.locator('#f-jira')).toHaveValue('QA-9');
  });

  test('★ F05-4 / P2-4: with several cases, Enter before a pick says "Pick a case to start."', async ({ page }) => {
    await boot(page, { importView: 'badRows' });
    await openCases(page);
    await expect(page.locator('#start-run')).toBeDisabled();
    await page.locator('#f-build').focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('#start-why')).toHaveText('Pick a case to start.');
    await expect(page.locator('#start-run')).toHaveAccessibleDescription('Pick a case to start.');
    expect(await calls(page, 'run_start')).toEqual([]);
  });
});

// ---------------------------------------------------------------- F09 marking
test.describe('F09 marking', () => {
  test('★ F09-1: Pass shows "Step 1 Pass" with Undo; Undo calls run_undo_mark and the step is Not run again', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-pass');
    await expect(page.locator('#toast')).toContainText('Step 1 Pass');
    await page.locator('#toast').getByRole('button', { name: 'Undo: step 1 back to Not run' }).click();
    expect((await calls(page, 'run_undo_mark')).length).toBe(1);
    await expect.poll(async () => (await invoke(page, 'run_view')).steps[0].status).toBe('notRun');
  });

  test('★ F09-1 / P2-3: one undo list: after capture then Pass, Undo takes back the Pass, then the capture', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await expect(page.locator('#toast')).toContainText('Step 1 Pass');
    await hotkey(page, 'undo');
    await expect.poll(async () => (await invoke(page, 'run_view')).steps[0].status).toBe('notRun');
    await hotkey(page, 'undo');
    await expect.poll(async () => (await invoke(page, 'run_view')).steps[0].images.length).toBe(0);
  });

  test('★ F09-2: a double-click on Pass marks one step', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.locator('#btn-pass').dblclick();
    await expect(page.locator('#bar-title')).toHaveText(/Step 2/);
    await page.waitForTimeout(150);
    const v = await invoke(page, 'run_view');
    expect(v.steps.map((s) => s.status).slice(0, 2)).toEqual(['pass', 'notRun']);
    expect((await calls(page, 'run_set_status')).length).toBe(1);
  });

  test('★ F09-9: Pass sends expectStatus and advance, one call', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-pass');
    expect((await calls(page, 'run_set_status')).pop().args).toMatchObject({ status: 'pass', expectStatus: 'notRun', advance: true });
    expect(await calls(page, 'run_go')).toEqual([]);
  });

  test('★ F09 P2-5 / F09-8: the result button shows pressed, and chips carry a shape', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-pass');
    await page.click('#btn-prev');
    await expect(page.locator('#btn-pass')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#btn-fail')).toHaveAttribute('aria-pressed', 'false');
    await expect(page.locator('#bar-chip')).toHaveAttribute('data-glyph', '✓');
  });

  test('★ F09-7: Finish with Not run steps asks "4 steps are not run. Finish anyway?"', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-pass');
    await page.click('#btn-finish');
    await expect(page.locator('#fin-q')).toHaveText('4 steps are not run. Finish anyway?');
    await expect(page.locator('#fin-no')).toBeFocused();
    await page.click('#fin-no');
    expect(await calls(page, 'run_finish')).toEqual([]);
    await page.click('#btn-finish');
    await page.getByRole('button', { name: 'Finish anyway' }).click();
    await expectOnly(page, 'review');
  });

  test('★ F09-6: when every step has a result, the bar says so and Finish has the focus', async ({ page }) => {
    await boot(page);
    await startRun(page);
    for (let i = 1; i <= 5; i++) {
      await expect(page.locator('#bar-title')).toHaveText(new RegExp(`Step ${i}`));
      if (i > 1) await page.waitForTimeout(420);
      await page.click('#btn-pass');
    }
    await expect(page.locator('#bar-all')).toHaveText('All 5 steps marked. Finish ✓ when ready.');
    await expect(page.locator('#btn-finish')).toBeFocused();
  });

  test('★ F09-10 / F09-8: Review explains the result with counts, Not run cards stand out, Skipped has its own chip', async ({ page }) => {
    await failedReview(page);
    await expect(page.locator('#review-why')).toContainText('Step 1 failed');
    await expect(page.locator('#review-why')).toContainText('1 Fail');
    await expect(page.locator('#review-why')).toContainText('4 Not run');
    await expect(card(page, 2)).toHaveClass(/notrun/);
    await expect(card(page, 1)).not.toHaveClass(/notrun/);
    await page.locator('#review-why').getByRole('button', { name: /4 Not run: go to step 2/ }).click();
    await expect(card(page, 2).locator('.status-menu')).toBeFocused();
    await expect(card(page, 2).locator('.status-menu .chip')).toHaveClass(/notrun/);
  });

  test('★ F09-5: a panel opened from the Result menu goes back to the Result menu after Save', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.evaluate(() => window.__MOCK_EMIT__('hotkey', { action: 'resultMenu' }));
    await expect(page.locator('#bar')).toHaveClass(/result-mode/);
    await page.keyboard.press('f');
    await expectOnly(page, 'panel');
    await page.locator('#panel textarea').fill('Cart stays 0');
    await page.click('#panel-save');
    await expectOnly(page, 'bar');
    await expect(page.locator('#bar')).toHaveClass(/result-mode/);
    await expect(page.locator('#bar-keys')).toBeVisible();
  });

  test('★ F09 P2-1: a re-mark during the run reads "Changed during run" in Review', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await failStep(page, 'Cart stays 0');
    await page.click('#btn-prev');
    await page.click('#btn-pass');
    await finish(page);
    await expect(card(page, 1)).toContainText(/Changed during run: Fail → Pass, .* \(was: Cart stays 0\)\./);
  });
});

// ---------------------------------------------------------------- F13 Review
test.describe('F13 Review', () => {
  test('★ F13 P2-1: choosing the status a step already has changes nothing', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await card(page, 1).locator('.status-menu').click();
    await card(page, 1).getByRole('option', { name: /Pass/ }).click();
    expect(await calls(page, 'review_set_status')).toEqual([]);
    await expect(card(page, 1).locator('.edit-status')).toHaveCount(0);
  });

  test('★ F13-2: Not run → Pass asks for a reason too', async ({ page }) => {
    await failedReview(page);
    await card(page, 2).locator('.status-menu').click();
    await card(page, 2).getByRole('option', { name: /Pass/ }).click();
    await expect(card(page, 2).locator('.edit-status textarea')).toBeFocused();
    expect(await calls(page, 'review_set_status')).toEqual([]);
  });

  test('★ F13-14: the overall result can be set with a reason; the cover note and banner say so', async ({ page }) => {
    await failedReview(page);
    await page.click('#override-open');
    await expect(page.locator('#override-result')).toBeFocused();
    await page.selectOption('#override-result', 'blocked');
    await page.click('#override-save');
    await expect(page.locator('#override-error')).toHaveText('Say why you are setting the overall result.');
    expect(await calls(page, 'run_override')).toEqual([]);
    await page.locator('#override-reason').fill('Step 1 is a known issue, signed off by the lead');
    await page.click('#override-save');
    expect((await calls(page, 'run_override')).pop().args).toEqual({ result: 'blocked', reason: 'Step 1 is a known issue, signed off by the lead' });
    await expect(page.locator('#review-banner')).toHaveText('Overall result: Blocked (set in Review)');
    await expect(page.locator('#review-why')).toContainText('You set the result to Blocked: Step 1 is a known issue, signed off by the lead. The steps say Failed.');
    await expect(page.locator('#override-open')).toBeFocused();
    await page.click('#override-clear');
    expect((await calls(page, 'run_override')).pop().args).toEqual({ result: null, reason: '' });
  });

  test('★ F13 P2-6: a result changed after the run ended is named on Review', async ({ page }) => {
    await failedReview(page);
    await card(page, 1).locator('.status-menu').click();
    await card(page, 1).getByRole('option', { name: /Pass/ }).click();
    await card(page, 1).locator('.edit-status textarea').fill('Fixed in build 42');
    await card(page, 1).getByRole('button', { name: 'Save as Pass' }).click();
    await expect(page.locator('#review-overall-changed')).toHaveText('Overall result changed in Review: Failed → Incomplete.');
    await expect(page.locator('#review-live')).toHaveText('Overall result now Incomplete.');
    await expect(card(page, 1)).toContainText(/Changed in review: Fail → Pass, .* \(was: Cart stays empty; reason: Fixed in build 42\)\./);
  });

  test('★ F13-3: a thumbnail opens full size; arrows move, Esc closes and focus goes back', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    const open = page.getByRole('button', { name: 'Open Fig 1.1 full size' });
    await open.click();
    await expect(page.locator('#viewer-modal')).toBeVisible();
    await expect(page.locator('#viewer-title')).toHaveText('Fig 1.1');
    await expect(page.locator('#viewer-img')).toHaveAttribute('src', /^blob:/);
    expect((await calls(page, 'evidence_preview')).length).toBe(1);
    await page.keyboard.press('ArrowRight');
    await expect(page.locator('#viewer-title')).toHaveText('Fig 1.2');
    await expect(page.locator('#viewer-pos')).toHaveText('2 of 2');
    await page.keyboard.press('Escape');
    await expect(page.locator('#viewer-modal')).toBeHidden();
    await expect(page.getByRole('button', { name: 'Open Fig 1.2 full size' })).toBeFocused();
  });

  test('★ F13-3: Remove inside the viewer removes that image and stays open on the next', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await page.getByRole('button', { name: 'Open Fig 1.1 full size' }).click();
    await page.getByRole('button', { name: 'Remove Fig 1.1' }).last().click();
    expect((await calls(page, 'evidence_remove')).length).toBe(1);
    await expect(page.locator('#viewer-pos')).toHaveText('1 of 1');
    await expect(page.locator('#review-live')).toContainText('removed');
  });

  test('★ QA P7 Q2-3: a file that is not a PNG says so in the viewer, not "missing"', async ({ page }) => {
    await boot(page, { previewNotPng: true });
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await page.getByRole('button', { name: 'Open Fig 1.1 full size' }).click();
    await expect(page.locator('#viewer-missing')).toBeVisible();
    await expect(page.locator('#viewer-missing')).toHaveText("Testmate can't show Fig 1.1: the file is not a PNG screenshot.");
    await expect(page.locator('#viewer-img')).toBeHidden();
  });

  test('a preview that fails for another reason still says the file is missing', async ({ page }) => {
    await page.addInitScript(() => {
      const wrap = () => {
        const inner = window.__TAURI_INTERNALS__.invoke;
        window.__TAURI_INTERNALS__.invoke = (cmd, args) => (cmd === 'evidence_preview' ? Promise.reject('/x/images/fig-1.png: No such file or directory') : inner(cmd, args));
      };
      if (window.__TAURI_INTERNALS__?.invoke) wrap(); else document.addEventListener('DOMContentLoaded', wrap);
    });
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await page.getByRole('button', { name: 'Open Fig 1.1 full size' }).click();
    await expect(page.locator('#viewer-missing')).toHaveText('Image file missing: Fig 1.1. It may have been moved or deleted.');
  });

  test('★ F13-9: a missing image file shows a placeholder, not an error', async ({ page }) => {
    await page.addInitScript(() => {
      const wrap = () => {
        const inner = window.__TAURI_INTERNALS__.invoke;
        window.__TAURI_INTERNALS__.invoke = (cmd, args) => (cmd === 'evidence_thumb' ? Promise.reject('/x/images/fig-1.png: No such file or directory') : inner(cmd, args));
      };
      if (window.__TAURI_INTERNALS__?.invoke) wrap(); else document.addEventListener('DOMContentLoaded', wrap);
    });
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await expect(card(page, 1).locator('.thumb-missing')).toHaveText('Image file missing');
    await expect(page.locator('#review .error')).toHaveText('');
  });

  test('★ F13-8: the last step\'s trash is focusable and says why it is off', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    await finish(page);
    const del = card(page, 1).locator('.del-step');
    expect(await del.evaluate((b) => b.disabled)).toBe(false); // focusable
    await expect(del).toHaveAttribute('aria-disabled', 'true');
    await expect(card(page, 1)).toContainText('A run needs at least one step.');
  });
});

// ---------------------------------------------------------------- F14 Export and Done
test.describe('F14 Export and Done', () => {
  test('★ F14-7: Done names both files and opens each one', async ({ page }) => {
    await failedReview(page);
    await exportAll(page);
    await expect(page.locator('#done-report')).toContainText('.docx');
    await expect(page.locator('#done-report')).toContainText('.pdf');
    await expect(page.locator('#open-report')).toHaveText('Open PDF');
    await page.click('#open-word');
    await page.click('#open-report');
    expect((await calls(page, 'open_output')).map((c) => c.args.what)).toEqual(['docx', 'pdf']);
  });

  test('★ F14-8: the PDF character warning sits above the actions, once, with where it happens', async ({ page }) => {
    await boot(page, { glyphs: [{ step: 0, field: 'Title' }, { step: 1, field: 'Actual result' }, { step: 2, field: 'Step' }, { step: 3, field: 'Step' }, { step: 3, field: 'Expected' }] });
    await startRun(page);
    await page.click('#btn-capture');
    await failStep(page, 'x');
    await finish(page);
    await exportAll(page);
    const w = page.locator('#done-warning');
    await expect(w).toHaveAttribute('role', 'status');
    await expect(w).toHaveText("Some text uses characters the PDF can't show; the Word report has them. Where: cover; steps 1–3.");
    const above = await page.evaluate(() => !!(document.getElementById('done-warning').compareDocumentPosition(document.getElementById('open-report')) & Node.DOCUMENT_POSITION_FOLLOWING));
    expect(above).toBe(true);
  });

  test('★ F14-5 / F14-3: no Trash: Keep has the focus, and Review is locked while the export waits', async ({ page }) => {
    await boot(page, { trashPrompt: 'noTrash' });
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-capture');
    await failStep(page, 'x');
    await finish(page);
    await exportAll(page);
    await page.click('#done-review');
    await page.getByRole('button', { name: 'Remove Fig 1.2' }).click();
    await page.click('#export');
    for (let i = 0; i < 20 && !(await page.locator('#export-trash').isVisible()); i++) {
      if (await page.locator('#confirm-ok').isVisible()) await page.click('#confirm-ok');
      else if (await page.locator('#evidence-ok').isVisible()) await page.click('#evidence-ok');
      else await page.waitForTimeout(50);
    }
    await expect(page.locator('#trash-keep')).toBeFocused();
    await expect(page.locator('#review')).toHaveAttribute('aria-busy', 'true');
    await expect(page.locator('#review-back')).toBeDisabled();
    expect(await page.locator('#review-steps').evaluate((e) => e.inert)).toBe(true);
    await page.click('#trash-keep');
    await expectOnly(page, 'done');
  });

  test('★ F14-6: the export questions are named groups', async ({ page }) => {
    await boot(page);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await finish(page);
    await page.click('#export');
    const box = page.locator('#export-confirm');
    await expect(box).toBeVisible();
    await expect(box).toHaveAttribute('role', 'group');
    await expect(page.getByRole('group', { name: /not run\. Export anyway\?/i })).toBeVisible();
    await expect(page.locator('#confirm-ok')).toHaveAccessibleDescription(/Export anyway\?/);
  });

  test('★ paper size in Settings → Output saves paperSize; the JPEG choice says it loses detail', async ({ page }) => {
    await boot(page);
    await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('tab', { name: 'Output and reports' }).click();
    await expect(page.getByLabel(/JPEG 90/)).toBeVisible();
    await expect(page.locator('#settings')).toContainText('JPEG 90 (smaller files, some loss of detail)');
    await page.getByRole('combobox', { name: /Paper size/ }).selectOption('letter');
    await expect.poll(async () => (await calls(page, 'settings_set')).map((c) => c.args.patch ?? c.args)).toContainEqual(expect.objectContaining({ paperSize: 'letter' }));
  });
});

// ---------------------------------------------------------------- F16 Retest
test.describe('F16 Retest', () => {
  test('★ F16-7: the Build sheet comes first; Cancel creates nothing; Start sends the build', async ({ page }) => {
    await failedReview(page);
    await exportAll(page);
    await expect(page.locator('#retest')).toHaveText('Retest this case');
    await page.click('#retest');
    await expect(page.locator('#retest-modal')).toBeVisible();
    await expect(page.locator('#retest-body')).toContainText('all 5 steps of TC-014');
    await page.keyboard.press('Escape');
    await expect(page.locator('#retest-modal')).toBeHidden();
    await expect(page.locator('#retest')).toBeFocused();
    expect(await calls(page, 'retest_start')).toEqual([]);
    await page.click('#retest');
    await page.locator('#retest-build').fill(' 2.14.1 ');
    await page.click('#retest-go');
    await expectOnly(page, 'bar');
    expect((await calls(page, 'retest_start')).pop().args).toEqual({ build: '2.14.1' });
    await expect(page.locator('#bar-retest')).toBeVisible();
  });

  test('★ F16-3 / F16-6: Review offers Retest for an ended failed run and a retest names its earlier run', async ({ page }) => {
    await failedReview(page);
    await expect(page.locator('#review-retest')).toBeVisible();
    await page.click('#review-retest');
    await page.click('#retest-go');
    await expectOnly(page, 'bar');
    await page.click('#btn-more');
    await page.click('#m-review');
    await expect(page.locator('#review-retest-of')).toHaveText(/^Retest of the run of .+ \(Failed\)\.$/);
    // P2-3: no Retest from a run that is still active.
    await expect(page.locator('#review-retest')).toBeHidden();
  });

  test('★ F16-3: Home marks the retest row', async ({ page }) => {
    await failedReview(page);
    await exportAll(page);
    await page.click('#retest');
    await page.click('#retest-go');
    await expectOnly(page, 'bar');
    await page.click('#btn-more');
    await page.click('#m-stop');
    await page.click('#stop-yes');
    await expectOnly(page, 'review');
    await page.click('#review-back');
    await expectOnly(page, 'home');
    await expect(page.locator('#home .run-row').first()).toContainText('Retest');
  });

  test('★ F16 P2-1: a Quick-run retest shows the earlier screenshot as a reference only', async ({ page }) => {
    await boot(page);
    await startQuick(page);
    await page.click('#btn-capture');
    await page.locator('#step-text-input').fill('Checkout opens');
    await failStep(page, 'Blank page');
    await finish(page);
    await page.click('#review-retest');
    await page.click('#retest-go');
    await expectOnly(page, 'bar');
    const ref = page.locator('#bar-earlier');
    await expect(ref).toBeVisible();
    await expect(ref).toHaveAttribute('alt', 'Earlier run: Fig 1.1 (reference only, not saved in this run)');
    expect((await invoke(page, 'run_view')).steps[0].images).toEqual([]);
    expect((await invoke(page, 'run_view')).steps[0].text).toBe('Checkout opens');
  });
});

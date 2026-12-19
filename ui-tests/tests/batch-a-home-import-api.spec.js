// UI fix batch A: F2 Home (docs/review/F02-home.md), F3 Import (F03-import.md) and the app side of
// F11 Browser extension (F11-extension.md). ★ = fails on the ui/ before this batch.
const { test, expect } = require('@playwright/test');
const { boot, calls, expectOnly, openCases, startRun } = require('./helpers');

const row = (page, title) => page.locator('#recent > li').filter({ hasText: title });
const dialog = (page) => page.locator('#del-run-modal [role=dialog]');
const okBtn = (page) => page.locator('#del-run-ok');

// Wrap the mock's invoke before it is installed (init scripts run in order): `fn(cmd, args, inner)`.
async function wrapInvoke(page, fn) {
  await page.addInitScript((src) => {
    const wrap = new Function(`return (${src})`)();
    let inner;
    const outer = (cmd, a) => wrap(cmd, a, inner);
    window.__TAURI_INTERNALS__ = {};
    Object.defineProperty(window.__TAURI_INTERNALS__, 'invoke', { configurable: true, get: () => outer, set: (f) => { inner = f; } });
  }, fn.toString());
}

test.describe('F2 Home: delete a run', () => {
  test('★ F02-2 the dialog names the report folder and the real file count; no zero counts', async ({ page }) => {
    await boot(page);
    await row(page, 'Sign up with email').locator('.del-run').click();
    await expect(dialog(page)).toContainText('/Users/demo/Testmate QA Evidence Results/2026-12-17/TC-010');
    await expect(dialog(page)).toContainText('(2 report files)');
    await page.keyboard.press('Escape');
    await row(page, 'Reset the password').locator('.del-run').click();
    await expect(dialog(page)).toContainText('3 steps, 2 screenshots.');
    await expect(dialog(page)).not.toContainText('0 report');
    await expect(dialog(page)).toContainText('It moves to the Trash, where you can restore it.');
  });

  test('★ F02-P2-1 Cancel, backdrop and Esc wait while the delete runs; then the toast', async ({ page }) => {
    await boot(page, { runDeleteDelayMs: 600 });
    await row(page, 'Reset the password').locator('.del-run').click();
    await okBtn(page).click();
    await expect(okBtn(page)).toHaveText('Moving to Trash…');
    await expect(page.locator('#del-run-cancel')).toBeDisabled();
    await page.keyboard.press('Escape');
    await page.mouse.click(5, 5);
    await expect(dialog(page)).toBeVisible();
    await expect(page.locator('#toast')).toContainText('Run moved to Trash');
    await expect(dialog(page)).toBeHidden();
    await expect(row(page, 'Reset the password')).toHaveCount(0);
  });

  test('★ F02-P2-1 a slow failing delete shows its error in the open dialog, with the next step', async ({ page }) => {
    await boot(page, { runDeleteDelayMs: 400, runDeleteError: 'trash' });
    await row(page, 'Reset the password').locator('.del-run').click();
    await okBtn(page).click();
    await page.locator('#del-run-cancel').click({ force: true }).catch(() => {});
    await expect(page.locator('#del-run-error')).toHaveText(/^Could not move the run to the Trash: permission denied\. Nothing was deleted\..* Close any app that uses the folder, then try again\.$/);
    await expect(dialog(page)).toBeVisible();
    await expect(page.locator('#toast')).toBeHidden();
  });

  test('★ refused codes show the text only: queued', async ({ page }) => {
    await boot(page, { runDeleteError: 'queued' });
    await row(page, 'Reset the password').locator('.del-run').click();
    await okBtn(page).click();
    await expect(page.locator('#del-run-error')).toHaveText(/^Cancel the upload first: /);
  });

  test('★ F02-1 a row that is uploading cannot be deleted (trash disabled with the reason)', async ({ page }) => {
    await boot(page, { busyRun: 'past-1' });
    const del = row(page, 'Sign up with email').locator('.del-run');
    await expect(del).toBeDisabled();
    await expect(del).toHaveAttribute('title', 'Wait for the upload to finish');
  });

  test('★ partial: the row is gone, the message stays visible with Close', async ({ page }) => {
    await boot(page, { runDeleteError: 'partial' });
    await row(page, 'Sign up with email').locator('.del-run').click();
    await okBtn(page).click();
    await expect(page.locator('#del-run-error')).toContainText('The reports are still in /Users/demo/Testmate QA Evidence Results/2026-12-17/TC-010.');
    await expect(row(page, 'Sign up with email')).toHaveCount(0);
    await expect(okBtn(page)).toBeHidden();
    await page.locator('#del-run-cancel', { hasText: 'Close' }).click();
    await expect(dialog(page)).toBeHidden();
  });

  test('★ F02-P2-5 Windows says Recycle Bin in the dialog, the button and the toast', async ({ page }) => {
    await boot(page, { platform: 'win' });
    await row(page, 'Reset the password').locator('.del-run').click();
    await expect(dialog(page)).toContainText('It moves to the Recycle Bin');
    await expect(dialog(page)).not.toContainText('Trash');
    await okBtn(page).click();
    await expect(page.locator('#toast')).toHaveText('Run moved to Recycle Bin');
  });

  test('★ F02-P2-4 a right-to-left title is isolated from the date in the dialog', async ({ page }) => {
    await wrapInvoke(page, async (cmd, a, inner) => {
      const out = await inner(cmd, a);
      if (cmd === 'app_state') out.recentRuns[0].title = 'تسجيل الدخول';
      return out;
    });
    await boot(page);
    await row(page, 'تسجيل').locator('.del-run').click();
    await expect(dialog(page).locator('bdi', { hasText: 'تسجيل الدخول' })).toHaveCount(1);
    await expect(dialog(page).locator('bdi', { hasText: '17 Dec 2026' })).toHaveCount(1);
  });

  test('★ P2-8 the list is named Recent runs; after a delete focus goes to the next row', async ({ page }) => {
    await boot(page, { olderRuns: 2 });
    await expect(page.getByRole('list', { name: 'Recent runs' })).toBeVisible();
    await row(page, 'Reset the password').locator('.del-run').click();
    await okBtn(page).click();
    await expect(row(page, 'Reset the password')).toHaveCount(0);
    await expect(row(page, 'Older run 1').locator('.del-run')).toBeFocused();
  });
});

test.describe('F2 Home: list and layout', () => {
  test('★ F02-4 Show all runs when older runs exist, and back', async ({ page }) => {
    await boot(page, { olderRuns: 13 });
    await expect(page.locator('#recent > li')).toHaveCount(10);
    await expect(page.locator('#more-runs')).toContainText('Showing the 10 newest of 15 runs.');
    await page.getByRole('button', { name: 'Show all runs (15)' }).click();
    await expect(page.locator('#recent > li')).toHaveCount(15);
    expect((await calls(page, 'runs_all')).length).toBe(1);
    await page.getByRole('button', { name: 'Show fewer' }).click();
    await expect(page.locator('#recent > li')).toHaveCount(10);
  });

  test('no older runs: no Show all runs', async ({ page }) => {
    await boot(page);
    await expect(page.locator('#more-runs')).toBeHidden();
  });

  test('★ F02-9 empty Home offers the sample as the first action', async ({ page }) => {
    await boot(page, { pastRuns: false });
    await page.getByRole('button', { name: 'Try the sample' }).click();
    expect((await calls(page, 'samples_open')).length).toBe(1);
    await expect(page.locator('#home-msg')).toContainText('Sample files are in');
  });

  test('★ F02-8 the queue button says Remove from queue', async ({ page }) => {
    await boot(page, { jiraQueued: true });
    await expect(row(page, 'Reset the password').getByRole('button', { name: 'Remove Reset the password from the upload queue' })).toHaveText('Remove from queue');
  });

  test('★ F02-6 the Review buttons line up whether or not a row has Verify files', async ({ page }) => {
    await page.setViewportSize({ width: 920, height: 720 });
    await boot(page);
    const a = await row(page, 'Sign up with email').getByRole('button', { name: /^Review/ }).boundingBox();
    const b = await row(page, 'Reset the password').getByRole('button', { name: /^Review/ }).boundingBox();
    expect(Math.abs(a.x - b.x)).toBeLessThan(1);
  });

  test('★ F02-P2-3 at 200% zoom the actions wrap under the title, which keeps its width', async ({ page }) => {
    await page.setViewportSize({ width: 460, height: 360 });
    await boot(page);
    const r = row(page, 'Sign up with email');
    const title = await r.locator('.title').boundingBox();
    const review = await r.getByRole('button', { name: /^Review/ }).boundingBox();
    expect(title.width).toBeGreaterThan(300);
    expect(review.y).toBeGreaterThan(title.y + title.height);
  });

  test('★ F02-5 three or more notices fold into one line and Recent runs stays on screen', async ({ page }) => {
    await page.setViewportSize({ width: 920, height: 720 });
    const notices = [1, 2, 3, 4].map((n) => ({ id: `n${n}`, kind: 'cliUnknown', text: `Notice number ${n} needs a look.`, actions: [{ id: 'dismiss', label: 'OK' }] }));
    await boot(page, { notices });
    const t = page.locator('#home-attn-toggle');
    await expect(t).toHaveText('4 things need attention · Show');
    await expect(page.getByText('Notice number 1 needs a look.')).toBeHidden();
    await expect(row(page, 'Sign up with email')).toBeInViewport();
    await t.click();
    await expect(t).toHaveAttribute('aria-expanded', 'true');
    await expect(page.getByText('Notice number 1 needs a look.')).toBeVisible();
  });

  test('one or two notices stay unfolded', async ({ page }) => {
    await boot(page, { notices: [{ id: 'n1', kind: 'cliUnknown', text: 'Only notice.', actions: [{ id: 'dismiss', label: 'OK' }] }] });
    await expect(page.getByText('Only notice.')).toBeVisible();
    await expect(page.locator('#home-attn-toggle')).toBeHidden();
  });
});

test.describe('F3 Import: column mapping (EC-2.04)', () => {
  test('★ a missing Title column opens the mapping dialog; the picked columns import the file', async ({ page }) => {
    await boot(page, { importError: 'missingColumn' });
    await page.click('#open-cases');
    const dlg = page.getByRole('dialog', { name: 'Which columns are Title and Step?' });
    await expect(dlg).toBeVisible();
    await expect(dlg).toContainText('TC-names.csv has no Title column.');
    await expect(page.locator('#map-sheet-wrap')).toBeHidden();
    await expect(page.getByLabel('Title: the test case name')).toHaveValue('Name');
    await expect(page.getByLabel('Step: one step per row')).toHaveValue('Do this');
    await page.getByRole('button', { name: 'Open with these columns' }).click();
    await expectOnly(page, 'setup');
    expect((await calls(page, 'import_open')).pop().args).toEqual({ mapping: { title: 'Name', step: 'Do this' } });
    await expect(page.locator('#case-list')).toContainText('TC-1');
  });

  test('★ the same column twice is refused; Cancel goes back to Open test cases', async ({ page }) => {
    await boot(page, { importError: 'missingColumn' });
    await page.click('#open-cases');
    await page.getByLabel('Step: one step per row').selectOption('Name');
    await page.getByLabel('Title: the test case name').selectOption('Name');
    await page.getByRole('button', { name: 'Open with these columns' }).click();
    await expect(page.locator('#map-error')).toHaveText('Pick different columns for Title and Step.');
    await page.getByRole('button', { name: 'Cancel' }).click();
    await expect(page.locator('#map-modal')).toBeHidden();
    await expect(page.locator('#open-cases')).toBeFocused();
  });

  test('★ a workbook asks for the sheet too and sends it', async ({ page }) => {
    await boot(page, { importError: 'missingColumnSheets' });
    await page.click('#open-cases');
    await expect(page.getByLabel('Sheet')).toHaveValue('Cases');
    await expect(page.getByLabel('Title: the test case name')).toHaveValue('Name');
    await expect(page.getByLabel('Step: one step per row')).toHaveValue('Action');
    await page.getByLabel('Sheet').selectOption('Cover');
    await expect(page.locator('#map-error')).toContainText('fewer than two columns');
    await expect(page.getByRole('button', { name: 'Open with these columns' })).toBeDisabled();
    await page.getByLabel('Sheet').selectOption('Cases');
    await page.getByRole('button', { name: 'Open with these columns' }).click();
    await expectOnly(page, 'setup');
    expect((await calls(page, 'import_open')).pop().args.mapping).toEqual({ title: 'Name', step: 'Action', sheet: 'Cases' });
  });

  test('other import errors show their message on Home, no dialog', async ({ page }) => {
    await boot(page, { importError: 'legacyXls' });
    await page.click('#open-cases');
    await expect(page.locator('#home .error')).toContainText('This is an old .xls workbook.');
    await expect(page.locator('#map-modal')).toBeHidden();
  });
});

test.describe('F3 Import: notes, skipped rows, layout', () => {
  test('★ P2-4 notes and ignored text lines show with the skipped rows', async ({ page }) => {
    await boot(page, { importView: 'notes' });
    await openCases(page);
    const box = page.locator('#bad-rows');
    await expect(page.locator('#import-sum')).toHaveText('1 row skipped · 2 notes · 4 text lines ignored');
    await expect(box).toContainText('Row 7: Case ID TC-014 is used again; loaded as "TC-014 (2)".');
    await expect(box).toContainText('Read sheet "Cases". Hidden sheets are skipped.');
    await expect(box).toContainText('4 lines of plain text (not a heading or a step) were ignored.');
    await expect(page.locator('#import-live')).toHaveText('TC-notes.md: 1 row skipped, 2 notes, 4 text lines ignored.');
  });

  test('★ F03-6 many skipped rows: neutral, counted and folded', async ({ page }) => {
    await boot(page, { importView: 'manyBad' });
    await openCases(page);
    const box = page.locator('#bad-rows');
    await expect(box).not.toHaveClass(/\bbad\b/);
    await expect(page.locator('#import-sum')).toHaveText('40 rows skipped');
    await expect(page.getByText('Row 8: No step text')).toBeHidden();
    await expect(page.locator('#case-list')).toBeInViewport();
    await page.locator('#import-sum').click();
    await expect(page.getByText('Row 8: No step text')).toBeVisible();
  });

  for (const width of [720, 920]) {
    test(`★ F03-5 / P2-3 case list readable at ${width} px with a long case ID`, async ({ page }) => {
      await page.setViewportSize({ width, height: 720 });
      await boot(page, { importView: 'longIds' });
      await openCases(page);
      const first = page.locator('#case-list label').first();
      const box = await first.boundingBox();
      expect(box.height).toBeLessThan(200);
      const title = await first.locator('.grow').boundingBox();
      expect(title.width).toBeGreaterThan(150);
      await expect(first.locator('input[type=radio]')).toBeInViewport();
    });
  }

  test('★ F03-10 no cases: names the file and offers the sample files', async ({ page }) => {
    await boot(page, { importView: 'empty' });
    await openCases(page);
    await expect(page.locator('#case-list')).toContainText('No test cases were found in empty.csv.');
    await page.locator('#case-list').getByRole('button', { name: 'Get sample files to see the format' }).click();
    await expect(page.locator('#case-list')).toContainText('Sample files are in');
  });
});

const panel = (page) => page.locator('#panel');
// F10-3: picked calls are sent when the Fail is saved.
async function saveFail(page) {
  await page.locator('#panel textarea').fill('Add to cart fails with 500.');
  await page.click('#panel-save');
  await expect(page.locator('#bar')).toBeVisible();
}
async function openApiTab(page, scenario = {}) {
  await boot(page, scenario);
  await startRun(page);
  await page.click('#btn-fail');
  await expectOnly(page, 'panel');
  await panel(page).getByRole('tab', { name: /API calls/ }).click();
}

test.describe('F11 app side: API tab', () => {
  test('★ F11-1 contract fields: since, the recorded tab title and each call time', async ({ page }) => {
    await openApiTab(page);
    await expect(page.locator('#api-state')).toHaveText('● Recording since 14:32:05 IST · Google Chrome · Demo Store – Cart');
    const first = page.locator('#api-list .api-row').first();
    await expect(first.locator('.api-t')).toHaveText('14:39:57 IST');
  });

  test('★ F11-2 a stopped recording says so and how to record again; the tab comes from lastTabs', async ({ page }) => {
    await openApiTab(page, { apiState: { recording: false, stopped: true, reason: 'stoppedByUser', tabs: [] } });
    await expect(page.locator('#api-warn')).toHaveText(/^Recording stopped \(14:36:10 IST\): the browser's debugging bar was closed or Stop was pressed in the extension\. .*Record this tab\.$/);
    await expect(page.locator('#api-state')).toContainText('Google Chrome · Demo Store – Cart');
    await expect(page.locator('#api-state')).not.toContainText('Recording since');
  });

  test('★ F11-2 attachFailed shows the browser error', async ({ page }) => {
    await openApiTab(page, { apiState: { recording: false, stopped: true, reason: 'attachFailed', error: 'DevTools is blocked by policy' } });
    await expect(page.locator('#api-warn')).toContainText('Could not record this tab (14:36:10 IST): DevTools is blocked by policy.');
  });

  test('★ F11-6 extension installed but not connected: the browser detail, not the install text; no Attach row', async ({ page }) => {
    await openApiTab(page, { apiPaired: false });
    await expect(page.locator('#api-empty-text')).toHaveText('Google Chrome: The extension is not connected. Open the browser, or click Try again in the extension.');
    await expect(page.locator('#api-howto')).toBeHidden();
    await expect(page.locator('#api-attach')).toBeHidden();
  });

  test('★ F11-6 a load error keeps its text instead of the install text', async ({ page }) => {
    await wrapInvoke(page, (cmd, a, inner) => (cmd === 'api_status' ? Promise.reject('browser connection server stopped') : inner(cmd, a)));
    await openApiTab(page);
    await expect(page.locator('#api-empty-text')).toHaveText('Could not read the API calls: browser connection server stopped');
    await expect(page.locator('#api-empty-text')).not.toContainText('Install');
  });

  test('★ F11-7 console entries: errors pre-ticked, the tester chooses, the ticked ids are attached', async ({ page }) => {
    await openApiTab(page);
    await expect(page.locator('#api-con-sum')).toHaveText('Console: 2 of 3 included (2 errors, 1 warning)');
    await page.locator('#api-con-sum').click();
    await page.getByRole('checkbox', { name: /Include console warning/ }).check();
    await page.getByRole('checkbox', { name: /Include console error 14:39:12 IST/ }).uncheck();
    await expect(page.locator('#api-con-sum')).toHaveText('Console: 2 of 3 included (2 errors, 1 warning)');
    await panel(page).getByRole('checkbox', { name: /^Attach POST .*\/api\/cart\/items, 500$/ }).check();
    await page.click('#api-attach');
    await expect(page.locator('#panel-att')).toContainText('1 API call, 2 console entries');
    await saveFail(page); // F10-3: sent with the save
    const a = (await calls(page, 'api_attach')).pop().args;
    expect(a.consoleIds).toEqual(['r/console/3', 'r/console/2']);
    expect(a.console).toBeUndefined();
  });

  test('F11-7 nothing ticked attaches no console file', async ({ page }) => {
    await openApiTab(page);
    await page.locator('#api-con-sum').click();
    for (const t of ['14:39:57', '14:39:12']) await page.getByRole('checkbox', { name: new RegExp(`Include console error ${t}`) }).uncheck();
    await expect(page.locator('#api-con-sum')).toHaveText('Console: 0 of 3 included (2 errors, 1 warning)');
    await panel(page).getByRole('checkbox', { name: /^Attach POST .*\/api\/cart\/items, 500$/ }).check();
    await page.click('#api-attach');
    await saveFail(page);
    expect((await calls(page, 'api_attach')).pop().args.consoleIds).toEqual([]);
    const v = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('run_view'));
    expect(v.steps[0].consoleFile).toBeNull();
  });

  test('F11-7 an older extension without entry ids: the time-window console, said so', async ({ page }) => {
    await openApiTab(page, { apiConsole: 'legacy' });
    await expect(page.locator('#api-con-sum')).toHaveText('Console: 3 entries near the calls will be included');
    await panel(page).getByRole('checkbox', { name: /^Attach POST .*\/api\/cart\/items, 500$/ }).check();
    await page.click('#api-attach');
    await saveFail(page);
    expect((await calls(page, 'api_attach')).pop().args.console).toBe(true);
  });
});

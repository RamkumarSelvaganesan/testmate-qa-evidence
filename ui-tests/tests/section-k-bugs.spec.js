// Section K4 + K-R3: Log bug in Jira and Link existing bug, against the mock (ipc-contract "Section K",
// Log bug and Link bug). Copy is from the K-R3 final copy table only.
const { test, expect } = require('@playwright/test');
const K = require('./section-k-helpers');
const {
  JIRA, boot, calls, count, lastCall, expectOnly, startRun, finish, failStep, topDialog, bugDialog, linkDialog,
  logBugBtn, linkBugBtn, createBugBtn, bugTick, includeBoxes, reviewCard, invoke, failedRunInReview, openBugFromReview, tickAndCreate,
} = K;

const linkInput = (dlg) => dlg.getByRole('textbox').first();
const searchRows = (dlg) => dlg.getByRole('option').or(dlg.getByRole('listitem')).or(dlg.getByRole('row'));

async function linkByKey(page, card, key) {
  await linkBugBtn(card).click();
  const dlg = linkDialog(page);
  await expect(dlg).toBeVisible();
  await linkInput(dlg).fill(key);
  await dlg.getByRole('button', { name: /^Link/ }).last().click();
  return dlg;
}

test.describe('K4 entry points', () => {
  test('Fail step in Review shows "Log bug in Jira" and "Link existing bug"', async ({ page }) => {
    const card = await failedRunInReview(page);
    await expect(logBugBtn(card)).toBeVisible();
    await expect(linkBugBtn(card)).toBeVisible();
  });

  test('Pass, Skip and Not run steps have no bug buttons (K-R3 10: never Skip)', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await page.click('#btn-pass');
    await page.click('#btn-skip');
    await page.locator('#panel textarea').fill('no data');
    await page.click('#panel-save');
    await finish(page);
    for (const n of [1, 2, 3]) await expect(logBugBtn(reviewCard(page, n))).toHaveCount(0);
  });

  test('Blocked step has the bug buttons', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await page.click('#btn-blocked');
    await page.locator('#panel-cat').selectOption('environment');
    await page.locator('#panel textarea').fill('Staging down');
    await page.click('#panel-save');
    await finish(page);
    await expect(logBugBtn(reviewCard(page, 1))).toBeVisible();
  });

  test('Fail panel: Log bug saves Fail with the typed text first, then opens the dialog in the main window', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await page.click('#btn-fail');
    await page.locator('#panel textarea').fill('Cart empty after add');
    const modesBefore = (await calls(page, 'window_mode')).length;
    await logBugBtn(page.locator('#panel')).click();
    await expect(bugDialog(page)).toBeVisible();
    const seq = (await calls(page)).map((c) => c.cmd);
    expect(seq.indexOf('run_set_status')).toBeGreaterThanOrEqual(0);
    expect(seq.indexOf('run_set_status')).toBeLessThan(seq.indexOf('jira_bug_prepare'));
    expect((await lastCall(page, 'run_set_status')).args).toMatchObject({ status: 'fail', actual: 'Cart empty after add' });
    // K-R3 UX 3: never the 480×360 panel.
    expect((await calls(page, 'window_mode')).slice(modesBefore).map((c) => c.args.mode)).not.toContain('panel');
  });

  test('Fail panel: Log bug with no actual result shows the Fail rule and opens nothing', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await page.click('#btn-fail');
    await logBugBtn(page.locator('#panel')).click();
    await expect(page.locator('#panel')).toContainText('Fail needs an actual result.');
    expect(await count(page, 'jira_bug_prepare')).toBe(0);
    await expect(bugDialog(page)).toHaveCount(0);
  });
});

test.describe('Log bug dialog', () => {
  test('pre-filled summary "<case> step <n>: <actual result>" (F19-13), description preview and the step\'s image ticked', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    await expect(dlg).toContainText('Log a bug for step 1');
    await expect(dlg.getByLabel(/Summary/)).toHaveValue("TC-014 step 1: The cart stays empty.");
    await expect(dlg).toContainText('What will be sent');
    await expect(dlg).toContainText('The cart stays empty.'); // the description preview (K-R2 13)
    const inc = includeBoxes(dlg);
    await expect(inc.first()).toBeChecked();
    await expect(dlg).toContainText(/Sending \d+ of \d+/);
    await expect(createBugBtn(dlg)).toBeDisabled(); // until the tick
  });

  test('earlier steps\' images show unticked under "Other steps" (K-R2 13)', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await page.click('#btn-capture');
    await failStep(page, 'Checkout button does nothing');
    await finish(page);
    const dlg = await openBugFromReview(page, 2);
    await expect(dlg).toContainText('Other steps');
    const other = dlg.locator('section, fieldset, div').filter({ has: page.getByText(/^Other steps/) }).last();
    await expect(includeBoxes(other).first()).not.toBeChecked();
  });

  test('the tick is cleared only when an item is added (K-R3 16): unticking keeps it, ticking another step\'s image clears it', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await page.click('#btn-capture');
    await page.click('#btn-pass');
    await page.click('#btn-capture');
    await failStep(page, 'Checkout button does nothing');
    await finish(page);
    const dlg = await openBugFromReview(page, 2);
    await bugTick(dlg).check();
    await includeBoxes(dlg).first().uncheck(); // removing: still fine
    await expect(bugTick(dlg)).toBeChecked();
    const other = dlg.locator('section, fieldset, div').filter({ has: page.getByText(/^Other steps/) }).last();
    await includeBoxes(other).first().check(); // adding: must look again
    await expect(bugTick(dlg)).not.toBeChecked();
    await expect(createBugBtn(dlg)).toBeDisabled();
  });

  test('Create sends confirmed, the include ids and the edited summary; shows b.done and the step lists the bug', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    await dlg.getByLabel(/Summary/).fill('Cart is empty after Add to cart');
    await tickAndCreate(dlg);
    await expect.poll(async () => (await lastCall(page, 'jira_bug_create'))?.args).toMatchObject({ confirmed: true, summary: 'Cart is empty after Add to cart' });
    const args = (await lastCall(page, 'jira_bug_create')).args;
    expect(args.bugUuid).toBeTruthy();
    expect(Array.isArray(args.include)).toBe(true);
    await expect(page.getByText(/Bug [A-Z][A-Z0-9_]+-\d+ created and linked/)).toBeVisible();
    await topDialog(page).getByRole('button', { name: /Close|OK|Done/ }).first().click().catch(() => {});
    await expect(reviewCard(page, 1)).toContainText(/Bug [A-Z]+-\d+|[A-Z]+-\d+ \(logged\)/);
  });

  test('BASIC double-clicking Create bug sends one create; Create is disabled while it runs', async ({ page }) => {
    await failedRunInReview(page, { ...JIRA, bugDelayMs: 600 });
    const dlg = await openBugFromReview(page, 1);
    await bugTick(dlg).check();
    await createBugBtn(dlg).dblclick();
    await expect(createBugBtn(dlg)).toBeDisabled();
    await page.waitForTimeout(900);
    expect(await count(page, 'jira_bug_create')).toBe(1);
  });

  test('BASIC Esc closes the dialog when idle, sends nothing, and focus returns to "Log bug in Jira"', async ({ page }) => {
    const card = await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    await page.keyboard.press('Escape');
    await expect(dlg).toBeHidden();
    expect(await count(page, 'jira_bug_create')).toBe(0);
    await expect(logBugBtn(card)).toBeFocused();
  });

  test('BASIC Esc while Create runs does not cancel or close silently', async ({ page }) => {
    await failedRunInReview(page, { ...JIRA, bugDelayMs: 800 });
    const dlg = await openBugFromReview(page, 1);
    await tickAndCreate(dlg);
    await page.keyboard.press('Escape');
    await expect(topDialog(page)).toBeVisible();
    await expect(page.getByText(/created and linked/)).toBeVisible({ timeout: 3000 });
  });

  test('BASIC keyboard only: Tab to the tick, Space, Tab to Create, Enter', async ({ page }) => {
    const card = await failedRunInReview(page);
    await logBugBtn(card).focus();
    await page.keyboard.press('Enter');
    const dlg = bugDialog(page);
    await expect(dlg).toBeVisible();
    // Focus starts inside the dialog.
    expect(await dlg.evaluate((d) => d.contains(document.activeElement))).toBe(true);
    for (let i = 0; i < 40 && !(await bugTick(dlg).evaluate((e) => e === document.activeElement)); i++) await page.keyboard.press('Tab');
    await expect(bugTick(dlg)).toBeFocused();
    await page.keyboard.press('Space');
    await expect(bugTick(dlg)).toBeChecked();
    for (let i = 0; i < 10 && !(await createBugBtn(dlg).evaluate((e) => e === document.activeElement)); i++) await page.keyboard.press('Tab');
    await expect(createBugBtn(dlg)).toBeFocused();
    await page.keyboard.press('Enter');
    await expect.poll(() => count(page, 'jira_bug_create')).toBe(1);
  });

  test('BASIC Tab stays inside the dialog (focus trap)', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    for (let i = 0; i < 30; i++) {
      await page.keyboard.press('Tab');
      expect(await dlg.evaluate((d) => d.contains(document.activeElement))).toBe(true);
    }
  });

  test('BASIC emoji and Arabic in the summary are sent exactly as typed', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    const text = 'السلة فارغة 🛒 after add — "quotes" & <tags>';
    await dlg.getByLabel(/Summary/).fill(text);
    await tickAndCreate(dlg);
    await expect.poll(async () => (await lastCall(page, 'jira_bug_create'))?.args.summary).toBe(text);
    expect(await page.evaluate(() => window.__pwned)).toBeUndefined();
  });

  test('BASIC a typed summary over 255 is refused with the len text, never cut', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    const long = 'S'.repeat(300);
    await dlg.getByLabel(/Summary/).fill(long);
    await expect(dlg.getByLabel(/Summary/)).toHaveValue(long);
    await bugTick(dlg).check();
    if (await createBugBtn(dlg).isEnabled()) await createBugBtn(dlg).click();
    await expect(dlg).toContainText(/Summary is too long \(300 \/ 255\)\./);
    await expect(page.getByText(/created and linked/)).toHaveCount(0);
  });

  test('BASIC a whitespace-only summary is refused', async ({ page }) => {
    await failedRunInReview(page);
    const dlg = await openBugFromReview(page, 1);
    await dlg.getByLabel(/Summary/).fill('   ');
    await bugTick(dlg).check();
    if (await createBugBtn(dlg).isEnabled()) await createBugBtn(dlg).click();
    await expect(page.getByText(/created and linked/)).toHaveCount(0);
    for (const c of await calls(page, 'jira_bug_create')) expect(c.args.summary.trim()).not.toBe('');
  });

  test('a Quick run (no tested issue) can still log a bug', async ({ page }) => {
    await boot(page, JIRA);
    await page.click('#quick-run');
    await page.click('#start-run');
    await page.click('#btn-capture');
    await failStep(page, 'Broken');
    await finish(page);
    const dlg = await openBugFromReview(page, 1);
    await tickAndCreate(dlg);
    await expect(page.getByText(/Bug [A-Z]+-\d+ created/)).toBeVisible();
  });
});

test.describe('Log bug: refusals from prepare (K4-3 UI part)', () => {
  test('K4-3 a required field Testmate can\'t fill: b.cantfill, no Create, nothing sent', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugFields: 'cantfill' });
    await logBugBtn(card).click();
    await expect(page.getByText(/needs .+, which Testmate can't fill\. Create the bug in Jira, then use Link existing bug\./)).toBeVisible();
    await expect(page.getByRole('button', { name: 'Create bug' })).toHaveCount(0);
    expect(await count(page, 'jira_bug_create')).toBe(0);
  });

  test('K4-3 Labels missing from the Bug screen: b.labels with the project', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugError: 'labels' });
    await logBugBtn(card).click();
    await expect(page.getByText(/To avoid duplicate bugs, Testmate needs the Labels field on the Bug screen in [A-Z]+\. Ask your Jira admin to add it\./)).toBeVisible();
    expect(await count(page, 'jira_bug_create')).toBe(0);
  });

  test('issue linking off: b.nolink', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugError: 'nolink' });
    await logBugBtn(card).click();
    await expect(page.getByText('Issue linking is turned off on this Jira site.')).toBeVisible();
  });

  test('required custom fields render as inputs and their values are sent', async ({ page }) => {
    await failedRunInReview(page, { ...JIRA, bugFields: 'required' });
    const dlg = await openBugFromReview(page, 1);
    const req = dlg.locator('[required], [aria-required="true"]');
    expect(await req.count()).toBeGreaterThan(0);
    await tickAndCreate(dlg);
    // Required fields empty: the UI must not send a create that Jira would reject.
    const creates = await calls(page, 'jira_bug_create');
    for (const c of creates) expect(Object.keys(c.args.fieldValues || {}).length).toBeGreaterThan(0);
  });
});

test.describe('Log bug: retries and queue (K-R2 5, K-R3 12)', () => {
  test('an unresolved draft: b.checking shows while it searches', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugPending: 'checking' });
    await logBugBtn(card).click();
    await expect(page.getByText('Checking whether the last try already created this bug…')).toBeVisible();
  });

  test('outcome unknown, nothing found: b.confirm; Create bug sends confirmCreate: true', async ({ page }) => {
    await failedRunInReview(page, { ...JIRA, bugError: 'unknown' });
    const dlg = await openBugFromReview(page, 1);
    await tickAndCreate(dlg);
    await expect(page.getByText('Jira shows no bug from the last try. Create it now?')).toBeVisible();
    await topDialog(page).getByRole('button', { name: 'Create bug' }).click();
    await expect.poll(async () => (await lastCall(page, 'jira_bug_create'))?.args.confirmCreate).toBe(true);
    const all = await calls(page, 'jira_bug_create');
    expect(new Set(all.map((c) => c.args.bugUuid)).size).toBe(1); // same uuid on the retry
  });

  test('b.confirm "Check again" does not create', async ({ page }) => {
    await failedRunInReview(page, { ...JIRA, bugError: 'unknown' });
    const dlg = await openBugFromReview(page, 1);
    await tickAndCreate(dlg);
    await topDialog(page).getByRole('button', { name: 'Check again' }).click();
    const all = await calls(page, 'jira_bug_create');
    expect(all.filter((c) => c.args.confirmCreate === true)).toEqual([]);
  });

  test('no network: b.queued, the step shows "Bug queued (not created)", Home lists a Bug item', async ({ page }) => {
    await failedRunInReview(page, { ...JIRA, bugError: 'offline' });
    const dlg = await openBugFromReview(page, 1);
    await tickAndCreate(dlg);
    await expect(page.getByText("No connection. The bug is saved and will be created when you're back online.")).toBeVisible();
    await topDialog(page).getByRole('button', { name: /Close|OK|Done/ }).first().click().catch(() => {});
    await expect(reviewCard(page, 1)).toContainText('Bug queued (not created)');
    const q = (await invoke(page, 'jira_queue')).ok;
    expect(q.some((x) => x.kind === 'bug')).toBe(true);
  });

  test('a queued bug\'s Retry reopens the check (K-R2 13)', async ({ page }) => {
    await failedRunInReview(page, { ...JIRA, bugError: 'offline' });
    await tickAndCreate(await openBugFromReview(page, 1));
    await expect(page.getByText(/No connection\. The bug is saved/)).toBeVisible();
    await topDialog(page).getByRole('button', { name: /Close|OK|Done/ }).first().click().catch(() => {});
    await page.locator('#review-back').click();
    await expectOnly(page, 'home');
    const row = page.locator('#recent > li').filter({ hasText: /Bug/ }).first();
    await row.getByRole('button', { name: /Retry now/ }).click();
    await expect(bugDialog(page).or(page.getByRole('dialog').filter({ has: page.getByRole('checkbox', { name: /I checked/ }) }))).toBeVisible();
    await expect(page.getByRole('checkbox', { name: /I checked/ }).locator('visible=true')).not.toBeChecked();
  });
});

test.describe('Link existing bug', () => {
  test('by key: " qa-77 " is normalised, linked, and the step lists it', async ({ page }) => {
    const card = await failedRunInReview(page);
    await linkByKey(page, card, ' qa-77 ');
    await expect.poll(async () => (await lastCall(page, 'jira_bug_link'))?.args.key).toBe('QA-77');
    await expect(reviewCard(page, 1)).toContainText('QA-77');
  });

  test('a bad key ("QA-0") is refused in the dialog; nothing is linked', async ({ page }) => {
    const card = await failedRunInReview(page);
    const dlg = await linkByKey(page, card, 'QA-0');
    await expect(dlg).toContainText(/ABC-123|QA-123/);
    expect((await calls(page, 'jira_bug_link')).filter((c) => c.args.key === 'QA-0')).toEqual([]);
  });

  test('★ duplicate: linking QA-77 twice to the same step is refused with b.dup; the step lists it once', async ({ page }) => {
    const card = await failedRunInReview(page);
    await linkByKey(page, card, 'QA-77');
    await expect(reviewCard(page, 1)).toContainText('QA-77');
    const dlg = await linkByKey(page, reviewCard(page, 1), 'QA-77');
    await expect(page.getByText('QA-77 is already linked to this step.')).toBeVisible();
    await expect(reviewCard(page, 1).getByText('QA-77')).toHaveCount(1);
    void dlg;
  });

  test('one bug may link to two steps', async ({ page }) => {
    await boot(page, JIRA);
    await startRun(page);
    await failStep(page, 'one'); // advanceOnPass (mock default on) moves Fail to step 2
    await failStep(page, 'two');
    await finish(page);
    await linkByKey(page, reviewCard(page, 1), 'QA-77');
    await linkByKey(page, reviewCard(page, 2), 'QA-77');
    await expect(reviewCard(page, 1)).toContainText('QA-77');
    await expect(reviewCard(page, 2)).toContainText('QA-77');
  });

  test('by search: results show key, summary and status; picking one links it', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugSearch: 'demo' });
    await linkBugBtn(card).click();
    const dlg = linkDialog(page);
    await linkInput(dlg).fill('cart empty');
    await dlg.getByRole('button', { name: /Search/ }).click().catch(() => linkInput(dlg).press('Enter'));
    await expect.poll(() => count(page, 'jira_bug_search')).toBeGreaterThan(0);
    const rows = searchRows(dlg).filter({ hasText: /[A-Z]+-\d+/ });
    await expect(rows.first()).toBeVisible();
    await rows.first().click();
    await dlg.getByRole('button', { name: /^Link/ }).last().click().catch(() => {});
    await expect.poll(() => count(page, 'jira_bug_link')).toBe(1);
  });

  test('search: empty state b.search', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugSearch: 'none' });
    await linkBugBtn(card).click();
    const dlg = linkDialog(page);
    await linkInput(dlg).fill('nothing matches this');
    await linkInput(dlg).press('Enter');
    await expect(dlg).toContainText('No bugs match. Try other words or type the key (e.g. QA-123).');
  });

  test('search: error state with Try again', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugSearch: 'error' });
    await linkBugBtn(card).click();
    const dlg = linkDialog(page);
    await linkInput(dlg).fill('cart');
    await linkInput(dlg).press('Enter');
    await expect(dlg).toContainText(/Couldn't search Jira: .+\./);
    const before = await count(page, 'jira_bug_search');
    await dlg.getByRole('button', { name: 'Try again' }).click();
    await expect.poll(() => count(page, 'jira_bug_search')).toBe(before + 1);
  });

  test('search: a loading state while it runs', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugSearch: 'demo', bugDelayMs: 800 });
    await linkBugBtn(card).click();
    const dlg = linkDialog(page);
    await linkInput(dlg).fill('cart');
    await linkInput(dlg).press('Enter');
    await expect(dlg.getByRole('status').or(dlg.getByRole('progressbar')).or(dlg.getByText(/Searching/)).first()).toBeVisible();
  });

  test('search text with JQL characters and RTL is sent as typed (the backend escapes it)', async ({ page }) => {
    const card = await failedRunInReview(page, { ...JIRA, bugSearch: 'none' });
    await linkBugBtn(card).click();
    const dlg = linkDialog(page);
    const t = 'cart "empty" (عربة) AND 1=1 \\';
    await linkInput(dlg).fill(t);
    await linkInput(dlg).press('Enter');
    await expect.poll(async () => (await lastCall(page, 'jira_bug_search'))?.args.text).toBe(t);
  });

  test('"Remove from this step" is local and says the Jira link stays (b.unlink)', async ({ page }) => {
    const card = await failedRunInReview(page);
    await linkByKey(page, card, 'QA-77');
    await reviewCard(page, 1).getByRole('button', { name: /Remove .*QA-77|Remove from this step/ }).first().click();
    await expect(page.getByText('Removed from this step. The link in Jira stays.')).toBeVisible();
    await expect.poll(async () => (await lastCall(page, 'jira_bug_unlink'))?.args.key).toBe('QA-77');
  });

  test('BASIC focus returns to "Link existing bug" after Cancel', async ({ page }) => {
    const card = await failedRunInReview(page);
    await linkBugBtn(card).click();
    await expect(linkDialog(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(linkDialog(page)).toBeHidden();
    await expect(linkBugBtn(card)).toBeFocused();
  });
});

test.describe('K4-2 Log another (uniqueness)', () => {
  test('★ a step with QA-77 asks "This step already has QA-77. Log another?"; Cancel sends nothing', async ({ page }) => {
    const card = await failedRunInReview(page);
    await linkByKey(page, card, 'QA-77');
    await logBugBtn(reviewCard(page, 1)).click();
    await expect(page.getByText('This step already has QA-77. Log another?')).toBeVisible();
    await page.getByRole('button', { name: 'Cancel' }).locator('visible=true').last().click();
    await expect(bugDialog(page)).toHaveCount(0);
    expect(await count(page, 'jira_bug_create')).toBe(0);
  });

  test('★ Log another: both QA-77 and the new bug are listed on the step', async ({ page }) => {
    const card = await failedRunInReview(page);
    await linkByKey(page, card, 'QA-77');
    await logBugBtn(reviewCard(page, 1)).click();
    await page.getByRole('button', { name: 'Log another' }).click();
    const dlg = bugDialog(page);
    await expect(dlg).toBeVisible();
    await tickAndCreate(dlg);
    await expect(page.getByText(/created and linked/)).toBeVisible();
    await topDialog(page).getByRole('button', { name: /Close|OK|Done/ }).first().click().catch(() => {});
    await expect(reviewCard(page, 1)).toContainText('QA-77');
    const st = (await invoke(page, 'run_view')).ok.steps[0];
    expect(st.bugs.length).toBe(2);
    expect(new Set(st.bugs.map((b) => b.key)).size).toBe(2);
  });
});

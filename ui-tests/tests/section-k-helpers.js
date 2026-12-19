// Shared locators and flows for the section K specs (docs/dev/spec-bar-and-review-edit.md K + K-R1/R2/R3,
// docs/dev/ipc-contract.md "Section K", docs/dev/test-plan.md section K).
// Rule (K-R2 meta): these tests prove the UI shows what the backend returns and that the user flow is right.
// They assert only real-app text: the K-R3 copy table, or strings already copied from Rust constants.
const { expect } = require('@playwright/test');
const { boot, calls, expectOnly, startRun, finish, exportAll, failStep } = require('./helpers');

const JIRA = { jira: true };
const lastCall = async (page, cmd) => (await calls(page, cmd)).pop();
const count = async (page, cmd) => (await calls(page, cmd)).length;
const mockSettings = (page) => page.evaluate(() => window.__MOCK_SETTINGS__());
const invoke = (page, cmd, args) =>
  page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a).then((v) => ({ ok: v }), (e) => ({ err: String(e) })), [cmd, args]);
const emit = (page, event, payload) => page.evaluate(([e, p]) => window.__MOCK_EMIT__(e, p), [event, payload]);
const waitListener = (page, event) =>
  expect.poll(() => page.evaluate((e) => (window.__MOCK_LISTENERS__()[e] || 0), event)).toBeGreaterThan(0);

/** The dialog on top (in-app modals; role dialog or alertdialog). */
const topDialog = (page) => page.locator('[role="dialog"]:visible, [role="alertdialog"]:visible').last();
/** b.title: "Log a bug for step {n}". */
const bugDialog = (page) => page.getByRole('dialog').filter({ hasText: /Log a bug for step \d+/ }).locator('visible=true');
/** Link existing bug dialog (b.btn). */
const linkDialog = (page) => page.getByRole('dialog').filter({ hasText: /Link existing bug/ }).locator('visible=true');
const logBugBtn = (scope) => scope.getByRole('button', { name: 'Log bug in Jira' });
const linkBugBtn = (scope) => scope.getByRole('button', { name: 'Link existing bug' });
const createBugBtn = (dlg) => dlg.getByRole('button', { name: 'Create bug' });
/** b.sent: tick "I checked these for personal data". */
const bugTick = (dlg) => dlg.getByRole('checkbox', { name: /I checked these for personal data/ });
const includeBoxes = (scope) => scope.getByRole('checkbox', { name: /Include/ });
const reviewCard = (page, n) => page.locator('#review-steps > li.stepcard').nth(n - 1);
const recentRow = (page, title) => page.locator('#recent > li').filter({ hasText: title });
const settingsScreen = (page) => page.locator('#settings');
const pane = (page) => settingsScreen(page).getByRole('tabpanel').locator('visible=true');

async function openSettings(page, scenario = {}, tabName = null) {
  await boot(page, scenario);
  await expectOnly(page, 'home');
  await page.locator('#home').getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(settingsScreen(page)).toBeVisible();
  if (tabName) {
    await settingsScreen(page).getByRole('tab', { name: tabName }).click();
    await expect(settingsScreen(page).getByRole('tab', { name: tabName })).toHaveAttribute('aria-selected', 'true');
  }
}

/** TC-014 (QA-1423): capture on step 1, Fail it with an actual result, Finish → Review. */
async function failedRunInReview(page, scenario = JIRA, actual = 'The cart stays empty.') {
  await boot(page, scenario);
  await startRun(page);
  await page.click('#btn-capture');
  await failStep(page, actual);
  await expectOnly(page, 'bar');
  await finish(page);
  return reviewCard(page, 1);
}

/** From Review, open Log bug on step n and wait for the dialog. */
async function openBugFromReview(page, n = 1) {
  await logBugBtn(reviewCard(page, n)).click();
  await expect(bugDialog(page)).toBeVisible();
  return bugDialog(page);
}

/** Tick the personal-data box and press Create bug. */
async function tickAndCreate(dlg) {
  await bugTick(dlg).check();
  await expect(createBugBtn(dlg)).toBeEnabled();
  await createBugBtn(dlg).click();
}

module.exports = {
  JIRA, boot, calls, count, lastCall, mockSettings, invoke, emit, waitListener, topDialog, bugDialog, linkDialog,
  logBugBtn, linkBugBtn, createBugBtn, bugTick, includeBoxes, reviewCard, recentRow, settingsScreen, pane, openSettings,
  failedRunInReview, openBugFromReview, tickAndCreate, expectOnly, startRun, finish, exportAll, failStep,
};

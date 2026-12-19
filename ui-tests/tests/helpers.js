const { expect } = require('@playwright/test');
const { installMockBackend } = require('./mock-backend');

const SCREENS = ['precheck', 'home', 'setup', 'bar', 'panel', 'review', 'done'];

/** Load the UI with the mocked backend. */
async function boot(page, scenario = {}) {
  await page.addInitScript(installMockBackend, scenario);
  await page.goto('/');
}

const calls = (page, cmd) =>
  page.evaluate((c) => window.__MOCK_CALLS__.filter((x) => !c || x.cmd === c), cmd);

/** The one visible screen. */
async function expectOnly(page, id) {
  await expect(page.locator(`#${id}`)).toBeVisible();
  for (const s of SCREENS) if (s !== id) await expect(page.locator(`#${s}`)).toBeHidden();
}

async function openCases(page) {
  await expectOnly(page, 'home');
  await page.click('#open-cases');
  await expectOnly(page, 'setup');
}

/** Home → Open test cases → pick a case → Start run → bar. */
async function startRun(page, caseId = 'TC-014') {
  await openCases(page);
  await page.locator('#setup').getByText(caseId, { exact: true }).click();
  await page.click('#start-run');
  await expectOnly(page, 'bar');
}

async function startQuick(page) {
  await expectOnly(page, 'home');
  await page.click('#quick-run');
  if (await page.locator('#setup').isVisible()) await page.click('#start-run');
  await expectOnly(page, 'bar');
}

/** Click a bar action that may sit in the ⋯ menu. */
async function barAction(page, id) {
  const b = page.locator(`#${id}`);
  if (!(await b.isVisible())) await page.click('#btn-more');
  return b;
}

/** After Finish: when it asks about steps with no result (F04-8, F09-7), leave them Not run. */
async function leaveUnmarked(page) {
  await expect(page.locator('#review:visible, #bar-fin:visible').first()).toBeVisible();
  if (await page.locator('#bar-fin').isVisible()) await page.click('#fin-leave');
}

async function finish(page) {
  const b = await barAction(page, 'btn-finish');
  await b.click();
  await leaveUnmarked(page);
  await expectOnly(page, 'review');
}

/** Fail the current step from the panel with an actual result. */
async function failStep(page, actual, stop = false) {
  await page.click('#btn-fail');
  await expectOnly(page, 'panel');
  await page.locator('#panel textarea').fill(actual);
  if (!stop) { await page.click('#panel-save'); return; }
  // F10-4: Save and stop run asks first.
  await page.click('#panel-stop');
  await page.click('#panel-stop-yes');
}

/** Export from Review, accepting the no-screenshot (G2) and Not run warnings. */
async function exportAll(page) {
  await page.click('#export');
  for (let i = 0; i < 40; i++) {
    if (await page.locator('#done').isVisible()) break;
    if (await page.locator('#evidence-ok').isVisible()) await page.click('#evidence-ok');
    else if (await page.locator('#confirm-ok').isVisible()) await page.click('#confirm-ok');
    else await page.waitForTimeout(50);
  }
  await expectOnly(page, 'done');
}

module.exports = { exportAll, SCREENS, boot, calls, expectOnly, openCases, startRun, startQuick, barAction, finish, leaveUnmarked, failStep };

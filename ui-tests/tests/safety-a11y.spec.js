// UI security (PRD E: UI security), accessibility basics and product naming
// (docs/dev/naming.md).
const { test, expect } = require('@playwright/test');
const { boot, expectOnly, openCases, startRun, finish, failStep } = require('./helpers');

test('XSS: HTML in case titles, steps and bad-row reasons renders as text', async ({ page }) => {
  await boot(page, { importView: 'xss' });
  await openCases(page);
  await expect(page.locator('#setup').getByText('<img src=x onerror=window.__pwned=1>')).toBeVisible();
  await expect(page.locator('#bad-rows')).toContainText('<img src=z onerror=window.__pwned=3>');
  await page.locator('#setup').getByText('TC-666', { exact: true }).click();
  await page.click('#start-run');
  await expectOnly(page, 'bar');
  await expect(page.locator('#bar')).toContainText('<img src=y onerror=window.__pwned=2>');
  await page.waitForTimeout(200);
  expect(await page.locator('img[src="x"], img[src="y"], img[src="z"]').count()).toBe(0);
  expect(await page.evaluate(() => window.__pwned)).toBeUndefined();
});

/** Every visible button has an accessible name, and the screen has exactly one h1. */
async function checkScreen(page, id) {
  const screen = page.locator(`#${id}`);
  await expect(screen).toBeVisible();
  await expect(screen.locator('h1')).toHaveCount(1);
  await expect(page.locator('h1:visible')).toHaveCount(1);
  const buttons = page.locator('button:visible');
  const n = await buttons.count();
  for (let i = 0; i < n; i++) await expect(buttons.nth(i)).toHaveAccessibleName(/\S/);
}

/** No visible text says the old name, and the title is the product name. */
async function checkName(page) {
  await expect(page).toHaveTitle('Testmate QA Evidence');
  const text = await page.locator('body').innerText();
  expect(text).not.toMatch(/DocGen/i);
  const attrs = await page.evaluate(() =>
    [...document.querySelectorAll('[aria-label],[title],[placeholder]')]
      .map((e) => [e.getAttribute('aria-label'), e.getAttribute('title'), e.getAttribute('placeholder')].join(' '))
      .join(' '),
  );
  expect(attrs).not.toMatch(/DocGen/i);
}

async function visitAll(page, check) {
  await boot(page, { firstLaunch: true, precheck: 'featuresOff' });
  await expectOnly(page, 'precheck');
  await expect(page.locator('#precheck')).toContainText('Screen Recording permission');
  await check(page, 'precheck');
  await page.locator('#continue').click();
  await check(page, 'home');
  await openCases(page);
  await check(page, 'setup');
  await page.locator('#setup').getByText('TC-014', { exact: true }).click();
  await page.click('#start-run');
  await check(page, 'bar');
  await page.click('#btn-capture');
  await page.click('#btn-fail');
  await check(page, 'panel');
  await page.click('#panel-cancel');
  await expectOnly(page, 'bar');
  await finish(page);
  await check(page, 'review');
  await page.click('#export');
  await page.click('#confirm-ok');
  await check(page, 'done');
}

test('a11y: each screen has one h1 and every button has an accessible name', async ({ page }) => {
  await visitAll(page, checkScreen);
});

test('naming: title is "Testmate QA Evidence" and no screen shows "DocGen"', async ({ page }) => {
  await visitAll(page, (p) => checkName(p));
});

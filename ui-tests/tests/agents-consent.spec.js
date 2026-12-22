// Section L (AI apps), consent prompts: spec-mcp.md L-D3 FD-6..FD-9 (keys, time, queue, placement) and S-6/S-7.
// The prompt is [Not now] [Don't allow] [Allow]; no button is focused when it opens; Allow works only after
// focus reached it by Tab or the pointer and 1 s has passed since the prompt and since the window became
// active; Esc = Not now (not remembered). ★ = must fail on the UI before section L.
const { test, expect } = require('@playwright/test');
const { boot, calls, startRun, expectOnly } = require('./helpers');
const VECTORS = require('../../testdata/sanitize-vectors.json');

const NAME = Object.fromEntries(VECTORS.clientDisplay.map((r) => [r.id, { short: r.short, full: r.full, hash4: r.hash4 || undefined, unverified: r.unverified }]));
const HELPER = NAME.plain;

const ready = (page) => page.waitForFunction(() => ['ag-consent', 'tauri://focus', 'hotkey'].every((e) => (window.__MOCK_LISTENERS__()[e] ?? 0) > 0));
const ask = (page, kind, client = HELPER, untrusted = null, extra = {}) =>
  page.evaluate(([k, c, u, e]) => window.__MOCK_AGENT__.ask(k, c, u, e), [kind, client, untrusted, extra]);
const answers = async (page) => (await calls(page, 'ag_consent_answer')).map((c) => c.args.answer);
const dialog = (page) => page.getByRole('alertdialog');

async function home(page, scenario = {}) {
  await boot(page, { agents: { allow: true }, ...scenario });
  await ready(page);
}

test.describe('the prompt in the main window', () => {
  test('a new app: alertdialog, title with the quoted name and "(name not verified)", focus on the heading', async ({ page }) => {
    await home(page);
    await ask(page, 'newApp');
    const d = dialog(page);
    await expect(d).toBeVisible();
    await expect(d.locator('h2')).toHaveText('An AI app calling itself “Helper App” (name not verified) wants to use Testmate');
    await expect(d.locator('h2')).toBeFocused();
    // S-6: the name is styled apart and never bold in the title.
    expect(await d.locator('h2 .ag-name').evaluate((n) => getComputedStyle(n).fontWeight)).toBe('400');
    await expect(d.locator('#agc-body')).toContainText('It can read your runs and test cases and ask to start runs.');
    // Value review #8: the run prompt that follows is expected, not a surprise.
    await expect(d.locator('#agc-body')).toContainText('It will ask you again before it starts or controls a run.');
    await expect(d.locator('#agc-static')).toHaveText('You have 45 seconds to answer.');
    await expect(d.locator('#agc-count')).toHaveAttribute('aria-hidden', 'true');
    // Button order and words; no default button.
    expect(await d.locator('.actions button:visible').allTextContents()).toEqual(['Not now', "Don't allow", 'Allow']);
    for (const b of await d.locator('button').all()) await expect(b).not.toBeFocused();
  });

  test('★ FD-7: Tab to Allow, then Enter after 1 s, allows', async ({ page }) => {
    // Waits only for listeners the old UI has too, so on old code it fails at the prompt, not here.
    await boot(page, { agents: { allow: true } });
    await page.waitForFunction(() => (window.__MOCK_LISTENERS__().hotkey ?? 0) > 0);
    await ask(page, 'newApp');
    await expect(dialog(page).locator('h2')).toBeFocused();
    await page.waitForTimeout(1100);
    await page.keyboard.press('Tab');
    await expect(page.locator('#agc-notnow')).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(page.locator('#agc-deny')).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(page.locator('#agc-allow')).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(dialog(page)).toHaveCount(0);
    await expect(page.locator('#toast')).toHaveText('Allowed “Helper App”.');
    expect(await answers(page)).toEqual(['allow']);
  });

  test('FD-7: Enter within 1 s does nothing but say wait', async ({ page }) => {
    await home(page);
    await ask(page, 'newApp');
    // Tab only after the prompt took focus (its heading), or a slow runner tabs from the page behind it.
    await expect(dialog(page).locator('h2')).toBeFocused();
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    await expect(page.locator('#agc-allow')).toBeFocused();
    await page.keyboard.press('Enter');
    await page.keyboard.press(' ');
    await expect(page.locator('#agc-wait')).toHaveText('Wait a second, then choose.');
    await expect(dialog(page)).toBeVisible();
    expect(await answers(page)).toEqual([]);
  });

  test('FD-7: focus put on Allow by script (not Tab or the pointer) does not let Enter allow', async ({ page }) => {
    await home(page);
    await ask(page, 'newApp');
    await page.waitForTimeout(1100);
    await page.evaluate(() => document.getElementById('agc-allow').focus());
    await page.keyboard.press('Enter');
    await expect(page.locator('#agc-wait')).toHaveText('Wait a second, then choose.');
    expect(await answers(page)).toEqual([]);
    // A pointer click after 1 s is fine.
    await page.click('#agc-allow');
    await expect(dialog(page)).toHaveCount(0);
    expect(await answers(page)).toEqual(['allow']);
  });

  test('FD-7: the window becoming active starts the 1 s again', async ({ page }) => {
    await home(page);
    await ask(page, 'newApp');
    await page.waitForTimeout(1100);
    await page.evaluate(() => window.__MOCK_AGENT__.focus());
    await page.click('#agc-allow');
    await expect(page.locator('#agc-wait')).toHaveText('Wait a second, then choose.');
    expect(await answers(page)).toEqual([]);
    await page.waitForTimeout(1100);
    await page.click('#agc-allow');
    await expect(dialog(page)).toHaveCount(0);
    expect(await answers(page)).toEqual(['allow']);
  });

  test('FD-7: Esc = Not now; nothing is remembered and the app is not listed', async ({ page }) => {
    await home(page);
    await ask(page, 'newApp');
    await expect(dialog(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(dialog(page)).toHaveCount(0);
    expect(await answers(page)).toEqual(['notnow']);
    await expect(page.locator('#toast')).toBeHidden();
    const st = await page.evaluate(() => window.__MOCK_AGENT__.state());
    expect(st.apps).toEqual([]);
    await expect(page.locator('#home')).toBeVisible(); // Esc closed the prompt, nothing else
  });

  test("Don't allow is remembered and says where to change it", async ({ page }) => {
    await home(page);
    await ask(page, 'newApp');
    await page.click('#agc-deny');
    await expect(page.locator('#toast')).toHaveText('“Helper App” was not allowed. Change this in Settings → AI apps.');
    const st = await page.evaluate(() => window.__MOCK_AGENT__.state());
    expect(st.apps.map((a) => a.state)).toEqual(['denied']);
  });

  test('S-7: the start prompt shows the file text as plain text in the untrusted box', async ({ page }) => {
    await home(page);
    await ask(page, 'start', NAME['reserved-allow'], 'Test case: <b>Checkout</b> ⟨U+202E⟩x\nFile: TC-014.csv', { steps: 5 });
    const d = dialog(page);
    await expect(d.locator('h2')).toHaveText('“Allow this app” (unverified) (name not verified) wants to start a run');
    await expect(d.locator('.ag-box-label')).toHaveText('From the file (not checked by Testmate)');
    const box = d.locator('pre.ag-box');
    await expect(box).toHaveText('Test case: <b>Checkout</b> ⟨U+202E⟩x\nFile: TC-014.csv');
    await expect(box.locator('b')).toHaveCount(0);
    await expect(box.locator('bdi')).toHaveAttribute('dir', 'auto');
    await expect(box).toHaveAttribute('tabindex', '0');
    await expect(d.locator('#agc-body')).toHaveText('5 steps. It will be able to take screenshots and mark steps until the run ends. Its results stay "not confirmed" until you confirm them.');
    // Tab order: heading → box → buttons.
    await expect(d.locator('h2')).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(box).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(page.locator('#agc-notnow')).toBeFocused();
  });

  test('a quick-run start prompt says so', async ({ page }) => {
    await home(page);
    await ask(page, 'start', HELPER, null);
    await expect(dialog(page).locator('pre.ag-box')).toHaveText('Quick run (no test case)');
  });
});

test.describe('time to answer (FD-8)', () => {
  test('"10 seconds left" is said once; at the deadline the prompt closes and says no answer', async ({ page }) => {
    await page.clock.install({ time: new Date('2026-12-19T10:00:00Z') });
    await home(page);
    await ask(page, 'newApp');
    await expect(dialog(page)).toBeVisible();
    await page.evaluate(() => {
      window.__said = [];
      new MutationObserver(() => { const t = document.getElementById('agc-live')?.textContent; if (t) window.__said.push(t); })
        .observe(document.getElementById('agc-live'), { childList: true, characterData: true, subtree: true });
    });
    await expect(page.locator('#agc-more')).toBeHidden(); // a 60 s client: More time never fits (L-P0 3)
    await page.clock.runFor(30000);
    await expect(page.locator('#agc-count')).toHaveText('Closes in 15 s');
    await expect(page.locator('#agc-more')).toBeHidden();
    await page.clock.runFor(6000);
    await expect(page.locator('#agc-live')).toHaveText('10 seconds left to answer.');
    await page.clock.runFor(8000);
    await expect(page.locator('#agc-count')).toHaveText('Closes in 1 s');
    await page.clock.runFor(1500);
    await expect(dialog(page)).toHaveCount(0);
    await expect(page.locator('#toast')).toHaveText('No answer, so “Helper App” was not allowed this time. It can ask again in a minute.');
    expect(await page.evaluate(() => window.__said)).toEqual(['10 seconds left to answer.']);
  });

  test('More time shows at 20 s left when it fits, and adds 45 s', async ({ page }) => {
    await page.clock.install({ time: new Date('2026-12-19T10:00:00Z') });
    await home(page, { agents: { allow: true, clientTimeoutMs: 300000 } });
    await ask(page, 'newApp');
    await expect(page.locator('#agc-more')).toBeHidden();
    await page.clock.runFor(26000);
    await expect(page.locator('#agc-more')).toBeVisible();
    await page.click('#agc-more');
    await expect(page.locator('#agc-live')).toHaveText('Added 45 seconds.');
    await expect(page.locator('#agc-count')).toHaveText(/Closes in (6[3-4]) s/);
    await expect(page.locator('#agc-more')).toBeHidden();
    expect(await answers(page)).toEqual(['more']);
  });
});

test.describe('placement and queue (FD-6, FD-9)', () => {
  test('"control this run" asks in the bar without taking focus; Focus bar reaches it; Esc = Not now', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await startRun(page);
    await ready(page);
    await page.locator('#bar-title').focus();
    await page.evaluate(() => document.activeElement.blur());
    await ask(page, 'control', HELPER, 'Run: Place an order as a guest');
    const row = page.locator('#bar-agask');
    await expect(row).toBeVisible();
    await expect(page.locator('#bar-main')).toBeHidden();
    await expect(page.locator('#agask-q')).toHaveText('“Helper App” wants to control this run. Name not verified.');
    await expect(page.locator('#agask-count')).toHaveText(/^4[45] s$/);
    expect(await page.evaluate(() => document.getElementById('bar-agask').contains(document.activeElement))).toBe(false);
    await expect(dialog(page)).toHaveCount(1); // the bar row itself; no main-window modal
    await expect(page.locator('#ag-consent-modal')).toHaveCount(0);
    await page.evaluate(() => window.__MOCK_HOTKEY__('focusBar'));
    await expect(page.locator('#agask-q')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(row).toBeHidden();
    await expect(page.locator('#bar-main')).toBeVisible();
    expect(await answers(page)).toEqual(['notnow']);
  });

  test('★ QA P7: at 480 px the usual app names show in full, with the countdown at the end of line 2', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await page.setViewportSize({ width: 480, height: 134 });
    await startRun(page);
    await page.waitForFunction(() => (window.__MOCK_LISTENERS__()['ag-consent'] ?? 0) > 0);
    // The longest name of the apps Settings sets up (VS Code reports "Visual Studio Code").
    await ask(page, 'control', { short: 'Visual Studio Code', full: 'Visual Studio Code' });
    await expect(page.locator('#bar-agask')).toBeVisible();
    await expect(page.locator('#agask-count')).toHaveText(/^4[45] s$/);
    const m = await page.evaluate(() => {
      const who = document.querySelector('#bar-agask .agask-who');
      const count = document.getElementById('agask-count').getBoundingClientRect();
      const l1 = document.querySelector('#bar-agask .agask-l1').getBoundingClientRect();
      const l2text = document.createRange();
      l2text.selectNodeContents(document.querySelector('#bar-agask .agask-l2'));
      const t2 = l2text.getBoundingClientRect();
      const notnow = document.getElementById('agask-notnow').getBoundingClientRect();
      return { cut: who.scrollWidth > who.clientWidth + 0.5, countOnLine2: count.top >= l1.top + l1.height / 2 && Math.abs((count.top + count.bottom) / 2 - (t2.top + t2.bottom) / 2) < 3, clear: count.left >= t2.right && count.right <= notnow.left };
    });
    expect(m).toEqual({ cut: false, countOnLine2: true, clear: true });
  });

  for (const width of [480, 400]) test(`★ value review #7: with a 40-character name the ${width} px bar still shows "wants to control this run" and "not verified" in full`, async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await page.setViewportSize({ width, height: 134 }); // the bar while AI apps are allowed (400: large text)
    await startRun(page);
    await page.waitForFunction(() => (window.__MOCK_LISTENERS__()['ag-consent'] ?? 0) > 0);
    await ask(page, 'control', NAME['len-40']);
    await expect(page.locator('#bar-agask')).toBeVisible();
    // Each phrase is measured where it is drawn: the whole phrase is inside the question's box and not clipped.
    const seen = await page.evaluate(() => {
      const q = document.getElementById('agask-q');
      const box = q.getBoundingClientRect();
      const row = document.getElementById('bar-agask').getBoundingClientRect();
      const shown = (phrase) => {
        const walk = document.createTreeWalker(q, NodeFilter.SHOW_TEXT);
        for (let n = walk.nextNode(); n; n = walk.nextNode()) {
          const at = n.data.indexOf(phrase);
          if (at < 0) continue;
          const r = document.createRange();
          r.setStart(n, at);
          r.setEnd(n, at + phrase.length);
          const b = r.getBoundingClientRect();
          // Clipped by an ancestor with overflow hidden inside the question?
          for (let a = n.parentElement; a && a !== q.parentElement; a = a.parentElement) {
            const ab = a.getBoundingClientRect();
            if (getComputedStyle(a).overflow !== 'visible' && (b.right > ab.right + 0.5 || b.left < ab.left - 0.5)) return false;
          }
          return b.width > 0 && b.right <= box.right + 0.5 && b.left >= box.left - 0.5 && b.bottom <= row.bottom + 0.5;
        }
        return false;
      };
      return { verb: shown('wants to control this run.'), nv: shown('Name not verified.'), height: row.height };
    });
    expect(seen).toEqual({ verb: true, nv: true, height: seen.height });
    expect(seen.height).toBeLessThanOrEqual(34); // two lines fit the row the result buttons use
    await expect(page.locator('#agask-q')).toHaveAttribute('title', `“${'A'.repeat(40)}” wants to control this run. Name not verified.`);
  });

  test('in the bar, Allow needs 1 s after Focus bar, then Tab + Space allows', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await startRun(page);
    await ready(page);
    await ask(page, 'control');
    await page.waitForTimeout(1100);
    await page.evaluate(() => window.__MOCK_HOTKEY__('focusBar'));
    await expect(page.locator('#agask-q')).toBeFocused();
    for (let i = 0; i < 3; i++) await page.keyboard.press('Tab');
    await expect(page.locator('#agask-allow')).toBeFocused();
    await page.keyboard.press(' ');
    await expect(page.locator('#bar-live')).toHaveText('Wait a second, then choose.');
    expect(await answers(page)).toEqual([]);
    await page.waitForTimeout(1100);
    await page.keyboard.press(' ');
    await expect(page.locator('#bar-agask')).toBeHidden();
    await expect(page.locator('#toast')).toHaveText('Allowed “Helper App”.');
    expect(await answers(page)).toEqual(['allow']);
  });

  test('FD-6: a new-app prompt during a run shows only the bar line, and Open shows it', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await startRun(page);
    await ready(page);
    await ask(page, 'newApp', NAME['not-reserved-inside']);
    await expect(page.locator('#bar-agent')).toBeVisible();
    await expect(page.locator('#bar-agent-text')).toHaveText('An AI app calling itself “My Testmate helper” wants to use Testmate');
    await expect(page.locator('#ag-consent-modal')).toHaveCount(0);
    await expect(page.locator('#bar-agask')).toBeHidden();
    await page.getByRole('button', { name: 'Open the request from “My Testmate helper”' }).click();
    await expect(dialog(page).locator('h2')).toHaveText('An AI app calling itself “My Testmate helper” (name not verified) wants to use Testmate');
    expect(await page.evaluate(() => window.__MOCK_WINDOW_MODE__)).toBe('full');
    await page.click('#agc-notnow');
    await expect(page.locator('#ag-consent-modal')).toBeHidden();
    expect(await page.evaluate(() => window.__MOCK_WINDOW_MODE__)).toBe('bar');
    await expectOnly(page, 'bar');
  });

  test('FD-9: behind the Stop confirm the prompt waits with its timer stopped, then opens with the full time', async ({ page }) => {
    await page.clock.install({ time: new Date('2026-12-19T10:00:00Z') });
    await boot(page, { agents: { allow: true } });
    await startRun(page);
    await ready(page);
    await page.click('#btn-more');
    await page.click('#m-stop');
    await expect(page.locator('#bar-stop')).toBeVisible();
    await expect.poll(async () => (await calls(page, 'ui_editing')).map((c) => c.args.panel)).toContain('barStop');
    expect(await ask(page, 'control')).toBeNull();
    await expect(page.locator('#bar-agent-text')).toHaveText('An AI app is waiting to ask you something. Finish this first.');
    await expect(page.locator('#bar-agask')).toBeHidden();
    await page.clock.runFor(20000); // its timer has not started
    await page.click('#stop-no');
    await expect(page.locator('#bar-agask')).toBeVisible();
    await expect(page.locator('#agask-count')).toHaveText(/^4[45] s$/);
  });
});

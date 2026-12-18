// Records a captioned walkthrough of the prototype.
// Usage: npm i -D playwright && npx playwright install chromium && node scripts/record-walkthrough.js http://localhost:8765/index.html out
// Serve the prototype first: (cd prototype && python3 -m http.server 8765)
const fs = require('fs');
const path = require('path');
const core = (() => { try { return require.resolve('playwright'); } catch {} const n = path.join(process.env.HOME, '.npm/_npx'); if (fs.existsSync(n)) for (const d of fs.readdirSync(n)) { const p = path.join(n, d, 'node_modules/playwright-core'); if (fs.existsSync(p)) return p; } throw new Error('Install playwright: npm i -D playwright'); })();
const { chromium } = require(core);
const exe = (() => { const b = path.join(process.env.HOME, 'Library/Caches/ms-playwright'); if (!fs.existsSync(b)) return undefined; for (const d of fs.readdirSync(b).sort().reverse()) if (d.startsWith('chromium_headless_shell')) { const e = path.join(b, d, 'chrome-headless-shell-mac-arm64/chrome-headless-shell'); if (fs.existsSync(e)) return e; } return undefined; })();
const [url, out] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
for (const f of fs.readdirSync(out)) if (/\.(png|webm|json)$/.test(f)) fs.unlinkSync(path.join(out, f));

(async () => {
  const browser = await chromium.launch({ executablePath: exe });
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, recordVideo: { dir: out, size: { width: 1440, height: 900 } } });
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.goto(url);
  await page.addStyleTag({ content: '#cap-ov{position:fixed;left:50%;transform:translateX(-50%);top:14px;z-index:99;background:#16181df0;color:#fff;font:600 20px/1.35 -apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif;padding:12px 22px;border-radius:12px;max-width:88vw;text-align:center;box-shadow:0 8px 24px #0005;pointer-events:none}#cap-ov small{display:block;font-weight:400;font-size:15px;color:#c9ced8}' });
  const cap = async (t, s = '') => { await page.evaluate(([t, s]) => { let d = document.getElementById('cap-ov'); if (!d) { d = document.createElement('div'); d.id = 'cap-ov'; document.body.appendChild(d); } d.innerHTML = t + (s ? '<small>' + s + '</small>' : ''); }, [t, s]); };
  const w = ms => page.waitForTimeout(ms);
  const click = async (sel, pause = 900) => { await page.locator(sel).first().click({ timeout: 5000 }); await w(pause); };
  const shot = async n => page.screenshot({ path: path.join(out, n + '.png') });
  const key = async (k, pause = 600) => { await page.keyboard.press(k); await w(pause); };
  const top = () => page.evaluate(() => scrollTo(0, 0));
  const toWin = () => page.evaluate(() => document.getElementById('win').scrollIntoView({ block: 'start' }));

  await cap('Testmate QA Evidence — clickable prototype', 'Manual test evidence, one key per step. Sample Demo Store test data.'); await w(2400);
  // First launch
  await click('.flow [data-go="first"]', 500);
  await cap('First launch', 'Welcome → Screen Recording permission → quit and reopen → a 3-step sample run'); await w(1200);
  await click('#fl-next', 700); await click('#fl-grant', 700); await click('#fl-next', 700); await click('#fl-next', 900);
  await shot('00-first-launch'); await w(600);
  await click('.flow [data-go="empty"]', 500);
  await cap('Empty Home before the first run'); await w(1500);
  // Home
  await click('.flow [data-go="home"]', 400);
  await cap('1 · Home', 'Resume an auto-saved run, open a recent file, or start a quick run. Recent runs show result, Jira state, Retry and Delete.'); await w(2600); await shot('01-home');
  await click('#browse', 600);
  await cap('2 · Run setup', 'Pick cases; report details for the cover; the Jira key is optional and format-checked'); await w(1400);
  await click('[data-case="TC-013"]', 700); await shot('02-setup'); await w(600);
  await click('#start', 600);
  await cap('3 · Two-row capture bar over the app under test', 'Steps 1–3 done. Hotkey per capture; Capture ▾ changes the area for this capture only.'); await w(1600);
  await key('Shift+F8', 800); await click('#capmenu', 900); await click('[data-once="Region"]', 700); await key('Shift+F8', 1200);
  await shot('03-capture');
  await cap('4 · The step fails', 'The Fail panel opens with nothing preselected: write what actually happened');
  await click('[data-res="Fail"]', 600);
  await page.locator('#note').pressSequentially('"Something went wrong" after Deliver here. Address not saved.', { delay: 22 }); await w(400);
  await page.locator('#kv0').pressSequentially('OD-55120', { delay: 40 }); await w(500);
  await click('[data-tab="api"]', 800);
  await cap('5 · Attach the failing API call — no page reload', 'Click a row to preview it; tick the box or press Space to attach'); await w(1200);
  await click('[data-call="1"] .u', 1000); await click('[data-call="1"] .cb', 1200); await shot('04-fail-api');
  await page.locator('#q').pressSequentially('5xx', { delay: 110 }); await w(1100);
  await page.locator('#q').fill(''); await page.locator('#q').pressSequentially('coupon', { delay: 80 }); await w(1000);
  await click('[data-tab="console"]', 700); await click('#con', 900);
  await cap('6 · Continue to the next step', 'The API call, console messages, step data and note are saved with step 4'); await click('#cont', 1000);
  await cap('A blocked step asks for a reason'); await key('Shift+F8', 500); await click('[data-res="Blocked"]', 700); await click('[data-cat="Test data"]', 600); await click('#rs-save', 800);
  await cap('Pass the remaining steps');
  for (let i = 0; i < 4; i++) { await key('Shift+F8', 300); await click('[data-res="Pass"]', 450); }
  await cap('7 · Review', 'Any Fail → Failed · any Blocked or Not run → Blocked'); await w(1000);
  await click('[data-rv="3"]', 1800); await shot('05-review');
  await click('[data-go="export"]', 700);
  await cap('8 · Privacy check before upload', 'Every image with Leave out; files can be unticked; leaving one out clears the tick'); await w(1500);
  await click('#confirm', 700); await click('[data-lo="4.1"]', 1100); await click('#confirm', 900); await shot('06-export');
  await click('#upload', 600);
  await cap('9 · Done', 'Report saved and uploaded to the Jira issue'); await w(1800); await shot('07-done');
  await cap('Retest failed cases = a new linked run', 'The original run and its report stay unchanged'); await click('#retest', 1800);
  await shot('07b-retest');
  await click('.flow [data-go="home"]', 600);
  await cap('No file, no Jira? It still works.', 'Quick run → each Capture adds a step → report saved on this computer only'); await w(1200);
  await click('#quick', 700); await key('Shift+F8', 500); await click('[data-res="Pass"]', 600); await key('Shift+F8', 500); await click('[data-res="Pass"]', 500);
  await click('#more', 700); await click('#m-finish', 900);
  await page.locator('#qtitle').fill(''); await page.locator('#qtitle').pressSequentially('Sale banner check', { delay: 35 }); await w(500);
  await click('[data-go="export"]', 1000); await shot('08-export-local');
  await click('#exportonly', 1500); await shot('09-done-local');
  await cap('Same app on Windows: Settings', 'Ctrl+Shift hotkeys · unshipped options hidden'); await top(); await page.evaluate(() => document.getElementById('os-win').click()); await w(500);
  await click('.flow [data-go="prefs"]', 500); await click('[data-pt="Capture and hotkeys"]', 1000);
  await cap('Settings: capture and the date-time stamp', 'Delay Off or 3 s · stamp off by default, drawn on report images only · originals always kept');
  await click('input[data-cfg="delay"][value="3 s"]', 700); await click('input[data-cfg="stamp"]', 900); await click('input[data-cfg="stampUser"]', 900);
  await page.evaluate(() => { document.querySelector('input[data-cfg="delay"]').scrollIntoView({ block: 'start' }); scrollBy(0, -130); }); await w(700); await shot('10-settings-capture');
  await cap('Editable hotkeys', 'Record or Clear each key; a conflicting key is refused');
  await page.evaluate(() => document.querySelector('#hkdemo').scrollIntoView({ block: 'center' })); await w(600);
  await click('[data-hrec="bar"]', 500); await key('Control+Shift+F6', 700); await click('#hkdemo', 1400); await shot('10b-settings-hotkeys-win');
  await toWin(); await cap('Settings: where files are saved', 'Folder, per-run sub-folder and file name, with a live preview');
  await click('[data-pt="Output and reports"]', 900); await click('input[value="{case}/{date}"]', 700);
  await page.locator('#o-pat').fill(''); await page.locator('#o-pat').pressSequentially('{case}_{result}_{date}_{tester}', { delay: 40 }); await w(1000); await shot('10c-settings-output');
  await click('[data-pt="Jira"]', 600); await click('#test', 1300); await shot('10d-settings-jira');
  await cap('Connect the browser once', 'Pair the companion extension that records API calls'); await click('.flow [data-go="connect"]', 1000);
  await shot('11-connect'); await click('#pairnext', 1100); await click('#pairnext', 1300);
  await cap('Last phase: browser edition', 'The same flow in a Chrome or Edge side panel'); await top(); await page.evaluate(() => document.getElementById('os-mac').click()); await w(300); await click('.flow [data-go="browser"]', 1100);
  for (const r of ['Pass', 'Pass', 'Pass']) await click(`[data-sp="${r}"]`, 700);
  await shot('12-browser'); await w(600);
  await cap('Testmate QA Evidence', 'Every branch ends with a saved report'); await w(2200);
  await ctx.close(); await browser.close();
  fs.writeFileSync(path.join(out, 'errors.json'), JSON.stringify(errors));
  console.log('page errors:', errors.length, errors.slice(0, 3));
})();

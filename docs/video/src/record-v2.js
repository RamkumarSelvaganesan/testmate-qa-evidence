// Records the walkthrough footage from the CURRENT mock UI (ui/ + ui-tests mock backend) into
// docs/video/src/footage-v2/<chapter>.mp4. Never records the real screen: everything is a Chromium
// page driven by Playwright. Run again after any UI change:
//   node docs/video/src/record-v2.js            all chapters
//   node docs/video/src/record-v2.js 07 09      only these chapters (by name prefix)
//   FRAMES=1 node … 07                         also keep the raw screencast frames
// Needs ui-tests installed (npm ci in ui-tests), ffmpeg on PATH, and for chapter 21 the release
// binary in target/release (cargo build --release -p testmate-desktop).
//
// How it looks: a "stage" page (1440×810 CSS px at deviceScaleFactor 4/3 = 1920×1080) with an
// illustrated desktop, a browser window showing the fictional Demo Store, and the Testmate window
// (the real ui/ in an iframe on the mock backend). The window follows the app's window_mode
// (full 920×680, bar 480×112, panel 480×360, like bar_window.rs) and the camera zooms in on the bar.
// A drawn cursor with a click ripple and a keycap overlay for hotkeys live in the stage page only.
// One story everywhere: tester Priya, Demo Store, TC-014, Jira QA-123, step 5 "Pay with the test
// card" fails with Error 500 (severity Major), like the report pages in src/assets.
'use strict';
const path = require('path');
const fs = require('fs');
const { spawn, execFileSync, spawnSync } = require('child_process');

const SRC = __dirname;
const REPO = path.resolve(SRC, '../../..');
const OUT = path.join(SRC, 'footage-v2');
const TMP = path.join(SRC, '.rec-v2');
const { chromium } = require(path.join(REPO, 'ui-tests/node_modules/@playwright/test'));
const { installMockBackend } = require(path.join(REPO, 'ui-tests/tests/mock-backend.js'));
const PORT = Number(process.env.PORT || 4495);
const BASE = `http://127.0.0.1:${PORT}/`;
const W = 1440, H = 810, DSF = 4 / 3; // 1920×1080 output
const FF = process.env.FFMPEG || 'ffmpeg';
fs.mkdirSync(OUT, { recursive: true });
fs.mkdirSync(TMP, { recursive: true });

// ---------------------------------------------------------------- story data
const STORY = {
  tester: 'Priya',
  jira: 'QA-123',
  build: '2.14.0',
  url: 'https://demo-store.example',
  browser: 'Chrome, 1440x900, 100%',
  env: 'staging',
  account: 'guest buyer (no password)',
  actual: 'Pay shows "Something went wrong" (Error 500). No order is created.',
};

// ---------------------------------------------------------------- Demo Store pages (ESM module → text)
function demoStore() {
  const src = fs.readFileSync(path.join(SRC, 'demo-store.mjs'), 'utf8').replace(/export /g, '');
  // eslint-disable-next-line no-new-func
  return new Function(`${src}; return { demoStoreBody, demoStoreCss, demoStoreHtml };`)();
}
const DS = demoStore();
const STORE_STATES = ['home', 1, 2, 3, 4, 5];

// ---------------------------------------------------------------- init scripts (run in every frame)
function forceMac() {
  Object.defineProperty(navigator, 'userAgentData', { get: () => ({ platform: 'macOS', mobile: false, brands: [] }), configurable: true });
  Object.defineProperty(navigator, 'platform', { get: () => 'MacIntel', configurable: true });
}

// Runs after installMockBackend in the app frame: story data and Demo Store pictures.
function storyWrap(o) {
  if (location.pathname !== '/' || !window.__TAURI_INTERNALS__) return;
  const orig = window.__TAURI_INTERNALS__.invoke;
  const pics = o.pics; // data URLs by Demo Store state 1..5, 'home'
  const evPage = {}; // evidenceId → Demo Store state
  let cursor = 0;
  let fakeMapping = !!o.mappingFirst;
  const walk = (x) => {
    if (!x || typeof x !== 'object') return;
    if (Array.isArray(x)) { x.forEach(walk); return; }
    if (Array.isArray(x.steps) && x.steps.length && typeof x.steps[0] === 'object') {
      if (typeof x.cursor === 'number') cursor = x.cursor;
      x.steps.forEach((s, i) => (s.images || []).forEach((im) => { if (im && im.evidenceId && !evPage[im.evidenceId]) evPage[im.evidenceId] = Math.min(5, i + 1); }));
    }
    for (const k of Object.keys(x)) if (k !== 'steps' && x[k] && typeof x[k] === 'object') walk(x[k]);
  };
  const story = (v) => {
    if (v == null) return v;
    let s = JSON.stringify(v);
    s = s.split('QA-1423').join(o.jira).split('demo.tester').join(o.tester).split('Demo Tester').join(o.tester);
    return JSON.parse(s);
  };
  const pageOf = (id) => evPage[id] || (/past/.test(id) ? 'home' : ((String(id).length % 5) + 1));
  const bytes = (dataUrl) => { const b = atob(dataUrl.split(',')[1]); const u = new Uint8Array(b.length); for (let i = 0; i < b.length; i++) u[i] = b.charCodeAt(i); return u.buffer; };
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    if (cmd === 'evidence_thumb') { await orig(cmd, args).catch(() => {}); return pics[pageOf(args && args.evidenceId)]; }
    if (cmd === 'evidence_preview') { await orig(cmd, args); return bytes(pics[pageOf(args && args.evidenceId)]); }
    if (cmd === 'import_open' && fakeMapping) {
      if (!args || !args.mapping) {
        throw { code: 'missingColumn', message: 'TC-014.xlsx: no Title column. Found: ID, Test name, Action, Expected result, Jira.', details: { missing: 'Title', required: ['Title', 'Step'], found: ['ID', 'Test name', 'Action', 'Expected result', 'Jira'], sheet: null, sheets: [] } };
      }
      fakeMapping = false;
      const v = story(await orig('import_open', {}));
      if (v) v.fileName = 'TC-014.xlsx';
      return v;
    }
    const out = await orig(cmd, args);
    if (cmd === 'run_capture' && out && out.evidenceId) evPage[out.evidenceId] = Math.min(5, cursor + 1);
    walk(out);
    return story(out);
  };
  // "e.g. QA-1423" hints → the story's key (recording only)
  document.addEventListener('DOMContentLoaded', () => {
    for (const e of document.querySelectorAll('[placeholder*="QA-1423"]')) e.placeholder = e.placeholder.split('QA-1423').join(o.jira);
  });
  window.__STORY_WALK__ = walk;
  window.__STORY_ORIG__ = orig;
}

// The region overlay (region.html) gets the frozen frame the stage put in top.__REGION_JPEG__.
function regionWrap() {
  if (location.pathname !== '/region.html') return;
  const jpeg = window.top.__REGION_JPEG__ || '';
  const bin = atob(jpeg);
  const u = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => {
      if (cmd === 'region_info') return { lastRect: null, lastMatches: false, displayChanged: false };
      if (cmd === 'region_frame') return u.buffer.slice(0);
      if (cmd === 'region_select') { setTimeout(() => window.top.__stage.regionDone(args), 60); return null; }
      if (cmd === 'region_cancel') { setTimeout(() => window.top.__stage.regionDone(null), 60); return null; }
      return null;
    },
    transformCallback: () => 0,
  };
}

// ---------------------------------------------------------------- the stage page
function stageHtml(opts) {
  const store = JSON.stringify(Object.fromEntries(STORE_STATES.map((s) => [s, DS.demoStoreBody(s)])));
  return `<!doctype html><html><head><meta charset="utf-8"><title>stage</title><style>
*{box-sizing:border-box}html,body{margin:0;width:${W}px;height:${H}px;overflow:hidden;font-family:-apple-system,system-ui,"Segoe UI",sans-serif}
#cam{position:absolute;inset:0;transform-origin:720px 829px;transition:transform .55s cubic-bezier(.3,.7,.2,1)}
#desk{position:absolute;inset:0;background:radial-gradient(900px 520px at 18% 12%,#e9eefb 0%,transparent 60%),radial-gradient(800px 600px at 95% 100%,#cfdcf6 0%,transparent 60%),linear-gradient(160deg,#dfe6f4,#c8d3ea)}
.win{position:absolute;border-radius:12px;overflow:hidden;box-shadow:0 18px 50px #1c2a4a40,0 0 0 1px #00000014;background:#fff}
#browser{left:56px;top:34px;width:1328px;height:720px;transition:top .55s cubic-bezier(.3,.7,.2,1)}
body.zoomed #browser{top:318px;left:230px}
.tb{height:34px;background:#eef0f4;border-bottom:1px solid #d9dce3;display:flex;align-items:center;gap:8px;padding:0 14px;font-size:13px;color:#555}
.dots i{display:inline-block;width:11px;height:11px;border-radius:50%;margin-right:6px;background:#cfd3da}
.url{margin-left:14px;flex:0 1 520px;background:#fff;border:1px solid #d9dce3;border-radius:7px;padding:3px 12px;color:#333}
#store{border:0;width:100%;height:calc(100% - 34px);display:block;pointer-events:none}
#appwin{left:${(W - 920) / 2}px;top:${(H - 680 - 30) / 2}px;width:920px;height:710px}
#appwin .tb{height:30px;justify-content:center;position:relative;font-weight:600;color:#3a3f4a}
#appwin .tb .dots{position:absolute;left:12px;top:9px}
#app{border:0;width:100%;height:calc(100% - 30px);display:block;background:#fff}
#appwin.bar .tb,#appwin.panel .tb{display:none}
#appwin.bar #app,#appwin.panel #app{height:100%}
#appwin.bar{left:${(W - 480) / 2}px;top:${H - 112 - 24}px;width:480px;height:112px}
#appwin.panel{left:${(W - 480) / 2}px;top:${H - 360 - 24}px;width:480px;height:360px}
#appwin.gone{opacity:0;pointer-events:none}
#region{position:absolute;inset:0;border:0;width:${W}px;height:${H}px;display:none;z-index:50}
#keys{position:absolute;left:50%;top:40px;transform:translateX(-50%) translateY(-12px);opacity:0;transition:opacity .2s,transform .2s;z-index:90;display:flex;gap:10px;align-items:center;
  background:#15171bdd;color:#fff;border-radius:16px;padding:12px 20px;font:600 28px -apple-system,system-ui;box-shadow:0 10px 30px #0004}
#keys.on{opacity:1;transform:translateX(-50%)}
#keys kbd{font:600 30px -apple-system,system-ui;background:#2c3038;border:1px solid #4a4f5a;border-bottom-width:3px;border-radius:9px;padding:4px 14px;min-width:44px;text-align:center}
#keys span{font-size:22px;color:#c9d4ff;margin-left:6px}
#cursor{position:absolute;left:0;top:0;width:26px;height:34px;z-index:100;pointer-events:none;transform:translate(-100px,-100px);filter:drop-shadow(0 2px 3px #0005)}
.ripple{position:absolute;z-index:99;pointer-events:none;width:44px;height:44px;margin:-22px 0 0 -22px;border-radius:50%;border:3px solid #3b6cff;background:#3b6cff33;animation:rip .5s ease-out forwards}
@keyframes rip{from{transform:scale(.3);opacity:1}to{transform:scale(1.25);opacity:0}}
${opts.extraCss || ''}
</style></head><body>
<div id="cam"><div id="desk"></div>
<div id="browser" class="win"><div class="tb"><span class="dots"><i></i><i></i><i></i></span><span class="url">demo-store.example/checkout</span></div><iframe id="store"></iframe></div>
<div id="appwin" class="win ${opts.hideApp ? 'gone' : ''}"><div class="tb"><span class="dots"><i></i><i></i><i></i></span>Testmate QA Evidence</div><iframe id="app" name="app" src="${opts.appSrc || '/'}"></iframe></div>
</div>
<iframe id="region" name="region"></iframe>
<div id="keys"></div>
<svg id="cursor" viewBox="0 0 26 34"><path d="M2 2 L2 27 L8.5 21 L13 31 L17.5 29 L13 19.5 L22 19.5 Z" fill="#111" stroke="#fff" stroke-width="2" stroke-linejoin="round"/></svg>
<script>
const STORE = ${store};
const CAMERA = ${opts.camera === false ? 'false' : 'true'};
const ZOOM = ${opts.zoom || 1.6};
const app = document.getElementById('app'), win = document.getElementById('appwin'), cam = document.getElementById('cam');
const store = document.getElementById('store');
store.srcdoc = '<!doctype html><html><head><style>' + ${JSON.stringify(DS.demoStoreCss)} + '</style></head><body></body></html>';
let storeState = null, forced = null, mode = 'full', camBusy = 0, regionOn = false;
function setStore(s) { if (s === storeState) return; const d = store.contentDocument; if (!d || !d.body) return; d.body.innerHTML = STORE[s]; storeState = s; }
store.addEventListener('load', () => { storeState = null; setStore(forced || ${JSON.stringify(opts.store || 'home')}); });
let forcedCam = null;
function setCam(z, o) {
  const t = z === 1 ? 'none' : 'scale(' + z + ')';
  const org = o || '720px 829px';
  if ((cam.style.transform || 'none') !== t || (cam.style.transformOrigin || '720px 829px') !== org) {
    cam.style.transformOrigin = org; cam.style.transform = t;
    document.body.classList.toggle('zoomed', z !== 1 && !o); camBusy = Date.now() + 650;
  }
}
setInterval(() => {
  const w = app.contentWindow; if (!w) return;
  const vis = (id) => { const e = w.document && w.document.getElementById(id); return !!e && !e.hidden && e.offsetParent !== null; };
  const scr = vis('panel') ? 'panel' : vis('bar') ? (w.__MOCK_WINDOW_MODE__ === 'panel' ? 'panel' : 'bar') : 'full';
  const m = regionOn ? mode : scr;
  if (m !== mode) { mode = m; win.classList.toggle('bar', m === 'bar'); win.classList.toggle('panel', m === 'panel'); camBusy = Date.now() + 650; }
  if (!regionOn) { if (forcedCam) setCam(forcedCam.z, forcedCam.o); else setCam(CAMERA && m !== 'full' ? ZOOM : 1); }
  if (forced) setStore(forced);
  else if (m !== 'full') { const t = w.document.getElementById('bar-title'); const n = t && /Step (\\d+)/.exec(t.textContent); if (n) setStore(Math.min(5, Number(n[1]))); }
}, 40);
const cur = document.getElementById('cursor');
window.__stage = {
  cursor(x, y) { cur.style.transform = 'translate(' + (x - 3) + 'px,' + (y - 2) + 'px)'; },
  hideCursor(h) { cur.style.display = h ? 'none' : ''; },
  ripple(x, y) { const r = document.createElement('div'); r.className = 'ripple'; r.style.left = x + 'px'; r.style.top = y + 'px'; document.body.append(r); setTimeout(() => r.remove(), 600); },
  keys(list, label) { const k = document.getElementById('keys'); k.innerHTML = list.map((x) => '<kbd>' + x + '</kbd>').join('') + (label ? '<span>' + label + '</span>' : ''); k.classList.add('on'); clearTimeout(this._kt); this._kt = setTimeout(() => k.classList.remove('on'), 1500); },
  store(s) { forced = s; if (s) setStore(s); },
  busy() { return Date.now() < camBusy; },
  focus(z, x, y) { forcedCam = z ? { z, o: x + 'px ' + y + 'px' } : null; camBusy = Date.now() + 650; },
  mode() { return mode; },
  app(show) { win.classList.toggle('gone', !show); },
  region(on) {
    const r = document.getElementById('region');
    regionOn = on;
    if (on) { setCam(1); r.style.display = 'block'; r.src = '/region.html'; win.classList.add('gone'); }
    else { r.style.display = 'none'; r.src = 'about:blank'; win.classList.remove('gone'); }
  },
  regionDone(rect) { this.region(false); this._regionRect = rect; if (rect) app.contentWindow.__MOCK_HOTKEY__('region'); },
};
</script></body></html>`;
}

// ---------------------------------------------------------------- server, browser
let server, browser;
async function startServer() {
  server = spawn(process.execPath, [path.join(REPO, 'ui-tests/serve.js')], { env: { ...process.env, PORT: String(PORT) }, stdio: 'ignore' });
  for (let i = 0; i < 50; i++) {
    try { const r = await fetch(BASE); if (r.ok) return; } catch { /* not yet */ }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`server on ${PORT} did not start`);
}

let PICS = null; // Demo Store screenshots (data URLs) used as the captured evidence
async function demoPics() {
  if (PICS) return PICS;
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  const p = await ctx.newPage();
  PICS = {};
  for (const s of STORE_STATES) {
    await p.setContent(DS.demoStoreHtml(s));
    PICS[s] = 'data:image/jpeg;base64,' + (await p.screenshot({ type: 'jpeg', quality: 82 })).toString('base64');
  }
  await ctx.close();
  return PICS;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const rnd = (a, b) => a + Math.random() * (b - a);

// ---------------------------------------------------------------- one stage = one chapter
async function stage(scenario = {}, opts = {}) {
  const pics = await demoPics();
  const ctx = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: DSF, colorScheme: opts.dark ? 'dark' : 'light' });
  const page = await ctx.newPage();
  await page.route(BASE + '__stage', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: stageHtml(opts) }));
  await page.addInitScript(forceMac);
  const sc = Object.assign({ tester: STORY.tester }, scenario);
  sc.settings = Object.assign({ theme: opts.dark ? 'dark' : 'light', tester: STORY.tester }, scenario.settings || {});
  await page.addInitScript(installMockBackend, sc);
  await page.addInitScript(storyWrap, { pics, jira: STORY.jira, tester: STORY.tester, mappingFirst: !!opts.mappingFirst });
  await page.addInitScript(regionWrap);
  await page.goto(BASE + '__stage');
  const S = new Stage(page, ctx);
  await S.appFrame();
  await sleep(400);
  return S;
}

class Stage {
  constructor(page, ctx) {
    this.page = page;
    this.ctx = ctx;
    this.x = W * 0.62;
    this.y = H * 0.7;
    this.frames = [];
    this.app = page.frameLocator('#app');
  }
  async appFrame() {
    for (let i = 0; i < 100; i++) {
      const f = this.page.frames().find((x) => x.name() === 'app');
      if (f && (await f.evaluate(() => !!window.__MOCK__ && document.readyState === 'complete').catch(() => false))) { this.f = f; return f; }
      await sleep(50);
    }
    throw new Error('app frame not ready');
  }
  /** Evaluate in the app frame. */
  ev(fn, arg) { return this.f.evaluate(fn, arg); }
  loc(sel) { return typeof sel === 'string' ? this.app.locator(sel) : sel; }
  async vis(sel, timeout = 8000) { await this.loc(sel).first().waitFor({ state: 'visible', timeout }); }
  async hidden(sel, timeout = 8000) { await this.loc(sel).first().waitFor({ state: 'hidden', timeout }); }
  async hold(ms = 1200) { await sleep(ms); }
  async camIdle() { for (let i = 0; i < 40 && (await this.page.evaluate(() => window.__stage.busy())); i++) await sleep(50); }

  // ---- cursor
  async moveTo(x, y, ms) {
    const dx = x - this.x, dy = y - this.y;
    const dist = Math.hypot(dx, dy);
    if (dist < 1) return;
    ms = ms ?? Math.min(950, Math.max(320, 260 + dist * 0.55));
    const n = Math.max(8, Math.round(ms / 16));
    const ox = this.x, oy = this.y;
    const bend = (Math.random() - 0.5) * Math.min(80, dist * 0.15); // a slight arc
    const nx = -dy / (dist || 1), ny = dx / (dist || 1);
    for (let i = 1; i <= n; i++) {
      const t = i / n;
      const e = t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2; // ease in-out
      const arc = Math.sin(Math.PI * e) * bend;
      const px = ox + dx * e + nx * arc, py = oy + dy * e + ny * arc;
      await this.page.mouse.move(px, py);
      await this.page.evaluate(([a, b]) => window.__stage.cursor(a, b), [px, py]);
      await sleep(Math.max(0, ms / n - 6));
    }
    this.x = x; this.y = y;
  }
  async box(sel) {
    const l = this.loc(sel).first();
    await l.waitFor({ state: 'visible', timeout: 8000 });
    await this.camIdle();
    await l.scrollIntoViewIfNeeded().catch(() => {});
    const b = await l.boundingBox();
    if (!b) throw new Error(`no box for ${sel}`);
    return b;
  }
  async hover(sel, { dx = 0, dy = 0, ms, fx = 0.5, fy = 0.5 } = {}) {
    const b = await this.box(sel);
    const jx = Math.min(0.12, 8 / b.width), jy = Math.min(0.1, 4 / b.height);
    await this.moveTo(b.x + b.width * (fx + rnd(-jx, jx)) + dx, b.y + b.height * (fy + rnd(-jy, jy)) + dy, ms);
    return b;
  }
  async click(sel, opts = {}) {
    await this.hover(sel, opts);
    await sleep(opts.pre ?? 140);
    await this.page.evaluate(([a, b]) => window.__stage.ripple(a, b), [this.x, this.y]);
    await this.page.mouse.down();
    await sleep(70);
    await this.page.mouse.up();
    await sleep(opts.post ?? 260);
  }
  async type(text, { min = 45, max = 115 } = {}) {
    for (const ch of text) {
      await this.page.keyboard.type(ch);
      let d = rnd(min, max);
      if (ch === ' ') d += rnd(10, 50);
      if (/[.,]/.test(ch)) d += rnd(80, 150);
      await sleep(d);
    }
  }
  async clickType(sel, text, opts = {}) {
    await this.click(sel, opts);
    if (opts.clear) { await this.page.keyboard.press('Meta+A'); await this.page.keyboard.press('Backspace'); await sleep(150); }
    await this.type(text, opts);
  }
  async keys(list, label, ms = 500) {
    await this.page.evaluate(([l, t]) => window.__stage.keys(l, t), [list, label || '']);
    await sleep(ms);
  }
  async hotkey(action, list, label) {
    await this.keys(list, label, 250);
    await this.ev((a) => window.__STORY_ORIG__('run_view').then(window.__STORY_WALK__, () => {}).then(() => window.__MOCK_HOTKEY__(a)), action);
    await sleep(400);
  }
  /** Camera punch-in on an element of the app (z = scale), or back with focus(null). */
  async focus(sel, z = 1.5) {
    if (!sel) { this._focused = false; await this.page.evaluate(() => window.__stage.focus(null)); await sleep(650); return; }
    if (this._focused) { await this.page.evaluate(() => window.__stage.focus(null)); await sleep(650); }
    this._focused = true;
    const b = await this.loc(sel).first().boundingBox();
    // transform-origin o with scale z keeps o fixed: pick o so the element centre lands near the screen centre
    const cx = b.x + b.width / 2, cy = b.y + b.height / 2;
    const ox = Math.max(0, Math.min(W, (W / 2 - z * cx) / (1 - z)));
    const oy = Math.max(0, Math.min(H, (H / 2 - z * cy) / (1 - z)));
    await this.page.evaluate(([zz, x, y]) => window.__stage.focus(zz, x, y), [z, ox, oy]);
    await sleep(700);
  }
  async parkCursor(x = W * 0.62, y = H * 0.72) { this.x = x; this.y = y; await this.page.evaluate(([a, b]) => window.__stage && window.__stage.cursor(a, b), [x, y]); }

  // ---- recording (CDP screencast: crisp JPEG frames with timestamps)
  async start() {
    await this.parkCursor(this.x, this.y);
    this.cdp = await this.ctx.newCDPSession(this.page);
    this.frames = [];
    this.cdp.on('Page.screencastFrame', (f) => {
      this.frames.push({ data: f.data, t: f.metadata.timestamp });
      this.cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {});
    });
    await this.cdp.send('Page.startScreencast', { format: 'jpeg', quality: 92, maxWidth: 1920, maxHeight: 1080, everyNthFrame: 1 });
    await sleep(500);
  }
  async stop(name, tail = 800) {
    await sleep(tail);
    const tEnd = Date.now() / 1000;
    await this.cdp.send('Page.stopScreencast');
    await sleep(100);
    await this.ctx.close();
    return encode(name, this.frames, tEnd);
  }
}

function encode(name, frames, tEnd) {
  if (!frames.length) throw new Error(`${name}: no frames`);
  const dir = path.join(TMP, name);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  const lines = ['ffconcat version 1.0'];
  frames.forEach((f, i) => {
    const file = path.join(dir, `${String(i).padStart(5, '0')}.jpg`);
    fs.writeFileSync(file, Buffer.from(f.data, 'base64'));
    const next = i + 1 < frames.length ? frames[i + 1].t : tEnd;
    lines.push(`file '${file}'`, `duration ${Math.max(0.001, next - f.t).toFixed(4)}`);
  });
  lines.push(`file '${path.join(dir, `${String(frames.length - 1).padStart(5, '0')}.jpg`)}'`);
  const list = path.join(dir, 'list.ffconcat');
  fs.writeFileSync(list, lines.join('\n') + '\n');
  const mp4 = path.join(OUT, `${name}.mp4`);
  execFileSync(FF, ['-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', list,
    '-vf', 'fps=30,scale=1920:1080:flags=lanczos,format=yuv420p', '-c:v', 'libx264', '-preset', 'medium', '-crf', '18',
    '-movflags', '+faststart', '-an', mp4]);
  if (!process.env.FRAMES) fs.rmSync(dir, { recursive: true, force: true });
  const d = Number(execFileSync('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', mp4]).toString().trim());
  console.log(`${name}.mp4  ${d.toFixed(1)} s  ${(fs.statSync(mp4).size / 1024).toFixed(0)} KB`);
  return { name, d };
}

// ---------------------------------------------------------------- shared flows (fast, before start())
async function toSetup(S) {
  await S.vis('#home');
  await S.loc('#open-cases').click();
  await S.vis('#setup');
}
async function fillSetup(S) {
  await S.loc('#f-jira').fill(STORY.jira);
  await S.loc('#f-build').fill(STORY.build);
  await S.loc('#f-browser').fill(STORY.browser);
  await S.loc('#f-url').fill(STORY.url);
  await S.loc('#f-env').fill(STORY.env);
}
async function toBar(S) {
  await toSetup(S);
  await fillSetup(S);
  await S.loc('#start-run').click();
  await S.vis('#bar');
  await sleep(500);
}
async function quickPass(S) {
  await S.loc('#btn-capture').click();
  await sleep(150);
  await S.loc('#btn-pass').click();
  await sleep(460);
}
async function failStep5(S, { severity = 'major' } = {}) {
  await S.loc('#btn-capture').click();
  await sleep(150);
  await S.loc('#btn-fail').click();
  await S.vis('#panel-text');
  await S.loc('#panel-text').fill(STORY.actual);
  if (severity) await S.ev((v) => { const r = document.querySelector(`#sev-wrap input[value="${v}"]`); if (r) r.click(); }, severity);
  await S.loc('#panel-save').click();
  await sleep(500);
}
async function finishRun(S, slow = false) {
  const fin = S.loc('#btn-finish');
  if (!(await fin.isVisible())) { if (slow) await S.click('#btn-more'); else await S.loc('#btn-more').click(); }
  if (slow) await S.click('#btn-finish'); else await fin.click();
  await sleep(300);
  if (await S.loc('#bar-fin').isVisible()) await S.loc('#fin-leave').click();
  await S.vis('#review');
  await sleep(500);
}
async function toReview(S) {
  await toBar(S);
  for (let i = 0; i < 4; i++) await quickPass(S);
  await failStep5(S);
  await S.vis('#bar');
  await finishRun(S);
}
async function exportNow(S, slow = false) {
  if (slow) await S.click('#export'); else await S.loc('#export').click();
  for (let i = 0; i < 80; i++) {
    if (await S.loc('#done').isVisible()) break;
    for (const b of ['#evidence-ok', '#confirm-ok']) {
      if (await S.loc(b).isVisible()) { if (slow) await S.click(b); else await S.loc(b).click(); }
    }
    await sleep(60);
  }
  await S.vis('#done');
}

// ---------------------------------------------------------------- chapters
const CH = {};

CH['01-precheck'] = async () => {
  const S = await stage({ firstLaunch: true, precheck: 'blocking', fixResolves: true, precheckRunDelayMs: 500, precheckFixDelayMs: 400 });
  await S.start();
  await S.vis('#precheck');
  await S.hold(1800);
  await S.click(S.app.locator('#rows-fix button, #fix-box button').first());
  await S.hold(1500);
  await S.vis('#continue:not([disabled])', 10000);
  await S.hold(1200);
  await S.click('#continue');
  await S.vis('#home');
  await S.hold(1400);
  await S.stop('01-precheck');
};



// helpers for chapters
const card = (S, n) => S.app.locator(`#review-steps [data-step]`).nth(n - 1);
async function settingsTab(S, tab, slow = true) {
  if (!(await S.loc('#settings').isVisible())) { if (slow) await S.click('#open-settings'); else await S.loc('#open-settings').click(); await S.vis('#settings'); }
  if (slow) await S.click(`#tab-${tab}`); else await S.loc(`#tab-${tab}`).click();
  await sleep(300);
}
async function goHome(S) {
  await S.loc('#home-btn').click();
  await S.vis('#home');
  await sleep(400);
}
const REPORT1 = path.join(SRC, 'assets/report-page-1.png');
const REPORT6 = path.join(SRC, 'assets/report-page-6.png');
/** Shows the exported PDF (the real sample export's pages) in a document window on the stage. */
async function showReport(S, pages, { holdEach = 1800 } = {}) {
  const imgs = pages.map((p) => 'data:image/png;base64,' + fs.readFileSync(p).toString('base64'));
  await S.page.evaluate((list) => {
    const w = document.createElement('div');
    w.id = 'docwin';
    w.className = 'win';
    w.style.cssText = 'left:200px;top:18px;width:1040px;height:776px;z-index:40;opacity:0;transform:scale(.96);transition:opacity .3s,transform .3s;background:#e9ebef';
    w.innerHTML = '<div class="tb" style="justify-content:center;position:relative;font-weight:600;color:#3a3f4a"><span class="dots" style="position:absolute;left:12px;top:11px"><i></i><i></i><i></i></span>TC-014_Place-an-order-as-a-guest_Failed_2026-12-19_1425.pdf</div><div id="docpages" style="height:calc(100% - 34px);overflow:hidden;padding:18px 0 900px"></div>';
    document.getElementById('cam').append(w);
    const pg = w.querySelector('#docpages');
    for (const src of list) { const i = document.createElement('img'); i.src = src; i.style.cssText = 'display:block;width:820px;margin:0 auto 18px;box-shadow:0 2px 10px #0003;background:#fff'; pg.append(i); }
    requestAnimationFrame(() => { w.style.opacity = '1'; w.style.transform = 'none'; });
  }, imgs);
  await sleep(holdEach);
  for (let i = 1; i < pages.length; i++) {
    await S.page.evaluate((k) => { const pg = document.getElementById('docpages'); const im = pg.querySelectorAll('img')[k]; pg.scrollTo({ top: im.offsetTop - 18, behavior: 'smooth' }); }, i);
    await sleep(holdEach);
  }
}

CH['00-hook'] = async () => {
  // The finished result first: Done with "Uploaded to QA-123", then the report itself.
  const S = await stage({ jira: true });
  await toReview(S);
  await exportNow(S);
  await S.loc('#done-jira').click();
  await S.vis('#privacy-confirm');
  await S.loc('#privacy-confirm').check();
  await S.loc('#privacy-upload').click();
  await S.app.locator('#jira-progress-title', { hasText: 'Uploaded to' }).waitFor({ timeout: 10000 });
  await S.start();
  await S.hold(1600);
  await S.click('#jira-progress-close');
  await S.hold(900);
  await S.hover('#open-report');
  await S.hold(300);
  await showReport(S, [REPORT1, REPORT6], { holdEach: 2200 });
  await S.stop('00-hook', 600);
};

CH['home-tour'] = async () => {
  // Empty Home first, then the same Home with runs.
  const S = await stage({ pastRuns: false });
  await S.vis('#home');
  await S.start();
  await S.hold(1500);
  await S.stop('home-tour-empty', 200);
  const T = await stage({ olderRuns: 12 });
  await T.vis('#home');
  await T.start();
  await T.hold(900);
  await T.hover('#open-cases'); await T.hold(800);
  await T.hover('#quick-run'); await T.hold(800);
  await T.hover('#open-settings'); await T.hold(700);
  await T.hover('#recent', { fy: 0.2 }); await T.hold(700);
  await T.click('#more-runs-btn');
  await T.hold(700);
  await T.ev(() => document.getElementById('recent').lastElementChild.scrollIntoView({ behavior: 'smooth', block: 'end' }));
  await T.hold(1500);
  const r = await T.stop('home-tour-runs', 600);
  // join: empty Home, then Home with runs
  const list = path.join(TMP, 'home-tour.txt');
  fs.writeFileSync(list, `file '${path.join(OUT, 'home-tour-empty.mp4')}'\nfile '${path.join(OUT, 'home-tour-runs.mp4')}'\n`);
  execFileSync(FF, ['-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', list, '-c', 'copy', path.join(OUT, 'home-tour.mp4')]);
  fs.rmSync(path.join(OUT, 'home-tour-empty.mp4')); fs.rmSync(path.join(OUT, 'home-tour-runs.mp4'));
  return { name: 'home-tour', d: r.d + 2.2 };
};

CH['02-home'] = async () => {
  const S = await stage({});
  await S.vis('#home');
  await S.start();
  await S.hold(900);
  await S.hover('#open-cases'); await S.hold(800);
  await S.hover('#recent', { fy: 0.3 }); await S.hold(800);
  await S.click('#quick-run');
  await S.vis('#setup');
  await S.hold(700);
  await S.click('#start-run');
  await S.vis('#bar');
  await S.hold(800);
  await S.click('#btn-capture');
  await S.hold(400);
  await S.clickType('#step-text-input', 'Open the Demo Store home page', { fx: 0.03 });
  await S.page.keyboard.press('Enter');
  await S.hold(400);
  await S.click('#btn-pass');
  await S.hold(600);
  await S.click('#btn-capture');
  await S.hold(400);
  await S.clickType('#step-text-input', 'Search for wireless headphones', { fx: 0.03 });
  await S.page.keyboard.press('Enter');
  await S.hold(500);
  await S.click('#btn-finish');
  await S.vis('#bar-fin');
  await S.hold(1700);
  await S.click('#fin-pass');
  await S.vis('#review');
  await S.hold(1500);
  await S.stop('02-home');
};

CH['03-import'] = async () => {
  const S = await stage({ projectConfig: 'untrusted' }, { mappingFirst: true });
  await S.vis('#home');
  await S.start();
  await S.hold(700);
  await S.click('#open-cases');
  await S.vis('#map-modal');
  await S.hold(1400);
  await S.hover('#map-title-col'); await S.hold(600);
  await S.hover('#map-step-col'); await S.hold(600);
  await S.click('#map-ok');
  await S.vis('#trust-modal', 6000);
  await S.hold(2200);
  await S.click('#trust-yes');
  await S.hidden('#trust-modal');
  await S.hold(600);
  await S.click(S.app.locator('#case-list').getByText('TC-014', { exact: true }));
  await S.hold(1800);
  await S.hold(300);
  await S.stop('03-import', 400);
};

CH['04-setup'] = async () => {
  const S = await stage({});
  await toSetup(S);
  await S.start();
  await S.hold(900);
  await S.hover('#f-tester'); await S.hold(500);
  await S.clickType('#f-jira', STORY.jira, { clear: true }); await S.hold(300);
  await S.clickType('#f-build', STORY.build, { clear: true }); await S.hold(300);
  await S.clickType('#f-browser', STORY.browser, { clear: true, min: 30, max: 80 }); await S.hold(300);
  await S.clickType('#f-url', STORY.url, { clear: true, min: 25, max: 60 }); await S.hold(300);
  await S.clickType('#f-env', STORY.env, { clear: true }); await S.hold(800);
  await S.click('#start-run');
  await S.vis('#bar');
  await S.hold(1600);
  await S.stop('04-setup');
};

CH['05-bar'] = async () => {
  const S = await stage({});
  await toBar(S);
  await S.start();
  await S.hold(1200);
  await S.hover('#bar-title'); await S.hold(700);
  await S.hover('#bar-step'); await S.hold(900);
  for (const b of ['#btn-capture', '#btn-pass', '#btn-fail', '#btn-blocked', '#btn-skip']) { await S.hover(b); await S.hold(450); }
  await S.click('#btn-more'); await S.hold(1400);
  await S.page.keyboard.press('Escape'); await S.hold(400);
  // the tester keeps working in the browser: the bar stays on top
  await S.moveTo(700, 300); await S.hold(1000);
  await S.stop('05-bar');
};

CH['06-hotkeys'] = async () => {
  const S = await stage({});
  await S.vis('#home');
  await settingsTab(S, 'capture', false);
  await S.ev(() => document.getElementById('hotkeys-box').scrollIntoView({ block: 'start' }));
  await S.start();
  await S.hold(600);
  await S.focus('#hotkey-list', 1.45);
  await S.hover(S.app.locator('#hotkey-list li').first(), { fx: 0.55 });
  await S.hold(1000);
  const row = S.app.getByRole('button', { name: /Record key for Pass/ });
  await S.click(row);
  await S.hold(600);
  await S.keys(['⌘', 'C'], 'Copy', 200);
  await S.page.keyboard.press('Meta+c');
  await S.hold(2200);
  await S.keys(['⌥', '⇧', '⌘', 'K'], '', 200);
  await S.page.keyboard.press('Alt+Shift+Meta+k');
  await S.hold(2200);
  await S.stop('06-hotkeys');
};

CH['07-capture'] = async () => {
  const S = await stage({});
  await toBar(S);
  await S.start();
  await S.hold(900);
  await S.hotkey('capture', ['⇧', '⌘', 'F8'], 'Capture');
  await S.hold(1600);
  // Region: the screen freezes, drag a box, Enter.
  await S.keys(['⇧', '⌘', 'F9'], 'Region', 300);
  await S.page.evaluate(() => { window.__stage.hideCursor(true); window.__stage.app(false); });
  await sleep(120);
  const jpeg = (await S.page.screenshot({ type: 'jpeg', quality: 88 })).toString('base64');
  await S.page.evaluate((j) => { window.__REGION_JPEG__ = j; window.__stage.hideCursor(false); window.__stage.region(true); }, jpeg);
  await sleep(1300);
  await S.moveTo(240, 250);
  await S.page.mouse.down();
  await S.moveTo(980, 520, 900);
  await S.hold(600);
  await S.page.mouse.up();
  await S.hold(500);
  await S.page.keyboard.press('Enter');
  await S.hold(1400);
  await S.stop('07-capture', 300);
};

CH['07b-capture-ask'] = async () => {
  const S = await stage({ settings: { captureMode: 'ask' } });
  await toBar(S);
  await S.start();
  await S.hold(700);
  await S.click('#btn-capture');
  await S.vis('#bar-ask');
  await S.hold(1500);
  await S.click('#ask-full');
  await S.hold(1600);
  await S.stop('07b-capture-ask');
};

CH['08-mark'] = async () => {
  const S = await stage({});
  await toBar(S);
  await S.start();
  await S.hold(800);
  for (let i = 0; i < 2; i++) {
    await S.click('#btn-capture'); await S.hold(500);
    await S.click('#btn-pass'); await S.hold(900);
  }
  // a wrong click: Undo puts the step back
  await S.click('#btn-capture'); await S.hold(400);
  await S.click('#btn-pass'); await S.hold(500);
  const undo = S.app.locator('#toast').getByRole('button', { name: /Undo/ });
  await S.click(undo); await S.hold(1300);
  await S.click('#btn-pass'); await S.hold(900);
  await S.click('#btn-capture'); await S.hold(400);
  await S.click('#btn-pass'); await S.hold(1200);
  await S.stop('08-mark');
};

CH['09-fail'] = async () => {
  const S = await stage({});
  await toBar(S);
  for (let i = 0; i < 4; i++) await quickPass(S);
  await S.start();
  await S.hold(1000);
  await S.click('#btn-capture'); await S.hold(700);
  await S.click('#btn-fail');
  await S.vis('#panel-text');
  await S.hold(700);
  await S.clickType('#panel-text', STORY.actual, { min: 30, max: 75 });
  await S.hold(500);
  await S.click(S.app.locator('#sev-wrap label', { hasText: 'Major' }));
  await S.hold(1300);
  await S.click('#panel-save');
  await S.hold(1500);
  await S.stop('09-fail');
};

CH['10-extension'] = async () => {
  const S = await stage({ apiCalls: 'demo', apiConsole: 'demo' });
  await toBar(S);
  for (let i = 0; i < 4; i++) await quickPass(S);
  await S.loc('#btn-capture').click();
  await sleep(200);
  await S.loc('#btn-fail').click();
  await S.vis('#panel-text');
  await S.loc('#panel-text').fill(STORY.actual);
  await S.ev(() => document.querySelector('#sev-wrap input[value="major"]').click());
  await S.start();
  await S.hold(800);
  await S.click('#ptab-api');
  await S.hold(1500);
  const bad = S.app.locator('#api-list li', { has: S.app.locator('.api-st.bad') }).first();
  await S.click(bad.locator('input[type=checkbox]').first());
  await S.hold(700);
  await S.click(bad, { fx: 0.6 });
  await S.hold(2000);
  if (await S.loc('#api-pv-close').isVisible()) { await S.click('#api-pv-close'); await S.hold(400); }
  await S.click('#api-attach');
  await S.hold(1300);
  await S.stop('10-extension', 300);
};

CH['11-resume'] = async () => {
  const S = await stage({ crashedRun: true, crashedNotice: true });
  await S.vis('#home');
  await S.start();
  await S.hold(500);
  await S.focus(S.app.locator('#recent li').first(), 1.5);
  await S.hold(1600);
  await S.focus(null);
  await S.click(S.app.getByRole('button', { name: /^Resume/ }).first());
  await S.vis('#bar');
  await S.hold(2200);
  await S.stop('11-resume');
};

CH['12-review'] = async () => {
  const S = await stage({});
  await toReview(S);
  await S.start();
  await S.hold(1200);
  // rename step 2
  await S.click(card(S, 2).locator('.edit-text'));
  await S.hold(300);
  await S.page.keyboard.press('End');
  await S.type(' (Wireless headphones A1)');
  await S.page.keyboard.press('Enter');
  await S.hold(1000);
  // status change asks for a reason (shown, then cancelled to keep the story)
  await S.click(card(S, 4).locator('.status-menu'));
  await S.hold(900);
  await S.click(card(S, 4).locator('[role=option][data-value="blocked"]'));
  await S.hold(1600);
  await S.page.keyboard.press('Escape');
  await S.hold(500);
  // full-size screenshot of the failed step
  await S.click(card(S, 5).locator('.thumb-btn').first());
  await S.vis('#viewer-modal');
  await S.hold(2000);
  await S.page.keyboard.press('Escape');
  await S.hold(600);
  await S.hover('#export');
  await S.hold(1200);
  await S.stop('12-review');
};

CH['13-export'] = async () => {
  const S = await stage({});
  await toReview(S);
  await exportNow(S);
  await S.start();
  await S.hold(1500);
  await S.hover('#done-report'); await S.hold(900);
  await S.click('#open-report');
  await showReport(S, [REPORT1, REPORT6], { holdEach: 2000 });
  await S.page.evaluate(() => document.getElementById('docwin').remove());
  await S.hold(300);
  // export again → version 2
  await S.click('#done-review');
  await S.vis('#review');
  await S.hold(600);
  await exportNow(S, true);
  await S.hold(600);
  await S.hover('#done-version');
  await S.hold(1300);
  await S.stop('13-export', 400);
};

CH['14-verify'] = async () => {
  const S = await stage({ verify: 'ok' });
  await toReview(S);
  await exportNow(S);
  await goHome(S);
  await S.start();
  await S.hold(900);
  await S.click(S.app.getByRole('button', { name: /Verify files of .*(TC-014|Place an order)/ }).first());
  await S.vis('#verify-summary');
  await S.hold(800);
  await S.focus('#verify-summary', 1.6);
  await S.hold(2200);
  await S.stop('14-verify', 400);
};

CH['15-privacy'] = async () => {
  const S = await stage({ jira: true });
  await toReview(S);
  await exportNow(S);
  await S.start();
  await S.hold(800);
  await S.click('#done-jira');
  await S.vis('#privacy-body');
  await S.hold(500);
  await S.focus('#privacy-modal .modal', 1.3);
  await S.hold(1300);
  // leave out the address screenshot (step 4: customer data)
  await S.click(S.app.locator('#privacy-images input[type=checkbox]').nth(3));
  await S.hold(1200);
  await S.hover('#privacy-upload'); await S.hold(700);
  await S.click('#privacy-confirm');
  await S.hold(800);
  await S.hover('#privacy-upload'); await S.hold(1200);
  await S.stop('15-privacy');
};

CH['16-jira'] = async () => {
  // (a) connect once in Settings, (b) upload, (c) offline → Not uploaded on Home → Retry now.
  const S = await stage({ jira: false, jiraConnect: 'ok' });
  await S.vis('#home');
  await settingsTab(S, 'jira', false);
  await S.start();
  await S.hold(700);
  if (!(await S.loc('#jira-use').isChecked())) { await S.click('#jira-use'); await S.hold(500); }
  await S.clickType('#jira-site', 'https://demo.atlassian.net', { clear: true, min: 25, max: 60 });
  await S.clickType('#jira-email', 'priya@demo-store.example', { clear: true, min: 25, max: 60 });
  await S.click('#jira-token');
  await S.keys(['⌘', 'V'], 'Paste', 200);
  await S.loc('#jira-token').fill('ATATT3xFfGF0demo-token-not-real');
  await S.hold(500);
  await S.click('#jira-connect');
  await S.hold(2200);
  await S.stop('16-jira-connect', 300);

  const U = await stage({ jira: true });
  await toReview(U);
  await exportNow(U);
  await U.loc('#done-jira').click();
  await U.vis('#privacy-confirm');
  await U.start();
  await U.hold(500);
  await U.click('#privacy-confirm');
  await U.click('#privacy-upload');
  await U.app.locator('#jira-progress-title', { hasText: 'Uploaded to' }).waitFor({ timeout: 10000 });
  await U.hold(2200);
  await U.stop('16-jira-upload', 300);

  const O = await stage({ jira: true, jiraError: 'offline' });
  await toReview(O);
  await exportNow(O);
  await O.loc('#done-jira').click();
  await O.vis('#privacy-confirm');
  await O.loc('#privacy-confirm').check();
  await O.loc('#privacy-upload').click();
  await O.vis('#jira-progress-close', 10000);
  await O.loc('#jira-progress-close').click();
  await goHome(O);
  await O.start();
  await O.hold(400);
  await O.focus(O.app.locator('#recent li').first(), 1.5);
  await O.hold(2000);
  await O.ev(() => { window.__MOCK__.jiraError = null; });
  await O.click(O.app.getByRole('button', { name: /^Retry now/ }).first());
  await O.focus(null);
  await O.vis('#privacy-confirm', 6000);
  await O.hold(800);
  await O.click('#privacy-confirm');
  await O.click('#privacy-upload');
  await O.app.locator('#jira-progress-title', { hasText: 'Uploaded to' }).waitFor({ timeout: 10000 });
  await O.hold(1500);
  await O.click('#jira-progress-close');
  await O.hold(1500);
  const r = await O.stop('16-jira-retry', 300);
  const parts = ['16-jira-connect', '16-jira-upload', '16-jira-retry'].map((n) => path.join(OUT, `${n}.mp4`));
  const list = path.join(TMP, '16.txt');
  fs.writeFileSync(list, parts.map((f) => `file '${f}'`).join('\n') + '\n');
  execFileSync(FF, ['-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', list, '-c', 'copy', path.join(OUT, '16-jira.mp4')]);
  parts.forEach((f) => fs.rmSync(f));
  return { name: '16-jira', d: r.d };
};

CH['17-bug'] = async () => {
  const S = await stage({ jira: true });
  await toBar(S);
  for (let i = 0; i < 4; i++) await quickPass(S);
  await S.loc('#btn-capture').click();
  await sleep(200);
  await S.loc('#btn-fail').click();
  await S.vis('#panel-text');
  await S.loc('#panel-text').fill(STORY.actual);
  await S.ev(() => document.querySelector('#sev-wrap input[value="major"]').click());
  await S.start();
  await S.hold(900);
  await S.click('#panel-logbug');
  await S.vis('#bug-summary', 8000);
  await S.hold(1800);
  await S.ev(() => document.getElementById('bug-fields').scrollIntoView({ block: 'center', behavior: 'smooth' }));
  await S.hold(1800);
  if (await S.loc('#bug-checked').isVisible()) { await S.click('#bug-checked'); await S.hold(500); }
  await S.click('#bug-create');
  await S.hold(1800);
  await S.stop('17-bug');
};

CH['18-retest'] = async () => {
  const S = await stage({});
  await toReview(S);
  await exportNow(S);
  await S.start();
  await S.hold(900);
  await S.click('#retest');
  await S.vis('#retest-build');
  await S.hold(600);
  await S.page.keyboard.press('Meta+A');
  await S.type('2.14.1');
  await S.hold(600);
  await S.click('#retest-go');
  await S.vis('#bar');
  await S.hold(1800);
  await S.hover('#bar-retest'); await S.hold(1200);
  await S.stop('18-retest');
};

CH['settings-basics'] = async () => {
  const S = await stage({ settings: { tester: '' } });
  await S.vis('#home');
  await S.start();
  await S.hold(600);
  await S.click('#open-settings');
  await S.vis('#settings');
  await S.hold(600);
  await S.clickType(S.app.locator('#pane-general input[data-key="tester"]'), STORY.tester, { clear: true });
  await S.hold(900);
  await S.click('#tab-output');
  await S.hold(700);
  await S.hover('#set-outdir'); await S.hold(700);
  await S.click('#pick-folder'); await S.hold(1200);
  await S.click('#set-paper');
  await S.loc('#set-paper').selectOption({ index: 1 });
  await S.hold(1200);
  await S.ev(() => { let e = document.getElementById('tab-capture'); while (e) { if (e.scrollTop) e.scrollTop = 0; e = e.parentElement; } document.scrollingElement.scrollTop = 0; });
  await S.hold(300);
  await S.click('#tab-capture');
  await S.hold(500);
  await S.ev(() => document.getElementById('hotkeys-box').scrollIntoView({ block: 'start', behavior: 'smooth' }));
  await S.hold(2200);
  await S.stop('settings-basics');
};

CH['19-settings'] = async () => {
  const S = await stage({ projectConfig: 'untrusted' });
  await S.vis('#home');
  await S.start();
  await S.hold(500);
  await settingsTab(S, 'output');
  await S.hover(S.app.locator('#pane-output input[data-key="fileNamePattern"]')); await S.hold(900);
  await S.hover(S.app.locator('#pane-output input[data-key="formatPdf"]')); await S.hold(700);
  await S.click('#settings-back');
  await S.vis('#home');
  await S.hold(300);
  await S.click('#open-cases');
  await S.vis('#trust-modal');
  await S.hold(400);
  await S.focus('#trust-modal .modal', 1.35);
  await S.hold(2200);
  await S.click('#trust-yes');
  await S.focus(null);
  await S.hidden('#trust-modal');
  await S.hold(500);
  await S.click('#setup-back');
  await S.vis('#home');
  await settingsTab(S, 'capture');
  await S.hold(500);
  const ov = S.app.getByText(/Overridden by/).first();
  await S.focus(ov, 1.6);
  await S.hover(ov);
  await S.hold(1800);
  await S.stop('19-settings', 400);
};

CH['20-protection'] = async () => {
  const S = await stage({});
  await S.vis('#home');
  await settingsTab(S, 'capture', false);
  await S.start();
  await S.hold(900);
  await S.hover(S.app.locator('#pane-capture input[data-key="captureProtection"]'));
  await S.hold(1500);
  await S.click('#settings-back');
  await S.vis('#home');
  await S.loc('#open-cases').click();
  await S.vis('#setup');
  await fillSetup(S);
  await S.click('#start-run');
  await S.vis('#bar');
  await S.hold(800);
  await S.click('#btn-more');
  await S.hold(900);
  await S.click('#m-share');
  await S.hold(1500);
  await S.click('#btn-more');
  await S.hold(1600);
  await S.page.keyboard.press('Escape');
  await S.stop('20-protection');
};

CH['21-cli'] = async () => {
  const BIN = process.env.TESTMATE_BIN || path.join(REPO, 'target/release/Testmate QA Evidence');
  const work = path.join(TMP, 'cli');
  fs.rmSync(work, { recursive: true, force: true });
  const run = path.join(work, 'Testmate QA Evidence Results/2026-12-19/TC-014');
  fs.mkdirSync(path.dirname(run), { recursive: true });
  fs.mkdirSync(path.join(work, 'home'), { recursive: true });
  fs.mkdirSync(path.join(work, 'Test cases'), { recursive: true });
  // the real sample export the report pages come from (made by the app's own export code)
  const sample = process.env.SAMPLE_RUN || path.join(SRC, 'assets/sample-run/TC-014');
  fs.cpSync(sample, run, { recursive: true });
  const team = path.join(work, 'Test cases/testmate.yml');
  const exec = (args) => {
    const r = spawnSync(BIN, args, { cwd: work, encoding: 'utf8', timeout: 8000, env: { ...process.env, HOME: path.join(work, 'home') } });
    if (r.status === null) throw new Error(`CLI did not exit: ${args.join(' ')}`);
    const fix = (t) => t.split(work).join('~').replace(/Checked: .*UTC/, (m) => m);
    return { out: fix(r.stdout + r.stderr), code: r.status };
  };
  const steps = [];
  steps.push({ cmd: 'testmate verify "Testmate QA Evidence Results/2026-12-19/TC-014"', ...exec(['verify', 'Testmate QA Evidence Results/2026-12-19/TC-014']) });
  fs.writeFileSync(team, 'captureMode: region\nnamePattern: "{case}_{title}_{result}_{date}"\npaperSize: a4\nformatDocx: true\nformatPdf: true\n');
  steps.push({ cmd: 'testmate config check "Test cases/testmate.yml"', ...exec(['config', 'check', 'Test cases/testmate.yml']) });
  fs.writeFileSync(team, 'captureMode: region\nfileNamePattern: "{case}_{title}_{result}_{date}"\npaperSize: a4\nformatDocx: true\nformatPdf: true\n');
  steps.push({ comment: '# fix the typo: namePattern → fileNamePattern' });
  steps.push({ cmd: 'testmate config check "Test cases/testmate.yml"', ...exec(['config', 'check', 'Test cases/testmate.yml']) });
  fs.writeFileSync(path.join(TMP, 'cli-output.json'), JSON.stringify(steps, null, 2));

  const ctx = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: DSF });
  const page = await ctx.newPage();
  await page.setContent(`<!doctype html><html><head><style>
*{box-sizing:border-box}body{margin:0;width:${W}px;height:${H}px;overflow:hidden;background:radial-gradient(900px 520px at 18% 12%,#e9eefb 0%,transparent 60%),linear-gradient(160deg,#dfe6f4,#c8d3ea);font-family:-apple-system,system-ui}
.win{position:absolute;left:110px;top:40px;width:1220px;height:730px;border-radius:12px;overflow:hidden;background:#1d1f23;box-shadow:0 18px 50px #1c2a4a40}
.tb{height:32px;background:#2b2e34;color:#aab;font:13px -apple-system,system-ui;display:flex;align-items:center;justify-content:center;position:relative}
.tb i{position:absolute;top:11px;width:11px;height:11px;border-radius:50%;background:#555a63}
pre{margin:0;padding:14px 18px;color:#d8dee9;font:15px/1.5 Menlo,monospace;white-space:pre-wrap;height:calc(100% - 32px);overflow:hidden}
.p{color:#8fbcbb}.ok{color:#a5d6a7}.bad{color:#ff8a80}.c{color:#ffcc80}.cur{background:#d8dee9;color:#1d1f23}
</style></head><body><div class="win"><div class="tb"><i style="left:12px"></i><i style="left:29px"></i><i style="left:46px"></i>Terminal — QA lead</div><pre id="t"></pre></div></body></html>`);
  const S = new Stage(page, ctx);
  await S.start();
  const add = (html) => page.evaluate((h) => { const t = document.getElementById('t'); t.insertAdjacentHTML('beforeend', h); t.scrollTop = t.scrollHeight; }, html);
  const esc = (x) => x.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  await sleep(600);
  for (const st of steps) {
    if (st.comment) { await add(`<span class="c">${esc(st.comment)}</span>\n`); await sleep(1300); continue; }
    await add('<span class="p">$ </span>');
    for (const ch of st.cmd) { await add(esc(ch)); await sleep(rnd(22, 60)); }
    await sleep(350);
    await add('\n');
    const lines = st.out.replace(/\n+$/, '').split('\n');
    for (const l of lines) {
      const cls = /^(Result: All|No problems|  OK )/.test(l) ? 'ok' : /^(  Unknown|1 problem|\d+ problems)/.test(l) ? 'bad' : '';
      await add(cls ? `<span class="${cls}">${esc(l)}</span>\n` : `${esc(l)}\n`);
      await sleep(35);
    }
    await page.evaluate(() => {}).then(() => sleep(250));
    await add('<span class="p">$ </span>echo $?\n');
    await add(`<span class="${st.code === 0 ? 'ok' : 'bad'}">${st.code}</span>\n\n`);
    await sleep(2300);
    if (st === steps[0]) { await page.evaluate(() => { document.getElementById('t').textContent = ''; }); }
  }
  await sleep(800);
  return S.stop('21-cli', 600);
};

// ---------------------------------------------------------------- main
async function main() {
  const want = process.argv.slice(2);
  const names = Object.keys(CH).filter((n) => !want.length || want.some((w) => n.startsWith(w)));
  await startServer();
  browser = await chromium.launch({ channel: process.env.CHANNEL || 'chrome' });
  const res = [];
  try {
    for (const n of names) {
      const t = Date.now();
      try { res.push(await CH[n]()); } catch (e) { console.error(`${n} FAILED:`, e.message.split('\n').slice(0, 3).join(' | ')); res.push({ name: n, error: e.message }); }
      console.log(`  (${((Date.now() - t) / 1000).toFixed(0)} s)`);
    }
  } finally {
    await browser.close();
    server.kill();
  }
  fs.writeFileSync(path.join(TMP, 'last-run.json'), JSON.stringify(res, null, 2));
  if (res.some((r) => r && r.error)) process.exitCode = 1;
}
if (require.main === module) main().catch((e) => { console.error(e); process.exit(1); });
// For probes: node -e "require('./record-v2.js').probe(async (stage, h) => { ... })"
async function probe(fn) {
  await startServer();
  browser = await chromium.launch({ channel: process.env.CHANNEL || 'chrome' });
  try { await fn(stage, { toBar, toReview, exportNow, quickPass, failStep5, finishRun, sleep }); } finally { await browser.close(); server.kill(); }
}
module.exports = { STORY, CH, probe };

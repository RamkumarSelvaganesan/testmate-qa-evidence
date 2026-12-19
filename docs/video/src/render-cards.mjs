// Renders the still cards, the background, the section labels and the thumbnail
// as PNG with Playwright (Chromium from ui-tests). Colours from ui/styles.css.
import { createRequire } from 'module';
import fs from 'fs';
import path from 'path';
import { sections, PARTS } from './sections.mjs';
import os from 'os';
import crypto from 'crypto';
import { execFileSync } from 'child_process';

const VIDEO = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..');
const REPO = path.resolve(VIDEO, '../..');
const require = createRequire(path.join(REPO, 'ui-tests/package.json'));
const { chromium } = require('@playwright/test');
const OUT = path.join(VIDEO, '.build/cards');
fs.mkdirSync(OUT, { recursive: true });

const img = (p) => `data:image/png;base64,${fs.readFileSync(p).toString('base64')}`;
const page1 = img(path.join(VIDEO, 'src/assets/report-page-1.png'));
const page6 = img(path.join(VIDEO, 'src/assets/report-page-6.png'));
const installImg = img(path.join(REPO, 'docs/guide/images/install-extension.png'));

const base = `*{box-sizing:border-box}html,body{margin:0}body{width:1920px;height:1080px;font-family:system-ui,-apple-system,"Segoe UI",sans-serif;color:#eceef2;
background:radial-gradient(1200px 700px at 20% 10%,#25336b 0%,transparent 60%),radial-gradient(900px 600px at 90% 100%,#1b3fa8 0%,transparent 55%),#15171b;overflow:hidden}
.k{color:#6b8cff}.muted{color:#a3a9b6}h1{font-size:84px;margin:0;letter-spacing:-1px}h2{font-size:56px;margin:0 0 30px}
.pill{display:inline-block;padding:10px 22px;border-radius:40px;background:#22293d;color:#c9d4ff;font-size:28px;font-weight:600}
.box{background:#1e2127;border:1px solid #2d313a;border-radius:22px;padding:34px 40px}
.soon{display:inline-block;background:#f0b45a;color:#15171b;font-weight:800;font-size:30px;padding:10px 24px;border-radius:12px}
code,pre{font-family:Menlo,monospace}`;

const cards = {
  bg: `<body></body>`,
  hook: `<body><div style="position:absolute;left:110px;top:120px;width:700px">
    <div class="pill">Testmate QA Evidence</div>
    <h1 style="margin-top:36px;font-size:76px;line-height:1.1">What if this took <span class="k">2 minutes</span><br>instead of 30?</h1>
    <p class="muted" style="font-size:34px;margin-top:34px">A finished evidence report: every step, every screenshot, the failed step with its severity.</p>
    <div style="margin-top:40px;display:inline-flex;gap:14px;align-items:center;background:#18301f;color:#5bd18a;border-radius:14px;padding:16px 26px;font-size:32px;font-weight:700">✓ Uploaded to QA-123</div></div>
    <img src="${page1}" style="position:absolute;left:900px;top:70px;height:940px;border-radius:10px;box-shadow:0 30px 80px #000a;transform:rotate(-3deg)">
    <img src="${page6}" style="position:absolute;left:1180px;top:330px;width:700px;border-radius:10px;box-shadow:0 30px 80px #000c;transform:rotate(2deg)"></body>`,
  problem: `<body><div style="padding:120px 140px"><h2>Manual test evidence today</h2>
    <div style="display:grid;grid-template-columns:1fr 1fr;gap:34px;font-size:40px">
    <div class="box">⎙ Print Screen → paste in Word → type a caption.<br><span class="muted">For every step.</span></div>
    <div class="box">⚠ Steps get missed.<br><span class="muted">Screenshots in the wrong order.</span></div>
    <div class="box">🐞 Bugs without context.<br><span class="muted">No API call, no console error.</span></div>
    <div class="box">🔍 Audit asks: “Prove it.”<br><span class="muted">Where is the evidence?</span></div></div></div></body>`,
  solution: `<body><div style="padding:170px 150px"><div class="pill">Free · open source · Mac + Windows</div>
    <h1 style="margin-top:40px;font-size:104px">Testmate <span class="k">QA Evidence</span></h1>
    <p style="font-size:46px;margin-top:40px;line-height:1.45">Press a hotkey at each step → mark Pass or Fail →<br>get a Word + PDF/A report. Upload to Jira if you want.</p>
    <p class="muted" style="font-size:36px;margin-top:30px">Evidence stays on your computer.</p></div></body>`,
  extension: `<body><div style="padding:90px 120px;display:grid;grid-template-columns:1fr 1fr;gap:60px;align-items:center">
    <div><div class="pill">Browser extension · Chrome / Edge</div><h2 style="margin-top:30px">Install once, in 3 steps</h2>
    <ol style="font-size:40px;line-height:1.7;padding-left:46px">
    <li>Settings → API evidence →<br><b>Install browser extension</b></li>
    <li><code>chrome://extensions</code> →<br><b>Developer mode</b> on</li>
    <li><b>Load unpacked</b> → pick the folder<br>Testmate opened</li></ol>
    <p class="muted" style="font-size:30px">Free and self-installed: no store needed.</p></div>
    <img src="${installImg}" style="width:100%;border-radius:14px;box-shadow:0 20px 60px #000a"></div></body>`,
  report: `<body><div style="position:absolute;left:110px;top:110px;width:560px">
    <div class="pill">Real export · sample run</div><h2 style="margin-top:30px;font-size:60px">Word + PDF/A</h2>
    <p style="font-size:36px;line-height:1.5">Cover with the overall result and environment.<br><br>One section per step: screenshot, expected, actual, severity.</p></div>
    <img src="${page1}" style="position:absolute;left:720px;top:60px;height:960px;border-radius:8px;box-shadow:0 30px 80px #000a">
    <img src="${page6}" style="position:absolute;left:1130px;top:420px;width:740px;border-radius:8px;box-shadow:0 30px 80px #000c"></body>`,
  mcp: `<body><div style="padding:100px 130px"><span class="soon">Coming soon — not in this version</span>
    <h2 style="margin-top:34px;font-size:64px">AI apps can drive a Testmate run (MCP)</h2>
    <div style="display:grid;grid-template-columns:1.1fr 1fr;gap:50px">
    <div class="box" style="font-size:28px"><div class="muted" style="margin-bottom:14px">Planned setup: Settings → AI apps → copy this into your AI app</div>
    <pre style="font-size:30px;line-height:1.5;margin:0;color:#c9d4ff">{
  "mcpServers": {
    "testmate": {
      "command": "…/Testmate QA Evidence",
      "args": ["--mcp"]
    }
  }
}</pre></div>
    <ul style="font-size:36px;line-height:1.65;margin:0">
    <li><b>Off by default.</b> You allow each AI app.</li>
    <li>Agent actions are marked in Review and the report.</li>
    <li>Uploads and bugs still need <b>your</b> privacy check.</li>
    <li>Pause AI apps at any time.</li></ul></div></div></body>`,
  benefits: `<body><div style="padding:130px 140px"><h2 style="font-size:64px">Why testers and leads like it</h2>
    <div style="display:grid;grid-template-columns:repeat(3,1fr);gap:36px;margin-top:50px">
    <div class="box" style="font-size:40px"><div style="font-size:80px">⏱</div><b>Time saved</b><p class="muted" style="font-size:32px">The report writes itself while you test.</p></div>
    <div class="box" style="font-size:40px"><div style="font-size:80px">✔</div><b>Audit-ready</b><p class="muted" style="font-size:32px">SHA-256 checksums and Verify, PDF/A.</p></div>
    <div class="box" style="font-size:40px"><div style="font-size:80px">🔒</div><b>Private</b><p class="muted" style="font-size:32px">Local-first. Token in the OS keychain. Nothing leaves without the privacy check.</p></div></div></div></body>`,
  cta: `<body><div style="padding:180px 150px"><div class="pill">Free · open source · macOS + Windows</div>
    <h1 style="margin-top:40px;font-size:96px">Try it on your <span class="k">next test cycle</span></h1>
    <p style="font-size:44px;margin-top:40px">Download from the <b>releases page</b>.<br>Send us your feedback.</p>
    <p class="muted" style="font-size:34px;margin-top:40px">Testmate QA Evidence</p></div></body>`,
  roadmap: `<body><div style="padding:110px 140px"><div class="pill">What you'll see</div>
    <h2 style="margin-top:30px;font-size:64px">Four parts, in the order you use the app</h2>
    <div style="display:grid;grid-template-columns:1fr 1fr;gap:30px;margin-top:20px">
    ${Object.entries(PARTS).map(([k, t]) => {
      const ch = sections.filter((x) => x.label && x.label[3] === k).map((x) => `${x.label[0]}&nbsp;${x.label[1].replace(/ /g, '&nbsp;')}`);
      return `<div class="box"><div style="display:flex;align-items:center;gap:20px"><span style="background:#f0b45a;color:#15171b;font-weight:800;font-size:44px;border-radius:14px;padding:4px 22px">${k}</span><b style="font-size:46px">${t}</b></div><p class="muted" style="font-size:27px;line-height:1.5;margin:18px 0 0">${ch.join(' · ')}</p></div>`;
    }).join('')}</div></div></body>`,
  install: `<body><div style="padding:120px 150px"><div class="pill">Install · free · no account</div>
    <h2 style="margin-top:30px;font-size:66px">Get the installer from the <span class="k">releases page</span></h2>
    <div style="display:grid;grid-template-columns:1fr 1fr;gap:40px;margin-top:30px;font-size:38px;line-height:1.55">
    <div class="box"><b>macOS</b> · .dmg<p class="muted" style="font-size:31px;margin:14px 0 0">First open: System Settings → Privacy &amp; Security → <b style="color:#eceef2">Open Anyway</b>.<br>Allow Screen Recording when asked.</p></div>
    <div class="box"><b>Windows 10 / 11</b> · .exe or .msi<p class="muted" style="font-size:31px;margin:14px 0 0">“Windows protected your PC” →<br><b style="color:#eceef2">More info → Run anyway</b>.</p></div></div>
    <p class="muted" style="font-size:32px;margin-top:40px">Then the pre-check runs by itself on the first start.</p></div></body>`,
  recap: `<body><div style="padding:150px 140px"><div class="pill">Recap</div>
    <h2 style="margin-top:30px;font-size:66px">The whole flow</h2>
    <div style="display:flex;gap:22px;align-items:stretch;margin-top:40px;font-size:34px">
    ${[['A', 'Setup', 'Install · pre-check · settings'], ['B', 'Run', 'Capture · Pass / Fail · severity · API calls'], ['C', 'Finish', 'Review · Word + PDF/A · Verify'], ['C', 'Share', 'Privacy check · Jira upload · bug · retest']]
      .map(([k, t, d], i) => `${i ? '<div style="align-self:center;font-size:60px;color:#6b8cff">→</div>' : ''}<div class="box" style="flex:1;padding:28px"><span style="background:#f0b45a;color:#15171b;font-weight:800;border-radius:10px;padding:2px 14px">${k}</span><div style="font-size:48px;font-weight:800;margin:16px 0 10px">${t}</div><div class="muted" style="font-size:28px;line-height:1.45">${d}</div></div>`).join('')}</div>
    <p style="font-size:38px;margin-top:50px">⏱ Time saved · ✔ Audit-ready evidence · 🔒 Everything local</p></div></body>`,
  thumb: `<body style="width:1280px;height:720px"><div style="position:absolute;left:70px;top:90px;width:640px">
    <div class="pill" style="font-size:24px">Beginner walkthrough · Tanglish</div>
    <h1 style="margin-top:30px;font-size:78px;line-height:1.05">Testmate<br><span class="k">QA Evidence</span></h1>
    <p style="font-size:34px;margin-top:26px">Hotkey → screenshot → Word + PDF report → Jira</p></div>
    <img src="${page1}" style="position:absolute;left:800px;top:50px;height:640px;border-radius:8px;box-shadow:0 20px 60px #000a;transform:rotate(-3deg)"></body>`,
};

const label = ([n, title, sub, part]) => `<body style="background:transparent;width:1920px;height:120px">
  <div style="position:absolute;left:60px;top:22px;display:flex;align-items:center;gap:18px;background:#15171bee;border:1px solid #2d313a;border-radius:18px;padding:14px 26px 14px 14px;box-shadow:0 8px 30px #0006">
  ${part ? `<span style="background:#f0b45a;color:#15171b;font-weight:800;font-size:26px;border-radius:12px;padding:8px 14px">${part} · ${PARTS[part]}</span>` : ''}
  <span style="background:#2456e6;color:#fff;font-weight:800;font-size:32px;border-radius:12px;min-width:56px;text-align:center;padding:6px 12px">${n}</span>
  <span style="font-size:38px;font-weight:700;color:#fff">${title}</span>
  <span style="font-size:32px;color:#c9d4ff">· ${sub}</span></div></body>`;

// ---- "What you get": the real export of the sample run (Priya, TC-014) in src/assets/sample-run.
const RUN = path.join(VIDEO, 'src/assets/sample-run/TC-014');
const runFiles = fs.readdirSync(RUN).filter((f) => !f.startsWith('.') && f !== 'session.jsonl');
const imgs = fs.readdirSync(path.join(RUN, 'images')).filter((f) => f.endsWith('.png')).sort();
const docx = runFiles.find((f) => f.endsWith('.docx')), pdf = runFiles.find((f) => f.endsWith('.pdf'));
const kb = (f) => `${Math.round(fs.statSync(path.join(RUN, f)).size / 1024).toLocaleString('en')} KB`;
const row = (icon, name, what, indent = 0) => `<div style="display:grid;grid-template-columns:60px 1fr 430px;align-items:center;padding:16px 26px;border-bottom:1px solid #2d313a;padding-left:${26 + indent}px">
  <span style="font-size:40px">${icon}</span><span style="font-size:${indent ? 26 : 30}px;font-family:Menlo,monospace;color:#eceef2">${name}</span><span class="muted" style="font-size:28px">${what}</span></div>`;
cards['results-folder'] = `<body><div style="padding:90px 130px"><div class="pill">Real export · sample run</div>
  <h2 style="margin-top:26px;font-size:58px">What you get: one folder per run</h2>
  <div class="box" style="padding:0;overflow:hidden">
  <div style="background:#262a33;padding:14px 26px;font-size:26px;color:#a3a9b6">📁 Testmate results / TC-014 / …</div>
  ${row('📄', docx, `Word report · editable · ${kb(docx)}`)}
  ${row('📕', pdf, `PDF/A report · archive · ${kb(pdf)}`)}
  ${row('🗂️', 'images/', `${imgs.length} original screenshots (PNG)`)}
  ${imgs.slice(0, 2).map((f) => row('🖼️', f, 'step · figure · id', 50)).join('')}
  ${row('🔐', 'manifest.json', 'SHA-256 of every file, for Verify')}</div></div></body>`;
cards['results-images'] = `<body><div style="padding:80px 110px"><div class="pill">images/ · full resolution</div>
  <h2 style="margin-top:24px;font-size:54px">Every screenshot, as captured</h2>
  <div style="display:grid;grid-template-columns:repeat(3,1fr);gap:26px">
  ${imgs.map((f) => `<figure style="margin:0"><img src="${img(path.join(RUN, 'images', f))}" style="width:100%;border-radius:10px;border:1px solid #2d313a"><figcaption class="muted" style="font-size:22px;font-family:Menlo,monospace;margin-top:8px">${f}</figcaption></figure>`).join('')}
  </div></div></body>`;
// Jira issue view (illustration): the comment lines as the core build_comment writes them for this run.
const man = JSON.parse(fs.readFileSync(path.join(RUN, 'manifest.json'), 'utf8'));
const manSha = crypto.createHash('sha256').update(fs.readFileSync(path.join(RUN, 'manifest.json'))).digest('hex');
const zip = docx.replace(/\.docx$/, '_images.zip');
const comment = [
  'Testmate QA Evidence: Failed · Place an order as a guest', 'Steps: Pass 4, Fail 1', 'Fail severity: Major 1',
  'Tester: Priya · 19 Dec 2026, 14:25', 'Environment: macOS 15.2 · Testmate 0.1.0', 'Build: 2.14.0',
  'Base URL: https://demo-store.example', 'Browser: Chrome, 1440×900, 100%', 'Report version 1',
  `Files: ${docx}, ${pdf}, ${zip}`, `manifest.json SHA-256: ${manSha.slice(0, 24)}…`, `testmate-run:${man.runId} v1`];
const att = (icon, name) => `<div style="display:flex;gap:12px;align-items:center;background:#f4f5f7;border:1px solid #dfe1e6;border-radius:6px;padding:12px 16px;font-size:20px;color:#172b4d;width:520px"><span style="font-size:30px">${icon}</span><span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${name}</span></div>`;
cards['jira-issue'] = `<body style="background:#e9ebee"><div style="position:absolute;right:40px;top:30px" class="pill">Illustration</div>
  <div style="margin:60px 110px;background:#fff;border-radius:10px;box-shadow:0 10px 40px #0002;padding:44px 56px;color:#172b4d;font-family:-apple-system,'Segoe UI',sans-serif;height:940px">
  <div style="font-size:24px;color:#5e6c84">Projects / QA / <b>QA-123</b></div>
  <div style="font-size:44px;font-weight:600;margin:12px 0 26px">Guest checkout: place an order as a guest</div>
  <div style="font-size:26px;font-weight:600;margin-bottom:12px">Attachments (3)</div>
  <div style="display:flex;gap:16px;margin-bottom:34px">${att('📄', docx)}${att('📕', pdf)}${att('🗜️', zip)}</div>
  <div style="font-size:26px;font-weight:600;margin-bottom:14px">Activity · Comments</div>
  <div style="display:flex;gap:18px"><div style="width:52px;height:52px;border-radius:50%;background:#2456e6;color:#fff;font-weight:700;font-size:26px;display:flex;align-items:center;justify-content:center">P</div>
  <div style="flex:1;border:1px solid #dfe1e6;border-radius:8px;padding:20px 26px;font-size:23px;line-height:1.55">
  <div style="color:#5e6c84;font-size:20px;margin-bottom:8px"><b style="color:#172b4d">Priya</b> · just now</div>
  ${comment.map((l, i) => `<div style="${i === 0 ? 'font-weight:700' : ''}${i >= comment.length - 2 ? ';color:#5e6c84;font-size:19px;font-family:Menlo,monospace' : ''}">${l}</div>`).join('')}</div></div></div></body>`;

const b = await chromium.launch({ channel: 'chrome' });
const ctx = await b.newContext({ viewport: { width: 1920, height: 1080 } });
const p = await ctx.newPage();
for (const [name, html] of Object.entries(cards)) {
  const w = name === 'thumb' ? 1280 : 1920, h = name === 'thumb' ? 720 : 1080;
  await p.setViewportSize({ width: w, height: h });
  await p.setContent(`<!doctype html><meta charset="utf-8"><style>${base}</style>${html}`);
  await p.waitForTimeout(100);
  await p.screenshot({ path: path.join(OUT, `${name}.png`) });
}
await p.setViewportSize({ width: 1920, height: 120 });
for (const s of sections) {
  if (!s.label) continue;
  await p.setContent(`<!doctype html><meta charset="utf-8"><style>${base}</style>${label(s.label)}`);
  await p.screenshot({ path: path.join(OUT, `label-${s.id}.png`), omitBackground: true });
}
// Word report: Quick Look's HTML preview of the real .docx (no Word needed), shown as one long page.
const RES = path.join(VIDEO, '.build/results');
fs.rmSync(RES, { recursive: true, force: true });
fs.mkdirSync(RES, { recursive: true });
try {
  execFileSync('qlmanage', ['-p', '-o', RES, path.join(RUN, docx)], { stdio: 'ignore' });
  const html = path.join(RES, `${docx}.qlpreview`, 'Preview.html');
  await p.setViewportSize({ width: 1100, height: 900 });
  await p.goto('file://' + html);
  await p.addStyleTag({ content: `html{background:#c9ccd2}body{width:900px;margin:36px auto;background:#fff;padding:60px 70px;box-shadow:0 6px 30px #0004;font-family:"Helvetica Neue",Arial,sans-serif;font-size:15px}img{max-width:100%;height:auto}` });
  await p.waitForTimeout(300);
  await p.screenshot({ path: path.join(OUT, 'word-tall.png'), fullPage: true });
} catch (e) { console.log('word preview skipped:', e.message); }
// PDF/A report: pages rendered at 150 dpi with PyMuPDF (in the TTS venv).
const PY = process.env.TTS_PYTHON || path.join(os.homedir(), '.venvs/indic-tts/bin/python');
try {
  execFileSync(PY, ['-I', '-W', 'ignore', '-c', `import pymupdf,sys
d=pymupdf.open(sys.argv[1])
for i,pg in enumerate(d): pg.get_pixmap(dpi=150).save(f"{sys.argv[2]}/pdf-p{i+1}.png")`, path.join(RUN, pdf), OUT], { stdio: 'inherit' });
} catch (e) { console.log('pdf pages skipped:', e.message); }
await b.close();
console.log('cards done');

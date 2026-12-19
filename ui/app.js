// Testmate QA Evidence desktop UI. Contract: docs/dev/ipc-contract.md.
// Vanilla ES modules; every backend string is set with textContent.

import { invoke, $, el, button, STATUS, OVERALL, CATEGORY, chip, plural, trashButton, listen, modalKeys, thumb, cachedThumb, onEsc, cardError, busyTry } from './dom.js';
import { initSettings, openSettings, loadTheme, openHowTo, fetchSettings, currentSettings, checkProjectTrust } from './settings.js';
import { maybeStartKeyCheck, wireKeyCheck } from './hotkeys.js';

// Screens not needed at start load on first use (same-origin modules, allowed by the CSP).
const lazy = (load) => { let p = null; return () => (p ??= load()); };
const precheck = lazy(() => import('./precheck.js'));
const apiCalls = lazy(() => import('./apicalls.js').then((m) => {
  m.initApiCalls({
    currentStep: () => currentStep(),
    setRun: (v) => { run = v; },
    toast: (t) => toast(t),
    showError: (e) => showError(e),
    openHowTo: () => openHowTo(),
  });
  return m;
}));
const jira = lazy(() => import('./jira.js').then((m) => { m.initJira({ openJiraSettings: () => openSettings('jira') }); return m; }));
const startUpload = (opts) => jira().then((m) => m.startUpload(opts));
const askIssueKey = (k) => jira().then((m) => m.askIssueKey(k));

const SCREENS = ['precheck', 'home', 'setup', 'bar', 'panel', 'review', 'done', 'settings'];

let app = null;        // AppState
let imported = null;   // ImportView | null (null = Quick run)
let picked = null;     // caseId picked on #setup
let run = null;        // RunView
let panelKind = null;  // 'fail' | 'blocked' | 'skipped'
let busy = 0;          // actions in flight; polling waits while > 0
let current = null;

// ---------- screens and errors ----------

function show(id) {
  if (id !== current) hideToast();
  for (const s of SCREENS) $(s).hidden = s !== id;
  current = id;
  document.body.dataset.screen = id;
  clearError();
  const h1 = $(id).querySelector('h1');
  if (h1) {
    if (!h1.hasAttribute('tabindex')) h1.tabIndex = -1;
    h1.focus();
  }
}

function errorBox() {
  return current ? $(current).querySelector('.error') : null;
}

let barErrTimer = 0;
function showError(e) {
  const box = errorBox();
  const text = typeof e === 'string' ? e : e && e.message ? e.message : String(e);
  if (box) box.textContent = text;
  else console.warn(text);
  if (current === 'bar') {
    clearTimeout(barErrTimer);
    barErrTimer = setTimeout(() => { if (box) box.textContent = ''; }, 6000);
  }
}

function clearError() {
  const box = errorBox();
  if (box) box.textContent = '';
}

// Wraps a click handler: one action at a time per handler, errors shown on screen.
// While it runs, the pressed button is disabled and marked busy, so a
// double-click never sends the command twice.
function act(fn) {
  let running = false;
  return async (ev) => {
    if (ev && ev.type === 'submit') ev.preventDefault();
    if (running) return;
    const btn = ev && ev.type === 'submit' ? ev.submitter : ev && ev.currentTarget instanceof HTMLButtonElement ? ev.currentTarget : null;
    const wasDisabled = btn ? btn.disabled : false;
    const hadFocus = btn && document.activeElement === btn;
    running = true;
    busy++;
    clearError();
    if (btn) { btn.disabled = true; btn.setAttribute('aria-busy', 'true'); document.body.classList.add('working'); }
    try {
      await fn(ev);
    } catch (e) {
      showError(e);
    } finally {
      running = false;
      busy--;
      if (btn) {
        btn.removeAttribute('aria-busy');
        btn.disabled = wasDisabled;
        if (!busy) document.body.classList.remove('working');
        if (current === 'bar') renderBar();
        if (hadFocus && btn.isConnected && !btn.disabled && btn.offsetParent && document.activeElement === document.body) btn.focus();
      }
    }
  };
}

window.addEventListener('unhandledrejection', (ev) => {
  ev.preventDefault();
  showError(ev.reason);
});

let toastTimer = 0;
// A toast never outlives its step (spec G1): it hides after 2.5 s, on a new
// toast, on a step change and on a screen change. `action` adds one button.
// One toast component (spec G1, G3, H3): text, an optional thumbnail and up
// to two buttons. `actions` is one { label, fn, aria } or a list of them.
function toast(text, ms = 2500, actions = null, thumbId = null) {
  const t = $('toast');
  const list = actions ? (Array.isArray(actions) ? actions : [actions]) : [];
  t.replaceChildren();
  if (thumbId) {
    const img = el('img', 'toast-thumb');
    img.alt = '';
    img.width = 40;
    img.height = 26;
    const src = cachedThumb(thumbId);
    if (src) img.src = src;
    else thumb(thumbId).then((u) => { if (u) img.src = u; }, () => img.remove());
    t.append(img);
  }
  t.append(el('span', 'toast-text', text));
  for (const a of list) {
    t.append(button(a.label, 'toast-btn', async () => { hideToast(); await a.fn(); }, a.aria));
  }
  t.classList.toggle('has-action', list.length > 0 || !!thumbId);
  t.classList.toggle('warn', list.some((a) => a.warn));
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(hideToast, ms);
}

function hideToast() {
  clearTimeout(toastTimer);
  const t = $('toast');
  t.hidden = true;
  t.replaceChildren();
}

// Notices (restored run, hotkey in use) are shown once per run, for longer.
let lastNotice = null;
function showNotice() {
  const n = run?.notice ?? null;
  if (n && n !== lastNotice) toast(n, 6000);
  lastNotice = n;
}

const mode = (m) => invoke('window_mode', { mode: m });

// ---------- startup ----------

async function start() {
  const state = invoke('app_state');
  state.catch(() => {}); // handled below, after the theme
  await loadTheme();
  try {
    app = await state;
  } catch (e) {
    show('home');
    showError(e);
    return;
  }
  if (app.firstLaunch || app.requiredFailing) {
    openPrecheck();
  } else {
    renderHome();
    show('home');
    homeExtras(currentSettings());
  }
}

$('continue').addEventListener('click', act(async () => {
  await invoke('precheck_passed');
  if (run && run.state === 'active') await backToRun();
  else await goHomeScreen();
}));

// The pre-check opened from the bar keeps the run in memory.
async function backToRun() {
  await mode('bar');
  showBar();
}
$('pc-back-run').addEventListener('click', act(backToRun));
$('open-precheck').addEventListener('click', act(async () => {
  $('bar-perm').hidden = true;
  await mode('full');
  openPrecheck();
}));

async function openPrecheck() {
  const { runPrecheck } = await precheck();
  $('pc-back-run').hidden = !(run && run.state === 'active');
  show('precheck');
  runPrecheck();
}

async function goHomeScreen() {
  app = await invoke('app_state');
  renderHome();
  show('home');
  homeExtras();
}

// ----- Home extras (spec J): Jira queue, token warning, hotkeys -----

let queue = new Map(); // runId → { state, reason, issueKey }

// `fresh`: settings already fetched for this screen (start-up), else fetched again.
async function homeExtras(fresh) {
  const s = fresh ?? await fetchSettings();
  if (current !== 'home') return;
  const warn = s?.useJira ? s.jiraTokenWarning : null;
  $('home-jira-warning').hidden = !warn;
  $('home-jira-warning-text').textContent = warn ?? '';
  const n = s?.hotkeyFailures ?? 0;
  $('home-hotkey-banner').hidden = !n;
  $('home-hotkey-text').textContent = n ? `${n === 1 ? '1 hotkey' : `${n} hotkeys`} could not be set. Another app may use ${n === 1 ? 'it' : 'them'}.` : '';
  maybeStartKeyCheck(s);
  if ((app?.recentRuns ?? []).some((r) => r.jira?.state === 'queued')) {
    try {
      const list = (await invoke('jira_queue')) ?? [];
      queue = new Map(list.map((q) => [q.runId, q]));
    } catch { queue = new Map(); }
    if (current === 'home') renderHome();
  }
}

$('home-jira-settings').addEventListener('click', () => openSettings('jira'));
$('home-hotkey-settings').addEventListener('click', () => openSettings('capture'));
wireKeyCheck((e) => showError(e));

const QUEUE_CHIP = {
  queued: { label: 'Not uploaded', cls: 'warn' },
  needsCheck: { label: 'Not uploaded · check again', cls: 'warn' },
  needsAction: { label: 'Not uploaded · needs action', cls: 'bad' },
  reconnect: { label: 'Not uploaded · reconnect', cls: 'bad' },
};

// The "Not uploaded" chip and its actions on a Recent runs row (J2, J-R1 item 7, J-R2 item 4).
function jiraBits(r, name, body) {
  const j = r.jira;
  if (!j || j.state === 'none' || !j.state) return;
  if (j.state === 'uploaded') {
    body.append(el('div', 'hint', `Uploaded to ${j.issueKey}`));
    return;
  }
  if (j.state !== 'queued') return;
  const q = queue.get(r.runId) ?? {};
  const st = q.state ?? 'queued';
  const info = QUEUE_CHIP[st] ?? QUEUE_CHIP.queued;
  const line = el('div', 'jira-line');
  line.append(el('span', `chip ${info.cls}`, info.label));
  if (q.reason) line.append(el('span', 'hint', q.reason));
  body.append(line);
  const key = q.issueKey || j.issueKey;
  const again = () => goHomeScreen().catch(showError);
  const retry = (issueKey, opener) => startUpload({ runId: r.runId, issueKey, retry: true, opener, onDone: again });
  const acts = el('div', 'actions jira-acts');
  if (st === 'reconnect') {
    acts.append(button('Reconnect', 'btn small', () => openSettings('jira'), `Reconnect to Jira for ${name}`));
  } else {
    const b = button('Retry now', 'btn small', () => retry(undefined, b), `Retry now: upload ${name}`);
    acts.append(b);
  }
  if (st === 'needsAction') {
    const c = button('Change issue key', 'btn small', async () => {
      const k = await askIssueKey(key);
      if (k) retry(k, c); else c.focus();
    });
    acts.append(c);
  }
  acts.append(button('Remove', 'btn small quiet', act(async () => {
    await invoke('jira_queue_remove', { runId: r.runId });
    queue.delete(r.runId);
    await goHomeScreen();
  }), `Remove ${name} from the upload queue`));
  body.append(acts);
}

// ---------- home ----------

function renderHome() {
  const list = $('recent');
  const runs = app?.recentRuns ?? [];
  $('home-title').textContent = runs.length ? 'Ready to capture' : 'Welcome';
  if (!runs.length) {
    list.replaceChildren(el('li', 'item empty', 'No runs yet. Runs appear here with their result once you start one.'));
    return;
  }
  list.replaceChildren(...runs.map((r) => {
    const li = el('li', 'item');
    const body = el('div', 'grow');
    body.append(el('div', 'title', r.title || r.caseId || 'Quick run'));
    const meta = [r.caseId, r.startedAt, r.state === 'active' ? 'In progress' : r.state === 'exported' ? 'Exported' : 'Ended']
      .filter(Boolean).join(' · ');
    body.append(el('div', 'hint', meta));
    li.append(body);
    if (r.overall) li.append(chip(OVERALL[r.overall] ?? OVERALL.incomplete));
    const name = r.title || r.caseId || 'run';
    jiraBits(r, name, body);
    if (r.state === 'active') {
      li.append(button('Resume', 'btn small primary', act(() => resume(r.runId, false)), `Resume ${name}`));
    } else {
      li.append(button('Review', 'btn small', act(() => resume(r.runId, true)), `Review ${name}`));
    }
    const isOpen = !!run && run.runId === r.runId;
    const del = trashButton('del-run', `Delete run ${name}`, isOpen, isOpen ? 'Finish or close this run first' : 'Delete run',
      () => openDeleteRun(r, del));
    li.append(del);
    return li;
  }));
}

// ----- delete a run (spec F3): in-app confirm, never a native dialog -----

let delRun = null; // { r, btn }

function openDeleteRun(r, btn) {
  delRun = { r, btn };
  const name = r.title || r.caseId || 'Quick run';
  const counts = [];
  const steps = r.steps ?? r.stepCount;
  const imgs = r.images ?? r.imageCount ?? r.screenshots;
  const reps = r.reports ?? r.reportCount;
  if (steps != null) counts.push(plural(steps, 'step'));
  if (imgs != null) counts.push(plural(imgs, 'screenshot'));
  if (reps != null) counts.push(plural(reps, 'report'));
  const head = [name, r.startedAt, counts.join(', ')].filter(Boolean).join(' · ');
  $('del-run-body').textContent = `${head}. It moves to the Trash (Recycle Bin on Windows), where you can restore it.`;
  $('del-run-error').textContent = '';
  $('del-run-ok').disabled = false;
  $('del-run-modal').hidden = false;
  $('del-run-cancel').focus();
}

function closeDeleteRun() {
  const btn = delRun?.btn;
  delRun = null;
  $('del-run-modal').hidden = true;
  if (btn && btn.isConnected) btn.focus();
  else $('home-title').focus();
}

$('del-run-cancel').addEventListener('click', closeDeleteRun);
$('del-run-modal').addEventListener('pointerdown', (ev) => { if (ev.target === $('del-run-modal')) closeDeleteRun(); });
modalKeys($('del-run-modal'), closeDeleteRun);
$('del-run-ok').addEventListener('click', async () => {
  if (!delRun) return;
  const { r } = delRun;
  $('del-run-ok').disabled = true;
  try {
    const list = await invoke('run_delete', { runId: r.runId });
    if (app) app.recentRuns = Array.isArray(list) ? list : (app.recentRuns ?? []).filter((x) => x.runId !== r.runId);
    delRun = null;
    $('del-run-modal').hidden = true;
    renderHome();
    $('home-title').focus();
    toast('Run moved to Trash', 3000);
  } catch (e) {
    $('del-run-error').textContent = String(e);
    $('del-run-ok').disabled = false;
  }
});

async function resume(runId, toReview) {
  run = await invoke('run_resume', { runId });
  if (!toReview && run.state === 'active') showBar();
  else showReview();
}

$('open-cases').addEventListener('click', act(async () => {
  const view = await invoke('import_open');
  if (!view) return;
  imported = view;
  openSetup();
  // A testmate.yml next to the file asks to be trusted once (spec J5).
  fetchSettings().then(checkProjectTrust);
}));

$('quick-run').addEventListener('click', () => {
  imported = null;
  openSetup();
});

$('run-precheck').addEventListener('click', openPrecheck);
$('open-settings').addEventListener('click', () => openSettings());

// Settings returns to the bar when a run is active, else to Home.
initSettings({
  show,
  showError,
  toast,
  openPrecheck,
  back: async () => {
    if (run && run.state === 'active') await backToRun().catch(showError);
    else { renderHome(); show('home'); }
  },
});

$('samples').addEventListener('click', act(async () => {
  const r = await invoke('samples_open');
  $('home-msg').textContent = /^(\/|~|[A-Za-z]:\\)/.test(r) ? `Sample files are in ${r}` : r;
}));

// ---------- setup ----------

function openSetup() {
  picked = null;
  const quick = !imported;
  $('setup-title').textContent = quick ? 'Quick run' : 'Run setup';
  $('setup-sub').textContent = quick
    ? 'No file needed. Each Capture adds a step; you can name the steps as you go.'
    : `${imported.fileName} · ${plural(imported.cases.length, 'case')}`;
  $('case-box').hidden = quick;
  $('title-wrap').hidden = !quick;
  $('setup-split').classList.toggle('one', quick);

  const bad = imported?.badRows ?? [];
  $('bad-rows').hidden = !bad.length;
  $('bad-list').replaceChildren(...bad.map((b) => el('li', null, `Row ${b.row}: ${b.reason}`)));

  if (!quick) {
    $('case-list').replaceChildren(...imported.cases.map((c, i) => {
      const lab = el('label', 'item pick');
      const r = el('input');
      r.type = 'radio';
      r.name = 'case';
      r.value = c.caseId;
      r.id = `case-${i}`;
      r.addEventListener('change', () => { picked = c.caseId; updateStart(); });
      lab.append(r, el('b', 'cid', c.caseId), el('span', 'grow', c.title), el('span', 'hint', plural(c.steps, 'step')));
      return lab;
    }));
    if (!imported.cases.length) $('case-list').replaceChildren(el('p', 'hint pad', 'No test cases were found in this file.'));
  }

  if (!$('f-tester').value) $('f-tester').value = app?.tester ?? '';
  updateStart();
  show('setup');
}

function updateStart() {
  const quick = !imported;
  $('start-run').disabled = !(quick || picked);
  $('start-run').textContent = quick ? 'Start quick run' : 'Start run';
}

$('setup-form').addEventListener('submit', act(async () => {
  if (imported && !picked) return;
  const req = {
    caseId: imported ? picked : null,
    tester: $('f-tester').value.trim(),
    env: {
      baseUrl: $('f-url').value.trim(),
      build: $('f-build').value.trim(),
      browser: $('f-browser').value.trim(),
      testAccount: $('f-account').value.trim(),
    },
    jiraKey: $('f-jira').value.trim(),
  };
  const title = $('f-title').value.trim();
  if (!imported && title) req.title = title;
  run = await invoke('run_start', req);
  showBar();
}));

const backHome = () => { renderHome(); show('home'); };
$('setup-back').addEventListener('click', backHome);
$('setup-cancel').addEventListener('click', backHome);

// ---------- capture bar ----------

function currentStep() {
  return run && run.cursor < run.steps.length ? run.steps[run.cursor] : null;
}

function showBar() {
  setBarRow('main');
  renderBar();
  show('bar');
  showNotice();
}

// Row 2 shows one of: the buttons, the ⋯ menu, the Stop confirm, the Add step form.
function setBarRow(which) {
  $('bar-main').hidden = which !== 'main';
  $('bar-menu').hidden = which !== 'menu';
  $('bar-stop').hidden = which !== 'stop';
  $('bar-add').hidden = which !== 'add';
  $('btn-more').setAttribute('aria-expanded', String(which === 'menu'));
}

const barRow = () => ['main', 'menu', 'stop', 'add'].find((r) => !$(`bar-${r}`).hidden) ?? 'main';

let barStepId = null;
function renderBar() {
  if (!run) return;
  const s = currentStep();
  const sid = s ? s.id : `new-${run.cursor}`;
  if (barStepId !== null && sid !== barStepId) hideToast();
  barStepId = sid;
  const total = run.steps.length;
  const n = run.cursor + 1;
  $('bar-title').textContent = run.quick ? `Step ${n}` : `Step ${n}/${total}`;
  const done = run.steps.filter((x) => x.status !== 'notRun').length;
  $('bar-prog').style.width = `${total ? Math.round((done / total) * 100) : 0}%`;

  // Step text: read-only in a planned run, an inline field in a Quick run.
  // A planned step with no text (added after reopening) also gets the field.
  const input = $('step-text-input');
  const editable = run.quick || (!!s && !s.text);
  $('bar-step').hidden = editable;
  input.hidden = !editable;
  if (editable) {
    input.disabled = !s;
    input.placeholder = !s ? `Press Capture or ＋ Step to add step ${n}`
      : run.quick ? 'What are you checking? (optional)' : 'Name this step';
    if (document.activeElement !== input || input.dataset.stepId !== (s?.id ?? '')) {
      input.value = s ? s.text : '';
      input.dataset.stepId = s?.id ?? '';
      input.dataset.saved = input.value;
    }
  } else {
    const text = s ? s.text : '';
    $('bar-step').textContent = text;
    $('bar-step').title = s && s.expected ? `${text}\nExpected: ${s.expected}` : text;
  }
  $('bar-exp').textContent = s && s.expected ? `Expected: ${s.expected}` : '';
  $('bar-exp').title = s?.expected ?? '';

  const info = s ? STATUS[s.status] ?? STATUS.notRun : null;
  const c = $('bar-chip');
  c.hidden = !info;
  if (info) { c.className = `chip ${info.cls}`; c.textContent = info.label; }

  const imgs = s ? s.images.length : 0;
  $('bar-imgs').textContent = `▣ ${imgs}`;
  $('bar-imgs').title = plural(imgs, 'image') + ' for this step';
  $('bar-imgs').setAttribute('aria-label', plural(imgs, 'image') + ' for this step');

  for (const id of ['btn-pass', 'btn-fail', 'btn-blocked', 'btn-skip']) $(id).disabled = !s;
  $('btn-prev').disabled = run.cursor <= 0;
  $('btn-next').disabled = run.quick ? run.cursor >= total : run.cursor >= total - 1;
  $('btn-add-step').hidden = !run.quick;
  $('bar').classList.toggle('quick', run.quick);
  $('m-add').hidden = run.quick;
  $('btn-finish').disabled = !run.canFinish;
  $('btn-finish').title = run.canFinish ? 'Finish the run and review it' : 'Capture at least one screenshot to finish';
  $('m-retry').disabled = !s;
  $('m-stop').disabled = run.state !== 'active';
}

// Quick run step text: Enter or leaving the field saves; Esc puts back the old text.
async function saveStepText() {
  const input = $('step-text-input');
  const stepId = input.dataset.stepId;
  const text = input.value.trim();
  if (!run || input.hidden || !stepId || text === input.dataset.saved) return;
  input.dataset.saved = text;
  try {
    run = await invoke('step_edit', { stepId, text });
    renderBar();
  } catch (e) {
    showError(e);
  }
}
$('step-text-input').addEventListener('keydown', (ev) => {
  const input = ev.currentTarget;
  if (ev.key === 'Enter') { ev.preventDefault(); saveStepText().then(() => $('btn-capture').focus()); }
  else if (ev.key === 'Escape') { ev.preventDefault(); input.value = input.dataset.saved; input.blur(); }
});
$('step-text-input').addEventListener('blur', saveStepText);

$('btn-add-step').addEventListener('click', act(async () => {
  await saveStepText();
  run = await invoke('run_add_step', { text: '' });
  renderBar();
  $('step-text-input').focus();
}));

$('btn-capture').addEventListener('click', act(() => barCapture()));

// "Capture region once" (spec H2): the backend shows the region overlay
// (region.html) for this capture only; the default stays in Settings.
$('m-region').addEventListener('click', act(async () => {
  setBarRow('main');
  await barCapture({ mode: 'region' });
}));

async function barCapture(args) {
  $('bar-perm').hidden = true;
  let r;
  try {
    r = await invoke('run_capture', args);
  } catch (e) {
    // Screen Recording turned off or stale: offer the pre-check right here.
    if (/screen recording/i.test(String(e))) {
      $('bar-perm-text').textContent = String(e);
      $('bar-perm').hidden = false;
      $('open-precheck').focus();
      return;
    }
    throw e;
  }
  if (!r) return; // region cancelled with Esc
  run = r.run;
  renderBar();
  captureToast(r);
  if (r.warning) showError(r.warning);
  showNotice();
}

// The capture toast (spec G3, H3): "Saved Fig 2.1" with a thumbnail and Undo
// for 5 s; a duplicate or an almost-black image gets a warning instead.
function findImage(id) {
  for (const st of run?.steps ?? []) {
    const im = st.images.find((x) => x.evidenceId === id);
    if (im) return im;
  }
  return null;
}

async function removeImage(img, verb = 'Removed') {
  try {
    run = await invoke('evidence_remove', { evidenceId: img.evidenceId });
    if (current === 'bar') renderBar();
    if (current === 'panel') renderPanelNudge();
    toast(`${verb} ${img.fig}`);
  } catch (e) { showError(e); }
}

function captureToast(r) {
  const step = currentStep();
  const img = (r.evidenceId && findImage(r.evidenceId)) || step?.images[step.images.length - 1] || null;
  if (!img) { if (r.toast) toast(r.toast); return; }
  const remove = { label: 'Remove', warn: true, aria: `Remove ${img.fig}`, fn: () => removeImage(img) };
  if (r.mostlyBlack) {
    toast('This screenshot is almost all black. Protected video (Netflix, Prime Video) and some apps block screenshots.', 10000,
      [remove, { label: 'Keep', aria: `Keep ${img.fig}`, fn: () => {} }], img.evidenceId);
  } else if (r.duplicateOf) {
    toast('Same as the previous screenshot', 6000, { ...remove, aria: `Remove ${img.fig}, the duplicate screenshot` }, img.evidenceId);
  } else {
    toast(r.toast || `Saved ${img.fig}`, 5000, { label: 'Undo', aria: `Undo: remove ${img.fig}`, fn: () => removeImage(img, 'Undone:') }, img.evidenceId);
  }
}

$('btn-pass').addEventListener('click', act(async () => {
  const s = currentStep();
  if (!s) return;
  run = await invoke('run_set_status', { stepId: s.id, status: 'pass' });
  await advance();
  renderBar();
}));

// Pass and Skip move to the next step; Fail and Blocked stay so the tester
// can retry the step or stop the run (docs/dev/ipc-contract.md).
async function advance() {
  if (run && run.state === 'active' && run.cursor < run.steps.length - 1) {
    run = await invoke('run_go', { index: run.cursor + 1 });
  }
}

$('btn-fail').addEventListener('click', act(() => openPanel('fail')));
$('btn-blocked').addEventListener('click', act(() => openPanel('blocked')));
$('btn-skip').addEventListener('click', act(() => openPanel('skipped')));

$('btn-prev').addEventListener('click', act(async () => {
  run = await invoke('run_go', { index: run.cursor - 1 });
  renderBar();
}));
$('btn-next').addEventListener('click', act(async () => {
  run = await invoke('run_go', { index: run.cursor + 1 });
  renderBar();
}));

// ---------- ⋯ menu: Retry, Add step (planned), Review so far | Stop ----------

function menuItems() {
  return [...$('bar-menu').querySelectorAll('[role=menuitem]')].filter((b) => !b.hidden && !b.disabled);
}

function closeMenu(focusMore = true) {
  setBarRow('main');
  if (focusMore) $('btn-more').focus();
}

$('btn-more').addEventListener('click', () => {
  setBarRow('menu');
  menuItems()[0]?.focus();
});

$('bar-menu').addEventListener('keydown', (ev) => {
  const items = menuItems();
  const i = items.indexOf(document.activeElement);
  const go = (k) => { ev.preventDefault(); items[(k + items.length) % items.length]?.focus(); };
  if (ev.key === 'ArrowRight' || ev.key === 'ArrowDown') go(i + 1);
  else if (ev.key === 'ArrowLeft' || ev.key === 'ArrowUp') go(i - 1);
  else if (ev.key === 'Home') go(0);
  else if (ev.key === 'End') go(items.length - 1);
  else if (ev.key === 'Tab') closeMenu(false);
});

// A click outside the open menu (or the Stop confirm) closes it.
document.addEventListener('pointerdown', (ev) => {
  if (current !== 'bar') return;
  const row = barRow();
  if ((row === 'menu' || row === 'stop') && !$(`bar-${row}`).contains(ev.target) && !$('btn-more').contains(ev.target)) setBarRow('main');
});

$('m-retry').addEventListener('click', act(async () => {
  run = await invoke('run_retry');
  setBarRow('main');
  renderBar();
  toast('New attempt started');
}));

$('m-add').addEventListener('click', () => {
  $('add-text').value = '';
  setBarRow('add');
  $('add-text').focus();
});
$('add-cancel').addEventListener('click', () => closeMenu());
$('bar-add').addEventListener('submit', act(async () => {
  const text = $('add-text').value.trim();
  if (!text) { showError('Type the step text first.'); return; }
  run = await invoke('run_add_step', { text });
  setBarRow('main');
  renderBar();
  toast('Step added');
}));

$('m-review').addEventListener('click', act(async () => {
  setBarRow('main');
  await mode('full');
  showReview();
}));

$('m-stop').addEventListener('click', () => {
  setBarRow('stop');
  $('stop-no').focus();
});
$('stop-no').addEventListener('click', () => closeMenu());
$('stop-yes').addEventListener('click', act(async () => {
  run = await invoke('run_stop', { fromFailAt: null });
  setBarRow('main');
  await mode('full');
  showReview();
}));

$('btn-finish').addEventListener('click', act(async () => {
  await saveStepText();
  run = await invoke('run_finish');
  showReview();
}));

document.addEventListener('keydown', (ev) => {
  if (ev.key !== 'Escape' || ev.defaultPrevented) return;
  if (current === 'bar' && barRow() !== 'main') closeMenu();
  else if (current === 'panel') $('panel-cancel').click();
});

// ---------- hotkeys from Rust (spec J4) ----------
// The `hotkey` event { action } acts exactly like the bar's buttons. Capture,
// region and show/hide bar are handled in Rust.

const HOTKEY_BTN = { pass: 'btn-pass', fail: 'btn-fail', blocked: 'btn-blocked', skip: 'btn-skip', next: 'btn-next', previous: 'btn-prev' };
let resultMode = false;

const barReady = () => current === 'bar' && run && run.state === 'active';

function undoLast() {
  const b = [...$('toast').querySelectorAll('.toast-btn')].find((x) => /^Undo/.test(x.textContent));
  if (b && !$('toast').hidden) b.click();
  else toast('Nothing to undo');
}

function focusBar() {
  const b = ['btn-capture', 'btn-pass'].map($).find((x) => x && !x.disabled && !x.hidden);
  b?.focus();
}

function enterResultMode() {
  resultMode = true;
  $('bar-keys').hidden = false;
  $('bar').classList.add('result-mode');
  ($('btn-pass').disabled ? $('btn-capture') : $('btn-pass')).focus();
}

function exitResultMode(blur) {
  if (!resultMode) return;
  resultMode = false;
  $('bar-keys').hidden = true;
  $('bar').classList.remove('result-mode');
  // Focus goes back to the app under test (best effort in Rust).
  if (blur) {
    if ($('bar').contains(document.activeElement)) document.activeElement.blur();
    invoke('bar_release_focus').catch(() => {});
  }
}

function hotkeyAction(action) {
  if (!barReady()) return;
  if (barRow() !== 'main') closeMenu(false);
  if (HOTKEY_BTN[action]) $(HOTKEY_BTN[action]).click();
  else if (action === 'undo') undoLast();
  else if (action === 'focusBar') focusBar();
  else if (action === 'resultMenu') enterResultMode();
}
listen('hotkey', (p) => hotkeyAction(p?.action));

// Result menu: single keys while the bar has focus.
const RESULT_KEYS = { p: 'pass', f: 'fail', b: 'blocked', k: 'skip', n: 'next', arrowright: 'next', arrowleft: 'previous', u: 'undo' };
document.addEventListener('keydown', (ev) => {
  if (!resultMode) return;
  if (current !== 'bar') { exitResultMode(false); return; }
  if (ev.ctrlKey || ev.metaKey || ev.altKey) return;
  if (ev.target instanceof HTMLInputElement || ev.target instanceof HTMLTextAreaElement) return;
  if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); exitResultMode(true); return; }
  const action = RESULT_KEYS[ev.key.toLowerCase()];
  if (!action) return;
  ev.preventDefault();
  ev.stopPropagation();
  if (action === 'fail' || action === 'blocked' || action === 'skip') exitResultMode(false);
  hotkeyAction(action);
}, true);

async function refresh() {
  if (current !== 'bar' || busy || document.hidden || barRow() !== 'main' || document.activeElement === $('step-text-input')) return;
  busy++;
  try {
    const v = await invoke('run_view');
    if (current !== 'bar') return;
    if (!v) {
      // The run was closed elsewhere: back to Home.
      run = null;
      await mode('full').catch(() => {});
      await goHomeScreen();
      return;
    }
    run = v;
    if (run.state !== 'active') {
      await mode('full').catch(() => {});
      showReview();
      return;
    }
    renderBar();
    showNotice();
  } catch (e) {
    showError(e);
  } finally {
    busy--;
  }
}
setInterval(refresh, 1000);
window.addEventListener('focus', refresh);

// ---------- Fail / Blocked / Skip panel ----------

async function openPanel(kind) {
  const s = currentStep();
  if (!s) return;
  const { resetApiTab } = await apiCalls();
  await mode('panel');
  panelKind = kind;
  const label = kind === 'fail' ? 'Fail' : kind === 'blocked' ? 'Blocked' : 'Skip';
  $('panel-title').textContent = `Step ${s.number} · ${label}`;
  $('panel-step').textContent = s.text;
  $('panel-step').title = s.expected ? `Expected: ${s.expected}` : '';
  $('cat-wrap').hidden = kind !== 'blocked';
  $('panel-stop').hidden = kind !== 'fail';
  $('panel-label-text').textContent = kind === 'skipped' ? 'Reason for skipping' : 'Actual result (required)';
  $('panel-text').placeholder = kind === 'skipped' ? 'Why is this step skipped?' : 'What happened instead?';
  $('panel-text').value = kind === 'skipped' ? s.reason || '' : s.actual || '';
  $('panel-cat').value = '';
  $('panel-save').textContent = kind === 'fail' ? 'Save as Fail' : kind === 'blocked' ? 'Save as Blocked' : 'Save as Skipped';
  renderPanelNudge();
  show('panel');
  resetApiTab(kind).catch(showError);
}

// Fail and Blocked with no image yet: a nudge, not a block (spec G2).
function renderPanelNudge() {
  const s = currentStep();
  $('panel-noimg').hidden = !(s && panelKind !== 'skipped' && s.images.length === 0);
}

$('panel-capture').addEventListener('click', act(async () => {
  // The backend hides the window while it captures; the panel stays open.
  const r = await invoke('run_capture');
  run = r.run;
  renderPanelNudge();
  captureToast(r);
  if (r.warning) showError(r.warning);
}));

function panelArgs() {
  const s = currentStep();
  const text = $('panel-text').value.trim();
  const args = { stepId: s.id, status: panelKind };
  if (panelKind === 'skipped') args.reason = text;
  else args.actual = text;
  if (panelKind === 'blocked' && $('panel-cat').value) args.category = $('panel-cat').value;
  return { s, args };
}

$('panel-form').addEventListener('submit', act(async () => {
  const { args } = panelArgs();
  run = await invoke('run_set_status', args);
  if (args.status === 'skipped') await advance();
  await mode('bar');
  showBar();
}));

$('panel-cancel').addEventListener('click', act(async () => {
  await mode('bar');
  showBar();
}));

$('panel-stop').addEventListener('click', act(async () => {
  const { s, args } = panelArgs();
  run = await invoke('run_set_status', args);
  run = await invoke('run_stop', { fromFailAt: s.number });
  await mode('full');
  showReview();
}));

// ---------- review ----------

// Review thumbnails load when they scroll near the view (one observer for the screen).
const thumbObserver = 'IntersectionObserver' in window
  ? new IntersectionObserver((entries) => {
    for (const e of entries) if (e.isIntersecting) { thumbObserver.unobserve(e.target); loadThumb(e.target); }
  }, { rootMargin: '200px' })
  : null;

function showReview() {
  editing = null;
  deleting = null;
  addingAfter = null;
  renderReview();
  show('review');
  fetchSettings().then(() => { if (current === 'review') renderReviewJira(); });
}

// Upload to Jira (spec J2): shown when Use Jira is on. A run not exported, or
// changed since, reads "Export and upload" (J-R1 item 10).
// An expired token turns upload off (J1).
function tokenExpired(s) {
  const d = s?.jiraTokenExpiry;
  if (!d || !/^\d{4}-\d{2}-\d{2}$/.test(d)) return false;
  const now = new Date();
  const today = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
  return d < today;
}

function renderDoneJira(s) {
  const expired = tokenExpired(s);
  $('done-jira').hidden = !s?.useJira;
  $('done-jira').disabled = expired;
  $('done-jira-off').hidden = !s?.useJira || !expired;
}

const needsExport = () => run && (run.exportedVersion == null || !!run.changedSinceExport);
function renderReviewJira() {
  const on = !!currentSettings()?.useJira && !!run;
  $('review-jira').hidden = !on;
  $('review-jira').disabled = tokenExpired(currentSettings());
  $('review-jira-off').hidden = !on || !$('review-jira').disabled;
  $('review-jira').textContent = needsExport() ? 'Export and upload' : 'Upload to Jira';
}

$('review-jira').addEventListener('click', () => {
  if (!run) return;
  startUpload({
    runId: run.runId, issueKey: run.jiraKey, exportFirst: needsExport(), opener: $('review-jira'),
    onDone: async () => {
      const v = await invoke('run_view').catch(() => null);
      if (v && v.runId === run.runId) run = v;
      if (current === 'review') renderReview();
    },
  });
});
$('done-jira').addEventListener('click', () => {
  if (!run) return;
  startUpload({
    runId: run.runId, issueKey: run.jiraKey, opener: $('done-jira'),
    onDone: (res) => { if (res?.status === 'uploaded') $('done-sub').textContent = `Saved on this computer and uploaded to ${res.issueKey}.`; },
  });
});

// editing: { stepId, kind: 'name' } or { stepId, kind: 'status', status }
let editing = null;

function renderReview(focusSel) {
  const o = OVERALL[run.overall] ?? OVERALL.incomplete;
  $('review-title').textContent = run.quick ? 'Review quick run' : 'Review steps';
  const imgs = run.steps.reduce((a, s) => a + s.images.length, 0);
  $('review-sub').textContent = [run.caseId, run.title, plural(run.steps.length, 'step'), plural(imgs, 'image')]
    .filter(Boolean).join(' · ');
  const b = $('review-banner');
  b.className = `banner ${o.cls}`;
  b.textContent = `Overall result: ${o.label}`;
  $('review-notice').hidden = !run.notice;
  $('review-notice').textContent = run.notice ?? '';
  const exported = run.exportedVersion != null;
  $('review-exported').hidden = !(exported && run.changedSinceExport);
  $('review-exported').textContent = exported
    ? `You changed this run after exporting. Export again to make version ${run.exportedVersion + 1}.`
    : '';
  $('export').textContent = exported ? 'Export again' : 'Export report';
  renderReviewJira();
  // "Continue testing" covers both an active run and reopening an ended one,
  // so the old "Back to run" button stays hidden.
  $('review-back').hidden = true;
  $('review-continue').title = run.state === 'active' ? 'Back to the capture bar' : 'Reopen this run and keep capturing';
  const reopened = run.reopenedAt ?? [];
  $('review-reopened').hidden = !reopened.length;
  $('review-reopened').textContent = reopened.map((t) => `Reopened at ${t}.`).join(' ');
  $('export-confirm').hidden = true;
  $('export-evidence').hidden = true;

  thumbObserver?.disconnect();

  const list = $('review-steps');
  if (!run.steps.length) {
    list.replaceChildren(el('li', 'card pad hint', 'No steps captured.'));
    return;
  }
  list.replaceChildren(...run.steps.flatMap((st) => [stepCard(st), addSlot(st)]));
  if (focusSel) list.querySelector(focusSel)?.focus();
}

function shortUrl(url) {
  try { const u = new URL(url); return u.pathname + (u.search ? '?…' : ''); } catch { return url; }
}

const cardSel = (s, cls) => `[data-step="${CSS.escape(s.id)}"] ${cls}`;

function stepCard(s) {
  const li = el('li', 'card pad stepcard');
  li.dataset.step = s.id;
  const head = el('div', 'stephead');
  const isEditingName = editing && editing.stepId === s.id && editing.kind === 'name';

  if (isEditingName) {
    head.append(nameForm(s));
  } else {
    const h = el('h2', 'steptext');
    h.append(el('span', 'num', `${s.number}.`), document.createTextNode(' '), el('span', null, s.text));
    const pen = button('✎', 'icon edit-text', () => { editing = { stepId: s.id, kind: 'name' }; renderReview(cardSel(s, '.name-input')); },
      `Edit step ${s.number} name`);
    pen.title = 'Edit name';
    const only = run.steps.length <= 1;
    const del = trashButton('del-step', `Delete step ${s.number}`, only, only ? 'A run needs at least one step' : 'Delete step',
      () => { deleting = s.id; editing = null; renderReview(cardSel(s, '.del-confirm .btn:not(.danger-fill)')); });
    head.append(h, pen, del);
  }
  head.append(statusMenu(s));
  li.append(head);
  if (deleting === s.id) li.append(deleteConfirm(s));

  if (s.editedInReview) li.append(el('span', 'tag', 'Edited in review'));

  const isEditingStatus = editing && editing.stepId === s.id && editing.kind === 'status';
  if (isEditingStatus) {
    li.append(statusForm(s, editing.status));
  } else {
    if (s.expected) li.append(el('p', 'line', `Expected: ${s.expected}`));
    if (s.actual) li.append(el('p', 'line', `Actual: ${s.actual}`));
    if (s.status === 'blocked' && s.blockedCategory) li.append(el('p', 'line', `Reason: ${CATEGORY[s.blockedCategory] ?? s.blockedCategory}`));
    if (s.reason) li.append(el('p', 'line', `Reason: ${s.reason}`));
  }
  if (s.attempts > 1) li.append(el('p', 'hint', `Attempts: ${s.attempts}`));
  const api = s.apiCalls ?? [];
  if (api.length || s.consoleFile) {
    const ul = el('ul', 'fchips');
    ul.setAttribute('aria-label', `Attached to step ${s.number}`);
    for (const c of api) {
      const f = el('li', `fchip${c.status === 0 || c.status >= 400 ? ' bad' : ''}`, `⇅ ${c.method} ${shortUrl(c.url)} · ${c.status || 'network error'}`);
      f.title = [c.url, c.file].filter(Boolean).join('\n');
      ul.append(f);
    }
    if (s.consoleFile) ul.append(el('li', 'fchip', '›_ Console errors'));
    li.append(ul);
  }
  if (s.nameEdited) li.append(el('p', 'hint', 'Name edited in review.'));
  for (const c of s.changes ?? []) {
    li.append(el('p', 'hint', `Changed in review: ${STATUS[c.from]?.label ?? c.from} → ${STATUS[c.to]?.label ?? c.to}, ${c.at}.`));
  }

  const thumbs = el('ul', 'thumbs');
  if (!s.images.length) thumbs.append(el('li', 'hint', 'No images for this step.'));
  for (const img of s.images) {
    const t = el('li', 'thumb');
    const im = el('img');
    im.alt = img.caption;
    im.width = 160;
    im.height = 100;
    im.loading = 'lazy';
    im.dataset.evidence = img.evidenceId;
    const cap = el('span', 'hint', img.caption);
    const rm = button('Remove', 'btn small', act(async () => {
      run = await invoke('evidence_remove', { evidenceId: img.evidenceId });
      renderReview();
    }), `Remove ${img.fig}`);
    t.append(im, cap, rm);
    thumbs.append(t);
    const src = cachedThumb(img.evidenceId);
    if (src) im.src = src;
    else if (thumbObserver) thumbObserver.observe(im); else loadThumb(im);
  }
  li.append(thumbs);
  return li;
}

// ----- delete a step (spec F2): inline confirm, focus on Cancel -----

let deleting = null; // stepId with the confirm open

function deleteConfirm(s) {
  const box = el('div', 'del-confirm');
  box.setAttribute('role', 'group');
  const n = s.images.length;
  const q = el('p', 'q', `Delete step ${s.number}${n ? ` and its ${plural(n, 'screenshot')}` : ''} from this run?`);
  q.id = `delq-${s.id}`;
  box.setAttribute('aria-labelledby', q.id);
  const err = cardError();
  const no = button('Cancel', 'btn small', () => { deleting = null; renderReview(cardSel(s, '.del-step')); });
  const yes = button('Delete', 'btn small danger-fill', () => busyTry(yes, err, async () => {
    const idx = run.steps.findIndex((x) => x.id === s.id);
    run = await invoke('step_delete', { stepId: s.id });
    deleting = null;
    const next = run.steps[Math.min(idx, run.steps.length - 1)];
    renderReview(next ? cardSel(next, '.del-step') : null);
    toast(`Step ${s.number} deleted`);
  }));
  onEsc(box, () => no.click());
  const row = el('div', 'actions');
  row.append(yes, no);
  box.append(q, row, err);
  return box;
}

// ----- name edit -----

function nameForm(s) {
  const f = el('form', 'nameform grow');
  const input = el('input', 'name-input');
  input.value = s.text;
  input.dir = 'auto';
  input.setAttribute('aria-label', `Step ${s.number} name`);
  const err = cardError();
  const save = el('button', 'btn small primary', 'Save');
  save.type = 'submit';
  const cancel = button('Cancel', 'btn small', () => closeEdit(s, '.edit-text'));
  onEsc(input, () => closeEdit(s, '.edit-text'));
  input.addEventListener('input', () => { err.textContent = ''; });
  f.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const text = input.value.trim();
    if (!text) { err.textContent = 'The step name cannot be empty.'; input.focus(); return; }
    if (text === s.text) { closeEdit(s, '.edit-text'); return; }
    busyTry(save, err, async () => {
      run = await invoke('step_edit', { stepId: s.id, text });
      closeEdit(s, '.edit-text');
    });
  });
  const row = el('div', 'actions');
  row.append(input, save, cancel);
  f.append(row, err);
  return f;
}

function closeEdit(s, focusCls) {
  editing = null;
  renderReview(cardSel(s, focusCls));
}

// ----- status dropdown (button + listbox popover) -----

const STATUS_CHOICES = ['pass', 'fail', 'blocked', 'skipped', 'notRun'];
let openMenu = null; // { pop, btn }

function statusMenu(s) {
  const wrap = el('div', 'status-wrap');
  const info = STATUS[s.status] ?? STATUS.notRun;
  const btn = el('button', 'status-menu');
  btn.type = 'button';
  btn.setAttribute('aria-haspopup', 'listbox');
  btn.setAttribute('aria-expanded', 'false');
  btn.setAttribute('aria-label', `Step ${s.number} status: ${info.label}. Change status`);
  btn.append(chip(info), el('span', 'caret', '▾'));
  btn.addEventListener('click', () => (openMenu && openMenu.btn === btn ? closeStatusMenu(true) : openStatusMenu(s, btn, wrap)));
  btn.addEventListener('keydown', (ev) => {
    if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') { ev.preventDefault(); openStatusMenu(s, btn, wrap); }
  });
  wrap.append(btn);
  return wrap;
}

function openStatusMenu(s, btn, wrap) {
  closeStatusMenu(false);
  const pop = el('ul', 'listbox');
  pop.setAttribute('role', 'listbox');
  pop.setAttribute('aria-label', `Status for step ${s.number}`);
  pop.tabIndex = -1;
  for (const st of STATUS_CHOICES) {
    const info = STATUS[st];
    const o = el('li', 'option');
    o.setAttribute('role', 'option');
    o.id = `opt-${s.id}-${st}`;
    o.dataset.value = st;
    o.setAttribute('aria-selected', String(st === s.status));
    if (st === 'notRun') {
      o.setAttribute('aria-disabled', 'true');
      o.title = 'A step nobody tested cannot be un-tested';
    }
    o.append(el('span', 'tick', st === s.status ? '✓' : ''), chip(info));
    o.addEventListener('click', () => { if (st !== 'notRun') chooseStatus(s, st); });
    o.addEventListener('pointermove', () => setActive(pop, o));
    pop.append(o);
  }
  pop.addEventListener('keydown', (ev) => {
    const opts = [...pop.querySelectorAll('[role=option]:not([aria-disabled=true])')];
    const cur = opts.findIndex((o) => o.id === pop.getAttribute('aria-activedescendant'));
    const move = (k) => { ev.preventDefault(); setActive(pop, opts[(k + opts.length) % opts.length]); };
    if (ev.key === 'ArrowDown') move(cur + 1);
    else if (ev.key === 'ArrowUp') move(cur - 1);
    else if (ev.key === 'Home') move(0);
    else if (ev.key === 'End') move(opts.length - 1);
    else if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); if (opts[cur]) chooseStatus(s, opts[cur].dataset.value); }
    else if (ev.key === 'Escape') { ev.preventDefault(); closeStatusMenu(true); }
    else if (ev.key === 'Tab') closeStatusMenu(false);
  });
  wrap.append(pop);
  btn.setAttribute('aria-expanded', 'true');
  btn.setAttribute('aria-controls', pop.id = `lb-${s.id}`);
  openMenu = { pop, btn };
  const start = pop.querySelector(`[data-value="${s.status}"]:not([aria-disabled=true])`) || pop.querySelector('[role=option]');
  setActive(pop, start);
  pop.focus();
}

function setActive(pop, o) {
  if (!o) return;
  pop.querySelectorAll('.active').forEach((x) => x.classList.remove('active'));
  o.classList.add('active');
  pop.setAttribute('aria-activedescendant', o.id);
  o.scrollIntoView({ block: 'nearest' });
}

function closeStatusMenu(focusBtn) {
  if (!openMenu) return;
  const { pop, btn } = openMenu;
  openMenu = null;
  pop.remove();
  btn.setAttribute('aria-expanded', 'false');
  if (focusBtn) btn.focus();
}

document.addEventListener('pointerdown', (ev) => {
  if (openMenu && !openMenu.pop.contains(ev.target) && !openMenu.btn.contains(ev.target)) closeStatusMenu(false);
});
document.addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape' && current === 'review' && openMenu) closeStatusMenu(true);
});

async function chooseStatus(s, st) {
  closeStatusMenu(false);
  if (st === 'pass') {
    try {
      run = await invoke('review_set_status', { stepId: s.id, status: 'pass' });
      editing = null;
      renderReview(cardSel(s, '.status-menu'));
    } catch (e) {
      showError(e);
      document.querySelector(cardSel(s, '.status-menu'))?.focus();
    }
    return;
  }
  editing = { stepId: s.id, kind: 'status', status: st };
  renderReview(cardSel(s, '.edit-status select, .edit-status textarea'));
}

// ----- inline Fail / Blocked / Skipped form -----

function statusForm(s, st) {
  const f = el('form', 'edit-status stack');
  const label = st === 'fail' ? 'Fail' : st === 'blocked' ? 'Blocked' : 'Skipped';
  f.setAttribute('aria-label', `Mark step ${s.number} ${label}`);
  let sel = null;
  if (st === 'blocked') {
    const l = el('label', 'f', 'Why is this step blocked?');
    sel = el('select');
    const first = el('option', null, 'Choose a reason…');
    first.value = '';
    sel.append(first);
    for (const [v, t] of Object.entries(CATEGORY)) {
      const o = el('option', null, t);
      o.value = v;
      sel.append(o);
    }
    sel.value = st === s.status && s.blockedCategory ? s.blockedCategory : '';
    l.append(sel);
    f.append(l);
  }
  const l2 = el('label', 'f', st === 'skipped' ? 'Reason for skipping' : 'Actual result (required)');
  const ta = el('textarea');
  ta.rows = 3;
  ta.dir = 'auto';
  ta.placeholder = st === 'skipped' ? 'Why is this step skipped?' : 'What happened instead?';
  // Prefill only when correcting the same status; a new status starts empty so
  // e.g. a Blocked reason never carries over into a Skip reason.
  const same = st === s.status;
  ta.value = !same ? '' : st === 'skipped' ? s.reason || '' : s.actual || '';
  l2.append(ta);
  f.append(l2);
  const err = cardError();
  const save = el('button', 'btn small primary', `Save as ${label}`);
  save.type = 'submit';
  const cancel = button('Cancel', 'btn small', () => closeEdit(s, '.status-menu'));
  const row = el('div', 'actions end');
  row.append(cancel, save);
  f.append(err, row);
  onEsc(f, () => closeEdit(s, '.status-menu'));
  f.addEventListener('input', () => { err.textContent = ''; });
  f.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const text = ta.value.trim();
    const args = { stepId: s.id, status: st };
    if (st === 'skipped') args.reason = text; else args.actual = text;
    if (sel && sel.value) args.category = sel.value;
    busyTry(save, err, async () => {
      run = await invoke('review_set_status', args);
      closeEdit(s, '.status-menu');
    });
  });
  return f;
}

function loadThumb(im) {
  thumb(im.dataset.evidence).then((src) => { if (src) im.src = src; }, showError);
}

$('review-back').addEventListener('click', act(async () => {
  await mode('bar');
  showBar();
}));

// ---------- Continue testing / Add a step here (spec section E) ----------

// Make sure the run is active: an ended run is reopened (run_reopen also
// switches the window to the bar and may add an empty step in a Quick run).
async function ensureActive() {
  if (run.state === 'active') return false;
  run = await invoke('run_reopen');
  return true;
}

async function toBar() {
  await mode('bar');
  showBar();
  const s = currentStep();
  if (!$('step-text-input').hidden && (!s || !s.text || /^Step \d+$/.test(s.text))) $('step-text-input').focus();
}

$('review-continue').addEventListener('click', act(async () => {
  await ensureActive();
  await toBar();
}));

let addingAfter = null; // stepId whose "Add a step here" form is open

function addSlot(s) {
  const li = el('li', 'add-slot');
  li.dataset.after = s.id;
  if (addingAfter !== s.id) {
    const b = button('＋ Add a step here', 'add-after', () => {
      addingAfter = s.id;
      renderReview(`[data-after="${CSS.escape(s.id)}"] input`);
    }, `Add a step after step ${s.number}`);
    li.append(b);
    return li;
  }
  const f = el('form', 'add-form');
  const input = el('input');
  input.dir = 'auto';
  input.placeholder = run.quick ? 'What are you checking? (optional)' : 'What does the new step do?';
  input.setAttribute('aria-label', `New step after step ${s.number}`);
  const ok = el('button', 'btn small primary', 'Add and capture');
  ok.type = 'submit';
  const cancel = button('Cancel', 'btn small', () => closeAdd(s));
  const err = cardError();
  onEsc(input, () => closeAdd(s));
  input.addEventListener('input', () => { err.textContent = ''; });
  f.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const text = input.value.trim();
    if (!text && !run.quick) { err.textContent = 'Type what the step does.'; input.focus(); return; }
    // run_add_step reopens an ended run itself, so no extra empty step appears.
    busyTry(ok, err, async () => {
      run = await invoke('run_add_step', { text, afterStepId: s.id });
      addingAfter = null;
      await toBar();
    });
  });
  const row = el('div', 'actions');
  row.append(input, cancel, ok);
  f.append(row, err);
  li.append(f);
  return li;
}

function closeAdd(s) {
  addingAfter = null;
  renderReview(`[data-after="${CSS.escape(s.id)}"] .add-after`);
}

// ---------- export and done ----------

async function doExport(confirmNotRun) {
  $('export').disabled = true;
  $('review-msg').textContent = 'Exporting…';
  try {
    const r = await invoke('export_run', { confirmNotRun });
    $('review-msg').textContent = '';
    if (r.needsConfirm) {
      const n = r.needsConfirm.notRun;
      $('confirm-text').textContent = `${n} ${n === 1 ? 'step is' : 'steps are'} Not run. Export anyway?`;
      $('export-confirm').hidden = false;
      $('confirm-ok').focus();
      return;
    }
    showDone(r);
  } catch (e) {
    $('review-msg').textContent = '';
    throw e;
  } finally {
    $('export').disabled = false;
  }
}

// Results without a screenshot get a warning before anything is written (spec G2).
$('export').addEventListener('click', act(async () => {
  const missing = run?.stepsWithoutEvidence ?? [];
  if (missing.length) {
    $('export-confirm').hidden = true;
    const list = missing.map((m) => `Step ${m.number} (${STATUS[m.status]?.label ?? m.status})`).join(', ');
    $('evidence-text').textContent = `${missing.length === 1 ? '1 step has' : `${missing.length} steps have`} a result but no screenshot: ${list}.`;
    $('export-evidence').hidden = false;
    $('evidence-back').focus();
    return;
  }
  await doExport(false);
}));
$('evidence-ok').addEventListener('click', act(() => { $('export-evidence').hidden = true; return doExport(false); }));
$('evidence-back').addEventListener('click', () => { $('export-evidence').hidden = true; $('export').focus(); });
$('confirm-ok').addEventListener('click', act(() => { $('export-confirm').hidden = true; return doExport(true); }));
$('confirm-cancel').addEventListener('click', () => { $('export-confirm').hidden = true; $('export').focus(); });

function showDone(r) {
  const o = OVERALL[r.overall] ?? OVERALL.incomplete;
  const c = $('done-chip');
  c.className = `chip ${o.cls}`;
  c.textContent = `Overall: ${o.label}`;
  $('done-version').textContent = r.version > 1 ? `Version ${r.version}` : '';
  $('done-report').textContent = r.reportName;
  $('done-folder').textContent = r.folder;
  $('done-warning').hidden = !r.warning;
  $('done-warning').textContent = r.warning ?? '';
  const retest = r.overall === 'failed' || r.overall === 'blocked';
  $('retest').hidden = !retest;
  $('retest-hint').hidden = !retest;
  $('done-sub').textContent = 'Saved on this computer only. Nothing was uploaded.';
  renderDoneJira(currentSettings());
  show('done');
  fetchSettings().then((s) => { if (current === 'done') renderDoneJira(s); });
}

$('open-folder').addEventListener('click', act(() => invoke('open_output', { what: 'folder' })));
// Done → Review: the run may have been dropped from memory, so reopen it first.
$('done-review').addEventListener('click', act(async () => {
  const v = await invoke('run_view');
  if (v && (!run || v.runId === run.runId)) run = v;
  else if (run) run = await invoke('run_resume', { runId: run.runId });
  else throw 'This run is no longer open. Open it from Recent runs on Home.';
  showReview();
}));
$('open-report').addEventListener('click', act(() => invoke('open_output', { what: 'report' })));

$('retest').addEventListener('click', act(async () => {
  run = await invoke('retest_start');
  await mode('bar');
  showBar();
}));

$('home-btn').addEventListener('click', act(async () => {
  await invoke('go_home');
  run = null;
  await goHomeScreen();
}));

$('bar').querySelector('.error').addEventListener('click', clearError);

start();

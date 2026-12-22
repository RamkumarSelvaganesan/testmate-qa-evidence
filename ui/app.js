// Testmate QA Evidence desktop UI. Contract: docs/dev/ipc-contract.md.
// Vanilla ES modules; every backend string is set with textContent.

import { invoke, $, el, button, IS_MAC, STATUS, OVERALL, CATEGORY, chip, plural, trashButton, listen, modalKeys, thumb, lazyModule, openLazy, cachedThumb, onEsc, cardError, busyTry, counter, KEY_RE, KEY_HELP, normKey, clientText, clientFull, clientNode, agText, AG_ACTION } from './dom.js';
import { initSettings, openSettings, loadTheme, openHowTo, fetchSettings, currentSettings, checkProjectTrust, renderNotices, openHotkeySettings } from './settings.js';
import { maybeStartKeyCheck, wireKeyCheck, formatAccel } from './hotkeys.js';

// Screens not needed at start load on first use (same-origin modules, allowed by the CSP).
const lazy = lazyModule;
// Change keys / Open Jira settings from the pre-check: Settings, then Back returns there (F01 P3).
let settingsBack = null;
const precheck = lazy(() => import('./precheck.js').then((m) => {
  m.initPrecheck({ openSettings: (tab, then) => { settingsBack = 'precheck'; openSettings(tab, then); } });
  return m;
}));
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
const bugs = lazy(() => import('./bugs.js').then((m) => {
  m.initBugs({ setRun: (v) => { if (v) run = v; }, toast: (t, ms) => toast(t, ms), openJiraSettings: () => openSettings('jira') });
  return m;
}));
let verifyMod = null;
const verify = lazy(() => import('./verify.js').then((m) => {
  verifyMod = m;
  m.initVerify({ jiraOn: () => !!currentSettings()?.useJira && !!currentSettings()?.jiraHasToken });
  return m;
}));
// Dialogs from lazy modules go through openLazy (dom.js): one pending open at a time, the latest
// click wins; Esc, a new screen or a gone opener drops it.
const openLogBug = (o) => openLazy(bugs, o.opener, (m, opener) => m.openLogBug({ ...o, opener }));
const openLinkBug = (o) => openLazy(bugs, o.opener, (m, opener) => m.openLinkBug({ ...o, opener }));
// verify-progress is heard from start; a line that comes while verify.js loads is drawn once it opens.
let earlyProgress = null;
listen('verify-progress', (p) => { if (verifyMod) verifyMod.onProgress(p); else earlyProgress = p; });
const openVerify = (args, from) => {
  if (!verifyMod) earlyProgress = null;
  return openLazy(verify, from, (m, opener) => {
    const r = m.openVerify(args, opener);
    if (earlyProgress) m.onProgress(earlyProgress);
    earlyProgress = null;
    return r;
  });
};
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

// Section L (AI apps): the ag-state view (AgentsView + connectedNames, controller, waitask), the 1 s
// clock for Allow (FD-7) and the consent prompts (consent.js, loaded on the first ag-consent event).
let agState = null;
let agActiveAt = 0;      // when the window last became active (tauri://focus) or the bar took the keyboard
let agNewPrompt = null;  // a new-app prompt waiting behind the bar's [Open] (FD-6)
let agDid = null;        // { text, until } the strip's "set step n" line (5 s)
const NO_EDIT = JSON.stringify({ stepId: null, panel: null });
let agSentEditing = NO_EDIT;
const consent = lazyModule(() => import('./consent.js').then((m) => {
  m.initConsent({
    current: () => current,
    toast: (t, ms) => toast(t, ms),
    setBarRow: (r) => setBarRow(r),
    barRow: () => barRow(),
    lastActive: () => agActiveAt,
    barLive: (t) => { $('bar-live').textContent = ''; $('bar-live').textContent = t; },
    releaseBar: () => releaseBar(),
    barNew: (pr) => { agNewPrompt = pr; renderAgentStrip(); },
    openMain: () => mode('full').catch(() => {}),
    backFromMain: () => (current === 'bar' || current === 'panel' ? mode(current).catch(() => {}) : null),
  });
  return m;
}));

// ---------- screens and errors ----------

function show(id) {
  if (id !== current) hideToast();
  for (const s of SCREENS) $(s).hidden = s !== id;
  current = id;
  document.body.dataset.screen = id;
  if (noticeRun !== null) renderRunNotice();
  syncEditing();
  renderAgentStrip();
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

// F06-N6: a bar error stays until the next action or success, or a click on it
// (the tester is looking at the app under test, not the bar).
function showError(e) {
  const box = errorBox();
  const text = typeof e === 'string' ? e : e && e.message ? e.message : String(e);
  if (box) box.textContent = text;
  else console.warn(text);
}

const BUSY_TEXT = "This run is uploading. Try again when it's done.";
// No event marks the end of an upload, so Review checks every 2 s while the run is busy
// and clears the note when it is done.
let busyTimer = 0;
function watchBusy() {
  clearTimeout(busyTimer);
  busyTimer = setTimeout(async () => {
    if (current !== 'review' || !run?.busy) return;
    try {
      const v = await invoke('run_view');
      if (current !== 'review' || !v || v.runId !== run.runId) return;
      if (v.busy) { watchBusy(); return; }
      run = v;
      if ($('review-msg').textContent === BUSY_TEXT) $('review-msg').textContent = '';
      // F13-7: the controls come back on when the upload or export is over.
      if (!editing && !deleting) renderReview();
    } catch { watchBusy(); }
  }, 2000);
}
function clearError() {
  const box = errorBox();
  if (box) box.textContent = '';
  $('bar-perm').hidden = true;
  // E14: the busy note belongs to the last try only; the next action clears it.
  if ($('review-msg').textContent === BUSY_TEXT) $('review-msg').textContent = '';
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
// `opts.hint`: more text for screen readers and the tooltip; `opts.warn`: warning colour.
function toast(text, ms = 2500, actions = null, thumbId = null, opts = {}) {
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
  if (opts.hint) t.append(el('span', 'sr-only', ` ${opts.hint}`));
  // On the bar the line is cut with "…": the tooltip keeps the whole text.
  t.title = opts.hint ? `${text} ${opts.hint}` : (current === 'bar' ? text : '');
  for (const a of list) {
    const b = button(a.label, 'toast-btn', async () => { hideToast(); await a.fn(); }, a.aria);
    if (a.kind) b.dataset.kind = a.kind; // "capture": the Undo hotkey may press it
    t.append(b);
  }
  // A toast whose words are also said through #bar-live stays quiet (no double reading).
  t.setAttribute('aria-live', opts.silent ? 'off' : 'polite');
  t.classList.toggle('has-action', list.length > 0 || !!thumbId);
  t.classList.toggle('warn', !!opts.warn || list.some((a) => a.warn));
  t.hidden = false;
  placeToast();
  armToast(ms);
  if (t.matches(':hover') || t.contains(document.activeElement)) pauseToast();
}

// Bar status line (owner fix, 19 Dec, follows F06-4): on the bar the toast and the
// restore notice show in one line under row 2 (CSS), never over the step text,
// the image count, Finish or the row-2 buttons. A toast takes the line; the
// notice comes back when it hides. Body classes drive the CSS.
function placeToast() {
  const t = $('toast');
  t.style.right = '';
  t.style.maxWidth = '';
  const toastOn = !t.hidden;
  const noticeOn = !$('run-notice').hidden;
  const bar = current === 'bar';
  const cl = document.body.classList;
  // Focus inside the notice moves to the step before the toast covers it.
  if (bar && toastOn && noticeOn && $('run-notice').contains(document.activeElement)) $('bar-title').focus();
  cl.toggle('bar-toast', bar && toastOn);
  cl.toggle('bar-status', bar && (toastOn || noticeOn));
}

// F06-4: the toast waits while the pointer or the keyboard is on it.
let toastLeft = 0;
let toastStart = 0; // 0 while paused
function armToast(ms) {
  clearTimeout(toastTimer);
  toastLeft = ms;
  toastStart = Date.now();
  toastTimer = setTimeout(hideToast, ms);
}
function pauseToast() {
  if ($('toast').hidden || !toastStart) return;
  clearTimeout(toastTimer);
  toastLeft = Math.max(1500, toastLeft - (Date.now() - toastStart));
  toastStart = 0;
}
function resumeToast() {
  const t = $('toast');
  if (t.hidden || toastStart || t.matches(':hover') || t.contains(document.activeElement)) return;
  armToast(toastLeft);
}
$('toast').addEventListener('pointerenter', pauseToast);
$('toast').addEventListener('pointerleave', resumeToast);
$('toast').addEventListener('focusin', pauseToast);
$('toast').addEventListener('focusout', () => setTimeout(resumeToast, 0));

function hideToast() {
  clearTimeout(toastTimer);
  toastStart = 0;
  const t = $('toast');
  t.hidden = true;
  t.replaceChildren();
  placeToast();
}

// F12-3 / P2-3: notices (restored run, kept draft, hotkey in use) stay until
// OK: in the bar's status line under row 2 (a toast takes the line for a while,
// then the notice comes back) and as a note in Review.
// Kept per run: a new view without a notice doesn't hide it, OK does.
let noticeRun = null;
let noticeText = null;
function showNotice() {
  const id = run?.runId ?? null;
  if (id !== noticeRun) { noticeRun = id; noticeText = null; }
  if (run?.notice) noticeText = run.notice;
  renderRunNotice();
}
function renderRunNotice() {
  const n = $('run-notice');
  n.hidden = !noticeText || current !== 'bar';
  $('run-notice-text').textContent = noticeText ?? '';
  n.title = noticeText ?? '';
  placeToast(); // the shared status line (never over the step, count, Finish or row 2)
  $('review-notice').hidden = !noticeText;
  $('review-notice-text').textContent = noticeText ?? '';
}
async function dismissNotice() {
  const id = noticeRun;
  const inBar = !$('run-notice').hidden;
  noticeText = null;
  if (run) run.notice = null;
  renderRunNotice();
  if (inBar) $('bar-title').focus();
  if (id) await invoke('run_notice_dismiss', { runId: id }).catch(() => {});
}
$('run-notice-ok').addEventListener('click', dismissNotice);
$('review-notice-ok').addEventListener('click', dismissNotice);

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
  loadAgState(); // Home's AI apps line (value review #1); ag-state keeps it current after this
}

$('continue').addEventListener('click', act(async () => {
  await invoke('precheck_passed');
  if (run && run.state === 'active') await backToRun();
  else if (app) {
    // The pre-check just passed, so Home reuses the start-up state instead of
    // probing again through app_state (F01 P10).
    app = { ...app, firstLaunch: false, requiredFailing: false };
    renderHome();
    show('home');
    homeExtras();
  } else await goHomeScreen();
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
  settingsBack = null;
  const { runPrecheck } = await precheck();
  $('pc-back-run').hidden = !(run && run.state === 'active');
  show('precheck');
  runPrecheck();
}

async function goHomeScreen() {
  app = await invoke('app_state');
  if (showAll) allRuns = await invoke('runs_all').catch(() => null);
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
  // Section K notices (dropped settings, hotkey migration, lost queue…) with their actions.
  renderNotices($('home-notices'), s, () => { if (current === 'home') homeExtras(); });
  foldNotices();
  // Queued bugs live in the same queue as runs, so read it whenever Jira is on too.
  if (s?.useJira || (app?.recentRuns ?? []).some((r) => r.jira?.state === 'queued')) {
    try {
      const list = (await invoke('jira_queue')) ?? [];
      queue = new Map(list.filter((q) => q.kind !== 'bug').map((q) => [q.runId, q]));
      bugQueue = list.filter((q) => q.kind === 'bug');
    } catch { queue = new Map(); bugQueue = []; }
    if (current === 'home') renderHome();
  }
}
let bugQueue = []; // queued Bug items [{ runId, stepId, reason, ... }]

$('home-jira-settings').addEventListener('click', () => openSettings('jira'));
// F07-4: straight to the broken key's row. F07-9: Try again after closing the other app.
$('home-hotkey-settings').addEventListener('click', () => openHotkeySettings());
$('home-hotkey-retry').addEventListener('click', async () => {
  try {
    const v = await invoke('hotkey_retry');
    await homeExtras(v);
    if (!v?.hotkeyFailures) { toast('All hotkeys work now.'); $('open-settings')?.focus(); }
  } catch (e) { showError(e); }
});
wireKeyCheck((e) => showError(e), () => openHotkeySettings());

const QUEUE_CHIP = {
  queued: { label: 'Not uploaded', cls: 'warn' },
  needsCheck: { label: 'Not uploaded · check again', cls: 'warn' },
  needsAction: { label: 'Not uploaded · needs action', cls: 'bad' },
  reconnect: { label: 'Not uploaded · reconnect', cls: 'bad' },
  // F18-4: a Stop after some files went; never sent by itself.
  stopped: { label: 'Not uploaded · stopped', cls: 'warn' },
  // F17 P2-1: checked for another Jira site than the one in Settings now.
  otherSite: { label: 'Not uploaded · other Jira site', cls: 'bad' },
};

// F18-2 / F18-20: the background retry (or a reconnect) changed the queue.
listen('jira-queue-changed', (p) => {
  for (const it of p?.sent ?? []) {
    toast(it.kind === 'bug' ? `Queued bug of ${it.title || 'a run'} sent to Jira` : `Uploaded ${it.title || 'a run'} to ${it.issueKey}`, 5000);
  }
  if (current === 'home') goHomeScreen().catch(() => {});
});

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
  const key = q.issueKey || j.issueKey;
  if (key) line.append(el('span', 'hint', `to ${key}${q.since ? ` · since ${q.since}` : ''}`));
  if (q.reason) line.append(el('span', 'hint', q.reason));
  body.append(line);
  const again = () => goHomeScreen().catch(showError);
  const retry = (issueKey, opener, toNewSite = false) => startUpload({ runId: r.runId, issueKey, retry: true, toNewSite, opener, onDone: again });
  const acts = el('div', 'actions jira-acts');
  if (st === 'otherSite') {
    // One explicit click, then the privacy check again for the new site.
    const b = button(`Send to ${q.nowSite || 'the new site'}`, 'btn small', () => retry(undefined, b, true), `Send ${name} to ${q.nowSite || 'the Jira site in Settings'}`);
    acts.append(b);
  } else if (st === 'reconnect') {
    // F18-1: after a Connect, Retry now works at once (the item is queued again).
    acts.append(button('Reconnect', 'btn small', () => openSettings('jira'), `Reconnect to Jira for ${name}`));
    const b = button('Retry now', 'btn small', () => retry(undefined, b), `Retry now: upload ${name}`);
    acts.append(b);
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
  acts.append(button('Remove from queue', 'btn small quiet', act(async () => {
    await invoke('jira_queue_remove', { runId: r.runId });
    queue.delete(r.runId);
    await goHomeScreen();
  }), `Remove ${name} from the upload queue`));
  body.append(acts);
}

// Queued Bug items (K4) with Retry and Remove. F19-4: the step is named; a bug
// that exists already (F19 P2-1) says only its files or link are left.
function bugQueueBits(r, name, body) {
  for (const q of bugQueue.filter((x) => x.runId === r.runId)) {
    const line = el('div', 'jira-line');
    const step = q.step ? `step ${q.step}` : 'a step';
    const label = q.state === 'otherSite' ? `Bug for ${step} · other Jira site`
      : q.bugKey ? `Bug ${q.bugKey}: files or link not sent yet` : `Bug for ${step} queued (not created)`;
    line.append(el('span', `chip ${q.state === 'otherSite' ? 'bad' : 'warn'}`, label));
    if (q.reason) line.append(el('span', 'hint', q.reason));
    const acts = el('div', 'actions jira-acts');
    const open = (opener, toNewSite) => act(async () => {
      if (!run || run.runId !== r.runId) run = await invoke('run_resume', { runId: r.runId });
      const st = run.steps.find((x) => x.id === q.stepId);
      openLogBug({ runId: r.runId, stepId: q.stepId, bugUuid: q.bugUuid, number: st?.number ?? q.step ?? '', opener: opener(), retry: true, toNewSite, onClose: () => goHomeScreen().catch(showError) });
    });
    const b = q.state === 'otherSite'
      ? button(`Send to ${q.nowSite || 'the new site'}`, 'btn small', open(() => b, true), `Send the queued bug of ${name} to ${q.nowSite || 'the Jira site in Settings'}`)
      : button(q.bugKey ? 'Finish sending' : 'Retry now', 'btn small', open(() => b, false), `Retry now: ${q.bugKey ? `send the files and link of ${q.bugKey}` : `create the queued bug for ${step} of ${name}`}`);
    // F19-4: Remove asks first (the draft and its edits go).
    const rm = button('Remove from queue', 'btn small quiet', () => {
      const ask = el('div', 'note warn confirm');
      ask.setAttribute('role', 'group');
      const qText = el('span', null, q.bugKey ? `Stop sending the files and link of ${q.bugKey}? The bug stays in Jira.` : `Remove the queued bug for ${step}? It will not be created.`);
      const keep = button('Keep', 'btn small', () => { ask.replaceWith(acts); rm.focus(); });
      const yes = button('Remove', 'btn small danger-fill', act(async () => {
        await invoke('jira_queue_remove', { runId: r.runId, bugUuid: q.bugUuid });
        await goHomeScreen();
      }));
      ask.append(qText, el('div', 'actions nowrap'));
      ask.lastChild.append(keep, yes);
      acts.replaceWith(ask);
      keep.focus();
    }, `Remove the queued bug for ${step} of ${name}`);
    acts.append(b, rm);
    body.append(line, acts);
  }
}

// ---------- home ----------

// F02-5: one to two notices show as they are; three or more fold into one
// line ("3 things need attention · Show") so Recent runs stays on screen.
let attnOpen = false;
function foldNotices() {
  const body = $('home-attn-body');
  const notices = $('home-notices').hidden ? [] : [...$('home-notices').children];
  const items = [$('home-hotkey-banner'), $('home-jira-warning'), ...notices].filter((n) => !n.hidden);
  const fold = items.length >= 3;
  const t = $('home-attn-toggle');
  t.hidden = !fold;
  body.hidden = fold && !attnOpen;
  t.setAttribute('aria-expanded', String(!body.hidden));
  t.textContent = fold ? `${items.length} things need attention · ${body.hidden ? 'Show' : 'Hide'}` : '';
}
$('home-attn-toggle').addEventListener('click', () => { attnOpen = !attnOpen; foldNotices(); });

let showAll = false;  // F02-4: Home lists every run, not only the 10 newest
let allRuns = null;   // runs_all answer while showAll is on
const trashWord = () => app?.trashName || 'Trash';

function renderHome() {
  const list = $('recent');
  const recentRuns = app?.recentRuns ?? [];
  const runs = showAll && allRuns ? allRuns : recentRuns;
  $('home-title').textContent = recentRuns.length ? 'Ready to capture' : 'Welcome';
  renderMoreRuns(recentRuns.length);
  if (!runs.length) {
    list.replaceChildren(emptyHome());
    return;
  }
  list.replaceChildren(...runs.map(runRow));
}

// F02-9: the empty list points to the first step for a new tester.
function emptyHome() {
  const li = el('li', 'item empty');
  const body = el('div', 'grow');
  body.append(el('div', null, 'No runs yet. Runs appear here with their result once you start one.'),
    el('div', 'hint', 'New here? Try the sample: it puts TC-014.csv in a folder, then open it with Open test cases.'));
  li.append(body, button('Try the sample', 'btn small', () => $('samples').click()));
  return li;
}

// F02-4: "Showing the 10 newest of 23 runs. [Show all runs (23)]".
function renderMoreRuns(shown) {
  const total = Math.max(app?.totalRuns ?? shown, shown);
  const box = $('more-runs');
  box.hidden = !showAll && total <= shown;
  if (box.hidden) return;
  $('more-runs-text').textContent = showAll ? `All ${plural(allRuns?.length ?? total, 'run')}, newest first.` : `Showing the ${shown} newest of ${total} runs.`;
  $('more-runs-btn').textContent = showAll ? 'Show fewer' : `Show all runs (${total})`;
}
$('more-runs-btn').addEventListener('click', act(async () => {
  if (showAll) { showAll = false; allRuns = null; }
  else { allRuns = await invoke('runs_all'); showAll = true; }
  renderHome();
}));

// One Recent runs row. F02-6 / P2-3: the actions sit in a fixed grid (with an
// empty slot when there is no Verify) and move under the title when narrow.
function runRow(r) {
  const li = el('li', 'item run-row');
  li.dataset.runId = r.runId;
  const body = el('div', 'grow');
  const damaged = r.state === 'damaged';
  body.append(el('div', 'title', damaged ? 'Unreadable run' : r.title || r.caseId || 'Quick run'));
  // F12-7: an active row says where the run is and when it was last saved; F12-1: a damaged one says so.
  const progress = r.state === 'active'
    ? [`Step ${Math.min((r.cursor ?? 0) + 1, Math.max(r.steps ?? 1, 1))} of ${r.steps ?? 0}`, plural(r.screenshots ?? 0, 'screenshot'), r.lastSavedAt ? `last saved ${r.lastSavedAt}` : '']
    : [];
  const stateWord = damaged ? 'Can’t open — damaged' : r.state === 'active' ? 'In progress' : r.state === 'exported' ? 'Exported' : 'Ended';
  // F16-3: a retest says so in its row.
  const meta = [r.caseId, r.startedAt, stateWord, r.retestOf ? 'Retest' : '', ...progress, damaged && r.screenshots ? plural(r.screenshots, 'screenshot') : '']
    .filter(Boolean).join(' · ');
  body.append(el('div', 'hint', meta));
  li.append(body);
  const name = damaged ? 'unreadable run' : r.title || r.caseId || 'run';
  jiraBits(r, name, body);
  bugQueueBits(r, name, body);
  const acts = el('div', 'run-acts');
  const chipSlot = el('span', 'run-chip');
  if (r.overall) chipSlot.append(chip(OVERALL[r.overall] ?? OVERALL.incomplete));
  acts.append(chipSlot);
  // E14: a run being uploaded or exported says so; Verify and Delete wait for it (K-R2 15, F02-1).
  const uploading = !!r.busy || r.jira?.state === 'uploading';
  if (uploading) body.append(el('div', 'jira-line', 'Uploading…'));
  if (damaged) {
    acts.append(button('Show folder', 'btn small', act(() => invoke('run_show_folder', { runId: r.runId })), `Show the folder of the unreadable run from ${r.startedAt}`));
  } else if (r.state === 'active') {
    acts.append(button('Resume', 'btn small primary', act(() => resume(r.runId, false)), `Resume ${name}`));
  } else {
    acts.append(button('Review', 'btn small', act(() => resume(r.runId, true)), `Review ${name}`));
  }
  // K3 / K-R3 UX 6: check the exported files against the run's manifest.
  if (r.state === 'exported' || (r.reports ?? 0) > 0) {
    const v = button('Verify files', 'btn small', () => openVerify({ runId: r.runId }, v), `Verify files of ${name}`);
    v.dataset.focusKey = `verify-${r.runId}`;
    v.disabled = uploading;
    if (uploading) v.title = 'Wait for the upload to finish';
    acts.append(v);
  } else {
    const slot = el('span', 'run-slot');
    slot.setAttribute('aria-hidden', 'true');
    acts.append(slot);
  }
  const isOpen = !!run && run.runId === r.runId;
  const why = isOpen ? 'Finish or close this run first' : uploading ? 'Wait for the upload to finish' : `Delete run (moves it to the ${trashWord()})`;
  const del = trashButton('del-run', `Delete run ${name}`, isOpen || uploading, why, () => openDeleteRun(r, del));
  acts.append(del);
  li.append(acts);
  return li;
}

// ----- delete a run (spec F3): in-app confirm, never a native dialog -----

let delRun = null; // { r, btn, idx, busy, done }

function openDeleteRun(r, btn) {
  const shown = [...$('recent').querySelectorAll('.del-run')];
  delRun = { r, btn, idx: shown.indexOf(btn), busy: false, done: false };
  const trash = trashWord();
  const name = r.state === 'damaged' ? 'Unreadable run' : r.title || r.caseId || 'Quick run';
  // F02-2: real counts only (no "0 reports"); P2-4: <bdi> keeps a right-to-left title apart from the date.
  const counts = [];
  if (r.steps) counts.push(plural(r.steps, 'step'));
  if (r.screenshots) counts.push(plural(r.screenshots, 'screenshot'));
  const head = el('p');
  head.append(el('bdi', 'b', name));
  for (const part of [r.startedAt, counts.join(', ')].filter(Boolean)) head.append(' · ', el('bdi', null, part));
  head.append('.');
  const what = el('p');
  if (r.exportFolder) {
    const files = r.reportFiles ? ` (${plural(r.reportFiles, 'report file')})` : '';
    what.append(`It moves to the ${trash} together with its report folder${files}:`);
    const path = el('span', 'path mono del-run-path', r.exportFolder);
    what.append(' ', path, ` You can restore both from the ${trash}.`);
  } else {
    what.append(`It moves to the ${trash}, where you can restore it.`);
  }
  $('del-run-body').replaceChildren(head, what);
  $('del-run-error').textContent = '';
  $('del-run-ok').hidden = false;
  $('del-run-cancel').textContent = 'Cancel';
  setDeleting(false);
  $('del-run-modal').hidden = false;
  $('del-run-cancel').focus();
}

// F02-P2-1: once Move to Trash is pressed the delete can't be cancelled, so
// Cancel, the backdrop and Esc wait for the answer.
function setDeleting(on) {
  if (delRun) delRun.busy = on;
  const ok = $('del-run-ok');
  ok.disabled = on;
  ok.textContent = on ? `Moving to ${trashWord()}…` : `Move to ${trashWord()}`;
  $('del-run-cancel').disabled = on;
  if (on) { ok.setAttribute('aria-busy', 'true'); $('del-run-dialog').setAttribute('aria-busy', 'true'); }
  else { ok.removeAttribute('aria-busy'); $('del-run-dialog').removeAttribute('aria-busy'); }
}

function closeDeleteRun() {
  if (!delRun || delRun.busy) return;
  const { btn, idx, done } = delRun;
  delRun = null;
  $('del-run-modal').hidden = true;
  if (!done && btn && btn.isConnected) btn.focus();
  else focusRowAfterDelete(idx);
}

// P2-8: after a delete, focus the next row's trash button (or the one before).
function focusRowAfterDelete(idx) {
  const dels = [...$('recent').querySelectorAll('.del-run')];
  const next = [dels[idx], dels[idx - 1], ...dels].find((b) => b && !b.disabled);
  if (next) next.focus();
  else $('home-title').focus();
}

const DELETE_CODE = /^(open|busy|queued|trash|partial): ([\s\S]*)$/;
function deleteError(e) {
  const text = typeof e === 'string' ? e : e?.message ?? String(e);
  const m = DELETE_CODE.exec(text);
  return m ? { code: m[1], text: m[2] } : { code: null, text };
}

$('del-run-cancel').addEventListener('click', closeDeleteRun);
$('del-run-modal').addEventListener('pointerdown', (ev) => { if (ev.target === $('del-run-modal')) closeDeleteRun(); });
modalKeys($('del-run-modal'), closeDeleteRun);
$('del-run-ok').addEventListener('click', async () => {
  if (!delRun || delRun.busy) return;
  const d = delRun;
  const { r } = d;
  $('del-run-error').textContent = '';
  setDeleting(true);
  $('del-run-dialog').focus();
  try {
    const list = await invoke('run_delete', { runId: r.runId });
    if (app) {
      app.recentRuns = Array.isArray(list) ? list : (app.recentRuns ?? []).filter((x) => x.runId !== r.runId);
      if (app.totalRuns != null) app.totalRuns = Math.max(app.recentRuns.length, app.totalRuns - 1);
    }
    if (showAll) allRuns = await invoke('runs_all').catch(() => (allRuns ?? []).filter((x) => x.runId !== r.runId));
    d.done = true;
    setDeleting(false);
    renderHome();
    closeDeleteRun();
    toast(`Run moved to ${trashWord()}`, 3000);
  } catch (e) {
    setDeleting(false);
    const { code, text } = deleteError(e);
    if (code === 'partial') {
      // The run is gone but its reports stayed: reload the list, keep the message open.
      d.done = true;
      try { app = await invoke('app_state'); if (showAll) allRuns = await invoke('runs_all'); } catch { /* keep the old list */ }
      renderHome();
      $('del-run-ok').hidden = true;
      $('del-run-cancel').textContent = 'Close';
      $('del-run-error').textContent = text;
      $('del-run-cancel').focus();
      return;
    }
    // F02-11: a failed Trash move says what to do next.
    $('del-run-error').textContent = code === 'trash' ? `${text} Close any app that uses the folder, then try again.` : text;
    $('del-run-cancel').focus();
  }
});

async function resume(runId, toReview) {
  run = await invoke('run_resume', { runId });
  if (!toReview && run.state === 'active') showBar();
  else showReview();
}

$('open-cases').addEventListener('click', act(async () => {
  let view;
  try {
    view = await invoke('import_open');
  } catch (e) {
    // EC-2.04: a missing Title or Step column opens the column-mapping dialog.
    if (e && e.code === 'missingColumn' && e.details) { openMapping(e); return; }
    throw e;
  }
  if (view) loadedImport(view);
}));

function loadedImport(view) {
  imported = view;
  openSetup();
  // A testmate.yml next to the file asks to be trusted once (spec J5).
  fetchSettings().then(checkProjectTrust);
}

// ----- column mapping (EC-2.04, F03-17): pick the Title and Step columns, then import again -----

let mapping = null; // the ImportError details while the dialog is open
const TITLE_GUESS = [/title/i, /name/i, /scenario|summary/i, /test ?case(?! ?id)/i, /case(?! ?id)/i];
const STEP_GUESS = /step|action|do\b|instruction|procedure/i;

function mapHeaders() {
  const d = mapping;
  if (d.sheets?.length) return d.sheets.find((x) => x.name === $('map-sheet').value)?.found ?? [];
  return d.found ?? [];
}

function fillMapColumns() {
  const heads = mapHeaders();
  const opts = (sel, guess, avoid) => {
    sel.replaceChildren(...heads.map((h) => { const o = el('option', null, h); o.value = h; return o; }));
    const pick = [guess].flat().map((g) => heads.find((h) => g.test(h) && h !== avoid)).find(Boolean)
      ?? heads.find((h) => h !== avoid) ?? heads[0];
    if (pick !== undefined) sel.value = pick;
  };
  opts($('map-step-col'), STEP_GUESS);
  opts($('map-title-col'), TITLE_GUESS, $('map-step-col').value);
  const few = heads.length < 2;
  $('map-error').textContent = few ? 'This sheet has fewer than two columns. Pick another sheet, or add a Title and a Step column to the file.' : '';
  $('map-ok').disabled = few;
}

function openMapping(e) {
  mapping = e.details;
  const file = String(e.message || '').split(':')[0] || 'This file';
  $('map-sub').textContent = `${file} has no ${mapping.missing} column. Pick the columns to use as Title and Step.`;
  const sheets = mapping.sheets ?? [];
  $('map-sheet-wrap').hidden = sheets.length < 2;
  $('map-sheet').replaceChildren(...sheets.map((x) => { const o = el('option', null, x.name); o.value = x.name; return o; }));
  if (sheets.length) {
    // The first sheet with at least two columns.
    $('map-sheet').value = (sheets.find((x) => (x.found ?? []).length >= 2) ?? sheets[0]).name;
  }
  fillMapColumns();
  $('map-modal').hidden = false;
  ($('map-sheet-wrap').hidden ? $('map-title-col') : $('map-sheet')).focus();
}

function closeMapping() {
  if ($('map-ok').getAttribute('aria-busy') === 'true') return;
  mapping = null;
  $('map-modal').hidden = true;
  $('open-cases').focus();
}

$('map-sheet').addEventListener('change', fillMapColumns);
$('map-cancel').addEventListener('click', closeMapping);
$('map-modal').addEventListener('pointerdown', (ev) => { if (ev.target === $('map-modal')) closeMapping(); });
modalKeys($('map-modal'), closeMapping);
for (const id of ['map-title-col', 'map-step-col']) $(id).addEventListener('change', () => { $('map-error').textContent = ''; });
$('map-form').addEventListener('submit', async (ev) => {
  ev.preventDefault();
  if (!mapping || $('map-ok').getAttribute('aria-busy') === 'true') return;
  const title = $('map-title-col').value;
  const step = $('map-step-col').value;
  if (!title || !step) return;
  if (title === step) { $('map-error').textContent = 'Pick different columns for Title and Step.'; $('map-step-col').focus(); return; }
  const arg = { title, step };
  if (mapping.sheets?.length) arg.sheet = $('map-sheet').value;
  $('map-ok').disabled = true;
  $('map-ok').setAttribute('aria-busy', 'true');
  $('map-error').textContent = '';
  try {
    const view = await invoke('import_open', { mapping: arg });
    $('map-ok').removeAttribute('aria-busy');
    mapping = null;
    $('map-modal').hidden = true;
    if (view) loadedImport(view);
  } catch (e) {
    $('map-ok').removeAttribute('aria-busy');
    $('map-error').textContent = typeof e === 'string' ? e : e?.message ?? String(e);
  } finally {
    $('map-ok').disabled = false;
  }
});

$('quick-run').addEventListener('click', () => {
  imported = null;
  openSetup();
});

$('run-precheck').addEventListener('click', openPrecheck);
$('verify-folder').addEventListener('click', () => openVerify(null, $('verify-folder')));
$('open-settings').addEventListener('click', () => openSettings());

// Settings returns to the bar when a run is active, else to Home.
initSettings({
  show,
  showError,
  toast,
  openPrecheck,
  back: async () => {
    if (settingsBack === 'precheck') { await openPrecheck(); return; }
    if (run && run.state === 'active') await backToRun().catch(showError);
    // F18-2: a Connect in Settings may have sent queued items back: read again.
    else { renderHome(); show('home'); homeExtras(); }
  },
});

const samplesText = (r) => (/^(\/|~|[A-Za-z]:\\)/.test(r) ? `Sample files are in ${r}` : r);
$('samples').addEventListener('click', act(async () => {
  $('home-msg').textContent = samplesText(await invoke('samples_open'));
}));

// ---------- setup ----------

// U1: a new run starts clean (title, Jira key, account and build cleared; the
// case's own title and key; tester and environment from the defaults). Fields
// are cleared only when a run started since the last setup, not when the tester
// only left the screen (K-R2 17).
let setupFresh = true;
const SETUP_FIELDS = {
  'f-title': ['title', 'Title'], 'f-tester': ['tester', 'Tester'], 'f-url': ['env', 'App base URL'],
  'f-build': ['env', 'Build and commit'], 'f-browser': ['env', 'Browser'], 'f-env': ['env', 'Environment'],
  'f-account': ['env', 'Test account'],
};
const setupCounters = {};
for (const [id, [limit, label]] of Object.entries(SETUP_FIELDS)) setupCounters[id] = counter($(id), limit, label);

// F05-6: the open-time defaults fill only fields the tester has not typed in, and an answer
// for an older request (or another case) is dropped (requestId / caseId echo).
const touched = new Set();
let defaultsReq = 0;
let setupAuto = { os: '', screen: '', locale: '' };
let fileKey = ''; // F05-1: the key the picked case's file gave, so a typed key is never replaced
const SRC_FIELDS = { baseUrl: 'f-url', browser: 'f-browser', environment: 'f-env' };
let srcValues = {}; // field id → the value its source label belongs to
for (const id of [...Object.keys(SETUP_FIELDS), 'f-jira']) {
  $(id).addEventListener('input', () => { touched.add(id); setFieldError(id, ''); renderSources(); });
}

async function setupDefaults() {
  const requestId = ++defaultsReq;
  let d = null;
  try { d = await invoke('run_setup_defaults', { quick: !imported, requestId }); } catch { return; }
  if (!d || requestId !== defaultsReq || (d.requestId != null && d.requestId !== requestId) || current !== 'setup') return;
  const put = (id, v) => {
    if (v === undefined || v === null || touched.has(id)) return;
    $(id).value = v;
    setupCounters[id]?.update();
  };
  put('f-tester', d.tester || app?.tester || '');
  put('f-url', d.env?.baseUrl ?? '');
  put('f-browser', d.env?.browser ?? '');
  put('f-env', d.env?.environment ?? '');
  // F05-14 / F20: "From testmate.yml" while the field still holds that file's value.
  srcValues = {};
  for (const [k, id] of Object.entries(SRC_FIELDS)) {
    const label = d.sourceLabels?.[k];
    if (label && !touched.has(id)) srcValues[id] = { value: $(id).value, label };
  }
  renderSources();
  // F05-13: what the app records by itself.
  setupAuto = { os: d.os ?? '', screen: d.env?.screen ?? '', locale: d.env?.locale ?? '' };
  renderAuto();
}

function renderSources() {
  for (const id of Object.values(SRC_FIELDS)) {
    const s = srcValues[id];
    $(`${id}-src`).textContent = s && $(id).value === s.value && s.value ? s.label : '';
  }
}

function renderAuto() {
  const parts = [setupAuto.os, setupAuto.screen, setupAuto.locale].filter(Boolean);
  $('setup-auto').textContent = `Empty fields print as "Not recorded". ${parts.length ? `${parts.join(' · ')} ${parts.length === 1 ? 'is' : 'are'} added automatically.` : 'OS, screen and locale are added automatically.'}`;
}

const pad2 = (n) => String(n).padStart(2, '0');
function quickTitleHint() {
  const d = new Date();
  $('f-title-hint').textContent = `Leave empty to use "Quick run ${pad2(d.getHours())}:${pad2(d.getMinutes())}".`;
}

// F05-1 / P2-2: the case's key comes with the import (CaseView.jiraKey), no IPC on a pick. It goes
// in only when the field is empty or still holds the previous case's file key.
function pickCase(c) {
  picked = c.caseId;
  const key = c.jiraKey ?? '';
  const cur = normKey($('f-jira').value);
  if (!cur || cur === fileKey) { $('f-jira').value = key; setFieldError('f-jira', ''); }
  fileKey = key;
  updateStart();
}

function openSetup() {
  picked = null;
  fileKey = '';
  for (const id of [...Object.keys(SETUP_FIELDS), 'f-jira']) setFieldError(id, '');
  const quick = !imported;
  if (setupFresh) {
    for (const id of ['f-title', 'f-jira', 'f-build', 'f-account']) $(id).value = '';
    touched.clear();
    srcValues = {};
    setupFresh = false;
  }
  $('setup-title').textContent = quick ? 'Quick run' : 'Run setup';
  $('setup-sub').textContent = quick
    ? 'No file needed. Each Capture adds a step; you can name the steps as you go.'
    : `${imported.fileName} · ${plural(imported.cases.length, 'case')}`;
  $('case-box').hidden = quick;
  $('title-wrap').hidden = !quick;
  $('setup-split').classList.toggle('one', quick);
  if (quick) quickTitleHint();

  renderImportNotes();

  if (!quick) {
    $('case-list').replaceChildren(...imported.cases.map((c, i) => {
      const lab = el('label', 'item pick');
      const r = el('input');
      r.type = 'radio';
      r.name = 'case';
      r.value = c.caseId;
      r.id = `case-${i}`;
      r.addEventListener('change', () => pickCase(c));
      const cid = el('b', 'cid', c.caseId);
      cid.title = c.caseId;
      // P2-3: a long ID gets its own line above the title.
      if ([...c.caseId].length > 16) lab.classList.add('long-id');
      lab.append(r, cid, el('span', 'grow', c.title), el('span', 'hint', plural(c.steps, 'step')));
      return lab;
    }));
    if (!imported.cases.length) $('case-list').replaceChildren(noCases());
  }

  if (!$('f-tester').value) $('f-tester').value = app?.tester ?? '';
  for (const c of Object.values(setupCounters)) c.update();
  renderSources();
  renderAuto();
  show('setup');
  // F05-4: a file with one case picks it.
  if (!quick && imported.cases.length === 1) {
    const r = $('case-0');
    r.checked = true;
    pickCase(imported.cases[0]);
  }
  updateStart();
  setupDefaults();
}

// F03-6 / P2-4: skipped rows, notes (a repeated case ID, which sheet was read)
// and ignored text lines in one neutral panel; open when short, folded when long.
function renderImportNotes() {
  const bad = imported?.badRows ?? [];
  const notes = imported?.notes ?? [];
  const ignored = imported?.ignoredLines ?? 0;
  const parts = [];
  if (bad.length) parts.push(`${plural(bad.length, 'row')} skipped`);
  if (notes.length) parts.push(plural(notes.length, 'note'));
  if (ignored) parts.push(`${plural(ignored, 'text line')} ignored`);
  const box = $('bad-rows');
  box.hidden = !parts.length;
  $('import-sum').textContent = parts.join(' · ');
  $('bad-h').hidden = !bad.length;
  $('bad-list').replaceChildren(...bad.map((b) => el('li', null, `Row ${b.row}: ${b.reason}`)));
  $('notes-h').hidden = !notes.length;
  $('notes-list').replaceChildren(...notes.map((n) => el('li', null, n.row ? `Row ${n.row}: ${n.text}` : n.text)));
  $('ignored-line').textContent = ignored
    ? `${plural(ignored, 'line')} of plain text (not a heading or a step) ${ignored === 1 ? 'was' : 'were'} ignored.`
    : '';
  box.open = bad.length + notes.length <= 3;
  const live = parts.length ? `${imported.fileName}: ${parts.join(', ')}.` : '';
  $('import-live').textContent = '';
  if (live) requestAnimationFrame(() => { $('import-live').textContent = live; });
}

// F03-10: no cases → why, and a way to see a working file.
function noCases() {
  const box = el('div', 'pad stack-s');
  box.append(el('p', null, `No test cases were found in ${imported.fileName}.`),
    el('p', 'hint', 'Each case needs a Title and at least one Step row (in .txt or .md: a # heading with numbered steps under it). The sample files show the format.'));
  const msg = el('p', 'hint');
  msg.setAttribute('role', 'status');
  const b = button('Get sample files', 'btn small', act(async () => { msg.textContent = samplesText(await invoke('samples_open')); }), 'Get sample files to see the format');
  box.append(b, msg);
  return box;
}

function updateStart() {
  const quick = !imported;
  const need = !quick && !picked;
  $('start-run').disabled = need;
  $('start-why').hidden = !need || !imported.cases.length;
  $('start-run').textContent = quick ? 'Start quick run' : 'Start run';
}

// F05-3 (U8 / U11): an error under its own field, tied to it with aria-invalid and aria-describedby.
function setFieldError(id, text) {
  const box = $(`${id}-error`);
  if (box) box.textContent = text;
  if (text) $(id).setAttribute('aria-invalid', 'true');
  else $(id).removeAttribute('aria-invalid');
}

// P2-4: Enter before a pick says why nothing happens (Start is off, so the form can't submit).
function nudgePick() {
  if (!imported?.cases.length) return;
  $('start-why').hidden = false;
  $('start-why').textContent = '';
  requestAnimationFrame(() => { $('start-why').textContent = 'Pick a case to start.'; });
  $('case-list').querySelector('input[type=radio]')?.focus();
}
$('setup-form').addEventListener('keydown', (ev) => {
  if (ev.key === 'Enter' && ev.target instanceof HTMLInputElement && imported && !picked) { ev.preventDefault(); nudgePick(); }
});
$('case-box').addEventListener('keydown', (ev) => {
  if (ev.key === 'Enter' && imported && !picked) { ev.preventDefault(); nudgePick(); }
});

$('setup-form').addEventListener('submit', act(async () => {
  if (imported && !picked) { nudgePick(); return; }
  // F05-3: every field is checked at once; focus goes to the first that needs a fix.
  const errors = [];
  for (const id of [...Object.keys(SETUP_FIELDS), 'f-jira']) setFieldError(id, '');
  if (!$('f-tester').value.trim()) errors.push(['f-tester', "Tester can't be empty."]);
  for (const id of Object.keys(SETUP_FIELDS)) {
    if (id === 'f-title' && $('title-wrap').hidden) continue;
    const msg = setupCounters[id].check();
    if (msg && !errors.some(([e]) => e === id)) errors.push([id, msg]);
  }
  const key = normKey($('f-jira').value);
  $('f-jira').value = key;
  if (key && !KEY_RE.test(key)) errors.push(['f-jira', KEY_HELP]);
  if (errors.length) {
    for (const [id, msg] of errors) setFieldError(id, msg);
    const order = [...$('setup-form').querySelectorAll('input')].map((i) => i.id);
    errors.sort((a, b) => order.indexOf(a[0]) - order.indexOf(b[0]));
    $(errors[0][0]).focus();
    return;
  }
  const req = {
    caseId: imported ? picked : null,
    tester: $('f-tester').value.trim(),
    env: {
      baseUrl: $('f-url').value.trim(),
      build: $('f-build').value.trim(),
      browser: $('f-browser').value.trim(),
      testAccount: $('f-account').value.trim(),
      environment: $('f-env').value.trim(),
      screen: setupAuto.screen || '',
      locale: setupAuto.locale || '',
    },
    // P2-1: the field is the truth: "" means no key, also when the file had one.
    jiraKey: key,
  };
  const title = $('f-title').value.trim();
  if (!imported && title) req.title = title;
  run = await invoke('run_start', req);
  setupFresh = true;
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
  markGuard.until = 0;
  setBarRow('main');
  renderBar();
  show('bar');
  showNotice();
  syncShare();
  if (run?.retestOf) loadRetestInfo().then(() => { if (current === 'bar') renderBar(); });
  loadAgState();
}

// Row 2 shows one of: the buttons, the ⋯ menu, the Stop confirm, the Add step form.
function setBarRow(which) {
  $('bar-main').hidden = which !== 'main';
  $('bar-menu').hidden = which !== 'menu';
  $('bar-stop').hidden = which !== 'stop';
  $('bar-add').hidden = which !== 'add';
  $('bar-ask').hidden = which !== 'ask';
  $('bar-fin').hidden = which !== 'fin';
  $('bar-agask').hidden = which !== 'agask';
  $('btn-more').setAttribute('aria-expanded', String(which === 'menu'));
  syncEditing();
}

const barRow = () => ['main', 'menu', 'stop', 'add', 'ask', 'fin', 'agask'].find((r) => !$(`bar-${r}`).hidden) ?? 'main';

// F06-7: the empty-step hint names the Capture key as Settings has it.
function captureHint() {
  const k = formatAccel(currentSettings()?.hotkeys?.capture ?? '');
  return k ? `Press Capture or ${k}` : 'Press Capture';
}

// F06-8: click or Enter on the step text shows all of it; Esc or a new step closes it.
function setStepFull(on) {
  $('bar').classList.toggle('step-full', on);
  $('bar-step').setAttribute('aria-expanded', String(on));
}
$('bar-step').addEventListener('click', () => setStepFull(!$('bar').classList.contains('step-full')));
$('bar-step').addEventListener('keydown', (ev) => {
  if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); setStepFull(!$('bar').classList.contains('step-full')); }
  else if (ev.key === 'Escape' && $('bar').classList.contains('step-full')) { ev.preventDefault(); ev.stopPropagation(); setStepFull(false); }
});

let barStepId = null;
let barLive = '';
let allMarkedShown = false;
function renderBar() {
  if (!run) return;
  const s = currentStep();
  const sid = s ? s.id : `new-${run.cursor}`;
  if (barStepId !== null && sid !== barStepId) {
    // F04 P2-1: a name typed in the field but not saved yet is saved before the field
    // shows another step (a hotkey or a button moved on while it had focus).
    const input = $('step-text-input');
    if (!input.hidden && input.dataset.stepId && input.value.trim() !== input.dataset.saved) {
      saveName(input.dataset.stepId, input.value.trim(), input.dataset.saved);
    }
    hideToast();
    setStepFull(false);
  }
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
    // F04-1: an unnamed step reads "Step N" (a hint, never stored as text).
    input.placeholder = !s ? `Press Capture or ＋ Step to add step ${n}`
      : run.quick ? `Step ${n}: what are you checking? (optional)` : 'Name this step';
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
  const imgs = s ? s.images.length : 0;
  const hint = !run.quick && s && !imgs ? captureHint() : '';
  $('bar-exp').textContent = [hint, s && s.expected ? `Expected: ${s.expected}` : ''].filter(Boolean).join(' · ');
  $('bar-exp').title = s?.expected ?? '';

  const info = s ? STATUS[s.status] ?? STATUS.notRun : null;
  const c = $('bar-chip');
  c.hidden = !info;
  if (info) { c.className = `chip ${info.cls}`; c.textContent = info.label; c.dataset.glyph = info.glyph; }

  // N7: the count has a text name, and a step or status change is announced.
  $('bar-imgs-n').textContent = `▣ ${imgs}`;
  $('bar-imgs-sr').textContent = plural(imgs, 'image') + ' for this step';
  $('bar-imgs').title = plural(imgs, 'image') + ' for this step';
  const live = `Step ${n}${run.quick ? '' : ` of ${total}`}${info ? `, ${info.label}` : ''}`;
  if (live !== barLive) { barLive = live; $('bar-live').textContent = live; }
  // K4: the step's bugs ("Bug QA-123", or "Bug queued (not created)").
  const bugText = barBugText(s);
  $('bar-bugs').hidden = !bugText;
  $('bar-bugs').textContent = bugText;
  $('bar-bugs').title = (s?.bugs ?? []).map((b) => b.queued ? 'Bug queued (not created)' : `${b.key} ${b.summary ?? ''}`.trim()).join('\n');
  const lastKey = [...(s?.bugs ?? [])].reverse().find((b) => !b.queued)?.key;
  $('bar-bugs').disabled = !lastKey;
  $('bar-bugs').dataset.key = lastKey ?? '';
  $('bar-bugs').setAttribute('aria-label', lastKey ? `${bugText}: open ${lastKey} in Jira` : bugText);

  // F09 P2-5: the button of the step's result is shown pressed.
  for (const [id, st] of [['btn-pass', 'pass'], ['btn-fail', 'fail'], ['btn-blocked', 'blocked'], ['btn-skip', 'skipped']]) {
    $(id).disabled = !s;
    $(id).setAttribute('aria-pressed', String(!!s && s.status === st));
  }
  // F16-3: the retest tag; P2-1: the earlier run's screenshot of this step, as a reference only.
  $('bar-retest').hidden = !run.retestOf;
  $('bar-draft').hidden = !(s && s.draft && s.draft.text);
  renderEarlierRef(s);
  // F09-6: every step has a result → point to Finish (planned runs).
  const allMarked = !run.quick && total > 0 && run.steps.every((x) => x.status !== 'notRun');
  $('bar-all').textContent = allMarked ? `All ${plural(total, 'step')} marked. Finish ✓ when ready.` : '';
  $('bar-all').hidden = !allMarked || resultMode || run.state !== 'active';
  if (allMarked && !allMarkedShown && run.state === 'active') {
    if ($('bar').contains(document.activeElement) && !$('btn-finish').disabled) $('btn-finish').focus();
    $('bar-live').textContent = `All ${plural(total, 'step')} marked. Finish when ready.`;
  }
  allMarkedShown = allMarked;
  $('btn-prev').disabled = run.cursor <= 0;
  $('btn-next').disabled = run.quick ? run.cursor >= total : run.cursor >= total - 1;
  $('btn-add-step').hidden = !run.quick;
  $('bar').classList.toggle('quick', run.quick);
  $('m-add').hidden = run.quick;
  $('btn-finish').disabled = !run.canFinish;
  $('btn-finish').title = run.canFinish ? 'Finish the run and review it' : 'Capture at least one screenshot first.';
  // U12: the reason is visible text, not only a tooltip.
  $('bar-finish-why').hidden = !!run.canFinish || run.state !== 'active' || resultMode;
  if (run.canFinish) $('btn-finish').removeAttribute('aria-describedby');
  else $('btn-finish').setAttribute('aria-describedby', 'bar-finish-why');
  $('m-retry').disabled = !s;
  $('m-stop').disabled = run.state !== 'active';
}

// Quick run step text: Enter or leaving the field saves; Esc puts back the old text.
// Over 2,000 characters is refused with the count, never cut (K-R3 rule 7).
const stepTextCount = counter($('step-text-input'), 'stepText', 'Step text');
const addTextCount = counter($('add-text'), 'stepText', 'Step text');
async function saveStepText() {
  const input = $('step-text-input');
  const stepId = input.dataset.stepId;
  const text = input.value.trim();
  if (!run || input.hidden || !stepId || text === input.dataset.saved) return;
  const long = stepTextCount.check();
  if (long) { showError(long); return; }
  input.dataset.saved = text;
  await saveName(stepId, text, null);
}
// One step_edit; `undoSaved` puts the field's saved mark back when it fails.
async function saveName(stepId, text, undoSaved) {
  const input = $('step-text-input');
  if (input.dataset.stepId === stepId) input.dataset.saved = text;
  try {
    run = await invoke('step_edit', { stepId, text });
    if (current === 'bar') renderBar();
  } catch (e) {
    if (undoSaved !== null && input.dataset.stepId === stepId) input.dataset.saved = undoSaved;
    showError(e);
  }
}
$('step-text-input').addEventListener('keydown', (ev) => {
  const input = ev.currentTarget;
  if (ev.key === 'Enter') { ev.preventDefault(); saveStepText().then(() => { $('btn-capture').focus(); giveBackKeys(); }); }
  else if (ev.key === 'Escape') { ev.preventDefault(); input.value = input.dataset.saved; input.blur(); giveBackKeys(); }
});

// The bar never takes the keyboard on a click (F06-3). A text field in it asks
// for the keyboard, and gives it back to the app under test when done.
let barKeys = false;
$('bar').addEventListener('focusin', (ev) => {
  if (current !== 'bar' || barKeys || !(ev.target instanceof HTMLInputElement)) return;
  barKeys = true;
  invoke('bar_take_focus').catch(() => {});
});
function giveBackKeys() {
  if (!barKeys) return;
  barKeys = false;
  invoke('bar_release_focus').catch(() => {});
}
$('step-text-input').addEventListener('blur', saveStepText);

$('btn-add-step').addEventListener('click', act(async () => {
  await saveStepText();
  run = await invoke('run_add_step', { text: '' });
  renderBar();
  $('step-text-input').focus();
}));

$('btn-capture').addEventListener('click', act(() => barCapture()));

// ----- "Ask each time" (captureMode ask): an inline chooser, F or R, Esc cancels -----
// It takes focus like the Result menu does, and gives it back the same way.
let askFromHotkey = false;
function askCapture(fromHotkey) {
  if (!barReady()) return;
  askFromHotkey = fromHotkey;
  setBarRow('ask');
  $('ask-full').focus();
}
function endAsk() {
  setBarRow('main');
  if (askFromHotkey) {
    if ($('bar').contains(document.activeElement)) document.activeElement.blur();
    invoke('bar_release_focus').catch(() => {});
  } else $('btn-capture').focus();
  askFromHotkey = false;
}
async function askChose(mode) {
  const hot = askFromHotkey;
  endAsk();
  await barCapture({ mode }, { hot });
  if (hot) invoke('bar_release_focus').catch(() => {});
}
$('ask-full').addEventListener('click', act(() => askChose('full')));
$('ask-region').addEventListener('click', act(() => askChose('region')));
$('ask-cancel').addEventListener('click', () => endAsk());
$('bar-ask').addEventListener('keydown', (ev) => {
  if (ev.ctrlKey || ev.metaKey || ev.altKey) return;
  const k = ev.key.toLowerCase();
  if (k === 'f') { ev.preventDefault(); $('ask-full').click(); }
  else if (k === 'r') { ev.preventDefault(); $('ask-region').click(); }
  else if (k === 'escape') { ev.preventDefault(); ev.stopPropagation(); endAsk(); }
});
// The Capture hotkey with "ask" set: Rust emits capture-ask instead of capturing.
listen('capture-ask', () => {
  if (current === 'panel' && run?.state === 'active') panelAsk();
  else askCapture(true);
});

// "Capture region once" (spec H2): the backend shows the region overlay
// (region.html) for this capture only; the default stays in Settings.
$('m-region').addEventListener('click', act(async () => {
  setBarRow('main');
  await barCapture({ mode: 'region' });
}));

// `opts.hot`: started by a key in another app, so focus stays where it is.
async function barCapture(args, opts = {}) {
  if (!args?.mode && currentSettings()?.captureMode === 'ask') { askCapture(!!opts.hot); return; }
  $('bar-perm').hidden = true;
  let r;
  try {
    r = await invoke('run_capture', args);
  } catch (e) {
    captureFailed(String(e), args, !opts.hot);
    return;
  }
  if (!r) {
    // Region cancelled with Esc: nothing saved, focus back on Capture (F08-10).
    if (!opts.hot && current === 'bar') $('btn-capture').focus();
    return;
  }
  applyCapture(r);
}

// One capture result, from the bar, the panel or a hotkey (capture-result).
// A success clears an earlier bar error (N6).
function applyCapture(r) {
  if (current === 'bar') clearError();
  run = r.run;
  if (current === 'bar') renderBar();
  else if (current === 'panel') renderPanelNudge();
  captureToast(r);
  showNotice();
}

// A failed capture (F08-6): the banner stays until the next action, with
// Retry (same mode) and Open pre-check. Screen Recording off gets Try again
// (F06-9: the permission may have been granted meanwhile). The banner leaves
// "Step N/M" visible.
let retryArgs;
function captureFailed(text, args, takeFocus) {
  if (current !== 'bar') { showError(text); return; }
  const perm = /screen recording/i.test(text);
  retryArgs = args;
  $('bar-perm-text').textContent = text;
  $('capture-retry').hidden = false;
  $('capture-retry').textContent = perm ? 'Try again' : 'Retry';
  $('bar-perm').style.left = `${Math.round($('bar-title').getBoundingClientRect().right + 8)}px`;
  $('bar-perm').hidden = false;
  if (takeFocus) (perm ? $('open-precheck') : $('capture-retry')).focus();
}
$('capture-retry').addEventListener('click', act(() => barCapture(retryArgs)));

// F08-1: a Capture or Region key captures in Rust, which then emits
// capture-result { ok, region, outcome } or { ok: false, region, error }.
// Same feedback as the button (toast, Undo, warnings, errors), but focus
// stays in the app under test.
listen('capture-result', (p) => {
  if (!p || !run || run.state !== 'active') return;
  if (p.ok) {
    if (p.outcome?.run?.runId !== run.runId) return;
    applyCapture(p.outcome);
  } else if (p.error) {
    captureFailed(String(p.error), p.region ? { mode: 'region' } : undefined, false);
  }
});

// F08-22 / F04-2 (PRD EC-4.01): the Capture or Region key with no run open.
// Rust shows the window and emits capture-no-run { action }. Start begins a
// quick run with the last tester and captures; Cancel captures nothing. Both
// give focus back to the app under test.
let quickAsk = null;
function askQuickRun(action) {
  if (run && run.state === 'active') return;
  quickAsk = { action: action === 'region' ? 'region' : 'capture' };
  const what = quickAsk.action === 'region' ? 'The region you select' : 'This screenshot';
  const kept = current === 'review' && run ? ' The run in Review stays saved.' : '';
  $('quick-ask-body').textContent = `No run is open. ${what} becomes step 1 of a new quick run; no test case file needed.${kept}`;
  $('quick-ask-error').textContent = '';
  $('quick-ask-start').disabled = false;
  $('quick-ask-modal').hidden = false;
  $('quick-ask-start').focus();
}
function closeQuickAsk(giveBack) {
  quickAsk = null;
  $('quick-ask-modal').hidden = true;
  if (giveBack) invoke('bar_release_focus').catch(() => {});
}
$('quick-ask-cancel').addEventListener('click', () => closeQuickAsk(true));
$('quick-ask-modal').addEventListener('pointerdown', (ev) => { if (ev.target === $('quick-ask-modal')) closeQuickAsk(true); });
modalKeys($('quick-ask-modal'), () => closeQuickAsk(true));
$('quick-ask-start').addEventListener('click', async () => {
  if (!quickAsk) return;
  const { action } = quickAsk;
  $('quick-ask-start').disabled = true;
  try {
    const d = await invoke('run_setup_defaults', {}).catch(() => null);
    const tester = String(d?.tester || app?.tester || '').trim();
    if (!tester) {
      // A run needs a tester name: the Quick run form asks for it.
      closeQuickAsk(false);
      imported = null;
      openSetup();
      return;
    }
    const env = { baseUrl: d?.env?.baseUrl ?? '', build: '', browser: d?.env?.browser ?? '', testAccount: '' };
    run = await invoke('run_start', { caseId: null, tester, env, jiraKey: '' });
    setupFresh = true;
    closeQuickAsk(false);
    showBar();
    if (action === 'capture' && currentSettings()?.captureMode === 'ask') { askCapture(true); return; }
    await barCapture(action === 'region' ? { mode: 'region' } : undefined, { hot: true });
    invoke('bar_release_focus').catch(() => {});
  } catch (e) {
    $('quick-ask-error').textContent = String(e);
    $('quick-ask-start').disabled = false;
  }
});
listen('capture-no-run', (p) => askQuickRun(p?.action));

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

const BLACK_MORE = 'Protected video (Netflix, Prime Video) and some apps block screenshots.';
// "Low disk space: 50 MB free. Free some space soon." → "Disk low: 50 MB free"
function diskNote(w) {
  const m = /(\d[\d,.]*\s*[KMG]B) free/i.exec(w);
  return m ? `Disk low: ${m[1]} free` : w;
}

function captureToast(r) {
  const step = currentStep();
  const img = (r.evidenceId && findImage(r.evidenceId)) || step?.images[step.images.length - 1] || null;
  // F08-7: the low-disk warning rides in the toast, never hidden under it.
  const disk = r.warning ? ` · ${diskNote(r.warning)}` : '';
  const hint = r.warning || '';
  if (!img) { if (r.toast || hint) toast(`${r.toast || ''}${disk}`, hint ? 8000 : 2500, null, null, { hint, warn: !!hint }); return; }
  const remove = { label: 'Remove', warn: true, aria: `Remove ${img.fig}`, fn: () => removeImage(img) };
  if (r.mostlyBlack) {
    // F08-8: short visible text, so Remove and Keep fit the 480 px bar; the full sentence for screen readers.
    toast(`Almost all black: protected content?${disk}`, 10000,
      [remove, { label: 'Keep', aria: `Keep ${img.fig}`, fn: () => {} }], img.evidenceId,
      { hint: `This screenshot is almost all black. ${BLACK_MORE} ${hint}`.trim() });
  } else if (r.duplicateOf) {
    toast(`Same as the previous screenshot${disk}`, 6000, { ...remove, aria: `Remove ${img.fig}, the duplicate screenshot` }, img.evidenceId, { hint });
  } else {
    const undo = () => { dropUndo(undo); return removeImage(img, 'Undone:'); };
    pushUndo('capture', undo);
    markGuard.until = 0; // a capture in between: the next Pass is meant
    toast(`${r.toast || `Saved ${img.fig}`}${disk}`, hint ? 8000 : 5000, { label: 'Undo', kind: 'capture', aria: `Undo: remove ${img.fig}`, fn: undo }, img.evidenceId, { hint, warn: !!hint });
  }
}

// ----- marking (F09): one call per mark, Undo after it, no double marks -----

// F09-2: after a Pass that moved on, Pass waits 400 ms, and the second click of a
// double-click is ignored, so one fast double press never marks two steps. Fail, Blocked
// and Skip open a panel first, so a second press there marks nothing by itself.
let markGuard = { status: null, until: 0 };
const markOk = (ev, status) => !(ev && ev.detail > 1) && !(markGuard.status === status && Date.now() < markGuard.until);

// F09-9 / P2-7: run_set_status moves on by itself (advance: next Not run step, or the
// Quick-run slot) and refuses a mark made from a stale view (expectStatus).
async function markStep(s, args, advance) {
  const before = run.cursor;
  const v = await invoke('run_set_status', { ...args, stepId: s.id, expectStatus: s.status, advance: !!advance });
  run = v;
  if (v.markUnchanged) return null;
  if (run.cursor !== before) markGuard = { status: args.status, until: Date.now() + 400 };
  return { stepId: s.id, number: s.number, status: args.status, prev: s.status };
}

// F09-1 / P2-3: one undo list, newest first: the last marks and captures. The toast's
// Undo and the U / Undo key take back the newest one still in its window.
const UNDO_MS = 8000;
let undoList = [];
function pushUndo(kind, fn) {
  undoList.push({ kind, at: Date.now(), runId: run?.runId, fn });
  if (undoList.length > 10) undoList.shift();
}
function dropUndo(fn) { undoList = undoList.filter((u) => u.fn !== fn); }

const GLYPH = { pass: '✓', fail: '✕', blocked: '■', skipped: '↷', notRun: '○' };
// "✓ Step 1 Pass · Undo" (5 s).
function markToast(m) {
  const label = STATUS[m.status]?.label ?? m.status;
  const prev = STATUS[m.prev]?.label ?? 'Not run';
  const undo = async () => {
    dropUndo(undo);
    try {
      run = await invoke('run_undo_mark', { stepId: m.stepId });
      if (current === 'bar') renderBar();
      toast(`Undone: step ${m.number} is ${prev} again`, 2500);
    } catch (e) { showError(e); }
  };
  pushUndo('mark', undo);
  // F09-4: the toast is a polite live region, so the mark is heard; #bar-live says where the bar is.
  toast(`${GLYPH[m.status] ?? ''} Step ${m.number} ${label}`, 5000,
    { label: 'Undo', kind: 'mark', aria: `Undo: step ${m.number} back to ${prev}`, fn: undo });
}

$('btn-pass').addEventListener('click', act(async (ev) => {
  if (!markOk(ev, 'pass')) return;
  await saveStepText();
  const s = currentStep();
  if (!s) return;
  const m = await markStep(s, { status: 'pass' }, advanceOn());
  renderBar();
  if (m) markToast(m);
  else toast(`Step ${s.number} is already Pass`);
}));

// "Move to the next step after Pass or Fail" (advanceOnPass, PRD Settings): Pass and a
// saved Fail move on only when it is on. Skip always moves on; Blocked stays.
const advanceOn = () => currentSettings()?.advanceOnPass !== false;
// After Log bug / Link bug from the Fail panel: the next Not run step (F09-9), else the
// Quick-run slot, else stay.
async function advance() {
  if (!run || run.state !== 'active') return;
  const i = run.cursor;
  let t = run.steps.findIndex((x, k) => k > i && x.status === 'notRun');
  if (t < 0 && run.quick && i === run.steps.length - 1) t = run.steps.length;
  if (t >= 0) run = await invoke('run_go', { index: t });
}

// A panel opened from the Result menu goes back to it on Save or Cancel (F09-5).
let resultPanel = false;
let panelFromResult = false;
for (const [id, kind] of [['btn-fail', 'fail'], ['btn-blocked', 'blocked'], ['btn-skip', 'skipped']]) {
  $(id).addEventListener('click', act(async (ev) => {
    const fromResult = resultPanel;
    resultPanel = false;
    if (ev?.detail > 1) return;
    await saveStepText();
    panelFromResult = fromResult;
    await openPanel(kind);
  }));
}

$('btn-prev').addEventListener('click', act(async () => {
  await saveStepText();
  run = await invoke('run_go', { index: run.cursor - 1 });
  renderBar();
}));
$('btn-next').addEventListener('click', act(async () => {
  await saveStepText();
  run = await invoke('run_go', { index: run.cursor + 1 });
  renderBar();
}));

// ---------- ⋯ menu: Retry, Add step (planned), Review so far | Stop ----------

function menuItems() {
  return [...$('bar-menu').querySelectorAll('[role=menuitem], [role=menuitemcheckbox]')].filter((b) => !b.hidden && !b.disabled);
}

function closeMenu(focusMore = true) {
  setBarRow('main');
  if (focusMore) $('btn-more').focus();
}

$('btn-more').addEventListener('click', () => {
  setBarRow('menu');
  menuItems()[0]?.focus();
  syncShare();
});

// F21-9: "Show Testmate in screen shares (this run)". One effective protection
// value lives in Rust (setting AND NOT this override); it ends with the run.
// Shown only while protection is on and the system can apply it.
let share = null; // { setting, showInShares, supported }
async function syncShare() {
  try { share = await invoke('protection_override', {}); } catch { share = null; }
  renderShare();
}
function renderShare() {
  const b = $('m-share');
  b.hidden = !(share && share.setting && share.supported && run?.state === 'active');
  const on = !!share?.showInShares;
  b.setAttribute('aria-checked', String(on));
  b.textContent = on ? '◉ Shown in shares' : '◐ Show in shares';
}
$('m-share').addEventListener('click', act(async () => {
  const on = $('m-share').getAttribute('aria-checked') !== 'true';
  share = await invoke('protection_override', { showInShares: on });
  renderShare();
  closeMenu();
  toast(on ? 'Testmate shows in screen shares until this run ends.' : 'Testmate is hidden from screen shares again.', 4000);
}));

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
  if ((row === 'menu' || row === 'stop' || row === 'fin') && !$(`bar-${row}`).contains(ev.target) && !$('btn-more').contains(ev.target) && !$('btn-finish').contains(ev.target)) setBarRow('main');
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
$('add-cancel').addEventListener('click', () => { closeMenu(); giveBackKeys(); });
$('bar-add').addEventListener('submit', act(async () => {
  const text = $('add-text').value.trim();
  if (!text) { showError('Type the step text first.'); return; }
  const long = addTextCount.check();
  if (long) { showError(long); $('add-text').focus(); return; }
  run = await invoke('run_add_step', { text });
  setBarRow('main');
  renderBar();
  toast('Step added');
  giveBackKeys();
}));

$('m-review').addEventListener('click', act(async () => {
  setBarRow('main');
  await mode('full');
  run = (await invoke('run_view').catch(() => null)) ?? run; // fresh busy and removed state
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

// F04-8 / F09-7: Finish asks when steps have no result: captured but unmarked steps can be
// marked Passed or left Not run; in a planned run, Not run steps ask "Finish anyway?".
$('btn-finish').addEventListener('click', act(async () => {
  await saveStepText();
  const captured = run.capturedUnmarked ?? 0;
  const notRun = run.steps.filter((x) => x.status === 'notRun').length;
  if (captured > 0) { askFinish('captured', captured); return; }
  if (!run.quick && notRun > 0) { askFinish('notRun', notRun); return; }
  run = await invoke('run_finish');
  showReview();
}));
function askFinish(kind, n) {
  const cap = kind === 'captured';
  $('fin-q').textContent = cap
    ? `${n === 1 ? '1 step has' : `${n} steps have`} screenshots but no result.`
    : `${n === 1 ? '1 step is' : `${n} steps are`} not run. Finish anyway?`;
  $('fin-pass').hidden = !cap;
  $('fin-pass').setAttribute('aria-label', `Mark ${n === 1 ? 'that step' : `those ${n} steps`} Passed and finish`);
  $('fin-leave').textContent = cap ? 'Leave Not run' : 'Finish';
  $('fin-leave').setAttribute('aria-label', cap ? 'Leave them Not run and finish' : 'Finish anyway');
  setBarRow('fin');
  (cap ? $('fin-pass') : $('fin-no')).focus();
}
async function finishRun(choice) {
  run = await invoke('run_finish', { capturedUnmarked: choice });
  setBarRow('main');
  showReview();
}
$('fin-pass').addEventListener('click', act(() => finishRun('pass')));
$('fin-leave').addEventListener('click', act(() => finishRun('leave')));
const closeFin = () => { setBarRow('main'); $('btn-finish').focus(); };
$('fin-no').addEventListener('click', closeFin);
$('bar-fin').addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); closeFin(); }
});

document.addEventListener('keydown', (ev) => {
  if (ev.key !== 'Escape' || ev.defaultPrevented) return;
  if (current === 'bar' && barRow() !== 'main') closeMenu();
  else if (current === 'bar' && focusMode) releaseBar(); // F06-2
  else if (current === 'panel' && !panelBusy) {
    // F10-22: ignored while a save runs; F10-4: in the stop confirm Esc = Keep testing.
    if (!$('panel-stop-confirm').hidden) hideStopConfirm();
    else $('panel-cancel').click();
  }
});

// ---------- hotkeys from Rust (spec J4) ----------
// The `hotkey` event { action } acts exactly like the bar's buttons. Capture,
// region and show/hide bar are handled in Rust.

const HOTKEY_BTN = { pass: 'btn-pass', fail: 'btn-fail', blocked: 'btn-blocked', skip: 'btn-skip', next: 'btn-next', previous: 'btn-prev' };
let resultMode = false;

const barReady = () => current === 'bar' && run && run.state === 'active';

// The Undo hotkey (and U) takes back the newest capture or mark of this run still in its
// window (F09-1, P2-3; J-D, K-R2 8), never a Review removal.
function undoLast() {
  const now = Date.now();
  undoList = undoList.filter((u) => now - u.at < UNDO_MS && u.runId === run?.runId);
  const u = undoList[undoList.length - 1];
  if (u) { hideToast(); u.fn(); return; }
  toast('Nothing to undo');
}

// Focus bar hotkey: the bar has the keyboard until Esc gives it back (F06-2).
// `kbd` shows the focus ring even when the last input was the mouse (N5): the
// hotkey never reaches the webview, so :focus-visible stays false.
let focusMode = false;
function focusBar() {
  const b = ['btn-capture', 'btn-pass'].map($).find((x) => x && !x.disabled && !x.hidden);
  focusMode = true;
  $('bar').classList.add('kbd');
  // FE-3: the bar never takes focus by itself, so the Allow second starts at Focus bar.
  agActiveAt = Date.now();
  // FD-7: an AI app's question takes the keys first, with no button focused.
  if (barRow() === 'agask') { $('agask-q').focus(); return; }
  b?.focus();
}
function releaseBar() {
  focusMode = false;
  barKeys = false;
  if (!resultMode) $('bar').classList.remove('kbd');
  if ($('bar').contains(document.activeElement)) document.activeElement.blur();
  invoke('bar_release_focus').catch(() => {});
}
// A mouse user needs no keyboard focus ring.
$('bar').addEventListener('pointerdown', () => { if (!resultMode) $('bar').classList.remove('kbd'); });

function enterResultMode() {
  resultMode = true;
  $('bar-keys').hidden = false;
  $('bar-finish-why').hidden = true;
  $('bar-all').hidden = true;
  $('bar').classList.add('result-mode', 'kbd');
  ($('btn-pass').disabled ? $('btn-capture') : $('btn-pass')).focus();
}

function exitResultMode(blur) {
  if (!resultMode) return;
  resultMode = false;
  $('bar-keys').hidden = true;
  $('bar').classList.remove('result-mode');
  if (!focusMode) $('bar').classList.remove('kbd');
  // Focus goes back to the app under test (best effort in Rust).
  if (blur) {
    if ($('bar').contains(document.activeElement)) document.activeElement.blur();
    invoke('bar_release_focus').catch(() => {});
  }
}

async function hotkeyAction(action) {
  // Rust has already paused (PO 3): the UI only says so.
  if (action === 'pauseAgents' || action === 'pauseAgentsAlready') { pauseKey(action === 'pauseAgentsAlready'); return; }
  if (!barReady()) return;
  // An AI app's question stays until it is answered (FD-7); other rows close for the key.
  if (barRow() !== 'main' && barRow() !== 'agask') closeMenu(false);
  // F04 P2-1: a name typed in the step field is saved before the key acts.
  if (HOTKEY_BTN[action]) { await saveStepText(); $(HOTKEY_BTN[action]).click(); }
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
  // F07-20: with an IME (ev.key "Process") or a non-Latin layout (Cyrillic, Greek, Arabic…) the
  // letter is not Latin, so fall back to the physical key (code KeyP → p).
  const k = ev.key.toLowerCase();
  const action = RESULT_KEYS[k] ?? (/^[a-z]$/.test(k) ? undefined : RESULT_KEYS[/^Key[A-Z]$/.test(ev.code) ? ev.code.slice(3).toLowerCase() : '']);
  if (!action) return;
  ev.preventDefault();
  ev.stopPropagation();
  if (action === 'fail' || action === 'blocked' || action === 'skip') { exitResultMode(false); resultPanel = true; }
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

// F10-22: one busy flag for the whole panel: while a save runs, Esc, Cancel and the other
// buttons do nothing (they raced the save before).
let panelBusy = false;
// F10-11: Save and stop run saved the step but run_stop failed: the next Stop run only stops.
let panelSavedFor = null;
// F10-16: a severity picked and not saved yet, per step (kept for this app session, like a draft).
const sevDraft = new Map();

const SEV_WORD = { critical: 'Critical', major: 'Major', minor: 'Minor', trivial: 'Trivial' };
const panelSev = () => document.querySelector('input[name="panel-sev"]:checked')?.value ?? '';
function setPanelSev(v) {
  for (const r of document.querySelectorAll('input[name="panel-sev"]')) r.checked = r.value === (v || '');
}

async function openPanel(kind) {
  const s = currentStep();
  if (!s) return;
  const { resetApiTab } = await apiCalls();
  await mode('panel');
  panelKind = kind;
  panelBusy = false;
  panelSavedFor = null;
  draftWarned = false;
  $('panel-agconflict').hidden = true;
  const label = kind === 'fail' ? 'Fail' : kind === 'blocked' ? 'Blocked' : 'Skip';
  $('panel-title').textContent = `Step ${s.number} · ${label}`;
  $('panel-step').textContent = s.text;
  $('panel-step').title = '';
  // F10-6: the expected result is visible (one line; full text on focus or click).
  $('panel-exp').textContent = s.expected ? `Expected: ${s.expected}` : '';
  $('panel-exp').classList.remove('open');
  $('panel-exp').hidden = !s.expected;
  $('cat-wrap').hidden = kind !== 'blocked';
  $('panel-stop').hidden = kind !== 'fail';
  $('panel-stop-confirm').hidden = true;
  $('panel-acts').hidden = false;
  $('panel-label-text').textContent = kind === 'skipped' ? 'Reason for skipping' : 'Actual result (required)';
  $('panel-text').placeholder = kind === 'skipped' ? 'Why is this step skipped?' : 'What happened instead?';
  $('panel-text').value = kind === 'skipped' ? s.reason || '' : s.actual || '';
  // F10-23: the box is marked required for screen readers too.
  $('panel-text').setAttribute('aria-required', 'true');
  for (const f of [$('panel-text'), $('panel-cat')]) { f.removeAttribute('aria-invalid'); f.removeAttribute('aria-describedby'); }
  // U7: reopening Blocked keeps the saved reason category.
  $('panel-cat').value = s.status === 'blocked' && s.blockedCategory ? s.blockedCategory : '';
  // F10-16: severity only on Fail; none by default, a saved or picked one comes back.
  $('sev-wrap').hidden = kind !== 'fail';
  setPanelSev(kind === 'fail' ? sevDraft.get(s.id) ?? (s.status === 'fail' ? s.severity : '') : '');
  // U3: a draft typed earlier for this step and status comes back.
  const d = s.draft && s.draft.status === kind ? s.draft : null;
  if (d) {
    $('panel-text').value = d.text ?? '';
    if (kind === 'blocked' && d.category) $('panel-cat').value = d.category;
  }
  $('panel-draft').textContent = d ? 'Your unsaved note is back.' : '';
  $('panel-draft').classList.remove('bad');
  draft?.stop();
  draft = draftSaver(s.id, kind, panelDraftValue, (d) => {
    const st = run?.steps.find((x) => x.id === s.id);
    if (st) st.draft = d;
  }, draftFailed);
  panelCount.update();
  $('panel-save').textContent = kind === 'fail' ? 'Save as Fail' : kind === 'blocked' ? 'Save as Blocked' : 'Save as Skipped';
  // F10-5: Cmd/Ctrl+Enter saves.
  $('panel-save').setAttribute('aria-keyshortcuts', IS_MAC ? 'Meta+Enter' : 'Control+Enter');
  $('panel-keyhint').textContent = IS_MAC ? '⌘↩ saves' : 'Ctrl+Enter saves';
  $('panel-ask').hidden = true;
  renderPanelNudge();
  renderPanelBugs();
  show('panel');
  // F10-2: the cursor starts in the text box, at the end of any text.
  const ta = $('panel-text');
  ta.focus();
  ta.setSelectionRange(ta.value.length, ta.value.length);
  resetApiTab(kind).catch(showError);
}

$('panel-exp').addEventListener('click', () => $('panel-exp').classList.toggle('open'));
for (const r of document.querySelectorAll('input[name="panel-sev"]')) {
  r.addEventListener('change', () => { const s = currentStep(); if (s) sevDraft.set(s.id, panelSev()); });
}

// ----- drafts (U3, K-R2 6): saved 1 s after typing stops and on close; status unchanged -----

/**
 * One draft (U3): `read()` → { text, category } or null (nothing to keep); sent by keep()
 * or 1 s after queue(), and only when it changed since the last send that worked.
 * F10-1: keep() rejects when draft_save fails (the text is not marked as kept, so the
 * next keep() tries again); a failed timed save goes to `onError` (default: showError).
 */
function draftSaver(stepId, status, read, onSaved, onError) {
  const keyOf = (v) => `${v.text}\u0000${v.category}`;
  let sent = keyOf(read() ?? { text: '', category: '' });
  let timer = 0;
  const stop = () => clearTimeout(timer);
  const keep = () => {
    stop();
    const v = read();
    if (!v || keyOf(v) === sent) return Promise.resolve();
    const key = keyOf(v);
    const args = { stepId, status, text: v.text };
    if (v.category) args.category = v.category;
    return invoke('draft_save', args).then(() => {
      sent = key;
      onSaved({ status, text: args.text, category: args.category ?? null });
    });
  };
  const queue = () => { stop(); timer = setTimeout(() => keep().catch((e) => (onError ?? showError)(e)), 1000); };
  return { keep, stop, queue };
}

let draft = null; // the Fail/Blocked/Skip panel's draftSaver
const panelDraftValue = () => (run ? { text: $('panel-text').value, category: panelKind === 'blocked' ? $('panel-cat').value : '' } : null);
const saveDraft = () => draft?.keep() ?? Promise.resolve();
// F10-22: no timed draft while a save is running (it landed after the status and came back).
const queueDraft = () => { if (!panelBusy) draft?.queue(); };
const errText = (e) => (typeof e === 'string' ? e : e?.message ?? String(e));
// F10-1: a note that could not be kept is said out loud; the panel stays open.
function draftFailed(e) {
  if (current !== 'panel') return;
  $('panel-draft').textContent = `Could not keep your note: ${errText(e).replace(/\.$/, '')}. Copy it, or try again.`;
  $('panel-draft').classList.add('bad');
}
function clearFieldError(f) {
  if (f.getAttribute('aria-invalid') !== 'true') return;
  f.removeAttribute('aria-invalid');
  f.removeAttribute('aria-describedby');
  clearError();
}
$('panel-text').addEventListener('input', () => {
  if (!$('panel-draft').classList.contains('bad')) $('panel-draft').textContent = '';
  clearFieldError($('panel-text'));
  queueDraft();
});
$('panel-cat').addEventListener('change', () => { clearFieldError($('panel-cat')); queueDraft(); });

// U11: Actual result (5,000) or Reason (1,000): a counter near the limit, refused over it.
const panelCount = counter($('panel-text'), () => (panelKind === 'skipped' ? 'reason' : 'actual'),
  () => (panelKind === 'skipped' ? 'Reason' : 'Actual result'));
function panelTooLong() {
  const msg = panelCount.check();
  if (msg) panelFieldError($('panel-text'), msg);
  return !!msg;
}

// F10-7: the field that is missing gets the focus, aria-invalid and the error as its description.
function panelFieldError(field, text) {
  showError(text);
  field.setAttribute('aria-invalid', 'true');
  field.setAttribute('aria-describedby', 'panel-error');
  field.focus();
}

/** F10-7: required fields are checked here first (no round trip); true when one is missing. */
function panelMissing() {
  if (panelTooLong()) return true;
  const text = $('panel-text').value.trim();
  if (panelKind === 'blocked' && !$('panel-cat').value) { panelFieldError($('panel-cat'), 'Choose why the step is blocked.'); return true; }
  if (!text) {
    panelFieldError($('panel-text'), panelKind === 'skipped' ? 'Skipped needs a reason.' : `${panelKind === 'fail' ? 'Fail' : 'Blocked'} needs an actual result.`);
    return true;
  }
  return false;
}

/** F10-22: a panel action; only one runs at a time and Esc waits for it. */
function panelAct(fn) {
  return act(async (ev) => {
    if (panelBusy) return;
    panelBusy = true;
    try { await fn(ev); } finally { panelBusy = false; }
  });
}

// ----- bugs on a step (K4, K-R3 10, K-R2 14): the dialogs load from bugs.js on first use -----

const BUG_TEXT = {
  unlink: 'Removed from this step. The link in Jira stays.',
  notoken: 'Add your Jira token in Settings to log bugs.',
  jiraoff: 'Log bugs straight to Jira: set up Jira in Settings.',
};

/**
 * Where the bug buttons stand for a step: hidden (Jira off, or not Fail or
 * Blocked), disabled with the reason (no token), or on (K4, K-R3 10).
 */
function bugEntry(step, s) {
  if (!step || !['fail', 'blocked'].includes(step.status)) return { show: false, off: false };
  if (!s?.useJira) return { show: false, off: true };
  if (!s.jiraHasToken) return { show: true, reason: BUG_TEXT.notoken };
  return { show: true, reason: '' };
}

/** "Bug QA-123" for the bar: the newest bug, or the queued one (K-R2 14). */
function openBug(key) {
  invoke('open_link', { what: 'jiraBug', key }).catch(showError);
}

function barBugText(step) {
  const bugs = step?.bugs ?? [];
  if (!bugs.length) return '';
  if (bugs.some((b) => b.queued)) return 'Bug queued (not created)';
  const keys = bugs.map((b) => b.key);
  return keys.length > 1 ? `Bug ${keys[keys.length - 1]} +${keys.length - 1}` : `Bug ${keys[0]}`;
}

/** Review: "Bugs: QA-123 (logged) · QA-99 (linked)", each with Remove from this step. */
function bugsLine(step, runId, rerender) {
  const bugs = step.bugs ?? [];
  if (!bugs.length) return null;
  const box = el('div', 'bugs-line');
  box.append(el('span', 'hint', 'Bugs:'));
  const ul = el('ul', 'bug-list');
  ul.setAttribute('aria-label', `Bugs on step ${step.number}`);
  for (const b of bugs) {
    const li = el('li', 'bug-item');
    if (b.queued) {
      li.append(el('span', 'chip warn', 'Bug queued (not created)'));
    } else {
      // The key opens the bug in Jira (open_link jiraBug).
      const k = button(b.key, 'link mono bug-key', () => openBug(b.key));
      if (b.summary) k.title = [b.summary, b.status].filter(Boolean).join(' · ');
      li.append(k, ' ', el('span', 'hint', b.created ? '(logged)' : '(linked)'));
      const rm = button('Remove from this step', 'link small-link', async () => {
        rm.disabled = true;
        try {
          run = (await invoke('jira_bug_unlink', { runId, stepId: step.id, key: b.key })) ?? run;
          toast(BUG_TEXT.unlink, 5000);
          rerender();
        } catch (e) { rm.disabled = false; showError(e); }
      }, `Remove ${b.key} from step ${step.number}. The link in Jira stays.`);
      li.append(rm);
    }
    ul.append(li);
  }
  box.append(ul);
  return box;
}

// ----- Log bug / Link existing bug from the panel (K4, K-R3 rules 10, 13) -----

function renderPanelBugs() {
  const s = currentStep();
  const kindOk = panelKind === 'fail' || panelKind === 'blocked';
  const e = bugEntry(s ? { ...s, status: panelKind } : null, currentSettings());
  $('panel-bugs').hidden = !kindOk || !e.show;
  for (const id of ['panel-logbug', 'panel-linkbug']) $(id).disabled = !!e.reason;
  $('panel-bug-why').textContent = e.reason || '';
}

// Saves Fail (or Blocked) with the typed text first; the bar comes back after the dialog closes.
async function panelBug(open) {
  if (panelMissing()) return;
  const { s, args } = await savePanelStatus(false);
  await mode('full');
  const st = run.steps.find((x) => x.id === s.id) ?? s;
  open({
    runId: run.runId, stepId: s.id, number: st.number, opener: $('panel-title'),
    onClose: async (done) => {
      await mode('bar').catch(() => {});
      // K-R3 13: after Log bug or Link bug from the Fail panel, follow "Move to the next step after Pass or Fail".
      // Only a Fail moves on; Blocked stays on the step, as it does on Save.
      // F19-2: only a completed create or link moves on; Cancel stays on the step.
      if (done && args.status === 'fail' && advanceOn()) await advance().catch(showError);
      showBar();
      releasePanelFocus();
    },
  });
}
$('bar-bugs').addEventListener('click', () => { if ($('bar-bugs').dataset.key) openBug($('bar-bugs').dataset.key); });
$('panel-logbug').addEventListener('click', panelAct(() => panelBug(openLogBug)));
$('panel-linkbug').addEventListener('click', panelAct(() => panelBug(openLinkBug)));

// Fail and Blocked with no image yet: a nudge, not a block (spec G2).
function renderPanelNudge() {
  const s = currentStep();
  $('panel-noimg').hidden = !(s && panelKind !== 'skipped' && s.images.length === 0) || !$('panel-ask').hidden;
}

// F08-2: Capture now follows "Ask each time"; a cancelled region (null) is no error.
async function panelCapture(mode) {
  if (!mode && currentSettings()?.captureMode === 'ask') { panelAsk(); return; }
  // The backend hides the window while it captures; the panel stays open.
  const r = await invoke('run_capture', mode ? { mode } : {});
  if (!r) { if (current === 'panel' && !$('panel-noimg').hidden) $('panel-capture').focus(); return; }
  applyCapture(r);
}
$('panel-capture').addEventListener('click', act(() => panelCapture()));

// The Full screen / Region choice inside the panel (F08-2, F08-19).
function panelAsk() {
  $('panel-noimg').hidden = true;
  $('panel-ask').hidden = false;
  $('panel-ask-full').focus();
}
function endPanelAsk(focusBack) {
  $('panel-ask').hidden = true;
  renderPanelNudge();
  if (focusBack) ($('panel-noimg').hidden ? $('panel-text') : $('panel-capture')).focus();
}
async function panelAskChose(mode) {
  endPanelAsk(false);
  await panelCapture(mode);
  if (current === 'panel' && $('panel-noimg').hidden) $('panel-text').focus();
}
$('panel-ask-full').addEventListener('click', act(() => panelAskChose('full')));
$('panel-ask-region').addEventListener('click', act(() => panelAskChose('region')));
$('panel-ask-cancel').addEventListener('click', () => endPanelAsk(true));
$('panel-ask').addEventListener('keydown', (ev) => {
  if (ev.ctrlKey || ev.metaKey || ev.altKey) return;
  const k = ev.key.toLowerCase();
  if (k === 'f') { ev.preventDefault(); $('panel-ask-full').click(); }
  else if (k === 'r') { ev.preventDefault(); $('panel-ask-region').click(); }
  else if (k === 'escape') { ev.preventDefault(); ev.stopPropagation(); endPanelAsk(true); }
});

function panelArgs() {
  const s = currentStep();
  const text = $('panel-text').value.trim();
  const args = { stepId: s.id, status: panelKind };
  if (panelKind === 'skipped') args.reason = text;
  else args.actual = text;
  if (panelKind === 'blocked' && $('panel-cat').value) args.category = $('panel-cat').value;
  // F10-16: the optional severity goes with a Fail only.
  if (panelKind === 'fail' && panelSev()) args.severity = panelSev();
  return { s, args };
}

/**
 * Save the panel's status, then attach the API calls picked for the step (F10-3).
 * F10-22: the timed draft stops first, so no draft_save lands after the status.
 * With picks, the move to the next step waits until they are attached: if attaching
 * fails the step is saved, the panel stays on it and Save tries the attach again.
 */
async function savePanelStatus(advanceAfter) {
  const { s, args } = panelArgs();
  draft?.stop();
  const api = await apiCalls();
  const picked = api.hasPicks();
  const m = await markStep(s, args, advanceAfter && !picked);
  draft = null; // saving the status clears the draft
  sevDraft.delete(s.id);
  if (picked) {
    try {
      const v = await api.commitPicks(s.id);
      if (v) run = v;
    } catch (e) {
      throw new Error(`Saved, but the API calls were not attached: ${errText(e).replace(/\.$/, '')}. Save again to retry, or Remove them.`);
    }
    if (advanceAfter) await advance();
  }
  return { s, args, m };
}

$('panel-form').addEventListener('submit', panelAct(async () => {
  if (panelMissing()) return;
  const { m } = await savePanelStatus(panelKind === 'skipped' || (panelKind === 'fail' && advanceOn()));
  await mode('bar');
  showBar();
  if (m) markToast(m);
  backFromPanel();
}));

// F10-5: Cmd+Enter (macOS) / Ctrl+Enter (Windows) saves; with Shift it is Save and stop run (which asks first).
$('panel').addEventListener('keydown', (ev) => {
  if (ev.key !== 'Enter' || ev.altKey || !(IS_MAC ? ev.metaKey : ev.ctrlKey)) return;
  ev.preventDefault();
  if (panelBusy || $('panel-acts').hidden) return;
  if (ev.shiftKey) { if (!$('panel-stop').hidden) $('panel-stop').click(); return; }
  $('panel-form').requestSubmit($('panel-save'));
});

// F06-1 / F09-5: after the panel the keyboard goes back to the app under test, or to the
// Result menu when the panel was opened from it.
function backFromPanel() {
  if (panelFromResult) { panelFromResult = false; enterResultMode(); return; }
  releasePanelFocus();
}

// F06-1: when the panel closes, the keyboard goes back to the app under test.
function releasePanelFocus() {
  focusMode = false;
  barKeys = false;
  $('bar').classList.remove('kbd');
  if ($('bar').contains(document.activeElement)) document.activeElement.blur();
  invoke('bar_release_focus').catch(() => {});
}

// U3: Esc or Cancel keeps the typed text as a draft; the status stays as it was.
// F10-1: when the note can't be kept the panel stays open and says so; a second Cancel
// closes without it (the tester was told). F10-3: picked API calls are dropped.
let draftWarned = false;
$('panel-cancel').addEventListener('click', panelAct(async () => {
  try {
    await saveDraft();
  } catch (e) {
    if (!draftWarned) {
      draftWarned = true;
      $('panel-draft').textContent = `Could not keep your note: ${errText(e).replace(/\.$/, '')}. Copy it, or press Cancel again to close without it.`;
      $('panel-draft').classList.add('bad');
      $('panel-text').focus();
      return;
    }
  }
  draftWarned = false;
  draft?.stop();
  draft = null;
  (await apiCalls()).dropPicks();
  await mode('bar');
  showBar();
  backFromPanel();
}));

// F10-4: Save and stop run asks first: "Stop the run? 3 steps not run yet become Blocked."
function showStopConfirm() {
  const s = currentStep();
  const i = run.steps.findIndex((x) => x.id === s?.id);
  const left = run.steps.filter((x, k) => k > i && x.status === 'notRun').length;
  $('panel-stop-q').textContent = left
    ? `Stop the run? ${plural(left, 'step')} not run yet ${left === 1 ? 'becomes' : 'become'} Blocked.`
    : 'Stop the run? Testing ends here.';
  $('panel-acts').hidden = true;
  $('panel-stop-confirm').hidden = false;
  $('panel-stop-no').focus();
}
function hideStopConfirm() {
  $('panel-stop-confirm').hidden = true;
  $('panel-acts').hidden = false;
  $('panel-stop').focus();
}
$('panel-stop').addEventListener('click', panelAct(async () => {
  if (panelSavedFor === null && panelMissing()) return;
  showStopConfirm();
}));
$('panel-stop-no').addEventListener('click', () => { if (!panelBusy) hideStopConfirm(); });
// F10-11: the step is saved first; when the stop then fails, the message says the step
// was saved, and Stop run tries only the stop again (no second save).
$('panel-stop-yes').addEventListener('click', panelAct(async () => {
  const s = currentStep();
  if (panelSavedFor !== s.id) {
    await savePanelStatus(false);
    panelSavedFor = s.id;
  }
  try {
    run = await invoke('run_stop', { fromFailAt: s.number });
  } catch (e) {
    throw new Error(`Saved as Fail, but the run did not stop: ${errText(e).replace(/\.$/, '')}. Choose Stop run to try again.`);
  }
  panelSavedFor = null;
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
  if (run.busy) $('review-msg').textContent = BUSY_TEXT; // show() clears messages; the busy note belongs to arrival
  const before = jiraKey(currentSettings());
  fetchSettings().then((st) => {
    if (current !== 'review') return;
    renderReviewJira();
    if (jiraKey(st) !== before && !editing && !deleting && !addingAfter) renderReview(); // bug buttons follow Jira state
  });
}
const jiraKey = (st) => `${!!st?.useJira}/${!!st?.jiraHasToken}`;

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
    // F18-8: Done says how the upload ended.
    onDone: (res) => {
      if (res?.status === 'uploaded' || res?.status === 'uploadedLocalFail') {
        $('done-sub').textContent = `Saved on this computer and uploaded to ${res.issueKey}.`;
        $('done-jira').textContent = 'Upload again';
      } else if (res?.status === 'queued') {
        $('done-sub').textContent = 'Saved on this computer. Not uploaded yet: it waits under Recent runs on Home.';
      } else if (res?.status === 'cancelled') {
        $('done-sub').textContent = 'Saved on this computer. The upload was stopped.';
      }
    },
  });
});
// F18-9: an expired token sends the tester straight to Jira settings.
$('done-jira-settings').addEventListener('click', () => openSettings('jira'));
$('review-jira-settings').addEventListener('click', () => openSettings('jira'));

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
  b.textContent = `Overall result: ${o.label}${run.overrideResult ? ' (set in Review)' : ''}`;
  renderOverall();
  // F13 P2-7: a change that moves the overall result is said once (not a live banner).
  if (lastOverall.runId === run.runId && lastOverall.value && lastOverall.value !== run.overall) {
    $('review-live').textContent = `Overall result now ${o.label}.`;
  }
  lastOverall = { runId: run.runId, value: run.overall };
  showNotice();
  const exported = run.exportedVersion != null;
  // K-R3 copy e6.edited.
  $('review-exported').hidden = !(exported && (run.changedSinceExport || run.editedSinceExport));
  $('review-exported').textContent = exported ? 'Changed since the last export. Export again to update the report.' : '';
  // E14: while this run uploads or exports, edits are refused; say so up front.
  if (run.busy) {
    $('review-msg').textContent = BUSY_TEXT;
    watchBusy();
  } else if ($('review-msg').textContent === BUSY_TEXT) $('review-msg').textContent = '';
  $('export').textContent = exported ? 'Export again' : 'Export report';
  renderReviewJira();
  // U2 / K-R3 UX 7: always a way back, so an old run never forces Continue or Export.
  $('review-back').hidden = false;
  $('review-back').textContent = run.state === 'active' ? '← Back to run' : '← Home';
  $('review-continue').title = run.state === 'active' ? 'Back to the capture bar' : 'Reopen this run and keep capturing';
  // F16-6 / P2-3: Retest only from an ended run that has a Fail or Blocked step.
  $('review-retest').hidden = !canRetest();
  renderRetestOf($('review-retest-of'));
  const reopened = run.reopenedAt ?? [];
  $('review-reopened').hidden = !reopened.length;
  $('review-reopened').textContent = reopened.map((t) => `Reopened at ${t}.`).join(' ');
  $('export-confirm').hidden = true;
  $('export-evidence').hidden = true;

  $('export-trash').hidden = true;
  renderRemoved();
  renderAgentReview();
  syncEditing();

  thumbObserver?.disconnect();

  const list = $('review-steps');
  if (!run.steps.length) {
    list.replaceChildren(el('li', 'card pad hint', 'No steps captured.'));
    return;
  }
  list.replaceChildren(...run.steps.flatMap((st) => [stepCard(st), addSlot(st)]));
  // F13-7: while the run uploads or exports, every edit control is off and says why.
  if (run.busy) {
    for (const c of list.querySelectorAll('button, input, textarea, select')) {
      if (c.classList.contains('thumb-btn')) continue;
      c.disabled = true;
      c.setAttribute('aria-describedby', 'review-msg');
    }
  }
  if (focusSel) (list.querySelector(focusSel) ?? document.querySelector(`#review ${focusSel}`))?.focus();
}

// ----- overall result: why, counts, the change in Review, the override (F09-10, F13-5, F13-14) -----

let lastOverall = { runId: null, value: null };
const capital = (w) => (w ? w[0].toUpperCase() + w.slice(1) : '');
function renderOverall() {
  const steps = run.steps;
  const box = $('review-why');
  const rule = run.overallRule ?? run.overall;
  const first = (st) => steps.find((x) => x.status === st);
  const notRun = steps.filter((x) => x.status === 'notRun').length;
  box.replaceChildren();
  if (steps.length) {
    const lead = rule === 'failed' && first('fail') ? `Step ${first('fail').number} failed`
      : rule === 'blocked' && first('blocked') ? `Step ${first('blocked').number} is blocked`
        : rule === 'incomplete' ? (notRun ? `${plural(notRun, 'step')} not run` : 'No step passed')
          : 'Every step passed or was skipped';
    box.append(el('span', null, lead));
    for (const st of ['pass', 'fail', 'blocked', 'skipped', 'notRun']) {
      const n = steps.filter((x) => x.status === st).length;
      if (!n) continue;
      const to = first(st);
      box.append(' · ', button(`${n} ${STATUS[st].label}`, 'link count-link', () => focusStep(to),
        `${n} ${STATUS[st].label}: go to step ${to.number}`));
    }
    if (run.overrideResult) {
      box.append(el('p', 'hint override-line', `You set the result to ${capital(run.overrideResult)}: ${run.overrideReason}. The steps say ${capital(rule)}.`));
    }
  }
  box.hidden = !steps.length;
  // F13 P2-6: the result at the end of the run versus now.
  const ended = run.state === 'ended';
  const atEnd = run.overallAtEnd;
  const changed = ended && atEnd && atEnd !== run.overall;
  $('review-overall-changed').hidden = !changed;
  $('review-overall-changed').textContent = changed ? `Overall result changed in Review: ${capital(atEnd)} → ${capital(run.overall)}.` : '';
  $('review-override-note').hidden = !run.overrideNotice;
  $('review-override-note').textContent = run.overrideNotice ?? '';
  $('override-row').hidden = !ended || !steps.length || !$('override-form').hidden;
  $('override-clear').hidden = !run.overrideResult;
  for (const id of ['override-open', 'override-clear']) {
    $(id).disabled = !!run.busy;
    if (run.busy) $(id).setAttribute('aria-describedby', 'review-msg'); else $(id).removeAttribute('aria-describedby');
  }
}

function focusStep(s) {
  const card = s && document.querySelector(`#review-steps [data-step="${CSS.escape(s.id)}"]`);
  if (!card) return;
  card.scrollIntoView({ block: 'center' });
  card.querySelector('.status-menu')?.focus();
}

function openOverride() {
  $('override-row').hidden = true;
  $('override-form').hidden = false;
  $('override-rule').textContent = capital(run.overallRule ?? run.overall);
  $('override-result').value = run.overrideResult ?? (run.overall === 'passed' ? 'failed' : 'passed');
  $('override-reason').value = run.overrideReason ?? '';
  $('override-error').textContent = '';
  $('override-reason').removeAttribute('aria-invalid');
  $('override-result').focus();
}
function closeOverride(focus = true) {
  $('override-form').hidden = true;
  renderOverall();
  if (focus) $('override-open').focus();
}
$('override-open').addEventListener('click', openOverride);
$('override-cancel').addEventListener('click', () => closeOverride());
onEsc($('override-form'), () => closeOverride());
$('override-reason').addEventListener('input', () => { $('override-error').textContent = ''; $('override-reason').removeAttribute('aria-invalid'); });
$('override-form').addEventListener('submit', act(async (ev) => {
  ev.preventDefault();
  const reason = $('override-reason').value.trim();
  if (!reason) {
    $('override-error').textContent = 'Say why you are setting the overall result.';
    $('override-reason').setAttribute('aria-invalid', 'true');
    $('override-reason').focus();
    return;
  }
  try {
    run = await invoke('run_override', { result: $('override-result').value, reason });
  } catch (e) {
    $('override-error').textContent = String(e?.message ?? e);
    $('override-result').focus();
    return;
  }
  $('override-form').hidden = true;
  renderReview('#override-open');
}));
$('override-clear').addEventListener('click', act(async () => {
  run = await invoke('run_override', { result: null, reason: '' });
  renderReview('#override-open');
}));

function shortUrl(url) {
  try { const u = new URL(url); return u.pathname + (u.search ? '?…' : ''); } catch { return url; }
}

const cardSel = (s, cls) => `[data-step="${CSS.escape(s.id)}"] ${cls}`;

function stepCard(s) {
  const li = el('li', 'card pad stepcard');
  li.dataset.step = s.id;
  // F13-5 / EC-5.02: a step with no result stands out.
  if (s.status === 'notRun') li.classList.add('notrun');
  const head = el('div', 'stephead');
  const isEditingName = editing && editing.stepId === s.id && editing.kind === 'name';

  if (isEditingName) {
    head.append(nameForm(s));
  } else {
    const h = el('h2', 'steptext');
    // F04-1: an unnamed Quick-run step reads "Step N".
    h.append(el('span', 'num', `${s.number}.`), document.createTextNode(' '), el('span', s.text ? null : 'unnamed', s.text || `Step ${s.number}`));
    const pen = button('✎', 'icon edit-text', () => { editing = { stepId: s.id, kind: 'name' }; renderReview(cardSel(s, '.name-input')); },
      `Edit step ${s.number} name`);
    pen.title = 'Edit name';
    const only = run.steps.length <= 1;
    const del = trashButton('del-step', `Delete step ${s.number}`, false, only ? 'A run needs at least one step' : 'Delete step', () => {
      if (only) return;
      if (!s.images.length && !(s.bugs ?? []).length) { deleteStep(s).catch(showError); return; }
      deleting = s.id;
      editing = null;
      renderReview(cardSel(s, '.del-confirm .btn:not(.danger-fill)'));
    });
    head.append(h, pen, del);
    if (only) {
      // F13-8: still focusable, with the reason in text.
      del.setAttribute('aria-disabled', 'true');
      const why = el('span', 'hint only-why', 'A run needs at least one step.');
      why.id = `onlywhy-${s.id}`;
      del.setAttribute('aria-describedby', why.id);
      head.append(why);
    }
  }
  head.append(statusMenu(s));
  const agActs = agentActs(s);
  if (agActs) head.append(agActs);
  li.append(head);
  if (deleting === s.id) li.append(deleteConfirm(s));

  const tags = [];
  if (s.editedInReview) tags.push(el('span', 'tag', 'Edited in review'));
  tags.push(...agentTags(s));
  // F13-5: a result with no screenshot is easy to miss.
  if (['pass', 'fail', 'blocked'].includes(s.status) && !s.images.length) tags.push(el('span', 'tag warn-tag', 'No screenshot'));
  if (tags.length) { const row = el('div', 'tags'); row.append(...tags); li.append(row); }
  if (s.status === 'notRun') li.append(el('p', 'hint notrun-hint', 'Not run: no result yet. Choose one with the status menu, or Continue testing.'));

  const isEditingStatus = editing && editing.stepId === s.id && editing.kind === 'status';
  if (isEditingStatus) {
    li.append(statusForm(s, editing.status));
  } else {
    if (s.expected) li.append(el('p', 'line', `Expected: ${s.expected}`));
    // L-D2 should-fix 5: what an AI app wrote is marked.
    if (s.noteBy && (s.actual || s.reason || s.note)) li.append(el('p', 'hint ag-note-by', `Note from AI app ${clientText(s.noteBy)}`));
    // P5: the note an AI app wrote with its result (StepView.note), shown as text.
    if (s.note) li.append(el('p', 'line ag-note', `Note: ${s.note}`));
    if (s.actual) li.append(el('p', 'line', `Actual: ${s.actual}`));
    if (s.status === 'fail' && s.severity) li.append(el('p', 'line sev-line', `Severity: ${SEV_WORD[s.severity] ?? s.severity}`)); // F10-16
    if (s.status === 'blocked' && s.blockedCategory) li.append(el('p', 'line', `Reason: ${CATEGORY[s.blockedCategory] ?? s.blockedCategory}`));
    if (s.reason) li.append(el('p', 'line', `Reason: ${s.reason}`));
  }
  if (s.attempts > 1) li.append(el('p', 'hint', `Attempts: ${s.attempts}`));
  const bugs = bugsLine(s, run.runId, () => renderReview(cardSel(s, '.status-menu')));
  if (bugs) li.append(bugs);
  if (!isEditingStatus) li.append(...reviewBugActs(s));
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
  // F13 P2-3: the wording before the rename stays readable.
  if (s.nameEdited) li.append(el('p', 'hint', s.originalText ? `Name edited in review (was: ${s.originalText}).` : 'Name edited in review.'));
  // F09 P2-1 / F13-2 / P2-2: every result change with the old text and the reason.
  for (const c of s.changes ?? []) li.append(el('p', 'hint change-line', changeLine(c)));

  const thumbs = el('ul', 'thumbs');
  if (!s.images.length) thumbs.append(el('li', 'hint', 'No images for this step.'));
  s.images.forEach((img, k) => {
    const t = el('li', 'thumb');
    // F13-3: click or Enter opens the full-size viewer.
    const open = button(null, 'thumb-btn', () => openViewer(viewerList(), img.evidenceId, open), `Open ${img.fig} full size`);
    open.dataset.view = img.evidenceId;
    const im = el('img');
    // D4 / FD-16: an AI app's capture says so in its caption and alt text.
    const capText = img.byAgent ? `${img.caption} · captured by AI app ${clientText(img.byAgent)}` : img.caption;
    im.alt = capText;
    im.width = 160;
    im.height = 100;
    im.loading = 'lazy';
    im.dataset.evidence = img.evidenceId;
    open.append(im);
    const cap = el('span', 'hint', capText);
    // E6: no confirm; an 8 s Undo toast, and Restore under "Removed" for as long as the run exists.
    const rm = button('Remove', 'btn small', act(async () => {
      run = await invoke('evidence_remove', { evidenceId: img.evidenceId });
      // F13-4: focus stays in the card: the next image's Remove, else the one before, else the status menu.
      const st = run.steps.find((x) => x.id === s.id);
      const next = st?.images[Math.min(k, (st?.images.length ?? 0) - 1)];
      renderReview(next ? `[data-ev="${CSS.escape(next.evidenceId)}"]` : cardSel(s, '.status-menu'));
      undoToast(`Removed ${img.fig}`, `Undo: restore ${img.fig}`, () => restore('image', img.evidenceId));
      $('review-live').textContent = `${img.fig} removed. Undo with Restore in Removed.`; // worded apart from the toast so the two never read as one
    }), `Remove ${img.fig}`);
    rm.dataset.ev = img.evidenceId;
    t.append(open, cap, rm);
    thumbs.append(t);
    const src = cachedThumb(img.evidenceId);
    if (src) im.src = src;
    else if (thumbObserver) thumbObserver.observe(im); else loadThumb(im);
  });
  li.append(thumbs);
  const earlier = earlierRefs(s);
  if (earlier) li.append(earlier);
  return li;
}

// "Changed during run: Fail → Pass, 14:32 (was: Cart stays 0)." /
// "Changed in review: Fail → Pass, 14:40 (was: …; reason: …)."
function changeLine(c) {
  const lab = (x) => STATUS[x]?.label ?? x;
  const trim = (t) => String(t ?? '').trim().replace(/[.。]+$/, ''); // the line adds its own punctuation
  const extra = [c.was ? `was: ${trim(c.was)}` : '', c.reason ? `reason: ${trim(c.reason)}` : ''].filter(Boolean).join('; ');
  return `${c.source === 'run' ? 'Changed during run' : 'Changed in review'}: ${lab(c.from)} → ${lab(c.to)}, ${c.at}${extra ? ` (${extra})` : ''}.`;
}

// F16 P2-1: a Quick-run retest shows each step's earlier screenshots as references only.
function earlierRefs(s) {
  const e = run.quick ? earlierOf(s.number) : null;
  if (!e?.images?.length) return null;
  const box = el('div', 'earlier');
  box.append(el('p', 'hint', `Earlier run (reference only, not in this report): ${STATUS[e.status]?.label ?? e.status}`));
  const ul = el('ul', 'thumbs');
  for (const im of e.images) {
    const li = el('li', 'thumb');
    const open = button(null, 'thumb-btn', () => openViewer(e.images.map((x) => ({ ...x, earlier: true })), im.evidenceId, open), `Open earlier ${im.fig} full size`);
    open.dataset.view = `earlier-${im.evidenceId}`;
    const img = el('img');
    img.alt = `Earlier run ${im.fig}`;
    img.width = 160;
    img.height = 100;
    img.dataset.evidence = im.evidenceId;
    open.append(img);
    li.append(open, el('span', 'hint', `Earlier ${im.fig}`));
    ul.append(li);
    loadThumb(img);
  }
  box.append(ul);
  return box;
}

// ----- bugs on a Review step (K4, K-R3 rule 10, UX 10) -----

function reviewBugActs(s) {
  const e = bugEntry(s, currentSettings());
  // F19-6: one note with a way to set Jira up, on the first failed or blocked step only.
  if (e.off) {
    const first = run.steps.find((x) => bugEntry(x, currentSettings()).off);
    if (first && first.id !== s.id) return [];
    const p = el('p', 'hint jira-off', BUG_TEXT.jiraoff);
    p.append(' ', button('Set up Jira', 'btn small', () => openSettings('jira'), 'Set up Jira in Settings'));
    return [p];
  }
  if (!e.show) return [];
  const row = el('div', 'actions bug-acts');
  // The card is drawn again on close, so focus goes back to the same button on the new card.
  const opts = (b, cls) => ({ runId: run.runId, stepId: s.id, number: s.number, opener: b, onClose: () => { if (current === 'review') renderReview(cardSel(s, cls)); } });
  const log = button('Log bug in Jira', 'btn small log-bug', () => openLogBug(opts(log, '.log-bug')), `Log bug in Jira for step ${s.number}`);
  const link = button('Link existing bug', 'btn small link-bug', () => openLinkBug(opts(link, '.link-bug')), `Link existing bug to step ${s.number}`);
  // A redraw while bugs.js loads finds the same button again (openLazy).
  log.dataset.focusKey = `log-bug-${s.id}`;
  link.dataset.focusKey = `link-bug-${s.id}`;
  row.append(log, link);
  if (e.reason) {
    log.disabled = true;
    link.disabled = true;
    const why = el('span', 'hint', e.reason);
    why.id = `bugwhy-${s.id}`;
    log.setAttribute('aria-describedby', why.id);
    link.setAttribute('aria-describedby', why.id);
    row.append(why);
  }
  return [row];
}

// ----- Removed (N) and Undo (E6, K-R2 8, K-R3 UX 6) -----

function undoToast(text, aria, fn) {
  toast(text, 8000, { label: 'Undo', kind: 'review', aria, fn });
}

async function restore(kind, id) {
  try {
    run = await invoke(kind === 'image' ? 'evidence_restore' : 'step_restore', kind === 'image' ? { evidenceId: id } : { stepId: id });
    // Focus goes to what came back: the step's status menu, or the image's own Remove button.
    if (current === 'review') renderReview(kind === 'step' ? cardSel({ id }, '.status-menu') : `[data-ev="${CSS.escape(id)}"]`);
    toast(kind === 'image' ? 'Image restored' : 'Step restored', 3000);
  } catch (e) { showError(e); }
}

function renderRemoved() {
  const list = run.removed ?? [];
  $('review-removed').hidden = !list.length;
  $('removed-h').textContent = `Removed (${list.length})`;
  $('removed-h').tabIndex = -1;
  $('removed-list').replaceChildren(...list.map((r) => {
    const li = el('li', 'item');
    // F13-13: an image row shows a small picture of what Restore brings back.
    if (r.kind === 'image') {
      const im = el('img', 'removed-thumb');
      im.alt = '';
      im.dataset.evidence = r.id;
      const src = cachedThumb(r.id);
      if (src) im.src = src; else thumb(r.id).then((s) => { if (s) im.src = s; else im.remove(); }, () => im.remove());
      li.append(im);
    }
    li.append(el('span', 'grow', r.label), el('span', 'hint', r.at ?? ''));
    li.append(button('Restore', 'btn small', act(() => restore(r.kind, r.id)), `Restore ${r.label}`));
    return li;
  }));
}

// ----- delete a step (spec F2, K-R3 UX 11): confirm only when it has images or bugs, else Undo -----

let deleting = null; // stepId with the confirm open

async function deleteStep(s, focusIdx) {
  const idx = focusIdx ?? run.steps.findIndex((x) => x.id === s.id);
  run = await invoke('step_delete', { stepId: s.id });
  deleting = null;
  const next = run.steps[Math.min(idx, run.steps.length - 1)];
  renderReview(next ? cardSel(next, '.del-step') : null);
  undoToast(`Step ${s.number} deleted`, `Undo: restore step ${s.number}`, () => restore('step', s.id));
}

function deleteConfirm(s) {
  const box = el('div', 'del-confirm');
  box.setAttribute('role', 'group');
  const n = s.images.length;
  const bugs = (s.bugs ?? []).filter((b) => !b.queued).map((b) => b.key);
  const queued = (s.bugs ?? []).filter((b) => b.queued).length;
  const parts = [n ? `its ${plural(n, 'screenshot')}` : '', bugs.length ? `its ${bugs.length === 1 ? 'bug' : 'bugs'} ${bugs.join(', ')}` : '',
    queued ? `its ${queued === 1 ? 'queued bug' : `${queued} queued bugs`}` : ''].filter(Boolean);
  const what = parts.length > 1 ? `, ${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}` : parts.length ? ` and ${parts[0]}` : '';
  const q = el('p', 'q', `Delete step ${s.number}${what} from this run?${bugs.length ? ' The bugs stay in Jira.' : ''}`);
  q.id = `delq-${s.id}`;
  box.setAttribute('aria-labelledby', q.id);
  const err = cardError();
  const no = button('Cancel', 'btn small', () => { deleting = null; renderReview(cardSel(s, '.del-step')); });
  const yes = button('Delete', 'btn small danger-fill', () => busyTry(yes, err, () => deleteStep(s)));
  onEsc(box, () => no.click());
  const row = el('div', 'actions');
  row.append(yes, no);
  box.append(q, row, err);
  return box;
}

// ----- name edit -----

/**
 * Review's one-line step text forms (name edit, add a step after): Esc and Cancel, the empty and
 * length checks, then `submit(text)` → an async action run with Save busy, or null (nothing to do).
 */
function stepTextForm(formCls, input, okLabel, okFirst, { empty, cancel, submit }) {
  const f = el('form', formCls);
  const err = cardError();
  const ok = el('button', 'btn small primary', okLabel);
  ok.type = 'submit';
  const no = button('Cancel', 'btn small', cancel);
  onEsc(input, cancel);
  input.addEventListener('input', () => { err.textContent = ''; });
  f.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const text = input.value.trim();
    const msg = empty(text) || cnt.check();
    if (msg) { err.textContent = msg; input.focus(); return; }
    const action = submit(text);
    if (action) busyTry(ok, err, action);
  });
  const row = el('div', 'actions');
  row.append(input, ...(okFirst ? [ok, no] : [no, ok]));
  f.append(row, err);
  const cnt = counter(input, 'stepText', 'Step text', row);
  return f;
}

function nameForm(s) {
  const input = el('input', 'name-input');
  input.value = s.text;
  input.dir = 'auto';
  input.setAttribute('aria-label', `Step ${s.number} name`);
  input.id = `name-${s.id}`;
  return stepTextForm('nameform grow', input, 'Save', true, {
    empty: (text) => (text ? '' : 'The step name cannot be empty.'),
    cancel: () => closeEdit(s, '.edit-text'),
    submit: (text) => {
      if (text === s.text) { closeEdit(s, '.edit-text'); return null; }
      return async () => {
        run = await invoke('step_edit', { stepId: s.id, text });
        closeEdit(s, '.edit-text');
      };
    },
  });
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

// F13-2 / P2-5: leaving Fail, Blocked or Not run for Pass needs a reason (a Skipped reason
// counts as one). P2-1: choosing the status the step already has changes nothing.
const NEEDS_REASON = ['fail', 'blocked', 'notRun'];
async function chooseStatus(s, st) {
  closeStatusMenu(false);
  if (st === 'pass' && s.status === 'pass') {
    document.querySelector(cardSel(s, '.status-menu'))?.focus();
    return;
  }
  if (st === 'pass' && NEEDS_REASON.includes(s.status)) {
    editing = { stepId: s.id, kind: 'status', status: 'pass' };
    renderReview(cardSel(s, '.edit-status textarea'));
    return;
  }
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
  if (st === 'pass') return passReasonForm(s);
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
  // U3: a draft for this step and status comes back here too.
  const d = s.draft && s.draft.status === st ? s.draft : null;
  if (d) {
    ta.value = d.text ?? '';
    if (sel && d.category) sel.value = d.category;
  }
  ta.id = `status-${s.id}`;
  l2.append(ta);
  f.append(l2);
  const cnt = counter(ta, st === 'skipped' ? 'reason' : 'actual', st === 'skipped' ? 'Reason' : 'Actual result');
  const dr = draftSaver(s.id, st, () => ({ text: ta.value, category: sel?.value ?? '' }), (d) => { s.draft = d; });
  const keep = dr.keep;
  ta.addEventListener('input', dr.queue);
  sel?.addEventListener('change', dr.queue);
  const err = cardError();
  err.id = `status-err-${s.id}`;
  const save = el('button', 'btn small primary', `Save as ${label}`);
  save.type = 'submit';
  const cancel = button('Cancel', 'btn small', () => { keep(); closeEdit(s, '.status-menu'); });
  const row = el('div', 'actions end');
  row.append(cancel, save);
  f.append(err, row);
  onEsc(f, () => { keep(); closeEdit(s, '.status-menu'); });
  f.addEventListener('input', () => { err.textContent = ''; for (const x of [ta, sel]) x?.removeAttribute('aria-invalid'); });
  // F13-6: the error names its field (aria-invalid + aria-describedby) and focus goes there.
  const fieldError = (field, text) => {
    err.textContent = text;
    field.setAttribute('aria-invalid', 'true');
    field.setAttribute('aria-describedby', err.id);
    field.focus();
  };
  f.addEventListener('submit', (ev) => {
    ev.preventDefault();
    dr.stop();
    const long = cnt.check();
    if (long) { fieldError(ta, long); return; }
    if (st !== 'skipped' && !ta.value.trim()) { fieldError(ta, `${label} needs an actual result.`); return; }
    if (st === 'skipped' && !ta.value.trim()) { fieldError(ta, 'Skipped needs a reason.'); return; }
    if (sel && !sel.value) { fieldError(sel, 'Blocked needs a reason category.'); return; }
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

// F13-9: a missing image file shows a placeholder in its box, not a page error.
function loadThumb(im) {
  thumb(im.dataset.evidence).then((src) => { if (src) im.src = src; else missingThumb(im); }, () => missingThumb(im));
}
function missingThumb(im) {
  if (!im.isConnected) return;
  const ph = el('span', 'thumb-missing', 'Image file missing');
  ph.title = im.alt;
  im.replaceWith(ph);
}

// F13-2: Fail, Blocked or Not run → Pass in Review, with the reason that goes into the report.
function passReasonForm(s) {
  const f = el('form', 'edit-status stack');
  f.setAttribute('aria-label', `Mark step ${s.number} Pass`);
  const was = STATUS[s.status]?.label ?? s.status;
  const l = el('label', 'f', `Why is step ${s.number} Pass now? (required)`);
  const ta = el('textarea');
  ta.rows = 2;
  ta.dir = 'auto';
  ta.id = `status-${s.id}`;
  ta.placeholder = s.status === 'notRun' ? 'e.g. Checked by hand on the staging site' : 'e.g. Retested after the fix in build 2.14.1';
  l.append(ta);
  const help = el('p', 'hint', `It was ${was}${s.actual ? ` ("${s.actual}")` : ''}. The old result and your reason stay in the step history and the report.`);
  const err = cardError();
  err.id = `status-err-${s.id}`;
  ta.setAttribute('aria-describedby', err.id);
  const cnt = counter(ta, 'reason', 'Reason');
  const save = el('button', 'btn small primary', 'Save as Pass');
  save.type = 'submit';
  const cancel = button('Cancel', 'btn small', () => closeEdit(s, '.status-menu'));
  const row = el('div', 'actions end');
  row.append(cancel, save);
  f.append(l, help, err, row);
  onEsc(f, () => closeEdit(s, '.status-menu'));
  ta.addEventListener('input', () => { err.textContent = ''; ta.removeAttribute('aria-invalid'); });
  f.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const why = ta.value.trim();
    const long = cnt.check();
    const msg = long || (why ? '' : 'Say why the result changed.');
    if (msg) { err.textContent = msg; ta.setAttribute('aria-invalid', 'true'); ta.focus(); return; }
    busyTry(save, err, async () => {
      run = await invoke('review_set_status', { stepId: s.id, status: 'pass', reviewReason: why });
      closeEdit(s, '.status-menu');
    });
  });
  return f;
}

// U2: "← Back to run" while the run is active, else "← Home".
$('review-back').addEventListener('click', act(async () => {
  if (run && run.state === 'active') {
    await mode('bar');
    showBar();
    return;
  }
  await invoke('go_home');
  run = null;
  await goHomeScreen();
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
  const input = el('input');
  input.dir = 'auto';
  input.placeholder = run.quick ? 'What are you checking? (optional)' : 'What does the new step do?';
  input.setAttribute('aria-label', `New step after step ${s.number}`);
  input.id = `add-${s.id}`;
  li.append(stepTextForm('add-form', input, 'Add and capture', false, {
    empty: (text) => (!text && !run.quick ? 'Type what the step does.' : ''),
    cancel: () => closeAdd(s),
    // run_add_step reopens an ended run itself, so no extra empty step appears.
    submit: (text) => async () => {
      run = await invoke('run_add_step', { text, afterStepId: s.id });
      addingAfter = null;
      await toBar();
    },
  }));
  return li;
}

function closeAdd(s) {
  addingAfter = null;
  renderReview(`[data-after="${CSS.escape(s.id)}"] .add-after`);
}

// ---------- export and done ----------

// F14-3: while the report is written (export_run, or the trash answer), Review is locked:
// the header buttons are off and the cards are inert, so nothing can block on the engine.
function setExporting(on) {
  for (const id of ['review-back', 'review-continue', 'review-retest', 'review-jira', 'override-open', 'override-clear']) {
    const b = $(id);
    if (on) { b.dataset.wasDisabled = String(b.disabled); b.disabled = true; } else if (b.dataset.wasDisabled !== undefined) { b.disabled = b.dataset.wasDisabled === 'true'; delete b.dataset.wasDisabled; }
  }
  for (const id of ['review-steps', 'review-removed', 'override-form']) $(id).inert = on;
  if (on) $('review').setAttribute('aria-busy', 'true'); else $('review').removeAttribute('aria-busy');
}

// The export-confirm row asks about Not run steps, then (section L, FD-24) about results from AI apps.
let confirmAsk = { kind: 'notRun', notRun: false };
async function doExport(confirmNotRun, confirmAgents = false) {
  $('export').disabled = true;
  $('review-msg').textContent = 'Exporting…';
  setExporting(true);
  let asking = false;
  try {
    const r = await invoke('export_run', { confirmNotRun, confirmAgents });
    $('review-msg').textContent = '';
    if (r.needsConfirm) {
      const n = r.needsConfirm.notRun;
      confirmAsk = { kind: 'notRun', notRun: confirmNotRun };
      $('confirm-text').textContent = `${n} ${n === 1 ? 'step is' : 'steps are'} Not run. Export anyway?`;
      $('confirm-cancel').textContent = 'Cancel';
      $('export-confirm').hidden = false;
      $('confirm-ok').focus();
      return;
    }
    if (r.needsAgentConfirm > 0) {
      const n = r.needsAgentConfirm;
      confirmAsk = { kind: 'agents', notRun: confirmNotRun };
      $('confirm-text').textContent = `${n} ${n === 1 ? 'result' : 'results'} from AI apps ${n === 1 ? 'is' : 'are'} not confirmed. The report will mark ${n === 1 ? 'it' : 'them'} "not confirmed".`;
      $('confirm-cancel').textContent = 'Back to review';
      $('export-confirm').hidden = false;
      $('confirm-cancel').focus(); // the tester checks first; Export anyway is one Tab away
      return;
    }
    if (r.trashPrompt) { asking = true; askTrash(r); return; }
    showDone(r);
  } catch (e) {
    $('review-msg').textContent = '';
    throw e;
  } finally {
    $('export').disabled = asking;
    if (!asking) setExporting(false);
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
// E3 (K-R3 copy e3.prompt / e3.notrash): older reports still show a removed
// screenshot. Answered inside export, before the manifest is hashed.
let trashExport = null;
function askTrash(r) {
  trashExport = r;
  const { count, hasTrash } = r.trashPrompt;
  $('trash-text').textContent = hasTrash
    ? `${count} older ${count === 1 ? 'report here still shows' : 'reports here still show'} a screenshot you removed. Move ${count === 1 ? 'it' : 'them'} to the Trash?`
    : `This drive has no Trash. Delete the ${count} older ${count === 1 ? 'report' : 'reports'} for good?`;
  $('trash-ok').textContent = hasTrash ? 'Move to Trash' : 'Delete';
  $('trash-ok').classList.toggle('danger-fill', !hasTrash);
  $('trash-ok').classList.toggle('primary', hasTrash);
  $('export-trash').hidden = false;
  // F14-5: with no Trash the red Delete is permanent, so Keep has the focus.
  (hasTrash ? $('trash-ok') : $('trash-keep')).focus();
}
async function answerTrash(choice) {
  const r = trashExport;
  if (!r) return;
  $('review-msg').textContent = 'Exporting…';
  try {
    const out = await invoke('export_trash_answer', { exportId: r.exportId ?? r.trashPrompt.exportId, choice });
    trashExport = null;
    $('export-trash').hidden = true;
    $('review-msg').textContent = '';
    showDone(out);
  } catch (e) {
    $('review-msg').textContent = '';
    throw e;
  } finally {
    if (!trashExport) { setExporting(false); $('export').disabled = false; }
  }
}
$('trash-ok').addEventListener('click', act(() => answerTrash(trashExport?.trashPrompt?.hasTrash === false ? 'delete' : 'trash')));
$('trash-keep').addEventListener('click', act(() => answerTrash('keep')));
onEsc($('export-trash'), () => $('trash-keep').click());

$('evidence-ok').addEventListener('click', act(() => { $('export-evidence').hidden = true; return doExport(false); }));
$('evidence-back').addEventListener('click', () => { $('export-evidence').hidden = true; $('export').focus(); });
$('confirm-ok').addEventListener('click', act(() => {
  $('export-confirm').hidden = true;
  return confirmAsk.kind === 'agents' ? doExport(confirmAsk.notRun, true) : doExport(true);
}));
$('confirm-cancel').addEventListener('click', () => {
  $('export-confirm').hidden = true;
  // Back to review: to the first result still to confirm.
  const first = confirmAsk.kind === 'agents' && $('review-steps').querySelector('.ag-confirm');
  (first || $('export')).focus();
});

function showDone(r) {
  const o = OVERALL[r.overall] ?? OVERALL.incomplete;
  const c = $('done-chip');
  c.className = `chip ${o.cls}`;
  c.textContent = `Overall: ${o.label}`;
  $('done-version').textContent = r.version > 1 ? `Version ${r.version}` : '';
  // U5: the label follows the real format.
  const st = currentSettings();
  const fmt = r.labels?.report ?? (st?.formatDocx && st?.formatPdf ? 'Word and PDF' : st?.formatPdf ? 'PDF' : st?.formatDocx ? 'Word' : '');
  $('done-report-label').textContent = fmt ? `Report (${fmt})` : 'Report';
  // F14-7: both file names, and one Open button per file.
  doneOut = r;
  const hasNames = typeof r.pdfName === 'string' || typeof r.docxName === 'string';
  const names = hasNames ? [r.docxName, r.pdfName].filter(Boolean) : [r.reportName];
  $('done-report').replaceChildren(...names.flatMap((n, i) => (i ? [el('br'), el('span', null, n)] : [el('span', null, n)])));
  $('done-folder').textContent = r.folder;
  $('open-report').textContent = hasNames ? 'Open PDF' : 'Open report';
  $('open-report').hidden = hasNames && !r.pdfName;
  $('open-word').hidden = !(hasNames && r.docxName);
  $('open-report').classList.toggle('primary', !$('open-report').hidden);
  $('open-word').classList.toggle('primary', $('open-report').hidden);
  // F14-8 / P2-1 (K1 pdf.glyph): one plain line, where it happens in ranges ("cover; steps 1–3").
  const warn = [r.warning, glyphLine(r)].filter(Boolean).join(' ');
  $('done-warning').hidden = !warn;
  $('done-warning').textContent = warn;
  const retest = canRetest() && (r.overall === 'failed' || r.overall === 'blocked' || !!run);
  $('retest').hidden = !retest;
  $('retest-hint').hidden = !retest;
  $('retest-hint').textContent = `Starts a new run of all ${plural(run?.steps.length ?? 0, 'step')}, linked to this one. This report stays as it is.`;
  renderRetestOf($('done-retest-of'));
  $('done-sub').textContent = 'Saved on this computer only. Nothing was uploaded.';
  $('done-jira').textContent = 'Upload to Jira';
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
let doneOut = null;
const hasFileNames = () => typeof doneOut?.pdfName === 'string' || typeof doneOut?.docxName === 'string';
$('open-report').addEventListener('click', act(() => invoke('open_output', { what: hasFileNames() ? 'pdf' : 'report' })));
$('open-word').addEventListener('click', act(() => invoke('open_output', { what: 'docx' })));

// "Some text uses characters the PDF can't show; the Word report has them. Where: cover; steps 1–3."
function glyphLine(r) {
  const list = r.glyphNotice ?? [];
  const text = r.glyphWarning ?? (list.length ? 'Some text uses characters the PDF can\'t show and prints "?" for them. The Word report shows them.' : '');
  if (!text) return '';
  const steps = [...new Set(list.map((g) => g.step).filter((n) => n > 0))].sort((a, b) => a - b);
  const ranges = [];
  for (const n of steps) {
    const last = ranges[ranges.length - 1];
    if (last && n === last[1] + 1) last[1] = n; else ranges.push([n, n]);
  }
  const where = [list.some((g) => g.step === 0) ? 'cover' : '',
    ranges.length ? `${steps.length === 1 ? 'step' : 'steps'} ${ranges.map(([a, b]) => (a === b ? `${a}` : `${a}–${b}`)).join(', ')}` : ''].filter(Boolean);
  return where.length ? `${text} Where: ${where.join('; ')}.` : text;
}

// ----- retest (F16): the Build sheet first, then retest_start {build}; Cancel creates nothing -----

// P2-3: only an ended run with a Fail or Blocked step can be retested.
const canRetest = () => !!run && run.state !== 'active' && run.steps.some((x) => x.status === 'fail' || x.status === 'blocked');

let retestOpener = null;
const retestCount = counter($('retest-build'), 'env', 'Build');
function openRetestSheet(opener) {
  retestOpener = opener;
  const n = run?.steps.length ?? 0;
  const what = run && !run.quick && run.caseId ? run.caseId : 'this run';
  $('retest-body').textContent = `A new run of all ${plural(n, 'step')} of ${what}, linked to this one. The tester comes from Settings. This run and its reports stay as they are.`;
  $('retest-build').value = '';
  retestCount.update();
  $('retest-error').textContent = '';
  $('retest-build').removeAttribute('aria-invalid');
  $('retest-go').disabled = false;
  $('retest-modal').hidden = false;
  $('retest-build').focus();
}
function closeRetestSheet() {
  if ($('retest-go').getAttribute('aria-busy') === 'true') return;
  $('retest-modal').hidden = true;
  if (retestOpener?.isConnected) retestOpener.focus();
  retestOpener = null;
}
$('retest').addEventListener('click', () => openRetestSheet($('retest')));
$('review-retest').addEventListener('click', () => openRetestSheet($('review-retest')));
$('retest-cancel').addEventListener('click', closeRetestSheet);
$('retest-modal').addEventListener('pointerdown', (ev) => { if (ev.target === $('retest-modal')) closeRetestSheet(); });
modalKeys($('retest-modal'), closeRetestSheet);
$('retest-build').addEventListener('input', () => { $('retest-error').textContent = ''; $('retest-build').removeAttribute('aria-invalid'); });
$('retest-form').addEventListener('submit', async (ev) => {
  ev.preventDefault();
  const go = $('retest-go');
  if (go.disabled) return;
  const long = retestCount.check();
  if (long) { $('retest-error').textContent = long; $('retest-build').setAttribute('aria-invalid', 'true'); $('retest-build').focus(); return; }
  go.disabled = true;
  go.setAttribute('aria-busy', 'true');
  try {
    run = await invoke('retest_start', { build: $('retest-build').value.trim() });
    retestInfo = null;
    go.removeAttribute('aria-busy');
    $('retest-modal').hidden = true;
    retestOpener = null;
    await mode('bar');
    showBar();
  } catch (e) {
    go.removeAttribute('aria-busy');
    go.disabled = false;
    $('retest-error').textContent = String(e?.message ?? e);
    $('retest-build').focus();
  }
});

// F16-3 / P2-1: what a retest repeats (retest_info), read once per run.
let retestInfo = null; // { forRun, info }
async function loadRetestInfo() {
  if (!run?.retestOf) return null;
  if (retestInfo?.forRun === run.runId) return retestInfo.info;
  const forRun = run.runId;
  let info = null;
  try { info = await invoke('retest_info'); } catch { info = null; }
  retestInfo = { forRun, info };
  return info;
}
const earlierOf = (n) => (retestInfo && run && retestInfo.forRun === run.runId ? retestInfo.info?.steps?.find((x) => x.number === n) ?? null : null);
function retestText(info) {
  if (!info) return 'Retest of an earlier run.';
  if (!info.found) return 'Retest of an earlier run that is no longer on this computer.';
  return `Retest of the run of ${info.startedAt}${info.overall ? ` (${capital(info.overall)})` : ''}.`;
}
function renderRetestOf(node) {
  node.hidden = !run?.retestOf;
  if (!run?.retestOf) return;
  const cached = retestInfo?.forRun === run.runId;
  node.textContent = retestText(cached ? retestInfo.info : null);
  if (cached) return;
  loadRetestInfo().then((info) => {
    if (!node.isConnected || !run) return;
    node.textContent = retestText(info);
    if (current === 'review' && run.quick && !editing && !deleting && !addingAfter) renderReview();
  });
}
// The bar's reference image of the current step (Quick-run retests).
function renderEarlierRef(s) {
  const img = $('bar-earlier');
  const im = run?.quick && s ? earlierOf(s.number)?.images?.[0] : null;
  if (!im) { img.hidden = true; img.removeAttribute('src'); delete img.dataset.ev; return; }
  img.hidden = false;
  img.alt = `Earlier run: ${im.fig} (reference only, not saved in this run)`;
  img.title = img.alt;
  if (img.dataset.ev === im.evidenceId) return;
  img.dataset.ev = im.evidenceId;
  img.removeAttribute('src');
  thumb(im.evidenceId).then((u) => { if (u && img.dataset.ev === im.evidenceId) img.src = u; }, () => {});
}

// ----- F13-3: full-size viewer (evidence_preview: raw bytes, capped at 2560 px) -----

let viewer = null; // { list, i, key, url, seq }
const viewerList = () => run.steps.flatMap((s) => s.images.map((im) => ({ ...im, step: s.number })));
async function openViewer(list, id, opener) {
  if (!list.length) return;
  viewer = { list, i: Math.max(0, list.findIndex((x) => x.evidenceId === id)), key: opener?.dataset.view ?? null, url: null, seq: 0 };
  $('viewer-modal').hidden = false;
  $('viewer').focus();
  await showViewerImage();
}
async function showViewerImage() {
  const v = viewer;
  if (!v) return;
  const im = v.list[v.i];
  const seq = ++v.seq;
  v.key = `${im.earlier ? 'earlier-' : ''}${im.evidenceId}`; // Esc goes back to this image's thumbnail
  $('viewer-title').textContent = im.earlier ? `Earlier run · ${im.fig}` : im.fig;
  $('viewer-pos').textContent = `${v.i + 1} of ${v.list.length}`;
  $('viewer-note').textContent = im.earlier ? 'Reference from the earlier run. It is not part of this run or its report.' : (im.caption ?? '');
  $('viewer-remove').hidden = !!im.earlier;
  $('viewer-remove').disabled = !!run?.busy;
  $('viewer-remove').setAttribute('aria-label', `Remove ${im.fig}`);
  $('viewer-prev').disabled = v.i === 0;
  $('viewer-next').disabled = v.i >= v.list.length - 1;
  const img = $('viewer-img');
  img.alt = im.caption ?? im.fig;
  $('viewer-missing').hidden = true;
  try {
    const data = await invoke('evidence_preview', { evidenceId: im.evidenceId, maxPx: 2560 });
    if (viewer !== v || seq !== v.seq) return;
    const bytes = data instanceof ArrayBuffer ? new Uint8Array(data) : ArrayBuffer.isView(data) ? data : Array.isArray(data) ? new Uint8Array(data) : null;
    if (!bytes || !bytes.length) throw new Error('empty');
    if (v.url) URL.revokeObjectURL(v.url);
    v.url = URL.createObjectURL(new Blob([bytes], { type: bytes[0] === 0xff ? 'image/jpeg' : 'image/png' }));
    img.src = v.url;
    img.hidden = false;
  } catch (e) {
    if (viewer !== v || seq !== v.seq) return;
    img.hidden = true;
    img.removeAttribute('src');
    $('viewer-missing').hidden = false;
    // QA P7 Q2-3: a file that is there but not a PNG is not "missing".
    $('viewer-missing').textContent = e?.code === 'not_png'
      ? `Testmate can't show ${im.fig}: the file is not a PNG screenshot.`
      : `Image file missing: ${im.fig}. It may have been moved or deleted.`;
  }
}
function viewerGo(d) {
  if (!viewer) return;
  const i = viewer.i + d;
  if (i < 0 || i >= viewer.list.length) return;
  viewer.i = i;
  showViewerImage();
}
function closeViewer() {
  const v = viewer;
  if (!v) return;
  viewer = null;
  if (v.url) URL.revokeObjectURL(v.url);
  $('viewer-img').removeAttribute('src');
  $('viewer-modal').hidden = true;
  const back = v.key && document.querySelector(`[data-view="${CSS.escape(v.key)}"]`);
  (back || $('review-title')).focus();
}
$('viewer-close').addEventListener('click', closeViewer);
$('viewer-prev').addEventListener('click', () => viewerGo(-1));
$('viewer-next').addEventListener('click', () => viewerGo(1));
$('viewer-modal').addEventListener('pointerdown', (ev) => { if (ev.target === $('viewer-modal')) closeViewer(); });
modalKeys($('viewer-modal'), closeViewer);
$('viewer-modal').addEventListener('keydown', (ev) => {
  if (ev.key === 'ArrowLeft') { ev.preventDefault(); viewerGo(-1); }
  else if (ev.key === 'ArrowRight') { ev.preventDefault(); viewerGo(1); }
});
$('viewer-remove').addEventListener('click', act(async () => {
  const v = viewer;
  if (!v) return;
  const im = v.list[v.i];
  run = await invoke('evidence_remove', { evidenceId: im.evidenceId });
  undoToast(`Removed ${im.fig}`, `Undo: restore ${im.fig}`, () => restore('image', im.evidenceId));
  $('review-live').textContent = `${im.fig} removed. Undo with Restore in Removed.`;
  v.list = viewerList();
  if (!v.list.length) { renderReview(); closeViewer(); return; }
  v.i = Math.min(v.i, v.list.length - 1);
  renderReview();
  $('viewer').focus();
  showViewerImage();
}));

$('home-btn').addEventListener('click', act(async () => {
  await invoke('go_home');
  run = null;
  await goHomeScreen();
}));

$('bar').querySelector('.error').addEventListener('click', clearError);

// ---------- Section L: AI apps (spec-mcp.md L-D3; ipc-contract "Section L") ----------
// Events are registered at boot (FE-6). The bar strip and the Review marks are drawn here (sync, like
// bugEntry); Settings → AI apps (agents.js) and the prompts (consent.js) load on first use.

let consentQ = Promise.resolve();
listen('ag-consent', (ev) => {
  // In order, and the deadline is the event's: a slow import never shortens the time to answer.
  consentQ = consentQ.then(() => consent()).then((m) => m.onConsent(ev)).catch(() => {});
});
listen('tauri://focus', () => { agActiveAt = Date.now(); });
listen('ag-state', (v) => {
  if (!v || typeof v !== 'object') return;
  const wasOn = !!agState?.allow;
  agState = v;
  if (!wasOn && v.allow) agSentEditing = NO_EDIT; // tell the backend what is open now
  syncEditing();
  renderAgentStrip();
});
listen('run-changed', (p) => {
  if (p?.actor && typeof p.actor === 'object' && p.actor.client) agentChanged(p.runId, p.actor.client);
});
listen('ag-conflict', (p) => agentConflict(p));
// P5: an AI app started or finished a run (run_start / run_finish, after the tester allowed it). A started run
// opens in the bar from Home, Setup or Done; a run the app finished goes from the bar to Review. Elsewhere
// (Settings, Review, Pre-check) the tester stays where they are; Home lists the run.
listen('ag-run', (p) => {
  const id = typeof p?.runId === 'string' ? p.runId : '';
  if (!id) return;
  if (p.op === 'started' && ['home', 'setup', 'done'].includes(current)) resume(id, false).catch(() => {});
  else if (p.op === 'finished' && run && run.runId === id && (current === 'bar' || current === 'panel')) resume(id, true).catch(() => {});
});
listen('ag-activity', (p) => {
  if (current !== 'review' || !run || p?.runId !== run.runId) return;
  invoke('run_view').then((v) => { if (v && run && v.runId === run.runId && current === 'review') { run.activity = v.activity; renderActivity(); } }, () => {});
});

// P6: an AI app asked for Testmate's own Jira screen (jira_upload_prepare / bug_prepare). The screen is the one
// the tester opens by hand: nothing reaches Jira until they confirm there. The backend waits for this answer, so
// the app hears "check_opened" only when the screen really opened; anything else open first → opened: false.
listen('ag-jira-open', (p) => { agentJiraOpen(p).catch(() => {}); });
async function agentJiraOpen(p) {
  const answer = (opened) => invoke('ag_jira_opened', { openId: String(p?.openId ?? ''), opened }).catch(() => {});
  const known = p && (p.kind === 'upload' || (p.kind === 'bug' && p.stepId));
  const blocked = !known || !p.runId || document.querySelector('.modal-bg:not([hidden])')
    || current === 'panel' || (current === 'bar' && barRow() !== 'main') || current === 'precheck';
  if (blocked) {
    // Value review #16: a real request refused because the tester is busy is said, never dropped silently.
    // Nothing opens and nothing is sent; the tester finishes, then uses the button themselves.
    if (known && p.runId) agentAskedBusy(p);
    await answer(false);
    return;
  }
  let m;
  try {
    m = await (p.kind === 'bug' ? bugs() : jira());
  } catch {
    await answer(false);
    return;
  }
  // From the capture bar the window grows for the screen and goes back after (like Log bug from the Fail panel).
  const fromBar = current === 'bar';
  if (fromBar) await mode('full').catch(() => {});
  const back = () => {
    if (fromBar && current === 'bar') mode('bar').then(() => showBar(), () => {});
  };
  const opener = document.activeElement;
  if (p.kind === 'bug') {
    m.openLogBug({ runId: p.runId, stepId: p.stepId, number: p.number ?? '', opener, onClose: back });
  } else {
    m.startUpload({ runId: p.runId, issueKey: p.issueKey ?? '', opener, onClose: back });
  }
  toast(`${clientText(p.client)} opened this check. Nothing is sent to Jira until you confirm.`, 6000);
  await answer(true);
}

function agentAskedBusy(p) {
  const text = p.kind === 'bug'
    ? `${clientText(p.client)} asked to open Log bug${p.number ? ` for step ${p.number}` : ''}. Finish this first, then use Log bug in Jira.`
    : `${clientText(p.client)} asked to open the Jira check. Finish this first, then use Upload to Jira.`;
  if (current === 'bar') {
    agDid = { nodes: [text], until: Date.now() + 8000 };
    renderAgentStrip();
    agentSay(text, true);
  } else toast(text, 8000);
}

async function loadAgState() {
  try {
    const v = await invoke('agents_get');
    // agents_get is an AgentsView: the connected names come from its rows (ag-state sends them ready).
    if (v && typeof v === 'object') {
      const connectedNames = (v.apps ?? []).filter((a) => a.connected && a.state === 'allowed').map((a) => a.name);
      agState = { controller: null, waitask: false, ...(agState ?? {}), ...v, connectedNames };
    }
  } catch { /* an older backend: no AI apps */ }
  syncEditing();
  renderAgentStrip();
}

// FD-9, FD-15: the backend learns which panel is open, so an AI app's write gets `editing`
// and a prompt waits behind bar-ask, bar-stop and bar-add. Sent only while AI apps are allowed.
function syncEditing() {
  if (!agState?.allow) return;
  let want = { stepId: null, panel: null };
  if (current === 'panel') want = { stepId: currentStep()?.id ?? null, panel: 'fail' };
  else if (current === 'bar') want = { stepId: null, panel: { ask: 'barAsk', stop: 'barStop', add: 'barAdd' }[barRow()] ?? null };
  else if (current === 'review' && editing?.kind === 'status') want = { stepId: editing.stepId, panel: 'reason' };
  const key = JSON.stringify(want);
  if (key === agSentEditing) return;
  agSentEditing = key;
  invoke('ui_editing', want).catch(() => {});
}

// ----- the bar strip (FD-13, FD-14; L-D3 copy ag.bar.*) -----

function agentStripState() {
  const s = agState;
  if (agNewPrompt) return { text: ['An AI app calling itself ', clientNode(agNewPrompt.client), ' wants to use Testmate'], btn: 'Open', aria: `Open the request from ${clientFull(agNewPrompt.client)}` };
  if (s.paused) return { text: ['‖ AI apps paused'], btn: 'Resume', aria: 'Resume AI apps', paused: true };
  if (s.waitask) return { text: ['An AI app is waiting to ask you something. Finish this first.'], btn: 'Pause AI apps' };
  if (agDid && Date.now() < agDid.until) return { text: agDid.nodes, btn: 'Pause AI apps' };
  if (s.controller) return { text: ['● ', clientNode(s.controller), ' is controlling this run'], btn: 'Pause AI apps' };
  const names = s.connectedNames ?? [];
  if (names.length === 1) return { text: ['● ', clientNode(names[0]), ' connected'], btn: 'Pause AI apps' };
  if (names.length > 1) return { text: ['● ', clientNode(names[0]), ` and ${names.length - 1} more connected`], btn: 'Pause AI apps' };
  return null;
}

// Value review #1: on Home, while AI apps are on, one line says so (and who is connected) with Pause or Resume.
// Off: nothing. It is a reminder that the feature is on and a pause outside a run.
function renderAgentHome() {
  const box = $('home-ag');
  const s = agState;
  if (!s?.allow || current !== 'home') { box.hidden = true; return; }
  const text = $('home-ag-text');
  const b = $('home-ag-btn');
  box.classList.toggle('paused', !!s.paused);
  if (s.paused) {
    text.replaceChildren("‖ AI apps paused. They can't read or change anything until you resume.");
    b.textContent = 'Resume';
    b.dataset.act = 'resume';
    b.setAttribute('aria-label', 'Resume AI apps');
  } else {
    const names = s.connectedNames ?? [];
    const who = names.length === 1 ? [' · ', clientNode(names[0]), ' connected']
      : names.length > 1 ? [' · ', clientNode(names[0]), ` and ${names.length - 1} more connected`] : [' · No AI app connected'];
    text.replaceChildren('● AI apps on', ...who);
    b.textContent = 'Pause';
    b.dataset.act = 'pause';
    b.setAttribute('aria-label', 'Pause AI apps');
  }
  box.hidden = false;
}
$('home-ag-btn').addEventListener('click', act(async () => {
  const pause = $('home-ag-btn').dataset.act === 'pause';
  const v = await invoke(pause ? 'agents_pause' : 'agents_resume');
  agState = { ...(agState ?? {}), ...v };
  renderAgentHome();
  $('home-ag-btn').focus();
  toast(pause ? 'AI apps paused.' : 'AI apps resumed.', 3000);
}));

let agStripTimer = 0;
function renderAgentStrip() {
  renderAgentHome();
  const reserve = !!agState?.allow && current === 'bar' && !!run && run.state === 'active';
  document.body.classList.toggle('ag-reserve', reserve);
  const strip = $('bar-agent');
  const st = reserve ? agentStripState() : null;
  strip.hidden = !st;
  clearTimeout(agStripTimer);
  if (!st) return;
  const text = $('bar-agent-text');
  text.replaceChildren(...st.text.map((t) => (typeof t === 'string' ? document.createTextNode(t) : t)));
  text.title = text.textContent;
  strip.classList.toggle('paused', !!st.paused);
  const b = $('bar-agent-btn');
  b.textContent = st.btn;
  b.dataset.act = st.btn;
  if (st.aria) b.setAttribute('aria-label', st.aria); else b.removeAttribute('aria-label');
  if (agDid && Date.now() < agDid.until) agStripTimer = setTimeout(renderAgentStrip, agDid.until - Date.now() + 10);
}
$('bar-agent-btn').addEventListener('click', act(async () => {
  const what = $('bar-agent-btn').dataset.act;
  if (what === 'Open') { (await consent()).openFromStrip(); return; }
  const pause = what !== 'Resume';
  const v = await invoke(pause ? 'agents_pause' : 'agents_resume');
  agState = { ...(agState ?? {}), ...v };
  renderAgentStrip();
  agentSay(pause ? 'AI apps paused.' : 'AI apps resumed.', true);
}));

// FD-18: the key only pauses, at once, from any screen. Rust pauses before
// the UI hears of the key (PO 3), so a busy UI can't hold it up; ag-state
// carries the new state and this only tells the tester.
function pauseKey(already) {
  if (already) { toast('AI apps are already paused. Resume from the bar or Settings.', 4000); return; }
  agState = { ...(agState ?? {}), paused: true };
  renderAgentStrip();
  toast('AI apps paused.', 3000);
}

// FD-14: at most one announcement every 5 s; events that come close together are said once.
let agSayQueue = [];
let agSayTimer = 0;
let agSayBlockedUntil = 0;
function agentSay(item, now = false) {
  if (now) { $('bar-agent-live').textContent = typeof item === 'string' ? item : item.text; agSayBlockedUntil = Date.now() + 5000; return; }
  agSayQueue.push(item);
  if (agSayTimer) return;
  const wait = Math.max(600, agSayBlockedUntil - Date.now());
  agSayTimer = setTimeout(flushSay, wait);
}
function flushSay() {
  agSayTimer = 0;
  const q = agSayQueue;
  agSayQueue = [];
  if (!q.length) return;
  const text = q.length === 1 ? q[0].text : q.every((x) => x.kind === 'set' && x.who === q[0].who)
    ? `${q[0].who} set ${q.length} steps` : `${q[0].who} made ${q.length} changes`;
  $('bar-agent-live').textContent = text;
  agSayBlockedUntil = Date.now() + 5000;
}

// FD-12: an AI app's write never moves the tester; the bar stays on its step and says what changed.
let agChangeSeq = 0;
async function agentChanged(runId, client) {
  if (!run || run.runId !== runId || !['bar', 'review', 'panel'].includes(current)) return;
  const seq = ++agChangeSeq;
  const before = new Map(run.steps.map((s) => [s.id, { status: s.status, images: s.images.map((i) => i.evidenceId) }]));
  let v;
  try { v = await invoke('run_view'); } catch { return; }
  if (seq !== agChangeSeq || !v || !run || v.runId !== run.runId) return;
  const who = clientText(client);
  const said = [];
  const caps = [];
  for (const s of v.steps) {
    const b = before.get(s.id);
    if (!b) { said.push({ kind: 'add', who, text: `${who} added step ${s.number}` }); continue; }
    if (b.status !== s.status) said.push({ kind: 'set', who, text: `${who} set step ${s.number} to ${STATUS[s.status]?.label ?? s.status}` });
    for (const im of s.images) if (!b.images.includes(im.evidenceId) && im.byAgent) caps.push(im);
  }
  run = v;
  if (current === 'bar') { renderBar(); showNotice(); }
  else if (current === 'review' && !editing && !deleting && !addingAfter && !$('review-ag-confirm').contains(document.activeElement)) renderReview();
  if (said.length) {
    const last = said[said.length - 1];
    const nodes = said.length > 1 && said.every((x) => x.kind === 'set') ? [`${who} set ${said.length} steps`] : [last.text];
    agDid = { nodes, until: Date.now() + 5000 };
    renderAgentStrip();
    for (const x of said) agentSay(x);
  }
  // FD-16: an AI app's capture shows "Saved {fig} · by “name”" with Remove for 8 s.
  if (caps.length && current === 'bar') {
    const im = caps[caps.length - 1];
    toast(`Saved ${im.fig} · by ${who}`, 8000, {
      label: 'Remove',
      aria: `Remove ${im.fig}, captured by ${clientFull(client)}`,
      fn: async () => {
        try { run = await invoke('evidence_remove', { evidenceId: im.evidenceId }); if (current === 'bar') renderBar(); toast(`Removed ${im.fig}`, 3000); } catch (e) { showError(e); }
      },
    });
  }
}

// FD-15: the tester's text is never touched; the open panel says what happened.
function agentConflict(p) {
  if (!p?.client) return;
  const text = agText('editing', { client: p.client });
  if (current === 'panel') {
    $('panel-agconflict').textContent = text;
    $('panel-agconflict').hidden = false;
  } else if (current === 'review') {
    $('review-msg').textContent = text;
  } else if (current === 'bar') {
    agDid = { nodes: [text], until: Date.now() + 5000 };
    renderAgentStrip();
    agentSay(text, true);
  }
}

// ----- Review: results set by AI apps (FD-21, FD-22, FD-24) and Agent activity (FD-23) -----

const toConfirm = () => (run?.steps ?? []).filter((s) => s.agent && !s.agent.confirmed && !s.agent.rejected);

function agentTags(s) {
  const out = [];
  if (s.agent && !s.agent.rejected) {
    const t = el('span', s.agent.confirmed ? 'tag ag-tag-ok' : 'tag ag-tag');
    t.append(s.agent.confirmed ? 'Set by AI app ' : '◆ Set by AI app ', clientNode(s.agent.client), s.agent.confirmed ? ', confirmed in Testmate' : ', not confirmed');
    t.title = `Set by AI app ${clientFull(s.agent.client)}, ${s.agent.confirmed ? 'confirmed in Testmate' : 'not confirmed'}`;
    out.push(t);
  }
  if (s.addedBy) {
    const t = el('span', 'tag');
    t.append('Added by AI app ', clientNode(s.addedBy));
    out.push(t);
  }
  return out;
}

function agentActs(s) {
  if (!s.agent || s.agent.confirmed || s.agent.rejected) return null;
  const wrap = el('span', 'ag-acts');
  const ok = button('Confirm', 'btn small ag-confirm', act(() => confirmStep(s)), `Confirm step ${s.number} result`);
  ok.dataset.step = s.id;
  const no = button('Reject', 'btn small ag-reject', act(() => rejectStep(s)), `Reject step ${s.number} result`);
  wrap.append(ok, no);
  return wrap;
}

function focusAfterConfirm(fromIdx) {
  // FD-22: the next result still to confirm, else the summary line.
  const btns = [...$('review-steps').querySelectorAll('.ag-confirm')];
  const next = btns.find((b) => run.steps.findIndex((x) => x.id === b.dataset.step) >= fromIdx) ?? btns[0];
  if (next) next.focus();
  else { $('review-sub').tabIndex = -1; $('review-sub').focus(); }
}

async function confirmStep(s) {
  const idx = run.steps.findIndex((x) => x.id === s.id);
  run = await invoke('review_confirm', { stepId: s.id });
  renderReview();
  $('review-live').textContent = `Step ${s.number} result confirmed.`;
  focusAfterConfirm(idx);
}

async function rejectStep(s) {
  run = await invoke('review_reject', { stepId: s.id });
  const st = run.steps.find((x) => x.id === s.id);
  const label = STATUS[st?.status]?.label ?? 'Not run';
  renderReview(cardSel(s, '.status-menu'));
  toast(`Step ${s.number} back to ${label}`, 8000, {
    label: 'Undo', kind: 'review', aria: `Undo: put back the AI app's result for step ${s.number}`,
    fn: async () => {
      try {
        run = await invoke('review_unreject', { stepId: s.id });
        if (current === 'review') renderReview(cardSel(s, '.ag-confirm'));
        $('review-live').textContent = `Step ${s.number} is back to the AI app's result, not confirmed.`;
      } catch (e) { showError(e); }
    },
  });
}

function renderAgentReview() {
  const list = toConfirm();
  const n = list.length;
  $('review-ag').hidden = !n;
  $('review-ag-count').textContent = n ? `${n} ${n === 1 ? 'result' : 'results'} set by AI apps ${n === 1 ? 'needs' : 'need'} your check` : '';
  if (!n) $('review-ag-confirm').hidden = true;
  else if (!$('review-ag-confirm').hidden) fillConfirmAll(list);
  renderActivity();
}

// Value review #12: each row says what is being confirmed (no screenshot, the AI app's own words), so weak
// results are seen before they are confirmed in bulk. The words are the AI app's: plain text, cut to 80.
const AG_NOTE_MAX = 80;
function agentNote(s) {
  const t = (s.note || s.actual || s.reason || '').replace(/\s+/g, ' ').trim();
  const chars = [...t];
  return chars.length > AG_NOTE_MAX ? `${chars.slice(0, AG_NOTE_MAX - 1).join('').trimEnd()}…` : t;
}

function fillConfirmAll(list) {
  $('review-ag-q').textContent = `Confirm these ${list.length} ${list.length === 1 ? 'result' : 'results'} set by AI apps?`;
  $('review-ag-list').replaceChildren(...list.map((s) => {
    const li = el('li', null, `Step ${s.number} · ${STATUS[s.status]?.label ?? s.status}`);
    if (!s.images?.length) li.append(' · ', el('strong', 'ag-noshot', 'no screenshot'));
    const note = agentNote(s);
    if (note) {
      const q = document.createElement('bdi');
      q.textContent = note;
      li.append(' · note: “', q, '”');
    } else li.append(' · no note');
    li.append(' · set by ', clientNode(s.agent.client));
    return li;
  }));
}

// Value review #11: [Next to check] goes to the next result still to check after the last one that had focus
// (or the first), scrolls it into view and focuses its Confirm; after the last it starts again at the first.
$('review-ag-next').addEventListener('click', () => {
  const btns = [...$('review-steps').querySelectorAll('.ag-confirm')];
  if (!btns.length) return;
  const steps = run?.steps ?? [];
  const at = (id) => steps.findIndex((x) => x.id === id);
  const fromId = agNextAfter?.runId === run?.runId ? agNextAfter.step : null;
  const fromIdx = fromId ? at(fromId) : -1;
  const next = btns.find((b) => at(b.dataset.step) > fromIdx) ?? btns[0];
  agNextAfter = { runId: run?.runId, step: next.dataset.step };
  next.scrollIntoView({ block: 'center' });
  next.focus();
  const st = steps[at(next.dataset.step)];
  $('review-live').textContent = `Step ${st?.number ?? ''}: result ${btns.indexOf(next) + 1} of ${btns.length} to check.`;
});
let agNextAfter = null; // { runId, step }: the last result's Confirm or Reject that had focus
$('review-steps').addEventListener('focusin', (ev) => {
  const b = ev.target?.closest?.('.ag-acts')?.querySelector('.ag-confirm');
  if (b?.dataset.step) agNextAfter = { runId: run?.runId, step: b.dataset.step };
});

$('review-ag-all').addEventListener('click', () => {
  fillConfirmAll(toConfirm());
  $('review-ag-confirm').hidden = false;
  $('review-ag-cancel').focus(); // FD-22: focus on Cancel
});
const closeConfirmAll = () => { $('review-ag-confirm').hidden = true; $('review-ag-all').focus(); };
$('review-ag-cancel').addEventListener('click', closeConfirmAll);
onEsc($('review-ag-confirm'), closeConfirmAll);
$('review-ag-ok').addEventListener('click', act(async () => {
  const ids = toConfirm().map((s) => s.id);
  if (!ids.length) { closeConfirmAll(); return; }
  run = await invoke('review_confirm_all', { stepIds: ids });
  $('review-ag-confirm').hidden = true;
  renderReview();
  $('review-live').textContent = `${ids.length} ${ids.length === 1 ? 'result' : 'results'} confirmed.`;
  focusAfterConfirm(0);
}));

function renderActivity() {
  const rows = run?.activity ?? [];
  const box = $('review-activity');
  box.hidden = !rows.length;
  $('review-activity-h').textContent = `AI app activity (${rows.length})`;
  $('review-activity-rows').replaceChildren(...rows.map((r) => {
    const tr = el('tr');
    const step = r.stepId ? run.steps.find((x) => x.id === r.stepId) : null;
    const app = el('td');
    app.append(clientNode(r.client));
    const outcome = r.code ? `Refused: ${agText(r.code, { client: r.client })}${r.count > 1 ? ` ×${r.count}` : ''}` : `Done${r.count > 1 ? ` ×${r.count}` : ''}`;
    tr.append(el('td', null, r.at), app, el('td', null, AG_ACTION[r.action] ?? 'Other'), el('td', null, step ? `Step ${step.number}` : '—'), el('td', null, outcome));
    return tr;
  }));
}

start();

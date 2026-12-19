// Pre-check screen (PRD M14). All text from the core or the machine is set
// with textContent, never as HTML.

import { openExtensionGuide } from './extension.js';
import { invoke, $, el, button } from './dom.js';

// app.js hands in how to open Settings (Change keys, Jira) and come back here.
let ctx = { openSettings: () => {} };
export function initPrecheck(c) {
  ctx = { ...ctx, ...c };
}

const NEED = {
  required: 'Required',
  recommended: 'Recommended',
  apiEvidence: 'For API evidence',
  jiraUpload: 'For Jira upload',
};

const FIX_LABEL = {
  openSettings: 'Open Settings',
  installLatest: 'Install latest',
  openStore: 'Open store',
  appAction: 'Fix',
  restart: 'Restart Testmate QA Evidence',
  help: 'How to fix',
};

// Verb labels for app actions (F01 P11): say what the button does.
const ACTION_LABEL = {
  createOutputFolder: 'Create folder',
  chooseOutputFolder: 'Choose folder…',
  openHotkeySettings: 'Change keys',
  registerNativeHost: 'Register',
  installExtension: 'Set up extension',
  openJiraSettings: 'Open Jira settings',
  checkForUpdates: 'Check for updates',
  resetScreenPermission: 'Reset permission',
};

// App actions the UI does itself: open a Settings tab, come back here after.
const LOCAL_SETTINGS = {
  openHotkeySettings: 'capture',
  openJiraSettings: 'jira',
};

const STATE = {
  ok: { label: 'Ready', cls: 'ok' },
  skipped: { label: 'Not needed now', cls: 'skip' },
  missing: { label: 'Missing', cls: 'bad' },
  outdated: { label: 'Too old', cls: 'bad' },
  needsAction: { label: 'Needs action', cls: 'warn' },
  error: { label: 'Could not check', cls: 'bad' },
};

function needLabel(need) {
  if (need === 'required' || need === 'recommended') return NEED[need];
  if (need && need.forFeature) return NEED[need.forFeature] ?? 'Optional';
  return 'Optional';
}

function fixLabel(fix) {
  if (fix.kind === 'appAction') return ACTION_LABEL[fix.action] ?? 'Fix';
  if (fix.kind === 'openStore' && fix.name) return `Get ${fix.name.replace(/^Google /, '')}`;
  return FIX_LABEL[fix.kind] ?? 'Fix';
}

// A Recommended row never blocks, so it is amber, not red (P14).
function stateOf(row) {
  const st = STATE[row.status.state] ?? STATE.error;
  if (row.check.need !== 'recommended' || st.cls !== 'bad') return st;
  const low = row.check.id === 'diskSpace' && row.status.state === 'missing';
  return { label: low ? 'Low' : st.label, cls: 'warn' };
}

function detailOf(status) {
  switch (status.state) {
    case 'ok':
    case 'missing':
    case 'needsAction':
      return status.detail;
    case 'outdated':
      return `Found ${status.found}; needs ${status.minimum} or later.`;
    case 'error':
      return status.message;
    default:
      return '';
  }
}

const FEATURE_OFF = {
  apiEvidence: 'API evidence turns on when the browser extension is connected.',
  jiraUpload: 'Jira upload turns on when Jira is set up in Settings.',
};

// One short phrase per Recommended row that needs a look (P4).
function adviceText(row) {
  const d = detailOf(row.status) || '';
  if (row.check.id === 'diskSpace') {
    const mb = /(\d+) MB free/.exec(d);
    return mb ? `Low disk space (${mb[1]} MB free)` : 'Low disk space';
  }
  if (row.check.id === 'hotkeysFree') {
    const keys = d.split(': ')[1];
    return keys ? `Hotkey in use by another app (${keys})` : 'A hotkey is in use by another app';
  }
  if (row.check.id === 'appUpToDate') return 'An update is available';
  return row.check.title;
}

const isPassed = (status) => status.state === 'ok' || status.state === 'skipped';
// A fix button only when there is something to do now. Help fixes show as a
// quiet "How to fix" link (P6); "Not needed now" rows show text only.
const hasFix = (row) => ['missing', 'outdated', 'needsAction'].includes(row.status.state) && row.check.fix;

let note = null; // { id, text }: the last fix's message, kept until the next action (P13)
let rowError = null; // { id, text }: the last fix's error, shown on its row (P5)
let focusId = null; // row whose button had focus before the re-render (P24)
let focusWhich = 'main'; // which of its buttons: 'main' or 'second' (N4)
let pending = false; // a fix is running: every other action waits (N4)
let runSeq = 0; // numbers the runs, so an older report never renders last (N4)

function renderRow(row) {
  const { check, status } = row;
  const st = stateOf(row);
  const li = el('li', `row ${st.cls}`);
  li.dataset.id = check.id;

  const chip = el('span', `chip ${st.cls}`, st.label);
  const body = el('div', 'body');
  body.append(el('div', 'title', check.title));
  const detail = detailOf(status);
  if (detail) body.append(el('div', 'detail', detail));
  if (rowError && rowError.id === check.id) {
    const e = el('div', 'fixerr', rowError.text);
    e.setAttribute('role', 'alert');
    body.append(e);
  } else if (note && note.id === check.id) {
    const n = el('div', 'fixnote', note.text);
    n.setAttribute('role', 'status');
    body.append(n);
  }
  const need = el('span', 'need', needLabel(check.need));
  li.append(chip, body, need);

  if (hasFix(row)) {
    const failed = rowError && rowError.id === check.id && !rowError.secondary;
    const label = failed ? 'Retry' : fixLabel(check.fix);
    const quiet = check.fix.kind === 'help' && !failed;
    const b = button(label, `btn small ${quiet ? 'quiet' : 'primary'} fix-main`, () => fix(row, b), `${label}: ${check.title}`);
    if (check.id === 'diskSpace' && check.fix.kind === 'openSettings' && !failed) {
      b.textContent = 'Free up space';
      b.setAttribute('aria-label', `Free up space: ${check.title}`);
    }
    li.append(b);
  }
  // A quiet second fix, e.g. "Reset permission" (stale macOS grant) or
  // "Choose folder…" (results folder). Sent as precheck_fix { id, secondary: true }.
  const second = row.secondaryFix ?? check.secondaryFix;
  if (second && !isPassed(status) && second.kind !== 'help') {
    const failed = rowError && rowError.id === check.id && rowError.secondary;
    const label = failed ? 'Retry' : second.label ?? ACTION_LABEL[second.action] ?? FIX_LABEL[second.kind] ?? 'Fix';
    const b2 = button(label, 'btn small quiet fix-second', () => fix(row, b2, true), `${label}: ${check.title}`);
    li.append(b2);
    li.classList.add('two-fix');
  }
  return li;
}

let expanded = false;

function setExpanded(v) {
  expanded = v;
  $('rows').hidden = !v;
  $('pc-toggle').setAttribute('aria-expanded', String(v));
}

// The all-set card shows Let's go right under the head; move the footer in
// the DOM too, so Tab follows what the eye sees (N2, WCAG 2.4.3).
function placeFooter(allset) {
  const main = $('precheck');
  const foot = $('pc-foot');
  if (allset) main.insertBefore(foot, $('pc-head').nextSibling);
  else main.append(foot);
}

function render(report) {
  const s = report.summary;
  const main = $('precheck');
  placeFooter(s.ready && report.rows.length > 0);
  const b = $('banner');
  b.className = 'banner';
  b.textContent = '';
  $('pc-off').hidden = true;
  $('pc-advice').hidden = true;
  $('fix-box').hidden = true;
  $('rows-fix').replaceChildren(); // no stale copy of a row while it is hidden
  $('pc-toggle').hidden = true;

  if (!report.rows.length) {
    main.classList.remove('allset');
    $('pc-check').hidden = true;
    b.classList.add('bad');
    b.textContent = 'The pre-check could not run. Try Check again.';
    $('rows').replaceChildren();
    $('continue').disabled = true;
    $('continue').textContent = 'Fix the items above to continue';
    return;
  }

  const total = report.rows.length;
  if (s.ready) {
    main.classList.add('allset');
    $('pc-check').hidden = false;
    const advice = report.rows.filter((r) => r.check.need === 'recommended' && !isPassed(r.status));
    $('pc-title').textContent = s.featuresOff.length || advice.length ? "You're all set to capture" : "You're all set";
    $('pc-sub').textContent = s.featuresOff.length || advice.length
      ? 'Capture is ready on this computer. Let’s start testing.'
      : "Everything Testmate needs is in place. Let's start testing.";
    if (s.featuresOff.length) {
      $('pc-off').hidden = false;
      $('pc-off').textContent = s.featuresOff.map((f) => FEATURE_OFF[f] ?? '').filter(Boolean).join(' ');
    }
    // Warnings that don't block stay visible on the all-set card (P4).
    if (advice.length) {
      const n = advice.length;
      $('pc-advice').hidden = false;
      $('pc-advice').textContent = `⚠ ${n} thing${n > 1 ? 's' : ''} to look at: ${advice.map(adviceText).join(' · ')}`;
    }
    $('rows').replaceChildren(...report.rows.map(renderRow));
    $('pc-toggle').hidden = false;
    $('pc-toggle').textContent = `${expanded ? 'Hide' : 'Show'} details (${total} checks)`;
    $('again').hidden = !s.featuresOff.length && !advice.length;
    $('continue').disabled = false;
    $('continue').textContent = 'Let’s go →';
    setExpanded(expanded);
    return;
  }

  main.classList.remove('allset');
  $('pc-check').hidden = true;
  $('pc-title').textContent = 'Before you start';
  $('pc-sub').textContent = 'Testmate QA Evidence checks this computer once. Anything missing can be fixed here with one click, always from the latest official source.';
  const failing = report.rows.filter((r) => r.check.need === 'required' && !isPassed(r.status));
  const rest = report.rows.filter((r) => !failing.includes(r));
  $('fix-box').hidden = false;
  $('rows-fix').replaceChildren(...failing.map(renderRow));
  $('rows').replaceChildren(...rest.map(renderRow));
  if (rest.length) {
    $('pc-toggle').hidden = false;
    $('pc-toggle').textContent = `${expanded ? 'Hide' : 'Show'} all checks (${rest.length} more)`;
  }
  setExpanded(expanded || !rest.length);
  $('again').hidden = false;
  $('continue').disabled = true;
  $('continue').textContent = 'Fix the items above to continue';
}

const shown = (e) => e && e.offsetParent !== null && !e.disabled;

// After a fix the rows are drawn again: put focus back on that row's button,
// else the next button to press, so keyboard users keep their place (P24).
function restoreFocus() {
  const id = focusId;
  focusId = null;
  if (!id) return;
  const li = $('precheck').querySelector(`li.row[data-id="${CSS.escape(id)}"]`);
  const first = focusWhich === 'second' ? '.fix-second' : '.fix-main';
  const other = focusWhich === 'second' ? '.fix-main' : '.fix-second';
  focusWhich = 'main';
  const candidates = [
    li?.querySelector(first),
    li?.querySelector(other),
    $('rows-fix').querySelector('button'),
    $('continue'),
    $('again'),
  ];
  const target = candidates.find(shown);
  if (target) target.focus();
}

let last = null;

export async function runPrecheck() {
  const seq = ++runSeq;
  const rows = $('rows');
  rows.setAttribute('aria-busy', 'true');
  $('again').disabled = true;
  $('continue').disabled = true;
  let report = null;
  try {
    report = await invoke('precheck_run');
  } catch (e) {
    console.error('precheck_run failed', e);
  }
  if (seq !== runSeq) return; // a newer run is on its way (N4)
  // A run that fails, or comes back empty, after a good one keeps the last
  // good state; the message is plain, never the internal error (N3).
  const failed = !report || !report.rows.length;
  if (failed && last && last.rows.length) {
    render(last);
    $('banner').className = 'banner warn';
    $('banner').textContent = 'Couldn’t check again. Try Check again.';
  } else if (!report) {
    render({ os: '', rows: [], summary: { ready: false, blocking: [], featuresOff: [], advice: [] } });
  } else {
    last = report;
    $('os').textContent = report.os;
    render(report);
  }
  rows.setAttribute('aria-busy', 'false');
  $('again').disabled = false;
  $('again').hidden = $('again').hidden && !failed;
  restoreFocus();
}

// While a fix runs, the other actions wait; the pressed button keeps focus
// and says it is busy (N4).
function setPending(on, btn) {
  pending = on;
  for (const b of $('precheck').querySelectorAll('li.row button, #again, #continue, #pc-back-run')) {
    if (b === btn) continue;
    if (on) {
      b.dataset.wasDisabled = String(b.disabled);
      b.disabled = true;
    } else if (b.dataset.wasDisabled !== undefined) {
      // Check again and Let's go were set by the new report: leave them.
      if (b.id === 'again' || b.id === 'continue') {
        delete b.dataset.wasDisabled;
        continue;
      }
      b.disabled = b.dataset.wasDisabled === 'true';
      delete b.dataset.wasDisabled;
    }
  }
  if (btn) {
    btn.setAttribute('aria-busy', String(on));
    btn.setAttribute('aria-disabled', String(on));
  }
}

async function fix(row, btn, secondary = false) {
  if (pending) return;
  const id = row.check.id;
  const action = secondary ? null : row.check.fix?.action;
  // Same flow as Settings → API evidence (spec I6).
  if (id === 'companionExtension' && !secondary) {
    await openExtensionGuide(btn);
    return;
  }
  // Change keys / Open Jira settings: Settings opens, Back returns here (P3).
  if (action && LOCAL_SETTINGS[action]) {
    note = null;
    rowError = null;
    const tab = LOCAL_SETTINGS[action];
    ctx.openSettings(tab, tab === 'capture' ? () => document.getElementById('hotkeys-h')?.scrollIntoView({ block: 'start' }) : undefined);
    return;
  }
  setPending(true, btn);
  btn.textContent = 'Working…';
  note = null;
  rowError = null;
  focusId = id;
  focusWhich = secondary ? 'second' : 'main';
  try {
    const text = await invoke('precheck_fix', secondary ? { id, secondary: true } : { id });
    note = text ? { id, text } : null;
  } catch (e) {
    rowError = { id, text: String(e), secondary };
  }
  await runPrecheck();
  setPending(false, null);
}

$('again').addEventListener('click', () => {
  if (pending) return;
  note = null;
  rowError = null;
  runPrecheck();
});
$('pc-toggle').addEventListener('click', () => {
  setExpanded(!expanded);
  if (last) render(last);
});
$('pc-advice').addEventListener('click', () => {
  setExpanded(true);
  if (last) render(last);
  const first = last?.rows.find((r) => r.check.need === 'recommended' && !isPassed(r.status));
  if (first) $('rows').querySelector(`li[data-id="${CSS.escape(first.check.id)}"]`)?.scrollIntoView({ block: 'nearest' });
});

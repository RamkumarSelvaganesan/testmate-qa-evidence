// Pre-check screen (PRD M14). All text from the core or the machine is set
// with textContent, never as HTML.

import { openExtensionGuide } from './extension.js';
import { invoke, $, el } from './dom.js';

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
  help: 'Help',
};

const ACTION_LABEL = {
  resetScreenPermission: 'Reset permission',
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

const isPassed = (status) => status.state === 'ok' || status.state === 'skipped';
// A Fix button only when there is something to do now. Help-only fixes and
// items for features not built yet ("Not needed now") show text only.
const hasFix = (row) =>
  ['missing', 'outdated', 'needsAction'].includes(row.status.state) &&
  row.check.fix && row.check.fix.kind !== 'help';

let note = null; // { id, text } fix message shown next to its item

function renderRow(row) {
  const { check, status } = row;
  const st = STATE[status.state] ?? STATE.error;
  const li = el('li', `row ${st.cls}`);
  li.dataset.id = check.id;

  const chip = el('span', `chip ${st.cls}`, st.label);
  const body = el('div', 'body');
  body.append(el('div', 'title', check.title));
  const detail = detailOf(status);
  if (detail) body.append(el('div', 'detail', detail));
  if (note && note.id === check.id) {
    const n = el('div', 'fixnote', note.text);
    n.setAttribute('role', 'status');
    body.append(n);
  }
  const need = el('span', 'need', needLabel(check.need));
  li.append(chip, body, need);

  if (hasFix(row)) {
    const b = el('button', 'btn small primary', FIX_LABEL[check.fix.kind] ?? 'Fix');
    b.type = 'button';
    b.setAttribute('aria-label', `${b.textContent}: ${check.title}`);
    b.addEventListener('click', () => fix(check.id, b));
    li.append(b);
  }
  // A quiet second fix, e.g. "Reset permission" when macOS keeps a stale
  // Screen Recording grant. Sent as precheck_fix { id, secondary: true }.
  const second = row.secondaryFix ?? check.secondaryFix;
  if (second && !isPassed(status) && second.kind !== 'help') {
    const label = second.label ?? ACTION_LABEL[second.action] ?? FIX_LABEL[second.kind] ?? 'Fix';
    const b2 = el('button', 'btn small quiet', label);
    b2.type = 'button';
    b2.setAttribute('aria-label', `${label}: ${check.title}`);
    b2.addEventListener('click', () => fix(check.id, b2, true));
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

function render(report) {
  const s = report.summary;
  const main = $('precheck');
  const b = $('banner');
  b.className = 'banner';
  b.textContent = '';
  $('pc-off').hidden = true;
  $('fix-box').hidden = true;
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
    $('pc-title').textContent = s.featuresOff.length ? "You're all set to capture" : "You're all set";
    $('pc-sub').textContent = "Everything Testmate needs is in place. Let's start testing.";
    if (s.featuresOff.length) {
      $('pc-off').hidden = false;
      $('pc-off').textContent = s.featuresOff.map((f) => FEATURE_OFF[f] ?? '').filter(Boolean).join(' ');
    }
    $('rows').replaceChildren(...report.rows.map(renderRow));
    $('pc-toggle').hidden = false;
    $('pc-toggle').textContent = `${expanded ? 'Hide' : 'Show'} details (${total} checks)`;
    $('again').hidden = !s.featuresOff.length;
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

let last = null;

export async function runPrecheck() {
  const rows = $('rows');
  rows.setAttribute('aria-busy', 'true');
  $('again').disabled = true;
  $('continue').disabled = true;
  try {
    const report = await invoke('precheck_run');
    last = report;
    $('os').textContent = report.os;
    render(report);
  } catch (e) {
    $('banner').className = 'banner bad';
    $('banner').textContent = `The pre-check could not run: ${e}`;
  } finally {
    rows.setAttribute('aria-busy', 'false');
    $('again').disabled = false;
  }
}

let noteTimer = 0;

async function fix(id, button, secondary = false) {
  // Same flow as Settings → API evidence (spec I6).
  if ((id === 'companionExtension' || id === 'CompanionExtension') && !secondary) {
    await openExtensionGuide(button);
    return;
  }
  button.disabled = true;
  const old = button.textContent;
  button.textContent = 'Working…';
  const err = $('precheck').querySelector('.error');
  err.textContent = '';
  try {
    const text = await invoke('precheck_fix', secondary ? { id, secondary: true } : { id });
    note = text ? { id, text } : null;
    clearTimeout(noteTimer);
    noteTimer = setTimeout(() => {
      note = null;
      document.querySelectorAll('#precheck .fixnote').forEach((n) => n.remove());
    }, 5000);
  } catch (e) {
    err.textContent = String(e);
  }
  button.textContent = old;
  await runPrecheck();
}

$('again').addEventListener('click', runPrecheck);
$('pc-toggle').addEventListener('click', () => {
  setExpanded(!expanded);
  if (last) render(last);
});

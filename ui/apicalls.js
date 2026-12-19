// Fail panel "API calls" tab (spec I4). Calls arrive already masked by the
// extension; the UI only lists, previews and attaches them.
//
// Commands (docs/dev/ipc-contract.md "Browser plugin", crates/testmate-desktop/src/nm.rs):
//   api_status → { connected, browser, recording, runId, since (computer time format), tabs: [{id, title, url}],
//                  calls, console, dropped, reason, error }   tabs[0] = the tab under test (title masked)
//   api_calls { query } → CallView[]  (empty query: failed in the last 60 s, then the 5 most recent)
//   api_call { id } → the masked call as sent (extension/PROTOCOL.md Call)
//   api_console → [{ id, level, source, text, time, suggested }]  newest first (F11-7, extension 0.1.2)
//   api_attach { stepId, callIds, consoleIds } → RunView  (consoleIds = the ticked entries; [] = no console file)
//     F10-3: Attach only picks; the app sends api_attach right after the step's status is saved
//     (Save, Save and stop run, Log bug, Link bug). Cancel drops the picks.
//   browsers_list → [{ id, name, state: connected | notConnected | notInstalled, detail }]  (why nothing records)
// CallView = { id, method, url, path, status (0 = network error), error, failed, time, durationMs, group }

import { invoke, $, el, button } from './dom.js';

let ctx = null;            // { getRun, setRun, currentStep, toast, showError, openHowTo }
let calls = [];
let selected = new Set();
let expanded = new Set();  // group keys shown one by one
let searchTimer = 0;
let seq = 0;               // drops answers to an older search
let consoleList = [];      // api_console answer
let consolePick = new Set(); // console entry ids the tester includes (pre-ticked from `suggested`)
let consoleLegacy = 0;     // entries without ids (older extension): attached by time window
// F10-3: calls picked with Attach, sent with the step's Save. { calls: Map id → label, consoleIds: Set | null, legacy: bool }
let picks = null;
let previewFrom = null;    // the row button that opened the preview (F10-9: Esc returns there)

export function initApiCalls(c) {
  ctx = c;
  for (const t of ['note', 'api']) $(`ptab-${t}`).addEventListener('click', () => selectPanelTab(t, true));
  $('panel-tabs').addEventListener('keydown', (ev) => {
    if (ev.key === 'ArrowRight' || ev.key === 'ArrowLeft') {
      ev.preventDefault();
      selectPanelTab(document.activeElement.id === 'ptab-note' ? 'api' : 'note', true);
    }
  });
  $('api-q').addEventListener('input', () => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => load($('api-q').value.trim()), 200);
  });
  $('api-q').addEventListener('keydown', (ev) => { if (ev.key === 'Escape' && $('api-q').value) { ev.preventDefault(); ev.stopPropagation(); $('api-q').value = ''; load(''); } });
  $('api-howto').addEventListener('click', () => ctx.openHowTo());
  $('api-back').addEventListener('click', () => selectPanelTab('note', true));
  $('api-pv-close').addEventListener('click', () => closePreview(true));
  // F10-9: Esc in the preview goes back to the list, never closes the panel.
  $('api-preview').addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); closePreview(true); }
  });
  $('api-attach').addEventListener('click', attach);
  $('panel-att-remove').addEventListener('click', () => { picks = null; renderPicks(); renderList(); $('panel-text').focus(); });
}

// ----- F10-3 / F10-8: picks wait for Save; attached calls are listed -----

/** Call ids already attached to the step (backend `apiCalls[].callId`). */
function attachedIds() {
  return new Set((ctx.currentStep()?.apiCalls ?? []).map((c) => c.callId).filter(Boolean));
}

/** The line under the box: what is attached, and what Save will attach (with Remove). */
export function renderPicks() {
  const step = ctx.currentStep();
  const done = step?.apiCalls?.length ?? 0;
  const parts = [];
  if (done) parts.push(`Attached: ${plural(done, 'API call')}${step.consoleFile ? ' and console entries' : ''}`);
  const n = picks ? picks.calls.size : 0;
  if (n) {
    const con = picks.consoleIds ? picks.consoleIds.size : picks.legacy ? consoleLegacy : 0;
    parts.push(`To attach on Save: ${plural(n, 'API call')}${con ? `, ${plural(con, 'console entry', 'console entries')}` : ''}`);
  }
  $('panel-att-text').textContent = parts.join(' · ');
  $('panel-att-remove').hidden = !n;
  $('panel-att-remove').setAttribute('aria-label', 'Remove the API calls picked for this step');
  $('panel-att').hidden = !parts.length;
}

/** True when Attach picked calls that are not sent yet. */
export const hasPicks = () => !!picks && picks.calls.size > 0;

/**
 * F10-3: send the picked calls for the step whose status was just saved.
 * Returns the RunView, or null when nothing was picked. On an error the picks stay.
 */
export async function commitPicks(stepId) {
  if (!hasPicks()) return null;
  const args = { stepId, callIds: [...picks.calls.keys()] };
  if (picks.consoleIds) args.consoleIds = [...picks.consoleIds];
  else args.console = picks.legacy;
  const v = await invoke('api_attach', args);
  picks = null;
  return v;
}

/** Cancel: the picks are dropped (nothing was sent). */
export function dropPicks() {
  picks = null;
}

// F11-2: why a run is not being recorded (extension status.reason, PROTOCOL.md).
const KEPT = ' Calls recorded before that are still listed.';
const REASON_TEXT = {
  stoppedByUser: `Recording stopped: the browser's debugging bar was closed or Stop was pressed in the extension.${KEPT}`,
  tabClosed: `Recording stopped: the tab under test was closed.${KEPT}`,
  target_closed: `Recording stopped: the tab under test was closed.${KEPT}`,
  noTab: 'Not recording: no browser tab was active when the run started. Open the page you are testing, then click the Testmate extension and choose Record this tab.',
  appRestarted: `Recording stopped: Testmate restarted.${KEPT}`,
  disconnected: `Recording stopped: the browser lost its connection to Testmate.${KEPT}`,
  replaced: 'Recording moved to a newer run.',
};
function notRecordingText(st) {
  const at = st.stoppedAt ? ` (${st.stoppedAt})` : '';
  const again = st.stopped ? ' To record again, click the Testmate extension and choose Record this tab.' : '';
  if (st.reason === 'attachFailed') return `Could not record this tab${at}: ${st.error || 'the browser refused'}.${again}`;
  const base = REASON_TEXT[st.reason] ?? 'Not recording yet: the browser has not started recording this run.';
  return (at ? base.replace(/^([^:]+):/, `$1${at}:`) : base) + (st.reason === 'noTab' ? '' : again);
}
const tabTitle = (st) => (Array.isArray(st.tabs) && st.tabs[0]?.title) || (Array.isArray(st.lastTabs) && st.lastTabs[0]?.title) || '';

// Called when the Fail panel opens. Other panels have no tabs.
export async function resetApiTab(kind) {
  picks = null;
  renderPicks();
  selected = new Set();
  expanded = new Set();
  calls = [];
  $('api-q').value = '';
  closePreview();
  $('panel-tabs').hidden = kind !== 'fail';
  selectPanelTab('note', false);
  $('api-count').textContent = '';
  consoleList = [];
  consolePick = new Set();
  consoleLegacy = 0;
  $('api-con').hidden = true;
  $('api-con').open = false;
  if (kind !== 'fail') return;
  await load('');
}

export function selectPanelTab(name, focus) {
  for (const t of ['note', 'api']) {
    const on = t === name;
    $(`ptab-${t}`).setAttribute('aria-selected', String(on));
    $(`ptab-${t}`).tabIndex = on ? 0 : -1;
    $(`ppane-${t}`).hidden = !on;
  }
  if (focus) $(`ptab-${name}`).focus();
}

async function load(query) {
  const my = ++seq;
  let status = null;
  let failure = null;
  try {
    [status, calls] = await Promise.all([
      invoke('api_status'),
      invoke('api_calls', { query }).then((r) => (Array.isArray(r) ? r : r?.calls ?? [])),
    ]);
  } catch (e) {
    calls = [];
    failure = typeof e === 'string' ? e : e?.message ?? String(e);
  }
  if (my !== seq) return;
  // F11-6: not connected has two causes; the browser list says which.
  let browsers = null;
  if (!failure && !status?.connected) browsers = await invoke('browsers_list').catch(() => null);
  // F11-7: the console entries, read once per panel open (the search does not change them).
  if (!failure && status?.connected && !query && !consoleList.length && status.console) {
    const list = await invoke('api_console').catch(() => []);
    if (my !== seq) return;
    consoleList = Array.isArray(list) ? list : [];
    consolePick = new Set(consoleList.filter((c) => c.suggested).map((c) => c.id));
  }
  if (my !== seq) return;
  render(status ?? {}, query, failure, browsers);
}

// F11-6: the real cause. No extension anywhere → install; installed but not
// connected → the browser's own detail ("Open the browser, or click Try again…").
function offText(browsers) {
  const waiting = (Array.isArray(browsers) ? browsers : []).filter((b) => b.state === 'notConnected' && b.detail);
  if (!waiting.length) return { text: 'Install the browser extension to record API calls.', howTo: true };
  const b = waiting[0];
  return { text: `${b.name}: ${b.detail}`, howTo: /load unpacked/i.test(b.detail) };
}

function render(st, query, failure = null, browsers = null) {
  const off = !st.connected;
  $('api-q').hidden = off;
  $('api-list').hidden = off || !calls.length;
  $('api-foot').hidden = off; // nothing to attach without a browser (F11-6)
  $('api-warn').hidden = true;
  if (failure) {
    $('api-empty-text').textContent = `Could not read the API calls: ${failure}`;
    $('api-howto').hidden = true;
    $('api-empty').hidden = false;
    $('api-state').textContent = '';
  } else if (off) {
    const o = offText(browsers);
    $('api-empty-text').textContent = o.text;
    $('api-howto').hidden = !o.howTo;
    $('api-empty').hidden = false;
    $('api-state').textContent = '';
  } else {
    const tab = tabTitle(st);
    $('api-howto').hidden = true;
    $('api-empty-text').textContent = query
      ? `No calls match "${query}".`
      : `No API calls recorded on ${tab || 'the tab under test'} yet.`;
    $('api-empty').hidden = calls.length > 0;
    const parts = [];
    if (st.recording && st.since) parts.push(`● Recording since ${st.since}`);
    if (st.browser) parts.push(st.browser + (tab ? ` · ${tab}` : ''));
    if (st.dropped) parts.push(`${st.dropped} older calls dropped`);
    $('api-state').textContent = parts.join(' · ');
    $('api-state').title = tab ? `Tab under test: ${tab}` : '';
    if (!st.recording) {
      $('api-warn').textContent = notRecordingText(st);
      $('api-warn').hidden = false;
    }
    consoleLegacy = consoleList.length ? 0 : Number(st.console) || 0;
    renderConsole();
  }
  $('api-count').textContent = calls.length ? `(${calls.length})` : '';
  renderList();
}

// Calls to the same method and path (polling) collapse into one row "×14";
// expanding the group shows each call so any one can still be picked.
function groups() {
  const map = new Map();
  for (const c of calls) {
    const key = `${c.method} ${pathOf(c.url)} ${c.status}`;
    if (!map.has(key)) map.set(key, []);
    map.get(key).push(c);
  }
  return [...map.entries()];
}

function pathOf(url) {
  try { const u = new URL(url); return u.host + u.pathname; } catch { return String(url).split('?')[0]; }
}

function renderList() {
  const ul = $('api-list');
  const rows = [];
  for (const [key, list] of groups()) {
    if (list.length > 1 && !expanded.has(key)) rows.push(groupRow(key, list));
    else for (const c of list) rows.push(callRow(c, list.length > 1 ? key : null));
  }
  ul.replaceChildren(...rows);
  renderPicks();
  const n = selected.size;
  $('api-sel').textContent = n ? `${n} selected` : 'Tick the calls to attach';
  $('api-attach').disabled = !n;
  $('api-attach').textContent = n ? `Attach ${n}` : 'Attach';
}

function statusCell(c) {
  const failed = c.failed ?? (c.status === 0 || c.status >= 400);
  const s = el('span', `api-st ${failed ? 'bad' : 'ok'}`, c.status ? String(c.status) : 'Failed');
  s.title = c.status ? `HTTP ${c.status}` : 'Network error';
  return s;
}

function checkbox(allIds, label) {
  const cb = el('input');
  cb.type = 'checkbox';
  // F10-8: a call already attached (or picked) can't be picked again (E11).
  const taken = attachedIds();
  if (picks) for (const id of picks.calls.keys()) taken.add(id);
  const ids = allIds.filter((id) => !taken.has(id));
  if (!ids.length) { cb.checked = true; cb.disabled = true; cb.setAttribute('aria-label', label); return cb; }
  cb.checked = ids.every((id) => selected.has(id));
  cb.indeterminate = !cb.checked && ids.some((id) => selected.has(id));
  cb.setAttribute('aria-label', label);
  cb.addEventListener('change', () => {
    for (const id of ids) cb.checked ? selected.add(id) : selected.delete(id);
    renderList();
  });
  return cb;
}

function callRow(c, groupKey) {
  const li = el('li', `api-row${groupKey ? ' in-group' : ''}`);
  const label = `${c.method} ${c.url}, ${c.status || 'network error'}`;
  const url = button(pathOf(c.url), 'api-url', () => preview(c, url), `Preview ${label}`);
  url.title = `${c.url}\nPreview (masked)`;
  url.dataset.call = c.id;
  const tag = attachedIds().has(c.id) ? 'Attached' : picks?.calls.has(c.id) ? 'To attach' : '';
  li.append(checkbox([c.id], `${tag ? `${tag}: ` : 'Attach '}${label}`), el('span', 'api-m', c.method), url);
  if (tag) li.append(el('span', 'api-tag', tag));
  li.append(statusCell(c), el('span', 'api-t', c.time ?? ''));
  return li;
}

function groupRow(key, list) {
  const c = list[0];
  const li = el('li', 'api-row group');
  const url = button(pathOf(c.url), 'api-url', () => { expanded.add(key); renderList(); },
    `${c.method} ${pathOf(c.url)}, ${list.length} calls. Show each`);
  url.setAttribute('aria-expanded', 'false');
  li.append(checkbox(list.map((x) => x.id), `Attach all ${list.length} calls to ${c.method} ${pathOf(c.url)}`),
    el('span', 'api-m', c.method), url, el('span', 'api-n', `×${list.length}`), statusCell(c), el('span', 'api-t', list[0].time ?? ''));
  return li;
}

async function preview(c, from) {
  previewFrom = from ?? null;
  $('api-pv-title').textContent = `${c.method} ${c.status || 'network error'}`;
  $('api-pv-body').textContent = 'Loading…';
  $('api-list').hidden = true;
  $('api-q').hidden = true;
  $('api-preview').hidden = false;
  $('api-pv-close').focus();
  try {
    const d = await invoke('api_call', { id: c.id });
    const fmt = (b) => { if (b == null || b === '') return '(empty)'; try { return JSON.stringify(JSON.parse(b), null, 2); } catch { return String(b); } };
    const head = (h) => Object.entries(h ?? {}).map(([k, v]) => `${k}: ${v}`).join('\n');
    $('api-pv-body').textContent = [
      `${d.method} ${d.url}`, '', '— Request headers —', head(d.request?.headers), '', '— Request body —', fmt(d.request?.body),
      '', `— Response ${d.status || 'network error'} —`, head(d.response?.headers), '', fmt(d.response?.body),
    ].join('\n');
  } catch (e) {
    $('api-pv-body').textContent = String(e);
  }
}

// F11-7: the console entries recorded for this run, each with a checkbox;
// errors come pre-ticked (the extension's `suggested`), warnings not.
function renderConsole() {
  const box = $('api-con');
  if (!consoleList.length) {
    box.hidden = !consoleLegacy;
    $('api-con-sum').textContent = consoleLegacy ? `Console: ${plural(consoleLegacy, 'entry', 'entries')} near the calls will be included` : '';
    $('api-con-list').replaceChildren();
    return;
  }
  box.hidden = false;
  consoleSummary();
  $('api-con-list').replaceChildren(...consoleList.map((c) => {
    const li = el('li', 'api-con-row');
    const cb = el('input');
    cb.type = 'checkbox';
    cb.checked = consolePick.has(c.id);
    cb.setAttribute('aria-label', `Include console ${c.level} ${c.time}: ${c.text}`);
    cb.addEventListener('change', () => { cb.checked ? consolePick.add(c.id) : consolePick.delete(c.id); consoleSummary(); });
    const text = el('span', 'api-con-text', c.text);
    text.title = c.text;
    li.append(cb, el('span', `api-st ${c.level === 'error' ? 'bad' : 'warnc'}`, c.level === 'error' ? 'Error' : 'Warning'), text, el('span', 'api-t', c.time ?? ''));
    return li;
  }));
}
const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
function consoleSummary() {
  const errs = consoleList.filter((c) => c.level === 'error').length;
  const warns = consoleList.length - errs;
  const kinds = [errs ? plural(errs, 'error') : '', warns ? plural(warns, 'warning') : ''].filter(Boolean).join(', ');
  $('api-con-sum').textContent = `Console: ${consolePick.size} of ${consoleList.length} included (${kinds})`;
}

function closePreview(focus) {
  const wasOpen = !$('api-preview').hidden;
  $('api-preview').hidden = true;
  $('api-q').hidden = false;
  $('api-list').hidden = !calls.length;
  if (focus && wasOpen) {
    const id = previewFrom?.dataset.call;
    const row = previewFrom?.isConnected ? previewFrom : id ? $('api-list').querySelector(`[data-call="${CSS.escape(id)}"]`) : null;
    (row ?? $('api-q')).focus();
  }
  previewFrom = null;
}

// F10-3: Attach picks the ticked calls (and console entries); they are sent with Save.
function attach() {
  const step = ctx.currentStep();
  if (!step || !selected.size) return;
  if (!picks) picks = { calls: new Map(), consoleIds: null, legacy: false };
  for (const id of selected) {
    const c = calls.find((x) => x.id === id);
    picks.calls.set(id, c ? `${c.method} ${pathOf(c.url)}` : id);
  }
  if (consoleList.length) {
    picks.consoleIds = new Set([...(picks.consoleIds ?? []), ...consoleList.filter((c) => consolePick.has(c.id)).map((c) => c.id)]);
  } else {
    picks.legacy = picks.legacy || consoleLegacy > 0;
  }
  selected = new Set();
  renderList();
  selectPanelTab('note', true);
}

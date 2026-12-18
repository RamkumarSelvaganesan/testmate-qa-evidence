// Fail panel "API calls" tab (spec I4). Calls arrive already masked by the
// extension; the UI only lists, previews and attaches them.
//
// Assumed commands (adapt here when docs/dev/ipc-contract.md names them):
//   api_status → { connected: boolean, browser: string | null, tab: string | null,
//                  recordingSince: string | null, calls: number, dropped: number }
//   api_calls { query } → ApiCall[]  (empty query: failed in the last 60 s, then the 5 most recent)
//   api_call { id } → { id, method, url, status, request: { headers, body }, response: { headers, body } }
//   api_attach { stepId, callIds, console: boolean } → RunView
// ApiCall = { id, method, url, status (0 = network error), durationMs, at, failed }

import { invoke, $, el } from './dom.js';

let ctx = null;            // { getRun, setRun, currentStep, toast, showError, openHowTo }
let calls = [];
let selected = new Set();
let expanded = new Set();  // group keys shown one by one
let searchTimer = 0;
let seq = 0;               // drops answers to an older search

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
  $('api-pv-close').addEventListener('click', closePreview);
  $('api-attach').addEventListener('click', attach);
}

// Called when the Fail panel opens. Other panels have no tabs.
export async function resetApiTab(kind) {
  selected = new Set();
  expanded = new Set();
  calls = [];
  $('api-q').value = '';
  closePreview();
  $('panel-tabs').hidden = kind !== 'fail';
  selectPanelTab('note', false);
  $('api-count').textContent = '';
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
  try {
    [status, calls] = await Promise.all([
      invoke('api_status'),
      invoke('api_calls', { query }).then((r) => (Array.isArray(r) ? r : r?.calls ?? [])),
    ]);
  } catch (e) {
    if (my !== seq) return;
    calls = [];
    status = status ?? { connected: false };
    $('api-state').textContent = String(e);
  }
  if (my !== seq) return;
  render(status ?? {}, query);
}

function render(st, query) {
  const off = !st.connected;
  $('api-empty').hidden = !off && (calls.length > 0 || !!query);
  $('api-q').hidden = off;
  $('api-list').hidden = off || !calls.length;
  if (off) {
    $('api-empty-text').textContent = 'Install the browser extension to record API calls.';
    $('api-howto').hidden = false;
    $('api-state').textContent = '';
  } else {
    $('api-howto').hidden = true;
    $('api-empty-text').textContent = query
      ? `No calls match "${query}".`
      : `No API calls recorded on ${st.tab || 'the tab under test'} yet.`;
    $('api-empty').hidden = calls.length > 0;
    const parts = [];
    if (st.recordingSince) parts.push(`● Recording since ${st.recordingSince}`);
    if (st.browser) parts.push(st.browser + (st.tab ? ` · ${st.tab}` : ''));
    if (st.dropped) parts.push(`${st.dropped} older calls dropped`);
    $('api-state').textContent = parts.join(' · ');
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

function checkbox(ids, label) {
  const cb = el('input');
  cb.type = 'checkbox';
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
  const url = el('button', 'api-url', pathOf(c.url));
  url.type = 'button';
  url.title = `${c.url}\nPreview (masked)`;
  url.setAttribute('aria-label', `Preview ${label}`);
  url.addEventListener('click', () => preview(c));
  li.append(checkbox([c.id], `Attach ${label}`), el('span', 'api-m', c.method), url, statusCell(c), el('span', 'api-t', c.at ?? ''));
  return li;
}

function groupRow(key, list) {
  const c = list[0];
  const li = el('li', 'api-row group');
  const url = el('button', 'api-url', pathOf(c.url));
  url.type = 'button';
  url.setAttribute('aria-expanded', 'false');
  url.setAttribute('aria-label', `${c.method} ${pathOf(c.url)}, ${list.length} calls. Show each`);
  url.addEventListener('click', () => { expanded.add(key); renderList(); });
  li.append(checkbox(list.map((x) => x.id), `Attach all ${list.length} calls to ${c.method} ${pathOf(c.url)}`),
    el('span', 'api-m', c.method), url, el('span', 'api-n', `×${list.length}`), statusCell(c), el('span', 'api-t', list[0].at ?? ''));
  return li;
}

async function preview(c) {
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

function closePreview() {
  $('api-preview').hidden = true;
  $('api-q').hidden = false;
  $('api-list').hidden = !calls.length;
}

async function attach() {
  const step = ctx.currentStep();
  if (!step || !selected.size) return;
  $('api-attach').disabled = true;
  try {
    const run = await invoke('api_attach', { stepId: step.id, callIds: [...selected], console: true });
    ctx.setRun(run);
    ctx.toast(`Attached ${selected.size} API call${selected.size === 1 ? '' : 's'} to step ${step.number}`);
    selected = new Set();
    renderList();
    selectPanelTab('note', true);
  } catch (e) {
    ctx.showError(e);
    $('api-attach').disabled = false;
  }
}

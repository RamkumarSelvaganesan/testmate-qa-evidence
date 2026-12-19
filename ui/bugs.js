// Log bug and Link existing bug (spec K4, K-R2 items 4, 5, 13, 14; K-R3 rules
// 10–14, UX 3, 8, 10). One dialog in the main window: details, "What will be
// sent" (Include rows and the description), the tick, then Create bug.
//   jira_bug_prepare { runId, stepId } → { bugUuid, project, issueType, summary,
//     description, fields: [{ id, name, type, required, options? }], images:
//     [{ evidenceId, fig, thumbId, step, include }], files: [{ id, name, bytes,
//     include }], pending: "none" | "checking" | "needsConfirm", existing: [key] }
//   jira_bug_create { runId, stepId, bugUuid, summary, text, fieldValues,
//     include, confirmed: true, confirmCreate?, omitTestData? } → { status: "created" | "found" |
//     "queued" | "needsConfirm", key?, url?, reason?, linked, partial }
//   F19-1: `reason` is the honest result line (created / found / not linked /
//   files or link not sent). jira_retry { runId, bugUuid } answers with the form,
//   or, for a bug that exists already (F19 P2-1), with a jira_bug_create result.
//   jira_bug_search { runId, text } → [{ key, summary, status }]
//   jira_bug_link { runId, stepId, key } → RunView; jira_bug_unlink → RunView
import { invoke, $, el, button, modalKeys, counter, plural, KEY_RE, KEY_HELP, normKey } from './dom.js';
import { imageRow, fileRow } from './picks.js';

let ctx = null; // { setRun(v), toast(text, ms), openJiraSettings() }
// Edits in an unfinished Log bug, per step, for this session: Cancel or Esc keeps them (like U3).
const bugEdits = new Map(); // stepId → { bugUuid, summary, text, fieldValues }
let job = null; // { runId, stepId, number, prep, opener, onClose, running, done }
let counters = null;

// K-R3 copy.
const T = {
  title: (n) => `Log a bug for step ${n}`,
  again: (k) => `This step already has ${k}. Log another?`,
  checking: 'Checking whether the last try already created this bug…',
  done: (k) => `Bug ${k} created.`,
  queued: "No connection. The bug is saved and will be created when you're back online.",
  empty: 'No bugs match. Try other words or type the key (e.g. QA-123).',
  searchError: (r) => `Couldn't search Jira: ${String(r).replace(/[.\s]+$/, '')}.`,
};

// ---------- Log bug ----------

function resetBug() {
  $('bug-settings').hidden = true;
  for (const id of ['bug-again', 'bug-confirm', 'bug-form', 'bug-link-instead']) $(id).hidden = true;
  $('bug-error').textContent = '';
  $('bug-status').textContent = '';
  $('bug-create').hidden = false;
  $('bug-create').disabled = true;
  $('bug-open').hidden = true;
  $('bug-open').dataset.key = '';
  $('bug-cancel').textContent = 'Cancel';
  $('bug-cancel').disabled = false;
  $('bug-cancel').hidden = false;
  $('bug-checked').checked = false;
  for (const id of ['bug-summary-error', 'bug-text-error']) $(id).textContent = '';
}

/** Open Log bug for a step. `onClose(done)` runs after the dialog closes. */
export async function openLogBug({ runId, stepId, number, opener, onClose, retry = false, bugUuid = null, toNewSite = false }) {
  job = { runId, stepId, number, prep: null, opener: opener ?? document.activeElement, onClose, running: false, done: false };
  resetBug();
  $('bug-title').textContent = T.title(number);
  $('bug-status').textContent = 'Getting the bug form from Jira…';
  $('bug-modal').hidden = false;
  $('bug-cancel').focus();
  let prep;
  try {
    // A queued bug is retried by its bugUuid; jira_retry then returns the jira_bug_prepare shape.
    // F17 P2-1: toNewSite is the tester's explicit "Send to <new site>".
    prep = await invoke(retry ? 'jira_retry' : 'jira_bug_prepare', retry ? { runId, bugUuid, ...(toNewSite ? { toNewSite: true } : {}) } : { runId, stepId });
  } catch (e) {
    if (!job) return;
    const msg = String(e?.message ?? e);
    $('bug-status').textContent = '';
    $('bug-error').textContent = msg;
    $('bug-create').hidden = true;
    $('bug-cancel').textContent = 'Close';
    // b.cantfill: the way out is Link existing bug.
    $('bug-link-instead').hidden = !/Link existing bug/.test(msg);
    // No Bug/Defect type: the way out is Settings → Jira, where the issue-type list shows.
    if (/Settings → Jira/.test(msg) && ctx.openJiraSettings) {
      $('bug-settings').hidden = false;
      $('bug-settings').focus();
      return;
    }
    ($('bug-link-instead').hidden ? $('bug-cancel') : $('bug-link-instead')).focus();
    return;
  }
  if (!job) return;
  // F19 P2-1: the bug exists; Retry now sent its files and link.
  if (prep?.status) { finished(prep); return; }
  job.prep = prep;
  $('bug-status').textContent = '';
  if (prep.pending === 'checking') {
    // K-R2 5: an unresolved draft is reused; the retry only searches.
    $('bug-status').textContent = T.checking;
    fillForm(prep);
    $('bug-form').hidden = true;
    await create(false);
  } else if (prep.pending === 'needsConfirm') {
    fillForm(prep);
    $('bug-form').hidden = true;
    askConfirm();
  } else if ((prep.existing ?? []).length) {
    $('bug-again-q').textContent = T.again(prep.existing.join(', '));
    $('bug-again').hidden = false;
    $('bug-cancel').hidden = true; // the prompt has its own Cancel
    $('bug-create').hidden = true;
    $('bug-again-yes').focus();
  } else {
    fillForm(prep);
    restoreEdits(prep);
    $('bug-summary').focus();
  }
}

function restoreEdits(prep) {
  const e = bugEdits.get(job.stepId);
  if (!e || e.bugUuid !== prep.bugUuid) return;
  $('bug-summary').value = e.summary;
  $('bug-text').value = e.text;
  prefill(e.fieldValues);
  // A left-out image stays left out. The "I checked" tick is not restored (K-R3 16): confirm again.
  for (const cb of $('bug-modal').querySelectorAll('input.bug-inc')) cb.checked = e.include.includes(cb.dataset.id);
  $('bug-checked').checked = false;
  counters.summary.update();
  counters.text.update();
  updateSending();
  updatePreview();
}

function keepEdits() {
  if (!job?.prep || job.done || $('bug-form').hidden) return;
  const p = job.prep;
  const e = { bugUuid: p.bugUuid, summary: $('bug-summary').value, text: $('bug-text').value, fieldValues: fieldValues(), include: included() };
  const shown = [...(p.images ?? []), ...(p.files ?? [])];
  const defaults = shown.filter((x) => x.include !== false).map((x) => x.evidenceId ?? x.id);
  const edited = e.summary !== (p.summary ?? '') || e.text !== (p.text ?? '') || JSON.stringify(e.fieldValues) !== JSON.stringify(p.fieldValues ?? {})
    || [...e.include].sort().join() !== [...defaults].sort().join();
  if (edited) bugEdits.set(job.stepId, e);
}

function fillForm(p) {
  $('bug-summary').value = p.summary ?? '';
  $('bug-text').value = p.text ?? ''; // a reused draft brings back the tester's text
  counters.summary.update();
  counters.text.update();
  $('bug-where').textContent = [p.project && `Project ${p.project}`, p.issueType && `type ${p.issueType}`,
    p.testedKey ? `linked to ${p.testedKey}` : 'no tested issue, so it is not linked'].filter(Boolean).join(', ');
  $('bug-fields').replaceChildren(...(p.fields ?? []).map(fieldRow));
  // F10-16: how the step's Fail severity set the Priority (or why Jira's default stays).
  if (p.priorityNote) {
    const note = el('p', 'hint', p.priorityNote);
    note.id = 'bug-prio-note';
    const prio = $('bug-fields').querySelector('[data-field-wrap="priority"]');
    if (prio) { prio.after(note); prio.querySelector('select')?.setAttribute('aria-describedby', 'bugf-priority-error bug-prio-note'); }
    else $('bug-fields').append(note);
  }
  prefill(p.fieldValues ?? {});
  const imgs = p.images ?? [];
  const mine = imgs.filter((i) => (i.step == null ? i.include !== false : i.step === job.number));
  const other = imgs.filter((i) => !mine.includes(i));
  $('bug-images').replaceChildren(...mine.map((im) => imageRow(im, 'bug-inc')));
  $('bug-other').replaceChildren(...other.map((im) => imageRow(im, 'bug-inc')));
  $('bug-images-sec').hidden = !mine.length;
  $('bug-other-sec').hidden = !other.length;
  $('bug-files').replaceChildren(...(p.files ?? []).map((f) => fileRow(f, 'bug-inc')));
  $('bug-files-h').hidden = !(p.files ?? []).length;
  $('bug-files').hidden = !(p.files ?? []).length;
  // F17-12 / F19 P2-4: the test-data switch, shown when it changes anything.
  $('bug-testdata').checked = p.includeTestData !== false;
  $('bug-testdata-row').hidden = (p.descriptionNoTestData ?? p.description) === p.description;
  $('bug-form').hidden = false;
  $('bug-create').hidden = false;
  updateSending();
  updatePreview();
}

// Only the field types the contract renders; anything else never reaches here (b.cantfill).
function prefill(values) {
  for (const [id, v] of Object.entries(values)) {
    const boxes = $('bug-fields').querySelectorAll(`input[type=checkbox][data-field="${CSS.escape(id)}"]`);
    // Values come in the jira_bug_create shape: { id } for an option, [{ id }] for several.
    const raw = (x) => (x && typeof x === 'object' ? x.id ?? x.value ?? '' : x);
    if (boxes.length) { const on = [].concat(v).map((x) => String(raw(x))); for (const b of boxes) b.checked = on.includes(b.value); continue; }
    const input = $('bug-fields').querySelector(`[data-field="${CSS.escape(id)}"]`);
    if (input && v != null) input.value = String(raw(v));
  }
}

function fieldRow(f) {
  const id = `bugf-${f.id}`;
  const wrap = el(f.type === 'multiselect' ? 'fieldset' : 'label', 'f');
  const name = `${f.name}${f.required ? ' (required)' : ' (optional)'}`;
  let input;
  if (f.type === 'multiselect') {
    wrap.append(el('legend', null, name));
    const box = el('div', 'actions');
    for (const o of f.options ?? []) {
      const l = el('label', 'check');
      const cb = el('input');
      cb.type = 'checkbox';
      cb.value = o.id;
      cb.dataset.field = f.id;
      l.append(cb, document.createTextNode(` ${o.label}`));
      box.append(l);
    }
    wrap.append(box);
  } else {
    wrap.append(document.createTextNode(name));
    if (f.type === 'select') {
      input = el('select');
      const none = el('option', null, f.required ? 'Choose…' : 'Jira default');
      none.value = '';
      input.append(none, ...(f.options ?? []).map((o) => { const x = el('option', null, o.label); x.value = o.id; return x; }));
    } else if (f.type === 'textarea') {
      input = el('textarea');
      input.rows = 2;
      input.dir = 'auto';
    } else {
      input = el('input');
      input.type = f.type === 'number' ? 'number' : f.type === 'date' ? 'date' : 'text';
      if (f.type === 'text') input.dir = 'auto';
      input.autocomplete = 'off';
    }
    input.id = id;
    input.dataset.field = f.id;
    if (f.required) input.setAttribute('aria-required', 'true');
    wrap.append(input);
  }
  const err = el('span', 'field-error');
  err.id = `${id}-error`;
  err.setAttribute('role', 'alert');
  if (input) input.setAttribute('aria-describedby', err.id);
  wrap.append(err);
  wrap.dataset.fieldWrap = f.id;
  return wrap;
}

function fieldValues() {
  const out = {};
  for (const f of job?.prep?.fields ?? []) {
    if (f.type === 'multiselect') {
      out[f.id] = [...$('bug-fields').querySelectorAll(`input[data-field="${CSS.escape(f.id)}"]:checked`)].map((c) => ({ id: c.value }));
      continue;
    }
    const n = $('bug-fields').querySelector(`[data-field="${CSS.escape(f.id)}"]`);
    const v = n ? n.value.trim() : '';
    if (!v) continue;
    out[f.id] = f.type === 'select' ? { id: v } : f.type === 'number' ? Number(v) : v;
  }
  return out;
}

const included = () => [...$('bug-modal').querySelectorAll('input.bug-inc:checked')].map((c) => c.dataset.id);

function updateSending() {
  const all = $('bug-modal').querySelectorAll('input.bug-inc').length;
  $('bug-sending').textContent = `Sending ${included().length} of ${all}`;
  for (const li of $('bug-modal').querySelectorAll('.pv-thumb')) li.classList.toggle('out', !li.querySelector('input').checked);
  $('bug-create').disabled = job?.running || !$('bug-checked').checked;
}

// The description exactly as it goes (F17-11/12, F19 P2-4): with or without
// test data, and with the correlation IDs of the API files still ticked.
function updatePreview() {
  const p = job?.prep;
  const typed = $('bug-text').value.trim();
  let desc = ($('bug-testdata').checked ? p?.description : p?.descriptionNoTestData ?? p?.description) ?? '';
  const files = p?.files ?? [];
  if (files.some((f) => (f.correlationIds ?? []).length)) {
    const on = new Set(included());
    const ids = [...new Set(files.filter((f) => on.has(f.id)).flatMap((f) => f.correlationIds ?? []))];
    const lines = desc.split('\n').filter((l) => !l.startsWith('Correlation IDs: '));
    if (ids.length) {
      const at = lines.findIndex((l) => l.startsWith('Run: '));
      lines.splice(at < 0 ? lines.length : at, 0, `Correlation IDs: ${ids.join(', ')}`);
    }
    desc = lines.join('\n');
  }
  $('bug-preview').textContent = [typed, desc].filter(Boolean).join('\n\n');
}

// Validation the tester can fix here; the backend checks the same rules.
function validate() {
  let first = null;
  const fail = (node, errId, text) => { $(errId).textContent = text; first ??= node; };
  for (const id of ['bug-summary-error', 'bug-text-error']) $(id).textContent = '';
  for (const e of $('bug-fields').querySelectorAll('.field-error')) e.textContent = '';
  if (!$('bug-summary').value.trim()) fail($('bug-summary'), 'bug-summary-error', "Summary can't be empty.");
  else if (counters.summary.check()) fail($('bug-summary'), 'bug-summary-error', counters.summary.check());
  if (counters.text.check()) fail($('bug-text'), 'bug-text-error', counters.text.check());
  const vals = fieldValues();
  for (const f of job.prep.fields ?? []) {
    const v = vals[f.id];
    if (f.required && (v === undefined || (Array.isArray(v) && !v.length))) {
      const wrap = $('bug-fields').querySelector(`[data-field-wrap="${CSS.escape(f.id)}"]`);
      fail(wrap.querySelector('input, select, textarea'), `bugf-${f.id}-error`, `${f.name} is required.`);
    }
  }
  first?.focus();
  return !first;
}

function bodyArgs(confirmCreate) {
  const p = job.prep;
  const formOn = !!$('bug-summary').value;
  const args = {
    runId: job.runId,
    stepId: job.stepId,
    bugUuid: p.bugUuid,
    summary: formOn ? $('bug-summary').value.trim() : p.summary,
    text: $('bug-text').value.trim(),
    fieldValues: fieldValues(),
    include: included(),
    confirmed: true,
    omitTestData: !$('bug-testdata').checked,
  };
  if (confirmCreate) args.confirmCreate = true;
  return args;
}

async function create(confirmCreate) {
  if (!job?.prep || job.running) return;
  if (!$('bug-form').hidden && !validate()) return;
  job.running = true;
  $('bug-error').textContent = '';
  $('bug-confirm').hidden = true;
  $('bug-create').disabled = true;
  $('bug-cancel').disabled = true;
  $('bug-modal').querySelector('[role=dialog]').setAttribute('aria-busy', 'true');
  if (!$('bug-status').textContent) $('bug-status').textContent = 'Creating the bug in Jira…';
  let r = null;
  try {
    r = await invoke('jira_bug_create', bodyArgs(confirmCreate));
  } catch (e) {
    job.running = false;
    $('bug-cancel').disabled = false;
    $('bug-status').textContent = '';
    const msg = String(e?.message ?? e);
    // F19 P2-3: a length refusal shows under Summary, where it can be fixed.
    if (/^Summary is too long/.test(msg) && $('bug-form').hidden === false) {
      $('bug-summary-error').textContent = msg;
      $('bug-modal').querySelector('[role=dialog]').removeAttribute('aria-busy');
      updateSending();
      $('bug-summary').focus();
      return;
    }
    $('bug-error').textContent = msg;
    $('bug-modal').querySelector('[role=dialog]').removeAttribute('aria-busy');
    if ($('bug-form').hidden) $('bug-form').hidden = false;
    updateSending();
    $('bug-create').focus();
    return;
  }
  job.running = false;
  $('bug-modal').querySelector('[role=dialog]').removeAttribute('aria-busy');
  $('bug-cancel').disabled = false;
  if (r?.status === 'needsConfirm') { askConfirm(); return; }
  finished(r);
}

function askConfirm() {
  $('bug-status').textContent = '';
  $('bug-form').hidden = true;
  $('bug-create').hidden = true;
  $('bug-confirm').hidden = false;
  $('bug-confirm-yes').focus();
}

// F19-1: the backend's own result line (created, found, not linked, files or
// link not sent, queued). F19-5: a created bug opens in Jira from here.
async function finished(r) {
  job.done = true;
  bugEdits.delete(job.stepId); // created, found or queued: the draft is spent
  $('bug-form').hidden = true;
  $('bug-confirm').hidden = true;
  $('bug-create').hidden = true;
  $('bug-testdata-row').hidden = true;
  const text = r?.reason || (r?.status === 'queued' ? T.queued : T.done(r?.key ?? ''));
  $('bug-status').textContent = text;
  if (r?.partial) $('bug-error').textContent = '';
  if (r?.key) {
    $('bug-open').hidden = false;
    $('bug-open').dataset.key = r.key;
    $('bug-open').textContent = `Open ${r.key} in Jira`;
  }
  $('bug-cancel').textContent = 'Done';
  $('bug-cancel').focus();
  try {
    const v = await invoke('run_view');
    if (v && v.runId === job?.runId) ctx.setRun(v);
  } catch { /* the next screen refresh catches up */ }
}

function closeBug() {
  if (!job || job.running) return; // Create is running: nothing to close yet
  keepEdits();
  $('bug-modal').hidden = true;
  // F18 P2-2: a form closed without Create lets the background retry go on.
  if (!job.done && job.prep?.bugUuid) invoke('jira_check_close', { bugUuid: job.prep.bugUuid }).catch(() => {});
  const { opener, onClose, done } = job;
  job = null;
  onClose?.(done);
  if (opener?.isConnected && opener.offsetParent) opener.focus();
}

// ---------- Link existing bug ----------

let link = null; // { runId, stepId, number, opener, onClose, lastQuery }

/** Link an existing bug by key or by search (K4, K-R3 rule 9). */
export function openLinkBug({ runId, stepId, number, opener, onClose }) {
  link = { runId, stepId, number, opener: opener ?? document.activeElement, onClose, lastQuery: '', linked: false };
  $('link-title').textContent = `Link existing bug to step ${number}`;
  $('link-q').value = '';
  $('link-go').textContent = 'Search';
  $('link-go').disabled = false; // a link that closed the dialog left it disabled
  $('link-error').textContent = '';
  $('link-status').textContent = '';
  $('link-results').hidden = true;
  $('link-results').replaceChildren();
  $('link-retry').hidden = true;
  $('link-modal').hidden = false;
  $('link-q').focus();
}

const KEYISH = /^[A-Z][A-Z0-9_]*-\d+$/;

async function submitLink(ev) {
  ev.preventDefault();
  if (!link) return;
  $('link-error').textContent = '';
  const raw = $('link-q').value;
  const k = normKey(raw);
  if (KEYISH.test(k)) {
    $('link-q').value = k;
    if (!KEY_RE.test(k)) { $('link-error').textContent = KEY_HELP; $('link-q').focus(); return; }
    await doLink(k, $('link-go'));
    return;
  }
  const len = searchCounter.check();
  if (len) { $('link-error').textContent = len; $('link-q').focus(); return; }
  if (!raw.trim()) { $('link-error').textContent = 'Type a bug key or words from its summary.'; $('link-q').focus(); return; }
  await search(raw.trim());
}

async function search(text) {
  link.lastQuery = text;
  $('link-retry').hidden = true;
  $('link-results').hidden = true;
  $('link-status').textContent = 'Searching Jira…';
  $('link-go').disabled = true;
  let list;
  try {
    list = (await invoke('jira_bug_search', { runId: link.runId, text })) ?? [];
  } catch (e) {
    if (!link) return;
    $('link-go').disabled = false;
    $('link-status').textContent = T.searchError(e?.message ?? e);
    $('link-retry').hidden = false;
    $('link-retry').focus();
    return;
  }
  if (!link) return;
  $('link-go').disabled = false;
  if (!list.length) {
    $('link-status').textContent = T.empty;
    $('link-q').focus();
    return;
  }
  $('link-status').textContent = `${plural(list.length, 'bug')} found.`;
  $('link-results').replaceChildren(...list.map((b) => {
    const li = el('li', 'item');
    const body = el('div', 'grow');
    body.append(el('b', 'mono', b.key), document.createTextNode(' '), el('span', null, b.summary));
    const b2 = button('Link', 'btn small', () => doLink(b.key, b2), `Link ${b.key}: ${b.summary}`);
    li.append(body, el('span', 'chip skip', b.status || ''), b2);
    return li;
  }));
  $('link-results').hidden = false;
  $('link-results').querySelector('button')?.focus();
}

async function doLink(key, btn) {
  btn.disabled = true;
  try {
    const v = await invoke('jira_bug_link', { runId: link.runId, stepId: link.stepId, key });
    if (v) ctx.setRun(v);
    link.linked = true;
    const n = link.number;
    closeLink();
    ctx.toast(`Linked ${key} to step ${n}`, 4000);
  } catch (e) {
    btn.disabled = false;
    $('link-error').textContent = String(e?.message ?? e);
    $('link-q').focus();
  }
}

function closeLink() {
  if (!link) return;
  $('link-modal').hidden = true;
  const { opener, onClose, linked } = link;
  link = null;
  onClose?.(linked);
  if (opener?.isConnected && opener.offsetParent) opener.focus();
}

let searchCounter = null;

export function initBugs(c) {
  ctx = c;
  $('bug-settings').addEventListener('click', () => {
    if (!job) return;
    job.opener = null; // the dialog closes into Settings, not back to the step
    closeBug();
    ctx.openJiraSettings?.();
  });
  counters = {
    summary: counter($('bug-summary'), 'bugSummary', 'Summary'),
    text: counter($('bug-text'), 'bugText', 'Description'),
  };
  searchCounter = counter($('link-q'), 'search', 'Search', $('link-q').parentElement);
  $('bug-cancel').addEventListener('click', closeBug);
  modalKeys($('bug-modal'), closeBug);
  $('bug-create').addEventListener('click', () => create(false));
  $('bug-confirm-yes').addEventListener('click', () => create(true));
  $('bug-check-again').addEventListener('click', () => { $('bug-status').textContent = T.checking; create(false); });
  $('bug-again-no').addEventListener('click', closeBug);
  $('bug-again-yes').addEventListener('click', () => {
    $('bug-again').hidden = true;
    $('bug-cancel').hidden = false;
    fillForm(job.prep);
    $('bug-summary').focus();
  });
  $('bug-link-instead').addEventListener('click', () => {
    const j = { ...job };
    job.onClose = null; // the Link dialog takes over the way back
    closeBug();
    openLinkBug({ runId: j.runId, stepId: j.stepId, number: j.number, opener: j.opener, onClose: j.onClose });
  });
  $('bug-form').addEventListener('submit', (ev) => ev.preventDefault());
  $('bug-modal').addEventListener('change', (ev) => {
    const t = ev.target;
    if (t === $('bug-checked')) { updateSending(); return; }
    // Test data back in adds to what is sent: the tick is cleared (K-R3 16).
    if (t === $('bug-testdata')) {
      if (t.checked) $('bug-checked').checked = false;
      updateSending();
      updatePreview();
      return;
    }
    // The tick is cleared only when an item is added (K-R3 16).
    if (t.classList?.contains('bug-inc') && t.checked) $('bug-checked').checked = false;
    if (t.classList?.contains('bug-inc')) { updateSending(); updatePreview(); }
  });
  $('bug-open').addEventListener('click', () => {
    const key = $('bug-open').dataset.key;
    if (key) invoke('open_link', { what: 'jiraBug', key }).catch((e) => { $('bug-error').textContent = String(e?.message ?? e); });
  });
  $('bug-text').addEventListener('input', updatePreview);
  for (const id of ['bug-summary', 'bug-text']) $(id).addEventListener('input', () => { $(`${id}-error`).textContent = ''; });

  $('link-form').addEventListener('submit', submitLink);
  // The button says what Enter will do: Link for a key, Search for words.
  $('link-q').addEventListener('input', () => {
    $('link-error').textContent = '';
    $('link-go').textContent = KEYISH.test(normKey($('link-q').value)) ? 'Link' : 'Search';
  });
  $('link-retry').addEventListener('click', () => { if (link?.lastQuery) search(link.lastQuery); });
  $('link-cancel').addEventListener('click', closeLink);
  modalKeys($('link-modal'), closeLink);
}

// Upload a run to Jira (spec J2, J3 and J-R1): issue key, privacy check,
// progress with Cancel, result.
//   jira_prepare { runId, issueKey?, export? } / jira_retry { runId, issueKey? } →
//     { prepareId, issueKey, needsExport, images: [{ evidenceId, fig, thumbId }],
//       files: [{ id, name, bytes, kind }], uploadLimit | null } or an error string.
//     needsExport without export: true → no files; "Export and upload" asks again.
//   jira_upload { prepareId, runId, issueKey, leaveOut, files, confirmed: true } →
//     { status: "uploaded" | "queued" | "cancelled", reasonCode?, reason?, issueUrl? }
//   jira_cancel; event jira-progress { file, done, total }
import { invoke, $, el, listen, modalKeys, bytes, thumb } from './dom.js';

export const KEY_RE = /^[A-Z][A-Z0-9_]+-\d+$/;

let ctx = null; // { openJiraSettings() }
let job = null; // { runId, issueKey, retry, prep, opener, onDone }

// Only a 401 (bad or expired token) offers Jira settings, never jumping there (J-D).
// A 403 is a permission on the issue: Settings can't help.
const AUTH = /\b401\b|token|unauthori[sz]ed|credential/i;

// ---------- 1. issue key ----------

let keyResolve = null;

function askKey(initial) {
  $('jira-key-input').value = initial ?? '';
  $('jira-key-error').textContent = '';
  $('jira-key-modal').hidden = false;
  $('jira-key-input').focus();
  return new Promise((res) => { keyResolve = res; });
}

function closeKey(value) {
  $('jira-key-modal').hidden = true;
  const r = keyResolve;
  keyResolve = null;
  r?.(value);
}

function submitKey(ev) {
  ev.preventDefault();
  const v = $('jira-key-input').value.trim();
  if (!KEY_RE.test(v)) {
    $('jira-key-error').textContent = 'Use the format ABC-123: project key in capitals, dash, number.';
    $('jira-key-input').focus();
    return;
  }
  closeKey(v);
}

// ---------- 2. privacy check ----------

/** Ask for an issue key on its own (Home → Change issue key). */
export const askIssueKey = (initial) => askKey(initial);

/**
 * Start an upload. `retry` reopens the check for a queued item (jira_retry,
 * with `issueKey` when the tester changed it). `exportFirst` (the button read
 * "Export and upload") exports a new version before the check.
 */
export async function startUpload({ runId, issueKey, retry = false, exportFirst = false, opener, onDone }) {
  job = { runId, issueKey: issueKey ?? '', retry, prep: null, opener: opener ?? document.activeElement, onDone };
  if (!retry && !KEY_RE.test(job.issueKey)) {
    const k = await askKey(job.issueKey);
    if (!k) { job.opener?.focus?.(); job = null; return; }
    job.issueKey = k;
  }
  await prepare(exportFirst);
}

async function prepare(exportFirst) {
  const { runId, retry, issueKey } = job;
  openPrivacy(exportFirst ? 'Exporting a new version, then checking the issue on Jira…'
    : issueKey ? `Checking ${issueKey} on Jira…` : 'Checking the issue on Jira…');
  try {
    const args = { runId };
    if (issueKey) args.issueKey = issueKey;
    if (exportFirst) args.export = true;
    const prep = retry && !exportFirst ? await invoke('jira_retry', args) : await invoke('jira_prepare', args);
    if (!job) return;
    job.prep = prep;
    job.issueKey = prep?.issueKey || job.issueKey;
    if (prep?.needsExport && !(prep.files ?? []).length) needsExport();
    else fillPrivacy(prep);
  } catch (e) {
    if (job) privacyFailed(e);
  }
}

// The run changed since its last export (J-R1 item 10, J-R2 item 3).
function needsExport() {
  $('privacy-status').textContent = '';
  $('privacy-sub').textContent = 'This run changed since its last export. Export a new version, then check it before upload.';
  $('privacy-upload').hidden = true;
  $('privacy-export').hidden = false;
  $('privacy-export').focus();
}

function openPrivacy(status) {
  $('privacy-title').textContent = 'Check before upload';
  $('privacy-sub').textContent = '';
  $('privacy-status').textContent = status;
  $('privacy-error').textContent = '';
  $('privacy-settings').hidden = true;
  $('privacy-body').hidden = true;
  $('privacy-confirm').checked = false;
  $('privacy-upload').disabled = true;
  $('privacy-upload').hidden = false;
  $('privacy-export').hidden = true;
  $('privacy-cancel').textContent = 'Cancel';
  $('privacy-modal').hidden = false;
  $('privacy-cancel').focus();
}

function privacyFailed(e) {
  const msg = String(e?.message ?? e);
  $('privacy-status').textContent = '';
  $('privacy-error').textContent = msg;
  $('privacy-settings').hidden = !AUTH.test(msg);
  $('privacy-cancel').textContent = 'Close';
  $('privacy-cancel').focus();
}

function fillPrivacy(p) {
  $('privacy-status').textContent = '';
  $('privacy-sub').textContent = `Uploading to ${job.issueKey}. Leave out anything that shows personal data.`;
  const images = p?.images ?? [];
  const files = p?.files ?? [];
  $('privacy-images-h').textContent = `Images (${images.length})`;
  $('privacy-images-h').hidden = !images.length;
  $('privacy-images').replaceChildren(...images.map((im) => {
    const li = el('li', 'pv-thumb');
    li.dataset.evidence = im.evidenceId;
    const img = el('img');
    img.alt = im.fig ? `Screenshot ${im.fig}` : 'Screenshot';
    img.width = 128;
    img.height = 80;
    thumb(im.thumbId ?? im.evidenceId).then((src) => { if (src) img.src = src; }).catch(() => {});
    const lab = el('label', 'check');
    const cb = el('input');
    cb.type = 'checkbox';
    cb.className = 'pv-leave';
    cb.dataset.evidence = im.evidenceId;
    lab.append(cb, el('span', null, 'Leave out'));
    lab.setAttribute('aria-label', `Leave out ${im.fig || 'this image'}`);
    li.append(img, el('span', 'hint', im.fig ?? ''), lab);
    return li;
  }));
  $('privacy-files').replaceChildren(...files.map((f) => {
    const li = el('li', 'item');
    const lab = el('label', 'check grow');
    const cb = el('input');
    cb.type = 'checkbox';
    cb.checked = true;
    cb.className = 'pv-file';
    cb.dataset.file = f.id;
    cb.dataset.kind = f.kind;
    lab.append(cb, el('span', 'mono', f.name));
    lab.setAttribute('aria-label', `Include ${f.name}`);
    li.append(lab, el('span', 'hint', bytes(f.bytes)));
    return li;
  }));
  $('privacy-limit').textContent = p?.uploadLimit ? `This Jira site takes files up to ${bytes(p.uploadLimit)}.` : '';
  $('privacy-body').hidden = false;
  updateTotal();
  ($('privacy-images').querySelector('input') ?? $('privacy-files').querySelector('input') ?? $('privacy-confirm')).focus();
}

function updateTotal() {
  const files = job?.prep?.files ?? [];
  const on = new Set(chosenFiles());
  const total = files.filter((f) => on.has(f.id)).reduce((a, f) => a + (f.bytes || 0), 0);
  $('privacy-total').textContent = `${on.size} of ${files.length} files · ${bytes(total)}`;
  for (const li of $('privacy-images').children) li.classList.toggle('out', li.querySelector('input').checked);
  for (const li of $('privacy-files').children) li.classList.toggle('out', !li.querySelector('input').checked);
}

const chosenFiles = () => [...$('privacy-files').querySelectorAll('input:checked')].map((c) => c.dataset.file);
const leftOut = () => [...$('privacy-images').querySelectorAll('input:checked')].map((c) => c.dataset.evidence);

function onToggle(ev) {
  const cb = ev.target;
  if (!(cb instanceof HTMLInputElement) || cb.id === 'privacy-confirm') return;
  $('privacy-error').textContent = '';
  // Leaving out every report file is refused (J3): the last one stays on.
  if (!hasReport()) {
    cb.checked = true;
    $('privacy-error').textContent = 'Keep the Word or PDF report.';
  }
  // Any change means the tester checks again.
  $('privacy-confirm').checked = false;
  $('privacy-upload').disabled = true;
  updateTotal();
}

// True while at least one report file (Word or PDF) is kept.
const REPORT_KINDS = ['docx', 'pdf'];
function hasReport() {
  const files = [...$('privacy-files').querySelectorAll('input.pv-file')];
  const reports = files.filter((c) => REPORT_KINDS.includes(c.dataset.kind));
  return !reports.length || reports.some((c) => c.checked);
}

function closePrivacy() {
  $('privacy-modal').hidden = true;
  const opener = job?.opener;
  job = null;
  opener?.focus?.();
}

// ---------- 3. progress and result ----------

const progressRows = new Map(); // file name → { bar, pct }

async function upload() {
  if (!job?.prep || !$('privacy-confirm').checked || !hasReport()) return;
  const files = chosenFiles();
  const leaveOut = leftOut();
  const { runId, issueKey, prep } = job;
  $('privacy-modal').hidden = true;
  openProgress(issueKey, (prep.files ?? []).filter((f) => files.includes(f.id)));
  let r = null;
  let err = null;
  try {
    r = await invoke('jira_upload', { prepareId: prep.prepareId, runId, issueKey, leaveOut, files, confirmed: true });
  } catch (e) {
    err = e;
  }
  showResult(r, err);
}

function openProgress(key, files) {
  $('jira-progress-title').textContent = `Uploading to ${key}`;
  $('jira-progress-text').textContent = 'Uploading…';
  $('jira-progress-detail').textContent = '';
  $('jira-result-url-row').hidden = true;
  $('jira-progress-settings').hidden = true;
  $('jira-cancel').hidden = false;
  $('jira-cancel').disabled = false;
  $('jira-progress-close').hidden = true;
  progressRows.clear();
  $('jira-progress-list').replaceChildren(...files.map((f) => {
    const li = el('li', 'pg-row');
    const name = el('span', 'mono grow', f.name);
    const bar = el('progress');
    bar.max = 1;
    bar.value = 0;
    bar.setAttribute('aria-label', f.name);
    const pct = el('span', 'hint pg-pct', 'Waiting');
    progressRows.set(f.name, { bar, pct });
    li.append(name, bar, pct);
    return li;
  }));
  $('jira-progress-modal').hidden = false;
  $('jira-cancel').focus();
}

function onProgress(p) {
  if ($('jira-progress-modal').hidden || !p) return;
  const row = progressRows.get(p.file);
  if (!row) return;
  const total = Number(p.total) || 0;
  const done = Number(p.done) || 0;
  row.bar.max = total || 1;
  row.bar.value = total ? Math.min(done, total) : 0;
  row.pct.textContent = total && done >= total ? '✓ Sent' : total ? `${Math.round((done / total) * 100)}%` : 'Sending';
}

// What each reasonCode means for the tester (J-R2 item 8).
const REASON = {
  network: () => "Can't reach Jira. It tries again when the network is back.",
  rateLimited: () => 'Jira is busy. It tries again shortly.',
  auth: () => 'Jira did not accept your token.',
  forbidden: (k) => `You can't attach files or comment on ${k}.`,
  notFound: (k) => `Issue ${k} not found, or you can't see it.`,
  tooLarge: () => 'Too large for this Jira site.',
  attachmentsOff: () => 'Attachments are turned off on this Jira site.',
  cancelled: () => 'Upload cancelled. Files already sent stay; the next try sends the rest.',
};
const WAITS = { network: 1, rateLimited: 1 };

function showResult(r, err) {
  $('jira-cancel').hidden = true;
  $('jira-progress-close').hidden = false;
  const key = job?.issueKey ?? '';
  const code = err ? null : r?.reasonCode ?? (r?.status === 'cancelled' ? 'cancelled' : null);
  const reason = err ? String(err?.message ?? err) : r?.reason ?? '';
  if (job) job.result = { status: err ? 'error' : r?.status, issueKey: key };
  let text = '';
  let detail = '';
  if (!err && r?.status === 'uploaded') {
    for (const { bar, pct } of progressRows.values()) { bar.value = bar.max; pct.textContent = '✓ Sent'; }
    $('jira-progress-title').textContent = `Uploaded to ${key}`;
    text = `✓ The report and one comment are on ${key}.`;
    $('jira-result-url').textContent = r.issueUrl ?? '';
    $('jira-copy-link').setAttribute('aria-label', `Copy link to ${key}`);
    $('jira-open-issue').setAttribute('aria-label', `Open in Jira: ${key}`);
    $('jira-open-issue').dataset.run = job?.runId ?? '';
    $('jira-result-url-row').hidden = !r.issueUrl;
  } else {
    $('jira-progress-title').textContent = r?.status === 'cancelled' ? 'Upload cancelled' : 'Not uploaded';
    text = (code && REASON[code]?.(key)) || reason || 'Not uploaded.';
    if (reason && reason !== text) detail = reason;
    if (r?.status === 'queued') {
      detail = [detail, WAITS[code] ? 'It waits under Recent runs on Home.' : 'It waits under Recent runs on Home until you fix it.'].filter(Boolean).join(' ');
    }
  }
  $('jira-progress-text').textContent = text;
  $('jira-progress-detail').textContent = detail;
  $('jira-progress-settings').hidden = !(code === 'auth' || (!code && AUTH.test(reason)));
  $('jira-progress-close').focus();
}

function closeProgress() {
  if (!$('jira-cancel').hidden) return; // still uploading: use Cancel
  $('jira-progress-modal').hidden = true;
  const { opener, onDone, result } = job ?? {};
  job = null;
  onDone?.(result);
  if (opener?.isConnected) opener.focus();
}

// ---------- wiring ----------

export function initJira(c) {
  ctx = c;
  $('jira-key-form').addEventListener('submit', submitKey);
  $('jira-key-cancel').addEventListener('click', () => closeKey(null));
  $('jira-key-input').addEventListener('input', () => { $('jira-key-error').textContent = ''; });
  modalKeys($('jira-key-modal'), () => closeKey(null));

  $('privacy-modal').addEventListener('change', onToggle);
  $('privacy-confirm').addEventListener('change', () => {
    $('privacy-upload').disabled = !$('privacy-confirm').checked || !job?.prep || !hasReport();
  });
  $('privacy-upload').addEventListener('click', upload);
  $('privacy-export').addEventListener('click', () => { if (job) prepare(true); });
  $('privacy-cancel').addEventListener('click', closePrivacy);
  $('privacy-settings').addEventListener('click', () => { closePrivacy(); ctx.openJiraSettings(); });
  modalKeys($('privacy-modal'), closePrivacy);

  $('jira-cancel').addEventListener('click', async () => {
    $('jira-cancel').disabled = true;
    $('jira-progress-text').textContent = 'Stopping after the current file…';
    try { await invoke('jira_cancel'); } catch { /* the upload call reports the outcome */ }
  });
  $('jira-progress-close').addEventListener('click', closeProgress);
  $('jira-progress-settings').addEventListener('click', () => { closeProgress(); ctx.openJiraSettings(); });
  $('jira-open-issue').addEventListener('click', () => invoke('open_link', { what: 'jiraIssue', runId: $('jira-open-issue').dataset.run })
    .catch((e) => { $('jira-progress-detail').textContent = String(e?.message ?? e); }));
  $('jira-copy-link').addEventListener('click', () => navigator.clipboard.writeText($('jira-result-url').textContent).then(
    () => { $('jira-progress-text').textContent = 'Link copied.'; },
    () => { $('jira-progress-text').textContent = 'Could not copy. Select the link and copy it.'; }));
  modalKeys($('jira-progress-modal'), () => { if ($('jira-cancel').hidden) closeProgress(); else $('jira-cancel').click(); });

  listen('jira-progress', onProgress);
}

// Upload a run to Jira (spec J2, J3 and J-R1): issue key, privacy check,
// progress with Cancel, result.
//   jira_prepare { runId, issueKey?, export? } / jira_retry { runId, issueKey? } →
//     { prepareId, issueKey, needsExport, images: [{ evidenceId, fig, thumbId }],
//       files: [{ id, name, bytes, kind }], uploadLimit | null } or an error string.
//     needsExport without export: true → no files; "Export and upload" asks again.
//   Section K (U10): every image and file row carries include: true; the tester
//   unticks what must not go.
//   jira_upload { prepareId, runId, issueKey, include: [evidenceId | fileId], confirmed: true } →
//     { status: "uploaded" | "uploadedLocalFail" | "queued" | "cancelled", reasonCode?, reason?, issueUrl? }
//   jira_cancel (stops now: the file in flight ends); event jira-progress
//     { file, done, total } or { file, waiting: seconds } (a 429 wait, F18-12)
//   jira_check_close { prepareId } when the check closes without Upload (F18 P2-2)
//   Result (F17-5, F17 P2-2/3): sent [file names], leftOut [names], fallback
//     pdfOnly | pdfJpeg | wordOnly | wordJpeg. Rows are marked from `sent` only.
import { invoke, $, el, listen, modalKeys, bytes, KEY_RE, KEY_HELP, normKey } from './dom.js';
import { imageRow, fileRow } from './picks.js';

export { KEY_RE };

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

// U8: trim, capitals, then the core rule; the error shows under the field.
function submitKey(ev) {
  ev.preventDefault();
  const v = normKey($('jira-key-input').value);
  $('jira-key-input').value = v;
  if (!KEY_RE.test(v)) {
    $('jira-key-error').textContent = KEY_HELP;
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
export async function startUpload({ runId, issueKey, retry = false, exportFirst = false, toNewSite = false, opener, onDone, onClose }) {
  // F18 P2-6: a double click or held Enter opens one check, never two.
  if (job) return;
  // onClose (section L, P6): runs once whenever the check ends, sent or not.
  job = { runId, issueKey: issueKey ?? '', retry, prep: null, opener: opener ?? document.activeElement, onDone, onClose, toNewSite };
  if (!retry && !KEY_RE.test(job.issueKey)) {
    const k = await askKey(job.issueKey);
    if (!k) { job.opener?.focus?.(); const c = job.onClose; job = null; c?.(); return; }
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
    if (retry && job.toNewSite) args.toNewSite = true;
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
  $('privacy-files-error').textContent = '';
  $('privacy-settings').hidden = true;
  $('privacy-change-key').hidden = true;
  $('privacy-body').hidden = true;
  $('privacy-confirm').checked = false;
  $('privacy-upload').disabled = true;
  $('privacy-upload').hidden = false;
  $('privacy-export').hidden = true;
  $('privacy-cancel').textContent = 'Cancel';
  $('privacy-modal').hidden = false;
  $('privacy-cancel').focus();
}

// F17-9: the check could not open: say so plainly, and offer the way out.
function privacyFailed(e) {
  const msg = String(e?.message ?? e);
  $('privacy-title').textContent = "Can't upload yet";
  $('privacy-status').textContent = '';
  $('privacy-error').textContent = msg;
  $('privacy-settings').hidden = !AUTH.test(msg);
  // An issue that is missing or not yours: another key may be the answer.
  $('privacy-change-key').hidden = !(/\b40[34]\b|not found|can't see it|refused access|can't (add|attach)/i.test(msg));
  $('privacy-cancel').textContent = 'Close';
  ($('privacy-change-key').hidden ? $('privacy-cancel') : $('privacy-change-key')).focus();
}

function fillPrivacy(p) {
  $('privacy-status').textContent = '';
  // F17 P2-1: name the site, so a check for one Jira never goes to another unseen.
  $('privacy-sub').textContent = `Uploading to ${job.issueKey}${p?.site ? ` on ${p.site}` : ''}. Untick anything that shows personal data.`;
  const images = p?.images ?? [];
  const files = p?.files ?? [];
  $('privacy-images-h').textContent = `Images (${images.length})`;
  $('privacy-images-h').parentElement.hidden = !images.length;
  $('privacy-images').replaceChildren(...images.map((im) => imageRow(im, 'pv-inc')));
  $('privacy-files').replaceChildren(...files.map((f) => {
    const li = fileRow(f, 'pv-file pv-inc');
    const cb = li.querySelector('input');
    cb.dataset.file = f.id;
    cb.dataset.kind = f.kind;
    // F17-7: the "keep a report" rule is read out with the report ticks.
    if (REPORT_KINDS.includes(f.kind)) cb.setAttribute('aria-describedby', 'privacy-files-error');
    // F17-4: API and console rows say where they go; a report-only row has no file size.
    const size = li.querySelector('.hint');
    if (f.sentAs === 'report') size.textContent = 'in the report';
    else if (f.sentAs === 'reportAndFile') size.textContent = `${bytes(f.bytes)} · in the report and as a file`;
    if (f.kind === 'zip') size.dataset.zip = '1';
    return li;
  }));
  $('privacy-limit').textContent = p?.uploadLimit ? `This Jira site takes files up to ${bytes(p.uploadLimit)}.` : '';
  $('privacy-body').hidden = false;
  updateTotal();
  ($('privacy-images').querySelector('input') ?? $('privacy-files').querySelector('input') ?? $('privacy-confirm')).focus();
}

// The images zip holds the ticked images only (F17-6): its size follows the ticks.
function zipBytes(on) {
  const images = job?.prep?.images ?? [];
  if (!images.some((i) => i.bytes)) return null;
  return images.filter((i) => on.has(i.evidenceId)).reduce((a, i) => a + (i.bytes || 0), 0);
}

// "Sending k of n" (U10): every image and file counts as one item.
function updateTotal() {
  const files = job?.prep?.files ?? [];
  const all = [...$('privacy-modal').querySelectorAll('input.pv-inc')];
  const on = new Set(included());
  const zip = zipBytes(on);
  const size = (f) => (f.sentAs === 'report' ? 0 : f.kind === 'zip' && zip !== null ? zip : f.bytes || 0);
  const total = files.filter((f) => on.has(f.id)).reduce((a, f) => a + size(f), 0);
  const zipHint = $('privacy-files').querySelector('[data-zip]');
  if (zipHint && zip !== null) zipHint.textContent = bytes(zip);
  $('privacy-total').textContent = `Sending ${on.size} of ${all.length} · ${bytes(total)}`;
  for (const ul of [$('privacy-images'), $('privacy-files')]) {
    for (const li of ul.children) li.classList.toggle('out', !li.querySelector('input').checked);
  }
}

const included = () => [...$('privacy-modal').querySelectorAll('input.pv-inc:checked')].map((c) => c.dataset.id);

function onToggle(ev) {
  const cb = ev.target;
  if (!(cb instanceof HTMLInputElement) || cb.id === 'privacy-confirm') return;
  $('privacy-error').textContent = '';
  $('privacy-files-error').textContent = '';
  // Leaving out every report file is refused (J3): the last one stays on, and nothing changed,
  // so the "I checked" tick stays too. F17-7: the message sits under Files.
  let refused = false;
  if (!hasReport()) {
    cb.checked = true;
    refused = true;
    $('privacy-files-error').textContent = 'Keep the Word or PDF report.';
  }
  // The tick is cleared only when an item is added (K-R3 16): the tester checks it again.
  if (cb.checked && !refused) {
    $('privacy-confirm').checked = false;
    $('privacy-upload').disabled = true;
  }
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
  // F18 P2-2: the background retry may send this run again.
  const prepareId = job?.prep?.prepareId;
  if (prepareId) invoke('jira_check_close', { prepareId }).catch(() => {});
  const closed = job?.onClose;
  job = null;
  opener?.focus?.();
  closed?.();
}

// ---------- 3. progress and result ----------

const progressRows = new Map(); // file name → { bar, pct }

async function upload() {
  // F18 P2-6: one upload per check, whatever the clicks.
  if (!job?.prep || job.sending || !$('privacy-confirm').checked || !hasReport()) return;
  job.sending = true;
  const include = included();
  const { runId, issueKey, prep } = job;
  $('privacy-modal').hidden = true;
  // F17-4: rows only inside the report are not attached: no progress row for them.
  openProgress(issueKey, (prep.files ?? []).filter((f) => include.includes(f.id) && f.sentAs !== 'report'));
  let r = null;
  let err = null;
  try {
    r = await invoke('jira_upload', { prepareId: prep.prepareId, runId, issueKey, include, confirmed: true });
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
  $('jira-stop-confirm').hidden = true;
  $('jira-progress-close').hidden = true;
  progressRows.clear();
  $('jira-copy-status').textContent = '';
  $('jira-progress-text').textContent = files.length ? `Uploading file 1 of ${files.length}…` : 'Uploading…';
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
  // Late events after the result (or a closed dialog) change nothing.
  if ($('jira-progress-modal').hidden || !p || $('jira-cancel').hidden) return;
  if ($('jira-cancel').disabled) return; // stopping: keep "Stopping…"
  // F18-12: a 429 wait shows as a countdown, not as a frozen bar.
  if (p.waiting) {
    $('jira-progress-text').textContent = `Jira is busy. Trying again in ${p.waiting} s.`;
    return;
  }
  const row = progressRows.get(p.file);
  if (!row) return;
  const total = Number(p.total) || 0;
  const done = Number(p.done) || 0;
  row.bar.max = total || 1;
  row.bar.value = total ? Math.min(done, total) : 0;
  row.done = total > 0 && done >= total;
  row.pct.textContent = row.done ? '✓ Sent' : total ? `${Math.round((done / total) * 100)}%` : 'Sending';
  const names = [...progressRows.keys()];
  const k = names.filter((n) => progressRows.get(n).done).length;
  $('jira-progress-text').textContent = k >= names.length ? 'Adding the comment…' : `Uploading file ${Math.min(k + 1, names.length)} of ${names.length}…`;
}

// What each reasonCode means for the tester (J-R2 item 8).
const REASON = {
  network: () => "Can't reach Jira. It tries again when the network is back.",
  server: () => 'Jira had a problem. It tries again by itself.',
  rejected: () => 'Jira refused the upload.',
  rateLimited: () => 'Jira is busy. It tries again shortly.',
  auth: () => 'Jira did not accept your token.',
  forbidden: (k) => `You can't attach files or comment on ${k}.`,
  notFound: (k) => `Issue ${k} not found, or you can't see it.`,
  tooLarge: () => 'Too large for this Jira site.',
  attachmentsOff: () => 'Attachments are turned off on this Jira site.',
};
const WAITS = { network: 1, rateLimited: 1, server: 1 };
const FALLBACK = {
  pdfOnly: 'All files together were too large for this Jira site, so only the PDF report was sent.',
  pdfJpeg: 'All files together were too large for this Jira site, so only the PDF report was sent, with JPEG images.',
  wordOnly: 'All files together were too large for this Jira site, so only the Word report was sent.',
  wordJpeg: 'All files together were too large for this Jira site, so only the Word report was sent, with JPEG images.',
};

function showResult(r, err) {
  $('jira-cancel').hidden = true;
  $('jira-stop-confirm').hidden = true;
  $('jira-progress-close').hidden = false;
  const key = job?.issueKey ?? '';
  const code = err ? null : r?.reasonCode ?? (r?.status === 'cancelled' ? 'cancelled' : null);
  const reason = err ? String(err?.message ?? err) : r?.reason ?? '';
  if (job) job.result = { status: err ? 'error' : r?.status, issueKey: key };
  let text = '';
  let detail = '';
  if (!err && (r?.status === 'uploaded' || r?.status === 'uploadedLocalFail')) {
    // F17 P2-2: "✓ Sent" only for files Jira really got.
    const sent = new Set(r.sent ?? [...progressRows.keys()]);
    for (const [name, { bar, pct }] of progressRows) {
      const ok = sent.has(name);
      bar.value = ok ? bar.max : 0;
      pct.textContent = ok ? '✓ Sent' : r.fallback ? 'Not sent: too large' : 'Not sent';
    }
    $('jira-progress-title').textContent = `Uploaded to ${key}`;
    const n = sent.size;
    text = `✓ ${n === 1 ? '1 file' : `${n} files`} and one comment are on ${key}.`;
    const lines = [];
    if (r.fallback && FALLBACK[r.fallback]) lines.push(FALLBACK[r.fallback]);
    if ((r.leftOut ?? []).length) lines.push(`Left out: ${r.leftOut.join(', ')}.`);
    // E10: the upload worked but the local record could not be written. Never queued.
    if (r.status === 'uploadedLocalFail') lines.push(r.reason || `Uploaded to ${key}; the local record could not be updated`);
    detail = lines.join(' ');
    $('jira-result-url').textContent = r.issueUrl ?? '';
    $('jira-copy-link').setAttribute('aria-label', `Copy link to ${key}`);
    $('jira-open-issue').setAttribute('aria-label', `Open in Jira: ${key}`);
    $('jira-open-issue').dataset.run = job?.runId ?? '';
    $('jira-result-url-row').hidden = !r.issueUrl;
  } else {
    const stopped = r?.status === 'cancelled';
    $('jira-progress-title').textContent = stopped ? 'Upload stopped' : 'Not uploaded';
    // The backend's Stop text says exactly what reached the issue (F18-3).
    text = stopped ? reason || 'Upload stopped.' : (code && REASON[code]?.(key)) || reason || 'Not uploaded.';
    if (!stopped && reason && reason !== text) detail = reason;
    if (stopped && /Retry now/.test(reason)) detail = 'It stays on Home as "Not uploaded · stopped".';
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
  const { opener, onDone, onClose, result } = job ?? {};
  job = null;
  onDone?.(result);
  if (opener?.isConnected) opener.focus();
  onClose?.();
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
  // F17-8: all images in or out at once (adding back clears the tick, K-R3 16).
  const setAll = (on) => {
    let added = false;
    for (const cb of $('privacy-images').querySelectorAll('input.pv-inc')) {
      if (cb.checked !== on) { cb.checked = on; added ||= on; }
    }
    if (added) { $('privacy-confirm').checked = false; $('privacy-upload').disabled = true; }
    updateTotal();
  };
  $('privacy-none').addEventListener('click', () => setAll(false));
  $('privacy-all').addEventListener('click', () => setAll(true));
  // F17-9: a missing or forbidden issue → try another key without leaving.
  $('privacy-change-key').addEventListener('click', async () => {
    if (!job) return;
    const k = await askKey(job.issueKey);
    if (!k || !job) { $('privacy-change-key').focus(); return; }
    job.issueKey = k;
    await prepare(false);
  });
  $('privacy-settings').addEventListener('click', () => { closePrivacy(); ctx.openJiraSettings(); });
  modalKeys($('privacy-modal'), closePrivacy);

  // U9: Cancel asks first; "Keep uploading" is the safe default.
  $('jira-cancel').addEventListener('click', () => {
    $('jira-stop-confirm').hidden = false;
    $('jira-stop-no').focus();
  });
  $('jira-stop-no').addEventListener('click', () => { $('jira-stop-confirm').hidden = true; $('jira-cancel').focus(); });
  $('jira-stop-yes').addEventListener('click', async () => {
    $('jira-stop-confirm').hidden = true;
    $('jira-cancel').disabled = true;
    $('jira-progress-text').textContent = 'Stopping…';
    $('jira-progress-title').tabIndex = -1;
    $('jira-progress-title').focus();
    try { await invoke('jira_cancel'); } catch { /* the upload call reports the outcome */ }
  });
  $('jira-progress-close').addEventListener('click', closeProgress);
  $('jira-progress-settings').addEventListener('click', () => { closeProgress(); ctx.openJiraSettings(); });
  $('jira-open-issue').addEventListener('click', () => invoke('open_link', { what: 'jiraIssue', runId: $('jira-open-issue').dataset.run })
    .catch((e) => { $('jira-progress-detail').textContent = String(e?.message ?? e); }));
  // F18-10: the copy status has its own line; the result text stays.
  $('jira-copy-link').addEventListener('click', () => navigator.clipboard.writeText($('jira-result-url').textContent).then(
    () => { $('jira-copy-status').textContent = 'Link copied.'; },
    () => { $('jira-copy-status').textContent = 'Could not copy. Select the link and copy it.'; }));
  // U9: Esc during an upload does nothing (only closes the Stop question); after it, Esc closes.
  modalKeys($('jira-progress-modal'), () => {
    if ($('jira-cancel').hidden) closeProgress();
    else if (!$('jira-stop-confirm').hidden) $('jira-stop-no').click();
  });

  listen('jira-progress', onProgress);
}

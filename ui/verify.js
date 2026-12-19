// Verify a run folder (spec K3, K-R3 UX 6, F15 fixes): from a Recent runs row ("Verify
// files") or the "Verify a run folder…" link under Recent runs.
//   verify_run { folder?, runId? } → { rows: [{ path, display, oddName, state }], summary, exitCode,
//     manifestVersion, reportVersion, runId, manifestSha256, appVersion?, exportedAt?, folder,
//     folderDisplay, jiraKey?, resultText } | null (folder picker cancelled);
//     errors are plain sentences; event verify-progress { done, total }.
//   verify_cancel → stops the running check (verify_run then fails; the answer is ignored).
//   verify_against_jira { folder } → { result, key, version, versions, latest, author?, created?, line }.
// Nothing is repaired or rewritten. Names come escaped from Rust (`display`): they are shown as
// text, never as HTML, and never unescaped (P2-2).
import { invoke, $, el, modalKeys } from './dom.js';

// K-R3 copy v.rows (+ F15: not a regular file, can't read, name clash).
const STATE = {
  unchanged: { label: 'Unchanged', cls: 'ok' },
  changed: { label: 'Changed', cls: 'bad' },
  missing: { label: 'Missing', cls: 'bad' },
  unreadable: { label: "Can't read", cls: 'bad' },
  extra: { label: 'Extra file', cls: 'warn' },
  notRegular: { label: 'Not a regular file', cls: 'warn' },
  nameClash: { label: 'Name clash', cls: 'warn' },
  removed: { label: 'Removed (as recorded)', cls: 'skip' },
  removedPresent: { label: 'Removed but still here', cls: 'warn' },
  unsafe: { label: 'Not checked: points outside the folder', cls: 'bad' },
};
// Jira results that make the files verdict untrustworthy (F15-1).
const JIRA_BAD = new Set(['differs', 'olderVersion', 'noRecordForVersion', 'edited']);

let opener = null;
let openSeq = 0;
let running = false;
let result = null;
let jiraLine = '';
let jiraOn = () => false;

export function initVerify(c) {
  jiraOn = c.jiraOn;
  $('verify-close').addEventListener('click', close);
  modalKeys($('verify-modal'), close);
  $('verify-jira').addEventListener('click', checkJira);
  $('verify-copy').addEventListener('click', copyResult);
  $('verify-choose').addEventListener('click', () => openVerify(null, opener));
}

/** The verify-progress event (app.js listens from start). */
export function onProgress(p) {
  if (!running || !p) return;
  $('verify-progress').textContent = `Checking files… ${p.done} of ${p.total}`;
}

/** Verify a run (`runId`) or a folder the tester picks (no args). */
export async function openVerify(args, from) {
  opener = from ?? document.activeElement;
  result = null;
  jiraLine = '';
  running = true;
  $('verify-folder-path').textContent = '';
  $('verify-summary').textContent = '';
  $('verify-summary').className = 'banner';
  $('verify-jira-result').textContent = '';
  $('verify-jira-result').className = 'banner';
  $('verify-meta').textContent = '';
  $('verify-rows').hidden = true;
  $('verify-rows').replaceChildren();
  $('verify-jira').hidden = true;
  $('verify-jira').disabled = false;
  $('verify-copy').hidden = true;
  $('verify-choose').hidden = true;
  $('verify-error').textContent = '';
  $('verify-note').hidden = true;
  $('verify-progress').textContent = 'Checking files…';
  $('verify-close').textContent = 'Cancel'; // F15-20: a long check can be stopped
  const seq = ++openSeq;
  show(); // behind the native folder picker when no run is given
  let r;
  try {
    r = await invoke('verify_run', args ?? {});
  } catch (e) {
    if (seq !== openSeq) return;
    running = false;
    show();
    $('verify-close').textContent = 'Close';
    $('verify-progress').textContent = '';
    $('verify-error').textContent = String(e?.message ?? e);
    $('verify-choose').hidden = false; // F15-11: no dead end
    $('verify-choose').focus();
    return;
  }
  if (seq !== openSeq) return;
  running = false;
  $('verify-close').textContent = 'Close';
  if (!r) { close(); return; } // picker cancelled

  result = r;
  show();
  render(r);
}

function show() {
  if (!$('verify-modal').hidden) return;
  $('verify-modal').hidden = false;
  $('verify-close').focus();
}

const filesClass = (code) => (code === 0 ? 'ok' : code === 2 ? 'bad' : 'warn');

function render(r) {
  const rows = r.rows ?? [];
  $('verify-progress').textContent = '';
  $('verify-folder-path').textContent = r.folderDisplay ?? r.folder ?? '';
  const s = $('verify-summary');
  s.textContent = `Files: ${r.summary ?? ''}`;
  s.className = `banner ${filesClass(r.exitCode)}`;
  $('verify-meta').textContent = meta(r);
  // Problems first, so a changed file is never lost below 14 Unchanged rows.
  const order = (x) => (x.state === 'unchanged' ? 2 : x.state === 'removed' ? 1 : 0);
  $('verify-rows').replaceChildren(...rows.slice().sort((a, b) => order(a) - order(b)).map((x) => {
    const st = STATE[x.state] ?? { label: x.state, cls: 'skip' };
    const li = el('li', 'item');
    const name = el('span', 'mono grow', x.display ?? x.path);
    li.append(name);
    if (x.oddName) li.append(el('span', 'chip warn odd', 'Hidden characters in name'));
    li.append(el('span', `chip ${st.cls}`, st.label));
    return li;
  }));
  $('verify-rows').hidden = !rows.length;
  $('verify-note').hidden = false;
  $('verify-copy').hidden = !r.resultText;
  $('verify-jira').hidden = !(r.jiraKey && jiraOn());
  $('verify-close').focus();
}

/** "Report version 2 · exported 2026-12-18 09:11 UTC by Testmate 0.1.0 · manifest.json SHA-256: …" */
function meta(r) {
  const parts = [];
  if (r.reportVersion) parts.push(`Report version ${r.reportVersion}`);
  const at = r.exportedAt ? String(r.exportedAt).replace('T', ' ').replace(/:\d\dZ$/, ' UTC') : '';
  if (at || r.appVersion) parts.push(`exported ${at || '(time not recorded)'}${r.appVersion ? ` by Testmate ${r.appVersion}` : ''}`);
  else parts.push('export time not recorded (older Testmate)');
  if (r.manifestSha256) parts.push(`manifest.json SHA-256: ${r.manifestSha256}`);
  return parts.join(' · ');
}

async function checkJira() {
  if (!result) return;
  const b = $('verify-jira');
  b.disabled = true;
  const out = $('verify-jira-result');
  out.className = 'banner';
  out.textContent = 'Jira record: checking…';
  try {
    const j = await invoke('verify_against_jira', { folder: result.folder });
    const bad = JIRA_BAD.has(j?.result);
    out.className = `banner ${j?.result === 'match' ? 'ok' : bad ? 'bad' : 'warn'}`;
    jiraLine = j?.line ?? '';
    out.textContent = jiraLine;
    // F15-1: one verdict. A file list that doesn't match Jira can't vouch for the files.
    if (bad) {
      const s = $('verify-summary');
      s.className = 'banner bad';
      s.textContent = `Files: ${result.summary} But the file list doesn't match the Jira record, so this result can't be relied on.`;
    }
    return; // the answer stands for this result; the button stays off so a double-click can't ask twice
  } catch (e) {
    out.className = 'banner bad';
    out.textContent = `Jira record: ${String(e?.message ?? e)}`;
  }
  b.disabled = false; // after an error, Try again
}

/** F15-15: the result block from Rust (structured, escaped, verdict last), plus the Jira line. */
async function copyResult() {
  if (!result?.resultText) return;
  const text = result.resultText + (jiraLine ? `${jiraLine}\n` : '');
  const b = $('verify-copy');
  try {
    await navigator.clipboard.writeText(text);
    b.textContent = 'Copied';
  } catch {
    b.textContent = "Couldn't copy";
  }
  setTimeout(() => { b.textContent = 'Copy result'; }, 2000);
}

function close() {
  if (running) invoke('verify_cancel').catch(() => {}); // F15-20
  openSeq += running ? 1 : 0;
  running = false;
  $('verify-modal').hidden = true;
  $('verify-close').textContent = 'Close';
  // Home may have been drawn again meanwhile: find the same row's button by its key.
  const key = opener?.dataset?.focusKey;
  const target = opener?.isConnected ? opener : key ? document.querySelector(`[data-focus-key="${CSS.escape(key)}"]`) : null;
  target?.focus();
}

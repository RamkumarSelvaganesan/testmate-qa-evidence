// Settings screen (spec H1) and Settings → API evidence (spec I2).
// Every change saves at once through settings_set { patch }; the backend
// answers with the whole Settings or a field error.
//
// Settings (flat): tester, theme ("system" | "light" | "dark"), captureMode
// ("full" | "region" | "ask"), regionMode ("draw" | "fixed"), fixedRegion
// ({ displayId, x, y, w, h, scale } | null), captureScreen ("appScreen" | "all" | "main"),
// advanceOnPass, stamp, stampPosition, outputDir, folderLayout ("dateCase" |
// "caseDate" | "flat"), fileNamePattern, fileNamePreview, formatDocx,
// formatPdf, reportImageFormat ("png" | "jpeg90"), version, configError.
// Spec J: useJira, jiraSite, jiraEmail, jiraTokenKind, jiraTokenExpiry,
// jiraAttachImagesZip, jiraAttachApi; read-only jiraHasToken, jiraTokenWarning,
// hotkeys, hotkeyStates, hotkeyFailures, sources { key: path }, projectConfig
// { path, trusted, ignoredKeys (labels), unknownKeys, contents, changes [{ key, label, value,
// warn, refused, note? }], error, loadId } | null, userConfigError { file, line, message } | null,
// outputCloudWarning (EC-1.07).
// Section K: notices [{ id, kind, text, actions: [{ id, label }] }] → notice_action
// { noticeId, actionId }; jiraBugProject, jiraBugLinkType, jiraBugIssueType,
// jiraUnusedTokens [email] → jira_token_forget { email }; jira_connect { token }
// (error "unreachable: …" offers jira_token_save { token }); link_types;
// issue_types { project }.

import { invoke, $, el, button, modalKeys, onEsc, counter, lazyModule, openLazy } from './dom.js';
import { initHotkeys, renderHotkeys, recordKey, retryHotkeys, focusHotkeyProblem } from './hotkeys.js';

let ctx = null;      // { show, showError, toast, back, openPrecheck }

// The extension guide (extension.js) loads on first use, through openLazy (dom.js).
const extGuide = lazyModule(() => import('./extension.js'));
const openExtensionGuide = (from) => openLazy(extGuide, from, (m, opener) => m.openExtensionGuide(opener));

// Settings → AI apps (section L) loads on first use of its tab (agents.js), through openLazy.
let agentsMod = null;
const agents = lazyModule(() => import('./agents.js').then((m) => {
  m.initAgents({
    toast: (...a) => ctx.toast(...a),
    showError: (e) => ctx.showError(e),
    settings: () => settings,
    isOpen: () => !$('settings').hidden && !$('pane-agents').hidden,
    // The Pause AI apps key lives in Capture → Hotkeys, so the one-key-one-action check covers it (D1 item 4).
    setKey: () => { selectTab('capture', false); recordKey('pauseAgents'); },
  });
  agentsMod = m;
  return m;
}));

let settings = null;

// ---------- theme ----------

export function applyTheme(theme) {
  const root = document.documentElement;
  if (theme === 'light' || theme === 'dark') root.dataset.theme = theme;
  else delete root.dataset.theme;
}

export async function loadTheme() {
  try {
    settings = await invoke('settings_get');
    applyTheme(settings?.theme);
  } catch {
    // Defaults (follow system) until Settings opens and shows the error.
  }
}

/** The latest Settings view (fetched again), or the cached one when that fails. */
export async function fetchSettings() {
  try { settings = await invoke('settings_get'); } catch { /* keep the cached view */ }
  return settings;
}
export const currentSettings = () => settings;

// ---------- open and render ----------

export async function openSettings(tab = 'general', then) {
  // Home's notice list is drawn again on return; clear it so each notice exists once.
  $('home-notices').replaceChildren();
  $('home-notices').hidden = true;
  ctx.show('settings');
  selectTab(tab, false);
  $('jira-test-result').textContent = '';
  $('jira-unreach').hidden = true;
  try {
    settings = await invoke('settings_get');
    render();
    checkProjectTrust(settings);
    then?.();
  } catch (e) {
    ctx.showError(e);
  }
  loadBrowsers();
  loadExtensionStatus();
  loadJiraLists();
}

function render() {
  const s = settings;
  if (!s) return;
  applyTheme(s.theme);
  // Undo the last render's override and lock states; renderLevels sets them again.
  for (const n of $('settings').querySelectorAll('[data-overridden], [data-locked]')) {
    n.disabled = false;
    delete n.dataset.locked;
  }
  for (const input of $('settings').querySelectorAll('[data-key]')) {
    if (input.tagName === 'BUTTON') continue; // hotkey rows: data-key only marks overrides
    const v = s[input.dataset.key];
    if (input.type === 'radio') input.checked = input.value === v;
    else if (input.type === 'checkbox') input.checked = !!v;
    else if (document.activeElement !== input) input.value = v ?? '';
  }
  $('set-outdir').textContent = s.outputDir ?? '';
  $('set-outdir-cloud').hidden = !s.outputCloudWarning;
  $('set-outdir-cloud').textContent = s.outputCloudWarning ?? '';
  // F20-8: an empty name prints the computer user; say who.
  const tester = $('settings').querySelector('input[data-key=tester]');
  tester.placeholder = s.defaultTester ? `${s.defaultTester} (computer user)` : '';
  $('set-preview').textContent = s.fileNamePreview ?? '';
  $('about-version').textContent = s.version ? `Version ${s.version}` : '';
  // At least one report format stays on.
  $('settings').querySelector('[data-key=formatDocx]').disabled = !!s.formatDocx && !s.formatPdf;
  $('settings').querySelector('[data-key=formatPdf]').disabled = !!s.formatPdf && !s.formatDocx;
  $('settings').querySelector('[data-key=stampPosition]').disabled = !s.stamp;
  // "Selected region" options: only while Selected region is chosen.
  $('region-mode').hidden = s.captureMode !== 'region';
  const fr = s.fixedRegion;
  const fixed = s.regionMode === 'fixed';
  $('region-saved').textContent = !fixed ? ''
    : fr ? `Saved region: ${fr.w} × ${fr.h} px. Every capture takes this box.`
      : 'No region yet: the next capture asks you to draw one, then keeps it.';
  $('region-redraw').hidden = !(fixed && fr);
  // F20-1: the backend text says what happens; a broken user file has its own box.
  $('settings-config-error').hidden = !s.configError;
  $('settings-config-error').textContent = s.configError ?? '';
  renderJira(s);
  renderHotkeys(s);
  renderLevels(s);
  renderNotices($('settings-notices'), s);
  renderProtection(s);
  agentsMod?.settingsChanged();
}

// ---------- notices (spec K5 E1, E2, E4, E5, E12; K-R3 UX 2) ----------

/**
 * Notices with their action buttons. "setKey" opens Record for the notice's
 * action (UI only); every other action goes to notice_action. Unused-token
 * notices show on the Jira tab instead (E4), so they are not listed twice.
 */
export function renderNotices(ul, s, onChange) {
  const list = (s?.notices ?? []).filter((n) => ul.id === 'settings-notices' ? n.kind !== 'tokenUnused' : true);
  ul.hidden = !list.length;
  ul.replaceChildren(...list.map((n) => {
    const li = el('li', `note ${['hkMigrated', 'hkDup', 'dropped', 'droppedShared', 'cliConfigError', 'cliUserOnly', 'cliUnknown', 'projectUnknown'].includes(n.kind) ? 'warn' : ''} confirm notice-row`);
    li.dataset.notice = n.id;
    const text = el('span', 'grow', n.text);
    text.id = `${ul.id}-${n.id}`; // Home and Settings both list notices: keep ids unique
    const acts = el('span', 'actions nowrap');
    for (const a of n.actions ?? []) {
      const b = button(a.label, 'btn small', () => noticeAction(n, a, b, onChange));
      b.setAttribute('aria-describedby', text.id);
      acts.append(b);
    }
    li.append(text, acts);
    return li;
  }));
}

const SET_KEY = /^set[-_ ]?key$/i;
async function noticeAction(n, a, btn, onChange) {
  // The hotkey action comes on the notice action (contract), or on the notice (older shape).
  const hk = a.action ?? n.action;
  if (SET_KEY.test(a.id) && hk) {
    const go = () => { selectTab('capture', false); recordKey(hk, n.text); };
    if ($('settings').hidden) openSettings('capture', go);
    else go();
    return;
  }
  btn.disabled = true;
  try {
    settings = await invoke('notice_action', { noticeId: n.id, actionId: a.id });
    if (!$('settings').hidden) { render(); $('settings-title').focus(); }
    onChange?.(settings);
  } catch (e) {
    btn.disabled = false;
    ctx.showError(e);
  }
}

// ---------- config levels (spec J5, J-R2 item 7) ----------

// Where a hint goes for a key: under its labelled field or its group.
function holderOf(input) {
  const hk = input.closest('.hk-row')?.querySelector('.grow'); // a hotkey row: under the action name
  if (hk) return hk;
  return input.closest('fieldset.f') ?? input.closest('label.f, label.check, .f') ?? input.parentElement;
}

function renderLevels(s) {
  const root = $('settings');
  for (const h of root.querySelectorAll('.override-hint')) h.remove();
  for (const n of root.querySelectorAll('[data-overridden]')) {
    delete n.dataset.overridden;
    if (n.dataset.desc) n.setAttribute('aria-describedby', n.dataset.desc);
    else n.removeAttribute('aria-describedby');
  }
  const sources = s.sources ?? {};
  for (const [key, path] of Object.entries(sources)) {
    const inputs = [...root.querySelectorAll(`[data-key="${CSS.escape(key)}"]`)];
    if (!inputs.length) continue;
    const hint = el('span', 'hint override-hint', `Overridden by ${path}`);
    hint.id = `override-${key}`;
    holderOf(inputs[0]).append(hint);
    for (const i of inputs) {
      i.disabled = true;
      i.dataset.overridden = '1';
      i.dataset.desc = i.getAttribute('aria-describedby') ?? '';
      i.setAttribute('aria-describedby', `${i.dataset.desc} ${hint.id}`.trim());
    }
  }
  // F20-2/F20-3: three states, each with a way to change the answer.
  const pc = s.projectConfig;
  $('settings-project').hidden = !pc;
  const act = $('settings-project-act');
  const state = !pc ? '' : pc.error ? 'error' : pc.trusted === true ? 'trusted' : pc.trusted === false ? 'ignored' : 'open';
  $('settings-project-text').textContent = {
    '': '',
    error: `Project settings file not used: ${pc?.path}. It can't be read (see the message above).`,
    trusted: `Project settings file in use: ${pc?.path}. Values it sets are marked below.`,
    ignored: `Project settings file ignored: ${pc?.path}. Its values are not used.`,
    open: `Project settings file not used yet: ${pc?.path}. You haven't decided whether to trust it.`,
  }[state];
  act.hidden = !state || state === 'error';
  act.textContent = { trusted: 'Stop using it', ignored: 'Use this file…', open: 'Decide…' }[state] ?? '';
  const ignored = pc?.ignoredKeys ?? [];
  $('settings-project-ignored').hidden = !ignored.length;
  $('settings-project-ignored').textContent = ignored.length
    ? `Ignored there (only your own settings can set them): ${ignored.join(', ')}` : '';
  // Typos get their own line and reason (unknownKeys; older backends send none).
  const unknown = pc?.unknownKeys ?? [];
  $('settings-project-unknown').hidden = !unknown.length;
  $('settings-project-unknown').textContent = unknown.length
    ? `Not a Testmate setting (check the spelling): ${unknown.join(', ')}` : '';
  // A user file that failed to parse is never overwritten: only Reset works.
  const ue = s.userConfigError;
  $('settings-user-error').hidden = !ue;
  $('settings-user-error').textContent = ue
    ? `Fix line ${ue.line} in ${ue.file} or Reset.${ue.message ? ` ${ue.message}` : ''}` : '';
  root.classList.toggle('locked', !!ue);
  if (ue) {
    for (const n of root.querySelectorAll('.pane input, .pane select, .pane button')) {
      if (n.disabled || ['settings-reset', 'reset-yes', 'reset-no'].includes(n.id) || n.closest('#pane-about')) continue;
      n.disabled = true;
      n.dataset.locked = '1';
    }
  }
}

// First use of a project file asks (spec J5). Esc decides nothing: the file
// stays unused and the dialog asks again the next time a test-case file loads
// it (loadId changes) or from Settings → Decide… (F20-2).
let trustAsked = '';
let trustPath = '';
export function checkProjectTrust(s) {
  const pc = s?.projectConfig;
  if (!pc || pc.trusted !== null || pc.error) return;
  const key = `${pc.path}#${pc.loadId ?? 0}`;
  if (trustAsked === key) return;
  trustAsked = key;
  openTrust(pc);
}

function openTrust(pc) {
  if (!$('trust-modal').hidden) return;
  trustPath = pc.path;
  trustOpener = document.activeElement;
  $('trust-path').textContent = pc.path;
  // F20-6/P2-3: what applies, from the backend's merge result; the text only behind Show file.
  const changes = pc.changes ?? [];
  $('trust-changes').replaceChildren(...changes.map((c) => {
    const li = el('li', c.warn ? 'warn' : '');
    li.dataset.key = c.key;
    li.append(el('span', 'tc-label', c.label), el('span', 'tc-value', c.value));
    if (c.note) li.append(el('span', 'tc-note', c.note));
    return li;
  }));
  $('trust-changes').hidden = !changes.length;
  $('trust-nothing').hidden = !!changes.length;
  $('trust-contents').textContent = pc.contents ?? '';
  $('trust-file').hidden = !pc.contents;
  $('trust-file').open = false;
  const ignored = pc.ignoredKeys ?? [];
  $('trust-ignored').hidden = !ignored.length;
  $('trust-ignored').textContent = ignored.length ? `It can't set these, so they are ignored: ${ignored.join(', ')}.` : '';
  const unknown = pc.unknownKeys ?? [];
  $('trust-unknown').hidden = !unknown.length;
  $('trust-unknown').textContent = unknown.length ? `Not a Testmate setting (check the spelling): ${unknown.join(', ')}.` : '';
  $('trust-error').textContent = '';
  $('trust-modal').hidden = false;
  $('trust-ignore').focus();
}

let trustOpener = null;
let trustBusy = false;
// P2-5: one answer at a time; clicks while it is on its way are ignored.
async function answerTrust(trust, path = trustPath) {
  if (trustBusy) return;
  trustBusy = true;
  const btns = [$('trust-yes'), $('trust-ignore'), $('settings-project-act')];
  for (const b of btns) b.disabled = true;
  $('trust-modal').querySelector('.modal').setAttribute('aria-busy', 'true');
  let focusTo = null;
  try {
    settings = await invoke('project_config_trust', { path, trust });
    const wasOpen = !$('trust-modal').hidden;
    $('trust-modal').hidden = true;
    focusTo = wasOpen ? trustOpener : $('settings-project-act');
  } catch (e) {
    if (!$('trust-modal').hidden) $('trust-error').textContent = String(e?.message ?? e);
    else ctx.showError(e);
  } finally {
    trustBusy = false;
    for (const b of btns) b.disabled = false;
    $('trust-modal').querySelector('.modal').removeAttribute('aria-busy');
    if (!$('settings').hidden && settings) render();
    // After the buttons are enabled again: a disabled button can't take focus.
    focusTo?.focus?.();
  }
}

// The banner button: Stop using it answers at once; Use this file… and
// Decide… open the dialog, so the tester sees what the file changes first.
function projectAct() {
  const pc = settings?.projectConfig;
  if (!pc || trustBusy) return;
  if (pc.trusted === true) answerTrust(false, pc.path);
  else openTrust(pc);
}

// ---------- Jira tab (spec J1) ----------

function renderJira(s) {
  if (!('useJira' in s)) return;
  const warn = s.jiraTokenWarning;
  $('jira-warning').hidden = !warn;
  $('jira-warning').textContent = warn ?? '';
  $('jira-token-state').textContent = s.jiraHasToken ? '✓ Token saved' : 'No token saved';
  $('jira-token-state').classList.toggle('none', !s.jiraHasToken);
  $('jira-token').placeholder = s.jiraHasToken ? 'Paste a new token to replace it' : 'Paste your API token';
  $('jira-remove').disabled = !s.jiraHasToken && !s.jiraEmail;
  $('jira-scopes').hidden = s.jiraTokenKind !== 'scoped';
  // Test connection checks the stored token; a pasted one goes through Connect (K-R3 UX 5).
  // Only a saved token can be tested; with none, Connect is the one action (U6).
  $('jira-test').hidden = !s.jiraHasToken;
  // E4: a token kept for another account is removed only on request.
  const unused = s.jiraUnusedTokens ?? [];
  $('jira-unused').hidden = !unused.length;
  $('jira-unused').replaceChildren(...unused.map((email) => {
    const li = el('li', 'note confirm notice-row');
    const t = el('span', 'grow', `A saved token for ${email} isn't used any more.`);
    const b = button('Remove it', 'btn small', async () => {
      b.disabled = true;
      try { settings = await invoke('jira_token_forget', { email }); render(); $('jira-token').focus(); } catch (e) { b.disabled = false; ctx.showError(e); }
    }, `Remove it: the saved token for ${email}`); // the name starts with the visible label (WCAG 2.5.3)
    li.append(t, b);
    return li;
  }));
  fillSelect($('jira-link-type'), linkTypes.length ? linkTypes : [s.jiraBugLinkType || 'Relates'], s.jiraBugLinkType);
  renderIssueTypes(s);
}

// ----- Bug project, link type and issue type (K4, K-R3 UX 4) -----

let linkTypes = [];
let issueTypes = { project: '', list: [] };

function fillSelect(sel, names, value) {
  const want = [...new Set([...(names ?? []), ...(value ? [value] : [])])];
  if ([...sel.options].map((o) => o.value).join('\n') !== want.join('\n')) {
    sel.replaceChildren(...want.map((n) => { const o = el('option', null, n); o.value = n; return o; }));
  }
  if (document.activeElement !== sel) sel.value = value ?? '';
}

// The issue-type dropdown shows only when the bug project has no Bug or Defect type.
function renderIssueTypes(s) {
  const list = issueTypes.project && issueTypes.project === (s.jiraBugProject || '') ? issueTypes.list : [];
  const need = list.length > 0 && (!list.some((t) => /^(bug|defect)$/i.test(t)) || !!s.jiraBugIssueType);
  $('jira-issue-type-wrap').hidden = !need;
  if (need) fillSelect($('jira-issue-type'), list, s.jiraBugIssueType || list[0]);
}

async function loadJiraLists() {
  const s = settings;
  if (!s?.useJira || !s.jiraHasToken) return;
  try {
    linkTypes = (await invoke('link_types')) ?? [];
  } catch { linkTypes = []; }
  await loadIssueTypes();
  if (settings && !$('settings').hidden) renderJira(settings);
}

async function loadIssueTypes() {
  const project = settings?.jiraBugProject || '';
  if (!project || !settings?.jiraHasToken) { issueTypes = { project: '', list: [] }; return; }
  try {
    issueTypes = { project, list: (await invoke('issue_types', { project })) ?? [] };
  } catch { issueTypes = { project, list: [] }; }
}

// ----- token: Connect tests, then saves (U6, K-R3 UX 5) -----

async function saveTokenAnyway(token) {
  settings = await invoke('jira_token_save', { token });
  $('jira-token').value = '';
  render();
  $('jira-token-state').textContent = '✓ Token saved';
}

async function connect() {
  const token = $('jira-token').value.trim();
  fieldError('jiraToken', '');
  $('jira-unreach').hidden = true;
  if (!token) { fieldError('jiraToken', 'Paste the token first.'); $('jira-token').focus(); return; }
  const b = $('jira-connect');
  b.disabled = true;
  $('jira-token-state').textContent = 'Connecting…';
  try {
    settings = await invoke('jira_connect', { token });
    $('jira-token').value = '';
    render();
    $('jira-token-state').textContent = '✓ Token saved';
    loadJiraLists();
  } catch (e) {
    const msg = String(e?.message ?? e);
    render();
    // Nothing is saved and the field keeps the token (U6).
    if (/^unreachable:/i.test(msg)) {
      $('jira-unreach').hidden = false; // K-R3 u6.unreach: "Can't reach Jira right now. [Save anyway]"
      $('jira-save-anyway').focus();
    } else {
      fieldError('jiraToken', msg);
      $('jira-token').focus();
    }
  } finally {
    b.disabled = false;
  }
}

// Leaving Settings with a pasted token asks first (K-R2 12).
let leaveThen = null;
function leave() {
  if (!$('jira-token').value.trim()) { ctx.back(); return; }
  leaveThen = () => ctx.back();
  $('leave-error').textContent = '';
  $('leave-modal').hidden = false;
  $('leave-save').focus();
}
function closeLeave(go) {
  $('leave-modal').hidden = true;
  const then = leaveThen;
  leaveThen = null;
  if (go) then?.(); else $('settings-back').focus();
}

function wireJira() {
  $('jira-connect').addEventListener('click', connect);
  $('jira-token').addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); connect(); } });
  $('jira-token').addEventListener('input', () => { $('jira-unreach').hidden = true; fieldError('jiraToken', ''); });
  $('jira-save-anyway').addEventListener('click', async () => {
    const token = $('jira-token').value.trim();
    if (!token) return;
    try { await saveTokenAnyway(token); $('jira-unreach').hidden = true; fieldError('jiraToken', ''); $('jira-token').focus(); }
    catch (e) { fieldError('jiraToken', String(e?.message ?? e)); }
  });
  $('leave-save').addEventListener('click', async () => {
    try { await saveTokenAnyway($('jira-token').value.trim()); closeLeave(true); }
    catch (e) { $('leave-error').textContent = String(e?.message ?? e); }
  });
  $('leave-discard').addEventListener('click', () => { $('jira-token').value = ''; fieldError('jiraToken', ''); $('jira-unreach').hidden = true; closeLeave(true); });
  modalKeys($('leave-modal'), () => closeLeave(false));
  $('jira-test').addEventListener('click', async () => {
    const b = $('jira-test');
    const issueKey = $('jira-check-issue').value.trim().toUpperCase();
    b.disabled = true;
    $('jira-test-result').className = 'msg';
    $('jira-test-result').textContent = 'Testing…';
    try {
      const r = await invoke('jira_test', issueKey ? { issueKey } : {});
      $('jira-test-result').className = `msg ${r?.ok ? 'ok' : 'bad'}`;
      $('jira-test-result').textContent = `${r?.ok ? '✓ ' : ''}${r?.message ?? ''}`;
    } catch (e) {
      $('jira-test-result').className = 'msg bad';
      $('jira-test-result').textContent = String(e?.message ?? e);
    }
    b.disabled = false;
  });
  $('jira-remove').addEventListener('click', () => { $('jira-remove-confirm').hidden = false; $('jira-remove-no').focus(); });
  $('jira-remove-no').addEventListener('click', () => { $('jira-remove-confirm').hidden = true; $('jira-remove').focus(); });
  onEsc($('jira-remove-confirm'), () => $('jira-remove-no').click());
  $('jira-remove-yes').addEventListener('click', async () => {
    try {
      settings = await invoke('jira_remove');
      $('jira-remove-confirm').hidden = true;
      $('jira-test-result').textContent = 'Jira credentials removed.';
      render();
      $('jira-use').focus();
    } catch (e) { ctx.showError(e); }
  });
}

// ---------- save as you go ----------

function fieldError(key, text) {
  const box = $('settings').querySelector(`.field-error[data-for="${key}"]`);
  if (box) box.textContent = text;
  return !!box;
}

function clearFieldErrors() {
  for (const b of $('settings').querySelectorAll('.field-error')) b.textContent = '';
}

let savedTimer = 0;
function saved() {
  $('settings-saved').textContent = '✓ Saved';
  clearTimeout(savedTimer);
  savedTimer = setTimeout(() => { $('settings-saved').textContent = ''; }, 1800);
}

// A rejection is { field, message }, or "field: message", or a plain string.
function showSaveError(e, key) {
  let field = key;
  let msg = typeof e === 'string' ? e : e?.message ?? String(e);
  if (e && typeof e === 'object' && e.field) field = e.field;
  else {
    const m = /^([a-zA-Z]+):\s*(.+)$/.exec(msg);
    if (m && $('settings').querySelector(`.field-error[data-for="${m[1]}"]`)) { field = m[1]; msg = m[2]; }
  }
  if (field === 'formatDocx' || field === 'formatPdf') field = 'formats';
  if (!fieldError(field, msg)) ctx.showError(msg);
}

let saving = Promise.resolve();
// F20-12: a value equal to the one in force is not saved again (blur after typing).
// Typing back to the value in force clears the old error and preview.
function unchanged(key, v) {
  const same = !!settings && key in settings && settings[key] === v;
  if (same) {
    fieldError(key, '');
    if (key === 'fileNamePattern') $('set-preview').textContent = settings.fileNamePreview ?? '';
  }
  return same;
}
function save(patch, key) {
  saving = saving.then(async () => {
    try {
      settings = await invoke('settings_set', { patch });
      if (key) fieldError(key === 'formatDocx' || key === 'formatPdf' ? 'formats' : key, '');
      if (key === 'jiraBugProject') await loadIssueTypes();
      render();
      saved();
    } catch (e) {
      showSaveError(e, key);
      if (key === 'fileNamePattern') $('set-preview').textContent = '';
      revertCheckbox(key);
    }
  });
  return saving;
}

// F21-4: a refused save puts the box back to the value in force, so the screen
// never shows a state that wasn't saved and a second click sends the right value.
function revertCheckbox(key) {
  const box = key && $('settings').querySelector(`input[type=checkbox][data-key="${key}"]`);
  if (box && settings && key in settings) box.checked = !!settings[key];
}

// F21-1/P2-3: on Windows builds before 19041 the system can't hide Testmate from
// screen shares; the setting then only hides it while Testmate captures.
const PROTECT_HELP = 'On by default: Testmate stays on your screen but is left out of your screenshots and screen shares. Turn it off to demo or share Testmate.';
const PROTECT_HELP_OLD = 'On this Windows version Testmate is hidden only while it captures; it still shows in screen shares and other screenshots. Windows 10 version 2004 or later can hide it from shares.';
function renderProtection(s) {
  $('protect-help').textContent = s.protectionSupported === false ? PROTECT_HELP_OLD : PROTECT_HELP;
}

function valueOf(input) {
  if (input.type === 'checkbox') return input.checked;
  if (input.type === 'radio') return input.value;
  return input.dataset.key === 'jiraBugProject' ? input.value.trim().toUpperCase() : input.value.trim();
}

// U11: typed text over a limit is refused with the "len" text, never cut.
const LIMITED = { tester: ['tester', 'Tester'] };
const counters = {};

const timers = new Map();

function wire() {
  const root = $('settings');
  for (const [key, [limit, label]] of Object.entries(LIMITED)) {
    const input = root.querySelector(`input[data-key="${key}"]`);
    if (input) counters[key] = counter(input, limit, label);
  }
  const refusedLength = (key) => {
    const msg = counters[key]?.check();
    if (msg) fieldError(key, msg);
    return !!msg;
  };
  root.addEventListener('change', (ev) => {
    const input = ev.target.closest('[data-key]');
    if (!input) return;
    const key = input.dataset.key;
    if (key === 'theme') applyTheme(input.value); // live, before the save returns
    clearTimeout(timers.get(key));
    if (refusedLength(key)) return;
    if (input.type !== 'radio' && input.type !== 'checkbox' && unchanged(key, valueOf(input))) return;
    save({ [key]: valueOf(input) }, key);
  });
  // Text fields also save while typing, so the file name preview stays live.
  root.addEventListener('input', (ev) => {
    const input = ev.target.closest('input[data-key]:not([type=radio]):not([type=checkbox]):not([data-live=off])');
    if (!input) return;
    const key = input.dataset.key;
    clearTimeout(timers.get(key));
    // F20-12: the pattern waits for a longer pause (half-typed tokens are refused), then saves once.
    const wait = key === 'fileNamePattern' ? 800 : 400;
    timers.set(key, setTimeout(() => {
      if (refusedLength(key) || unchanged(key, valueOf(input))) return;
      save({ [key]: valueOf(input) }, key);
    }, wait));
  });

  // Vertical tabs: arrows move, Home/End jump; selection follows focus.
  const tabs = [...root.querySelectorAll('[role=tab]')];
  for (const t of tabs) t.addEventListener('click', () => selectTab(t.id.slice(4), true));
  root.querySelector('[role=tablist]').addEventListener('keydown', (ev) => {
    const i = tabs.indexOf(document.activeElement);
    const go = (k) => { ev.preventDefault(); const t = tabs[(k + tabs.length) % tabs.length]; selectTab(t.id.slice(4), true); };
    if (ev.key === 'ArrowDown' || ev.key === 'ArrowRight') go(i + 1);
    else if (ev.key === 'ArrowUp' || ev.key === 'ArrowLeft') go(i - 1);
    else if (ev.key === 'Home') go(0);
    else if (ev.key === 'End') go(tabs.length - 1);
  });

  // Forget the saved box: the next capture draws a new one and keeps it.
  $('region-redraw').addEventListener('click', () => save({ fixedRegion: null }, 'regionMode'));

  $('settings-back').addEventListener('click', leave);
  // U12: Esc on Settings goes back (inline confirms, dialogs and Record handle their own Esc first).
  document.addEventListener('keydown', (ev) => {
    if (ev.key !== 'Escape' || ev.defaultPrevented || $('settings').hidden) return;
    if (document.querySelector('.modal-bg:not([hidden])') || document.querySelector('#hotkey-list .recording')) return;
    if (document.activeElement?.closest?.('.del-confirm:not([hidden]), .listbox')) return;
    ev.preventDefault();
    leave();
  });
  $('settings-reset').addEventListener('click', () => { $('reset-confirm').hidden = false; $('reset-no').focus(); });
  $('reset-no').addEventListener('click', () => { $('reset-confirm').hidden = true; $('settings-reset').focus(); });
  onEsc($('reset-confirm'), () => $('reset-no').click());
  $('reset-yes').addEventListener('click', async () => {
    try {
      settings = await invoke('settings_reset');
      $('reset-confirm').hidden = true;
      clearFieldErrors();
      render();
      saved();
      $('settings-reset').focus();
    } catch (e) { ctx.showError(e); }
  });
  $('pick-folder').addEventListener('click', async () => {
    try {
      const path = await invoke('pick_folder');
      if (path) await save({ outputDir: path }, 'outputDir');
    } catch (e) { ctx.showError(e); }
  });
  $('open-outdir').addEventListener('click', () => invoke('open_output', { what: 'results' }).catch(ctx.showError));
  $('about-precheck').addEventListener('click', () => ctx.openPrecheck());
  $('about-diag').addEventListener('click', async () => {
    try {
      const path = await invoke('export_diagnostics');
      $('about-msg').textContent = path ? `Diagnostics saved to ${path}` : '';
    } catch (e) { ctx.showError(e); }
  });
  $('about-licences').addEventListener('click', () => invoke('open_link', { what: 'licences' }).catch(ctx.showError));
  $('about-releases').addEventListener('click', () => invoke('open_link', { what: 'releases' }).catch(ctx.showError));
  wireBrowsers();
  wireJira();
  $('trust-yes').addEventListener('click', () => answerTrust(true));
  $('trust-ignore').addEventListener('click', () => answerTrust(false));
  $('settings-project-act').addEventListener('click', projectAct);
  // Esc decides nothing: the file is not used until trusted, and it asks again next time (F20-2).
  modalKeys($('trust-modal'), () => {
    if (trustBusy) return;
    $('trust-modal').hidden = true;
    if (!$('settings').hidden) render();
    trustOpener?.focus?.();
  });
}

function selectTab(name, focus) {
  for (const t of $('settings').querySelectorAll('[role=tab]')) {
    const on = t.id === `tab-${name}`;
    t.setAttribute('aria-selected', String(on));
    t.tabIndex = on ? 0 : -1;
    $(t.getAttribute('aria-controls')).hidden = !on;
    if (on && focus) t.focus();
  }
  if (name === 'agents') openLazy(agents, $('tab-agents'), (m) => m.openAgents()).catch((e) => ctx.showError(e));
}

// ---------- API evidence: connected browsers (spec I2, no pairing code) ----------
// browsers_list → [{ id, name, state: "connected" | "notConnected" |
// "notInstalled", detail? }]; browser_test { id } → string (what arrived);
// browser_disconnect { id } → the new list; open_link { what: "extensionHelp" }.

const BROWSER_STATE = {
  connected: { label: 'Connected', cls: 'ok' },
  notConnected: { label: 'Not connected', cls: 'warn' },
  notInstalled: { label: 'Extension not installed', cls: 'skip' },
};

function wireBrowsers() {
  $('ext-howto').addEventListener('click', openHowTo);
  $('ext-install').addEventListener('click', async () => {
    const r = await openExtensionGuide($('ext-install'));
    if (r) $('ext-updated').hidden = true;
  });
}

// "Extension updated — click Reload" after an app update refreshed the folder.
async function loadExtensionStatus() {
  try { $('ext-updated').hidden = !(await invoke('extension_status'))?.updated; } catch { $('ext-updated').hidden = true; }
}

export const openHowTo = () => invoke('open_link', { what: 'extensionHelp' }).catch((e) => ctx.showError(e));

async function loadBrowsers() {
  let list = [];
  try { list = (await invoke('browsers_list')) ?? []; } catch (e) { ctx.showError(e); }
  renderBrowsers(list);
}

function renderBrowsers(list) {
  const ul = $('browser-list');
  if (!list.length) {
    ul.replaceChildren(el('li', 'item empty', 'No browser found. Install the extension in Chrome or Edge.'));
    return;
  }
  ul.replaceChildren(...list.map((b) => {
    const st = BROWSER_STATE[b.state] ?? BROWSER_STATE.notConnected;
    const li = el('li', 'item');
    const body = el('div', 'grow');
    body.append(el('div', 'title', b.name));
    if (b.detail) body.append(el('div', 'hint', b.detail));
    const c = el('span', `chip ${st.cls}`, st.label);
    li.append(body, c);
    if (b.state === 'connected') {
      const test = button('Test', 'btn small', async () => {
        test.disabled = true;
        $('browser-msg').textContent = `Sending a test call to ${b.name}…`;
        try { $('browser-msg').textContent = `✓ ${await invoke('browser_test', { id: b.id })}`; }
        catch (e) { $('browser-msg').textContent = ''; ctx.showError(e); }
        test.disabled = false;
      }, `Test ${b.name}`);
      const off = button('Disconnect', 'btn small', async () => {
        try { renderBrowsers((await invoke('browser_disconnect', { id: b.id })) ?? []); $('ext-howto').focus(); }
        catch (e) { ctx.showError(e); }
      }, `Disconnect ${b.name}`);
      li.append(test, off);
    }
    return li;
  }));
}

export function initSettings(c) {
  ctx = c;
  wire();
  initHotkeys({ view: () => settings, setView: (v) => { if (v) { settings = v; render(); } }, showError: (e) => ctx.showError(e) });
  $('hk-retry').addEventListener('click', async () => {
    const v = await retryHotkeys();
    if (!v) return;
    if (Object.values(v.hotkeyStates ?? {}).includes('conflict')) focusHotkeyProblem();
    else $('hk-rec-capture')?.focus(); // the Try again box is gone: keep focus in the list
  });
}

/** Settings → Capture with the first broken hotkey in view and focused (F07-4). */
export const openHotkeySettings = () => openSettings('capture', focusHotkeyProblem);

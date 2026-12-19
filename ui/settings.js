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
// { path, trusted, ignoredKeys } | null, userConfigError { file, line, message } | null.

import { invoke, $, el, button, modalKeys, onEsc } from './dom.js';
import { openExtensionGuide } from './extension.js';
import { initHotkeys, renderHotkeys } from './hotkeys.js';

let ctx = null;      // { show, showError, toast, back, openPrecheck }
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

export async function openSettings(tab = 'general') {
  ctx.show('settings');
  selectTab(tab, false);
  $('jira-test-result').textContent = '';
  try {
    settings = await invoke('settings_get');
    render();
    checkProjectTrust(settings);
  } catch (e) {
    ctx.showError(e);
  }
  loadBrowsers();
  loadExtensionStatus();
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
    const v = s[input.dataset.key];
    if (input.type === 'radio') input.checked = input.value === v;
    else if (input.type === 'checkbox') input.checked = !!v;
    else if (document.activeElement !== input) input.value = v ?? '';
  }
  $('set-outdir').textContent = s.outputDir ?? '';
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
  $('settings-config-error').hidden = !s.configError;
  $('settings-config-error').textContent = s.configError
    ? `${s.configError} The app started with default settings; saving a change writes a fresh file.`
    : '';
  renderJira(s);
  renderHotkeys(s);
  renderLevels(s);
}

// ---------- config levels (spec J5, J-R2 item 7) ----------

// Where a hint goes for a key: under its labelled field or its group.
function holderOf(input) {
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
  const pc = s.projectConfig;
  $('settings-project').hidden = !pc;
  $('settings-project-text').textContent = !pc ? ''
    : pc.trusted === false ? `Project settings file ignored: ${pc.path}`
      : `Project settings file in use: ${pc.path}. Values it sets are marked below.`;
  const ignored = pc?.ignoredKeys ?? [];
  $('settings-project-ignored').hidden = !ignored.length;
  $('settings-project-ignored').textContent = ignored.length
    ? `Ignored there (only your own settings can set them): ${ignored.join(', ')}` : '';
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

// First use of a project file asks once (spec J5).
let trustAsked = '';
export function checkProjectTrust(s) {
  const pc = s?.projectConfig;
  if (!pc || pc.trusted !== null || trustAsked === pc.path || !$('trust-modal').hidden) return;
  trustAsked = pc.path;
  trustOpener = document.activeElement;
  $('trust-path').textContent = pc.path;
  $('trust-contents').textContent = pc.contents ?? '';
  $('trust-contents').hidden = !pc.contents;
  const ignored = pc.ignoredKeys ?? [];
  $('trust-ignored').hidden = !ignored.length;
  $('trust-ignored').textContent = ignored.length ? `It can't set these, so they are ignored: ${ignored.join(', ')}.` : '';
  $('trust-error').textContent = '';
  $('trust-modal').hidden = false;
  $('trust-ignore').focus();
}

let trustOpener = null;
async function answerTrust(trust) {
  try {
    settings = await invoke('project_config_trust', { path: trustAsked, trust });
    $('trust-modal').hidden = true;
    if (!$('settings').hidden) render();
    trustOpener?.focus?.();
  } catch (e) {
    $('trust-error').textContent = String(e);
  }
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
}

function wireJira() {
  $('jira-token-save').addEventListener('click', async () => {
    const token = $('jira-token').value.trim();
    fieldError('jiraToken', '');
    if (!token) { fieldError('jiraToken', 'Paste the token first.'); $('jira-token').focus(); return; }
    try {
      await invoke('jira_set_token', { token });
      $('jira-token').value = '';
      settings = await invoke('settings_get');
      render();
      $('jira-token-state').textContent = '✓ Token saved';
    } catch (e) {
      fieldError('jiraToken', String(e?.message ?? e));
    }
  });
  $('jira-token').addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); $('jira-token-save').click(); } });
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
function save(patch, key) {
  saving = saving.then(async () => {
    try {
      settings = await invoke('settings_set', { patch });
      if (key) fieldError(key === 'formatDocx' || key === 'formatPdf' ? 'formats' : key, '');
      render();
      saved();
    } catch (e) {
      showSaveError(e, key);
      if (key === 'fileNamePattern') $('set-preview').textContent = '';
    }
  });
  return saving;
}

function valueOf(input) {
  if (input.type === 'checkbox') return input.checked;
  return input.type === 'radio' ? input.value : input.value.trim();
}

const timers = new Map();

function wire() {
  const root = $('settings');
  root.addEventListener('change', (ev) => {
    const input = ev.target.closest('[data-key]');
    if (!input) return;
    const key = input.dataset.key;
    if (key === 'theme') applyTheme(input.value); // live, before the save returns
    clearTimeout(timers.get(key));
    save({ [key]: valueOf(input) }, key);
  });
  // Text fields also save while typing, so the file name preview stays live.
  root.addEventListener('input', (ev) => {
    const input = ev.target.closest('input[data-key]:not([type=radio]):not([type=checkbox]):not([data-live=off])');
    if (!input) return;
    const key = input.dataset.key;
    clearTimeout(timers.get(key));
    timers.set(key, setTimeout(() => save({ [key]: valueOf(input) }, key), 400));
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

  $('settings-back').addEventListener('click', () => ctx.back());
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
  // Esc decides nothing: the file is not used until trusted, and it asks again next time.
  modalKeys($('trust-modal'), () => { $('trust-modal').hidden = true; trustOpener?.focus?.(); });
}

function selectTab(name, focus) {
  for (const t of $('settings').querySelectorAll('[role=tab]')) {
    const on = t.id === `tab-${name}`;
    t.setAttribute('aria-selected', String(on));
    t.tabIndex = on ? 0 : -1;
    $(t.getAttribute('aria-controls')).hidden = !on;
    if (on && focus) t.focus();
  }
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
}

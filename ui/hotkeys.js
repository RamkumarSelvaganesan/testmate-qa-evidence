// Hotkeys (spec J4, J-R1 items 1, 8, 9; K-R3 rule 1): the list in Settings →
// Capture, the Record flow, the platform key labels and the first-launch
// Capture key check.
//
// Settings view: hotkeys { <action>: accelerator, "" = none },
// hotkeyStates { <action>: "ok" | "conflict" | "none" }, firstKeyCheckDone bool.
// Commands: hotkey_check { action, accelerator } → null | { code, text } (the
// backend owns the rule: F-key with Shift plus ⌘/Ctrl/Alt, or ⌘ (macOS) / Ctrl
// (Windows) + Alt + Shift with a letter or digit; one key, one action);
// hotkey_set { action, accelerator } → SettingsView (error: "X is used by another
// app. Your key Y still works." — nothing changes); hotkey_suspend { on } (ends
// by itself after 10 s: renewed every 8 s while recording, F07-1); hotkey_retry →
// SettingsView (F07-9); hotkey_alternatives_apply → SettingsView;
// first_key_check_done. sources["hotkeys.<action>"]: a --config file sets that
// key, so its row shows "Overridden by" and Record is disabled (F07-23).
// Event: hotkey-check { ok }.
import { invoke, $, el, button, listen, IS_MAC } from './dom.js';

export const ACTIONS = [
  ['capture', 'Capture'],
  ['region', 'Region'],
  ['resultMenu', 'Result menu'],
  ['showHideBar', 'Show or hide bar'],
  ['pass', 'Pass'],
  ['fail', 'Fail'],
  ['blocked', 'Blocked'],
  ['skip', 'Skip'],
  ['next', 'Next'],
  ['previous', 'Previous'],
  ['undo', 'Undo'],
  ['focusBar', 'Focus bar'],
  // Section L (FD-1, FD-18): pauses AI apps at once; no default key; user-level only.
  ['pauseAgents', 'Pause AI apps'],
];
const LABEL = Object.fromEntries(ACTIONS);

// ---------- key labels ----------

// The layout's label for a physical key, where the webview can tell (Chromium).
let layout = null;
navigator.keyboard?.getLayoutMap?.().then((m) => { layout = m; }).catch(() => {});

const MOD = {
  cmdorctrl: ['⌘', 'Ctrl'], commandorcontrol: ['⌘', 'Ctrl'], commandorctrl: ['⌘', 'Ctrl'], cmdorcontrol: ['⌘', 'Ctrl'],
  cmd: ['⌘', 'Win'], command: ['⌘', 'Win'], super: ['⌘', 'Win'], meta: ['⌘', 'Win'],
  ctrl: ['⌃', 'Ctrl'], control: ['⌃', 'Ctrl'],
  alt: ['⌥', 'Alt'], option: ['⌥', 'Alt'],
  shift: ['⇧', 'Shift'],
};
const MAC_ORDER = ['⌃', '⌥', '⇧', '⌘']; // Apple's order, as macOS menus and the backend write it: ⇧⌘F8
const WIN_ORDER = ['Ctrl', 'Alt', 'Shift', 'Win'];
const NAMED = {
  arrowleft: '←', left: '←', arrowright: '→', right: '→', arrowup: '↑', up: '↑', arrowdown: '↓', down: '↓',
  space: 'Space', enter: IS_MAC ? '↩' : 'Enter', tab: 'Tab', escape: 'Esc', backspace: IS_MAC ? '⌫' : 'Backspace',
  delete: IS_MAC ? '⌦' : 'Delete', home: 'Home', end: 'End', pageup: 'Page Up', pagedown: 'Page Down',
};

function keyLabel(code) {
  const lc = code.toLowerCase();
  if (NAMED[lc]) return NAMED[lc];
  // A digit is a digit on every layout (AZERTY prints & é " ' there): Shift is in the combo (F07-7).
  if (/^digit\d$/.test(lc)) return lc.slice(5);
  const fromLayout = layout?.get?.(code);
  if (fromLayout && fromLayout.trim()) return fromLayout.toUpperCase();
  if (/^key[a-z]$/.test(lc)) return lc.slice(3).toUpperCase();
  if (/^digit\d$/.test(lc)) return lc.slice(5);
  if (/^numpad\d$/.test(lc)) return `Num ${lc.slice(6)}`;
  if (/^f\d{1,2}$/.test(lc)) return lc.toUpperCase();
  return code.length === 1 ? code.toUpperCase() : code;
}

/** "CmdOrCtrl+Shift+F8" → "⇧⌘F8" on a Mac, "Ctrl+Shift+F8" on Windows. "" → "". */
export function formatAccel(acc) {
  if (!acc) return '';
  const mods = [];
  let key = '';
  for (const t of acc.split('+').map((x) => x.trim()).filter(Boolean)) {
    const m = MOD[t.toLowerCase()];
    if (m) mods.push(m[IS_MAC ? 0 : 1]);
    else key = keyLabel(t);
  }
  const order = IS_MAC ? MAC_ORDER : WIN_ORDER;
  const sorted = [...new Set(mods)].sort((a, b) => order.indexOf(a) - order.indexOf(b));
  return IS_MAC ? sorted.join('') + key : [...sorted, key].filter(Boolean).join('+');
}

// ---------- Record ----------

const MODIFIER_CODE = /^(Shift|Control|Alt|Meta|OS|Fn|CapsLock)/;

function accelFrom(ev) {
  const mods = [];
  if (ev.ctrlKey) mods.push('Control');
  if (ev.altKey) mods.push('Alt');
  if (ev.shiftKey) mods.push('Shift');
  if (ev.metaKey) mods.push(IS_MAC ? 'Command' : 'Super');
  // The physical key (code), written the way Tauri accelerators name it.
  let key = /^Key[A-Z]$/.test(ev.code) ? ev.code.slice(3) : /^Digit\d$/.test(ev.code) ? ev.code.slice(5) : ev.code;
  // Windows registers a letter by its virtual key, which follows the layout: on QWERTZ the key
  // printed Z has code KeyY. Save the letter the tester pressed (P2-2). macOS registers the
  // physical key, so the code stays right there.
  if (!IS_MAC) {
    const ch = layout?.get?.(ev.code);
    if (ch && /^[a-z]$/i.test(ch)) key = ch.toUpperCase();
  }
  return [...mods, key].join('+');
}

let ctx = null; // { view: () => SettingsView, setView(v), showError(e) }
let recording = null; // action
let renewTimer = 0; // keeps hotkey_suspend alive while recording (backend ends it after 10 s)
const RENEW_MS = 8000;

function row(action) {
  return {
    li: $(`hk-${action}`), key: $(`hk-key-${action}`), rec: $(`hk-rec-${action}`),
    clear: $(`hk-clear-${action}`), state: $(`hk-state-${action}`), msg: $(`hk-msg-${action}`),
    note: $(`hk-note-${action}`),
  };
}

function buildRows() {
  const ul = $('hotkey-list');
  ul.replaceChildren(...ACTIONS.map(([action, label]) => {
    const li = el('li', 'item hk-row');
    li.id = `hk-${action}`;
    const name = el('div', 'grow');
    name.append(el('div', 'title', label));
    // Refusals are announced once, through #hk-live (F07-17): no role=alert here.
    const msg = el('div', 'field-error');
    msg.id = `hk-msg-${action}`;
    const note = el('div', 'hint hk-note');
    note.id = `hk-note-${action}`;
    name.append(msg, note);
    const key = el('kbd', 'hk-key');
    key.id = `hk-key-${action}`;
    const st = el('span', 'chip skip');
    st.id = `hk-state-${action}`;
    const rec = button('Record', 'btn small', () => (recording === action ? stop(action) : startRecord(action)), `Record key for ${label}`);
    rec.id = `hk-rec-${action}`;
    rec.setAttribute('aria-pressed', 'false');
    rec.setAttribute('aria-describedby', `hk-key-${action} hk-state-${action}`);
    rec.addEventListener('keydown', (ev) => onRecordKey(ev, action));
    rec.addEventListener('blur', () => { if (recording === action) stopped(action); });
    // data-key: a --config file that sets this key marks the row "Overridden by" and disables both (F07-23).
    rec.dataset.key = `hotkeys.${action}`;
    const clr = button('Clear', 'btn small quiet', () => clearKey(action), `Clear key for ${label}`);
    clr.id = `hk-clear-${action}`;
    clr.dataset.key = `hotkeys.${action}`;
    li.append(name, key, st, rec, clr);
    return li;
  }));
}

// One key runs one action, so there is no "Same as" state (spec K5 E2).
function stateInfo(acc, st) {
  if (!acc || st === 'none') return { label: 'Not set', cls: 'skip' };
  if (st === 'conflict') return { label: 'Used by another app', cls: 'bad' };
  return { label: 'OK', cls: 'ok' };
}

// K-R3 copy hk.help, with the F07 P2-1 rule (F-keys need Shift; on a Mac letters need ⌘).
export const HK_HELP = IS_MAC
  ? 'Press an F-key with ⇧ and ⌘, ⌥ or ⌃ (like ⇧⌘F2), or ⌥⇧⌘ with a letter or number (like ⌥⇧⌘K). On a laptop, hold Fn for F-keys. Esc cancels.'
  : 'Press an F-key with Shift and Ctrl or Alt (like Ctrl+Shift+F2), or Ctrl+Alt+Shift with a letter or number (like Ctrl+Alt+Shift+K). On a laptop, hold Fn for F-keys. Esc cancels.';

export function renderHotkeys(s) {
  if (!$('hotkey-list').children.length) buildRows();
  const keys = s?.hotkeys ?? {};
  const states = s?.hotkeyStates ?? {};
  $('hotkeys-box').hidden = !s?.hotkeys;
  if (!$('hotkeys-help').textContent) $('hotkeys-help').textContent = HK_HELP;
  for (const [action] of ACTIONS) {
    const r = row(action);
    const acc = keys[action] ?? '';
    if (recording !== action) r.key.textContent = formatAccel(acc) || '—';
    const info = stateInfo(acc, states[action]);
    r.state.className = `chip ${info.cls}`;
    r.state.textContent = info.label;
    r.clear.disabled = !acc;
  }
  // F07-9: a key another app held can be tried again once that app is closed.
  const failed = ACTIONS.filter(([a]) => states[a] === 'conflict').length;
  $('hk-retry-box').hidden = !failed;
}

/** Try every key again (F07-9). Returns the new view, or null on error. */
export async function retryHotkeys() {
  try {
    const v = await invoke('hotkey_retry');
    ctx?.setView?.(v);
    const n = Object.values(v?.hotkeyStates ?? {}).filter((x) => x === 'conflict').length;
    if ($('hk-live')) $('hk-live').textContent = n ? `${n === 1 ? '1 hotkey' : `${n} hotkeys`} still could not be set.` : 'All hotkeys work now.';
    return v;
  } catch (e) { ctx?.showError?.(e); return null; }
}

/** Settings → Capture is showing: bring the first broken key into view and focus its Record (F07-4). */
export function focusHotkeyProblem() {
  const states = ctx?.view?.()?.hotkeyStates ?? {};
  const bad = ACTIONS.map(([a]) => a).find((a) => states[a] === 'conflict');
  const target = bad ? $(`hk-${bad}`) : $('hotkeys-h');
  target?.scrollIntoView({ block: 'center' });
  if (bad) $(`hk-rec-${bad}`)?.focus();
}

function startRecord(action, note = '') {
  if (recording) stop(recording);
  recording = action;
  const r = row(action);
  r.msg.textContent = '';
  r.note.replaceChildren();
  if (note) r.note.textContent = note;
  r.li.classList.add('recording');
  r.rec.textContent = 'Press keys…';
  // The visible label is part of the accessible name while recording (P2-6, WCAG 2.5.3).
  r.rec.setAttribute('aria-label', `Press keys for ${LABEL[action]}`);
  r.rec.setAttribute('aria-pressed', 'true');
  r.key.textContent = '…';
  $('hk-live').textContent = `Recording a key for ${LABEL[action]}. ${note ? `${note} ` : ''}${HK_HELP}`;
  r.rec.focus();
  invoke('hotkey_suspend', { on: true }).catch(() => {});
  // The backend gives the keys back after 10 s; keep them released while the row says "Press keys…" (F07-1).
  clearInterval(renewTimer);
  renewTimer = setInterval(() => {
    if (recording) invoke('hotkey_suspend', { on: true }).catch(() => {});
  }, RENEW_MS);
}

function stop(action, keepMsg = false) {
  if (recording !== action) return;
  recording = null;
  clearInterval(renewTimer);
  const r = row(action);
  r.li.classList.remove('recording');
  r.rec.textContent = 'Record';
  r.rec.setAttribute('aria-label', `Record key for ${LABEL[action]}`);
  r.rec.setAttribute('aria-pressed', 'false');
  if (!keepMsg) $('hk-live').textContent = '';
  invoke('hotkey_suspend', { on: false }).catch(() => {});
  renderHotkeys(ctx.view());
}

// Focus left Record or the window (the backend then gives the keys back): say so instead of
// quietly showing the old key again (F07-1).
function stopped(action) {
  if (recording !== action) return;
  stop(action, true);
  const text = 'Recording stopped. Click Record to try again.';
  row(action).note.textContent = text;
  $('hk-live').textContent = text;
}
window.addEventListener('blur', () => { if (recording) stopped(recording); });

let checkSeq = 0; // drops the answer to an older key press

function onRecordKey(ev, action) {
  if (recording !== action) return;
  if (ev.key === 'Tab' && !ev.ctrlKey && !ev.altKey && !ev.metaKey) { stop(action); return; }
  ev.preventDefault();
  ev.stopPropagation();
  if (ev.repeat) return;
  const r = row(action);
  if (ev.key === 'Escape' && !ev.ctrlKey && !ev.altKey && !ev.metaKey) {
    stop(action);
    $('hk-live').textContent = 'Recording cancelled.';
    return;
  }
  if (MODIFIER_CODE.test(ev.code)) { // show the modifiers held so far
    r.key.textContent = formatAccel(accelFrom(ev).replace(/\+?[^+]*$/, '')) || '…';
    return;
  }
  // The backend owns the rule (K-R3 rule 1): a refused key shows why, and
  // Record keeps listening so the tester can press another one.
  const acc = accelFrom(ev);
  const seq = ++checkSeq;
  r.key.textContent = formatAccel(acc);
  invoke('hotkey_check', { action, accelerator: acc }).then((refusal) => {
    if (seq !== checkSeq || recording !== action) return;
    if (refusal) {
      r.msg.textContent = refusal.text || String(refusal);
      $('hk-live').textContent = r.msg.textContent;
      r.key.textContent = '…';
      return;
    }
    stop(action, true);
    setKey(action, acc);
  }, (e) => {
    if (seq !== checkSeq || recording !== action) return;
    r.msg.textContent = String(e?.message ?? e);
    $('hk-live').textContent = r.msg.textContent;
    r.key.textContent = '…';
  });
}

/**
 * Start recording a key for `action` (Settings → Capture must be showing). `note`: why, e.g. the
 * notice text "Your key for pass (⌘P) can't be used any more." (F07-13).
 */
export function recordKey(action, note = '') {
  if (!$(`hk-rec-${action}`) || $(`hk-rec-${action}`).disabled) return;
  $(`hk-${action}`).scrollIntoView({ block: 'center' });
  startRecord(action, note ? `${note.trim()} Press a new key.` : '');
}

/** Save a key. The backend refuses with a reason (taken by another app: nothing changes, F07-2). */
async function setKey(action, accelerator) {
  const r = row(action);
  r.msg.textContent = '';
  try {
    const v = await invoke('hotkey_set', { action, accelerator });
    ctx.setView(v);
    if (accelerator) r.note.replaceChildren();
    $('hk-live').textContent = accelerator ? `${LABEL[action]}: ${formatAccel(accelerator)}` : `${LABEL[action]}: no key`;
    return true;
  } catch (e) {
    r.msg.textContent = String(e?.message ?? e);
    $('hk-live').textContent = r.msg.textContent;
    renderHotkeys(ctx.view());
    return false;
  }
}

// Clear with Undo (F07-12). The first four keys work from any app, so clearing one says what is lost.
const MAIN = ['capture', 'region', 'resultMenu', 'showHideBar'];
async function clearKey(action) {
  const old = ctx.view()?.hotkeys?.[action] ?? '';
  if (!old || !(await setKey(action, ''))) return;
  const r = row(action);
  const text = MAIN.includes(action)
    ? `${LABEL[action]} key cleared. ${LABEL[action]} has no hotkey now.`
    : `${LABEL[action]} key cleared.`;
  const undo = button('Undo', 'btn small quiet', async () => {
    r.note.replaceChildren();
    if (await setKey(action, old)) r.rec.focus();
  }, `Undo: give ${LABEL[action]} ${formatAccel(old)} again`);
  r.note.replaceChildren(el('span', '', `${text} `), undo);
  $('hk-live').textContent = text;
  undo.focus();
}

export function initHotkeys(c) {
  ctx = c;
}

// ---------- first-launch Capture key check (J-R1 item 1, F07-5, F07-6) ----------

let checkTimer = 0;
let checkUnlisten = null;
let checkGen = 0; // a newer check (after Use these) ignores the older listener

// K-R3 UX 1: ⌥⇧⌘ / Ctrl+Alt+Shift + 7, 8, 9, 0 (mirroring F7–F10), Apple order on a Mac.
const ALT_SET = IS_MAC ? '⌥⇧⌘7, 8, 9 and 0' : 'Ctrl+Alt+Shift+7, 8, 9 and 0';

function showCheck({ text, alt = false, use = false, settings = false, ok = false, err = '' }) {
  $('key-check-text').textContent = text;
  $('key-check-alt').hidden = !alt;
  $('key-check-use').hidden = !use;
  $('key-check-alt-text').textContent = use ? `Use ${ALT_SET} instead?` : '';
  $('key-check-settings').hidden = !settings;
  $('key-check-ok').hidden = !ok;
  $('key-check-err').textContent = err;
  $('key-check-err').hidden = !err;
}

/** Wait 10 s for `key` (hotkey-check); `onMiss` runs when it does not arrive. */
async function waitForKey(key, onMiss) {
  endCheck();
  const gen = ++checkGen;
  const un = await listen('hotkey-check', (p) => { if (gen === checkGen && p?.ok !== false) keyWorks(key); });
  if (gen !== checkGen) { un?.(); return; }
  checkUnlisten = un;
  checkTimer = setTimeout(() => { if (gen === checkGen) onMiss(); }, 10000);
}

/** Show the check on Home once (settings.firstKeyCheckDone === false). */
export async function maybeStartKeyCheck(s) {
  if (!s || s.firstKeyCheckDone !== false || !$('key-check').hidden) return;
  const key = formatAccel(s.hotkeys?.capture) || (IS_MAC ? '⇧⌘F8' : 'Ctrl+Shift+F8');
  showCheck({ text: `Press ${key} once to check the Capture key.` });
  $('key-check').hidden = false;
  await waitForKey(key, () => {
    showCheck({ text: `${key} did not arrive. Another app may use it.`, alt: true, use: true });
    $('key-check-use').focus();
  });
}

function endCheck() {
  clearTimeout(checkTimer);
  checkUnlisten?.();
  checkUnlisten = null;
}

function keyWorks(key) {
  endCheck();
  checkGen++;
  showCheck({ text: `✓ ${key} works.`, ok: true });
  invoke('first_key_check_done').catch(() => {});
}

export function wireKeyCheck(showError, openHotkeySettings) {
  const close = () => { endCheck(); checkGen++; $('key-check').hidden = true; };
  $('key-check-use').addEventListener('click', async () => {
    let v;
    try {
      v = await invoke('hotkey_alternatives_apply');
    } catch (e) {
      // F07-6: the backend says which key blocks the set; nothing was changed. Say it in the card.
      showCheck({ text: $('key-check-text').textContent, alt: true, use: true, settings: true, err: String(e?.message ?? e) });
      $('key-check-settings').focus();
      return;
    }
    ctx?.setView?.(v);
    // F07-5: the new keys are proven with one press, like the first one. The check stays open
    // (first_key_check_done is sent when the key arrives or the tester chooses to keep it).
    const k = formatAccel(v?.hotkeys?.capture) || (IS_MAC ? '⌥⇧⌘8' : 'Ctrl+Alt+Shift+8');
    showCheck({ text: `Keys changed. Press ${k} once to check the new Capture key.` });
    $('key-check-h').focus();
    await waitForKey(k, () => {
      showCheck({ text: `${k} did not arrive either. Another app may use it, or the keyboard needs Fn. Set a key in Settings.`, alt: true, settings: true });
      $('key-check-settings').focus();
    });
  });
  $('key-check-later').addEventListener('click', async () => {
    try { await invoke('first_key_check_done'); close(); } catch (e) { showError(e); }
  });
  $('key-check-settings').addEventListener('click', () => openHotkeySettings?.());
  $('key-check-close').addEventListener('click', close);
}

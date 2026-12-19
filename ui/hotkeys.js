// Hotkeys (spec J4, J-R1 items 1, 8, 9): the list in Settings → Capture, the
// Record flow, the platform key labels and the first-launch Capture key check.
//
// Settings view: hotkeys { <action>: accelerator, "" = none },
// hotkeyStates { <action>: "ok" | "conflict" | "duplicate:<action>" | "none" },
// firstKeyCheckDone bool.
// Commands: hotkey_set { action, accelerator } → SettingsView (failure: old key
// kept, state "conflict"); hotkey_suspend { on }; hotkey_alternatives_apply →
// SettingsView; first_key_check_done. Event: hotkey-check { ok }.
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
const MAC_ORDER = ['⌃', '⌥', '⇧', '⌘'];
const WIN_ORDER = ['Ctrl', 'Alt', 'Shift', 'Win'];
const NAMED = {
  arrowleft: '←', left: '←', arrowright: '→', right: '→', arrowup: '↑', up: '↑', arrowdown: '↓', down: '↓',
  space: 'Space', enter: IS_MAC ? '↩' : 'Enter', tab: 'Tab', escape: 'Esc', backspace: IS_MAC ? '⌫' : 'Backspace',
  delete: IS_MAC ? '⌦' : 'Delete', home: 'Home', end: 'End', pageup: 'Page Up', pagedown: 'Page Down',
};

function keyLabel(code) {
  const lc = code.toLowerCase();
  if (NAMED[lc]) return NAMED[lc];
  const fromLayout = layout?.get?.(code);
  if (fromLayout && fromLayout.trim()) return fromLayout.toUpperCase();
  if (/^key[a-z]$/.test(lc)) return lc.slice(3).toUpperCase();
  if (/^digit\d$/.test(lc)) return lc.slice(5);
  if (/^numpad\d$/.test(lc)) return `Num ${lc.slice(6)}`;
  if (/^f\d{1,2}$/.test(lc)) return lc.toUpperCase();
  return code.length === 1 ? code.toUpperCase() : code;
}

/** "CmdOrCtrl+Shift+F8" → "⌘⇧F8" on a Mac, "Ctrl+Shift+F8" on Windows. "" → "". */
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
  const key = /^Key[A-Z]$/.test(ev.code) ? ev.code.slice(3) : /^Digit\d$/.test(ev.code) ? ev.code.slice(5) : ev.code;
  return [...mods, key].join('+');
}

// J-R1 item 9: keys the system keeps for itself.
function reserved(ev) {
  const c = ev.code;
  if (IS_MAC) {
    if (ev.metaKey && ['KeyQ', 'KeyW', 'KeyH', 'KeyM', 'Tab', 'Space'].includes(c)) return true;
    if (ev.metaKey && ev.shiftKey && ['Digit3', 'Digit4', 'Digit5'].includes(c)) return true;
    if (ev.ctrlKey && c.startsWith('Arrow')) return true;
    return false;
  }
  if (ev.metaKey) return true; // any Win key
  if (ev.altKey && (c === 'Tab' || c === 'F4')) return true;
  if (ev.ctrlKey && c.startsWith('Arrow')) return true;
  return false;
}

let ctx = null; // { view: () => SettingsView, setView(v), showError(e) }
let recording = null; // action

function row(action) {
  return {
    li: $(`hk-${action}`), key: $(`hk-key-${action}`), rec: $(`hk-rec-${action}`),
    clear: $(`hk-clear-${action}`), state: $(`hk-state-${action}`), msg: $(`hk-msg-${action}`),
  };
}

function buildRows() {
  const ul = $('hotkey-list');
  ul.replaceChildren(...ACTIONS.map(([action, label]) => {
    const li = el('li', 'item hk-row');
    li.id = `hk-${action}`;
    const name = el('div', 'grow');
    name.append(el('div', 'title', label));
    const msg = el('div', 'field-error');
    msg.id = `hk-msg-${action}`;
    msg.setAttribute('role', 'alert');
    name.append(msg);
    const key = el('kbd', 'hk-key');
    key.id = `hk-key-${action}`;
    const st = el('span', 'chip skip');
    st.id = `hk-state-${action}`;
    const rec = button('Record', 'btn small', () => (recording === action ? stop(action) : startRecord(action)), `Record key for ${label}`);
    rec.id = `hk-rec-${action}`;
    rec.setAttribute('aria-pressed', 'false');
    rec.setAttribute('aria-describedby', `hk-key-${action} hk-state-${action}`);
    rec.addEventListener('keydown', (ev) => onRecordKey(ev, action));
    rec.addEventListener('blur', () => { if (recording === action) stop(action); });
    const clr = button('Clear', 'btn small quiet', () => setKey(action, ''), `Clear key for ${label}`);
    clr.id = `hk-clear-${action}`;
    li.append(name, key, st, rec, clr);
    return li;
  }));
}

function stateInfo(acc, st) {
  if (!acc || st === 'none') return { label: 'Not set', cls: 'skip' };
  if (st === 'conflict') return { label: 'Used by another app', cls: 'bad' };
  if (typeof st === 'string' && st.startsWith('duplicate:')) return { label: `Same as ${LABEL[st.slice(10)] ?? st.slice(10)}`, cls: 'warn' };
  return { label: 'OK', cls: 'ok' };
}

export function renderHotkeys(s) {
  if (!$('hotkey-list').children.length) buildRows();
  const keys = s?.hotkeys ?? {};
  const states = s?.hotkeyStates ?? {};
  $('hotkeys-box').hidden = !s?.hotkeys;
  for (const [action] of ACTIONS) {
    const r = row(action);
    const acc = keys[action] ?? '';
    if (recording !== action) r.key.textContent = formatAccel(acc) || '—';
    const info = stateInfo(acc, states[action]);
    r.state.className = `chip ${info.cls}`;
    r.state.textContent = info.label;
    r.clear.disabled = !acc;
  }
}

function startRecord(action) {
  if (recording) stop(recording);
  recording = action;
  const r = row(action);
  r.msg.textContent = '';
  r.li.classList.add('recording');
  r.rec.textContent = 'Press keys…';
  r.rec.setAttribute('aria-pressed', 'true');
  r.key.textContent = '…';
  $('hk-live').textContent = `Recording a key for ${LABEL[action]}. Press it now, or Esc to cancel.`;
  r.rec.focus();
  invoke('hotkey_suspend', { on: true }).catch(() => {});
}

function stop(action, keepMsg = false) {
  if (recording !== action) return;
  recording = null;
  const r = row(action);
  r.li.classList.remove('recording');
  r.rec.textContent = 'Record';
  r.rec.setAttribute('aria-pressed', 'false');
  if (!keepMsg) $('hk-live').textContent = '';
  invoke('hotkey_suspend', { on: false }).catch(() => {});
  renderHotkeys(ctx.view());
}

function onRecordKey(ev, action) {
  if (recording !== action) return;
  if (ev.key === 'Tab' && !ev.ctrlKey && !ev.altKey && !ev.metaKey) { stop(action); return; }
  ev.preventDefault();
  ev.stopPropagation();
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
  if (reserved(ev)) { r.msg.textContent = 'Reserved by the system. Try another key.'; return; }
  if (!ev.ctrlKey && !ev.altKey && !ev.metaKey) {
    r.msg.textContent = IS_MAC ? 'Add ⌘, ⌃ or ⌥ to the key.' : 'Add Ctrl or Alt to the key.';
    return;
  }
  const acc = accelFrom(ev);
  stop(action, true);
  setKey(action, acc);
}

async function setKey(action, accelerator) {
  const r = row(action);
  r.msg.textContent = '';
  try {
    const v = await invoke('hotkey_set', { action, accelerator });
    ctx.setView(v);
    const st = v?.hotkeyStates?.[action];
    if (st === 'conflict' && accelerator) {
      r.msg.textContent = `${formatAccel(accelerator)} is used by another app. The old key stays.`;
      $('hk-live').textContent = r.msg.textContent;
    } else {
      $('hk-live').textContent = accelerator ? `${LABEL[action]}: ${formatAccel(accelerator)}` : `${LABEL[action]}: no key`;
    }
  } catch (e) {
    r.msg.textContent = String(e);
    renderHotkeys(ctx.view());
  }
}

export function initHotkeys(c) {
  ctx = c;
}

// ---------- first-launch Capture key check (J-R1 item 1) ----------

let checkTimer = 0;
let checkUnlisten = null;

const ALT_SET = IS_MAC ? '⌘⌥⇧F7, F8, F9 and F10' : 'Ctrl+Alt+Shift+F7, F8, F9 and F10';

/** Show the check on Home once (settings.firstKeyCheckDone === false). */
export async function maybeStartKeyCheck(s) {
  if (!s || s.firstKeyCheckDone !== false || !$('key-check').hidden) return;
  const key = formatAccel(s.hotkeys?.capture) || (IS_MAC ? '⌘⇧F8' : 'Ctrl+Shift+F8');
  $('key-check-text').textContent = `Press ${key} once to check the Capture key.`;
  $('key-check-alt').hidden = true;
  $('key-check-ok').hidden = true;
  $('key-check').hidden = false;
  checkUnlisten = await listen('hotkey-check', (p) => { if (p?.ok !== false) keyWorks(key); });
  clearTimeout(checkTimer);
  checkTimer = setTimeout(() => {
    $('key-check-text').textContent = `${key} did not arrive. Another app may use it.`;
    $('key-check-alt-text').textContent = `Use ${ALT_SET} instead?`;
    $('key-check-alt').hidden = false;
    $('key-check-use').focus();
  }, 10000);
}

function endCheck() {
  clearTimeout(checkTimer);
  checkUnlisten?.();
  checkUnlisten = null;
}

function keyWorks(key) {
  endCheck();
  $('key-check-text').textContent = `✓ ${key} works.`;
  $('key-check-alt').hidden = true;
  $('key-check-ok').hidden = false;
  invoke('first_key_check_done').catch(() => {});
}

export function wireKeyCheck(showError) {
  const close = () => { endCheck(); $('key-check').hidden = true; };
  $('key-check-use').addEventListener('click', async () => {
    try {
      const v = await invoke('hotkey_alternatives_apply');
      ctx?.setView?.(v);
      await invoke('first_key_check_done');
      const k = formatAccel(v?.hotkeys?.capture);
      endCheck();
      $('key-check-text').textContent = k ? `✓ Capture key is now ${k}.` : '✓ Keys changed.';
      $('key-check-alt').hidden = true;
      $('key-check-ok').hidden = false;
      $('key-check-close').focus();
    } catch (e) { showError(e); }
  });
  $('key-check-later').addEventListener('click', async () => {
    try { await invoke('first_key_check_done'); close(); } catch (e) { showError(e); }
  });
  $('key-check-close').addEventListener('click', close);
}

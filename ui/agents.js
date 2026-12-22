// Settings → AI apps (spec-mcp.md L-D3 FD-1, FD-10, FD-18..20, FD-25, FD-26; D1 where L-D3 keeps it).
// Loaded on first use of the tab (settings.js, through openLazy). The state is user-level only: it lives
// in agents.json behind the agents_* commands (ipc-contract "Section L"), never in a settings key, so no
// input here has data-key (settings.js would save it with settings_set).
//
// AgentsView { allow, paused, sockErr: "inUse" | "noWrite" | "other" | null, translocated, nonstdPath,
// rotationStopped, clientTimeoutMs, lastConnection: { name, at } | null, apps: [{ id, name, state:
// "allowed" | "denied", connected, firstSeen, lastUsed }] }. Names are ClientName, shown with textContent.
import { invoke, $, el, button, onEsc, listen, clientText, clientFull, clientNode, IS_WIN } from './dom.js';
import { formatAccel } from './hotkeys.js';

let ctx = null; // { toast, showError, settings: () => SettingsView, setKey: () => void, isOpen: () => boolean }
let view = null;
let removing = null; // app id with the inline Remove confirm open (a connected app, FD-19)

// FD-26: a plain reason, never an OS string.
const SOCK_REASON = {
  inUse: 'another copy of Testmate is using it',
  noWrite: "Testmate can't write to its data folder",
  other: 'an unexpected system error',
};

// FD-25 / D1: one row per app; file paths in <code>. ChatGPT has no setup in v1.
const code = (t) => el('code', null, t);
// QA P7 Q2-7: a file in the home folder as the tester's system writes it (`~` means nothing on Windows).
const home = (rel) => (IS_WIN ? `%USERPROFILE%\\${rel.replaceAll('/', '\\')}` : `~/${rel}`);
// `next`: what to do after Copy (value review #3); `install`: the app's own install link (value review #4).
const SETUP = [
  { id: 'claudeDesktop', app: 'Claude Desktop', where: () => ['Open the .mcpb file, or paste into ', code('claude_desktop_config.json')], buttons: [['mcpb', 'Save .mcpb file…'], ['copy', 'Copy JSON']] },
  { id: 'claudeCode', app: 'Claude Code', next: 'Run it in a terminal, then start a new Claude Code session.', where: () => ['Run it in a terminal (it adds Testmate for your user, not one project)'], buttons: [['copy', 'Copy command']] },
  { id: 'vscode', app: 'VS Code', get next() { return `Paste it into ${home('.copilot/mcp-config.json')}, then start a new chat (or restart VS Code).`; }, where: () => ['Add to VS Code asks VS Code to install it. Or paste into ', code(home('.copilot/mcp-config.json')), ' (Copilot Global)'], buttons: [['install', 'Add to VS Code'], ['copy', 'Copy JSON']] },
  { id: 'cursor', app: 'Cursor', get next() { return `Paste it into ${home('.cursor/mcp.json')}. Cursor loads it; if Testmate doesn't show, restart Cursor.`; }, where: () => ['Add to Cursor asks Cursor to install it. Or paste into ', code(home('.cursor/mcp.json'))], buttons: [['install', 'Add to Cursor'], ['copy', 'Copy JSON']] },
  { id: 'codex', app: 'Codex', where: () => [code(home('.codex/config.toml'))], buttons: [['copy', 'Copy TOML']] },
  { id: 'gemini', app: 'Gemini CLI', where: () => [code(home('.gemini/settings.json'))], buttons: [['copy', 'Copy JSON']] },
];
const ASK = 'Ask it: “What is Testmate\'s status?”';
// Value review #3: the step after pasting, then how to check it worked.
const afterCopy = (s, where) => `${s.next ?? `Paste it into ${where}, then restart ${s.app}.`} ${ASK}`;
const MCPB_NONSTD = "Testmate can't make this file on this computer. Use Copy JSON.";

const errText = (e) => (typeof e === 'string' ? e : e?.reason ?? e?.message ?? String(e));

export function initAgents(c) {
  ctx = c;
  buildSetup();
  $('ag-allow').addEventListener('change', () => setAllow($('ag-allow').checked));
  $('ag-resume').addEventListener('click', () => pauseOrResume(false, $('ag-resume')));
  $('ag-pause').addEventListener('click', () => pauseOrResume(true, $('ag-pause')));
  $('ag-key-change').addEventListener('click', () => ctx.setKey());
  $('ag-ask-again').addEventListener('click', async () => {
    const b = $('ag-ask-again');
    b.disabled = true;
    try { view = await invoke('agents_ask_again'); render(); $('ag-apps-h').focus(); } catch (e) { ctx.showError(e); } finally { b.disabled = false; }
  });
  $('ag-apps-h').tabIndex = -1;
  // The backend says when apps connect, ask, pause or are removed (event ag-state, an AgentsView and more).
  listen('ag-state', (v) => { if (v && typeof v === 'object') { view = v; if (ctx.isOpen()) render(); } });
}

/** Reads the state and draws the pane (the tab was chosen). */
export async function openAgents() {
  try {
    view = await invoke('agents_get');
  } catch (e) {
    ctx.showError(e);
  }
  render();
}

/** Settings changed (the Pause AI apps key): draw the key line again. */
export function settingsChanged() {
  if (view && ctx.isOpen()) renderKey();
}

function render() {
  const v = view;
  if (!v) return;
  $('ag-allow').checked = !!v.allow;
  const err = v.allow && v.sockErr ? SOCK_REASON[v.sockErr] ?? SOCK_REASON.other : '';
  $('ag-sockerr').hidden = !err;
  $('ag-sockerr').textContent = err ? `Couldn't open the connection for AI apps: ${err}. Turn it off and on again.` : '';
  $('ag-paused').hidden = !v.paused;
  $('ag-pause').hidden = !v.allow || !!v.paused;
  renderKey();
  $('ag-stopped').hidden = !v.rotationStopped;
  renderApps();
  renderConnect();
}

function renderKey() {
  const key = formatAccel(ctx.settings()?.hotkeys?.pauseAgents ?? '');
  $('ag-key-line').textContent = `Pause AI apps key: ${key || 'none'}`;
  $('ag-key-change').textContent = key ? 'Change' : 'Set key';
  // ag.set.nokey: only while AI apps are on and no key is set (Q1: no default key).
  $('ag-nokey').hidden = !view?.allow || !!key;
}

// ---------- allow, pause ----------

async function setAllow(on) {
  const box = $('ag-allow');
  box.disabled = true;
  try {
    view = await invoke('agents_set_allow', { on });
    render();
    if (!on) ctx.toast('AI apps are off. Connected apps were disconnected.', 5000);
  } catch (e) {
    box.checked = !!view?.allow; // F21-4: never show a state that wasn't saved
    ctx.showError(e);
  } finally {
    box.disabled = false;
  }
}

async function pauseOrResume(pause, btn) {
  btn.disabled = true;
  try {
    view = await invoke(pause ? 'agents_pause' : 'agents_resume');
    render();
    ctx.toast(pause ? 'AI apps paused.' : 'AI apps resumed.', 3000);
    // Focus stays on the matching control.
    (pause ? $('ag-resume') : (!$('ag-pause').hidden ? $('ag-pause') : $('ag-allow'))).focus();
  } catch (e) {
    ctx.showError(e);
  } finally {
    btn.disabled = false;
  }
}

// ---------- allowed apps (FD-19) ----------

const STATE = {
  allowed: { label: 'Allowed', cls: 'ok' },
  denied: { label: 'Not allowed', cls: 'bad' },
  connected: { label: '● Connected now', cls: 'ok' },
};

function renderApps() {
  const ul = $('ag-apps');
  const apps = view.apps ?? [];
  if (!apps.length) {
    ul.replaceChildren(el('li', 'item empty', 'No apps yet. An app is added the first time it asks and you allow it.'));
    return;
  }
  ul.replaceChildren(...apps.map((a) => {
    const li = el('li', 'item');
    li.dataset.app = a.id;
    const body = el('div', 'grow');
    const name = el('span', 'ag-app-name');
    name.append(clientNode(a.name));
    name.title = clientFull(a.name);
    body.append(name, el('div', 'hint', `First seen ${a.firstSeen || '—'} · Last used ${a.lastUsed || 'never'}`));
    const st = a.state === 'denied' ? STATE.denied : a.connected ? STATE.connected : STATE.allowed;
    li.append(body, el('span', `chip ${st.cls}`, st.label));
    if (a.state === 'denied') {
      const allow = button('Allow', 'btn small', () => allowApp(a, allow), `Allow ${clientFull(a.name)}`);
      allow.dataset.act = 'allow';
      li.append(allow);
    }
    const rm = button('Remove', 'btn small', () => removeApp(a, rm), `Remove ${clientFull(a.name)}`);
    rm.dataset.act = 'remove';
    li.append(rm);
    if (removing === a.id) li.append(removeConfirm(a));
    return li;
  }));
  if (removing && !apps.some((a) => a.id === removing)) removing = null;
}

function rowButton(id, act) {
  return $('ag-apps').querySelector(`[data-app="${CSS.escape(id)}"] [data-act="${act}"]`);
}

async function allowApp(a, btn) {
  btn.disabled = true;
  try {
    view = await invoke('agents_app_allow', { id: a.id });
    render();
    rowButton(a.id, 'remove')?.focus();
  } catch (e) {
    btn.disabled = false;
    ctx.showError(e);
  }
}

// A "Connected now" row asks first (focus on Cancel); other rows go at once with an 8 s Undo.
function removeApp(a, btn) {
  if (a.connected) {
    removing = a.id;
    renderApps();
    $('ag-apps').querySelector('.del-confirm .btn:not(.danger-fill)')?.focus();
    return;
  }
  doRemove(a, btn, true);
}

function removeConfirm(a) {
  const box = el('div', 'del-confirm');
  const q = el('p', 'q');
  q.id = `ag-rm-q-${a.id}`;
  q.append('Remove ', clientNode(a.name), '? It stops controlling this run now.');
  box.setAttribute('role', 'group');
  box.setAttribute('aria-labelledby', q.id);
  const cancel = () => { removing = null; renderApps(); rowButton(a.id, 'remove')?.focus(); };
  const no = button('Cancel', 'btn small', cancel);
  const yes = button('Remove', 'btn small danger-fill', () => doRemove(a, yes, false), `Remove ${clientFull(a.name)} now`);
  box.append(q, no, yes);
  onEsc(box, cancel);
  return box;
}

async function doRemove(a, btn, withUndo) {
  const idx = (view.apps ?? []).findIndex((x) => x.id === a.id);
  btn.disabled = true;
  let undo = null;
  try {
    ({ undo } = await invoke('agents_app_remove', { id: a.id }));
  } catch (e) {
    btn.disabled = false;
    ctx.showError(e);
    return;
  }
  removing = null;
  view = { ...view, apps: (view.apps ?? []).filter((x) => x.id !== a.id) };
  render();
  // Focus: the next row's Remove, else the one before, else the list heading.
  const rest = view.apps;
  const next = rest[Math.min(idx, rest.length - 1)];
  (next ? rowButton(next.id, 'remove') : $('ag-apps-h'))?.focus();
  const text = `Removed ${clientText(a.name)}. Testmate will ask you again next time it connects.`;
  if (!withUndo || !undo) { ctx.toast(text, 5000); return; }
  ctx.toast(text, 8000, {
    label: 'Undo',
    aria: `Undo: put back ${clientFull(a.name)}`,
    fn: async () => {
      try {
        view = await invoke('agents_app_undo', { undo });
        if (ctx.isOpen()) { render(); rowButton(a.id, 'remove')?.focus(); }
      } catch (e) { ctx.showError(e); }
    },
  });
}

// ---------- connect an AI app (FD-25) ----------

function buildSetup() {
  const ul = $('ag-setup');
  const rows = SETUP.map((s) => {
    const li = el('li', 'item');
    li.dataset.setup = s.id;
    const body = el('div', 'grow');
    const where = el('div', 'ag-where');
    where.append(...s.where());
    body.append(el('div', 'title', s.app), where);
    li.append(body);
    for (const [kind, label] of s.buttons) {
      // The accessible name starts with the visible label (WCAG 2.5.3), then names the app (ag.copy.aria).
      const b = button(label, 'btn small', () => (kind === 'mcpb' ? saveMcpb(b) : kind === 'install' ? installLink(s, b) : copySetup(s, b)), `${label}: setup for ${s.app}`);
      b.dataset.kind = kind;
      b.dataset.base = label;
      li.append(b);
    }
    return li;
  });
  const gpt = el('li', 'item');
  const body = el('div', 'grow');
  body.append(el('div', 'title', 'ChatGPT'), el('div', 'ag-where', "ChatGPT can't connect to apps on your computer yet."));
  gpt.append(body);
  ul.replaceChildren(...rows, gpt);
  const nonstd = el('span', 'sr-only', MCPB_NONSTD);
  nonstd.id = 'ag-mcpb-nonstd';
  ul.after(nonstd);
}

function renderConnect() {
  const v = view;
  $('ag-connect-off').hidden = !!v.allow;
  $('ag-transloc').hidden = !v.translocated;
  for (const b of $('ag-setup').querySelectorAll('button')) {
    const mcpbOff = b.dataset.kind === 'mcpb' && v.nonstdPath;
    b.disabled = !!v.translocated || mcpbOff;
    if (v.translocated) b.setAttribute('aria-describedby', 'ag-transloc');
    else if (mcpbOff) b.setAttribute('aria-describedby', 'ag-mcpb-nonstd');
    else b.removeAttribute('aria-describedby');
    if (b.dataset.kind === 'mcpb') b.title = mcpbOff ? MCPB_NONSTD : '';
  }
  const last = v.lastConnection;
  $('ag-last').textContent = last ? `Last connection: ${clientText(last.name)}, ${last.at}.` : 'No AI app has connected yet.';
}

async function copySetup(s, btn) {
  btn.disabled = true;
  $('ag-connect-msg').textContent = '';
  let out;
  try {
    out = await invoke('agents_setup_text', { app: s.id });
  } catch (e) {
    btn.disabled = !!view?.translocated;
    ctx.showError(e);
    return;
  }
  btn.disabled = false;
  try {
    await navigator.clipboard.writeText(out.text);
    $('ag-fallback').hidden = true;
    $('ag-connect-msg').textContent = `Copied. ${afterCopy(s, out.where)}`;
  } catch {
    // FD-25: the clipboard can refuse; the text is shown selected so ⌘C / Ctrl+C still works.
    const box = $('ag-fallback-text');
    $('ag-fallback').hidden = false;
    box.value = out.text;
    box.setAttribute('aria-label', `Setup for ${s.app}`);
    $('ag-connect-msg').textContent = afterCopy(s, out.where);
    box.focus();
    box.select();
  }
}

async function saveMcpb(btn) {
  btn.disabled = true;
  $('ag-connect-msg').textContent = '';
  try {
    const r = await invoke('agents_save_mcpb');
    if (r?.saved) $('ag-connect-msg').textContent = `Saved. Open the file to add Testmate to Claude Desktop. ${ASK}`;
  } catch (e) {
    $('ag-connect-msg').textContent = `Couldn't save the file: ${errText(e).replace(/[.\s]+$/, '')}. Choose another folder, or use Copy JSON.`;
  } finally {
    btn.disabled = !!view?.translocated || !!view?.nonstdPath;
  }
}

// Value review #4: VS Code and Cursor install from their own links (vscode:mcp/install, Cursor's
// anysphere.cursor-deeplink). Testmate builds the link from its own path and opens it; the app shows its own
// install screen, and Testmate's new-app prompt still comes on the first call, so consent is unchanged.
async function installLink(s, btn) {
  btn.disabled = true;
  $('ag-connect-msg').textContent = '';
  try {
    await invoke('agents_install_link', { app: s.id });
    $('ag-connect-msg').textContent = `${s.app} is opening. Check what it shows, then choose Install. ${ASK}`;
  } catch (e) {
    $('ag-connect-msg').textContent = `Couldn't open ${s.app}: ${errText(e).replace(/[.\s]+$/, '')}. Use Copy JSON.`;
  } finally {
    btn.disabled = !!view?.translocated;
  }
}

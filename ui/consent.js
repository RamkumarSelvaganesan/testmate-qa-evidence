// Consent prompts from AI apps (spec-mcp.md L-D3 FD-6..FD-9, FD-11; ipc-contract "Section L").
// Loaded on the first `ag-consent` event; app.js listens from boot (FE-6) and passes the events on in
// order. The deadline comes from the event, so a slow import never shortens the time to answer.
//
// ag-consent { op: "open" | "close", promptId, kind: "newApp" | "start" | "control", client: ClientName,
// untrusted: string | null (already the S-7 box text), deadline: epoch ms, canMore, steps?, reason? (close) }.
// ag_consent_answer { promptId, answer: "notnow" | "deny" | "allow" | "more" } → { ok } | { wait: true }.
//
// Keys (FD-7): [Not now] [Don't allow] [Allow]; no button has focus when a prompt opens (focus is on the
// heading). Allow works by click, Enter or Space only when focus got to it by Tab or the pointer and 1 s
// has passed since the prompt showed and since the window last became active; an earlier press shows
// "Wait a second, then choose." Esc and Not now = decide later (not remembered); only Don't allow is.
import { invoke, $, el, button, clientNode, clientText, clientFull, modalKeys } from './dom.js';

// ctx: { current(), toast(text, ms), setBarRow(row), barRow(), lastActive(), barLive(text),
//        releaseBar(), barNew(prompt | null), openMain(), backFromMain() }
let ctx = null;
let p = null;         // the prompt on screen: the last open payload, plus { shownAt, where, answering, opener, announced10, moreShown }
let tick = 0;
let armed = false;    // focus reached Allow by Tab or the pointer (FD-7)
let tabbing = false;
let pointer = false;

const WAIT = 'Wait a second, then choose.';
const UNTRUSTED_LABEL = 'From the file (not checked by Testmate)';
const NV = '(name not verified)';

export function initConsent(c) {
  ctx = c;
}

/** One ag-consent event. */
export function onConsent(ev) {
  if (!ev || typeof ev !== 'object') return;
  if (ev.op === 'close') { closed(ev); return; }
  if (ev.op !== 'open') return;
  if (p && p.promptId === ev.promptId) { extended(ev); return; }
  if (p) teardown(false);
  p = { ...ev, shownAt: Date.now(), where: null, answering: false, announced10: false, moreShown: false };
  armed = false;
  // FD-6: the new-app and start prompts are in the main window only; during a run the bar only says so.
  const inRun = ['bar', 'panel'].includes(ctx.current());
  if (p.kind === 'control' && ctx.current() === 'bar') showBarRow();
  else if (inRun) { p.where = 'strip'; ctx.barNew(p); }
  else showModal();
  tick = setInterval(update, 250);
  update();
}

/** The bar strip's [Open] for a new-app prompt during a run (FD-6). */
export async function openFromStrip() {
  if (!p || p.where !== 'strip') return;
  ctx.barNew(null);
  p.fromStrip = true;
  await ctx.openMain();
  p.shownAt = Date.now(); // the 1 s starts again where the prompt is shown
  showModal();
  update();
}

// ---------- the main-window prompt ----------

function title(kind, client) {
  const h = el('h2');
  h.id = 'agc-title';
  h.tabIndex = -1;
  const name = clientNode(client);
  const nv = el('span', 'nv', ` ${NV}`);
  if (kind === 'newApp') h.append('An AI app calling itself ', name, nv, ' wants to use Testmate');
  else if (kind === 'start') h.append(name, nv, ' wants to start a run');
  else h.append(name, nv, ' wants to control this run');
  return h;
}

function box(text) {
  const wrap = el('div', 'stack-s');
  const label = el('p', 'ag-box-label', UNTRUSTED_LABEL);
  label.id = 'agc-box-label';
  const pre = el('pre', 'ag-box');
  pre.id = 'agc-box';
  pre.tabIndex = 0; // a screen reader can read it (D2)
  pre.setAttribute('aria-labelledby', 'agc-box-label');
  const bdi = document.createElement('bdi');
  bdi.dir = 'auto';
  bdi.textContent = text; // S-7: plain text only
  pre.append(bdi);
  wrap.append(label, pre);
  return wrap;
}

function bodyFor() {
  const sub = (text) => { const n = el('p', 'sub', text); n.id = 'agc-body'; return n; };
  if (p.kind === 'newApp') {
    return [sub('It can read your runs and test cases and ask to start runs. It can also add test cases to "Agent cases" and open Testmate\'s privacy check. What it reads is sent to its AI provider. You can remove it in Settings → AI apps. It will ask you again before it starts or controls a run.')];
  }
  if (p.kind === 'start') {
    // ag.c.start.b: [box] {n} steps. The step count comes from the app (the file), not from the AI app.
    const n = Number.isInteger(p.steps) ? `${p.steps} ${p.steps === 1 ? 'step' : 'steps'}. ` : '';
    return [box(p.untrusted ?? 'Quick run (no test case)'), sub(`${n}It will be able to take screenshots and mark steps until the run ends. Its results stay "not confirmed" until you confirm them.`)];
  }
  const out = [sub('It will be able to take screenshots and mark steps in the run below. Its results stay "not confirmed" until you confirm them in Review.')];
  if (p.untrusted) out.push(box(p.untrusted));
  return out;
}

function showModal() {
  p.where = 'modal';
  p.opener = document.activeElement;
  let bg = $('ag-consent-modal');
  if (!bg) {
    bg = el('div', 'modal-bg');
    bg.id = 'ag-consent-modal';
    document.body.append(bg);
    modalKeys(bg, () => answer('notnow'));
  }
  const sec = el('section', 'modal card pad stack ag-consent');
  sec.setAttribute('role', 'alertdialog');
  sec.setAttribute('aria-modal', 'true');
  sec.setAttribute('aria-labelledby', 'agc-title');
  sec.dataset.kind = p.kind;
  const stat = el('p', 'hint', '');
  stat.id = 'agc-static';
  const live = el('p', 'sr-only');
  live.id = 'agc-live';
  live.setAttribute('role', 'status');
  live.setAttribute('aria-live', 'assertive');
  const wait = el('p', 'ag-wait');
  wait.id = 'agc-wait';
  wait.setAttribute('role', 'status');
  const count = el('span', 'ag-count grow');
  count.id = 'agc-count';
  count.setAttribute('aria-hidden', 'true');
  const more = button('More time', 'btn', () => answer('more'));
  more.id = 'agc-more';
  more.hidden = true;
  const notnow = button('Not now', 'btn', () => answer('notnow'));
  notnow.id = 'agc-notnow';
  const deny = button("Don't allow", 'btn', () => answer('deny'));
  deny.id = 'agc-deny';
  const allow = button('Allow', 'btn primary', null);
  allow.id = 'agc-allow';
  wireAllow(allow, sec);
  const acts = el('div', 'actions end');
  acts.append(count, more, notnow, deny, allow);
  sec.append(title(p.kind, p.client), ...bodyFor(), stat, wait, live, acts);
  sec.setAttribute('aria-describedby', 'agc-body agc-static');
  bg.replaceChildren(sec);
  bg.hidden = false;
  stat.textContent = `You have ${Math.max(1, Math.round((p.deadline - Date.now()) / 1000))} seconds to answer.`;
  // Focus is never stolen from the app under test (D9): only when Testmate is already in front.
  const h = $('agc-title');
  if (document.hasFocus()) h.focus();
  else window.addEventListener('focus', () => { if (p?.where === 'modal' && !sec.contains(document.activeElement)) h.focus(); }, { once: true });
}

// ---------- the bar row ("control this run", FD-6) ----------

function showBarRow() {
  p.where = 'bar';
  // Value review #7: the verb is never cut. Line 1 is the name (it shrinks) and the request (it never does);
  // line 2 says the name is not verified. The whole text is also the tooltip.
  const q = $('agask-q');
  const l1 = el('span', 'agask-l1');
  l1.append(clientNode(p.client, 'agask-who'), el('span', 'agask-what', ' wants to control this run.'));
  q.replaceChildren(l1, el('span', 'agask-l2', ' Name not verified.'));
  q.title = `${clientFull(p.client)} wants to control this run. Name not verified.`;
  $('agask-static').textContent = `You have ${Math.max(1, Math.round((p.deadline - Date.now()) / 1000))} seconds to answer. Press the Focus bar key to answer with the keyboard.`;
  for (const id of ['agask-notnow', 'agask-deny', 'agask-allow']) $(id).disabled = false;
  ctx.setBarRow('agask');
}

let barWired = false;
function wireBar() {
  if (barWired) return;
  barWired = true;
  $('agask-notnow').addEventListener('click', () => answer('notnow'));
  $('agask-deny').addEventListener('click', () => answer('deny'));
  wireAllow($('agask-allow'), $('bar-agask'));
  $('bar-agask').addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); answer('notnow'); }
  });
}

// ---------- Allow (FD-7) ----------

function wireAllow(allow, scope) {
  scope.addEventListener('keydown', (ev) => {
    if (ev.key === 'Tab') { tabbing = true; setTimeout(() => { tabbing = false; }, 0); }
  }, true);
  allow.addEventListener('pointerdown', () => { pointer = true; armed = true; setTimeout(() => { pointer = false; }, 0); });
  allow.addEventListener('focus', () => { armed = tabbing || pointer; });
  allow.addEventListener('blur', () => { armed = false; });
  allow.addEventListener('keydown', (ev) => {
    if (ev.key !== 'Enter' && ev.key !== ' ') return;
    ev.preventDefault();
    ev.stopPropagation();
    if (!ev.repeat) tryAllow(true);
  });
  allow.addEventListener('keyup', (ev) => { if (ev.key === ' ') ev.preventDefault(); });
  // Keyboard clicks (detail 0) are handled in keydown; a pointer click counts as reaching it by the pointer.
  allow.addEventListener('click', (ev) => { if (ev.detail > 0) tryAllow(false); });
}

function tryAllow(byKey) {
  if (!p || p.answering) return;
  const now = Date.now();
  const ready = now - p.shownAt >= 1000 && now - ctx.lastActive() >= 1000;
  if ((byKey && !armed) || !ready) { showWait(); return; }
  answer('allow');
}

function showWait() {
  const w = p?.where === 'bar' ? null : $('agc-wait');
  if (w) { w.textContent = ''; w.textContent = WAIT; }
  else ctx.barLive(WAIT);
}

// ---------- answers and closing ----------

async function answer(a) {
  if (!p || p.answering) return;
  const cur = p;
  if (a !== 'more') cur.answering = true;
  setButtons(false);
  let r = null;
  try {
    r = await invoke('ag_consent_answer', { promptId: cur.promptId, answer: a });
  } catch {
    // No longer waiting (timed out, or AI apps were turned off): the close event says so.
    if (p === cur) teardown(true);
    return;
  }
  if (p !== cur) return;
  if (r?.wait) { cur.answering = false; setButtons(true); showWait(); return; }
  if (a === 'more') { setButtons(true); return; }
  const name = clientText(cur.client);
  teardown(true);
  if (a === 'allow') ctx.toast(`Allowed ${name}.`, 4000);
  else if (a === 'deny') ctx.toast(`${name} was not allowed. Change this in Settings → AI apps.`, 6000);
}

function setButtons(on) {
  const ids = p?.where === 'bar' ? ['agask-notnow', 'agask-deny', 'agask-allow'] : ['agc-notnow', 'agc-deny', 'agc-allow', 'agc-more'];
  for (const id of ids) { const b = $(id); if (b) b.disabled = !on; }
}

function extended(ev) {
  // [More time] added 45 s (FD-8): the same prompt, a later deadline.
  const added = ev.deadline > p.deadline;
  Object.assign(p, { deadline: ev.deadline, canMore: ev.canMore, announced10: false, moreShown: false });
  p.answering = false;
  setButtons(true);
  if (added) live('Added 45 seconds.');
  update();
}

function closed(ev) {
  if (!p || p.promptId !== ev.promptId) return;
  // PO 2: Rust says why it closed; only the local fallback below has no reason.
  const timedOut = ev.reason ? ev.reason === 'timeout' : !p.answering && Date.now() >= p.deadline - 1500;
  const name = clientText(p.client);
  teardown(true);
  if (timedOut) ctx.toast(`No answer, so ${name} was not allowed this time. It can ask again in a minute.`, 6000);
}

function teardown(restore) {
  clearInterval(tick);
  const cur = p;
  p = null;
  if (!cur) return;
  if (cur.where === 'modal') {
    const bg = $('ag-consent-modal');
    const had = bg?.contains(document.activeElement);
    if (bg) { bg.hidden = true; bg.replaceChildren(); }
    if (cur.fromStrip) ctx.backFromMain();
    else if (restore && had && cur.opener?.isConnected) cur.opener.focus?.();
  } else if (cur.where === 'bar') {
    const had = $('bar-agask').contains(document.activeElement);
    if (ctx.barRow() === 'agask') ctx.setBarRow('main');
    if (had) ctx.releaseBar();
  } else if (cur.where === 'strip') ctx.barNew(null);
}

function live(text) {
  if (p?.where === 'modal') { const l = $('agc-live'); if (l) { l.textContent = ''; l.textContent = text; } }
  else ctx.barLive(text);
}

function update() {
  if (!p) return;
  const left = Math.max(0, Math.ceil((p.deadline - Date.now()) / 1000));
  if (p.where === 'modal') {
    $('agc-count').textContent = `Closes in ${left} s`;
    const more = $('agc-more');
    if (more) more.hidden = !(p.canMore && left <= 20);
  } else if (p.where === 'bar') {
    $('agask-count').textContent = `${left} s`;
  }
  // FD-8: the countdown is aria-hidden; "10 seconds left" is said once.
  if (left <= 10 && left > 0 && !p.announced10) { p.announced10 = true; live('10 seconds left to answer.'); }
  // The backend closes the prompt at the deadline; if its event never comes, close here.
  if (Date.now() > p.deadline + 2000) closed({ promptId: p.promptId });
}

wireBar();

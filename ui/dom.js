// Small shared helpers. All text from the backend or the machine is set with
// textContent, never as HTML.

export const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);

export const $ = (id) => document.getElementById(id);

export function el(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text !== undefined && text !== null) {
    n.textContent = text;
    n.dir = 'auto'; // tester text may be Arabic or Hebrew
  }
  return n;
}

export function button(text, cls, onClick, label) {
  const b = el('button', cls, text);
  b.type = 'button';
  if (label) b.setAttribute('aria-label', label);
  if (onClick) b.addEventListener('click', onClick);
  return b;
}

// F09-8: each status also has a shape (CSS draws it from data-glyph), so the colour is
// never the only cue; Skipped has its own look, apart from Not run.
export const STATUS = {
  pass: { label: 'Pass', cls: 'ok', glyph: '✓' },
  fail: { label: 'Fail', cls: 'bad', glyph: '✕' },
  blocked: { label: 'Blocked', cls: 'warn', glyph: '■' },
  skipped: { label: 'Skipped', cls: 'skip skipped', glyph: '↷' },
  notRun: { label: 'Not run', cls: 'skip notrun', glyph: '○' },
};

export const OVERALL = {
  passed: { label: 'Passed', cls: 'ok' },
  failed: { label: 'Failed', cls: 'bad' },
  blocked: { label: 'Blocked', cls: 'warn' },
  incomplete: { label: 'Incomplete', cls: 'skip' },
};

export const CATEGORY = {
  environment: 'Environment down',
  testData: 'Test data',
  otpCaptcha: 'OTP/Captcha',
  thirdParty: 'Third party',
  other: 'Other',
};

export function chip(info, extraCls) {
  const c = el('span', `chip ${info.cls}${extraCls ? ' ' + extraCls : ''}`, info.label);
  if (info.glyph) c.dataset.glyph = info.glyph;
  return c;
}

export const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;

// An icon button with a small trash can (SVG built with the DOM, so the CSP needs nothing extra).
const NS = 'http://www.w3.org/2000/svg';
const TRASH = ['M2.5 4h11', 'M6 4V2.6h4V4', 'M4 4l.7 9.4h6.6L12 4', 'M6.6 6.6v4.6', 'M9.4 6.6v4.6'];
export function trashButton(cls, label, disabled, title, onClick) {
  const svg = document.createElementNS(NS, 'svg');
  for (const [k, v] of [['viewBox', '0 0 16 16'], ['width', '15'], ['height', '15'], ['aria-hidden', 'true'], ['fill', 'none'],
    ['stroke', 'currentColor'], ['stroke-width', '1.4'], ['stroke-linecap', 'round']]) svg.setAttribute(k, v);
  for (const d of TRASH) {
    const path = document.createElementNS(NS, 'path');
    path.setAttribute('d', d);
    svg.append(path);
  }
  const b = button(null, `icon ${cls}`, onClick, label);
  b.append(svg);
  b.disabled = disabled;
  b.title = title;
  return b;
}

// Screenshot thumbnails (data URLs) are loaded once per evidence id and shared
// by the toast, Review and the privacy check. A failed load is not cached.
const thumbs = new Map(); // evidenceId → data URL
const pending = new Map(); // evidenceId → Promise<data URL | null>
export const cachedThumb = (id) => thumbs.get(id);
export function thumb(id) {
  if (thumbs.has(id)) return Promise.resolve(thumbs.get(id));
  if (!pending.has(id)) {
    pending.set(id, invoke('evidence_thumb', { evidenceId: id }).then((src) => {
      if (typeof src !== 'string' || !src.startsWith('data:image/')) return null;
      thumbs.set(id, src);
      return src;
    }).finally(() => pending.delete(id)));
  }
  return pending.get(id);
}

/** Esc on `node` runs `fn` (inline confirms and forms). */
export const onEsc = (node, fn) => node.addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape') { ev.preventDefault(); fn(ev); }
});

/** An inline error line under a form (announced when it changes). */
export function cardError() {
  const p = el('p', 'card-error');
  p.setAttribute('role', 'alert');
  return p;
}

/** Runs `fn` with `btn` disabled; a rejection is shown in `err` and enables `btn` again. */
export async function busyTry(btn, err, fn) {
  btn.disabled = true;
  try {
    await fn();
  } catch (e) {
    err.textContent = String(e);
    btn.disabled = false;
  }
}

// Backend events (Tauri 2 event plugin, no npm package needed). Resolves to an
// unlisten function, or null when events are not available (browser tests).
export async function listen(event, fn) {
  const T = window.__TAURI_INTERNALS__;
  if (!T || typeof T.transformCallback !== 'function') return null;
  try {
    const handler = T.transformCallback((msg) => fn(msg?.payload, msg));
    const id = await T.invoke('plugin:event|listen', { event, target: { kind: 'Any' }, handler });
    return () => T.invoke('plugin:event|unlisten', { event, eventId: id }).catch(() => {});
  } catch {
    return null;
  }
}

// Esc closes, Tab and Shift+Tab stay inside the dialog (like the extension guide).
const FOCUSABLE = 'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
export function modalKeys(bg, onEsc) {
  bg.addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); onEsc(); return; }
    if (ev.key !== 'Tab') return;
    const items = [...bg.querySelectorAll(FOCUSABLE)].filter((n) => n.offsetParent !== null);
    if (!items.length) return;
    const i = items.indexOf(document.activeElement);
    if (ev.shiftKey && i <= 0) { ev.preventDefault(); items[items.length - 1].focus(); }
    else if (!ev.shiftKey && i === items.length - 1) { ev.preventDefault(); items[0].focus(); }
  });
}

export function bytes(n) {
  if (n == null || !Number.isFinite(n)) return '';
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${Math.round(n / 1024)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

// U13: case-insensitive, so "macOS" (userAgentData.platform) counts too.
export const IS_MAC = /mac|iphone|ipad/i.test(navigator.userAgentData?.platform || navigator.platform || navigator.userAgent);

// ---------- one Jira key rule (U8) ----------
export const KEY_RE = /^[A-Z][A-Z0-9_]+-[1-9][0-9]*$/;
export const KEY_HELP = 'Use the format ABC-123 for the Jira key: project key, dash, number.'; // B_KEY
/**
 * Trim, then capitals (" qa-12 " → "QA-12"). F18-9: a pasted issue link
 * (…/browse/QA-12, …?selectedIssue=QA-12) gives its key.
 */
export function normKey(v) {
  const t = String(v ?? '').trim();
  const m = /\/browse\/([A-Za-z][A-Za-z0-9_]+-\d+)/.exec(t) ?? /[?&]selectedIssue=([A-Za-z][A-Za-z0-9_]+-\d+)/.exec(t);
  if (m) return m[1].toUpperCase();
  if (/^https?:\/\//i.test(t)) {
    const keys = t.match(/\b[A-Za-z][A-Za-z0-9_]+-\d+\b/g) ?? [];
    if (keys.length === 1) return keys[0].toUpperCase();
  }
  return t.toUpperCase();
}

// ---------- text limits (E8, U11, K-R2 7): read once, never cut ----------
// `limits` → { title, tester, env, stepText, expected, actual, reason, bugSummary, bugText, search }.
// Read on the first focus of a counted field (not at start); the defaults are the same table.
let LIMITS = { title: 200, tester: 80, env: 200, stepText: 2000, expected: 2000, actual: 5000, reason: 1000, bugSummary: 255, bugText: 5000, search: 200 };
let limitsLoad = null;
const limitsWaiting = new Set(); // counters drawn before the table came
export function loadLimits() {
  limitsLoad ??= Promise.resolve()
    .then(() => invoke('limits'))
    .then((l) => { if (l && typeof l === 'object') LIMITS = { ...LIMITS, ...l }; }, () => { /* keep the defaults */ })
    .then(() => { for (const update of limitsWaiting) update(); limitsWaiting.clear(); });
  return limitsLoad;
}
/**
 * Characters as the backend counts them: Unicode scalars after trimming. A
 * bug summary counts UTF-16 units of the collapsed text, as Jira does (F19 P2-3).
 */
export function textLength(v, limit) {
  if (limit === 'bugSummary') return String(v ?? '').trim().replace(/\s+/g, ' ').length;
  return [...String(v ?? '').trim()].length;
}
/** The K-R3 "len" text, or '' when the value fits. */
export function tooLong(value, limit, field) {
  const max = LIMITS[limit];
  const n = textLength(value, limit);
  return max && n > max ? `${field} is too long (${n} / ${max}).` : '';
}

/**
 * A live counter for a text field: hidden below 90% of the limit, then "n / max",
 * marked when over. Returns check() → the "len" text or ''. The counter sits
 * after `after` (default: the field) and is read out with the field.
 */
export function counter(input, limitOf, fieldOf, after = input) {
  const limitKey = () => (typeof limitOf === 'function' ? limitOf() : limitOf);
  const fieldName = () => (typeof fieldOf === 'function' ? fieldOf() : fieldOf);
  const c = el('span', 'counter');
  c.id = `${input.id || `f${Math.random().toString(36).slice(2, 8)}`}-count`;
  c.setAttribute('aria-live', 'polite');
  c.hidden = true;
  after.after(c);
  const desc = input.getAttribute('aria-describedby');
  input.setAttribute('aria-describedby', desc ? `${desc} ${c.id}` : c.id);
  const update = () => {
    const max = LIMITS[limitKey()];
    const n = textLength(input.value, limitKey());
    c.hidden = !max || n < max * 0.9;
    c.textContent = c.hidden ? '' : `${n} / ${max}`;
    c.classList.toggle('over', !!max && n > max);
  };
  input.addEventListener('input', update);
  if (!limitsLoad) {
    limitsWaiting.add(update);
    input.addEventListener('focus', loadLimits, { once: true });
  }
  update();
  return { update, check: () => tooLong(input.value, limitKey(), fieldName()), node: c };
}

// ---------- dialogs from lazy modules ----------

/** A module loader that loads once; a failed load is not kept, so the next call tries again. */
export function lazyModule(load) {
  let p = null;
  return () => (p ??= load().catch((e) => { p = null; throw e; }));
}

// One pending open at a time: a newer click replaces an older one (latest click wins).
let pendingOpen = null;

/**
 * Opens a dialog whose module may still be loading. While it loads, the opener is aria-busy and,
 * after 150 ms, the pointer shows a wait cursor. The open is dropped when Esc is pressed, another
 * lazy dialog is asked for, the screen changes, or the opener is gone (a redrawn row is found again
 * by its data-focus-key). `open(m, opener)` runs with the loaded module.
 */
export function openLazy(load, opener, open) {
  pendingOpen?.cancel();
  const root = document.documentElement;
  const screen = document.body.dataset.screen;
  const key = opener?.dataset?.focusKey;
  let done = false;
  const timer = setTimeout(() => root.classList.add('loading-wait'), 150);
  const onKey = (ev) => {
    if (ev.key !== 'Escape') return;
    ev.preventDefault();
    ev.stopPropagation(); // the dialog would have taken this Esc
    finish();
  };
  const me = { cancel: () => finish() };
  function finish() {
    if (done) return;
    done = true;
    clearTimeout(timer);
    root.classList.remove('loading-wait');
    opener?.removeAttribute?.('aria-busy');
    document.removeEventListener('keydown', onKey, true);
    if (pendingOpen === me) pendingOpen = null;
  }
  pendingOpen = me;
  opener?.setAttribute?.('aria-busy', 'true');
  document.addEventListener('keydown', onKey, true);
  return load().then((m) => {
    if (done) return undefined;
    finish();
    if (document.body.dataset.screen !== screen) return undefined;
    let from = opener;
    if (from && !from.isConnected) from = key ? document.querySelector(`[data-focus-key="${CSS.escape(key)}"]`) : null;
    if (opener && !from) return undefined;
    return open(m, from);
  }, (e) => { finish(); throw e; });
}

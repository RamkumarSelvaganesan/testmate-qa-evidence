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

export const STATUS = {
  pass: { label: 'Pass', cls: 'ok' },
  fail: { label: 'Fail', cls: 'bad' },
  blocked: { label: 'Blocked', cls: 'warn' },
  skipped: { label: 'Skipped', cls: 'skip' },
  notRun: { label: 'Not run', cls: 'skip' },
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

export const IS_MAC = /Mac|iPhone|iPad/.test(navigator.userAgentData?.platform || navigator.platform || navigator.userAgent);

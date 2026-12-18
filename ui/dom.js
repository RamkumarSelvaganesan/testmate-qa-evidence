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

// A small trash icon (SVG built with the DOM, so the CSP needs nothing extra).
export function trashIcon() {
  const NS = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 16 16');
  svg.setAttribute('width', '15');
  svg.setAttribute('height', '15');
  svg.setAttribute('aria-hidden', 'true');
  svg.setAttribute('fill', 'none');
  svg.setAttribute('stroke', 'currentColor');
  svg.setAttribute('stroke-width', '1.4');
  svg.setAttribute('stroke-linecap', 'round');
  for (const d of ['M2.5 4h11', 'M6 4V2.6h4V4', 'M4 4l.7 9.4h6.6L12 4', 'M6.6 6.6v4.6', 'M9.4 6.6v4.6']) {
    const path = document.createElementNS(NS, 'path');
    path.setAttribute('d', d);
    svg.append(path);
  }
  return svg;
}

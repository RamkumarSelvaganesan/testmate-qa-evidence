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

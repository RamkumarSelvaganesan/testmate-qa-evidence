// Masking for API and console evidence (spec I3, PRD section F). It runs in the
// extension, before anything is sent, so an unmasked secret never leaves the browser.
// Every function is pure and returns the masked value plus the list of what it masked.

export const MASK = '•••';

// Matched anywhere in the name once separators are removed: "x-api-key", "access_token", "setCookie".
const NAME_FRAGMENTS = ['token', 'secret', 'password', 'apikey', 'authorization', 'cookie'];
// Short words that also occur inside harmless names ("footprint", "discard"), so they only
// match at the start or end of a word of the name: "otpCode", "card_number", "creditcard".
const NAME_WORDS = ['otp', 'card', 'cvv', 'cvc'];

const JWT = /eyJ[\w-]+\.[\w-]+\.[\w-]+/g;
const BEARER = /\bBearer\s+[\w.~+/=-]+/gi;
// 14 to 19 digits, so 13-digit epoch-millisecond timestamps are never taken for cards.
const CARD_NUMBER = /\b\d(?:[ -]?\d){13,18}\b/g;
// name=value, name: value, "name": "value" inside free text such as console messages.
const TEXT_PAIR = /([\w.-]+)(["']?\s*[:=]\s*["']?)([^\s"'&,;}\]]+)/g;

export function isSensitiveName(name) {
  const text = String(name);
  const compact = text.toLowerCase().replace(/[^a-z0-9]/g, '');
  if (NAME_FRAGMENTS.some((fragment) => compact.includes(fragment))) return true;
  const words = text
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .toLowerCase()
    .split(/[^a-z0-9]+/);
  return words.some((word) => NAME_WORDS.some((w) => word.startsWith(w) || word.endsWith(w)));
}

function passesLuhn(digits) {
  let sum = 0;
  for (let i = 0; i < digits.length; i += 1) {
    let d = Number(digits[digits.length - 1 - i]);
    if (i % 2 === 1) {
      d *= 2;
      if (d > 9) d -= 9;
    }
    sum += d;
  }
  return sum % 10 === 0;
}

function isCardNumber(candidate) {
  const digits = candidate.replace(/[ -]/g, '');
  return digits.length >= 14 && digits.length <= 19 && passesLuhn(digits);
}

/** True for a whole value that is a secret on its own: a JWT, a Bearer value or a card number. */
export function looksSecret(value) {
  if (typeof value === 'number') return Number.isInteger(value) && isCardNumber(String(value));
  if (typeof value !== 'string') return false;
  const v = value.trim();
  return /^eyJ[\w-]+\.[\w-]+\.[\w-]+$/.test(v) || /^Bearer\s/i.test(v) || (/^[\d -]+$/.test(v) && isCardNumber(v));
}

/** Masks secrets inside free text (console messages, HTML, plain-text bodies). */
export function maskText(text) {
  const masked = [];
  // Bearer values go first: as a name-value pair, "Authorization: Bearer abc" would only mask "Bearer".
  const value = String(text)
    .replace(BEARER, () => {
      masked.push('bearer');
      return `Bearer ${MASK}`;
    })
    .replace(JWT, () => {
      masked.push('jwt');
      return MASK;
    })
    .replace(CARD_NUMBER, (match) => {
      if (!isCardNumber(match)) return match;
      masked.push('card-number');
      return MASK;
    })
    .replace(TEXT_PAIR, (match, name, separator) => {
      if (!isSensitiveName(name)) return match;
      masked.push(name);
      return `${name}${separator}${MASK}`;
    });
  return { value, masked };
}

function safeDecode(component) {
  try {
    return decodeURIComponent(component.replace(/\+/g, ' '));
  } catch {
    return component;
  }
}

/** Masks an application/x-www-form-urlencoded string (also used for URL query strings). */
export function maskFormEncoded(text) {
  const masked = [];
  const value = text
    .split('&')
    .map((pair) => {
      const eq = pair.indexOf('=');
      if (eq < 0) return pair;
      const name = safeDecode(pair.slice(0, eq));
      if (!isSensitiveName(name) && !looksSecret(safeDecode(pair.slice(eq + 1)))) return pair;
      masked.push(name);
      return `${pair.slice(0, eq)}=${MASK}`;
    })
    .join('&');
  return { value, masked };
}

/** Masks the query string of a URL, leaving the rest of it byte for byte. */
export function maskUrl(url) {
  const hashAt = url.indexOf('#');
  const beforeHash = hashAt < 0 ? url : url.slice(0, hashAt);
  const hash = hashAt < 0 ? '' : url.slice(hashAt);
  const queryAt = beforeHash.indexOf('?');
  if (queryAt < 0) return { value: url, masked: [] };
  const query = maskFormEncoded(beforeHash.slice(queryAt + 1));
  return { value: beforeHash.slice(0, queryAt + 1) + query.value + hash, masked: query.masked };
}

/** Masks a header object (name → value) as Chrome DevTools Protocol reports it. */
export function maskHeaders(headers = {}) {
  const masked = [];
  const value = {};
  for (const [name, headerValue] of Object.entries(headers)) {
    if (isSensitiveName(name)) {
      value[name] = MASK;
      masked.push(name);
      continue;
    }
    const inner = maskText(headerValue);
    value[name] = inner.value;
    if (inner.masked.length > 0) masked.push(name);
  }
  return { value, masked };
}

function maskJsonNode(node, path, masked) {
  if (Array.isArray(node)) return node.map((item, i) => maskJsonNode(item, `${path}[${i}]`, masked));
  if (node !== null && typeof node === 'object') {
    const out = {};
    for (const [key, child] of Object.entries(node)) {
      const childPath = `${path}.${key}`;
      if (child !== null && isSensitiveName(key)) {
        out[key] = MASK;
        masked.push(childPath);
      } else {
        out[key] = maskJsonNode(child, childPath, masked);
      }
    }
    return out;
  }
  if (looksSecret(node)) {
    masked.push(path);
    return MASK;
  }
  return node;
}

/** Masks a parsed JSON value at any depth. Paths in `masked` look like `$.user.cards[0].cvv`. */
export function maskJson(value) {
  const masked = [];
  return { value: maskJsonNode(value, '$', masked), masked };
}

// Multipart bodies keep only part names, file names and sizes (PRD section F).
function summariseMultipart(body, contentType) {
  const boundary = /boundary="?([^";]+)"?/i.exec(contentType)?.[1];
  if (!boundary) return { value: MASK, masked: ['multipart'] };
  const lines = body
    .split(`--${boundary}`)
    .slice(1, -1)
    .map((part) => {
      const split = part.indexOf('\r\n\r\n');
      const head = split < 0 ? part : part.slice(0, split);
      const content = split < 0 ? '' : part.slice(split + 4, -2);
      const name = /name="([^"]*)"/i.exec(head)?.[1] ?? '';
      const fileName = /filename="([^"]*)"/i.exec(head)?.[1];
      const size = new TextEncoder().encode(content).length;
      return fileName === undefined ? `${name}: ${size} bytes` : `${name} (${fileName}): ${size} bytes`;
    });
  return { value: lines.join('\n'), masked: ['multipart'] };
}

/** Masks a request or response body according to its content type. */
export function maskBody(body, contentType = '') {
  if (body === null || body === undefined || body === '') return { value: body ?? null, masked: [] };
  const type = contentType.toLowerCase();
  if (type.includes('multipart/form-data')) return summariseMultipart(body, contentType);
  if (type.includes('x-www-form-urlencoded')) return maskFormEncoded(body);
  const trimmed = body.trimStart();
  if (type.includes('json') || trimmed.startsWith('{') || trimmed.startsWith('[')) {
    let parsed;
    try {
      parsed = JSON.parse(body);
    } catch {
      return maskText(body);
    }
    const result = maskJson(parsed);
    // Re-serialising would change the formatting, so the original text is kept when nothing was masked.
    return { value: result.masked.length > 0 ? JSON.stringify(result.value) : body, masked: result.masked };
  }
  return maskText(body);
}

function headerValue(headers, name) {
  const wanted = name.toLowerCase();
  for (const [key, value] of Object.entries(headers ?? {})) if (key.toLowerCase() === wanted) return value;
  return '';
}

/**
 * Masks every part of a recorded call that can carry a secret. Each entry of `_masked`
 * is `<where>:<name or JSON path>`, for example `request.body:$.user.password`.
 */
export function maskCall(call) {
  const flags = [];
  const note = (where, result) => {
    for (const name of result.masked) flags.push(`${where}:${name}`);
    return result.value;
  };
  return {
    ...call,
    url: note('url', maskUrl(call.url)),
    redirects: call.redirects.map((hop) => ({ ...hop, url: note('redirect', maskUrl(hop.url)) })),
    request: {
      ...call.request,
      headers: note('request.headers', maskHeaders(call.request.headers)),
      body: note('request.body', maskBody(call.request.body, headerValue(call.request.headers, 'content-type'))),
    },
    response: {
      ...call.response,
      headers: note('response.headers', maskHeaders(call.response.headers)),
      body: note(
        'response.body',
        maskBody(call.response.body, call.response.mimeType || headerValue(call.response.headers, 'content-type')),
      ),
    },
    _masked: flags,
  };
}

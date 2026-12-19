// Masking for API and console evidence (spec I3, PRD section F, AC-S07.N1 and N2). It runs in
// the extension, before anything is sent, so an unmasked secret or piece of personal data never
// leaves the browser. Every function is pure and returns the masked value, the list of masked
// places (`masked`) and the list of reasons (`reasons`, for example ["email", "card"]).
//
// Two kinds of rule:
// - Names: a header, query or form field, JSON key or `name=value` in text whose name says
//   it holds a secret or personal data. See `sensitiveCategory`.
// - Values: data that is recognisable on its own wherever it appears. See `maskValues`.
//
// Performance: every pattern below is anchored with a look-behind and has bounded repeats,
// so each pass is linear in the text length (1 MB of text masks in a few milliseconds).

export const MASK = '•••';

// ---------------------------------------------------------------------------------------------
// Names

// Matched anywhere in the name once separators are removed: "x-api-key", "access_token", "setCookie".
const SECRET_FRAGMENTS = [
  ['password', 'password'],
  ['passwd', 'password'],
  ['passcode', 'password'],
  ['token', 'secret'],
  ['secret', 'secret'],
  ['apikey', 'secret'],
  ['authorization', 'secret'],
  ['cookie', 'secret'],
  ['codeverifier', 'secret'], // OAuth PKCE code_verifier
  // Signed links and credentials (P2-2): X-Amz-Signature, X-Amz-Credential, X-Goog-Signature,
  // accessKey, private_key, client_assertion, X-CSRF-Token, Ocp-Apim-Subscription-Key.
  ['signature', 'secret'],
  ['credential', 'secret'],
  ['accesskey', 'secret'],
  ['privatekey', 'secret'],
  ['assertion', 'secret'],
  ['csrf', 'secret'],
  ['xsrf', 'secret'],
  ['subscriptionkey', 'secret'],
];

// Session IDs (F11-23). A word containing "sessionid" (`JSESSIONID`, `ASPSESSIONIDxx`) or ending in
// "sessid" (`PHPSESSID`), or the words "session id" / "session key" (`session_id`, `sessionId`,
// `ASP.NET_SessionId`). `sid` only as the whole name, `X-Sid` or Express `connect.sid`, so Twilio-style
// `MessageSid` ids stay. A bare `session` (often an object of settings) is not masked by name;
// session cookies are masked anyway because `Cookie` and `Set-Cookie` are masked whole.
function isSessionName(words) {
  const last = words.length - 1;
  if (words[last] === 'sid' && (last === 0 || words[last - 1] === 'connect' || (last === 1 && words[0] === 'x'))) return true;
  for (let i = 0; i < words.length; i += 1) {
    const word = words[i];
    if (word.includes('sessionid') || word.endsWith('sessid')) return true;
    if (word === 'session' && (words[i + 1] === 'id' || words[i + 1] === 'key')) return true;
  }
  return false;
}

// A word of the name equal to one of these. Short words that also occur inside harmless words
// ("span", "zipper", "pinned", "hotel") are only matched whole.
const EXACT_WORDS = new Map([
  ['upi', 'upi'],
  ['vpa', 'upi'],
  ['pan', 'pan'],
  ['ssn', 'national-id'],
  ['nin', 'national-id'],
  ['dob', 'dob'],
  ['tel', 'phone'],
  ['mail', 'email'],
  ['zip', 'postcode'],
  ['addr', 'address'],
  ['acct', 'account'],
  ['pin', 'pin'],
  ['mpin', 'pin'],
  ['expiry', 'card'],
  ['pass', 'password'], // whole word only: not "passenger", "bypass", "compass"
  ['sig', 'secret'], // Azure SAS `sig=`
  ['auth', 'secret'], // `?auth=`, `X-Auth`; not "author", "oauth"
]);

// A word of the name that starts or ends with one of these ("otpCode", "creditcard", "emails",
// "phoneNumber", "billingaddress"). Order matters: "emailaddress" is an email.
const EDGE_WORDS = [
  ['pwd', 'password'],
  ['otp', 'otp'],
  ['cvv', 'cvv'],
  ['cvc', 'cvv'],
  ['card', 'card'],
  ['ccnum', 'card'],
  ['email', 'email'],
  ['phone', 'phone'],
  ['mobile', 'phone'],
  ['msisdn', 'phone'],
  ['telephone', 'phone'],
  ['iban', 'iban'],
  ['account', 'account'],
  ['aadhaar', 'aadhaar'],
  ['aadhar', 'aadhaar'],
  ['passport', 'national-id'],
  ['birth', 'dob'],
  ['postcode', 'postcode'],
  ['postalcode', 'postcode'],
  ['zipcode', 'postcode'],
  ['pincode', 'postcode'],
  ['address', 'address'],
  ['street', 'address'],
];

// Two adjacent words read as one: "national_id", "postal code", "cc-number", "exp_month".
const JOINED_WORDS = new Map([
  ['nationalid', 'national-id'],
  ['postalcode', 'postcode'],
  ['zipcode', 'postcode'],
  ['pincode', 'postcode'],
  ['ccnumber', 'card'],
  ['ccnum', 'card'],
  ['expmonth', 'card'],
  ['expyear', 'card'],
  ['expirymonth', 'card'],
  ['expiryyear', 'card'],
  ['upiid', 'upi'],
]);

// Words that contain a term but are not personal data.
const NOT_SENSITIVE_WORDS = new Set([
  'discard', 'wildcard', 'scorecard', 'cardinal', 'cardinality', 'cardio',
  'iphone', 'headphone', 'microphone', 'smartphone', 'megaphone', 'xylophone',
  'automobile', 'accountability',
]);

// "ipAddress", "remote_addr", "macAddress", "serverAddress": network, not postal, addresses.
const TECHNICAL_ADDRESS = new Set([
  'ip', 'ipv4', 'ipv6', 'mac', 'remote', 'local', 'server', 'host', 'socket', 'bind', 'listen',
  'proxy', 'gateway', 'web', 'url', 'base', 'mem', 'memory', 'contract', 'broadcast', 'multicast',
  'network', 'net', 'dns', 'peer', 'node', 'bluetooth', 'ble', 'hardware', 'physical', 'virtual',
  'loopback', 'smtp', 'http', 'https', 'rpc', 'api', 'endpoint', 'service', 'cluster', 'pod',
  'public', 'private', 'ws', 'wss', 'tcp', 'udp',
]);

// A last word that turns a personal-data name into a setting or a flag about it:
// "cardType", "emailVerified", "phoneCountry", "addressFormat", "accountStatus".
// Never applied to secrets, passwords, OTPs, PINs or CVVs.
const QUALIFIERS = new Set([
  'type', 'types', 'kind', 'brand', 'network', 'scheme', 'issuer', 'status', 'state', 'verified',
  'verification', 'valid', 'validated', 'validation', 'confirmed', 'enabled', 'disabled',
  'required', 'optional', 'visible', 'hidden', 'editable', 'count', 'length', 'len', 'min', 'max',
  'limit', 'mask', 'masked', 'pattern', 'regex', 'format', 'placeholder', 'hint', 'label', 'title',
  'error', 'errors', 'message', 'policy', 'template', 'file', 'path', 'url', 'provider', 'domain',
  'country', 'prefix', 'source', 'channel', 'preference', 'preferences', 'consent', 'optin',
  'optout', 'mode', 'exists', 'available', 'allowed', 'supported', 'changed', 'updated',
]);

const STRONG_REASONS = new Set(['password', 'secret', 'otp', 'pin', 'cvv']);

function splitWords(name) {
  return String(name)
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1 $2')
    .toLowerCase()
    .split(/[^a-z0-9]+/)
    .filter(Boolean);
}

function wordReason(word, previous) {
  if (NOT_SENSITIVE_WORDS.has(word)) return null;
  const exact = EXACT_WORDS.get(word);
  if (exact) return exact === 'address' && TECHNICAL_ADDRESS.has(previous) ? null : exact;
  for (const [term, reason] of EDGE_WORDS) {
    const starts = word.startsWith(term);
    if (!starts && !word.endsWith(term)) continue;
    if (reason === 'address') {
      const prefix = starts ? '' : word.slice(0, word.length - term.length);
      if (TECHNICAL_ADDRESS.has(previous) || TECHNICAL_ADDRESS.has(prefix)) continue;
    }
    return reason;
  }
  return null;
}

function categorise(name) {
  const words = splitWords(name);
  const compact = words.join('');
  for (const [fragment, reason] of SECRET_FRAGMENTS) if (compact.includes(fragment)) return reason;
  if (isSessionName(words)) return 'secret';
  for (let i = 0; i < words.length; i += 1) {
    const reason = wordReason(words[i], words[i - 1]) ?? (i + 1 < words.length ? JOINED_WORDS.get(words[i] + words[i + 1]) : undefined);
    if (!reason) continue;
    const last = words.length - 1;
    const sensitiveWordIsLast = i === last || (i + 1 === last && JOINED_WORDS.has(words[i] + words[last]));
    if (!STRONG_REASONS.has(reason) && !sensitiveWordIsLast && QUALIFIERS.has(words[last])) return null;
    return reason;
  }
  return null;
}

// Names repeat a lot (every item of a JSON array has the same keys), so results are cached.
const categoryCache = new Map();

/** The reason a field with this name is masked ("email", "card", "secret", …), or null. */
export function sensitiveCategory(name) {
  const key = String(name);
  let reason = categoryCache.get(key);
  if (reason === undefined) {
    reason = categorise(key);
    if (categoryCache.size > 5000) categoryCache.clear();
    categoryCache.set(key, reason);
  }
  return reason;
}

/**
 * `sensitiveCategory` for query strings, form fields and headers, where a name ending in `key`
 * (`?key=` Google API keys, `X-Goog-Api-Key`) is a secret too (P2-2). JSON keys named `key` are
 * mostly i18n or list keys, so they are not masked by this rule.
 */
function fieldCategory(name) {
  const reason = sensitiveCategory(name);
  if (reason) return reason;
  const lower = String(name).toLowerCase();
  return lower === 'key' || /[^a-z0-9]key$/.test(lower) || /[a-z0-9]Key$/.test(String(name)) ? 'secret' : null;
}

export function isSensitiveName(name) {
  return sensitiveCategory(name) !== null;
}

/**
 * Whether a value under a sensitive name is masked. Booleans, null and empty strings say nothing
 * about the person and stay ("emailVerified": true). A phone field needs at least 6 digits, so
 * flags such as "mobile": "ios" or the `sec-ch-ua-mobile: ?0` header stay.
 */
function masksNamedValue(reason, value) {
  if (value === null || value === undefined || typeof value === 'boolean') return false;
  if (typeof value === 'string' && value.trim() === '') return false;
  if (reason === 'phone' && (typeof value === 'string' || typeof value === 'number')) {
    return String(value).replace(/\D/g, '').length >= 6;
  }
  return true;
}

// ---------------------------------------------------------------------------------------------
// Value checks

// Card numbers start with 2–6 (Visa, Mastercard, Amex, Discover, RuPay 6) or 8 (RuPay 81/82),
// so long ids and snowflake ids starting with 1, 7 or 9 are never taken for cards. 13 digits
// (old Visa) need separators, so 13-digit epoch-millisecond timestamps are never taken either.
function isCardNumber(candidate) {
  // One pass over the characters, no copies: spaces and dashes are separators, the rest digits.
  let n = 0;
  let first = 0;
  for (let i = 0; i < candidate.length; i += 1) {
    const c = candidate.charCodeAt(i);
    if (c === 32 || c === 45) continue;
    if (n === 0) first = c;
    n += 1;
  }
  if (n < 13 || n > 19 || first < 50 || first > 56 || first === 55) return false; // starts 2-6 or 8
  if (n === 13 && candidate.length === 13) return false;
  let sum = 0;
  let k = 0;
  for (let i = candidate.length - 1; i >= 0; i -= 1) {
    const c = candidate.charCodeAt(i);
    if (c === 32 || c === 45) continue;
    let d = c - 48;
    if (k % 2 === 1) {
      d *= 2;
      if (d > 9) d -= 9;
    }
    sum += d;
    k += 1;
  }
  return sum % 10 === 0;
}

// IBAN: country, two check digits, then the account; valid when the mod-97 remainder is 1.
function isIban(candidate) {
  const compact = candidate.replace(/ /g, '');
  if (compact.length < 15 || compact.length > 34) return false;
  const rearranged = compact.slice(4) + compact.slice(0, 4);
  let remainder = 0;
  for (const ch of rearranged) {
    const code = ch.charCodeAt(0);
    if (code >= 48 && code <= 57) remainder = (remainder * 10 + (code - 48)) % 97;
    else remainder = (remainder * 100 + (code - 55)) % 97;
  }
  return remainder === 1;
}

const VERHOEFF_D = [
  [0, 1, 2, 3, 4, 5, 6, 7, 8, 9], [1, 2, 3, 4, 0, 6, 7, 8, 9, 5], [2, 3, 4, 0, 1, 7, 8, 9, 5, 6],
  [3, 4, 0, 1, 2, 8, 9, 5, 6, 7], [4, 0, 1, 2, 3, 9, 5, 6, 7, 8], [5, 9, 8, 7, 6, 0, 4, 3, 2, 1],
  [6, 5, 9, 8, 7, 1, 0, 4, 3, 2], [7, 6, 5, 9, 8, 2, 1, 0, 4, 3], [8, 7, 6, 5, 9, 3, 2, 1, 0, 4],
  [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
];
const VERHOEFF_P = [
  [0, 1, 2, 3, 4, 5, 6, 7, 8, 9], [1, 5, 7, 6, 2, 8, 3, 0, 9, 4], [5, 8, 0, 3, 7, 9, 6, 1, 4, 2],
  [8, 9, 1, 6, 0, 4, 3, 5, 2, 7], [9, 4, 5, 3, 1, 2, 7, 6, 0, 8], [4, 2, 8, 6, 5, 7, 3, 9, 0, 1],
  [2, 7, 9, 3, 8, 0, 6, 4, 1, 5], [7, 0, 4, 6, 9, 1, 3, 2, 5, 8],
];

// An AADHAAR match is "dddd dddd dddd" (or dashes): the Verhoeff check read in place, right to left.
const AADHAAR_DIGITS = [13, 12, 11, 10, 8, 7, 6, 5, 3, 2, 1, 0];
function verhoeffValid(digits) {
  let c = 0;
  for (let i = 0; i < digits.length; i += 1) {
    c = VERHOEFF_D[c][VERHOEFF_P[i % 8][digits.charCodeAt(digits.length - 1 - i) - 48]];
  }
  return c === 0;
}

const utf8Decoder = new TextDecoder();

/** The masked form of a base64 JSON segment, or null when it is not base64 JSON or holds nothing to mask. */
function maskBase64Json(segment, masks) {
  let json;
  try {
    const binary = atob(segment.replace(/-/g, '+').replace(/_/g, '/'));
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
    const decoded = utf8Decoder.decode(bytes).trimEnd();
    if (!decoded.endsWith('}')) return null; // not a whole JSON object: no parse, no exception
    json = JSON.parse(decoded);
  } catch {
    return null;
  }
  const inner = maskJson(json);
  if (inner.masked.length === 0) return null;
  masks.add('base64-json');
  for (const reason of inner.reasons) masks.reasons.add(reason);
  return MASK;
}

function aadhaarChecks(match) {
  let c = 0;
  for (let i = 0; i < 12; i += 1) c = VERHOEFF_D[c][VERHOEFF_P[i % 8][match.charCodeAt(AADHAAR_DIGITS[i]) - 48]];
  return c === 0;
}

// UPI handles have no dot, so "name@handle" is told apart from an email. Only known payment
// handles count, so "lodash@latest" or "user@localhost" stay.
const UPI_HANDLE =
  /^(?:ok[a-z]+|[a-z]*bank|[a-z]*axis|[a-z]*hdfc|[a-z]*sbi|[a-z]*icici|ybl|ibl|axl|upi|apl|yapl|paytm|pt[a-z]{2,6}|kotak|kmbl|idfc|idfcfirst|pnb|boi|cnrb|ubi|indus|rbl|federal|fbl|aubank|dbs|hsbc|sc|citi|citigold|kbl|kvb|cub|dlb|equitas|jupiteraxis|fam|freecharge|ikwik|airtel|mairtel|jio|slc|abfspay|axisb|ezeepay|postbank|ippb|timecosmos|tapicici|naviaxis|barodampay|mahb|unionbank|unionbankofindia|yesbankltd|yesg|ibkl|kaypay|superyes|goaxb|pingpay|dhani|niyoicici|omni|zoicici)$/i;

// File names such as logo@2x.png look like emails.
const FILE_EXTENSIONS = new Set([
  'png', 'jpg', 'jpeg', 'gif', 'svg', 'webp', 'avif', 'ico', 'bmp', 'js', 'mjs', 'cjs', 'css', 'map',
  'json', 'woff', 'woff2', 'ttf', 'otf', 'html', 'htm', 'txt', 'pdf', 'mp4', 'webm', 'mp3', 'wasm',
]);

// ---------------------------------------------------------------------------------------------
// Value patterns. Look-behinds keep each scan linear; bounded repeats keep backtracking short.

// "Authorization: Basic dXNl…" or "Proxy-Authorization": "Token abc" in free text: the credential
// after the scheme is masked and the scheme stays readable. Digest runs to the closing quote or
// the end of the line; other schemes are one token. (A header object is masked whole by name.)
const AUTH_PAIR =
  /(?<![\w-])((?:proxy[-_]?)?authorization["']?[ \t]*[:=][ \t]*["']?)(?:(digest)[ \t]+[^\n\r]{1,4096}|(?:(bearer|basic|token|apikey)[ \t]+)?[^\s"'&,;}\]]{1,4096})/gi;

function maskAuthPairs(text, masks) {
  return text.replace(AUTH_PAIR, (match, name, digest, scheme) => {
    const label = digest ?? scheme;
    if (match.startsWith(MASK, name.length + (label ? label.length + 1 : 0))) return match;
    masks.add('authorization', 'secret');
    return `${name}${label ? `${label} ` : ''}${MASK}`;
  });
}

const BEARER = /\b[Bb][Ee][Aa][Rr][Ee][Rr]\s+[\w.~+/=-]{1,4096}/g;
const JWT = /(?<![\w-])eyJ[\w-]{1,4096}\.[\w-]{1,8192}\.[\w-]{1,4096}/g;
// Accented, non-Latin and IDN addresses too (P2-5): letters, marks and digits of any script.
const EMAIL =
  /(?<![\p{L}\p{M}\p{N}_.%+-])[\p{L}\p{M}\p{N}_.%+-]{1,64}(?:@|%40|%2540)[\p{L}\p{M}\p{N}][\p{L}\p{M}\p{N}-]{0,62}(?:\.[\p{L}\p{M}\p{N}-]{1,63}){0,8}\.([\p{L}\p{M}]{2,24})(?![\p{L}\p{M}\p{N}_-])/gu;
const UPI = /(?<![\w.%+-])[\w.-]{2,64}(?:@|%40|%2540)([A-Za-z][A-Za-z0-9]{1,30})(?![\w@%-]|\.\w)/g;
const IBAN = /(?<![A-Za-z0-9])[A-Z]{2}\d{2}(?: ?[A-Z0-9]){11,32}(?![A-Za-z0-9])/g;
// Not part of a longer number or an amount: no digit or "." before, no "\w" or ".<digit>" after.
const CARD = /(?<![\w.])[2-68](?:[ -]?\d){12,18}(?!\w|\.\d)/g;
const AADHAAR = /(?<![\w-])[2-9]\d{3}[ -]\d{4}[ -]\d{4}(?![\w-])/g;
// Aadhaar without separators: 12 digits, first 2–9, masked only when the Verhoeff check passes (P2-11).
const AADHAAR_PLAIN = /(?<![\w.-])[2-9]\d{11}(?![\w.-])/g;
// An Indian mobile written without groups only with its +91, 91 or 0 prefix (P2-11). A bare
// 10-digit number is not masked: it cannot be told from an id.
const MOBILE_IN = /(?<![\w.+-])(?:\+91|91|0)[ -]?[6-9]\d{9}(?![\w.-])/g;
// Base64 of a JSON object always starts "eyJ" (`{"`). One segment (no dots, so not a JWT) of
// 16+ characters is decoded; if it is JSON with data to mask, the whole segment is masked (P2-4).
const BASE64_JSON = /(?<![\w+/=-])eyJ[A-Za-z0-9+/_-]{16,}={0,2}(?![\w+/=.-])/g;
const PAN = /(?<![A-Za-z0-9])[A-Z]{3}[PCHABGJLFT][A-Z]\d{4}[A-Z](?![A-Za-z0-9])/g;
// International: "+" then 8–15 digits with optional spaces, dots, dashes or brackets.
const PHONE_INTL = /(?<![\w+])\+\d(?:[ ().-]{0,2}\d){7,14}(?!\d)/g;
// Local: groups of digits joined by single spaces or dashes, or with a bracketed area code.
const PHONE_LOCAL = /(?<![\w.,:/+-])(?:\(\d{2,5}\)[ -]?|\d{2,5}[ -])\d{2,5}(?:[ -]\d{2,5}){0,2}(?![\w.,:/-])/g;

function isLocalPhone(match) {
  // Digit-group lengths, read in one pass (no arrays of strings).
  const groups = [];
  let run = 0;
  let digits = 0;
  let bracketOrDash = false;
  for (let i = 0; i < match.length; i += 1) {
    const c = match.charCodeAt(i);
    if (c >= 48 && c <= 57) { run += 1; continue; }
    if (c === 40 || c === 45) bracketOrDash = true; // "(" or "-"
    if (run) { groups.push(run); digits += run; run = 0; }
  }
  if (run) { groups.push(run); digits += run; }
  if (digits < 8 || digits > 12) return false;
  if (groups[groups.length - 1] < 3) return false; // dates and times end in 2-digit groups
  if (groups.length < 3 && digits < 10) return false; // "2023-2024", "1200-1300", ZIP+4
  // "12 345 678": thousands separators, not a phone number.
  if (!bracketOrDash) {
    let thousands = true;
    for (let i = 1; i < groups.length; i += 1) if (groups[i] !== 3) { thousands = false; break; }
    if (thousands) return false;
  }
  return true;
}

function trimIban(match) {
  // The pattern may have taken a following capitalised word ("… 7654 32 OK"): drop trailing groups.
  let candidate = match;
  while (!isIban(candidate)) {
    const cut = candidate.lastIndexOf(' ');
    if (cut < 0) return null;
    candidate = candidate.slice(0, cut);
  }
  return candidate;
}

// Collects what was masked. A place is listed once even when it was masked many times
// (a log with 10,000 phone numbers gives one `phone`), so `_masked` stays small.
class Masks {
  constructor() {
    this.masked = [];
    this.places = new Set();
    this.reasons = new Set();
    this.count = 0;
  }

  add(place, reason) {
    this.count += 1;
    if (reason) this.reasons.add(reason);
    if (this.places.has(place)) return;
    this.places.add(place);
    this.masked.push(place);
  }

  merge(result) {
    for (const name of result.masked) this.add(name);
    for (const reason of result.reasons) this.reasons.add(reason);
  }

  result(value) {
    return { value, masked: this.masked, reasons: [...this.reasons] };
  }
}

/** The reason a whole value is a secret on its own (a JWT, a Bearer value or a card number), or null. */
function secretReason(value) {
  if (typeof value === 'number') return Number.isInteger(value) && isCardNumber(String(value)) ? 'card' : null;
  if (typeof value !== 'string') return null;
  const v = value.trim();
  if (/^eyJ[\w-]+\.[\w-]+\.[\w-]+$/.test(v) || /^Bearer\s/i.test(v)) return 'secret';
  return /^[\d -]+$/.test(v) && isCardNumber(v) ? 'card' : null;
}

/** True for a whole value that is a secret on its own: a JWT, a Bearer value or a card number. */
export function looksSecret(value) {
  return secretReason(value) !== null;
}

// `accept(match, firstGroup)` returns the replacement, or null to keep the match.
function replaceAll(text, pattern, masks, label, reason, accept) {
  return text.replace(pattern, (match, group) => {
    const kept = accept ? accept(match, group) : MASK;
    if (kept === null) return match;
    masks.add(label, reason);
    return kept;
  });
}

// Runs the value patterns; `masks` collects what was masked. Each pass is skipped when the text
// cannot contain what it looks for.
function maskValuesInto(input, masks) {
  let text = String(input);
  if (/authorization/i.test(text)) text = maskAuthPairs(text, masks);
  const hasDigit = /\d/.test(text);
  const hasAt = text.includes('@') || text.includes('%40') || text.includes('%2540');
  if (/[Bb]earer\s[^•]/.test(text)) {
    text = replaceAll(text, BEARER, masks, 'bearer', 'secret', () => `Bearer ${MASK}`);
  }
  if (text.includes('eyJ')) {
    text = replaceAll(text, JWT, masks, 'jwt', 'secret');
    if (text.includes('eyJ')) text = text.replace(BASE64_JSON, (match) => maskBase64Json(match, masks) ?? match);
  }
  if (hasAt) {
    text = replaceAll(text, EMAIL, masks, 'email', 'email', (_m, tld) => (FILE_EXTENSIONS.has(tld.toLowerCase()) ? null : MASK));
    text = replaceAll(text, UPI, masks, 'upi', 'upi', (_m, handle) => (UPI_HANDLE.test(handle) ? MASK : null));
  }
  if (!hasDigit) return text;
  text = replaceAll(text, IBAN, masks, 'iban', 'iban', (match) => {
    const iban = trimIban(match);
    return iban === null ? null : MASK + match.slice(iban.length);
  });
  text = replaceAll(text, CARD, masks, 'card-number', 'card', (match) => (isCardNumber(match) ? MASK : null));
  text = replaceAll(text, AADHAAR, masks, 'aadhaar', 'aadhaar', (match) => (match[4] === match[9] && aadhaarChecks(match) ? MASK : null));
  text = replaceAll(text, AADHAAR_PLAIN, masks, 'aadhaar', 'aadhaar', (match) => (verhoeffValid(match) ? MASK : null));
  text = replaceAll(text, MOBILE_IN, masks, 'phone', 'phone');
  text = replaceAll(text, PAN, masks, 'pan', 'pan');
  if (text.includes('+')) text = replaceAll(text, PHONE_INTL, masks, 'phone', 'phone');
  text = replaceAll(text, PHONE_LOCAL, masks, 'phone', 'phone', (match) => (isLocalPhone(match) ? MASK : null));
  return text;
}

/** Masks data that is recognisable on its own (emails, cards, IBANs, UPI IDs, phones, PAN, Aadhaar, JWTs). */
export function maskValues(text) {
  const masks = new Masks();
  return masks.result(maskValuesInto(text, masks));
}

// name=value, name: value, "name": "value", name='value' inside free text such as console messages,
// and \"name\":\"value\" from JSON logged as a string inside JSON (F11-5).
// A quoted value is masked whole, an unquoted one up to the next space or delimiter.
const TEXT_PAIR =
  /(?<![\w.-])([A-Za-z_][\w.-]{0,63})(\\?["']?[ \t]*[:=][ \t]*)(\\"[^"\n]{0,1000}?\\"|"[^"\n]{0,1000}"|'[^'\n]{0,1000}'|[^\s"'&,;}\]]+)/g;
// An OAuth authorization code travels as `code` next to `state`, or in a token request.
const OAUTH_HINT = /[?&#]state=|authorization_code/;

function textQuote(pairValue) {
  if (pairValue.startsWith('\\"')) return '\\"';
  return pairValue[0] === '"' || pairValue[0] === "'" ? pairValue[0] : '';
}
// An unquoted address or postcode runs to the end of the line ("address: 221B Baker Street, London",
// "postcode: SW1A 1AA").
const ADDRESS_PAIR =
  /(?<![\w.-])((?:[A-Za-z_][\w.-]{0,40}?)?(?:addr|street|post|zip|pin)[\w.-]{0,40})([ \t]*[:=][ \t]*)([^\s"'{[][^\n\r;&"'<>{}[\]]{0,300})/gi;

/** Masks secrets and personal data inside free text (console messages, HTML, plain-text bodies). */
export function maskText(text) {
  const masks = new Masks();
  // Bearer values go first: as a name-value pair, "Authorization: Bearer abc" would only mask "Bearer".
  let value = maskValuesInto(text, masks);
  if (!/[:=]/.test(value)) return masks.result(value);
  if (/addr|street|post|zip|pin/i.test(value)) {
    value = value.replace(ADDRESS_PAIR, (match, name, separator, rest) => {
      const reason = sensitiveCategory(name);
      if ((reason !== 'address' && reason !== 'postcode') || rest.startsWith(MASK)) return match;
      masks.add(name, reason);
      const trailing = /\s*$/.exec(rest)[0];
      return `${name}${separator}${MASK}${trailing}`;
    });
  }
  if (value.includes('<')) value = maskMarkup(value, masks);
  const oauth = value.includes('code=') && OAUTH_HINT.test(value);
  return masks.result(maskPairs(value, masks, oauth, true));
}

// XML/SOAP and HTML (P2-9): `<password>x</password>` (any namespace prefix) and form fields such as
// `<input name="password" value="x">` or `<input value="x" id="csrf_token">`.
const XML_ELEMENT = /<((?:[A-Za-z_][\w.-]{0,30}:)?([A-Za-z_][\w.-]{0,63}))((?:\s[^<>]{0,1000})?)>([^<]{1,4096})<\/\1>/g;
const HTML_FIELD = /<(?:input|textarea|select|option|meta|param|button)\b[^<>]{1,2000}>/gi;
const ATTR = /(?<![\w-])(name|id|value|content)\s*=\s*("[^"]{0,2000}"|'[^']{0,2000}'|[^\s>"']{1,2000})/gi;

function maskMarkup(text, masks) {
  let value = text.replace(XML_ELEMENT, (match, tag, local, attrs, content) => {
    const reason = sensitiveCategory(local);
    if (!reason || content.startsWith(MASK) || !masksNamedValue(reason, content)) return match;
    masks.add(local, reason);
    return `<${tag}${attrs}>${MASK}</${tag}>`;
  });
  if (/<(?:input|textarea|select|option|meta|param|button)\b/i.test(value)) {
    value = value.replace(HTML_FIELD, (tag) => {
      let name = null;
      for (const m of tag.matchAll(ATTR)) {
        const attr = m[1].toLowerCase();
        if (attr === 'name' || attr === 'id') name ??= m[2].replace(/^["']|["']$/g, '');
      }
      const reason = name === null ? null : fieldCategory(name);
      if (!reason) return tag;
      let changed = false;
      const out = tag.replace(ATTR, (attrMatch, attr, raw) => {
        const lower = attr.toLowerCase();
        if (lower !== 'value' && lower !== 'content') return attrMatch;
        const quote = raw[0] === '"' || raw[0] === "'" ? raw[0] : '';
        const inner = quote ? raw.slice(1, -1) : raw;
        if (inner.startsWith(MASK) || !masksNamedValue(reason, inner)) return attrMatch;
        changed = true;
        return `${attr}=${quote}${MASK}${quote}`;
      });
      if (changed) masks.add(name, reason);
      return out;
    });
  }
  return value;
}

// The name=value pass of maskText. A value that is itself a pair ("set: JSESSIONID=abc",
// "note: password=x") is searched once more, so the outer name does not hide the inner one.
function maskPairs(text, masks, oauth, nested) {
  return text.replace(TEXT_PAIR, (match, name, separator, pairValue, offset, whole) => {
    const before = whole[offset - 1];
    const isOauthCode = oauth && name.toLowerCase() === 'code' && (before === '?' || before === '&' || before === '#');
    const reason = sensitiveCategory(name) ?? (isOauthCode ? 'secret' : null);
    const quote = textQuote(pairValue);
    const inner = quote ? pairValue.slice(quote.length, pairValue.length - quote.length) : pairValue;
    if (!reason) {
      const url = maskUrlInPair(match, name, separator, quote, inner, oauth, masks);
      if (url !== match || !nested || inner.startsWith('//') || inner.includes('://') || !/[:=]/.test(inner)) return url;
      const innerMasked = maskPairs(inner, masks, oauth, false);
      return innerMasked === inner ? match : `${name}${separator}${quote}${innerMasked}${quote}`;
    }
    if (inner.startsWith(MASK) || inner.endsWith(MASK) || !masksNamedValue(reason, inner)) return match;
    // "Authorization: Basic •••": the scheme before an already-masked credential stays.
    const after = offset + match.length;
    if (whole.charCodeAt(after) === 32 && whole.startsWith(MASK, after + 1)) return match;
    masks.add(name, reason);
    return `${name}${separator}${quote}${MASK}${quote}`;
  });
}

// A web address inside a pair value ("Referer: https://a.test/r?token=x", "url=/cb#id_token=x"): its
// query and fragment fields are masked by name too, including the first one after `?` or `#`
// (F11-3, F11-4). The value patterns have already run over the whole text, so only names are left.
function maskUrlInPair(match, name, separator, quote, inner, oauth, masks) {
  const queryAt = inner.indexOf('?');
  const hashAt = inner.indexOf('#');
  if (queryAt < 0 && hashAt < 0) return match;
  if (!inner.includes('=', Math.min(queryAt < 0 ? hashAt : queryAt, hashAt < 0 ? queryAt : hashAt))) return match;
  const end = hashAt < 0 ? inner.length : hashAt;
  const path = queryAt >= 0 && queryAt < end ? inner.slice(0, queryAt) : inner.slice(0, end);
  const callback = oauth || OAUTH_PATH.test(path);
  const before = masks.count;
  let out = path;
  if (queryAt >= 0 && queryAt < end) out += `?${maskFieldsByName(inner.slice(queryAt + 1, end), callback, masks)}`;
  if (hashAt >= 0) {
    let fields = inner.slice(hashAt + 1);
    let prefix = '#';
    if (fields.startsWith('/') || fields.startsWith('!')) {
      const routeQuery = fields.indexOf('?');
      prefix += routeQuery < 0 ? fields : fields.slice(0, routeQuery + 1);
      fields = routeQuery < 0 ? '' : fields.slice(routeQuery + 1);
    }
    out += prefix + maskFieldsByName(fields, callback, masks);
  }
  if (masks.count === before) return match;
  return `${name}${separator}${quote}${out}${quote}`;
}

// `a=1&token=x`: fields whose name is sensitive (or `code` in an OAuth callback) are masked.
function maskFieldsByName(fields, oauth, masks) {
  if (!fields.includes('=')) return fields;
  const pairs = fields.split('&');
  const oauthCode = oauth || (fields.includes('code=') && pairs.some((pair) => /^state=/i.test(pair)));
  let changed = false;
  for (let i = 0; i < pairs.length; i += 1) {
    const pair = pairs[i];
    const eq = pair.indexOf('=');
    if (eq <= 0 || pair.startsWith(MASK, eq + 1)) continue;
    const rawName = pair.slice(0, eq);
    const name = rawName.includes('%') || rawName.includes('+') ? safeDecode(rawName) : rawName;
    const reason = fieldCategory(name) ?? (oauthCode && (name === 'code' || name === 'CODE' || name === 'Code') ? 'secret' : null);
    if (!reason || !masksNamedValue(reason, reason === 'phone' ? safeDecode(pair.slice(eq + 1)) : pair.slice(eq + 1))) continue;
    masks.add(name, reason);
    pairs[i] = `${pair.slice(0, eq)}=${MASK}`;
    changed = true;
  }
  return changed ? pairs.join('&') : fields;
}

function safeDecode(component) {
  try {
    return decodeURIComponent(component.replace(/\+/g, ' '));
  } catch {
    return component;
  }
}

/**
 * Masks an application/x-www-form-urlencoded string (also used for URL query strings and
 * fragments). `code` is masked as an OAuth authorization code when `oauth` is set (a callback URL)
 * or the same string has `state` or `grant_type=authorization_code` (F11-23).
 */
export function maskFormEncoded(text, { oauth = false } = {}) {
  const masks = new Masks();
  const pairs = text.split('&');
  const oauthCode =
    oauth ||
    (text.includes('code=') && pairs.some((pair) => /^state=/i.test(pair) || /^grant_type=authorization_code$/i.test(pair)));
  const value = pairs
    .map((pair) => {
      const eq = pair.indexOf('=');
      if (eq < 0) return pair;
      const name = safeDecode(pair.slice(0, eq));
      const fieldValue = safeDecode(pair.slice(eq + 1));
      // A field name that is itself personal data (`?jane%40example.com=1`) is masked too (P2-3).
      const nameHit = maskedKey(name, masks);
      if (nameHit) {
        const hitReason = fieldCategory(name);
        const valueMasked =
          (hitReason && masksNamedValue(hitReason, fieldValue)) || secretReason(fieldValue) || maskText(fieldValue).masked.length > 0;
        masks.add(MASK, hitReason);
        return `${MASK}=${valueMasked ? MASK : pair.slice(eq + 1)}`;
      }
      const reason = fieldCategory(name) ?? (oauthCode && name.toLowerCase() === 'code' ? 'secret' : null);
      if (reason && masksNamedValue(reason, fieldValue)) {
        masks.add(name, reason);
        return `${pair.slice(0, eq)}=${MASK}`;
      }
      const whole = secretReason(fieldValue);
      if (whole) {
        masks.add(name, whole);
        return `${pair.slice(0, eq)}=${MASK}`;
      }
      const inner = maskText(fieldValue);
      if (inner.masked.length === 0) return pair;
      masks.merge({ masked: [name], reasons: inner.reasons });
      return `${pair.slice(0, eq)}=${MASK}`;
    })
    .join('&');
  return masks.result(value);
}

// Path segments are percent-encoded ("/users/%2B44%2020%207946%200958"), so each one is decoded
// before the value patterns run, and a segment holding personal data is replaced whole.
function maskPath(path, masks) {
  if (!/\d|@|%40|%2540/.test(path)) return path;
  return path
    .split('/')
    .map((segment) => {
      let decoded = segment;
      try {
        decoded = decodeURIComponent(segment);
      } catch {
        // keep the raw segment
      }
      const before = masks.count;
      const masked = maskValuesInto(decoded, masks);
      if (masks.count === before) return segment;
      return masked === MASK ? MASK : encodeURI(masked).replace(/%E2%80%A2/g, '•');
    })
    .join('/');
}

// The fragment: the value patterns run over all of it, then `#id_token=…&access_token=…` (OAuth
// implicit flow) and `#/route?x=1` (single-page app routes) are masked field by field by name.
function maskHash(hash, masks, oauth) {
  const masked = maskValuesInto(hash, masks);
  if (!masked.includes('=')) return masked;
  let fields = masked.slice(1);
  let prefix = '#';
  if (fields.startsWith('/') || fields.startsWith('!')) {
    const queryAt = fields.indexOf('?');
    if (queryAt < 0) return masked;
    prefix += fields.slice(0, queryAt + 1);
    fields = fields.slice(queryAt + 1);
  }
  return prefix + maskFieldsByName(fields, oauth, masks);
}

// OAuth redirect URIs: `code` there is an authorization code.
const OAUTH_PATH = /callback|oauth/i;

/**
 * Masks a URL: the query and the fragment field by field, and data such as emails or phones in the
 * path. `oauth` says the URL is an OAuth callback, so `code` is masked.
 */
export function maskUrl(input, { oauth = false } = {}) {
  const masks = new Masks();
  let url = input;
  // "https://user:pass@host/": the user info is masked, the host stays readable for the tester.
  // The scheme and host are never run through the value patterns.
  let origin = '';
  const authority = /^[A-Za-z][\w+.-]*:\/\/[^/?#]*/.exec(url);
  if (authority) {
    origin = authority[0];
    const schemeEnd = origin.indexOf('//') + 2;
    const at = origin.lastIndexOf('@');
    if (at >= schemeEnd) {
      masks.add('userinfo', 'secret');
      origin = `${origin.slice(0, schemeEnd)}${MASK}${origin.slice(at)}`;
    }
    url = url.slice(authority[0].length);
  }
  const hashAt = url.indexOf('#');
  const beforeHash = hashAt < 0 ? url : url.slice(0, hashAt);
  const queryAt = beforeHash.indexOf('?');
  const rawPath = queryAt < 0 ? beforeHash : beforeHash.slice(0, queryAt);
  const callback = oauth || OAUTH_PATH.test(rawPath);
  const path = origin + maskPath(rawPath, masks);
  const hash = hashAt < 0 ? '' : maskHash(url.slice(hashAt), masks, callback);
  if (queryAt < 0) return masks.result(path + hash);
  const query = maskFormEncoded(beforeHash.slice(queryAt + 1), { oauth: callback });
  masks.merge(query);
  return masks.result(`${path}?${query.value}${hash}`);
}

/** Masks a header object (name → value) as Chrome DevTools Protocol reports it. */
export function maskHeaders(headers = {}) {
  const masks = new Masks();
  const value = {};
  for (const [name, headerValue] of Object.entries(headers)) {
    const reason = fieldCategory(name);
    if (reason && masksNamedValue(reason, headerValue)) {
      value[name] = MASK;
      masks.add(name, reason);
      continue;
    }
    const inner = maskText(headerValue);
    value[name] = inner.value;
    if (inner.masked.length > 0) masks.merge({ masked: [name], reasons: inner.reasons });
  }
  return masks.result(value);
}

// Strings that cannot hold anything maskText looks for are skipped without running a pattern.
const MAYBE_SENSITIVE_TEXT = /[\d@:=]|eyJ|[Bb]earer\s/;

// Name/value lists (P2-1): `{"name": "password", "value": "x"}` (form builders, HAR headers) and
// `["password", "x"]` pairs. The name field is read from these keys, the value from those.
const PAIR_NAME_KEYS = ['name', 'key', 'field', 'fieldName', 'field_name', 'label'];
const PAIR_VALUE_KEYS = new Set(['value', 'val', 'values']);

function pairListReason(node) {
  if (!('value' in node || 'val' in node || 'values' in node)) return null;
  for (const k of PAIR_NAME_KEYS) {
    const name = node[k];
    if (typeof name === 'string' && name.length <= 64) {
      const reason = sensitiveCategory(name);
      if (reason) return reason;
    }
  }
  return null;
}

// A token request in JSON (P2-6): `code` next to `grant_type: authorization_code`, `code_verifier`
// or `redirect_uri` is an OAuth authorization code.
function isOauthObject(node) {
  return node.grant_type === 'authorization_code' || 'code_verifier' in node || 'redirect_uri' in node;
}

// A JSON key that is itself personal data (P2-3), `{"jane@example.com": {…}}`, is replaced by
// `•••` (`•••#2` for the next one in the same object), and paths are built from the masked key,
// so `_masked` never carries the data. Results are cached: keys repeat across array items.
const keyCache = new Map();
function maskedKey(key, masks) {
  if (!/[@\d]/.test(key) || key.length < 6) return null;
  let hit = keyCache.get(key);
  if (hit === undefined) {
    const local = new Masks();
    const value = maskValuesInto(key, local);
    hit = local.count > 0 ? { value, reasons: [...local.reasons] } : null;
    if (keyCache.size > 5000) keyCache.clear();
    keyCache.set(key, hit);
  }
  if (hit) for (const reason of hit.reasons) masks.reasons.add(reason);
  return hit;
}

function maskJsonNode(node, path, masks) {
  if (Array.isArray(node)) {
    if (node.length === 2 && typeof node[0] === 'string' && node[0].length <= 64 && node[1] !== null && typeof node[1] !== 'object') {
      const reason = sensitiveCategory(node[0]);
      if (reason && masksNamedValue(reason, node[1])) {
        masks.add(`${path}[1]`, reason);
        return [node[0], MASK];
      }
    }
    return node.map((item, i) => maskJsonNode(item, `${path}[${i}]`, masks));
  }
  if (node !== null && typeof node === 'object') {
    if (isRawNumber(node)) return maskRawNumber(node, path, masks);
    const out = {};
    const listReason = pairListReason(node);
    const oauth = 'code' in node && isOauthObject(node);
    let renamed = 0;
    for (const [key, child] of Object.entries(node)) {
      let outKey = key;
      const keyHit = maskedKey(key, masks);
      if (keyHit) {
        renamed += 1;
        outKey = renamed === 1 ? MASK : `${MASK}#${renamed}`;
        masks.add(`${path}.${outKey}`);
      }
      const childPath = `${path}.${outKey}`;
      const reason =
        sensitiveCategory(key) ??
        (listReason && PAIR_VALUE_KEYS.has(key) ? listReason : null) ??
        (oauth && key === 'code' ? 'secret' : null);
      if (reason && masksNamedValue(reason, isRawNumber(child) ? child.rawJSON : child)) {
        out[outKey] = MASK;
        masks.add(childPath, reason);
      } else {
        out[outKey] = maskJsonNode(child, childPath, masks);
      }
    }
    return out;
  }
  const whole = secretReason(node);
  if (whole) {
    masks.add(path, whole);
    return MASK;
  }
  if (typeof node !== 'string' || !MAYBE_SENSITIVE_TEXT.test(node)) return node;
  const inner = maskText(node);
  if (inner.masked.length === 0) return node;
  masks.merge({ masked: [path], reasons: inner.reasons });
  return inner.value;
}

// Numbers keep their exact text (P2-8): JSON bodies are parsed with a reviver that wraps numbers
// a JS number would change (`12345678901234567891`, `1.50`, `1e3`) in JSON.rawJSON, so
// JSON.stringify writes the original digits back.
const HAS_RAW_JSON = typeof JSON.rawJSON === 'function';
const isRawNumber = (node) => HAS_RAW_JSON && node !== null && typeof node === 'object' && JSON.isRawJSON(node);

function maskRawNumber(node, path, masks) {
  // Whole-number card numbers: the same check as for a plain number.
  if (/^\d{13,19}$/.test(node.rawJSON) && isCardNumber(node.rawJSON)) {
    masks.add(path, 'card');
    return MASK;
  }
  return node;
}

// A number whose text a JS number would not give back: 16+ digits, a trailing zero after the
// point, an exponent, or a leading "-0".
const NUMBER_TEXT_CHANGES = /\d{16}|\.\d*0(?![\d.])|\d[eE][+-]?\d|-0(?![.\d])/;

function exactNumbers(_key, value, context) {
  if (typeof value !== 'number' || !context || typeof context.source !== 'string') return value;
  return String(value) === context.source ? value : JSON.rawJSON(context.source);
}

/** Masks a parsed JSON value at any depth. Paths in `masked` look like `$.user.cards[0].cvv`. */
export function maskJson(value) {
  const masks = new Masks();
  return masks.result(maskJsonNode(value, '$', masks));
}

// Multipart bodies keep only part names, file names and sizes (PRD section F).
function summariseMultipart(body, contentType) {
  const boundary = /boundary="?([^";]+)"?/i.exec(contentType)?.[1];
  if (!boundary) return { value: MASK, masked: ['multipart'], reasons: ['multipart'] };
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
  // File names can hold personal data too ("passport-jane@example.com.pdf").
  const summary = maskValues(lines.join('\n'));
  return { value: summary.value, masked: ['multipart'], reasons: ['multipart', ...summary.reasons] };
}

/** Masks a request or response body according to its content type. */
export function maskBody(body, contentType = '') {
  if (body === null || body === undefined || body === '') return { value: body ?? null, masked: [], reasons: [] };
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
    let result = maskJson(parsed);
    // Only a masked body is re-serialised: parse it again keeping each number's exact text (P2-8).
    // Unmasked bodies are sent as they came and never pay for the reviver.
    if (result.masked.length > 0 && HAS_RAW_JSON && NUMBER_TEXT_CHANGES.test(body)) {
      result = maskJson(JSON.parse(body, exactNumbers));
    }
    // Re-serialising would change the formatting, so the original text is kept when nothing was masked.
    return {
      value: result.masked.length > 0 ? JSON.stringify(result.value) : body,
      masked: result.masked,
      reasons: result.reasons,
    };
  }
  return maskText(body);
}

function headerValue(headers, name) {
  const wanted = name.toLowerCase();
  for (const [key, value] of Object.entries(headers ?? {})) if (key.toLowerCase() === wanted) return value;
  return '';
}

/**
 * Masks every part of a recorded call that can carry a secret or personal data. Each entry of
 * `_masked` is `<where>:<name or JSON path>`, for example `request.body:$.user.password`;
 * `_maskedReasons` lists what kinds of data were masked, sorted, for example ["card", "email"].
 */
export function maskCall(call) {
  const flags = [];
  const reasons = new Set();
  const note = (where, result) => {
    for (const name of result.masked) flags.push(`${where}:${name}`);
    for (const reason of result.reasons) reasons.add(reason);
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
    _maskedReasons: [...reasons].sort(),
  };
}

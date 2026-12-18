// Wire protocol between the extension and the native host (extension/PROTOCOL.md, v1).

export const PROTOCOL_VERSION = 1;
export const MAX_MESSAGE_BYTES = 1024 * 1024;
export const MAX_BODY_BYTES = 1024 * 1024;
export const MAX_BATCH_ITEMS = 50;
// Room for the envelope fields and the batch wrapper around the items.
const ENVELOPE_RESERVE_BYTES = 1024;
export const BATCH_BUDGET_BYTES = MAX_MESSAGE_BYTES - ENVELOPE_RESERVE_BYTES;

/**
 * Host messages that are not signed: "welcome" carries the session secret, and "unavailable"
 * is sent by the host itself when it cannot reach the desktop app, so it has no secret.
 */
export const UNSIGNED_FROM_HOST = new Set(['welcome', 'unavailable']);

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export function utf8Length(text) {
  return encoder.encode(text).length;
}

/** Cuts text to at most maxBytes of UTF-8 without splitting a character. */
export function cutUtf8(text, maxBytes) {
  const bytes = encoder.encode(text);
  if (bytes.length <= maxBytes) return { text, cut: false };
  let end = maxBytes;
  while (end > 0 && (bytes[end] & 0xc0) === 0x80) end -= 1;
  return { text: decoder.decode(bytes.subarray(0, end)), cut: true };
}

/** Bytes an item adds to an envelope, where the payload travels as an escaped JSON string. */
export function wireSize(item) {
  return utf8Length(JSON.stringify(JSON.stringify(item))) - 2;
}

function toBase64(bytes) {
  let binary = '';
  for (const b of new Uint8Array(bytes)) binary += String.fromCharCode(b);
  return btoa(binary);
}

function fromBase64(text) {
  return Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
}

/** Imports the base64 session secret sent with "welcome" as an HMAC-SHA256 key. */
export async function importSecret(secretBase64) {
  const raw = fromBase64(secretBase64);
  if (raw.length < 32) throw new Error('session secret must be at least 32 bytes');
  return crypto.subtle.importKey('raw', raw, { name: 'HMAC', hash: 'SHA-256' }, false, ['sign', 'verify']);
}

export function signingInput({ v, type, seq, ts, payload }) {
  return `${v}\n${type}\n${seq}\n${ts}\n${payload}`;
}

/** Builds an envelope; `key` is null only for the first "hello", sent before the secret arrives. */
export async function seal({ type, seq, payload, key, ts = Date.now() }) {
  const envelope = { v: PROTOCOL_VERSION, type, seq, ts, payload: JSON.stringify(payload) };
  if (key) {
    const mac = await crypto.subtle.sign('HMAC', key, encoder.encode(signingInput(envelope)));
    envelope.mac = toBase64(mac);
  }
  return envelope;
}

function isEnvelope(message) {
  return (
    message !== null &&
    typeof message === 'object' &&
    message.v === PROTOCOL_VERSION &&
    typeof message.type === 'string' &&
    Number.isSafeInteger(message.seq) &&
    Number.isFinite(message.ts) &&
    typeof message.payload === 'string'
  );
}

/**
 * Checks an incoming envelope and returns `{ type, seq, payload }`, or a `{ rejected }`
 * reason. A signed message must carry a valid HMAC and a sequence number above `lastSeq`.
 */
export async function open(message, { key, lastSeq }) {
  if (!isEnvelope(message)) return { rejected: 'malformed envelope' };
  const signed = !UNSIGNED_FROM_HOST.has(message.type);
  if (signed) {
    if (!key) return { rejected: 'no session secret yet' };
    if (typeof message.mac !== 'string') return { rejected: 'missing mac' };
    let mac;
    try {
      mac = fromBase64(message.mac);
    } catch {
      return { rejected: 'bad mac' };
    }
    const valid = await crypto.subtle.verify('HMAC', key, mac, encoder.encode(signingInput(message)));
    if (!valid) return { rejected: 'bad mac' };
    if (message.seq <= lastSeq) return { rejected: 'replayed sequence number' };
  }
  try {
    return { type: message.type, seq: message.seq, signed, payload: JSON.parse(message.payload) };
  } catch {
    return { rejected: 'payload is not JSON' };
  }
}

/**
 * Groups items into batches of at most `maxItems` whose wire size stays within `budget`.
 * A batch is sent when full, when the next item would not fit, or `delayMs` after its first item.
 */
export class Batcher {
  #items = [];
  #bytes = 0;
  #timer = null;

  constructor({ send, maxItems = MAX_BATCH_ITEMS, budget = BATCH_BUDGET_BYTES, delayMs = 500 }) {
    this.send = send;
    this.maxItems = maxItems;
    this.budget = budget;
    this.delayMs = delayMs;
  }

  add(item) {
    const size = wireSize(item) + 1;
    if (this.#items.length > 0 && this.#bytes + size > this.budget) this.flush();
    this.#items.push(item);
    this.#bytes += size;
    if (this.#items.length >= this.maxItems) this.flush();
    else this.#timer ??= setTimeout(() => this.flush(), this.delayMs);
  }

  flush() {
    clearTimeout(this.#timer);
    this.#timer = null;
    if (this.#items.length === 0) return Promise.resolve();
    const items = this.#items;
    this.#items = [];
    this.#bytes = 0;
    return this.send(items);
  }

  discard() {
    clearTimeout(this.#timer);
    this.#timer = null;
    this.#items = [];
    this.#bytes = 0;
  }
}

// Turns a call recorded from the DevTools Protocol into the masked, size-capped form sent to the host.
import { maskCall, maskText, maskUrl } from './mask.js';
import { BATCH_BUDGET_BYTES, MAX_BODY_BYTES, cutUtf8, utf8Length, wireSize } from './protocol.js';

export const MAX_CONSOLE_TEXT_BYTES = 16 * 1024;

function cutBody(part, maxBytes) {
  if (typeof part.body !== 'string') return part;
  const { text, cut } = cutUtf8(part.body, maxBytes);
  return { ...part, body: text, bodyTruncated: part.bodyTruncated || cut };
}

// Shrinks the response body first, then the request body, until one call fits in one message.
function fitToMessage(call) {
  let fitted = call;
  for (const side of ['response', 'request']) {
    const overflow = wireSize(fitted) - BATCH_BUDGET_BYTES;
    if (overflow <= 0) return fitted;
    const body = fitted[side].body;
    if (typeof body === 'string') {
      fitted = { ...fitted, [side]: cutBody(fitted[side], Math.max(0, utf8Length(body) - overflow)) };
    }
  }
  return wireSize(fitted) <= BATCH_BUDGET_BYTES ? fitted : null;
}

/**
 * Masks first, then cuts bodies at 1 MB (PRD: masking runs before truncating), then makes
 * sure the call fits in one message. Returns null when even an empty-bodied call is too large.
 */
export function toWireCall(recorded) {
  const masked = maskCall(recorded);
  return fitToMessage({
    ...masked,
    request: cutBody({ ...masked.request, bodyTruncated: false }, MAX_BODY_BYTES),
    response: cutBody({ ...masked.response, bodyTruncated: false }, MAX_BODY_BYTES),
  });
}

/**
 * `id` lets the app list entries for the tester to pick; `suggested` is true for errors and
 * exceptions (shown ticked) and false for warnings (F11-7). Nothing here decides what is attached.
 */
export function toWireConsoleEntry(entry, id = null) {
  const message = maskText(entry.text);
  const url = maskUrl(entry.url ?? '');
  const { text, cut } = cutUtf8(message.value, MAX_CONSOLE_TEXT_BYTES);
  return {
    ...entry,
    id,
    suggested: entry.level === 'error',
    text,
    textTruncated: cut,
    url: url.value,
    _masked: [...message.masked.map((name) => `text:${name}`), ...url.masked.map((name) => `url:${name}`)],
    _maskedReasons: [...new Set([...message.reasons, ...url.reasons])].sort(),
  };
}

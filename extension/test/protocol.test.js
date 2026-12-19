import assert from 'node:assert/strict';
import { createHmac, randomBytes } from 'node:crypto';
import { test } from 'node:test';
import { toWireCall, toWireConsoleEntry } from '../calls.js';
import { MASK } from '../mask.js';
import {
  BATCH_BUDGET_BYTES,
  Batcher,
  MAX_BODY_BYTES,
  MAX_MESSAGE_BYTES,
  cutUtf8,
  importSecret,
  open,
  seal,
  signingInput,
  utf8Length,
  wireSize,
} from '../protocol.js';

const secret = randomBytes(32).toString('base64');

test('cutUtf8 never splits a character', () => {
  assert.deepEqual(cutUtf8('abc', 5), { text: 'abc', cut: false });
  assert.deepEqual(cutUtf8('a€b', 2), { text: 'a', cut: true });
  assert.deepEqual(cutUtf8('a€b', 4), { text: 'a€', cut: true });
});

test('seal signs with HMAC-SHA256 over the documented input, matching a non-WebCrypto implementation', async () => {
  const key = await importSecret(secret);
  const envelope = await seal({ type: 'calls', seq: 3, ts: 1700000000000, payload: { runId: 'r', calls: [] }, key });
  assert.equal(envelope.v, 1);
  assert.equal(envelope.payload, '{"runId":"r","calls":[]}');
  assert.equal(signingInput(envelope), '1\ncalls\n3\n1700000000000\n{"runId":"r","calls":[]}');
  const expected = createHmac('sha256', Buffer.from(secret, 'base64')).update(signingInput(envelope)).digest('base64');
  assert.equal(envelope.mac, expected);
});

test('hello is sent unsigned before the secret exists', async () => {
  const envelope = await seal({ type: 'hello', seq: 1, payload: {}, key: null });
  assert.equal('mac' in envelope, false);
});

test('open accepts a valid signed message and rejects bad HMACs, replays and unsigned run messages (EC-S7.24)', async () => {
  const key = await importSecret(secret);
  const good = await seal({ type: 'runStarted', seq: 5, payload: { runId: 'r1' }, key });
  assert.deepEqual(await open(good, { key, lastSeq: 4 }), {
    type: 'runStarted',
    seq: 5,
    signed: true,
    payload: { runId: 'r1' },
  });
  assert.equal((await open(good, { key, lastSeq: 5 })).rejected, 'replayed sequence number');
  assert.equal((await open({ ...good, payload: '{"runId":"r2"}' }, { key, lastSeq: 0 })).rejected, 'bad mac');
  const otherKey = await importSecret(randomBytes(32).toString('base64'));
  assert.equal((await open(good, { key: otherKey, lastSeq: 0 })).rejected, 'bad mac');
  const unsigned = await seal({ type: 'runStarted', seq: 6, payload: { runId: 'r1' }, key: null });
  assert.equal((await open(unsigned, { key, lastSeq: 0 })).rejected, 'missing mac');
  assert.equal((await open(good, { key: null, lastSeq: 0 })).rejected, 'no session secret yet');
  assert.equal((await open({ ...good, v: 2 }, { key, lastSeq: 0 })).rejected, 'malformed envelope');
});

test('welcome is accepted unsigned', async () => {
  const welcome = await seal({ type: 'welcome', seq: 1, payload: { secret }, key: null });
  assert.equal((await open(welcome, { key: null, lastSeq: 0 })).payload.secret, secret);
});

test('importSecret refuses short secrets', async () => {
  await assert.rejects(importSecret(randomBytes(16).toString('base64')));
});

test('Batcher sends at most 50 items per batch', () => {
  const batches = [];
  const batcher = new Batcher({ send: (items) => batches.push(items) });
  for (let i = 0; i < 120; i += 1) batcher.add({ i });
  batcher.flush();
  assert.deepEqual(
    batches.map((b) => b.length),
    [50, 50, 20],
  );
});

test('Batcher keeps every batch within the message budget', () => {
  const batches = [];
  const batcher = new Batcher({ send: (items) => batches.push(items) });
  const big = 'x'.repeat(300 * 1024);
  for (let i = 0; i < 7; i += 1) batcher.add({ i, big });
  batcher.flush();
  assert.ok(batches.length >= 3);
  for (const batch of batches) assert.ok(wireSize(batch) <= BATCH_BUDGET_BYTES);
  assert.equal(batches.flat().length, 7);
});

test('Batcher sends a partial batch after its delay', async () => {
  const batches = [];
  const batcher = new Batcher({ send: (items) => batches.push(items), delayMs: 10 });
  batcher.add({ i: 1 });
  assert.equal(batches.length, 0);
  await new Promise((resolve) => setTimeout(resolve, 30));
  assert.deepEqual(batches, [[{ i: 1 }]]);
});

function recordedCall(overrides = {}) {
  return {
    id: '1//r1',
    tabId: 1,
    resourceType: 'Fetch',
    method: 'POST',
    url: 'https://a.test/api',
    status: 200,
    statusText: 'OK',
    error: null,
    fromCache: false,
    startedAt: 1,
    durationMs: 2,
    redirects: [],
    request: { headers: { 'Content-Type': 'application/json' }, body: '{"password":"p"}' },
    response: { headers: {}, mimeType: 'application/json', body: '{"ok":true}', bodyEncoding: 'text', bodySize: 11 },
    ...overrides,
  };
}

test('toWireCall masks before cutting bodies at 1 MB', () => {
  const huge = JSON.stringify({ token: 'secret-value', filler: 'y'.repeat(MAX_BODY_BYTES) });
  const call = toWireCall(
    recordedCall({
      response: { headers: {}, mimeType: 'application/json', body: huge, bodyEncoding: 'text', bodySize: huge.length },
    }),
  );
  assert.equal(call.request.body, `{"password":"${MASK}"}`);
  assert.equal(call.response.bodyTruncated, true);
  assert.ok(call.response.body.startsWith(`{"token":"${MASK}"`));
  assert.ok(utf8Length(call.response.body) <= MAX_BODY_BYTES);
  assert.ok(wireSize(call) <= BATCH_BUDGET_BYTES, 'one call always fits in one message');
  assert.ok(BATCH_BUDGET_BYTES < MAX_MESSAGE_BYTES);
});

test('toWireCall shrinks bodies further when escaping would overflow the message', () => {
  const quoted = '"'.repeat(MAX_BODY_BYTES - 10);
  const call = toWireCall(
    recordedCall({
      response: { headers: {}, mimeType: 'text/plain', body: quoted, bodyEncoding: 'text', bodySize: quoted.length },
    }),
  );
  assert.equal(call.response.bodyTruncated, true);
  assert.ok(wireSize(call) <= BATCH_BUDGET_BYTES);
});

test('console entries are masked and capped', () => {
  const entry = toWireConsoleEntry({
    tabId: 1,
    level: 'error',
    source: 'console',
    text: 'auth failed token=abc',
    url: 'https://a.test/app.js?secret=s',
    line: 3,
    at: 5,
  });
  assert.equal(entry.text, `auth failed token=${MASK}`);
  assert.equal(entry.url, `https://a.test/app.js?secret=${MASK}`);
  assert.deepEqual(entry._masked, ['text:token', 'url:secret']);
});

test('★ F11-7: console entries carry an id and a suggested flag (errors ticked, warnings not); the extension never decides what is attached', () => {
  const error = toWireConsoleEntry({ tabId: 1, level: 'error', source: 'console', text: 'boom', url: '', line: null, at: 1 }, 'run-1/console/1');
  const warning = toWireConsoleEntry({ tabId: 1, level: 'warning', source: 'console', text: 'slow', url: '', line: null, at: 2 }, 'run-1/console/2');
  assert.equal(error.id, 'run-1/console/1');
  assert.equal(error.suggested, true);
  assert.equal(warning.suggested, false);
});

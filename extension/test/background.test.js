// The service worker (background.js) with a fake `chrome` and the loopback host: recording
// stopped or never started (F11-2), Record this tab (F11-22), masked tab titles (P2-7).
import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { MASK } from '../mask.js';
import { importSecret, open, seal } from '../protocol.js';

const manifest = JSON.parse(readFileSync(new URL('../manifest.json', import.meta.url), 'utf8'));
const listeners = () => {
  const fns = [];
  return { addListener: (fn) => fns.push(fn), fns };
};
const tabs = new Map([
  [7, { id: 7, title: 'Account – jane.tester@example.com', url: 'https://shop.test/account?token=synthTok1' }],
  [9, { id: 9, title: 'Checkout', url: 'https://shop.test/checkout' }],
  [11, { id: 11, title: 'Extensions', url: 'chrome://extensions' }],
]);
const fake = {
  attachFails: new Set([11]),
  activeTab: 7,
  debuggerEvents: listeners(),
  debuggerDetach: listeners(),
  runtimeConnect: listeners(),
};
globalThis.self = globalThis;
globalThis.chrome = {
  runtime: {
    id: 'cbjepbfkmfpmphabpaohheklpgohmlfa',
    getManifest: () => manifest,
    connectNative: () => ({ onMessage: listeners(), onDisconnect: listeners(), postMessage() {}, disconnect() {} }),
    onConnect: fake.runtimeConnect,
    onStartup: listeners(),
  },
  debugger: {
    async attach({ tabId }) {
      if (fake.attachFails.has(tabId)) throw new Error('Cannot access a chrome:// URL');
    },
    async detach() {},
    async sendCommand() {
      return {};
    },
    onEvent: fake.debuggerEvents,
    onDetach: fake.debuggerDetach,
  },
  tabs: {
    query: async () => [tabs.get(fake.activeTab)],
    get: async (id) => tabs.get(id) ?? Promise.reject(new Error('no tab')),
    onCreated: listeners(),
  },
};

await import('../background.js');
const hook = globalThis.self.testmate;
hook.useLoopback();
const secret = randomBytes(32).toString('base64');
const key = await importSecret(secret);
let seq = 0;
await hook.deliver(await seal({ type: 'welcome', seq: ++seq, payload: { secret }, key: null }));

async function host(type, payload) {
  await hook.deliver(await seal({ type, seq: ++seq, payload, key }));
}
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
async function statuses() {
  await settle();
  const out = [];
  for (const envelope of await hook.takeSent()) {
    const opened = await open(envelope, { key, lastSeq: 0 });
    if (opened.type === 'status') out.push(opened.payload);
  }
  return out;
}
function popup() {
  const sent = [];
  const port = { name: 'popup', postMessage: (m) => sent.push(m), onDisconnect: listeners(), onMessage: listeners() };
  for (const fn of fake.runtimeConnect.fns) fn(port);
  return { sent, click: (message) => port.onMessage.fns.forEach((fn) => fn(message)) };
}

test('★ P2-7: the tab title is masked like any other text', async () => {
  await statuses();
  await host('runStarted', { runId: 'run-a', tabId: 7 });
  const [status] = (await statuses()).filter((s) => s.state === 'recording');
  assert.equal(status.tabs[0].title, `Account – ${MASK}`);
  assert.equal(status.tabs[0].url, `https://shop.test/account?token=${MASK}`);
  assert.equal(status.tabChosenBy, 'app');
});

test('★ F11-2: closing the debugging bar reports a clear stopped state naming the tab', async () => {
  await host('runStarted', { runId: 'run-b', tabId: 7 });
  await statuses();
  for (const fn of fake.debuggerDetach.fns) fn({ tabId: 7 }, 'canceled_by_user');
  const last = (await statuses()).at(-1);
  assert.equal(last.state, 'idle');
  assert.equal(last.reason, 'stoppedByUser');
  assert.equal(last.runId, 'run-b');
  assert.equal(last.stopped, true);
  assert.ok(Number.isInteger(last.stoppedAt));
  assert.equal(last.lastTabs[0].id, 7);
  assert.equal(last.lastTabs[0].title, `Account – ${MASK}`);
});

test('★ F11-2: a tab that cannot be recorded reports attachFailed with the error and the tab', async () => {
  await host('runStarted', { runId: 'run-c', tabId: 11 });
  const last = (await statuses()).at(-1);
  assert.equal(last.reason, 'attachFailed');
  assert.match(last.error, /chrome:\/\//);
  assert.equal(last.stopped, true);
  assert.equal(last.lastTabs[0].id, 11);
});

test('★ F11-22: Record this tab switches the open run to the tester\'s tab, with no idle status between', async () => {
  const p = popup();
  p.click({ action: 'recordTab', tabId: 9 });
  const after = await statuses();
  assert.equal(after.length, 1, JSON.stringify(after));
  assert.equal(after[0].state, 'recording');
  assert.equal(after[0].runId, 'run-c');
  assert.equal(after[0].tabs[0].id, 9);
  assert.equal(after[0].tabChosenBy, 'tester');
  assert.equal(after[0].stopped, false);
  // Switch again while recording: still one recording status, the old tab is let go.
  p.click({ action: 'recordTab', tabId: 7 });
  const switched = await statuses();
  assert.deepEqual(switched.map((s) => [s.state, s.tabs[0]?.id]), [['recording', 7]]);
  const snapshot = p.sent.at(-1);
  assert.equal(snapshot.runActive, true);
  assert.deepEqual(snapshot.recordedTabIds, [7]);
});

test('F11-22: after the run ends, Record this tab does nothing', async () => {
  await host('runEnded', { runId: 'run-c' });
  const ended = (await statuses()).at(-1);
  assert.equal(ended.reason, 'runEnded');
  assert.equal(ended.stopped, false);
  const p = popup();
  p.click({ action: 'recordTab', tabId: 9 });
  assert.deepEqual(await statuses(), []);
  await settle();
  assert.equal(p.sent.at(-1).runActive, false);
});

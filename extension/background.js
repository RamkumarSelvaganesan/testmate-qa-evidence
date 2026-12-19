// Service worker: connects to the desktop app over native messaging and records the tab under
// test while a run is active. Message schema: extension/PROTOCOL.md.
import { toWireCall, toWireConsoleEntry } from './calls.js';
import { maskText, maskUrl } from './mask.js';
import { Batcher, PROTOCOL_VERSION, importSecret, open, seal } from './protocol.js';
import { Recorder } from './recorder.js';
import { loopbackTransport, nativeTransport } from './transport.js';

const RECONNECT_DELAYS_MS = [1000, 2000, 5000, 10000, 30000];
const MAX_ID_LENGTH = 128;

const state = {
  connection: 'connecting', // 'connecting' | 'connected' | 'unavailable' | 'disconnected'
  problem: null, // why the app cannot be reached, shown in the popup
  run: null, // { runId, since, calls, console, stopping, chosenBy, callBatch, consoleBatch }
  // The run open in the app, kept while this browser is not recording it (debugging bar closed,
  // tab closed, attach failed), so the popup can offer "Record this tab" (F11-22).
  activeRunId: null,
  // Why recording last stopped or never started, for the popup and the app (F11-2).
  lastStop: null, // { runId, reason, error, at, tabs }
};

// After these reasons the app's run is still open, so recording can start again on another tab.
const RUN_STILL_OPEN = new Set(['stoppedByUser', 'tabClosed', 'attachFailed', 'noTab']);

let transport = nativeTransport;
let link = null;
let key = null;
let sendSeq = 0;
let lastHostSeq = 0;
let incoming = Promise.resolve();
let outgoing = Promise.resolve();
let reconnectAttempt = 0;
let reconnectTimer = null;
const popupPorts = new Set();

const recorder = new Recorder({ onCall, onConsole, onTabsChanged });

// ---------- link to the desktop app ----------

function browserName() {
  const brands = navigator.userAgentData?.brands.map((b) => b.brand) ?? [];
  if (brands.includes('Microsoft Edge')) return 'Edge';
  if (brands.includes('Google Chrome')) return 'Chrome';
  return 'Chromium';
}

function connect() {
  clearTimeout(reconnectTimer);
  reconnectTimer = null;
  if (link) return;
  sendSeq = 0;
  lastHostSeq = 0;
  state.connection = 'connecting';
  const opened = transport.connect({
    onMessage: (message) => {
      incoming = incoming.then(() => handleHostMessage(message));
      return incoming;
    },
    onDisconnect: (reason) => {
      if (link === opened) disconnected(reason, { retry: true });
    },
  });
  link = opened;
  send('hello', {
    protocol: PROTOCOL_VERSION,
    extensionId: chrome.runtime.id,
    extensionVersion: chrome.runtime.getManifest().version,
    browser: browserName(),
    userAgent: navigator.userAgent,
  });
  notifyPopups();
}

function disconnected(reason, { retry }) {
  link = null;
  key = null;
  state.connection = retry ? 'unavailable' : 'disconnected';
  state.problem ??= reason;
  if (state.run) {
    // Nothing can be delivered any more, and the extension keeps no buffer of its own.
    state.run.callBatch.discard();
    state.run.consoleBatch.discard();
    state.run = null;
    recorder.stop();
  }
  state.activeRunId = null;
  if (retry && transport === nativeTransport) {
    const delay = RECONNECT_DELAYS_MS[Math.min(reconnectAttempt, RECONNECT_DELAYS_MS.length - 1)];
    reconnectAttempt += 1;
    reconnectTimer = setTimeout(connect, delay);
  }
  notifyPopups();
}

/** Signs (every message but "hello") and posts messages strictly in sequence-number order. */
function send(type, payload) {
  const current = link;
  if (!current) return outgoing;
  outgoing = outgoing
    .then(async () => current.post(await seal({ type, seq: ++sendSeq, payload, key: type === 'hello' ? null : key })))
    .catch((error) => console.warn(`Testmate: could not send "${type}":`, error));
  return outgoing;
}

const isId = (value) => typeof value === 'string' && value.length > 0 && value.length <= MAX_ID_LENGTH;

async function handleHostMessage(message) {
  const result = await open(message, { key, lastSeq: lastHostSeq });
  if (result.rejected) {
    console.warn(`Testmate: dropped "${message?.type}" from the desktop app: ${result.rejected}`);
    return;
  }
  if (result.signed) lastHostSeq = result.seq;
  const { payload } = result;
  switch (result.type) {
    case 'welcome':
      // A new secret means the app restarted: anything recorded under the old one is void.
      await stopRecording('appRestarted');
      // Kept in memory only: the native port, and so the secret's use, cannot outlive this worker.
      key = await importSecret(payload.secret);
      state.connection = 'connected';
      state.problem = null;
      reconnectAttempt = 0;
      await sendStatus(null, { recording: false });
      break;
    case 'unavailable':
      state.problem = typeof payload.reason === 'string' ? payload.reason : 'appNotRunning';
      break;
    case 'ping':
      if (isId(payload.nonce)) await send('pong', { nonce: payload.nonce });
      break;
    case 'runStarted':
      if (isId(payload.runId)) await startRecording(payload.runId, Number.isInteger(payload.tabId) ? payload.tabId : null);
      break;
    case 'runEnded':
      if (state.run?.runId === payload.runId) await stopRecording('runEnded');
      if (state.activeRunId === payload.runId) {
        state.activeRunId = null;
        state.lastStop = null;
      }
      break;
    case 'disconnect':
      await stopRecording('disconnected');
      link?.close();
      disconnected('disconnectedByApp', { retry: false });
      break;
    default:
      console.warn(`Testmate: ignored unknown message type "${result.type}"`);
  }
  notifyPopups();
}

// ---------- recording ----------

/**
 * Records `requestedTabId`, or the active tab of the last focused window. `chosenBy` says who
 * picked the tab: `app` (runStarted carried a tabId), `active` (the active tab when the run
 * started) or `tester` (Record this tab in the popup, F11-22).
 */
async function startRecording(runId, requestedTabId, chosenBy = requestedTabId === null ? 'active' : 'app') {
  const sameRun = state.run?.runId === runId || state.activeRunId === runId;
  const previous = state.run;
  // Switching tabs within a run: the old tab is detached without an idle status in between.
  await stopRecording('replaced', { silent: sameRun });
  state.activeRunId = runId;
  state.lastStop = null;
  const tabId =
    requestedTabId ?? (await chrome.tabs.query({ active: true, lastFocusedWindow: true }))[0]?.id ?? null;
  const run = {
    runId,
    since: Date.now(),
    calls: sameRun && previous ? previous.calls : 0,
    console: sameRun && previous ? previous.console : 0,
    stopping: false,
    chosenBy,
    callBatch: new Batcher({ send: (calls) => send('calls', { runId, calls }) }),
    consoleBatch: new Batcher({ send: (entries) => send('console', { runId, entries }) }),
  };
  if (tabId === null) {
    await recordingFailed(run, 'noTab', null, []);
    return;
  }
  state.run = run;
  try {
    await recorder.attach(tabId);
  } catch (error) {
    state.run = null;
    await recordingFailed(run, 'attachFailed', String(error?.message ?? error), await describeTabs([tabId]));
  }
}

async function recordingFailed(run, reason, error, tabs) {
  state.lastStop = { runId: run.runId, reason, error, at: Date.now(), tabs };
  await sendStatus(run, { recording: false, reason, error });
  notifyPopups();
}

async function stopRecording(reason, { silent = false } = {}) {
  const run = state.run;
  if (!run || run.stopping) return;
  run.stopping = true;
  const current = await describeTabs(recorder.tabIds);
  const tabs = current.length > 0 ? current : run.knownTabs ?? [];
  await recorder.stop();
  await Promise.all([run.callBatch.flush(), run.consoleBatch.flush()]);
  state.run = null;
  if (RUN_STILL_OPEN.has(reason)) state.lastStop = { runId: run.runId, reason, error: null, at: Date.now(), tabs };
  else if (!silent) {
    state.activeRunId = null;
    state.lastStop = null;
  }
  if (!silent) await sendStatus(run, { recording: false, reason });
  notifyPopups();
}

function onCall(recorded) {
  const run = state.run;
  if (!run) return;
  const call = toWireCall(recorded);
  if (!call) return;
  run.calls += 1;
  run.callBatch.add(call);
  notifyPopups();
}

function onConsole(entry) {
  const run = state.run;
  if (!run) return;
  run.console += 1;
  run.consoleBatch.add(toWireConsoleEntry(entry, `${run.runId}/console/${run.console}`));
  notifyPopups();
}

function onTabsChanged(reason) {
  const run = state.run;
  if (!run || run.stopping) return;
  if (recorder.tabIds.length === 0) {
    stopRecording(reason === 'canceled_by_user' ? 'stoppedByUser' : 'tabClosed');
    return;
  }
  describeTabs(recorder.tabIds).then((tabs) => {
    if (tabs.length > 0) run.knownTabs = tabs; // named in the "stopped" status after the bar is closed
  });
  sendStatus(run, { recording: true, reason });
  notifyPopups();
}

async function describeTabs(tabIds) {
  const tabs = await Promise.all(
    tabIds.map((id) =>
      chrome.tabs
        .get(id)
        // The title is masked like any other text (P2-7): "Account – jane@example.com".
        .then((tab) => ({ id, title: maskText(tab.title ?? '').value, url: maskUrl(tab.url || tab.pendingUrl || '').value }))
        .catch(() => null),
    ),
  );
  return tabs.filter(Boolean);
}

async function sendStatus(run, { recording, reason = null, error = null }) {
  const stop = !recording && state.lastStop?.runId === run?.runId ? state.lastStop : null;
  await send('status', {
    state: recording ? 'recording' : 'idle',
    runId: run?.runId ?? null,
    reason,
    error,
    since: run?.since ?? null,
    tabs: await describeTabs(recording ? recorder.tabIds : []),
    calls: run?.calls ?? 0,
    console: run?.console ?? 0,
    // F11-2: the run is still open in the app but this browser is not recording it.
    stopped: Boolean(stop),
    stoppedAt: stop?.at ?? null,
    lastTabs: stop?.tabs ?? [],
    // F11-22: who picked the tab under test.
    tabChosenBy: run?.chosenBy ?? null,
  });
}

// ---------- popup ----------

async function popupState() {
  const run = state.run;
  return {
    connection: state.connection,
    problem: state.problem,
    browser: browserName(),
    recording: Boolean(run && !run.stopping),
    runActive: state.activeRunId !== null,
    recordedTabIds: run ? recorder.tabIds : [],
    lastStop: state.lastStop && { reason: state.lastStop.reason, error: state.lastStop.error, at: state.lastStop.at, tabs: state.lastStop.tabs },
    since: run?.since ?? null,
    calls: run?.calls ?? 0,
    console: run?.console ?? 0,
    tabs: await describeTabs(run ? recorder.tabIds : []),
  };
}

async function notifyPopups() {
  if (popupPorts.size === 0) return;
  const snapshot = await popupState();
  for (const port of popupPorts) port.postMessage(snapshot);
}

chrome.runtime.onConnect.addListener((port) => {
  if (port.name !== 'popup') return;
  popupPorts.add(port);
  port.onDisconnect.addListener(() => popupPorts.delete(port));
  port.onMessage.addListener((message) => {
    if (message?.action === 'stop') stopRecording('stoppedByUser');
    if (message?.action === 'recordTab' && Number.isInteger(message.tabId) && state.activeRunId && !state.run?.stopping) {
      startRecording(state.activeRunId, message.tabId, 'tester');
    }
    if (message?.action === 'reconnect' && !link) {
      state.problem = null;
      reconnectAttempt = 0;
      connect();
    }
  });
  notifyPopups();
});

// ---------- browser events ----------

chrome.debugger.onEvent.addListener((source, method, params) => recorder.handleEvent(source, method, params));
chrome.debugger.onDetach.addListener((source, reason) => recorder.handleDetach(source, reason));

chrome.tabs.onCreated.addListener((tab) => {
  const run = state.run;
  if (!run || run.stopping || tab.openerTabId === undefined || !recorder.isRecording(tab.openerTabId)) return;
  recorder.attach(tab.id).catch((error) => console.warn('Testmate: could not record the new tab:', error));
});

// Registering the listener is what wakes the service worker when the browser starts.
chrome.runtime.onStartup.addListener(() => {});

connect();

// Test hook for the e2e suite, which has no native host. Present only in unpacked installs (no
// update_url), and reachable only from this service worker's own scope: not from web pages,
// content scripts or other extensions.
if (!('update_url' in chrome.runtime.getManifest())) {
  let loopback = null;
  self.testmate = {
    useLoopback() {
      link?.close();
      link = null;
      key = null;
      loopback = loopbackTransport();
      transport = loopback;
      connect();
    },
    async deliver(message) {
      await loopback.deliver(message);
      await outgoing;
    },
    async takeSent() {
      await outgoing;
      return loopback.sent.splice(0);
    },
  };
}

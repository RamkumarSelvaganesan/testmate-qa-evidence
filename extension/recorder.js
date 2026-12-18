// Records Fetch, XHR and Document calls plus console errors and warnings from the tab under
// test and everything opened from it, through chrome.debugger (spec I3).
import { MAX_BODY_BYTES } from './protocol.js';

const PROTOCOL_VERSION = '1.3';
const KEPT_TYPES = new Set(['Fetch', 'XHR', 'Document']);
const CONSOLE_LEVELS = new Map([
  ['error', 'error'],
  ['assert', 'error'],
  ['warning', 'warning'],
]);

const send = (target, method, params = {}) => chrome.debugger.sendCommand(target, method, params);

function remoteObjectText(arg) {
  if (arg.value !== undefined) return typeof arg.value === 'string' ? arg.value : JSON.stringify(arg.value);
  return arg.unserializableValue ?? arg.description ?? arg.type;
}

export class Recorder {
  #tabs = new Set();
  #requests = new Map();
  #inFlight = new Set();

  /**
   * @param {object} hooks
   * @param {(call: object) => void} hooks.onCall a finished or failed call, not yet masked
   * @param {(entry: object) => void} hooks.onConsole a console error or warning, not yet masked
   * @param {(reason: string) => void} hooks.onTabsChanged the set of recorded tabs changed
   */
  constructor({ onCall, onConsole, onTabsChanged }) {
    this.onCall = onCall;
    this.onConsole = onConsole;
    this.onTabsChanged = onTabsChanged;
  }

  get tabIds() {
    return [...this.#tabs];
  }

  isRecording(tabId) {
    return this.#tabs.has(tabId);
  }

  async attach(tabId) {
    if (this.#tabs.has(tabId)) return;
    const target = { tabId };
    await chrome.debugger.attach(target, PROTOCOL_VERSION);
    this.#tabs.add(tabId);
    await this.#enable(target);
    this.onTabsChanged('attached');
  }

  /** Reports calls still waiting for a response, waits for body fetches, then detaches. */
  async stop() {
    for (const request of this.#requests.values()) {
      this.onCall(this.#finish(request, { error: 'no response (recording stopped)' }));
    }
    this.#requests.clear();
    await Promise.allSettled([...this.#inFlight]);
    const tabs = [...this.#tabs];
    this.#tabs.clear();
    await Promise.allSettled(tabs.map((tabId) => chrome.debugger.detach({ tabId })));
  }

  /** chrome.debugger.onDetach: the tab closed or the tester cancelled the debugging bar. */
  handleDetach(source, reason) {
    if (!this.#tabs.delete(source.tabId)) return;
    for (const [key, request] of this.#requests) if (request.tabId === source.tabId) this.#requests.delete(key);
    this.onTabsChanged(reason);
  }

  /** chrome.debugger.onEvent */
  handleEvent(source, method, params) {
    if (!this.#tabs.has(source.tabId)) return;
    const key = `${source.tabId}/${source.sessionId ?? ''}/${params.requestId}`;
    switch (method) {
      case 'Network.requestWillBeSent':
        this.#onRequest(source, key, params);
        break;
      case 'Network.responseReceived': {
        const request = this.#requests.get(key);
        if (request) request.response = params.response;
        break;
      }
      case 'Network.loadingFinished':
        this.#take(key, (request) => this.#complete(request, params));
        break;
      case 'Network.loadingFailed':
        this.#take(key, (request) =>
          this.onCall(this.#finish(request, { error: params.errorText, endTimestamp: params.timestamp })),
        );
        break;
      case 'Runtime.consoleAPICalled':
        if (CONSOLE_LEVELS.has(params.type)) {
          this.#console(source, CONSOLE_LEVELS.get(params.type), 'console', params.args.map(remoteObjectText).join(' '), {
            at: params.timestamp,
            url: params.stackTrace?.callFrames[0]?.url,
            line: params.stackTrace?.callFrames[0]?.lineNumber,
          });
        }
        break;
      case 'Runtime.exceptionThrown': {
        const details = params.exceptionDetails;
        this.#console(source, 'error', 'exception', details.exception?.description ?? details.text, {
          at: params.timestamp,
          url: details.url,
          line: details.lineNumber,
        });
        break;
      }
      case 'Log.entryAdded':
        if (CONSOLE_LEVELS.has(params.entry.level)) {
          this.#console(source, CONSOLE_LEVELS.get(params.entry.level), params.entry.source, params.entry.text, {
            at: params.entry.timestamp,
            url: params.entry.url,
            line: params.entry.lineNumber,
          });
        }
        break;
      case 'Target.attachedToTarget':
        this.#track(this.#enable({ tabId: source.tabId, sessionId: params.sessionId }));
        break;
      default:
    }
  }

  // Iframes, workers and service workers start paused (waitForDebuggerOnStart), so no call
  // is missed between their creation and Network.enable.
  async #enable(target) {
    try {
      await Promise.all([
        send(target, 'Network.enable', { maxPostDataSize: MAX_BODY_BYTES }),
        send(target, 'Runtime.enable'),
        send(target, 'Log.enable').catch(() => {}),
      ]);
      await send(target, 'Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: true, flat: true });
    } finally {
      if (target.sessionId) await send(target, 'Runtime.runIfWaitingForDebugger').catch(() => {});
    }
  }

  #onRequest(source, key, params) {
    const existing = this.#requests.get(key);
    if (existing && params.redirectResponse) {
      existing.redirects.push({ url: existing.url, status: params.redirectResponse.status });
      existing.url = params.request.url;
      existing.method = params.request.method;
      return;
    }
    if (!KEPT_TYPES.has(params.type)) return;
    this.#requests.set(key, {
      id: key,
      target: { tabId: source.tabId, sessionId: source.sessionId },
      requestId: params.requestId,
      tabId: source.tabId,
      resourceType: params.type,
      method: params.request.method,
      url: params.request.url,
      startedAt: Math.round(params.wallTime * 1000),
      startTimestamp: params.timestamp,
      requestHeaders: params.request.headers,
      requestBody: params.request.postData ?? null,
      hasPostData: Boolean(params.request.hasPostData),
      redirects: [],
      response: null,
    });
  }

  #take(key, handle) {
    const request = this.#requests.get(key);
    if (!request) return;
    this.#requests.delete(key);
    this.#track(handle(request));
  }

  #track(promise) {
    if (!(promise instanceof Promise)) return;
    const tracked = promise.catch((error) => console.warn('Testmate recorder:', error)).finally(() => {
      this.#inFlight.delete(tracked);
    });
    this.#inFlight.add(tracked);
  }

  async #complete(request, finished) {
    const [body, requestBody] = await Promise.all([
      send(request.target, 'Network.getResponseBody', { requestId: request.requestId }).catch(() => null),
      request.requestBody === null && request.hasPostData
        ? send(request.target, 'Network.getRequestPostData', { requestId: request.requestId })
            .then((r) => r.postData)
            .catch(() => null)
        : request.requestBody,
    ]);
    this.onCall(this.#finish({ ...request, requestBody }, { endTimestamp: finished.timestamp, body }));
  }

  #finish(request, { error = null, endTimestamp, body = null }) {
    const response = request.response;
    const binary = Boolean(body?.base64Encoded);
    let responseBody = null;
    let bodySize = null;
    if (body && binary) bodySize = Math.floor((body.body.length * 3) / 4);
    else if (body) {
      responseBody = body.body;
      bodySize = new TextEncoder().encode(body.body).length;
    }
    return {
      id: request.id,
      tabId: request.tabId,
      resourceType: request.resourceType,
      method: request.method,
      url: request.url,
      status: response?.status ?? 0,
      statusText: response?.statusText ?? '',
      error,
      fromCache: Boolean(response?.fromDiskCache || response?.fromPrefetchCache),
      startedAt: request.startedAt,
      durationMs: endTimestamp ? Math.round((endTimestamp - request.startTimestamp) * 1000) : null,
      redirects: request.redirects,
      request: { headers: request.requestHeaders ?? {}, body: request.requestBody },
      response: {
        headers: response?.headers ?? {},
        mimeType: response?.mimeType ?? '',
        body: responseBody,
        bodyEncoding: binary ? 'binary' : 'text',
        bodySize,
      },
    };
  }

  #console(source, level, origin, text, { at, url, line }) {
    this.onConsole({
      tabId: source.tabId,
      level,
      source: origin,
      text: String(text ?? ''),
      url: url ?? '',
      line: line ?? null,
      at: Math.round(at ?? Date.now()),
    });
  }
}

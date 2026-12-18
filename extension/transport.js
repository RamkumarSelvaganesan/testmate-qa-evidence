// A transport opens a link to the desktop app: { post(message), close() }.

export const NATIVE_HOST = 'io.github.testmate.qaevidence';

export const nativeTransport = {
  connect({ onMessage, onDisconnect }) {
    const port = chrome.runtime.connectNative(NATIVE_HOST);
    port.onMessage.addListener(onMessage);
    port.onDisconnect.addListener(() => onDisconnect(chrome.runtime.lastError?.message ?? 'disconnected'));
    return { post: (message) => port.postMessage(message), close: () => port.disconnect() };
  },
};

/** An in-memory stand-in for the native host, used by the e2e tests through the test hook. */
export function loopbackTransport() {
  const sent = [];
  let handlers = null;
  return {
    sent,
    connect(h) {
      handlers = h;
      return { post: (message) => sent.push(message), close: () => {} };
    },
    deliver: (message) => handlers.onMessage(message),
  };
}

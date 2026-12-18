const $ = (id) => document.getElementById(id);

const CONNECTION_TEXT = {
  connecting: 'Connecting to Testmate QA Evidence…',
  connected: 'Connected to Testmate QA Evidence',
  disconnected: 'Disconnected by Testmate QA Evidence',
};

function unavailableText(problem) {
  if (problem === 'appNotRunning') return 'Testmate QA Evidence is not running';
  if (/not found/i.test(problem ?? '')) return 'Testmate QA Evidence is not installed for this browser';
  return 'Testmate QA Evidence is not running or not installed';
}

function render(state) {
  const connection = $('connection');
  connection.dataset.state = state.connection;
  $('connection-text').textContent =
    state.connection === 'unavailable' ? unavailableText(state.problem) : CONNECTION_TEXT[state.connection];
  $('fix').hidden = state.connection !== 'unavailable' && state.connection !== 'disconnected';

  $('idle').hidden = state.recording;
  $('recording').hidden = !state.recording;
  if (!state.recording) return;
  const [main, ...others] = state.tabs;
  $('tab-title').textContent = main?.title || 'Untitled tab';
  $('tab-url').textContent = main?.url ?? '';
  $('tab-more').textContent = others.length > 0 ? `and ${others.length} tab(s) opened from it` : '';
  $('since').textContent = new Date(state.since).toLocaleTimeString();
  $('calls').textContent = String(state.calls);
  $('console').textContent = String(state.console);
}

const port = chrome.runtime.connect({ name: 'popup' });
port.onMessage.addListener(render);
$('stop').addEventListener('click', () => port.postMessage({ action: 'stop' }));
$('reconnect').addEventListener('click', () => port.postMessage({ action: 'reconnect' }));

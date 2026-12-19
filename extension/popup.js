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

// Why recording stopped or never started (F11-2), in the tester's words.
function stoppedText(stop) {
  const tab = stop.tabs?.[0]?.title ? ` on "${stop.tabs[0].title}"` : '';
  const at = stop.at ? ` at ${new Date(stop.at).toLocaleTimeString()}` : '';
  switch (stop.reason) {
    case 'stoppedByUser':
      return `Recording stopped${tab}${at}: Stop recording was clicked or the browser's debugging bar was closed.`;
    case 'tabClosed':
      return `Recording stopped${at}: the tab under test was closed.`;
    case 'attachFailed':
      return `Could not record this tab: ${stop.error || 'the browser refused'}.`;
    case 'noTab':
      return 'Could not record: no tab was open when the run started.';
    default:
      return 'Recording stopped.';
  }
}

let activeTab = null;
let lastState = null;

async function refreshActiveTab() {
  [activeTab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (lastState) render(lastState);
}

function render(state) {
  lastState = state;
  const connection = $('connection');
  connection.dataset.state = state.connection;
  $('connection-text').textContent =
    state.connection === 'unavailable' ? unavailableText(state.problem) : CONNECTION_TEXT[state.connection];
  $('fix').hidden = state.connection !== 'unavailable' && state.connection !== 'disconnected';

  const stop = !state.recording && state.lastStop;
  $('stopped').hidden = !stop;
  $('stopped').textContent = stop ? stoppedText(stop) : '';
  $('idle').hidden = state.recording || Boolean(stop);
  // Record this tab (F11-22): during a run, on a tab that is not the one being recorded.
  const recordable = activeTab && /^(https?|file):/.test(activeTab.url ?? activeTab.pendingUrl ?? '');
  const showPick = state.runActive && activeTab && !state.recordedTabIds.includes(activeTab.id);
  $('pick').hidden = !showPick;
  $('record-tab').disabled = !recordable;
  $('record-tab').textContent = state.recording ? 'Record this tab instead' : 'Record this tab';
  $('pick-hint').textContent = !recordable
    ? 'This page cannot be recorded. Open the page you are testing, then click Record this tab.'
    : state.recording
      ? 'Testmate is recording another tab. Switch the run to this tab?'
      : 'Record the API calls of this tab for the current run.';
  $('recording').hidden = !state.recording;
  if (!state.recording) return;
  const [main, ...others] = state.tabs;
  $('tab-title').textContent = main?.title || 'Untitled tab';
  $('tab-url').textContent = main?.url ?? '';
  $('tab-more').textContent =
    others.length === 0 ? '' : `and ${others.length} ${others.length === 1 ? 'tab' : 'tabs'} opened from it`;
  $('since').textContent = new Date(state.since).toLocaleTimeString();
  $('calls').textContent = String(state.calls);
  $('console').textContent = String(state.console);
}

const port = chrome.runtime.connect({ name: 'popup' });
port.onMessage.addListener(render);
$('stop').addEventListener('click', () => port.postMessage({ action: 'stop' }));
$('reconnect').addEventListener('click', () => port.postMessage({ action: 'reconnect' }));
$('record-tab').addEventListener('click', () => {
  if (activeTab) port.postMessage({ action: 'recordTab', tabId: activeTab.id });
});
refreshActiveTab();

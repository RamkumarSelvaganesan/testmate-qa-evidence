// Install browser extension (spec I6): free and self-installed.
//   extension_install → { path, version, updated } — copies the bundled extension to
//     the fixed per-user folder and answers where it is.
//   extension_status → { installedPath | null, updated: boolean } (for the "click Reload" note)
//   open_link { what: "chromeExtensions" | "edgeExtensions" }
//   open_path { path }
import { invoke, $ } from './dom.js';

let opener = null;
let path = '';

export async function openExtensionGuide(returnFocus) {
  opener = returnFocus ?? document.activeElement;
  $('ext-error').textContent = '';
  $('ext-path').textContent = '…';
  $('ext-modal').hidden = false;
  $('ext-done').focus();
  try {
    const r = await invoke('extension_install');
    path = r?.path ?? '';
    $('ext-path').textContent = path;
    $('ext-open-chrome').focus();
    return r;
  } catch (e) {
    $('ext-error').textContent = String(e);
    return null;
  }
}

function close() {
  $('ext-modal').hidden = true;
  opener?.focus?.();
}

const err = (e) => { $('ext-status').textContent = ''; $('ext-error').textContent = String(e); };
const said = (m) => { $('ext-error').textContent = ''; $('ext-status').textContent = m ?? ''; };
// Browsers block chrome:// pages opened from other apps: the backend copies
// the address and says how to paste it.
$('ext-open-chrome').addEventListener('click', () => invoke('open_link', { what: 'chromeExtensions' }).then(said, err));
$('ext-open-edge').addEventListener('click', () => invoke('open_link', { what: 'edgeExtensions' }).then(said, err));
$('ext-copy-path').addEventListener('click', () => navigator.clipboard.writeText(path).then(
  () => said('Folder path copied. In the Load unpacked window press ⌘⇧G (Mac) or click the address bar (Windows), paste and press Enter.'),
  () => err('Could not copy. Select the path above and copy it.')));
$('ext-open-folder').addEventListener('click', () => invoke('open_path', { path }).catch(err));
$('ext-done').addEventListener('click', close);
$('ext-modal').addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape') { ev.preventDefault(); close(); return; }
  if (ev.key !== 'Tab') return;
  const items = [...$('ext-modal').querySelectorAll('button:not([disabled])')];
  const i = items.indexOf(document.activeElement);
  if (ev.shiftKey && i <= 0) { ev.preventDefault(); items[items.length - 1].focus(); }
  else if (!ev.shiftKey && i === items.length - 1) { ev.preventDefault(); items[0].focus(); }
});

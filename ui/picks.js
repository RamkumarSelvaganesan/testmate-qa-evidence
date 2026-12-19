// "What will be sent" rows shared by Check before upload (jira.js) and Log bug (bugs.js):
// an image or a file with an Include tick. `cls` is the tick's class.
import { el, bytes, thumb, invoke, button } from './dom.js';

/** "Fig 2.1" from the backend's "2.1" (or the mock's "Fig 2.1"). */
export const figLabel = (fig) => (fig ? (/^Fig /.test(fig) ? fig : `Fig ${fig}`) : '');

function includeBox(id, on, cls) {
  const cb = el('input');
  cb.type = 'checkbox';
  cb.className = cls;
  cb.dataset.id = id;
  cb.checked = on;
  return cb;
}

/** A screenshot thumbnail with "Include". */
export function imageRow(im, cls) {
  const li = el('li', 'pv-thumb');
  li.dataset.evidence = im.evidenceId;
  const fig = figLabel(im.fig);
  // F17-10: "Step 2 · Fig 2.1".
  const caption = [im.step ? `Step ${im.step}` : '', fig].filter(Boolean).join(' · ');
  li.dataset.caption = caption;
  const img = el('img');
  img.alt = fig ? `Screenshot ${fig}` : 'Screenshot';
  img.width = 128;
  img.height = 80;
  // F17-3: click, Enter or Space opens it full size.
  img.tabIndex = 0;
  img.setAttribute('role', 'button');
  img.setAttribute('aria-label', `View ${caption || 'screenshot'} full size`);
  thumb(im.thumbId ?? im.evidenceId).then((src) => { if (src) img.src = src; }).catch(() => {});
  img.addEventListener('click', () => openViewer(li));
  img.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); openViewer(li); }
  });
  const lab = el('label', 'check');
  lab.append(includeBox(im.evidenceId, im.include !== false, cls), el('span', null, 'Include'));
  lab.setAttribute('aria-label', `Include ${fig || 'this image'}`);
  li.append(img, el('span', 'hint', caption), lab);
  return li;
}

// ---------- F17-3: full-size preview ----------

let viewer = null; // { node, rows, i, opener, url }

function previewSrc(row) {
  const id = row.dataset.evidence;
  return invoke('evidence_preview', { evidenceId: id, maxPx: 2048 }).then((buf) => {
    const bytesIn = buf instanceof ArrayBuffer ? new Uint8Array(buf) : buf instanceof Uint8Array ? buf : Uint8Array.from(buf ?? []);
    if (!bytesIn.length) throw new Error('empty');
    return URL.createObjectURL(new Blob([bytesIn]));
  }).catch(() => row.querySelector('img')?.src || '');
}

function showAt(i) {
  const v = viewer;
  v.i = (i + v.rows.length) % v.rows.length;
  const row = v.rows[v.i];
  const box = row.querySelector('input');
  v.cap.textContent = `${row.dataset.caption || 'Screenshot'} (${v.i + 1} of ${v.rows.length})`;
  v.inc.checked = !!box?.checked;
  v.img.alt = row.dataset.caption || 'Screenshot';
  v.img.removeAttribute('src');
  previewSrc(row).then((src) => {
    if (viewer !== v || v.rows[v.i] !== row) { if (src.startsWith('blob:')) URL.revokeObjectURL(src); return; }
    if (v.url) URL.revokeObjectURL(v.url);
    v.url = src.startsWith('blob:') ? src : null;
    v.img.src = src;
  });
}

function closeViewer() {
  const v = viewer;
  if (!v) return;
  viewer = null;
  if (v.url) URL.revokeObjectURL(v.url);
  v.node.remove();
  const back = v.rows[v.i]?.querySelector('img');
  (back?.isConnected ? back : v.opener)?.focus?.();
}

function openViewer(li) {
  const dialog = li.closest('[role=dialog]') ?? document.body;
  const rows = [...dialog.querySelectorAll('li.pv-thumb')];
  const node = el('div', 'pv-viewer');
  node.setAttribute('role', 'dialog');
  node.setAttribute('aria-modal', 'true');
  node.setAttribute('aria-label', 'Screenshot full size');
  const img = el('img');
  const cap = el('span', 'grow');
  const incLab = el('label', 'check');
  const inc = el('input');
  inc.type = 'checkbox';
  incLab.append(inc, el('span', null, 'Include'));
  const prev = button('‹ Previous', 'btn small', () => showAt(viewer.i - 1), 'Previous screenshot');
  const next = button('Next ›', 'btn small', () => showAt(viewer.i + 1), 'Next screenshot');
  const close = button('Close', 'btn small primary', closeViewer, 'Close full size');
  const bar = el('div', 'pv-bar');
  bar.append(cap, incLab, prev, next, close);
  node.append(bar, img);
  viewer = { node, rows, i: 0, opener: li.querySelector('img'), img, cap, inc, url: null };
  // Include inside the viewer is the row's own tick (same rules and events).
  inc.addEventListener('change', () => {
    const box = viewer.rows[viewer.i].querySelector('input');
    if (box && box.checked !== inc.checked) box.click();
    inc.checked = !!box?.checked;
  });
  node.addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); closeViewer(); }
    else if (ev.key === 'ArrowLeft') { ev.preventDefault(); showAt(viewer.i - 1); }
    else if (ev.key === 'ArrowRight') { ev.preventDefault(); showAt(viewer.i + 1); }
    else if (ev.key === 'Tab') {
      const f = [...node.querySelectorAll('input, button')];
      const k = f.indexOf(document.activeElement);
      if (ev.shiftKey && k <= 0) { ev.preventDefault(); f[f.length - 1].focus(); }
      else if (!ev.shiftKey && k === f.length - 1) { ev.preventDefault(); f[0].focus(); }
    }
    ev.stopPropagation();
  });
  dialog.append(node);
  showAt(rows.indexOf(li));
  close.focus();
}

/** A file name and size with an Include tick (the tick is the row's first input). */
export function fileRow(f, cls) {
  const li = el('li', 'item');
  const lab = el('label', 'check grow');
  lab.append(includeBox(f.id, f.include !== false, cls), el('span', 'mono', f.name));
  lab.setAttribute('aria-label', `Include ${f.name}`);
  li.append(lab, el('span', 'hint', bytes(f.bytes)));
  return li;
}

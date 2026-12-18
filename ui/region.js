// Region overlay (spec H2). The backend opens one of these per display, hides
// them before the capture, and records mode "region" with the rect.
//   region_info → { lastRect: {x, y, width, height} | null, lastMatches: boolean }
//     lastMatches: the display, rectangle and scale all match (AC-M05.4)
//   region_select { rect } — rect in CSS pixels of this overlay window
//   region_cancel
const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
const $ = (id) => document.getElementById(id);

let start = null;
let rect = null;
let info = { lastRect: null, lastMatches: false };
const MIN = 8; // smaller drags are treated as a click and ignored

function draw(r) {
  const box = $('box');
  box.hidden = !r;
  document.body.classList.toggle('selecting', !!r);
  if (!r) return;
  box.style.left = `${r.x}px`;
  box.style.top = `${r.y}px`;
  box.style.width = `${r.width}px`;
  box.style.height = `${r.height}px`;
  box.classList.toggle('low', r.y < 30);
  const scale = window.devicePixelRatio || 1;
  $('size').textContent = `${Math.round(r.width * scale)} × ${Math.round(r.height * scale)}`;
}

function rectFrom(a, b) {
  const x = Math.max(0, Math.min(a.x, b.x));
  const y = Math.max(0, Math.min(a.y, b.y));
  return { x, y, width: Math.min(innerWidth, Math.max(a.x, b.x)) - x, height: Math.min(innerHeight, Math.max(a.y, b.y)) - y };
}

addEventListener('pointerdown', (ev) => {
  if (ev.button !== 0) return;
  start = { x: ev.clientX, y: ev.clientY };
  rect = null;
  document.documentElement.setPointerCapture?.(ev.pointerId);
});
addEventListener('pointermove', (ev) => {
  if (!start) return;
  rect = rectFrom(start, { x: ev.clientX, y: ev.clientY });
  draw(rect);
});
addEventListener('pointerup', () => {
  if (!start) return;
  start = null;
  if (rect && rect.width >= MIN && rect.height >= MIN) select(rect);
  else { rect = null; draw(null); }
});
addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape') { ev.preventDefault(); invoke('region_cancel').catch(() => {}); }
  else if (ev.key === 'Enter' && info.lastMatches && info.lastRect) { ev.preventDefault(); draw(info.lastRect); select(info.lastRect); }
});

let sent = false;
function select(r) {
  if (sent) return;
  sent = true;
  const round = (n) => Math.round(n);
  invoke('region_select', { rect: { x: round(r.x), y: round(r.y), width: round(r.width), height: round(r.height) } })
    .catch((e) => { sent = false; $('region-help').textContent = String(e); });
}

(async () => {
  try { info = (await invoke('region_info')) ?? info; } catch { /* first use: no last box */ }
  if (info.lastMatches && info.lastRect) {
    $('region-help').replaceChildren('Drag to select the area. ', kbd('Enter'), ' reuses the last box. ', kbd('Esc'), ' cancels.');
  }
  focus();
})();

function kbd(t) { const k = document.createElement('kbd'); k.textContent = t; return k; }

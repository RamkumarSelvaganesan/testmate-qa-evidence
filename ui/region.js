// Region overlay (spec H2). The backend freezes every display, opens one of
// these per display (hidden), and records mode "region" with the rect.
//   region_info → { lastRect: {x, y, width, height} | null, lastMatches: boolean, displayChanged: boolean }
//     lastMatches: the display, rectangle and scale all match (AC-M05.4)
//     displayChanged: the saved or last box no longer fits; draw again (EC-4.05)
//   region_frame → JPEG bytes of the frozen display (ArrayBuffer); empty if none
//   region_ready — the frame is painted: the backend shows this window (F08-12)
//   region_select { rect } — rect in CSS pixels of this overlay window
//   region_cancel
const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
const $ = (id) => document.getElementById(id);

let start = null;
let rect = null;   // the box being dragged
let kbRect = null; // the box moved with the arrow keys (F08-4)
let info = { lastRect: null, lastMatches: false, displayChanged: false };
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
  kbRect = null;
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

// Arrow keys (PRD "Capture bar → Region"): move the box 1 px, Shift 10 px;
// Alt (Option) + arrow resizes it. The first arrow starts from the last box
// when it may be reused, else from a box in the middle of the screen.
const ARROWS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
function nudge(ev) {
  const [dx, dy] = ARROWS[ev.key];
  const step = ev.shiftKey ? 10 : 1;
  if (!kbRect) {
    kbRect = info.lastMatches && info.lastRect ? { ...info.lastRect }
      : { x: Math.round(innerWidth / 4), y: Math.round(innerHeight / 4), width: Math.round(innerWidth / 2), height: Math.round(innerHeight / 2) };
    setHelp('keys');
  } else if (ev.altKey) {
    kbRect.width = Math.max(MIN, Math.min(innerWidth - kbRect.x, kbRect.width + dx * step));
    kbRect.height = Math.max(MIN, Math.min(innerHeight - kbRect.y, kbRect.height + dy * step));
  } else {
    kbRect.x = Math.max(0, Math.min(innerWidth - kbRect.width, kbRect.x + dx * step));
    kbRect.y = Math.max(0, Math.min(innerHeight - kbRect.height, kbRect.y + dy * step));
  }
  draw(kbRect);
}

addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape') { ev.preventDefault(); invoke('region_cancel').catch(() => {}); }
  else if (ARROWS[ev.key]) { ev.preventDefault(); nudge(ev); }
  else if (ev.key === 'Enter' && kbRect) { ev.preventDefault(); select(kbRect); }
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

function kbd(t) { const k = document.createElement('kbd'); k.textContent = t; return k; }

function setHelp(which) {
  const help = $('region-help');
  const esc = [kbd('Esc'), ' cancels.'];
  if (which === 'keys') help.replaceChildren('Arrow keys move the box (', kbd('Shift'), ' 10 px, ', kbd('Alt'), ' resizes). ', kbd('Enter'), ' captures. ', ...esc);
  else if (info.displayChanged) help.replaceChildren('The screen changed. Draw the region again. ', ...esc);
  else if (info.lastMatches && info.lastRect) help.replaceChildren('Drag to select the area. ', kbd('Enter'), ' reuses the last box. ', ...esc);
  else help.replaceChildren('Drag to select the area, or press an arrow key. ', ...esc);
}

// F08-12: show the frozen picture (the one that is saved), not the live screen.
async function paintFrame() {
  try {
    const out = await invoke('region_frame');
    const bytes = out instanceof ArrayBuffer || ArrayBuffer.isView(out) ? out : Array.isArray(out) ? new Uint8Array(out) : null;
    if (!bytes || !bytes.byteLength) return;
    const img = $('frame');
    const url = URL.createObjectURL(new Blob([bytes], { type: 'image/jpeg' }));
    await new Promise((done) => { img.onload = done; img.onerror = done; img.src = url; });
    if (img.naturalWidth) { img.hidden = false; document.body.classList.add('frozen'); }
  } catch { /* no frame: the overlay shows the live screen, as before */ }
}

(async () => {
  try { info = { ...info, ...((await invoke('region_info')) ?? {}) }; } catch { /* first use: no last box */ }
  await paintFrame();
  setHelp();
  invoke('region_ready').catch(() => {});
  $('region').focus();
})();

// Builds docs/video/testmate-walkthrough-tanglish.mp4 (+ .srt, script, thumbnail)
// from sections.mjs: Indic Parler-TTS (or Vani) voice per section, mock-UI clips (footage-v2 first),
// rendered cards and labels, a synthesized music bed, ducking and loudnorm.
import fs from 'fs';
import path from 'path';
import os from 'os';
import crypto from 'crypto';
import { execFile, spawn } from 'child_process';
import { promisify } from 'util';
import { sections } from './sections.mjs';

const run = promisify(execFile);
const VIDEO = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..');
const DOCS = path.resolve(VIDEO, '..');
const B = path.join(VIDEO, '.build');
const CARDS = path.join(B, 'cards');
const OUT = path.join(VIDEO, 'testmate-walkthrough-tanglish.mp4');
const FF = 'ffmpeg';
const FPS = 30;
const PRESET = process.env.PRESET || 'medium';
for (const d of ['voice', 'seg']) fs.mkdirSync(path.join(B, d), { recursive: true });

const ff = (args) => run(FF, ['-v', 'error', '-y', ...args], { maxBuffer: 1 << 26 });
const dur = async (f) => Number((await run('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', f])).stdout.trim());
async function pool(items, n, fn) {
  const out = []; let i = 0;
  await Promise.all(Array.from({ length: n }, async () => { while (i < items.length) { const k = i++; out[k] = await fn(items[k], k); } }));
  return out;
}
const N = Math.max(2, os.cpus().length - 1);

// 1. Voice. VOICE=parler (default when the venv exists): AI4Bharat Indic Parler-TTS, one take
// per sentence, cached in .build/voice-parler by hash (only changed lines are regenerated), then
// trimmed, EQ'd, de-essed and loudness-matched, joined with short pauses.
// VOICE=vani: the old macOS `say -v Vani` path (no model needed).
const VENV_PY = process.env.TTS_PYTHON || path.join(os.homedir(), '.venvs/indic-tts/bin/python');
const VOICE = process.env.VOICE || (fs.existsSync(VENV_PY) ? 'parler' : 'vani');
const HEAD = 0.3, TAIL = 0.45, GAP = 0.34;
const SPEAKER = 'Jaya';
const CLEAN = 'The recording is of very high quality, with a very clear voice, very close up, and no background noise.';
const MOODS = {
  hook: `${SPEAKER} speaks in an energetic, excited and happy tone, smiling, with a slightly fast pace and expressive, animated pitch. ${CLEAN}`,
  problem: `${SPEAKER} speaks in an empathetic, slightly frustrated tone, at a moderate pace with expressive pitch. ${CLEAN}`,
  feature: `${SPEAKER} speaks in a warm, friendly and conversational tone, clear and slightly expressive, at a moderate pace. ${CLEAN}`,
  upbeat: `${SPEAKER} speaks in a confident, upbeat and encouraging tone, expressive and happy, at a moderate pace. ${CLEAN}`,
};
const sentences = (t) => t.split(/(?<=[.?!])\s+/).map((x) => x.trim()).filter(Boolean);
// Parler is unreliable on very short prompts ("வாங்க!"), so a sentence under ~16 letters is spoken
// together with its neighbour. Groups are index ranges, applied to the Tamil and the Latin text alike.
const letters = (t) => [...t].filter((c) => !/[\s.,!?:;'"()\/-]/.test(c)).length;
function groups(ta) {
  const sen = sentences(ta), g = [];
  sen.forEach((x, i) => {
    const last = g[g.length - 1];
    if (last && (letters(x) < 16 || letters(sen.slice(last[0], last[1]).join(' ')) < 16)) last[1] = i + 1;
    else g.push([i, i + 1]);
  });
  return g;
}
const grouped = (t, g) => { const sen = sentences(t); return g.map(([a, b]) => sen.slice(a, b).join(' ')); };
const LEX = JSON.parse(fs.readFileSync(path.join(VIDEO, 'src/tts/lexicon.json'), 'utf8'));
const unknown = new Set();
const DIGITS = ['ஜீரோ', 'ஒன்', 'டூ', 'த்ரீ', 'ஃபோர்', 'ஃபைவ்', 'சிக்ஸ்', 'செவன்', 'எய்ட்', 'நைன்'];
// "ஸ்க்ரீன்ஷாட்ஸ்-உம்" -> "ஸ்க்ரீன்ஷாட்ஸும்": a suffix vowel after a dead consonant becomes its vowel sign.
const VSIGN = { 'அ': '', 'ஆ': 'ா', 'இ': 'ி', 'ஈ': 'ீ', 'உ': 'ு', 'ஊ': 'ூ', 'எ': 'ெ', 'ஏ': 'ே', 'ஐ': 'ை', 'ஒ': 'ொ', 'ஓ': 'ோ' };
function forParler(t) {
  if (process.env.PARLER_LEXICON === '0') return t;
  return t.replace(/[A-Za-z][A-Za-z0-9.]*(?:-[A-Za-z0-9]+)*/g, (w) => {
    const bare = w.replace(/\.+$/, ''), dot = w.slice(bare.length);
    const hit = LEX[bare.toLowerCase()];
    if (!hit) { unknown.add(bare); return w; }
    return hit + dot;
  }).replace(/(?<![\w.])\d(?![\w.])/g, (d) => DIGITS[d]).replace(/\u0BCD-([அஆஇஈஉஊஎஏஐஒஓ])/g, (_, v) => VSIGN[v]).replace(/-(?=[\u0B80-\u0BFF])/g, '').replace(/\//g, ' ');
}
const proc = 'silenceremove=start_periods=1:start_threshold=-45dB:start_silence=0.05,areverse,' +
  'silenceremove=start_periods=1:start_threshold=-45dB:start_silence=0.08,areverse,' +
  'highpass=f=80,equalizer=f=250:t=q:w=1.2:g=-2,equalizer=f=3500:t=q:w=1.5:g=1.5,deesser=i=0.35,' +
  'loudnorm=I=-19:TP=-2:LRA=7,aresample=48000';
if (VOICE === 'parler') {
  const PB = path.join(B, 'voice-parler');
  fs.mkdirSync(PB, { recursive: true });
  const jobs = [];
  const RESEED = JSON.parse(fs.readFileSync(path.join(VIDEO, 'src/tts/reseed.json'), 'utf8'));
  for (const s of sections) {
    s.groups = groups(s.ta);
    s.lines = grouped(s.ta, s.groups).map((ta, k) => {
      const text = forParler(ta);
      const description = MOODS[s.mood || 'feature'];
      const key = `${s.id}-${k}`, re = RESEED[key] || 0;
      const h = crypto.createHash('sha1').update(`indic-parler-tts|${text}|${description}${re ? `|reseed ${re}` : ''}`).digest('hex');
      const job = { key, text, description, seed: parseInt(h.slice(0, 6), 16), out: path.join(PB, `${h.slice(0, 16)}.wav`) };
      jobs.push(job);
      return job;
    });
  }
  if (unknown.size) console.log('lexicon: Latin words passed as-is:', [...unknown].join(' '));
  const jf = path.join(B, 'tts-jobs.json');
  fs.writeFileSync(jf, JSON.stringify(jobs, null, 1));
  const todo = jobs.filter((j) => !fs.existsSync(j.out + '.json')).length;
  if (todo) {
    const SH = Math.min(Number(process.env.TTS_SHARDS || 3), todo);
    console.log(`tts: ${todo}/${jobs.length} lines to generate (${SH} workers)`);
    const t0 = Date.now();
    await Promise.all(Array.from({ length: SH }, (_, i) => new Promise((res, rej) => {
      const c = spawn(VENV_PY, [path.join(VIDEO, 'src/tts/gen.py'), jf, '--shard', `${i}/${SH}`], { stdio: 'inherit' });
      c.on('exit', (code) => (code ? rej(new Error(`gen.py shard ${i} exit ${code} (model gated? accept the licence on huggingface.co/ai4bharat/indic-parler-tts and run hf auth login; or VOICE=vani)`)) : res()));
    })));
    console.log(`tts: done in ${((Date.now() - t0) / 1000).toFixed(0)} s`);
  }
  await pool(jobs, N, async (j) => {
    j.clean = j.out.replace(/\.wav$/, '.48k.wav');
    if (!fs.existsSync(j.clean) || fs.statSync(j.clean).mtimeMs < fs.statSync(j.out).mtimeMs) await ff(['-i', j.out, '-af', proc, '-ac', '1', j.clean]);
    j.dur = await dur(j.clean);
    j.stats = JSON.parse(fs.readFileSync(j.out + '.json', 'utf8'));
  });
  await pool(sections, N, async (s) => {
    const wav = path.join(B, 'voice', `${s.id}.wav`);
    const ins = s.lines.flatMap((j) => ['-i', j.clean]);
    const parts = s.lines.map((_, k) => k < s.lines.length - 1 ? `[${k}:a]apad=pad_dur=${GAP}[l${k}]` : `[${k}:a]anull[l${k}]`);
    await ff([...ins, '-filter_complex', `${parts.join(';')};${s.lines.map((_, k) => `[l${k}]`).join('')}concat=n=${s.lines.length}:v=0:a=1[a]`, '-map', '[a]', '-ar', '48000', '-ac', '1', wav]);
    let t = 0;
    s.lineTimes = s.lines.map((j) => { const r = [t, t + j.dur]; t += j.dur + GAP; return r; });
    s.voice = wav;
    s.vdur = await dur(wav);
  });
} else {
  await pool(sections, N, async (s) => {
    const aiff = path.join(B, 'voice', `${s.id}.aiff`);
    const wav = path.join(B, 'voice', `${s.id}.wav`);
    const text = s.ta.replace(/([.?!])\s+/g, '$1 [[slnc 220]] ');
    await run('say', ['-v', 'Vani', '-o', aiff, text]);
    await ff(['-i', aiff, '-ar', '48000', '-ac', '1', wav]);
    s.voice = wav;
    s.vdur = await dur(wav);
  });
}

// Footage: clips in src/footage-v2/ (current UI) replace the chapter's clip parts (cards stay).
// File names are compared without extension and without a leading chapter/part number
// ("07-capture.mp4", "B07_capture.mov", "F08-region.mp4" -> "capture", "region"), hyphens optional.
// A chapter's s.v2 lists name groups; the first matching name in each group gives one clip.
const V2 = path.join(VIDEO, 'src/footage-v2');
const v2files = fs.existsSync(V2) ? fs.readdirSync(V2).filter((f) => /\.(mp4|mov|webm|mkv)$/i.test(f)).sort() : [];
const slug = (t) => t.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
const bare = (f) => slug(f.replace(/\.[a-z0-9]+$/i, '')).replace(/^(?:[a-d]-?)?f?\d+[a-z]?-/, '');
const v2names = v2files.map((f) => [f, bare(f), bare(f).replace(/-/g, '')]);
const v2used = new Set();
for (const s of sections) {
  if (!s.label || s.card) continue;
  const groups = s.v2 || [[s.id, slug(s.label[1])]];
  const hits = [];
  for (const g of groups) {
    for (const k of g) {
      const hit = v2names.find(([f, b, nb]) => !v2used.has(f) && !hits.includes(f) && (b === k || nb === k.replace(/-/g, '')));
      if (hit) { hits.push(hit[0]); break; }
    }
  }
  if (!hits.length) { s.v2 = null; continue; }
  hits.forEach((f) => v2used.add(f));
  const at = Math.max(0, s.parts.findIndex((p) => !p.card));
  s.parts = [...s.parts.slice(0, at).filter((p) => p.card), ...hits.map((f) => ({ src: path.relative(DOCS, path.join(V2, f)), v2: true, from: s.v2cut?.[f]?.[0], to: s.v2cut?.[f]?.[1] })), ...s.parts.slice(at).filter((p) => p.card)];
  s.v2 = hits.join(', ');
}
const unusedV2 = v2files.filter((f) => !v2used.has(f));
if (unusedV2.length) console.log('footage-v2 files not matched to a chapter:', unusedV2.join(' '));
const usedV2 = sections.filter((s) => s.v2).length;
console.log(`voice: ${VOICE}; footage-v2 clips used: ${usedV2}/${sections.filter((s) => s.label).length}`);

// 2. Segments: footage fitted to the voice, on the background, with the label.
const MAXW = 1760, MAXH = 900, TOP = 150; // clip box under the label
async function partDur(p) {
  if (p.card || p.scroll) return p.dur;
  const d = await dur(path.join(DOCS, p.src));
  return (p.to ?? d) - (p.from ?? 0);
}
await pool(sections, N, async (s) => {
  const parts = s.card ? [{ card: s.card, dur: 1 }] : s.parts;
  const lens = await Promise.all(parts.map(partDur));
  const V = lens.reduce((a, b) => a + b, 0);
  const A = HEAD + s.vdur + TAIL;
  let speed = 1, D = A; // speed > 1 = faster
  if (!s.card) {
    // Visuals hold (last frame frozen) until the line ends; never slowed down. Long clips may be
    // sped up a little (at most 1.3x) and then run past the voice.
    if (V > A) { speed = Math.min(V / A, 1.3); D = Math.max(A, V / speed); }
  }
  s.dur = Math.round(D * FPS) / FPS;
  const args = ['-loop', '1', '-t', String(Math.max(s.dur, V) + 1), '-framerate', String(FPS), '-i', path.join(CARDS, 'bg.png')];
  const f = [s.card ? '[0:v]nullsink' : `[0:v]split=${parts.length}${parts.map((_, i) => `[bg${i}]`).join('')}`];
  parts.forEach((p, i) => {
    if (p.card) args.push('-loop', '1', '-t', String(s.card ? s.dur : p.dur), '-framerate', String(FPS), '-i', path.join(CARDS, `${p.card}.png`));
    else if (p.scroll) args.push('-loop', '1', '-t', String(p.dur), '-framerate', String(FPS), '-i', path.join(CARDS, `${p.scroll}.png`));
    else {
      if (p.from) args.push('-ss', String(p.from));
      if (p.to) args.push('-to', String(p.to));
      args.push('-i', path.join(DOCS, p.src));
    }
    const k = i + 1;
    let chain = `[${k}:v]`;
    if (p.crop) { const [x, y, w, h] = p.crop; chain += `crop=iw*${w}:ih*${h}:iw*${x}:ih*${y},`; }
    // scroll: a tall page image moved up with ease-in-out, holding 1 s at each end
    if (p.scroll) chain += `scale=1100:-2,crop=1100:${MAXH}:0:'(ih-oh)*(0.5-0.5*cos(PI*min(1,max(0,t-1)/${Math.max(1, p.dur - 2)})))',`;
    if (s.card) { f.push(`${chain}scale=1920:1080,setsar=1,fps=${FPS},format=yuv420p[q${i}]`); return; }
    const cap = p.card ? 10 : p.scroll ? 1 : 2.6;
    chain += `scale='min(${MAXW},iw*${cap})':'min(${MAXH},ih*${cap})':force_original_aspect_ratio=decrease:flags=lanczos,setsar=1,fps=${FPS},format=yuv420p[p${i}]`;
    f.push(chain);
    f.push(`[bg${i}][p${i}]overlay=(W-w)/2:${TOP}+(${MAXH}-h)/2:shortest=1,setsar=1,format=yuv420p[q${i}]`);
  });
  f.push(`${parts.map((_, i) => `[q${i}]`).join('')}concat=n=${parts.length}:v=1:a=0,setpts=PTS/${speed.toFixed(4)},tpad=stop_mode=clone:stop_duration=${s.dur + 1},trim=duration=${s.dur}[o]`);
  let last = '[o]';
  const ai = parts.length + 1;
  if (s.label) {
    args.push('-loop', '1', '-t', String(s.dur), '-i', path.join(CARDS, `label-${s.id}.png`));
    f.push(`[${ai}:v]format=rgba,fade=in:st=0:d=0.35:alpha=1[lb];${last}[lb]overlay=0:0[o2]`);
    last = '[o2]';
  }
  const vi = parts.length + 1 + (s.label ? 1 : 0);
  args.push('-i', s.voice);
  f.push(`${last}format=yuv420p[vout]`);
  f.push(`[${vi}:a]adelay=${Math.round(HEAD * 1000)},apad,atrim=duration=${s.dur}[aout]`);
  const seg = path.join(B, 'seg', `${String(sections.indexOf(s)).padStart(2, '0')}-${s.id}.mp4`);
  await ff([...args, '-filter_complex', f.join(';'), '-map', '[vout]', '-map', '[aout]', '-r', String(FPS),
    '-c:v', 'libx264', '-preset', PRESET, '-crf', '21', '-profile:v', 'high', '-pix_fmt', 'yuv420p',
    '-c:a', 'pcm_s16le', '-ar', '48000', '-ac', '1', '-t', String(s.dur), seg]);
  s.seg = seg;
  s.speed = speed;
});

// 3. Concat (video copied), voice track = concat of segment audio.
const list = path.join(B, 'list.txt');
fs.writeFileSync(list, sections.map((s) => `file '${s.seg}'`).join('\n'));
const joined = path.join(B, 'joined.mkv');
await ff(['-f', 'concat', '-safe', '0', '-i', list, '-c', 'copy', joined]);
const total = await dur(joined);

// 4. Music bed: a soft 16 s pad loop (Am - F - C - G), synthesized, then looped.
const loop = path.join(B, 'pad.wav');
const chord = (c) => `if(eq(${c},0),220,if(eq(${c},1),174.61,if(eq(${c},2),261.63,196)))`;
const third = (c) => `if(eq(${c},0),261.63,if(eq(${c},1),220,if(eq(${c},2),329.63,246.94)))`;
const fifth = (c) => `if(eq(${c},0),329.63,if(eq(${c},1),261.63,if(eq(${c},2),392,293.66)))`;
const c = 'mod(floor(t/4),4)';
const env = '(0.55-0.45*cos(2*PI*mod(t,4)/4))';
const expr = `${env}*(0.30*sin(2*PI*${chord(c)}*t)+0.22*sin(2*PI*${third(c)}*t)+0.20*sin(2*PI*${fifth(c)}*t)+0.10*sin(2*PI*${chord(c)}/2*t))`;
await ff(['-f', 'lavfi', '-i', `aevalsrc='${expr}':s=48000:d=16`, '-af', 'lowpass=f=1400,aecho=0.8:0.7:180|360:0.35|0.2,volume=0.6', '-ac', '2', loop]);

// 5. Mix: music -24 dB under the voice, ducked while speaking, fades; loudnorm -14 LUFS, TP -1.5.
await ff(['-i', joined, '-stream_loop', '-1', '-i', loop, '-filter_complex',
  `[0:a]aformat=channel_layouts=stereo,asplit=2[vo][sc];` +
  `[1:a]atrim=duration=${total},volume=-17dB,afade=t=in:d=2,afade=t=out:st=${Math.max(0, total - 4)}:d=4[mu];` +
  `[mu][sc]sidechaincompress=threshold=0.02:ratio=8:attack=20:release=400[duck];` +
  `[vo][duck]amix=inputs=2:normalize=0:duration=first,loudnorm=I=-14:TP=-1.5:LRA=11[a]`,
  '-map', '0:v', '-map', '[a]', '-c:v', 'copy', '-c:a', 'aac', '-b:a', '160k', '-ar', '48000', '-movflags', '+faststart', OUT]);

// 6. Subtitles (Latin Tanglish), max 2 lines × 42 chars, timed within each voice span.
const ts = (t) => { const ms = Math.round(t * 1000); const h = Math.floor(ms / 3600000), m = Math.floor(ms / 60000) % 60, s2 = Math.floor(ms / 1000) % 60; return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s2).padStart(2, '0')},${String(ms % 1000).padStart(3, '0')}`; };
function wrap(text) {
  const words = text.split(/\s+/); const lines = []; let cur = '';
  for (const w of words) { if ((cur + ' ' + w).trim().length > 42 && cur) { lines.push(cur); cur = w; } else cur = (cur + ' ' + w).trim(); }
  if (cur) lines.push(cur);
  const cues = [];
  for (let i = 0; i < lines.length; i += 2) cues.push(lines.slice(i, i + 2).join('\n'));
  return cues;
}
let t0 = 0, n = 1; const srt = []; const md = [];
for (const s of sections) {
  const lat = s.groups ? grouped(s.lat, s.groups) : sentences(s.lat);
  if (s.lineTimes && s.lineTimes.length === lat.length) {
    lat.forEach((sen, k) => {
      const [a, b] = s.lineTimes[k];
      const cues = wrap(sen);
      const chars = cues.reduce((x, c2) => x + c2.length, 0);
      let t = t0 + HEAD + a;
      for (const cue of cues) {
        const d = (b - a) * (cue.length / chars);
        srt.push(`${n++}\n${ts(t)} --> ${ts(Math.min(t + d + 0.15, t0 + s.dur) - 0.02)}\n${cue}\n`);
        t += d;
      }
    });
  } else {
    const cues = lat.flatMap(wrap);
    const chars = cues.reduce((a, c2) => a + c2.length, 0);
    let t = t0 + HEAD; const span = s.vdur;
    for (const cue of cues) {
      const d = span * (cue.length / chars);
      srt.push(`${n++}\n${ts(t)} --> ${ts(Math.min(t + d, t0 + s.dur) - 0.02)}\n${cue}\n`);
      t += d;
    }
  }
  s.start = t0;
  t0 += s.dur;
}
fs.writeFileSync(OUT.replace(/\.mp4$/, '.srt'), srt.join('\n'));

// 7. Script with timestamps (both forms) and the thumbnail.
const mmss = (t) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, '0')}`;
md.push('# Testmate QA Evidence: Tanglish walkthrough script', '',
  `Video: \`testmate-walkthrough-tanglish.mp4\` (${mmss(total)}), subtitles \`testmate-walkthrough-tanglish.srt\` (Latin Tanglish).`,
  VOICE === 'parler'
    ? `Voice: AI4Bharat Indic Parler-TTS (speaker ${SPEAKER}, run locally), one take per Tamil-script sentence; English words are spelt in Tamil script for it (src/tts/lexicon.json). Footage: the mock UI only (demo data)${usedV2 ? `, ${usedV2} chapters re-recorded from the current UI` : ''}. Rebuild: \`docs/video/build.sh\` (cached lines are reused; \`VOICE=vani\` for the old macOS voice).`
    : 'Voice: macOS `say -v Vani` (ta_IN), reading the Tamil-script lines. Footage: the mock UI only (demo data). Rebuild: `docs/video/build.sh`.', '',
  '## Chapters', '');
for (const s of sections) md.push(`- ${mmss(s.start)} ${s.label ? `${s.label[3] ? `${s.label[3]} · ` : ''}${s.label[0]} · ${s.label[1]}` : { hook: 'Hook: the finished report', problem: 'Intro: why Testmate', solution: 'Intro: the promise', roadmap: "Intro: what you'll see", mcp: 'Coming soon: AI apps (MCP)', benefits: 'Three benefits', recap: 'Recap: Setup → Run → Finish → Share', cta: 'Try it' }[s.id]}`);
md.push('', '## Script', '');
for (const s of sections) {
  md.push(`### ${mmss(s.start)} · ${s.label ? `${s.label[3] ? `${s.label[3]} · ` : ''}${s.label[0]} · ${s.label[1]}` : s.id}`, '', `**Tanglish (subtitles):** ${s.lat}`, '', `**Tamil script (voice):** ${s.ta}`, '');
}
fs.writeFileSync(path.join(VIDEO, 'walkthrough-script.md'), md.join('\n'));
fs.copyFileSync(path.join(CARDS, 'thumb.png'), path.join(VIDEO, 'testmate-walkthrough-tanglish-thumbnail.png'));
fs.writeFileSync(path.join(B, 'timeline.json'), JSON.stringify(sections.map((s) => ({ id: s.id, start: s.start, dur: s.dur, vdur: s.vdur, speed: s.speed, v2: s.v2, lines: s.lines?.map((j, k) => ({ key: j.key, at: s.lineTimes[k][0], dur: j.dur, ...j.stats })) })), null, 1));
console.log(`done ${mmss(total)} -> ${OUT}`);

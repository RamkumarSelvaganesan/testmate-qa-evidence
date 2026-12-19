#!/usr/bin/env python3
"""Generate narration lines with AI4Bharat Indic Parler-TTS (ai4bharat/indic-parler-tts).

Input: a JSON file of jobs [{"key", "text", "description", "seed", "out"}] written by build.mjs.
A job whose .wav and .json (stats) already exist is skipped, so builds reuse cached lines.
Each line is checked (length vs. text, silence ratio, clipping); a bad take is regenerated
with the next seed, up to --tries times, and the best take is kept.

Run with the isolated venv: ~/.venvs/indic-tts/bin/python gen.py jobs.json [--shard i/n]
"""
import argparse
import json
import os
import sys
import time

import numpy as np
import soundfile as sf
import torch
from parler_tts import ParlerTTSForConditionalGeneration
from transformers import AutoTokenizer

MODEL = "ai4bharat/indic-parler-tts"


def speech_chars(text):
    # letters incl. Tamil vowel signs and virama (not isalpha), without spaces and punctuation
    return sum(1 for c in text if not c.isspace() and c not in ".,!?:;'\"()-/")


def stats(audio, sr, text):
    a = np.asarray(audio, dtype=np.float32)
    dur = len(a) / sr
    win = int(sr * 0.02)
    n = max(1, len(a) // win)
    rms = np.sqrt(np.mean(a[: n * win].reshape(n, win) ** 2, axis=1) + 1e-12)
    db = 20 * np.log10(rms + 1e-9)
    ref = np.percentile(db, 95)
    silent = db < ref - 35
    # longest silent run inside the speech (ignores lead/trail silence)
    idx = np.where(~silent)[0]
    inner_gap = 0.0
    if len(idx):
        core = silent[idx[0] : idx[-1] + 1]
        run = best = 0
        for s in core:
            run = run + 1 if s else 0
            best = max(best, run)
        inner_gap = best * 0.02
    speech = (idx[-1] - idx[0] + 1) * 0.02 if len(idx) else 0.0
    chars = speech_chars(text)
    return {
        "dur": round(dur, 3),
        "speech": round(speech, 3),
        "silence_ratio": round(float(silent.mean()), 3),
        "inner_gap": round(inner_gap, 3),
        "peak": round(float(np.max(np.abs(a))) if len(a) else 0.0, 4),
        "clip_frac": round(float(np.mean(np.abs(a) > 0.99)) if len(a) else 0.0, 5),
        "chars_per_s": round(chars / speech, 2) if speech else 0.0,
    }


def bad(st, text):
    chars = speech_chars(text)
    reasons = []
    if st["speech"] < 0.4:
        reasons.append("no speech")
    if st["chars_per_s"] and (st["chars_per_s"] < 8 or st["chars_per_s"] > 30):
        reasons.append(f"rate {st['chars_per_s']}")
    if st["inner_gap"] > 1.2:
        reasons.append(f"gap {st['inner_gap']}s")
    if st["clip_frac"] > 0.001:
        reasons.append("clipping")
    if st["dur"] > max(4.0, chars / 6):
        reasons.append("too long (runaway)")
    return reasons


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("jobs")
    ap.add_argument("--shard", default="0/1")
    ap.add_argument("--tries", type=int, default=3)
    ap.add_argument("--device", default=os.environ.get("TTS_DEVICE", "auto"))
    args = ap.parse_args()
    i, n = map(int, args.shard.split("/"))
    jobs = json.load(open(args.jobs))[i::n]
    todo = [j for j in jobs if not (os.path.exists(j["out"]) and os.path.exists(j["out"] + ".json"))]
    if not todo:
        return
    dev = args.device
    if dev == "auto":
        # MPS fails in the DAC audio decoder ("Output channels > 65536 not supported"), so CPU.
        dev = "cpu"
    torch.set_num_threads(max(1, (os.cpu_count() or 4) // n))
    t0 = time.time()
    model = ParlerTTSForConditionalGeneration.from_pretrained(MODEL).to(dev)
    tok = AutoTokenizer.from_pretrained(MODEL)
    dtok = AutoTokenizer.from_pretrained(model.config.text_encoder._name_or_path)
    sr = model.config.sampling_rate
    print(f"[shard {i}/{n}] model on {dev} in {time.time() - t0:.1f}s, {len(todo)} lines", flush=True)
    for j in todo:
        best = None
        for k in range(args.tries):
            seed = j["seed"] + 1000 * k
            torch.manual_seed(seed)
            d = dtok(j["description"], return_tensors="pt").to(dev)
            p = tok(j["text"], return_tensors="pt").to(dev)
            t1 = time.time()
            with torch.no_grad():
                gen = model.generate(input_ids=d.input_ids, attention_mask=d.attention_mask,
                                     prompt_input_ids=p.input_ids, prompt_attention_mask=p.attention_mask)
            audio = gen.cpu().numpy().squeeze()
            st = stats(audio, sr, j["text"])
            st.update(seed=seed, gen_s=round(time.time() - t1, 1), device=dev)
            st["issues"] = bad(st, j["text"])
            if best is None or len(st["issues"]) < len(best[1]["issues"]):
                best = (audio, st)
            if not st["issues"]:
                break
            print(f"  retry {j['key']}: {st['issues']}", flush=True)
        audio, st = best
        st["takes"] = k + 1
        os.makedirs(os.path.dirname(j["out"]), exist_ok=True)
        sf.write(j["out"], audio, sr)
        json.dump(st, open(j["out"] + ".json", "w"))
        print(f"  {j['key']}: {st['dur']}s gen {st['gen_s']}s {st['issues'] or 'ok'}", flush=True)


if __name__ == "__main__":
    sys.exit(main())

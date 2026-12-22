#!/usr/bin/env python3
"""Says lines in Chatterbox's voice, for video.py's --chatterbox.

    chatterbox_say.py --prompt voice.wav --out <dir> < lines.jsonl

Each line of standard input is a JSON string, a line to say. Each is said
into <dir>/<key>.wav, its key the sha1 of the prompt's name and the line, so
a line said before is not said again, and video.py finds it by the same key.
The seed comes from the key too, so the same line is said the same way each
time. --prompt is a recording of the voice Chatterbox copies.

Chatterbox (resemble-ai/chatterbox, MIT) runs in its own environment, with
torch, not video.py's (see Videos of a play-test in docs/DEVELOPERS.md).
"""
import argparse
import hashlib
import json
import sys
from pathlib import Path

import torch
import torchaudio
from chatterbox.tts import ChatterboxTTS


def key(prompt, text):
    return hashlib.sha1(f"{Path(prompt).name}\n{text}".encode()).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--prompt", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--device", default="cpu")
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    texts = [json.loads(line) for line in sys.stdin if line.strip()]
    todo = [t for t in dict.fromkeys(texts) if t.strip() and not (a.out / f"{key(a.prompt, t)}.wav").exists()]
    if not todo:
        return
    model = ChatterboxTTS.from_pretrained(device=a.device)
    for n, text in enumerate(todo, 1):
        k = key(a.prompt, text)
        torch.manual_seed(int(k[:8], 16))
        wav = model.generate(text, audio_prompt_path=str(a.prompt))
        torchaudio.save(str(a.out / f"{k}.wav"), wav, model.sr)
        print(f"said {n}/{len(todo)}: {text[:70]}", flush=True)


if __name__ == "__main__":
    main()

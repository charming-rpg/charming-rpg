#!/usr/bin/env python3
"""Makes a narrated video of a play-test from what pw.mjs recorded.

    video.py <dir> [--out video.mp4] [--hold 1.2] [--dwell 3] [--voice bf_emma]
             [--title title.png --title-say "..."] [--end end.png --end-say "..."]

<dir> is a recording, made by `pw.mjs <who> record start <dir>` and `record
stop`: its pictures (frames/ and frames.jsonl, each with the time it came)
and the lines `pw.mjs <who> narrate` said (narration.jsonl). The browser sends
a picture only when the screen changes, so the video is a time-lapse: each
picture is shown for as long as it was on the screen, but never longer than
--hold seconds, so a play-tester's minutes of thought take none, nor do
pictures in which nothing happens but a text cursor blinking. Each line is
spoken from the picture on the screen as it was said, and is over before the
screen changes, with --read seconds after it to look: where the pictures it
covers are shorter, the last before anything is changed (a fortieth of the
screen since the line began, as a click on a step or a choice does) waits for
it. A screen with no line (until a twelfth of it changes, as a scroll does) is
shown for --dwell at least, to be read.

cut.jsonl in <dir>, if there is one, leaves pictures out: each line
`{"from": 4, "to": 5}`, e.g. a sign-in form, which says nothing and shows an
address.

highlights.jsonl in <dir>, if there is one, points at something on the screen:
each line `{"from": 531, "to": 555, "box": [x0, y0, x1, y1], "say": "..."}`,
picture numbers as frames/ names them and a box in the screen's pixels. The
pictures from `from` to `to` dim all but the box, which is ringed, and `say`
is spoken from `from`, `to` waiting for it.

--title and --end are pictures shown first and last (a title, and the
licences' attributions, which a video showing a game's content must carry),
the title for at least five seconds and the end for --end-hold (twelve), or
as long as what is said over it.

The voice is Kokoro (hexgrad/Kokoro-82M, Apache-2.0), run by kokoro-onnx, and
the video is put together by the ffmpeg of imageio-ffmpeg; neither is the
project's, so this runs in the environment which has them, with its model
files beside it (see Videos of a play-test in docs/DEVELOPERS.md):

    <environment>/bin/python -I scripts/playtest/video.py <dir> --models <models dir>

--chatterbox, the Python of an environment which has Chatterbox
(resemble-ai/chatterbox, MIT), says the lines in its voice instead, copying
the voice recorded in --prompt, by chatterbox_say.py beside this; what it
says is kept in <dir>/said/, so a line is said once however often the video
is made.
"""
import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

import imageio_ffmpeg
import numpy as np
import soundfile
from kokoro_onnx import Kokoro
from PIL import Image, ImageDraw

FPS = 30
GAP = 0.4  # seconds of quiet after each line
SIZE = (1920, 1080)
MOVED = 0.08  # the share of the screen changed which makes a new screen, as a scroll does
STILL = 0.002  # the share changed which is nothing happening, as a text cursor's blink
STIRRED = 0.025  # the share changed since a line began which ends it: a new step can change a twentieth
RING = (212, 160, 23)  # a highlight's ring, amber, seen on the page's cream and teal alike


def thumb(path):
    return np.asarray(Image.open(path).convert("L").resize((96, 54))).astype(np.int16)


def highlight(src, dst, box):
    im = Image.open(src).convert("RGB")
    x0, y0, x1, y1 = box
    dim = Image.blend(im, Image.new("RGB", im.size, (0, 0, 0)), 0.55)
    dim.paste(im.crop((x0, y0, x1, y1)), (x0, y0))
    ImageDraw.Draw(dim).rounded_rectangle((x0 - 8, y0 - 8, x1 + 8, y1 + 8), radius=10, outline=RING, width=6)
    dim.save(dst, quality=90)


def read_lines(path):
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("dir", type=Path)
    ap.add_argument("--out", type=Path)
    ap.add_argument("--hold", type=float, default=1.2, help="seconds a picture is shown at most, as a play-tester thinks")
    ap.add_argument("--dwell", type=float, default=3.0, help="seconds a screen with no line is shown at least, to be read")
    ap.add_argument("--read", type=float, default=1.5, help="seconds a screen stays after its line, to look at it")
    ap.add_argument("--voice", default="bf_emma")
    ap.add_argument("--lang", default="en-gb")
    ap.add_argument("--speed", type=float, default=1.0)
    ap.add_argument("--models", type=Path, default=Path("video/models"), help="the voice's model files")
    ap.add_argument("--chatterbox", type=Path, help="the Python which has Chatterbox, to speak in its voice")
    ap.add_argument("--prompt", type=Path, help="the voice Chatterbox copies; prompt-emma.wav in --models by default")
    ap.add_argument("--title", type=Path)
    ap.add_argument("--title-say", default="")
    ap.add_argument("--end", type=Path)
    ap.add_argument("--end-say", default="")
    ap.add_argument("--end-hold", type=float, default=12.0, help="seconds the end is shown at least, to read it")
    a = ap.parse_args()
    if a.prompt is None:
        a.prompt = a.models / "prompt-emma.wav"
    out = a.out or a.dir / "video.mp4"

    cut = {n for c in read_lines(a.dir / "cut.jsonl") for n in range(c["from"], c["to"] + 1)}
    frames = sorted((f for f in read_lines(a.dir / "frames.jsonl") if f["n"] not in cut), key=lambda f: f["t"])
    if not frames:
        sys.exit(f"{a.dir} has no pictures: was it recorded with pw.mjs record start?")
    lines = sorted(read_lines(a.dir / "narration.jsonl"), key=lambda line: line["t"])
    voice = None if a.chatterbox else Kokoro(str(a.models / "kokoro-v1.0.onnx"), str(a.models / "voices-v1.0.bin"))
    rate = 24000
    said = a.dir / "said"

    def said_as(text):
        # chatterbox_say.py's key, the prompt's name and the line
        key = hashlib.sha1(f"{a.prompt.name}\n{text}".encode()).hexdigest()
        return said / f"{key}.wav"

    def say_all(texts):
        if a.chatterbox:
            sayer = Path(__file__).with_name("chatterbox_say.py")
            given = "".join(json.dumps(t) + "\n" for t in texts)
            subprocess.run([str(a.chatterbox), "-I", str(sayer), "--prompt", str(a.prompt), "--out", str(said)], input=given, text=True, check=True)

    def speak(text):
        if not text.strip():
            return np.zeros(0, dtype=np.float32)
        if a.chatterbox:
            samples, r = soundfile.read(said_as(text), dtype="float32")
            if samples.ndim > 1:
                samples = samples.mean(axis=1)
        else:
            samples, r = voice.create(text, voice=a.voice, speed=a.speed, lang=a.lang)
        assert r == rate
        return samples.astype(np.float32)

    # How long each picture is shown: as long as it was, held to --hold
    real = [(frames[i + 1]["t"] - f["t"]) / 1000 if i + 1 < len(frames) else a.hold for i, f in enumerate(frames)]
    shown = [min(max(gap, 1 / FPS), a.hold) for gap in real]

    picture = [(a.dir / "frames" / f"{f['n']:06d}.jpg").resolve() for f in frames]
    index = {f["n"]: i for i, f in enumerate(frames)}

    # What is pointed at: its pictures dimmed but for the box, and its line
    # said until its last picture
    lit = a.dir / "highlit"
    until = {}
    starts = {}
    for h in read_lines(a.dir / "highlights.jsonl"):
        first, last = index[h["from"]], index[h["to"]]
        lit.mkdir(exist_ok=True)
        for i in range(first, last + 1):
            dst = lit / picture[i].name
            highlight(picture[i], dst, h["box"])
            picture[i] = dst.resolve()
        if h.get("say"):
            starts.setdefault(first, []).append(h["say"])
            until[first] = last + 1

    thumbs = [thumb(p) for p in picture]

    def moved(i, j, share=MOVED):
        return (abs(thumbs[i] - thumbs[j]) > 24).mean() > share

    # Pictures in which nothing happens but a text cursor blinking are one
    # moment of thought, held to --hold as one picture is
    begun = 0
    for i in range(1, len(frames) + 1):
        if i < len(frames) and not moved(begun, i, STILL):
            continue
        total = sum(shown[begun:i])
        if i - begun > 1 and total > a.hold:
            for j in range(begun, i):
                shown[j] *= a.hold / total
        begun = i

    # Each line from the picture on the screen as it was said; lines on one
    # picture are said together
    for line in lines:
        at = max((i for i, f in enumerate(frames) if f["t"] <= line["t"]), default=0)
        starts.setdefault(at, []).append(line["text"])
    marks = sorted(starts)

    # Each screen the browser rested on with nothing said is shown for
    # --dwell at least, to be read: a screen is the pictures until a tenth of
    # it has changed, and it waits on the one it rested on longest, so a
    # scroll's pictures between two screens still pass as quickly as they came
    begun = 0
    for i in range(1, len(frames) + 1):
        if i < len(frames) and not moved(begun, i):
            continue
        rested = max(range(begun, i), key=lambda j: real[j])
        spoken = any(begun <= at < i for at in marks)
        if not spoken and real[rested] >= 0.5 and sum(shown[begun:i]) < a.dwell:
            shown[rested] += a.dwell - sum(shown[begun:i])
        begun = i
    say_all([" ".join(starts[at]) for at in marks] + [a.title_say, a.end_say])
    clips = {}
    for k, at in enumerate(marks):
        text = " ".join(starts[at])
        clip = speak(text)
        clips[at] = clip
        end = marks[k + 1] if k + 1 < len(marks) else len(frames)
        if at in until:
            end = min(end, until[at])
        else:
            # over before the screen moves on from what it says
            end = next((i for i in range(at + 1, end) if moved(at, i, STIRRED)), end)
        covered = sum(shown[at:end])
        need = len(clip) / rate + GAP + a.read
        if need > covered:
            shown[end - 1] += need - covered
        print(f"line {k + 1}/{len(marks)}: {len(clip) / rate:.1f}s, {text[:70]}")

    # The pictures, cards first and last, as ffmpeg's concat list
    entries = []
    audio = []
    t = 0.0

    def card(path, say, least=5.0):
        nonlocal t
        clip = speak(say)
        length = max(least, len(clip) / rate + 1.5)
        # ffmpeg's concat takes one kind of picture throughout, the frames' JPEG
        jpeg = a.dir / f"card-{path.stem}.jpg"
        subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), "-y", "-loglevel", "error", "-i", str(path), "-q:v", "2", str(jpeg)], check=True)
        entries.append((jpeg.resolve(), length))
        audio.append((t + 0.5, clip))
        t += length

    if a.title:
        card(a.title, a.title_say)
    for i in range(len(frames)):
        if i in clips:
            audio.append((t, clips[i]))
        entries.append((picture[i], shown[i]))
        t += shown[i]
    if a.end:
        card(a.end, a.end_say, a.end_hold)

    listing = a.dir / "concat.txt"
    with listing.open("w") as w:
        for path, length in entries:
            w.write(f"file '{path}'\nduration {length:.4f}\n")
        w.write(f"file '{entries[-1][0]}'\n")  # the last is said twice, or its duration is lost
    sound = np.zeros(int((t + 1) * rate), dtype=np.float32)
    for at, clip in audio:
        s = int(at * rate)
        sound[s : s + len(clip)] += clip
    wav = a.dir / "narration.wav"
    soundfile.write(wav, np.clip(sound, -1, 1), rate)

    w, h = SIZE
    fit = f"scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=white,fps={FPS},format=yuv420p"
    cmd = [
        imageio_ffmpeg.get_ffmpeg_exe(), "-y", "-loglevel", "error",
        "-f", "concat", "-safe", "0", "-i", str(listing), "-i", str(wav),
        "-vf", fit, "-c:v", "libx264", "-crf", "20", "-preset", "medium",
        "-c:a", "aac", "-b:a", "128k", "-shortest", "-movflags", "+faststart", str(out),
    ]  # fmt: skip
    subprocess.run(cmd, check=True)
    print(f"{out}: {t / 60:.1f} minutes from {len(frames)} pictures and {len(marks)} lines")


if __name__ == "__main__":
    main()

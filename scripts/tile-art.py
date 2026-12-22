#!/usr/bin/env python3
"""Makes a tile set's grounds with a local ComfyUI and MOSS Image.

    scripts/tile-art.py make  content/tilesets/desert [ground ...]
    scripts/tile-art.py sheet content/tilesets/desert
    scripts/tile-art.py keep  content/tilesets/desert
    scripts/tile-art.py small content/tilesets/desert

A set's `art/prompts.json` has a `style`, a `negative`, and `grounds`, each
with a `subject`, its `seeds`, and `keep`, the seeds chosen; and `walls`, if
it has any, the pictures its walls are drawn with, made as grounds are. Its pictures
are seamless: at each step the picture is rolled by an offset worked out
from the step, and rolled back, so the edge where it wraps is healed as any
other part is; it is decoded padded with itself, so the decoder sees across
the wrap too. This needs scripts/comfyui/seamless_roll.py copied into
ComfyUI's custom_nodes (see docs/STUDY_TILESETS.md).

`make` writes each seed's picture to the set's `.art/`, which git and Docker
ignore, with its measures in `.art/measures.json`: `wrap`, the mean step
across the wrap over the mean step inside (near 1 is seamless), and `patchy`,
how much the picture's big blocks differ, which shows as a repeat; and, with
Ollama running, a local vision model's marks (`--no-grade` to leave them
out). `sheet` draws every seed repeated 2 by 2, with its measures, to choose
from. `keep` writes the seeds in each ground's `keep` as `<ground>.webp`,
`<ground>_2.webp` and so on, beside `tileset.charmrpg`. A ground with
`match`, e.g. `{"to": "grassland", "amount": 0.6}`, has its mean colour moved
that far towards the first kept picture of `to` as it is kept, in Lab, its
detail untouched: overland's trails, which sit among grassland, so they mark
the road without a band of another green. `keep` then writes each ground
picture's small copy, as `small` does: the picture 256 pixels a side in
`small/`, named as it is, which the page draws where a picture is small,
as the workshop's pictures of a design's maps are (see Tile sets in
DSL.md).

ComfyUI is expected at http://127.0.0.1:8199, as scripts/card-art.py expects
it. Run with ComfyUI's Python, which has NumPy and Pillow.
"""
import base64
import io
import json
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

SERVER = "http://127.0.0.1:8199"
OLLAMA = "http://127.0.0.1:11434"
VISION = "qwen3-vl:30b-a3b-instruct"
SIZE = 1024
SMALL = 256


def workflow(prompt, negative, seed, name):
    return {
        "1": {"class_type": "UNETLoader", "inputs": {
            "unet_name": "moss_image_sft_int8_convrot.safetensors", "weight_dtype": "default"}},
        "2": {"class_type": "CLIPLoader", "inputs": {
            "clip_name": "qwen3.5_9b_int8_convrot.safetensors", "type": "moss_image",
            "device": "default"}},
        "3": {"class_type": "VAELoader", "inputs": {"vae_name": "flux2-vae.safetensors"}},
        "4": {"class_type": "CLIPTextEncode", "inputs": {"text": prompt, "clip": ["2", 0]}},
        "5": {"class_type": "CLIPTextEncode", "inputs": {"text": negative, "clip": ["2", 0]}},
        "6": {"class_type": "EmptyFlux2LatentImage", "inputs": {
            "width": SIZE, "height": SIZE, "batch_size": 1}},
        # No ModelSamplingSD3: MOSS Image keeps its own sampling
        "13": {"class_type": "SkipLayerGuidanceDiTSimple", "inputs": {
            "double_layers": "", "single_layers": "22", "start_percent": 0, "end_percent": 1,
            "model": ["1", 0]}},
        "14": {"class_type": "RollingSeamless", "inputs": {"model": ["13", 0]}},
        "16": {"class_type": "KSampler", "inputs": {
            "seed": seed, "steps": 25, "cfg": 3, "sampler_name": "euler",
            "scheduler": "sgm_uniform", "denoise": 1, "model": ["14", 0],
            "positive": ["4", 0], "negative": ["5", 0], "latent_image": ["6", 0]}},
        "17": {"class_type": "VAEDecodeCircular", "inputs": {
            "samples": ["16", 0], "vae": ["3", 0], "pad": 8}},
        "18": {"class_type": "SaveImage", "inputs": {"filename_prefix": name,
                                                      "images": ["17", 0]}},
    }


def call(path, body=None):
    data = None if body is None else json.dumps(body).encode()
    with urllib.request.urlopen(urllib.request.Request(f"{SERVER}{path}", data=data),
                                timeout=60) as answer:
        return json.load(answer)


def run(nodes):
    queued = call("/prompt", {"prompt": nodes})
    while True:
        history = call(f"/history/{queued['prompt_id']}")
        if queued["prompt_id"] in history:
            entry = history[queued["prompt_id"]]
            if entry["status"]["status_str"] != "success":
                raise SystemExit(json.dumps(entry["status"], indent=1))
            image = next(iter(entry["outputs"].values()))["images"][0]
            with urllib.request.urlopen(f"{SERVER}/view?{urllib.parse.urlencode(image)}") as answer:
                return Image.open(io.BytesIO(answer.read())).convert("RGB")
        time.sleep(1)


def wrap(picture):
    """The mean step across the wrap, over the mean step inside."""
    a = np.asarray(picture, dtype=np.int32)
    inside = np.abs(np.diff(a, axis=1)).mean() + np.abs(np.diff(a, axis=0)).mean()
    across = np.abs(a[:, 0] - a[:, -1]).mean() + np.abs(a[0] - a[-1]).mean()
    return round(float(across / inside), 2)


def patchy(picture):
    """How much 4 by 4 blocks differ in brightness, over how much pixels do."""
    grey = np.asarray(picture.convert("L"), dtype=np.float64)
    blocks = grey.reshape(4, SIZE // 4, 4, SIZE // 4).mean(axis=(1, 3))
    return round(float(blocks.std() / grey.std()), 2)


GRADE = """This picture is one texture repeated 2 by 2, meant as a ground texture for a
top-down tabletop battle map. It should show: {subject}.
Answer only with JSON: {{"top_down": 0-10 (10 = straight down, no perspective, no horizon),
"clean": 0-10 (10 = no text, watermark, border, frame, grid lines, people, animals or buildings),
"matches_subject": 0-10, "problems": "one short sentence"}}"""


def grade(picture, subject):
    small = picture.resize((384, 384), Image.LANCZOS)
    sheet = Image.new("RGB", (768, 768))
    for x in (0, 384):
        for y in (0, 384):
            sheet.paste(small, (x, y))
    buffer = io.BytesIO()
    sheet.save(buffer, "PNG")
    body = {"model": VISION, "stream": False, "format": "json",
            "options": {"temperature": 0, "seed": 1},
            "messages": [{"role": "user", "content": GRADE.format(subject=subject),
                          "images": [base64.b64encode(buffer.getvalue()).decode()]}]}
    request = urllib.request.Request(f"{OLLAMA}/api/chat", data=json.dumps(body).encode())
    with urllib.request.urlopen(request, timeout=600) as answer:
        return json.loads(json.load(answer)["message"]["content"])


def load(folder):
    table = json.loads((folder / "art" / "prompts.json").read_text())
    # A wall's picture is made, measured and kept as a ground's is
    table["grounds"] = {**table["grounds"], **table.get("walls", {})}
    return table


def make(folder, names, grading):
    table = load(folder)
    work = folder / ".art"
    work.mkdir(exist_ok=True)
    measures_file = work / "measures.json"
    measures = json.loads(measures_file.read_text()) if measures_file.exists() else {}
    for name in names or list(table["grounds"]):
        ground = table["grounds"][name]
        for seed in ground["seeds"]:
            started = time.time()
            prompt = f"{ground['subject']}. {table['style']}"
            picture = run(workflow(prompt, table["negative"], seed, f"tile_{folder.name}_{name}"))
            picture.save(work / f"{name}_{seed}.png")
            measure = {"wrap": wrap(picture), "patchy": patchy(picture)}
            if grading:
                measure["grade"] = grade(picture, ground["subject"])
            measures[f"{name}_{seed}"] = measure
            measures_file.write_text(json.dumps(measures, indent=1, sort_keys=True) + "\n")
            print(f"{name} {seed}: {time.time() - started:.0f}s {json.dumps(measure)}", flush=True)


def sheet(folder):
    table = load(folder)
    work = folder / ".art"
    measures = json.loads((work / "measures.json").read_text())
    rows = [(name, seed) for name, ground in table["grounds"].items() for seed in ground["seeds"]
            if (work / f"{name}_{seed}.png").exists()]
    cell, columns = 192, 4
    picture = Image.new("RGB", (cell * 2 * columns, (cell * 2 + 30) * -(-len(rows) // columns)),
                        "white")
    pen = ImageDraw.Draw(picture)
    for i, (name, seed) in enumerate(rows):
        small = Image.open(work / f"{name}_{seed}.png").resize((cell, cell), Image.LANCZOS)
        x, y = (i % columns) * cell * 2, (i // columns) * (cell * 2 + 30)
        for dx in (0, cell):
            for dy in (0, cell):
                picture.paste(small, (x + dx, y + 30 + dy))
        m = measures.get(f"{name}_{seed}", {})
        marks = m.get("grade", {})
        pen.text((x + 4, y + 2), f"{name} {seed}  wrap {m.get('wrap')}  patchy {m.get('patchy')}",
                 fill="black")
        pen.text((x + 4, y + 15), f"top {marks.get('top_down')} clean {marks.get('clean')} "
                 f"subject {marks.get('matches_subject')}", fill="black")
    picture.save(work / "sheet.png")
    print(work / "sheet.png")


def lab_of(picture):
    """Pillow's Lab, with its a and b channels read as the signed bytes they are."""
    raw = np.asarray(picture.convert("RGB").convert("LAB"))
    lab = raw.astype(np.float64)
    lab[..., 1:] = raw[..., 1:].view(np.int8)
    return lab


def matched(picture, towards, amount):
    """The picture with its mean colour moved `amount` of the way to another's."""
    lab = lab_of(picture)
    moved = lab + (lab_of(towards).mean(axis=(0, 1)) - lab.mean(axis=(0, 1))) * amount
    moved[..., 0] = np.clip(moved[..., 0], 0, 255)
    moved[..., 1:] = np.clip(moved[..., 1:], -128, 127)
    raw = np.rint(moved).astype(np.int16)
    raw[..., 1:] = raw[..., 1:] & 255
    return Image.fromarray(raw.astype(np.uint8), "LAB").convert("RGB")


def keep(folder):
    table = load(folder)
    for name, ground in table["grounds"].items():
        for i, seed in enumerate(ground.get("keep", [])):
            target = folder / (f"{name}.webp" if i == 0 else f"{name}_{i + 1}.webp")
            picture = Image.open(folder / ".art" / f"{name}_{seed}.png").convert("RGB")
            if "match" in ground:
                to = ground["match"]["to"]
                towards = Image.open(folder / ".art" / f"{to}_{table['grounds'][to]['keep'][0]}.png")
                picture = matched(picture, towards, ground["match"]["amount"])
            picture.save(target, "WEBP", quality=75, method=6)
            print(target, target.stat().st_size)


def small(folder):
    """Each ground picture's small copy, from the picture kept."""
    table = json.loads((folder / "art" / "prompts.json").read_text())
    (folder / "small").mkdir(exist_ok=True)
    for name, ground in table["grounds"].items():
        for i in range(len(ground.get("keep", []))):
            file = f"{name}.webp" if i == 0 else f"{name}_{i + 1}.webp"
            target = folder / "small" / file
            picture = Image.open(folder / file).convert("RGB")
            picture.resize((SMALL, SMALL), Image.LANCZOS).save(target, "WEBP", quality=80,
                                                                 method=6)
            print(target, target.stat().st_size)


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in ("make", "sheet", "keep", "small"):
        raise SystemExit(__doc__)
    folder = Path(sys.argv[2])
    rest = [a for a in sys.argv[3:] if a != "--no-grade"]
    if sys.argv[1] == "make":
        make(folder, rest, "--no-grade" not in sys.argv)
    elif sys.argv[1] == "sheet":
        sheet(folder)
    elif sys.argv[1] == "small":
        small(folder)
    else:
        keep(folder)
        small(folder)


if __name__ == "__main__":
    main()

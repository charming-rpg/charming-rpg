"""Feasibility test: seamless top-down terrain tiles from MOSS Image.

Pass 1 makes a texture. Pass 2 rolls it by half, so its edges meet in a cross
through the middle, and inpaints that cross, so the edges of the result are
the first picture's continuous middle: a tile which repeats without a seam.
"""
import io
import json
import sys
import time
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

import numpy as np
from PIL import Image

SERVER = "http://127.0.0.1:8199"
OUT = Path(__file__).parent / "out"
SIZE = 1024
STYLE = ("Seen straight down from directly above, orthographic, flat even daylight, "
         "a hand-painted tabletop battle map texture, fills the whole frame edge to edge, "
         "uniform density, no horizon, no sky, no border, no text, no grid lines")
NEGATIVE = ("perspective, horizon, sky, vignette, border, frame, text, letters, watermark, "
            "grid, people, creatures, buildings, isometric, 3d render")


def loaders():
    return {
        "1": {"class_type": "UNETLoader", "inputs": {
            "unet_name": "moss_image_sft_int8_convrot.safetensors", "weight_dtype": "default"}},
        "2": {"class_type": "CLIPLoader", "inputs": {
            "clip_name": "qwen3.5_9b_int8_convrot.safetensors", "type": "moss_image",
            "device": "default"}},
        "3": {"class_type": "VAELoader", "inputs": {"vae_name": "flux2-vae.safetensors"}},
        "13": {"class_type": "SkipLayerGuidanceDiTSimple", "inputs": {
            "double_layers": "", "single_layers": "22", "start_percent": 0, "end_percent": 1,
            "model": ["1", 0]}},
    }


def sampler(seed, denoise, latent):
    return {"class_type": "KSampler", "inputs": {
        "seed": seed, "steps": 25, "cfg": 3, "sampler_name": "euler",
        "scheduler": "sgm_uniform", "denoise": denoise, "model": ["13", 0],
        "positive": ["4", 0], "negative": ["5", 0], "latent_image": latent}}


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
            query = urllib.parse.urlencode(image)
            with urllib.request.urlopen(f"{SERVER}/view?{query}") as answer:
                return Image.open(io.BytesIO(answer.read())).convert("RGB")
        time.sleep(1)


def upload(image, name):
    buffer = io.BytesIO()
    image.save(buffer, "PNG")
    boundary = uuid.uuid4().hex
    body = (f"--{boundary}\r\nContent-Disposition: form-data; name=\"image\"; "
            f"filename=\"{name}\"\r\nContent-Type: image/png\r\n\r\n").encode() + \
        buffer.getvalue() + f"\r\n--{boundary}--\r\n".encode()
    request = urllib.request.Request(f"{SERVER}/upload/image", data=body, headers={
        "Content-Type": f"multipart/form-data; boundary={boundary}"})
    with urllib.request.urlopen(request) as answer:
        return json.load(answer)["name"]


def seam_error(a):
    """Mean step across the wrap, against the mean step inside the picture."""
    a = np.asarray(a, dtype=np.int32)
    inside = np.abs(np.diff(a, axis=1)).mean() + np.abs(np.diff(a, axis=0)).mean()
    wrap = np.abs(a[:, 0] - a[:, -1]).mean() + np.abs(a[0] - a[-1]).mean()
    return wrap / inside


def tile(name, subject, seed):
    prompt = f"{subject}. {STYLE}"
    first = loaders() | {
        "4": {"class_type": "CLIPTextEncode", "inputs": {"text": prompt, "clip": ["2", 0]}},
        "5": {"class_type": "CLIPTextEncode", "inputs": {"text": NEGATIVE, "clip": ["2", 0]}},
        "6": {"class_type": "EmptyFlux2LatentImage", "inputs": {
            "width": SIZE, "height": SIZE, "batch_size": 1}},
        "16": sampler(seed, 1, ["6", 0]),
        "17": {"class_type": "VAEDecode", "inputs": {"samples": ["16", 0], "vae": ["3", 0]}},
        "18": {"class_type": "SaveImage", "inputs": {"filename_prefix": f"tile_{name}_a",
                                                      "images": ["17", 0]}},
    }
    started = time.time()
    raw = run(first)
    raw.save(OUT / f"{name}_raw.png")
    rolled = Image.fromarray(np.roll(np.asarray(raw), (SIZE // 2, SIZE // 2), axis=(0, 1)))
    # The cross to paint again, with soft edges, white where it is remade
    band = SIZE // 8
    mask = np.zeros((SIZE, SIZE), dtype=np.float32)
    ramp = np.clip(1 - np.abs(np.arange(SIZE) - SIZE / 2) / band, 0, 1) ** 0.7
    mask = np.maximum(ramp[None, :], ramp[:, None])
    Image.fromarray((mask * 255).astype(np.uint8)).save(OUT / "mask.png")
    rolled_name = upload(rolled, f"tile_{name}_rolled.png")
    mask_name = upload(Image.fromarray((mask * 255).astype(np.uint8)).convert("RGB"),
                       f"tile_{name}_mask.png")
    second = loaders() | {
        "4": first["4"], "5": first["5"],
        "30": {"class_type": "LoadImage", "inputs": {"image": rolled_name}},
        "31": {"class_type": "LoadImageMask", "inputs": {"image": mask_name, "channel": "red"}},
        "32": {"class_type": "VAEEncode", "inputs": {"pixels": ["30", 0], "vae": ["3", 0]}},
        "33": {"class_type": "SetLatentNoiseMask", "inputs": {"samples": ["32", 0],
                                                              "mask": ["31", 0]}},
        "16": sampler(seed + 1, 0.8, ["33", 0]),
        "17": {"class_type": "VAEDecode", "inputs": {"samples": ["16", 0], "vae": ["3", 0]}},
        "34": {"class_type": "ImageCompositeMasked", "inputs": {
            "destination": ["30", 0], "source": ["17", 0], "x": 0, "y": 0,
            "resize_source": False, "mask": ["31", 0]}},
        "18": {"class_type": "SaveImage", "inputs": {"filename_prefix": f"tile_{name}_b",
                                                      "images": ["34", 0]}},
    }
    healed = run(second)
    healed.save(OUT / f"{name}.png")
    print(f"{name}: {time.time() - started:.0f}s, seam raw {seam_error(raw):.2f}, "
          f"tile {seam_error(healed):.2f}", flush=True)


def main():
    OUT.mkdir(exist_ok=True)
    table = json.loads((Path(__file__).parent / "subjects.json").read_text())
    for name in sys.argv[1:] or list(table):
        tile(name, *table[name])


if __name__ == "__main__":
    main()

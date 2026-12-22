#!/usr/bin/env python3
"""Makes card art for a game system with a local ComfyUI and MOSS Image.

    scripts/card-art.py "content/systems/Kinetic Campus/art/prompts.json" [name ...]

The prompts file has a `style`, a `negative` and a `cards` table of definition
name to subject, with a seed each, so the same run gives the same pictures.
It can set a `width` and `height`, which must be multiples of 16, for art which
is not a card, such as the page's backdrop, and a `refine` of `width`, `height`
and `denoise`, for a second pass at a larger size. A `webp` with a `quality`
and a `size` to scale to, if any, also writes each picture as `<name>.webp`
beside the prompts file, as the pictures of a game's art folder are kept.
ComfyUI is expected at http://127.0.0.1:8199, at 0.42.0 or later, which loads
MOSS Image with its own loaders, and with Comfy-Org/MOSS-Image's
moss_image_sft_int8_convrot, qwen3.5_9b_int8_convrot and flux2-vae in its
diffusion_models, text_encoders and vae folders. The backdrop was last made
on an AMD GPU (ROCm), with ComfyUI started with --bf16-text-enc --bf16-vae.
"""
import json
import sys
import time
import io
import urllib.parse
import urllib.request
from pathlib import Path

SERVER = "http://127.0.0.1:8199"
WIDTH, HEIGHT = 832, 1152


def workflow(prompt, negative, seed, name, width, height, refine=None):
    nodes = {
        "1": {"class_type": "UNETLoader", "inputs": {
            "unet_name": "moss_image_sft_int8_convrot.safetensors", "weight_dtype": "default"}},
        "2": {"class_type": "CLIPLoader", "inputs": {
            "clip_name": "qwen3.5_9b_int8_convrot.safetensors", "type": "moss_image",
            "device": "default"}},
        "3": {"class_type": "VAELoader", "inputs": {"vae_name": "flux2-vae.safetensors"}},
        "4": {"class_type": "CLIPTextEncode", "inputs": {"text": prompt, "clip": ["2", 0]}},
        "5": {"class_type": "CLIPTextEncode", "inputs": {"text": negative, "clip": ["2", 0]}},
        "6": {"class_type": "EmptyFlux2LatentImage", "inputs": {
            "width": width, "height": height, "batch_size": 1}},
        # No ModelSamplingSD3: MOSS Image keeps its own sampling, and a shift
        # put in its place gives nothing but noise
        "13": {"class_type": "SkipLayerGuidanceDiTSimple", "inputs": {
            "double_layers": "", "single_layers": "22", "start_percent": 0, "end_percent": 1,
            "model": ["1", 0]}},
        "16": {"class_type": "KSampler", "inputs": {
            "seed": seed, "steps": 25, "cfg": 3, "sampler_name": "euler",
            "scheduler": "sgm_uniform", "denoise": 1, "model": ["13", 0],
            "positive": ["4", 0], "negative": ["5", 0], "latent_image": ["6", 0]}},
        "17": {"class_type": "VAEDecode", "inputs": {"samples": ["16", 0], "vae": ["3", 0]}},
        "18": {"class_type": "SaveImage", "inputs": {"filename_prefix": name, "images": ["17", 0]}},
    }
    if refine:
        nodes |= {
            "19": {"class_type": "ImageScale", "inputs": {
                "upscale_method": "lanczos", "width": refine["width"], "height": refine["height"],
                "crop": "disabled", "image": ["17", 0]}},
            "20": {"class_type": "VAEEncode", "inputs": {"pixels": ["19", 0], "vae": ["3", 0]}},
            "21": {"class_type": "KSampler", "inputs": {
                **nodes["16"]["inputs"], "denoise": refine["denoise"], "latent_image": ["20", 0]}},
            "22": {"class_type": "VAEDecode", "inputs": {"samples": ["21", 0], "vae": ["3", 0]}},
        }
        nodes["18"]["inputs"]["images"] = ["22", 0]
    return nodes


def call(path, body=None):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(f"{SERVER}{path}", data=data)
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)


def keep(table, path, name, saved):
    """Writes a picture ComfyUI saved as WebP beside the prompts file."""
    from PIL import Image  # only a game which keeps WebP needs it

    query = urllib.parse.urlencode({**saved, "type": "output"})
    with urllib.request.urlopen(f"{SERVER}/view?{query}", timeout=60) as answer:
        picture = Image.open(io.BytesIO(answer.read())).convert("RGB")
    size = table["webp"].get("size")
    if size:
        picture = picture.resize(tuple(size), Image.LANCZOS)
    target = path.parent / f"{name}.webp"
    picture.save(target, "WEBP", quality=table["webp"].get("quality", 80), method=6)
    print(name, target.name, target.stat().st_size, "bytes", flush=True)


def main():
    path = Path(sys.argv[1])
    table = json.loads(path.read_text())
    wanted = sys.argv[2:] or list(table["cards"])
    width, height = table.get("width", WIDTH), table.get("height", HEIGHT)
    for name in wanted:
        card = table["cards"][name]
        prompt = f"{card['subject']}. {table['style']}"
        queued = call("/prompt", {
            "prompt": workflow(
                prompt, table["negative"], card["seed"], name, width, height, table.get("refine"))})
        started = time.time()
        while True:
            history = call(f"/history/{queued['prompt_id']}")
            if queued["prompt_id"] in history:
                state = history[queued["prompt_id"]]["status"]
                print(name, state["status_str"], f"{time.time() - started:.0f}s", flush=True)
                if "webp" in table and state["status_str"] == "success":
                    saved = history[queued["prompt_id"]]["outputs"]["18"]["images"][0]
                    keep(table, path, name, saved)
                break
            time.sleep(2)


if __name__ == "__main__":
    main()

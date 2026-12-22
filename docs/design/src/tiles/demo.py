"""Draws two small maps from the tiles, as the page might: each terrain a
seamless fill in map space, over those below it, its edge broken by noise.

    demo.py out/  ->  out/demo_wild.png, out/demo_dungeon.png (hard and blended)
"""
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

CELL = 64          # pixels a cell
SPAN = 4           # cells one texture covers
OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "out")

# Each map: rows of letters, a letter a terrain, drawn lowest first
WILD = {
    "order": "wsdgfrpS",
    "names": {"w": "deep", "s": "shallows", "d": "sand", "g": "grass", "f": "forest",
              "r": "rock", "p": "dirt", "S": "swamp"},
    "rows": [
        "ggggggggffffffffgggg",
        "gggggggffffffffggggg",
        "ggggggggfffffggggrrr",
        "pppppgggggfffgggrrrr",
        "ggggppggggggggggrrrg",
        "ggggggpppgggggggggrg",
        "gggdddggppppgggggggg",
        "ggddsssdggggpppggggg",
        "gdsswwssdgggggppppgg",
        "gdswwwwsdgggSSSggppp",
        "gdsswwssdggSSSSSgggg",
        "ggddsssdgggSSSSggggg",
        "gggdddggggggSSgggggg",
        "gggggggggggggggggggg",
    ],
}
DUNGEON = {
    "order": "crF",
    "names": {"c": "cave", "F": "flagstone", "r": "rubble"},
    "rows": [
        "cccccccccccccccccccc",
        "ccFFFFFFFFcccccccccc",
        "ccFFFFFFFFcccccccccc",
        "ccFFFrFFFFcccccccccc",
        "ccFFrrrFFFFFFFFFcccc",
        "ccFFFFrFFFccccFFcccc",
        "ccFFFFFFFFccccFFcccc",
        "cccccccccccccFFFFFFc",
        "cccccrrccccccFFFFFFc",
        "ccccrrrrcccccFFFFFFc",
        "cccccrrcccccccFFFFcc",
        "cccccccccccccccccccc",
    ],
    "walls": [  # cell corners, as Charming's walls are lines on edges
        [(2, 1), (10, 1), (10, 4), (16, 4), (16, 7)],
        [(19, 7), (19, 10), (18, 10), (18, 11), (14, 11), (14, 10), (13, 10), (13, 7), (14, 7),
         (14, 5), (10, 5), (10, 7), (2, 7), (2, 1)],
        [(16, 7), (19, 7)],
    ],
}


def texture(name, size):
    picture = Image.open(OUT / f"{name}.png").convert("RGB")
    return np.asarray(picture.resize((size, size), Image.LANCZOS), dtype=np.float32)


def fill(name, height, width):
    """The texture repeated across the whole map, in map space."""
    one = texture(name, CELL * SPAN)
    reps = (height // one.shape[0] + 1, width // one.shape[1] + 1, 1)
    return np.tile(one, reps)[:height, :width]


def draw(plan, blend):
    rows = plan["rows"]
    height, width = len(rows) * CELL, len(rows[0]) * CELL
    canvas = np.zeros((height, width, 3), dtype=np.float32)
    noise = cv2.GaussianBlur(np.random.default_rng(7).random((height, width)).astype(np.float32),
                             (0, 0), CELL / 6)
    noise = (noise - noise.mean()) / noise.std()
    for i, letter in enumerate(plan["order"]):
        # A ground lies under every ground drawn over it, so an edge pulled
        # back by the noise shows what is beneath, never nothing
        under = plan["order"][i:] if blend else letter
        cells = np.array([[ch in under for ch in row] for row in rows], dtype=np.float32)
        mask = cv2.resize(cells, (width, height), interpolation=cv2.INTER_NEAREST)
        if blend and letter != plan["order"][0]:
            # Soften the edge, then push it about by noise, so it wanders
            soft = cv2.GaussianBlur(mask, (0, 0), CELL / 5)
            near = np.clip(4 * soft * (1 - soft), 0, 1)  # noise only near an edge
            mask = np.clip((soft - 0.5 + 0.25 * noise * near) * 4 + 0.5, 0, 1)
        canvas = canvas * (1 - mask[..., None]) + fill(plan["names"][letter], height, width) * mask[..., None]
    picture = Image.fromarray(canvas.clip(0, 255).astype(np.uint8))
    pen = ImageDraw.Draw(picture, "RGBA")
    for x in range(0, width, CELL):
        pen.line([(x, 0), (x, height)], fill=(0, 0, 0, 40))
    for y in range(0, height, CELL):
        pen.line([(0, y), (width, y)], fill=(0, 0, 0, 40))
    for wall in plan.get("walls", []):
        pen.line([(x * CELL, y * CELL) for x, y in wall], fill=(30, 26, 22, 255), width=CELL // 5,
                 joint="curve")
    return picture


def main():
    for key, plan in (("wild", WILD), ("dungeon", DUNGEON)):
        for blend in (False, True):
            draw(plan, blend).save(OUT / f"demo_{key}_{'blended' if blend else 'hard'}.png")


if __name__ == "__main__":
    main()

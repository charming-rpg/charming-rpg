"""Draws maps from the tile sets in content/tilesets, as the page might: each
ground a seamless fill in map space at its set's span, laid over those below
it, its edge blended by noise near the edge only, and never across a wall.

    maps.py [out]   ->  out/map_<name>.png

Run from the top of the tree, with ComfyUI's Python (NumPy, Pillow, OpenCV).
"""
import re
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

CELL = 48
SETS = Path("content/tilesets")
OUT = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent / "out")

# Each map: a key from letter to (set, ground), drawn lowest first, and rows
MAPS = {
    "coast": {
        "key": {"~": ("shoreline", "sea"), "s": ("shoreline", "shallows"),
                "w": ("shoreline", "wet_sand"), "b": ("shoreline", "beach"),
                "o": ("shoreline", "rock_pools"), "p": ("shoreline", "shingle"),
                "e": ("plains", "earth"), "g": ("plains", "grass"),
                "f": ("plains", "wildflowers"), "t": ("plains", "tall_grass"),
                "C": ("forest", "canopy")},
        "rows": [
            "~~~~~~~~~~~~~~~~~~~~~~~~",
            "~~~~~~~~~~~~~~~~~~~~~ooo",
            "~~~~~~~~~sss~~~~~~~~sooo",
            "~~~sssssssssssss~~~ssooo",
            "ssssssssswwwwssssssswoop",
            "wwwwsswwwwwwwwwwwwwwwwpp",
            "bwwwwwwwbbbbbbbwwwwwbppp",
            "bbbbbbbbbbbbbbbbbbbbbbpp",
            "gbbbbbbbbbbbbbbbbbbbbbgg",
            "ggggtttbbbbbbbbgggggtggg",
            "ggtttttggeggggggfffggggC",
            "ggggtgggggeeggggffffggCC",
            "gggggggggggeeeggggfggCCC",
            "ffffgggggggggeeeggggCCCC",
            "fffffggggggggggeeegCCCCC",
            "ffffgggggggggggggeeCCCCC",
        ],
    },
    "badlands": {
        "key": {"L": ("volcanic", "lava"), "c": ("volcanic", "cooled_lava"),
                "B": ("volcanic", "basalt"), "x": ("volcanic", "scorched"),
                "a": ("volcanic", "ash"), "S": ("desert", "sandstone"),
                "h": ("desert", "hardpan"), "r": ("desert", "reg"),
                "d": ("desert", "dunes"), "u": ("desert", "desert_scrub")},
        "rows": [
            "dddddddduuuuddddaaaaxxxx",
            "dddddduuuuuddddaaaxxcccc",
            "ddSSSdddudddddaaaxxccLLc",
            "dSSSSSddddhhhhaaxxccLLLc",
            "ddSSSddddhhhhhhaxccLLLcc",
            "dddddddddhhrrhhxxcLLLccB",
            "ddduuddddhhrrrhxcLLLcxBB",
            "dduuuudddhhhhhhxcLLccxBB",
            "dddudddddddhhhaxcLLcxxaB",
            "dddddddSSddddaaxccLLcxaa",
            "ddddddSSSSdddaaxxcLLLcxa",
            "dddddddSSddddaaaxccLLLca",
            "uudddddddddddaaaxxcccLLc",
            "uuuddddddddddaaaaxxxccLL",
        ],
    },
    "woods": {
        "key": {"l": ("forest", "leaf_litter"), "n": ("forest", "pine_needles"),
                "m": ("forest", "moss"), "f": ("forest", "ferns"),
                "e": ("plains", "earth")},
        "rows": [
            "nnnnnnnnnnnnllllllllllll",
            "nnnnnnnnnnnlllllllffllll",
            "nnnnmmmnnnnllllllfffflll",
            "nnnmmmmmnnelllllllffllll",
            "nnnnmmmnneelllllllllllll",
            "nnnnnnnneellllllllllmmll",
            "nnnnnnneelllllffllllmmml",
            "nnnnnneellllfffffllllmll",
            "nnnnneelllllffffflllllll",
            "nnnneellllllllffllllllll",
            "nnneellllmmllllllllfffll",
            "nneellllmmmmllllllffffll",
            "neelllllmmmlllllllllffll",
            "eellllllllllllllllllllll",
        ],
    },
    "swamp": {
        "key": {"w": ("swamp", "murky_water"), "d": ("swamp", "duckweed"),
                "l": ("swamp", "lily_pads"), "m": ("swamp", "mud"),
                "p": ("swamp", "peat"), "g": ("plains", "grass"),
                "r": ("swamp", "reeds")},
        "rows": [
            "ggggggpppppppggggggggggg",
            "gggppppmmmmpppppgggggggg",
            "ggppmmmmwwmmmppppppggggg",
            "gppmmwwwwwwwmmmrrrppgggg",
            "ppmmwwwlllwwwwmrrrrppggg",
            "pmmwwwllllldwwwmrrrrpppg",
            "pmrrwwwllddddwwwmmrrrppg",
            "pmrrrwwwwdddddwwwmmrrppp",
            "ppmrrwwwwwddwwwwwwmmrrpp",
            "pppmmmwwwwwwwwlllwwmmrpp",
            "gpppmmmmwwwwwlllllwwmmpp",
            "ggpppprmmmwwwwlllwwwmmpp",
            "gggpprrrmmmmwwwwwwmmmppg",
            "ggggpprrrppmmmmmmmmpppgg",
        ],
    },
    "arctic": {
        "key": {"w": ("arctic", "icy_water"), "l": ("arctic", "slush"),
                "i": ("arctic", "ice"), "t": ("arctic", "tundra"),
                "r": ("arctic", "frozen_rock"), "s": ("arctic", "snow")},
        "rows": [
            "wwwwwwwwwwwwwwwwwwwwwwww",
            "wwwwwwwwwwwwwwwwwiiiwwww",
            "wwwwwiiiwwwwwwwwiiiiiwww",
            "wwwiiiiiiiwwwwiiiiiiiiww",
            "llliiiiiiiillllliiiiiill",
            "sslllllllllssssslllllsss",
            "sssssssssssssssssssrrsss",
            "ssssttttssssssssssrrrrss",
            "sssttttttsssrrsssssrrsss",
            "ssttttttttssrrrsssssssss",
            "sstttttttsssssssssttttss",
            "ssstttttssssssssstttttts",
            "sssssssssssrrsssssttttss",
            "sssssssssssrrrssssssssss",
        ],
    },
    "jungle": {
        "key": {"r": ("jungle", "river"), "a": ("jungle", "laterite"),
                "l": ("jungle", "leaf_floor"), "m": ("jungle", "mossy_stone"),
                "b": ("jungle", "broadleaf"), "C": ("jungle", "canopy")},
        "rows": [
            "CCCCCCCbbbbbllllllbbbCCC",
            "CCCCCCbbbbllllllllbbbbCC",
            "CCCCCbbbllllmmmmllllbbbC",
            "CCCCbbblllmmmmmmmllllbbb",
            "CCCbbblllmmmmmmmmmlllbbb",
            "rrrrbblllmmmmmmmmmllllbb",
            "rrrrrrlllllmmmmmlllaallb",
            "bbrrrrrrlllllllllaaaalbb",
            "bbbbrrrrrrlllllaaaaalbbb",
            "CCbbbbrrrrrrlllaaalllbbC",
            "CCCbbbbbrrrrrrlllllbbbCC",
            "CCCCbbbbbbrrrrrrrbbbbCCC",
            "CCCCCbbbbbbbrrrrrrrbCCCC",
            "CCCCCCbbbbbbbbrrrrrrrCCC",
        ],
    },
    "village": {
        "key": {"g": ("plains", "grass"), "e": ("plains", "earth"),
                "c": ("buildings", "cobbles"), "P": ("buildings", "planks"),
                "B": ("buildings", "brick"), "R": ("buildings", "rushes"),
                "M": ("buildings", "marble"), "T": ("buildings", "thatch"),
                "S": ("buildings", "slate"), "K": ("buildings", "clay_tiles"),
                "H": ("buildings", "shingles")},
        "rows": [
            "gggggggggggggggggggggggg",
            "gPPPPPPBBBgggggMMMMMMMMg",
            "gPPPPPPBBBgTTggMMMMMMMMg",
            "gPPPPPPBBBgTTggMMMMMMMMg",
            "gPPPPPPBBBgTTggMMMMMMMMg",
            "gPPPPPPBBBgggggMMMMMMMMg",
            "gPPPPPPBBBgcccgggggggggg",
            "cccccccccccccccccccccccc",
            "cccccccccccccccccccccccc",
            "ggggeegggggcccggeggggggg",
            "gSSSSSgKKKKgRRRRgHHHHHHg",
            "gSSSSSgKKKKgRRRRgHHHHHHg",
            "gSSSSSgKKKKgRRRRgHHHHHHg",
            "gSSSSSgKKKKgRRRRgHHHHHHg",
            "gSSSSSeeeeegRRRReeeeeeee",
            "ggggggeeeeegggggeeeeeeee",
        ],
        # Inside a building its ground is drawn hard, a roof or a floor, and
        # the ground outside is blended as if the building were not there
        "outside": "g",
        "rooms": [
            [(1, 1), (10, 1), (10, 7), (1, 7), (1, 1)],        # the tavern, cut away
            [(11, 2), (13, 2), (13, 5), (11, 5), (11, 2)],     # a thatched cottage
            [(15, 1), (23, 1), (23, 6), (15, 6), (15, 1)],     # the temple, cut away
            [(1, 10), (6, 10), (6, 15), (1, 15), (1, 10)],     # slate
            [(7, 10), (11, 10), (11, 14), (7, 14), (7, 10)],   # clay tiles
            [(12, 10), (16, 10), (16, 15), (12, 15), (12, 10)],  # a cottage, cut away
            [(17, 10), (23, 10), (23, 14), (17, 14), (17, 10)],  # shingles
        ],
        # Walls drawn with a set's wall picture, a doorway a gap
        "strokes": [
            ("buildings", "stone", [(4, 7), (1, 7), (1, 1), (10, 1), (10, 7), (5, 7)]),
            ("buildings", "timber", [(7, 1), (7, 3)]),
            ("buildings", "timber", [(7, 4), (7, 7)]),
            ("buildings", "timber", [(11, 2), (13, 2), (13, 5), (11, 5), (11, 2)]),
            ("buildings", "stone", [(18, 6), (15, 6), (15, 1), (23, 1), (23, 6), (20, 6)]),
            ("buildings", "stone", [(1, 10), (6, 10), (6, 15), (1, 15), (1, 10)]),
            ("buildings", "stone", [(7, 10), (11, 10), (11, 14), (7, 14), (7, 10)]),
            ("buildings", "timber",
             [(14, 10), (16, 10), (16, 15), (12, 15), (12, 10), (13, 10)]),
            ("buildings", "timber", [(17, 10), (23, 10), (23, 14), (17, 14), (17, 10)]),
        ],
    },
    "dungeon": {
        "key": {"c": ("dungeon", "cave"), "F": ("dungeon", "flagstone"),
                "r": ("dungeon", "rubble")},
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
        # Cells inside the walls: a ground's edge is never blended across them
        "inside": "F",
        "walls": [
            [(2, 1), (10, 1), (10, 4), (16, 4), (16, 7), (19, 7), (19, 10), (18, 10), (18, 11),
             (14, 11), (14, 10), (13, 10), (13, 7), (14, 7), (14, 5), (10, 5), (10, 7), (2, 7),
             (2, 1)],
        ],
    },
}


def block_of(tileset, name, kind):
    text = (SETS / tileset / "tileset.charmrpg").read_text()
    return re.search(rf'{kind} "{name}" \{{(.*?)\n  \}}', text, re.S).group(1)


def span_of(tileset, ground, kind="ground"):
    return int(re.search(r"span\s*=\s*(\d+)", block_of(tileset, ground, kind)).group(1))


def fill(tileset, ground, height, width, kind="ground"):
    """The ground's first picture repeated across the map, in map space."""
    size = CELL * span_of(tileset, ground, kind)
    first = re.search(r'image\s*=\s*\[?"([^"]+)"', block_of(tileset, ground, kind)).group(1)
    picture = Image.open(SETS / tileset / first).convert("RGB")
    one = np.asarray(picture.resize((size, size), Image.LANCZOS), dtype=np.float32)
    return np.tile(one, (height // size + 1, width // size + 1, 1))[:height, :width]


def blended(plan, rows, height, width, noise):
    canvas = np.zeros((height, width, 3), dtype=np.float32)
    order = list(plan["key"])
    for i, letter in enumerate(order):
        under = order[i:]  # a ground lies under every ground drawn over it
        cells = np.array([[ch in under for ch in row] for row in rows], dtype=np.float32)
        mask = cv2.resize(cells, (width, height), interpolation=cv2.INTER_NEAREST)
        if i > 0:
            soft = cv2.GaussianBlur(mask, (0, 0), CELL / 5)
            near = np.clip(4 * soft * (1 - soft), 0, 1)  # noise only near an edge
            mask = np.clip((soft - 0.5 + 0.25 * noise * near) * 4 + 0.5, 0, 1)
        canvas = canvas * (1 - mask[..., None]) + fill(*plan["key"][letter], height, width) * mask[..., None]
    return canvas


def draw(plan):
    rows = plan["rows"]
    height, width = len(rows) * CELL, len(rows[0]) * CELL
    noise = cv2.GaussianBlur(np.random.default_rng(7).random((height, width)).astype(np.float32),
                             (0, 0), CELL / 6)
    noise = (noise - noise.mean()) / noise.std()
    if "inside" in plan:
        # Blend inside and outside apart, then join them hard along the walls
        room = np.zeros((len(rows), len(rows[0])), dtype=np.float32)
        for y, row in enumerate(rows):
            for x, _ in enumerate(row):
                room[y, x] = 1.0 if inside_walls(plan["walls"][0], x + 0.5, y + 0.5) else 0.0
        hard = cv2.resize(room, (width, height), interpolation=cv2.INTER_NEAREST)[..., None]
        indoor = ["".join(ch if room[y, x] else plan["inside"] for x, ch in enumerate(row))
                  for y, row in enumerate(rows)]
        outdoor = ["".join("c" if room[y, x] else ch for x, ch in enumerate(row))
                   for y, row in enumerate(rows)]
        canvas = (blended(plan, indoor, height, width, noise) * hard
                  + blended(plan, outdoor, height, width, noise) * (1 - hard))
    elif "rooms" in plan:
        room = np.array([[any(inside_walls(r, x + 0.5, y + 0.5) for r in plan["rooms"])
                          for x, _ in enumerate(row)] for y, row in enumerate(rows)])
        outdoor = ["".join(plan["outside"] if room[y, x] else ch for x, ch in enumerate(row))
                   for y, row in enumerate(rows)]
        canvas = blended(plan, outdoor, height, width, noise)
        for letter, (tileset, ground) in plan["key"].items():
            cells = np.array([[room[y, x] and ch == letter for x, ch in enumerate(row)]
                              for y, row in enumerate(rows)], dtype=np.float32)
            if cells.any():
                hard = cv2.resize(cells, (width, height), interpolation=cv2.INTER_NEAREST)
                canvas = canvas * (1 - hard[..., None]) + fill(tileset, ground, height, width) * hard[..., None]
        for tileset, wall, points in plan["strokes"]:
            canvas = stroke(canvas, tileset, wall, points)
    else:
        canvas = blended(plan, rows, height, width, noise)
    picture = Image.fromarray(canvas.clip(0, 255).astype(np.uint8))
    pen = ImageDraw.Draw(picture, "RGBA")
    for x in range(0, width, CELL):
        pen.line([(x, 0), (x, height)], fill=(0, 0, 0, 36))
    for y in range(0, height, CELL):
        pen.line([(0, y), (width, y)], fill=(0, 0, 0, 36))
    for wall in plan.get("walls", []):
        pen.line([(x * CELL, y * CELL) for x, y in wall], fill=(30, 26, 22, 255), width=CELL // 5,
                 joint="curve")
    return picture


def stroke(canvas, tileset, wall, points):
    """A wall as a thick line filled with its set's picture, edged darker."""
    height, width = canvas.shape[:2]
    thick = round(CELL * float(re.search(r"width\s*=\s*([\d.]+)",
                                         block_of(tileset, wall, "wall")).group(1)))
    line = [(x * CELL, y * CELL) for x, y in points]
    masks = []
    for extra in (3, 0):
        mask = Image.new("L", (width, height), 0)
        pen = ImageDraw.Draw(mask)
        pen.line(line, fill=255, width=thick + extra, joint="curve")
        for x, y in line[:1] + line[-1:]:  # square ends, flush with the doorway
            half = (thick + extra) / 2
            pen.rectangle([x - half, y - half, x + half, y + half], fill=255)
        masks.append(np.asarray(mask, dtype=np.float32)[..., None] / 255)
    edge, inner = masks
    canvas = canvas * (1 - edge) + np.array([30, 26, 22], dtype=np.float32) * edge
    return canvas * (1 - inner) + fill(tileset, wall, height, width, "wall") * inner


def inside_walls(points, x, y):
    """Whether a point is inside a closed wall, by crossings."""
    crossings = 0
    for (x1, y1), (x2, y2) in zip(points, points[1:]):
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            crossings += 1
    return crossings % 2 == 1


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, plan in MAPS.items():
        draw(plan).save(OUT / f"map_{name}.png")
        print(OUT / f"map_{name}.png")


if __name__ == "__main__":
    main()

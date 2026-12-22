"""Draws every tile set's grounds side by side, each ground's first picture,
in its set's order: docs/design/tiles-sets.webp. A set is best judged so,
as grounds good alone can be one colour together.

    overview.py

Run from the top of the tree, with ComfyUI's Python (Pillow).
"""
import re
from pathlib import Path

from PIL import Image, ImageDraw

SETS = Path("content/tilesets")
CELL, PAD = 150, 22


def main():
    rows = []
    for folder in sorted(p for p in SETS.iterdir() if (p / "tileset.charmrpg").exists()):
        text = (folder / "tileset.charmrpg").read_text()
        order = re.search(r"order = \[(.*?)\]", text).group(1).replace('"', "").split(", ")
        rows.append((folder, order))
    columns = max(len(order) for _, order in rows)
    sheet = Image.new("RGB", (110 + columns * (CELL + 6), len(rows) * (CELL + PAD + 6)), "white")
    pen = ImageDraw.Draw(sheet)
    for r, (folder, order) in enumerate(rows):
        y = r * (CELL + PAD + 6)
        pen.text((6, y + PAD + CELL // 2 - 6), folder.name, fill="black")
        for c, ground in enumerate(order):
            x = 110 + c * (CELL + 6)
            picture = Image.open(folder / f"{ground}.webp").convert("RGB")
            sheet.paste(picture.resize((CELL, CELL), Image.LANCZOS), (x, y + PAD))
            pen.text((x + 2, y + 6), ground, fill="black")
    sheet.save("docs/design/tiles-sets.webp", "WEBP", quality=80)


if __name__ == "__main__":
    main()

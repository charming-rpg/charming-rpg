"""A contact sheet: each ground 2x2 repeated, with its name."""
import sys
from pathlib import Path
from PIL import Image, ImageDraw
out = Path("out")
names = sys.argv[1:]
cell = 256
sheet = Image.new("RGB", (cell * 2 * min(4, len(names)), (cell * 2 + 24) * ((len(names) + 3) // 4)), "white")
pen = ImageDraw.Draw(sheet)
for i, name in enumerate(names):
    t = Image.open(out / f"{name}.png").resize((cell, cell), Image.LANCZOS)
    x, y = (i % 4) * cell * 2, (i // 4) * (cell * 2 + 24)
    for dx in (0, cell):
        for dy in (0, cell):
            sheet.paste(t, (x + dx, y + 24 + dy))
    pen.text((x + 6, y + 6), name, fill="black")
sheet.save(out / ("sheet_" + "_".join(names[:1]) + ".png"))

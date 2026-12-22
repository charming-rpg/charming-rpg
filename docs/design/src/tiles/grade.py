"""Grades grounds with a local vision model (qwen3-vl in Ollama).

    grade.py grass forest ...   (reads out/<name>.png, and subjects.json)

The model is shown the ground repeated 2 by 2, so a seam or an obvious
repeat is in front of it, and answers in JSON.
"""
import base64
import io
import json
import sys
import time
import urllib.request
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
MODEL = "qwen3-vl:30b-a3b-instruct"
QUESTION = """This picture is one texture repeated 2 by 2. It is meant to be a ground
texture for a top-down tabletop battle map, where each grid square is 5 feet (1.5 m)
and the texture tile covers {span} by {span} squares, so the whole picture shows
{cover} by {cover} feet. It should show: {subject}.

Judge it strictly, and answer only with JSON:
{{"top_down": 0-10 (10 = straight down, no perspective, no horizon),
 "matches_subject": 0-10,
 "clean": 0-10 (10 = no text, letters, watermark, border, frame, grid lines, people, animals or buildings),
 "seams": 0-10 (10 = no visible line or jump where the four copies meet),
 "repetition": 0-10 (10 = repeating it is not distracting),
 "scale": 0-10 (10 = features are the right real-world size for {cover} feet across; e.g. a tree crown 15-30 ft, a flagstone 2-4 ft),
 "problems": "one short sentence"}}"""


def ask(name, subject, span=4):
    picture = Image.open(HERE / "out" / f"{name}.png").resize((384, 384), Image.LANCZOS)
    sheet = Image.new("RGB", (768, 768))
    for x in (0, 384):
        for y in (0, 384):
            sheet.paste(picture, (x, y))
    buffer = io.BytesIO()
    sheet.save(buffer, "PNG")
    body = {
        "model": MODEL, "stream": False, "format": "json",
        "options": {"temperature": 0, "seed": 1},
        "messages": [{"role": "user", "content": QUESTION.format(
            span=span, cover=span * 5 * 2, subject=subject),
            "images": [base64.b64encode(buffer.getvalue()).decode()]}],
    }
    request = urllib.request.Request("http://127.0.0.1:11434/api/chat",
                                     data=json.dumps(body).encode())
    with urllib.request.urlopen(request, timeout=600) as answer:
        return json.loads(json.load(answer)["message"]["content"])


def main():
    subjects = json.loads((HERE / "subjects.json").read_text())
    for name in sys.argv[1:]:
        started = time.time()
        grade = ask(name, subjects[name.removesuffix("_raw")][0])
        print(name, f"{time.time() - started:.0f}s", json.dumps(grade), flush=True)


if __name__ == "__main__":
    main()

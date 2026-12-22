#!/usr/bin/env python3
"""Checks that the documents' links lead somewhere, and the indexes are whole.

    scripts/check-links.py [ROOT]

Three things, over every Markdown file git knows of:

* A link to a file or folder of the repository leads to one there.
* A link to a heading, `maps.md#walls`, leads to a heading of that name, by
  the anchor GitHub makes of it. A link to a guide the server serves,
  `help/gm#triggers`, leads to a guide of `help.rs` and a heading in it, or in
  the sub-pages of the index it is made from.
* DSL.md, ENGINE.md, PAGE.md, SERVER.md and FEATURES.md list every sub-page in their
  folder, and every heading of each, in its words and in its order.

A link in code, in a fence or between backticks, is an example, and is not
checked, nor is one to the web. Links to lines of content are
scripts/check-anchors.py's. ROOT is the repository, this one if not given.
Used by the pre-commit hooks (see .pre-commit-config.yaml).
"""
import os
import pathlib
import re
import subprocess
import sys

INDEXES = {
    "DSL.md": "docs/dsl/",
    "ENGINE.md": "docs/engine/",
    "PAGE.md": "docs/page/",
    "SERVER.md": "docs/server/",
    "FEATURES.md": "docs/features/",
}
HELP = "crates/charming-rpg-server/src/help.rs"
# The language's guide is a page of its own, over DSL.md's sub-pages
LANGUAGE = "crates/charming-rpg-server/help/language.md"

LINK = re.compile(r"\]\(\s*<?([^)\s>]+)>?(?:\s+(?:\"[^\"]*\"|'[^']*'))?\s*\)")
# An entry of an index, whose words may have code or brackets in them
ENTRY = re.compile(r"\[((?:[^\[\]]|\[[^\]]*\])*)\]\(([^)\s]+)\)")
HEADING = re.compile(r"(#{1,6})\s+(.*?)\s*#*$")


def prose(text):
    """The lines of a document, those in a fence left blank, so line numbers
    stay as they are."""
    lines, fence = [], None
    for line in text.splitlines():
        mark = re.match(r"\s*(`{3,}|~{3,})", line)
        if fence:
            if mark and mark.group(1).startswith(fence):
                fence = None
            lines.append("")
        elif mark:
            fence = mark.group(1)
            lines.append("")
        else:
            lines.append(line)
    return lines


def words(heading):
    """A heading as it reads, with no marks, and a link in it its words."""
    heading = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    return heading.replace("`", "").replace("*", "").strip()


def slug(heading):
    """The anchor GitHub makes of a heading."""
    heading = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading).strip().lower()
    return re.sub(r"[^\w\- ]", "", heading).replace(" ", "-")


def headings(lines):
    """Each heading: its level, its words, its anchor (numbered from the
    second of one name) and its line."""
    found, seen = [], {}
    for number, line in enumerate(lines, 1):
        m = HEADING.match(line)
        if m:
            anchor = slug(m.group(2))
            again = seen.get(anchor, 0)
            seen[anchor] = again + 1
            found.append((len(m.group(1)), words(m.group(2)), f"{anchor}-{again}" if again else anchor, number))
    return found


def links(lines):
    """Each link's target, with its line, but for those between backticks."""
    for number, line in enumerate(lines, 1):
        line = re.sub(r"(`+)(?!`).*?\1", lambda m: "" if "](" in m.group(0) else m.group(0), line)
        for m in LINK.finditer(line):
            yield number, m.group(1)


def guides(root):
    """Each guide of the server's, by its name, with the document it is."""
    source = root / HELP
    if not source.is_file():
        return {}
    rows = re.findall(r'\("(\w+)", include_str!\("([^"]+\.md)"\)\)', source.read_text(encoding="utf-8"))
    folder = os.path.dirname(HELP)
    return {name: os.path.normpath(os.path.join(folder, path)) for name, path in rows}


def check(root):
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=root, capture_output=True, text=True, check=True,
    ).stdout.split("\0")
    files = {f for f in listed if f and os.path.lexists(root / f)}
    folders = {str(p) for f in files for p in pathlib.PurePosixPath(f).parents}
    docs = {f: prose((root / f).read_text(encoding="utf-8")) for f in sorted(files) if f.endswith(".md")}
    heads = {f: headings(lines) for f, lines in docs.items()}
    anchors = {f: {h[2] for h in found} for f, found in heads.items()}
    for f, lines in docs.items():
        anchors[f].update(a for line in lines for a in re.findall(r'<a (?:id|name)="([^"]+)"', line))
    served = guides(root)

    def served_anchors(doc):
        folder = "docs/dsl/" if doc == LANGUAGE else INDEXES.get(doc)
        pages = [f for f in docs if folder and f.startswith(folder)]
        return set().union(anchors.get(doc, set()), *(anchors[f] for f in pages))

    problems = []
    for doc, lines in docs.items():
        for number, target in links(lines):
            if re.match(r"[a-zA-Z][a-zA-Z0-9+.-]*:", target):
                continue
            path, _, anchor = target.partition("#")
            where = f"{doc}:{number}"
            if path.startswith("help/"):
                guide = served.get(path[len("help/"):])
                if guide is None:
                    problems.append(f"{where}: `{path}` is not a guide of {HELP}")
                elif anchor and anchor not in served_anchors(guide):
                    problems.append(f"{where}: the guide `{path}` has no heading `#{anchor}`")
                continue
            to = os.path.normpath(os.path.join(os.path.dirname(doc), path)) if path else doc
            if to not in files and to not in folders:
                problems.append(f"{where}: `{path}` is not a file or folder here")
            elif anchor and to in anchors and anchor not in anchors[to]:
                problems.append(f"{where}: `{to}` has no heading `#{anchor}`")

    for index, folder in INDEXES.items():
        if index not in docs:
            continue
        said, order = {}, []
        for line in docs[index]:
            for m in ENTRY.finditer(line):
                said.setdefault(m.group(2), []).append(words(m.group(1)))
                order.append(m.group(2))
        for page in (f for f in docs if f.startswith(folder)):
            if page not in said:
                problems.append(f"{index}: does not list `{page}`")
                continue
            entries = [(f"{page}#{anchor}" if level > 1 else page, title, number)
                       for level, title, anchor, number in heads[page]]
            for to, title, number in entries:
                if to not in said:
                    problems.append(f"{index}: does not list \"{title}\" ({page}:{number}). Add `[{title}]({to})`")
                elif any(label != title for label in said[to]):
                    problems.append(f"{index}: lists `{to}` as {said[to]}, and its heading is \"{title}\"")
            place = {to: n for n, (to, _, _) in enumerate(entries)}
            listed_in = [place[to] for to in order if "#" in to and to in place]
            if listed_in != sorted(listed_in):
                problems.append(f"{index}: lists the headings of `{page}` out of their order")
    return problems


def main(argv):
    root = pathlib.Path(argv[0] if argv else pathlib.Path(__file__).parent.parent).resolve()
    problems = check(root)
    for p in problems:
        print(p)
    if problems:
        print(f"{len(problems)} link(s) or index entries to put right.")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

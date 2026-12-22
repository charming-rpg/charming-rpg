#!/usr/bin/env python3
"""Checks that each link to a line of content still points at what it names.

    scripts/check-anchors.py [FILE.md ...]

A document links to a block of content by its line, as GitHub shows it, and
says what is there in the link's title, e.g.

    [the bell](../content/scenarios/morning_bonk/scenario.charmrpg#L12 'trigger "bell"')

The title must be found in the block at that line: the line, any comments
from it down, and the block they come to, to its closing brace. So a link
which has drifted onto a blank line, into another block, or past the end of
the file is reported, with where it is and what it names. A link to a line
with no title is reported too, as nothing could be checked. With no FILE, it
checks every Markdown file git knows of. Used by scripts/check-content.sh and
the pre-commit hooks (see .pre-commit-config.yaml).
"""
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

# A link to a line, with an optional title in single or double quotes
LINK = re.compile(r"\]\(([^)\s#]+)#L(\d+)(?:\s+(?:'([^']*)'|\"([^\"]*)\"))?\)")


def block(lines, start):
    """The text of the block at line `start` (from 0): comments down to the
    first line which is not one, and, if that line opens a brace, to the
    line which closes it."""
    i = start
    while i < len(lines) and is_comment(lines[i]):
        i += 1
    if i >= len(lines):
        return "\n".join(lines[start:])
    depth = lines[i].count("{") - lines[i].count("}")
    end = i
    while depth > 0 and end + 1 < len(lines):
        end += 1
        depth += lines[end].count("{") - lines[end].count("}")
    return "\n".join(lines[start : end + 1])


def is_comment(line):
    return line.strip().startswith(("#", "//"))


def first_of(lines, i):
    """Line `i` (from 0), or the first of the comments just above it, which
    is where a link to a block goes."""
    while i > 0 and is_comment(lines[i - 1]):
        i -= 1
    return i


def named(lines, start):
    """What the block at `start` (from 0) is, to suggest as a title: its
    first line which is not a comment, without its brace."""
    i = start
    while i < len(lines) - 1 and is_comment(lines[i]):
        i += 1
    return lines[i].strip().rstrip("{").strip() or "what is there"


def check(doc):
    problems = []
    text = doc.read_text(encoding="utf-8")
    for number, line in enumerate(text.splitlines(), 1):
        for m in LINK.finditer(line):
            path, at, title = m.group(1), int(m.group(2)), m.group(3) or m.group(4)
            where = f"{doc.relative_to(ROOT)}:{number}"
            target = (doc.parent / path).resolve()
            if not target.is_file():
                problems.append(f"{where}: `{path}` is not a file")
                continue
            lines = target.read_text(encoding="utf-8").splitlines()
            if title is None:
                example = named(lines, at - 1) if 1 <= at <= len(lines) else "what is there"
                quote = "'" if "'" not in example else '"'
                problems.append(
                    f"{where}: the link to line {at} of `{path}` says nothing of what is there, "
                    f"so it cannot be checked. Add a title naming it, e.g. "
                    f"`{path}#L{at} {quote}{example}{quote}`"
                )
                continue
            if at < 1 or at > len(lines):
                problems.append(f"{where}: `{path}` has {len(lines)} lines, so line {at} is past its end")
                continue
            if title not in block(lines, at - 1):
                # Where it is named: on a block's own lines, its comments and
                # first line, as a map's block holds every title within it
                found = sorted({first_of(lines, i) + 1 for i in range(len(lines)) if title in lines[i]})
                hint = (
                    f" It is on line {found[0]}: link to `#L{found[0]}`."
                    if len(found) == 1
                    else ""
                )
                reads = lines[at - 1].strip()
                reads = f"it reads `{reads}`" if reads else "it is a blank line"
                problems.append(f"{where}: line {at} of `{path}` is not '{title}'; {reads}.{hint}")
    return problems


def main(argv):
    if argv:
        docs = [pathlib.Path(a).resolve() for a in argv]
    else:
        listed = subprocess.run(
            ["git", "ls-files", "--cached", "--others", "--exclude-standard", "*.md"],
            cwd=ROOT, capture_output=True, text=True, check=True,
        ).stdout.split()
        docs = [ROOT / name for name in listed]
    problems = [p for doc in docs if doc.is_file() for p in check(doc)]
    for p in problems:
        print(p)
    if problems:
        print(f"{len(problems)} link(s) to lines of content to put right.")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

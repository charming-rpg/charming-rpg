#!/usr/bin/env python3
"""Refuses the name of a game system published apart, except as a link.

    scripts/check-fifth.py

Fifth lives in a repository of its own, so this one names it only by a link
to it, `[Fifth](https://github.com/charming-rpg/charming-rpg-system-fifth)`.
A line with the word Fifth anywhere else, with the ids of its scenarios, or
with `private/`, the folder it once lived in, is refused. Used by
scripts/check-marks.sh.
"""
import re
import subprocess
import sys

LINK = re.compile(r"\[Fifth\]\(https://github\.com/charming-rpg/charming-rpg-system-fifth[^)]*\)")
NAME = re.compile(r"\bFifth\b|fifth_crypt|fifth_temple|private/")
SKIP = {"scripts/check-marks.sh", "scripts/check-fifth.py"}

found = []
for path in subprocess.check_output(["git", "ls-files", "-z"], text=True).split("\0"):
    if not path or path in SKIP:
        continue
    try:
        with open(path, encoding="utf-8") as lines:
            for number, line in enumerate(lines, 1):
                if NAME.search(LINK.sub("", line)):
                    found.append(f"{path}:{number}:{line.rstrip()[:200]}")
    except (UnicodeDecodeError, OSError):
        continue
if found:
    print("Fifth, named other than by a link to its repository (see AGENTS.md):")
    print("\n".join(found))
    sys.exit(1)

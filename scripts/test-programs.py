#!/usr/bin/env python3
"""The test programs of scripts/test.sh, which builds them and runs them side by side.

    cargo test --no-run --message-format=json ... | scripts/test-programs.py found GROUP
        reads what cargo built, and says for each test program
        `GROUP<TAB>PACKAGE_DIR<TAB>PROGRAM`, a line each

    scripts/test-programs.py order TIMES < FOUND
        reads those lines, and says each program once, as
        `PACKAGE_DIR<TAB>PROGRAM<TAB>NAME`, the longest first by TIMES (a
        program's name and its milliseconds a line, from earlier runs), and one
        never timed before the rest, as it may be long. A program's name is its
        crate's and its own, without the hash cargo gives it, e.g.
        charming-rpg-engine.maps, as two crates may each have a `maps`
"""

import json
import os
import re
import sys


def name(package, program):
    return os.path.basename(package) + "." + re.sub(r"-[0-9a-f]{16}$", "", os.path.basename(program))


def found(group):
    for line in sys.stdin:
        line = line.strip()
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if message.get("reason") != "compiler-artifact":
            continue
        if not message.get("executable") or not message["profile"]["test"]:
            continue
        package = os.path.dirname(message["manifest_path"])
        print(f"{group}\t{package}\t{message['executable']}")


def order(times_path):
    times = {}
    try:
        with open(times_path, encoding="utf-8") as times_file:
            for line in times_file:
                parts = line.split()
                if len(parts) == 2 and parts[1].isdigit():
                    times[parts[0]] = int(parts[1])
    except OSError:
        pass
    programs = {}
    for line in sys.stdin:
        parts = line.rstrip("\n").split("\t")
        if len(parts) == 3:
            programs.setdefault(parts[2], parts[1])
    names = {program: name(package, program) for program, package in programs.items()}
    never = max(times.values(), default=0) + 1
    for program in sorted(programs, key=lambda p: (-times.get(names[p], never), names[p])):
        print(f"{programs[program]}\t{program}\t{names[program]}")


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "found":
        found(sys.argv[2])
    elif len(sys.argv) == 3 and sys.argv[1] == "order":
        order(sys.argv[2])
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())

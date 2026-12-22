#!/usr/bin/env python3
"""The shards of scripts/test-web.sh, even by time, where Playwright's are even by count.

    scripts/web-shards.py split N TIMES
        says N lines, each the spec files of a shard (as tests/NAME.spec.js,
        from web-tests/tests/), by how long each file took last (TIMES, a
        file and its milliseconds a line): the longest first, each to the
        shard with the least so far. A file never timed counts as the mean
        of those which were

    scripts/web-shards.py times TIMES LOG...
        reads Playwright's list reporter in the shards' logs, and keeps in
        TIMES how long each file's tests took, with the files the logs do
        not name as they were

Playwright's own shards follow the files in order, so one shard of four took
10 minutes and another 3 (see Tests of the page in docs/DEVELOPERS.md).
"""

import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TESTS = os.path.join(ROOT, "web-tests", "tests")
# `  ✓  24 tests/still-workshop.spec.js:126:3 › ... (4.2s)`, and ✘ for a
# failure, which took its time too
LINE = re.compile(r"^\s*[✓✘-]\s+\d+\s+(?:\[[^\]]*\]\s+›\s+)?(tests/[^:\s]+\.spec\.js):\d+:\d+ .*\((\d+(?:\.\d+)?)(ms|s|m)\)\s*$")
UNIT = {"ms": 1, "s": 1000, "m": 60000}


def read_times(path):
    times = {}
    try:
        with open(path, encoding="utf-8") as times_file:
            for line in times_file:
                parts = line.split()
                if len(parts) == 2 and parts[1].isdigit():
                    times[parts[0]] = int(parts[1])
    except OSError:
        pass
    return times


def milliseconds(number, unit):
    whole, _, part = number.partition(".")
    part = (part + "000")[:3]
    return (int(whole) * 1000 + int(part)) * UNIT[unit] // 1000


def split(count, times_path):
    times = read_times(times_path)
    files = sorted(f"tests/{name}" for name in os.listdir(TESTS) if name.endswith(".spec.js"))
    known = [times[f] for f in files if f in times]
    mean = sum(known) // len(known) if known else 1
    shards = [[0, []] for _ in range(count)]
    for spec in sorted(files, key=lambda f: (-times.get(f, mean), f)):
        least = min(shards, key=lambda s: s[0])
        least[0] += times.get(spec, mean)
        least[1].append(spec)
    for _, specs in shards:
        print(" ".join(sorted(specs)))


def record(times_path, logs):
    took = {}
    for log in logs:
        try:
            with open(log, encoding="utf-8", errors="replace") as log_file:
                for line in log_file:
                    match = LINE.match(line)
                    if match:
                        spec = match.group(1)
                        took[spec] = took.get(spec, 0) + milliseconds(match.group(2), match.group(3))
        except OSError:
            continue
    if not took:
        return
    times = read_times(times_path)
    times.update(took)
    with open(times_path + ".new", "w", encoding="utf-8") as times_file:
        for spec in sorted(times):
            times_file.write(f"{spec} {times[spec]}\n")
    os.replace(times_path + ".new", times_path)


def main():
    if len(sys.argv) == 4 and sys.argv[1] == "split" and sys.argv[2].isdigit() and int(sys.argv[2]) > 0:
        split(int(sys.argv[2]), sys.argv[3])
    elif len(sys.argv) >= 3 and sys.argv[1] == "times":
        record(sys.argv[2], sys.argv[3:])
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())

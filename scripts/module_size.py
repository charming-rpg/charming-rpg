#!/usr/bin/env python3
"""Where the browser's module spends its size, and which of it runs.

    scripts/module_size.py sizes MODULE
    scripts/module_size.py mark MODULE MARKED
    scripts/module_size.py coverage MODULE MARKS

MODULE is one of the browser's modules built with its function names, as scripts/module-sizes.sh
and scripts/module-coverage.sh build it. `sizes` groups its code by what it is
for. `mark` writes a copy in which each function, as it starts, sets a byte at
BASE plus its index in the module's own memory, so the copy needs nothing new
from the page. `coverage` reads the indices the page's tests saw set, one to a
line after the export which set them, and says what never ran.

Names are demangled with rustfilt (`cargo binstall rustfilt`). Sizes are of the
code section; gzipped sizes are estimates, each group compressed alone and
scaled to the whole.
"""
import collections
import gzip
import re
import shutil
import subprocess
import sys

# Below the data, at the bottom of the 1 MB stack, which grows down towards
# it: only a stack nearly 1 MB deep would reach the marks.
BASE = 1024

# What each part of the code is for, by the Charming crate and module in its
# name, first match wins. Generic code, such as a BTreeMap of points, counts
# for the Charming type it serves.
CAPABILITIES = [
    ("Reading the game definition", r"charming_rpg_dsl::model::.*(Deserial|Visitor)|(Deserial|Visitor).*charming_rpg_dsl::model::"),
    ("Game definition types (copying, freeing, lookups)", r"charming_rpg_dsl::model::"),
    ("Expressions: parsed form, evaluator, numbers, dice", r"charming_rpg_dsl::(expr|decimal|dice)::|charming_rpg_engine::eval::"),
    ("Maps: geometry, views, sight, paths", r"charming_rpg_dsl::(geometry|paths)::|charming_rpg_engine::(map_view|sight|maps)::"),
    ("World state: entities and attributes", r"charming_rpg_engine::(world|storage|timeline|view)::"),
    ("Character drafts and edits", r"charming_rpg_engine::(draft|edit|budget)::"),
    ("Sheets", r"charming_rpg_engine::sheet::"),
    ("Previews and Explain", r"charming_rpg_engine::(previews|explain)::"),
    ("The rest of the engine", r"charming_rpg_engine::"),
    ("The rest of charming-rpg-dsl", r"charming_rpg_dsl::"),
    ("The module's own calls", r"charming_rpg_wasm::|^(alloc|release|load|load_map|explain|preview|sheet_preview|measure|reach|warnings|choices|area)$"),
    ("Rust runtime: core, alloc, serde_json, allocator", r""),
]


def leb(b, i):
    r = s = 0
    while True:
        x = b[i]
        i += 1
        r |= (x & 0x7F) << s
        s += 7
        if x < 0x80:
            return r, i


def uleb(n):
    out = bytearray()
    while True:
        b, n = n & 0x7F, n >> 7
        out.append(b | (0x80 if n else 0))
        if not n:
            return bytes(out)


def sleb(n):
    out = bytearray()
    while True:
        b, n = n & 0x7F, n >> 7
        done = (n == 0 and not b & 0x40) or (n == -1 and b & 0x40)
        out.append(b | (0 if done else 0x80))
        if done:
            return bytes(out)


def sections(data):
    """Each section's id, and where its contents start and end."""
    i = 8
    while i < len(data):
        size, j = leb(data, i + 1)
        yield data[i], j, j + size
        i = j + size


def read(path):
    """The functions defined, in order: each one's demangled name and body."""
    data = open(path, "rb").read()
    bodies, names = [], {}
    for sid, start, end in sections(data):
        if sid == 2:
            sys.exit("The module imports something: function indices would need counting from them.")
        if sid == 10:
            count, p = leb(data, start)
            for _ in range(count):
                size, q = leb(data, p)
                bodies.append(data[q:q + size])
                p = q + size
        if sid == 0:
            n, k = leb(data, start)
            if data[k:k + n] == b"name":
                k += n
                while k < end:
                    sub = data[k]
                    size, k2 = leb(data, k + 1)
                    if sub == 1:
                        count, p = leb(data, k2)
                        for _ in range(count):
                            index, p = leb(data, p)
                            n, p = leb(data, p)
                            names[index] = data[p:p + n].decode("utf-8", "replace")
                            p += n
                    k = k2 + size
    if not names:
        sys.exit(f"{path} has no function names: build it as scripts/module-sizes.sh does.")
    mangled = [names.get(i, f"function {i}") for i in range(len(bodies))]
    if shutil.which("rustfilt"):
        out = subprocess.run(["rustfilt"], input="\n".join(mangled), capture_output=True, text=True, check=True)
        demangled = out.stdout.split("\n")[:len(mangled)]
    else:
        print("rustfilt not found, so names are mangled: `cargo binstall rustfilt`.\n")
        demangled = mangled
    return list(zip(demangled, bodies))


def capability(name):
    for label, pattern in CAPABILITIES:
        if re.search(pattern, name):
            return label
    return CAPABILITIES[-1][0]


def table(functions, ran=None):
    groups = collections.defaultdict(list)
    for k, (name, body) in enumerate(functions):
        groups[capability(name)].append((k, body))
    whole = sum(len(b) for _, b in functions)
    alone = {g: len(gzip.compress(b"".join(b for _, b in v), 9)) for g, v in groups.items()}
    scale = len(gzip.compress(b"".join(b for _, b in functions), 9)) / sum(alone.values())
    head = f"{'':<52} {'raw':>8} {'share':>6} {'gzipped':>8}"
    print(head + (f" {'never ran':>10}" if ran is not None else ""))
    for label, _ in CAPABILITIES:
        if label not in groups:
            continue
        raw = sum(len(b) for _, b in groups[label])
        line = f"{label:<52} {raw / 1000:6.0f}KB {100 * raw / whole:5.1f}% {alone[label] * scale / 1000:6.0f}KB"
        if ran is not None:
            unrun = sum(len(b) for k, b in groups[label] if k not in ran)
            line += f" {100 * unrun / raw:9.0f}%"
        print(line)


def definition_types(functions, only=None):
    """The game definition's types, by the code which reads them."""
    sizes = collections.Counter()
    for k, (name, body) in enumerate(functions):
        if capability(name) == CAPABILITIES[0][0] and (only is None or only(k)):
            for t in set(re.findall(r"charming_rpg_dsl::model::(\w+)", name)):
                sizes[t] += len(body)
    return sizes


def sizes(path):
    functions = read(path)
    whole = sum(len(b) for _, b in functions)
    print(f"{len(functions)} functions, {whole} bytes of code, "
          f"{len(gzip.compress(b''.join(b for _, b in functions), 9))} gzipped\n")
    table(functions)
    print("\nThe game definition's largest types, by the code reading them:")
    for t, size in definition_types(functions).most_common(12):
        print(f"  {size:>7}  {t}")


def mark(path, marked):
    data = open(path, "rb").read()
    out = bytearray(data[:8])
    count = 0
    for sid, start, end in sections(data):
        contents = data[start:end]
        if sid == 10:
            count, p = leb(contents, 0)
            new = bytearray(uleb(count))
            for k in range(count):
                size, q = leb(contents, p)
                body = contents[q:q + size]
                p = q + size
                groups, r = leb(body, 0)
                for _ in range(groups):
                    _, r = leb(body, r)
                    r += 1
                # i32.const address, i32.const 1, i32.store8
                stamp = b"\x41" + sleb(BASE + k) + b"\x41\x01\x3a\x00\x00"
                body = body[:r] + stamp + body[r:]
                new += uleb(len(body)) + body
            contents = bytes(new)
        out += bytes([sid]) + uleb(len(contents)) + contents
    open(marked, "wb").write(out)
    print(count)


def coverage(path, marks):
    functions = read(path)
    ran, first = set(), collections.Counter()
    for line in open(marks):
        if line.strip():
            export, index = line.split()
            if int(index) not in ran:
                ran.add(int(index))
                first[export] += 1
    whole = sum(len(b) for _, b in functions)
    run = sum(len(b) for k, (_, b) in enumerate(functions) if k in ran)
    print(f"{len(ran)} of {len(functions)} functions ran, {100 * run / whole:.0f}% of the code.")
    print("First reached through: " + ", ".join(f"{e} {n}" for e, n in first.most_common()) + "\n")
    table(functions, ran)
    print("\nThe largest functions which never ran, but for reading the definition:")
    never = sorted(((len(b), n) for k, (n, b) in enumerate(functions)
                    if k not in ran and capability(n) != CAPABILITIES[0][0]), reverse=True)
    for size, name in never[:25]:
        print(f"  {size:>6}  {name[:130]}")
    read_types = definition_types(functions, lambda k: k in ran)
    unread = [(s, t) for t, s in definition_types(functions).items() if t not in read_types]
    print("\nThe game definition's types never read, by the code which would read them:")
    print("  " + ", ".join(f"{t} {s}" for s, t in sorted(unread, reverse=True)))


if __name__ == "__main__":
    commands = {"sizes": (sizes, 1), "mark": (mark, 2), "coverage": (coverage, 2)}
    if len(sys.argv) < 2 or sys.argv[1] not in commands or len(sys.argv) != commands[sys.argv[1]][1] + 2:
        sys.exit(__doc__)
    commands[sys.argv[1]][0](*sys.argv[2:])

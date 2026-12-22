#!/usr/bin/env python3
"""Which workspace crates a change to Cargo.lock reaches.

Prints the names of the workspace crates whose dependencies, as the lock file
lists them, include a package which differs between the lock at HEAD and the
one in the working tree (added, removed, or a different version, source,
checksum or dependency list). A crate's dependencies are followed through the
whole lock, for every feature and target, so a crate is never left out which
a change could reach, though one may be run which it could not.

Prints `all` when it cannot tell, e.g. no lock at HEAD. Used by
`scripts/test.sh changed` (see Tests by group in AGENTS.md).
"""
import subprocess
import sys
import tomllib


def packages(text):
    """name+version -> (the package's entry, its dependency keys)"""
    pkgs = tomllib.loads(text).get("package", [])
    by_name = {}
    for p in pkgs:
        by_name.setdefault(p["name"], []).append(p)

    def key(p):
        return f'{p["name"]} {p["version"]}'

    def dep_key(dep):
        # "name", "name version" or "name version (source)"
        parts = dep.split(" ")
        if len(parts) == 1:
            return key(by_name[parts[0]][0])
        return f"{parts[0]} {parts[1]}"

    return {
        key(p): (
            {k: v for k, v in p.items() if k != "dependencies"},
            sorted(p.get("dependencies", [])),
            [dep_key(d) for d in p.get("dependencies", [])],
        )
        for p in pkgs
    }


def closure(pkgs, start):
    seen, todo = set(), [start]
    while todo:
        k = todo.pop()
        if k in seen or k not in pkgs:
            continue
        seen.add(k)
        todo.extend(pkgs[k][2])
    return seen


def main():
    old = subprocess.run(
        ["git", "show", "HEAD:Cargo.lock"], capture_output=True, text=True
    )
    if old.returncode != 0:
        print("all")
        return
    new_pkgs = packages(open("Cargo.lock").read())
    old_pkgs = packages(old.stdout)
    changed = {
        k
        for k in set(new_pkgs) | set(old_pkgs)
        if new_pkgs.get(k, (None, None))[:2] != old_pkgs.get(k, (None, None))[:2]
    }
    out = []
    for k, (entry, _, _) in sorted(new_pkgs.items()):
        if "source" in entry or not entry["name"].startswith("charming"):
            continue  # a workspace member has no source
        reach = closure(new_pkgs, k) | closure(old_pkgs, k)
        if reach & changed:
            out.append(entry["name"])
    print(" ".join(out))


if __name__ == "__main__":
    try:
        main()
    except Exception as e:  # unreliable: run everything
        print(f"lock analysis failed: {e}", file=sys.stderr)
        print("all")

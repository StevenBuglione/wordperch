"""Refuse a push to main that adds a server migration numbered at or below one main already has.

The server validates the history as Flyway does with outOfOrder off (crates/wordperch-store/src/history.rs): it
refuses to start a database that has applied a later migration than one it has never seen, so a late lower number
strands every database upgraded in between.
"""
import re
import subprocess
import sys

MIGRATIONS = "crates/wordperch-store/migrations"
VERSION = re.compile(r"V(\d+)__[^/]*\.sql")


def versions(commit):
    names = subprocess.check_output(["git", "ls-tree", "--name-only", commit, MIGRATIONS + "/"],
                                    text=True, stderr=subprocess.DEVNULL).split()
    found = {}
    for name in names:
        match = VERSION.fullmatch(name.rsplit("/", 1)[-1])
        if match:
            found[name.rsplit("/", 1)[-1]] = int(match.group(1))
    return found


def late(lines):
    for line in lines:
        _, tip, ref, old = line.split()
        if ref != "refs/heads/main" or not tip.strip("0") or not old.strip("0"):
            continue
        before, after = versions(old), versions(tip)
        if not before:
            continue
        newest = max(before.values())
        for name, number in sorted(after.items(), key=lambda item: item[1]):
            if name not in before and number <= newest:
                yield name, newest


def main():
    try:
        problems = list(late(sys.stdin))
    except subprocess.CalledProcessError:
        print("Cannot read the migrations on the remote main. Fetch it and retry.", file=sys.stderr)
        return 1
    for name, newest in problems:
        print(f"{name} is numbered at or below V{newest}, which main already has. "
              f"Renumber it above V{newest}; databases already at V{newest} would refuse to start.",
              file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())

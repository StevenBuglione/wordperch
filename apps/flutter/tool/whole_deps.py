"""Keeps a build that was cut off from hiding later changes.

Flutter notes in a .d file what each part of a build was made from. A build that is cut off can leave one empty.
Flutter then only prints "Invalid depfile", takes the part for finished and never makes it again, so an old
main.dart.wasm would be packed beside a new main.dart.js.

A list cut off in the middle can't be told from a whole one. So a build that ends well leaves a note, the next one
takes it away before it starts, and without the note none of the lists is trusted.

    whole_deps.py tidy STAGE    before the build: throws away what can't be trusted; Flutter makes those parts again
    whole_deps.py check STAGE   after the build: fails when a list is damaged, and otherwise leaves the note
"""
import pathlib
import sys

NOTE = ".build-whole"
# Another number makes every folder start clean once.
VERSION = "1\n"


def lists(stage):
    return sorted(pathlib.Path(stage).glob(".dart_tool/flutter_build/*/*.d"))


def damaged(stage):
    """The files Flutter can't read: it wants exactly one ": " between what was made and what it was made from."""
    return [file for file in lists(stage) if file.read_text(errors="replace").count(": ") != 1]


def tidy(stage):
    note = pathlib.Path(stage) / NOTE
    ended_well = note.is_file() and note.read_text() == VERSION
    doubtful = damaged(stage) if ended_well else lists(stage)
    note.unlink(missing_ok=True)
    for file in doubtful:
        file.unlink()
    if doubtful:
        print(f"The last build here was cut off or is from an older tool, so everything is compiled again "
              f"({len(doubtful)} lists thrown away).")
    return 0


def check(stage):
    broken = damaged(stage)
    for file in broken:
        print(f"The build left a damaged {file.name}, so the reader may hold old code. Build it again.", file=sys.stderr)
    if broken:
        return 1
    (pathlib.Path(stage) / NOTE).write_text(VERSION)
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in ("tidy", "check"):
        sys.exit("usage: whole_deps.py tidy|check STAGE")
    sys.exit({"tidy": tidy, "check": check}[sys.argv[1]](sys.argv[2]))

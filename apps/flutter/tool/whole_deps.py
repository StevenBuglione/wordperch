"""Keeps a build that was cut off from hiding later changes.

Flutter notes in a .d file what each part of a build was made from. A build that is cut off can leave one empty.
Flutter then only prints "Invalid depfile", takes the part for finished and never makes it again, so an old
main.dart.wasm would be packed beside a new main.dart.js.

    whole_deps.py tidy STAGE    throws the damaged files away; Flutter makes their parts again
    whole_deps.py check STAGE   fails when the build left one
"""
import pathlib
import sys


def damaged(stage):
    """The files Flutter can't read: it wants exactly one ": " between what was made and what it was made from."""
    found = pathlib.Path(stage).glob(".dart_tool/flutter_build/*/*.d")
    return sorted(file for file in found if file.read_text(errors="replace").count(": ") != 1)


def main(task, stage):
    broken = damaged(stage)
    if task == "tidy":
        for file in broken:
            file.unlink()
            print(f"An earlier build was cut off, so its part is made again: {file.name}")
        return 0
    for file in broken:
        print(f"The build left a damaged {file.name}, so the reader may hold old code. Build it again.", file=sys.stderr)
    return 1 if broken else 0


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in ("tidy", "check"):
        sys.exit("usage: whole_deps.py tidy|check STAGE")
    sys.exit(main(*sys.argv[1:]))

#!/usr/bin/env python3
"""List the letter files Flutter's web engine asks for, and the characters in each, from the Flutter SDK's own table.

    tools/letters/table.py write FLUTTER_ROOT   # after a Flutter upgrade: writes tools/letters/table.txt
    tools/letters/table.py check FLUTTER_ROOT   # fails when table.txt is not that SDK's table

Each line is a file's address and its characters, as runs in hexadecimal: the distance from the end of the run before,
and the run's length less one after a dash when it has more than one. tools/letters/cut.py cuts the files from it.
"""
from pathlib import Path
import re
import sys

TABLE = Path(__file__).resolve().parent / "table.txt"
SOURCE = "bin/cache/flutter_web_sdk/lib/_engine/engine/font_fallback_data.dart"
LAST = 0x110000


def packed(source, name):
    """The text of one Dart constant, which is written as many quoted pieces."""
    body = source[source.index(f"const String {name} ="):]
    body = body[:re.search(r"^\s*('[^'\n]*')?;", body, re.M).end()]
    return "".join(re.findall(r"^\s*'([^']*)'", body, re.M))


def sets(text):
    """The engine's sets of fonts. A letter ends a number written in base 26 with decimal digits before it."""
    for one in text.split(","):
        fonts, last, high = [], -1, 0
        for mark in map(ord, one):
            if 97 <= mark < 123:
                last += high * 26 + mark - 97 + 1
                fonts.append(last)
                high = 0
            else:
                high = high * 10 + mark - 48
        yield fonts


def ranges(text):
    """Every range of characters and the set of fonts that has it."""
    start, high, size = 0, 0, 1
    for mark in map(ord, text):
        if 65 <= mark < 91:
            yield start, start + size, high * 26 + mark - 65
            start, high, size = start + size, 0, 1
        elif 97 <= mark < 123:
            high, size = 0, high * 26 + mark - 97 + 2
        else:
            high = high * 10 + mark - 48
    if start != LAST:
        raise ValueError("Flutter changed how its letter table is written")


def fonts(source):
    """The address and characters of every font. One in parts is `whole`: too large to send, and its parts cover it."""
    listed = source[source.index("getFallbackFontList()"):source.index("const String encodedFontSets")]
    found = []
    for entry in listed.split("NotoFont(")[1:]:
        _, address = re.match(r"\s*'([^']+)',\s*'([^']+)'", entry).groups()
        found.append((address, "slices:" in entry, []))
    groups = list(sets(packed(source, "encodedFontSets")))
    for start, end, group in ranges(packed(source, "encodedFontSetRanges")):
        for font in groups[group]:
            found[font][2].extend(range(start, end))
    return found


def written(points):
    out, before, at = [], 0, 0
    while at < len(points):
        end = at
        while end + 1 < len(points) and points[end + 1] == points[end] + 1:
            end += 1
        out.append(f"{points[at] - before:x}" + (f"-{end - at:x}" if end > at else ""))
        before, at = points[end], end + 1
    return " ".join(out)


def read(line):
    """A line of the table, back as an address and its characters."""
    address, *runs = line.split()
    points, last = [], 0
    for run in runs:
        gap, _, more = run.partition("-")
        first = last + int(gap, 16)
        last = first + int(more or "0", 16)
        points.extend(range(first, last + 1))
    return address, points


def table(source):
    return "".join(f"{address} {written(points)}\n" for address, whole, points in fonts(source)
                   if not whole and not address.startswith("notocoloremoji/"))


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in ("write", "check"):
        sys.exit(__doc__)
    now = table((Path(sys.argv[2]) / SOURCE).read_text(encoding="utf-8"))
    if sys.argv[1] == "write":
        TABLE.write_text(now)
    elif TABLE.read_text() != now:
        sys.exit("This Flutter asks for other letter files. Run tools/letters/table.py write FLUTTER_ROOT, then build again.")


if __name__ == "__main__":
    main()

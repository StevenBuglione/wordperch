#!/usr/bin/env python3
"""Every text in the app's catalogs is used by the app (#139).

The app reads each text through a getter with a fixed name, so a name that stands nowhere in apps/flutter/lib is a text
nobody can see. Words chosen while the app runs are chosen between getters, and each of those names stands in the code.
A name something else in the app also has counts as used, so a text can slip past but is never named wrongly.

  python3 tools/i18n/unused_texts.py            Names each unused text and stops if there is one.
  python3 tools/i18n/unused_texts.py --remove   Takes them out of every language. Then run tools/i18n/catalog pseudo
                                                and tools/i18n/flutter_catalog.py.
"""
import json
from pathlib import Path
import re
import runpy
import sys

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps/flutter"
LABELS = APP / "l10n/reader.json"
ENTRY = re.compile(r'[ \t]*<(string|plurals|string-array) name="([^"]+)"[^>]*?(?:/>|>.*?</\1>)[ \t]*\n?', re.DOTALL)
PART = re.compile(r"(?P<note>[ \t]*<!--.*?-->[ \t]*\n?)|(?P<entry>" + ENTRY.pattern.replace(r"\1", r"\3") + ")",
                  re.DOTALL)


def named():
    """Every name in the app's own code. The generated list of all texts doesn't count."""
    return {name for path in (APP / "lib").rglob("*.dart") if path.name != "messages.g.dart"
            for name in re.findall(r"\w+", path.read_text())}


def unused(catalog):
    """Texts neither the app nor the page and phone around it use."""
    outside = {*catalog["PAGE"], *catalog["WORKER"], *catalog["PERMISSIONS"].values(), *catalog["SHORTCUTS"],
               *catalog["PHRASES"]}
    return sorted(set(catalog["strings"]()) - named() - outside)


def without(source, gone, name):
    """The catalog without the texts in `gone`, and without a note that is left with no text of its own.

    A note that explains a placeholder, such as %1$s, belongs to the texts with one up to the next note. Any other note
    heads a section, which goes on past the placeholders' notes in it.
    """
    start = source.index("<resources>") + len("<resources>\n")
    out, at, notes = [source[:start]], start, []

    def close(section):
        while notes and (section or notes[-1]["placeholder"]):
            note = notes.pop()
            if note["took"] and not note["kept"]:
                out[note["place"]] = ""

    for part in PART.finditer(source, start):
        out.append(source[at:part.start()])
        at = part.end()
        if part["note"]:
            placeholder = bool(re.search(r"%\d", part[0]))
            close(section=not placeholder)
            out.append(part[0])
            notes.append({"place": len(out) - 1, "placeholder": placeholder, "took": False, "kept": False})
            continue
        goes = name(re.search(r'name="([^"]+)"', part[0])[1]) in gone
        for note in notes:
            if goes:
                note["took"] = True
            elif not note["placeholder"] or re.search(r"%\d", part[0]):
                note["kept"] = True
        if not goes:
            out.append(part[0])
    close(section=True)
    text = "".join(out) + source[at:]
    text = re.sub(r"\n(?:[ \t]*\n){2,}", "\n\n", text)
    text = re.sub(r"<resources>\n(?:[ \t]*\n)+", "<resources>\n", text)
    return re.sub(r"\n(?:[ \t]*\n)+</resources>", "\n</resources>", text)


def remove(gone, name):
    for path in sorted((APP / "i18n").glob("*/values*/*.xml")):
        before = path.read_text()
        after = without(before, gone, name)
        if after != before:
            path.write_text(after)
    labels = json.loads(LABELS.read_text())
    LABELS.write_text(json.dumps({key: value for key, value in labels.items() if key not in gone},
                                 ensure_ascii=False, indent=2) + "\n")


def main(args):
    if args not in ([], ["--remove"]):
        raise SystemExit(__doc__)
    catalog = runpy.run_path(str(ROOT / "tools/i18n/flutter_catalog.py"))
    gone = unused(catalog)
    if args:
        remove(set(gone), catalog["name"])
        print(f"{len(gone)} texts removed. Now run tools/i18n/catalog pseudo and tools/i18n/flutter_catalog.py.")
    elif gone:
        print(*gone, sep="\n")
        raise SystemExit(f"{len(gone)} texts are used nowhere in apps/flutter/lib. Use them, or take them out with "
                         "python3 tools/i18n/unused_texts.py --remove.")


if __name__ == "__main__":
    main(sys.argv[1:])

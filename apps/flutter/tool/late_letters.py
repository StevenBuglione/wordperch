"""Leave the letters the web reader's first page doesn't need out of the browser's opening list, and check licences.

Flutter loads every font its manifest names before it draws anything. The reader brings these itself, afterwards.
"""
import json
from pathlib import Path
import re
import sys

APP = Path(__file__).resolve().parent.parent


def late(app):
    source = (app / "lib/data/late_letters.dart").read_text(encoding="utf-8")
    return set(re.findall(r"asset: '(assets/[\w.-]+\.ttf)'", source))


def trim(families, names):
    kept = [{**family, "fonts": [f for f in family["fonts"] if f["asset"] not in names]} for family in families]
    return [family for family in kept if family["fonts"]]


def unlicensed(app, families):
    """Fonts the built reader ships that its licences page doesn't list. A package brings its own licence."""
    source = (app / "lib/reader/licences.dart").read_text(encoding="utf-8")
    listed = {name.replace(" ", "") for name in re.findall(r"'([^']+)': 'assets/", source)}
    return [f["family"] for f in families
            if not f["family"].startswith("packages/") and f["family"].replace(" ", "") not in listed]


def main(app, built):
    names = late(app)
    manifest = built / "assets/FontManifest.json"
    families = json.loads(manifest.read_text(encoding="utf-8"))
    listed = set(re.findall(r"- asset: (\S+)", (app / "pubspec.yaml").read_text(encoding="utf-8")))
    if not names or not names <= listed:
        raise SystemExit(f"The late letters {sorted(names - listed)} are not among the app's fonts.")
    for name in names:
        if not (built / "assets" / name).is_file():
            raise SystemExit(f"{name} is not in the built reader.")
    if bare := unlicensed(app, families):
        raise SystemExit(f"The licences page doesn't list {', '.join(bare)}.")
    manifest.write_text(json.dumps(trim(families, names), separators=(",", ":")), encoding="utf-8")


if __name__ == "__main__":
    main(APP, Path(sys.argv[1]))

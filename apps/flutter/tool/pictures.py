"""Check that a built web reader holds every picture the app's code names."""

import re
import sys
from pathlib import Path

APP = Path(__file__).resolve().parent.parent
LEFT_OUT = {"studio", "experiments"}
NAMED = re.compile(r"""['"](assets/(?:\$\{[^}]*\}|\$\w+|[\w./-])+)['"]""")
PICTURE = re.compile(r"\.(?:jpe?g|png|webp|gif|svg)$")


def named(app):
    """Each picture the reader's code names, with the parts it fills in as `*`."""
    found = {}
    for source in sorted((app / "lib").rglob("*.dart")):
        place = source.relative_to(app / "lib")
        if place.parts[0] in LEFT_OUT or place.name == "studio.dart":
            continue
        for name in NAMED.findall(source.read_text(encoding="utf-8")):
            if PICTURE.search(name):
                found[re.sub(r"\$\{[^}]*\}|\$\w+", "*", name)] = str(place)
    return found


def missing(app, built):
    """What the reader would ask for and not find."""
    lost = []
    for name, place in named(app).items():
        pictures = sorted(app.glob(name))
        if not pictures:
            lost.append(f"{name}, named in {place}, matches no picture in the app")
        for picture in pictures:
            path = picture.relative_to(app)
            copy = built / "assets" / path
            if not copy.is_file() or copy.read_bytes() != picture.read_bytes():
                lost.append(f"{path}, named in {place}, is not in the built reader")
    return lost


if __name__ == "__main__":
    lost = missing(APP, Path(sys.argv[1]))
    if lost:
        sys.exit("Pictures missing from the web reader:\n  " + "\n  ".join(lost))
    print(f"The web reader holds every picture the app names ({len(named(APP))} names).")

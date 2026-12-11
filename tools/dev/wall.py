#!/usr/bin/env python3
"""Build your server's sign-in wall into the app.

Fetches the covers your server shows behind sign-in (/api/v2/showcase), shrinks each to a 240 px
JPEG and writes them, with an index, to ui/kit/src/commonMain/composeResources/files/wall/. That
folder is git-ignored. Needs ImageMagick (`magick`) on the PATH.

    python3 -I tools/dev/wall.py [server]      # default http://127.0.0.1:18790
"""
import json
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WALL = ROOT / "ui/kit/src/commonMain/composeResources/files/wall"


def main() -> int:
    server = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:18790").rstrip("/")
    magick = shutil.which("magick")
    if not magick:
        print("Put ImageMagick on the PATH, e.g. nix-shell -p imagemagick.", file=sys.stderr)
        return 1
    with urllib.request.urlopen(f"{server}/api/v2/showcase", timeout=20) as reply:
        paths = [p for p in json.load(reply).get("covers", []) if p.startswith("showcase/")]
    if not paths:
        print("The server has no wall yet: open the library on a device first, or turn the wall on in admin.", file=sys.stderr)
        return 1
    WALL.mkdir(parents=True, exist_ok=True)
    for old in WALL.glob("*.jpg"):
        old.unlink()
    names = []
    for n, path in enumerate(paths):
        with urllib.request.urlopen(f"{server}/api/v2/{path}", timeout=20) as reply:
            image = reply.read()
        name = f"{n:02d}.jpg"
        subprocess.run([magick, "-", "-resize", "240x360^", "-gravity", "center", "-extent", "240x360",
                        "-strip", "-quality", "80", str(WALL / name)], input=image, check=True, timeout=60)
        names.append(name)
    (WALL / "index.txt").write_text("\n".join(names) + "\n")
    print(f"Wrote {len(names)} covers to {WALL.relative_to(ROOT)}. Rebuild the app to include them.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

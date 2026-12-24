#!/usr/bin/env python3
"""Cut the letter files of tools/letters/table.txt from the pinned Noto fonts. `nix build .#reader-letters` runs it.

    cut.py TABLE NOTO_FOLDER NOTO_CJK_COLLECTION LICENCE OUT

The files go in OUT/<digest>/, where the digest is of everything in them, so a browser may keep one for good.
"""
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

from table import read

# The place of each language in Noto Sans CJK's collection.
CJK = {"notosansjp": 0, "notosanskr": 1, "notosanssc": 2, "notosanstc": 3, "notosanshk": 4}
# Flutter fetches Roboto at every start, before it draws. WordPerch never uses it, so it gets one with only a space.
ROBOTO = "roboto/v32/KFOmCnqEu92Fr1Me4GZLCzYlKw.woff2"


def regular(job):
    """A font at its regular weight, without the other weights it can take."""
    path, place, to = job
    font = TTFont(path, fontNumber=place, lazy=False)
    if "fvar" in font:
        axes = {axis.axisTag: 400 if axis.axisTag == "wght" else axis.defaultValue for axis in font["fvar"].axes}
        font = instancer.instantiateVariableFont(font, axes, inplace=True)
    font.save(to)


def cut(job):
    path, points, to = job
    options = subset.Options(flavor="woff2", hinting=False, notdef_outline=True, name_IDs=[0, 1, 2, 13, 14])
    options.drop_tables += ["vhea", "vmtx", "VORG", "BASE", "meta"]
    font = subset.load_font(path, options)
    letters = subset.Subsetter(options)
    letters.populate(unicodes=points)
    letters.subset(font)
    to.parent.mkdir(parents=True, exist_ok=True)
    subset.save_font(font, str(to), options)


def main():
    table, noto, cjk, licence, out = map(Path, sys.argv[1:])
    kept = {re.sub(r"(-Regular)?\.(ttf|otf)$", "", path.name).lower(): path for path in noto.iterdir()}
    files = [read(line) for line in table.read_text().splitlines()]
    with tempfile.TemporaryDirectory() as scratch, ProcessPoolExecutor(int(os.environ.get("NIX_BUILD_CORES") or 0) or None) as pool:
        scratch = Path(scratch)
        families = sorted({address.split("/")[0] for address, _ in files})
        missing = [family for family in families if family not in CJK and family not in kept]
        if missing:
            sys.exit(f"The pinned Noto fonts have no {', '.join(missing)}")
        list(pool.map(regular, [(cjk, CJK[family], scratch / family) if family in CJK else (kept[family], 0, scratch / family)
                                for family in families]))
        made = scratch / "out"
        jobs = [(scratch / address.split("/")[0], points, made / address) for address, points in files]
        list(pool.map(cut, [*jobs, (scratch / "notosans", [0x20], made / ROBOTO)]))
        shutil.copyfile(licence, made / "OFL.txt")
        digest = sha256()
        for path in sorted(path for path in made.rglob("*") if path.is_file()):
            digest.update(path.relative_to(made).as_posix().encode() + b"\0" + sha256(path.read_bytes()).digest())
        shutil.copytree(made, out / digest.hexdigest()[:16])


if __name__ == "__main__":
    main()

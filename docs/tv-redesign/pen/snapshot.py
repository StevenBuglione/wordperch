"""Read a Wordperch gateway into the private Pen review directory."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import ssl
import subprocess
import shutil
from urllib import request
from urllib.parse import urlsplit

from browse_catalog import browse_catalog
from library_design import build
from chapter_guide import load_guide

HERE = Path(__file__).resolve().parent
OUT = HERE / "local-library"


def snapshot(base, ca):
    address = urlsplit(base)
    if (
        address.scheme != "https"
        or not address.hostname
        or address.query
        or address.fragment
        or address.username
    ):
        raise ValueError("Use the HTTPS base address of the Wordperch gateway")
    ctx = ssl.create_default_context(cafile=ca)

    def get(path):
        with request.urlopen(
            base.rstrip("/") + "/" + path, context=ctx, timeout=30
        ) as response:
            return response.read()

    with ThreadPoolExecutor(4) as pool:
        library, notes, boards, resume = [
            json.loads(body) if body else None
            for body in pool.map(get, ["library", "notes", "tv/boards", "resume"])
        ]

    assets = OUT / "assets"
    assets.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(
        HERE / "assets" / "history-bindery.webp", assets / "history-bindery.webp"
    )
    pictures = {}
    for book in library:
        if book.get("cover") and re.fullmatch(r"[0-9]+", str(book["id"])):
            pictures["cover-" + str(book["id"])] = "covers/" + str(book["id"])
    for board in boards:
        image = board.get("image", "")
        if re.fullmatch("/tv/assets/[0-9a-f]{32}", image):
            pictures["art-" + board["id"]] = image[1:]

    def photo(entry):
        name, path = entry
        try:
            data = get(path)
            if not data:
                raise ValueError("Empty image")
            size = "1280x900>" if name.startswith("art-") else "460x680>"
            converted = subprocess.run(
                [
                    "magick",
                    "-limit",
                    "memory",
                    "128MiB",
                    "-",
                    "-auto-orient",
                    "-thumbnail",
                    size,
                    "-strip",
                    "-quality",
                    "86",
                    "webp:-",
                ],
                input=data,
                stdout=subprocess.PIPE,
                check=True,
            ).stdout
            (assets / (name + ".webp")).write_bytes(converted)
            return name
        except (ValueError, OSError, subprocess.CalledProcessError) as exc:
            print(f"Artwork unavailable for {name}: {exc}")
            return None

    with ThreadPoolExecutor(4) as pool:
        available = set(pool.map(photo, pictures.items()))
    readers = {}
    for record in (OUT / "reader-cache").glob("*.meta.json"):
        meta = json.loads(record.read_text())
        if (OUT / "editions" / (meta["id"] + ".json")).is_file():
            meta["guide"] = load_guide(OUT, meta)
            readers[meta["id"]] = meta
    chapter_index = {
        k: [{"title": s["title"], "start": s["start"]} for s in v["sections"]]
        for k, v in readers.items()
    }
    doc, search = build(library, notes, boards, resume or {}, available, readers)
    for name, value in [
        ("Wordperch-Kavita.pen", doc),
        ("search.json", search),
        (
            "browse.json",
            browse_catalog(
                library, notes, boards, resume or {}, available, readers, assets
            ),
        ),
        ("chapters.json", chapter_index),
    ]:
        tmp = OUT / (name + ".tmp")
        tmp.write_text(json.dumps(value, ensure_ascii=False, indent=2))
        tmp.replace(OUT / name)
    print(
        f"{len(library)} books, {len(notes)} notes, {len(boards)} boards, "
        f"{len(available - {None})} images, {len(doc['children'][0]['children'])} screens"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gateway")
    parser.add_argument("--ca", help="Trusted issuing CA for a private gateway")
    args = parser.parse_args()
    snapshot(args.gateway, args.ca)

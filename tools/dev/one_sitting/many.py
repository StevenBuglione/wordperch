"""A third reader with 6,001 made-up books by 2,301 authors, to scroll through on a real phone, and what the phone then said
about its frames (#376). Alex and Blair don't see these books."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import tempfile

from . import books, words
from .place import Refused
from .shelf import invite

ROBIN, LIBRARY = "Robin", "A big library"
BOOKS, AUTHORS, SERIES, COVERS = 6_001, 2_301, 300, 96
FIRST = ("Ada Bram Cleo Dov Edda Finn Greta Hugo Ines Jory Kit Lena Mara Nils Oona Piet Quin Rosa Sven Tilda Una Viggo Wren Xenia Yara Zeno "
         "Alma Bo Cora Dirk Elsa Falk Gwen Hanne Ivo Juno Karl Liv Mats Nora Otto Pia Rolf Saga Tove Ulf Vera Wim").split()
LAST = ("Ashdown Ambler Birch Bellweather Calder Crowhurst Dunmore Drift Eastness Elderfield Fairlight Fenwick Garrow Gullane Harrow Hollin Ibsley "
        "Inchmore Jessop Juniper Kestrel Kingsway Larkfield Loom Marchwood Merrow Netherby Northcote Oakes Orchard Pellow Quarrie Quill Ravenhall "
        "Rushmere Saltmarsh Selwyn Thornbury Tidewell Underhill Upwey Vance Venn Wexcombe Winterbourne Yarrow Yelland Zeal").split()
OF = "Amber Bitter Copper Distant Early Fallen Golden Hollow Iron Kind Little Middle Narrow Open Patient Quiet Restless Silver Third Upper Velvet Winter".split()
WHAT = ("Anchor Bridge Candle Door Engine Ferry Garden Harbour Island Journey Kitchen Ladder Mirror Needle Orchard Parcel River Station Tide "
        "Umbrella Valley Window").split()
FORMS = ("The {} {}", "A {} {}", "{} {}", "The {} {} Returns", "Beyond the {} {}", "Letters from the {} {}", "The Last {} {}", "Under a {} {}",
         "The Keeper of the {} {}", "One {} {}", "The {} {} at Night", "Songs of the {} {}", "The House with the {} {}")


def shelf():
    """Every book as title, author, series and number. Always the same ones: 300 series of five, one book each for the other
    authors, and the rest spread over all of them."""
    authors = [f"{FIRST[(n + n // len(LAST)) % len(FIRST)]} {LAST[n % len(LAST)]}" for n in range(AUTHORS)]
    titles = [form.format(of, what) for form in FORMS for of in OF for what in WHAT][:BOOKS]
    alone = SERIES * 5 + AUTHORS - SERIES
    made = []
    for n, title in enumerate(titles):
        if n < SERIES * 5:
            author = authors[n // 5]
            made.append((title, author, f"{author.split()[0]}’s {OF[n // 5 % len(OF)]} Road", n % 5 + 1))
        else:
            made.append((title, authors[n - SERIES * 4 if n < alone else n * 7 % AUTHORS], None, None))
    return made


def covers(folder):
    """Covers without words, because each is on more than sixty books."""
    def one(n):
        tones = [f"0x{(n * step + add) % 200 + 20:02x}{(n * step * 3 + add) % 180 + 20:02x}{(n * step * 7 + add) % 190 + 20:02x}" for step, add in ((37, 11), (53, 90))]
        path = folder / f"{n}.jpg"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
                        f"gradients=size=600x900:c0={tones[0]}:c1={tones[1]}:x0=0:y0=0:x1=600:y1=900:duration=1:speed=0.00001",
                        "-frames:v", "1", "-q:v", "4", str(path)], check=True)
        return path
    with ThreadPoolExecutor(4) as several:
        return list(several.map(one, range(COVERS)))


def write(folder):
    folder.mkdir(parents=True)
    text = words.chapters_of_night(1)[0][1][:6]
    with tempfile.TemporaryDirectory() as drawn:
        pictures = covers(Path(drawn))
        for n, (title, author, series, number) in enumerate(shelf()):
            books.epub(folder / f"{n:04}.epub", title, author, [("One", books.paragraphs(text))], pictures[n % COVERS], series, number)


def only(site, admin, reader, libraries):
    path = f"admin/readers/{reader}/permissions"
    held = site.ask(path, admin)["permissions"]
    site.ask(path, admin, {**held, "libraries": libraries}, method="PUT")


def add(site, admin, made, say):
    before = site.ask("admin/libraries", admin)["libraries"]
    if not before:
        raise Refused("fill the server first.")
    if any(one["name"] == LIBRARY for one in before):
        raise Refused("it has the big library already.")
    readers = site.ask("admin/readers", admin)["readers"]
    who, _ = invite(site, admin, ROBIN, ROBIN)
    mine = site.ask("me", who)["id"]
    found = site.ask("admin/libraries", admin, dict(name=LIBRARY, provider="managed", location=LIBRARY))["libraries"]
    big = next(one["id"] for one in found if one["name"] == LIBRARY)
    for one in readers:
        only(site, admin, one["id"], [library["id"] for library in before])
    only(site, admin, mine, [big])
    say(f"Copying {BOOKS:,} books…")
    site.put_library(made, LIBRARY)
    site.ask(f"admin/libraries/{big}/scan", admin, {})
    site.until("listed all of them", lambda: site.ask("books?limit=1", who)["total"] == BOOKS, 3_600)
    authors = len(site.ask("authors", who)["authors"])
    if authors != AUTHORS:
        raise RuntimeError(f"the server lists {authors} authors")
    say(f"{ROBIN} has {BOOKS:,} books by {AUTHORS:,} authors.")


def measured(site):
    if ROBIN not in site.told()["accounts"]:
        raise Refused("there is no big library. Add it with `many`.")
    return summed(site.frames(site.ask("me", site.sign_in(ROBIN))["id"]))


def summed(records):
    """One line for each device and page. [records] are what the server keeps of a device's reports, as JSON."""
    told = defaultdict(lambda: [0, 0, 0, 0])
    for text in records:
        fields = json.loads(text)
        shown, slow, frozen, longest = (int(fields[f"wordperch.frames{part}"]) for part in ("", ".slow", ".frozen", ".longest.ms"))
        # A web page doesn't know the phone it is on, so the reader there reports only that it is one.
        device = fields.get("device.model.identifier") or ("a browser" if fields.get("os.name") == "web" else "?")
        one = told[device, fields.get("os.version") or "?", fields.get("app.version") or "?", fields.get("app.screen.name") or "?"]
        one[:] = one[0] + shown, one[1] + slow, one[2] + frozen, max(one[3], longest)
    return [f"{model}, system {system}, app {app}, {page}: {slow} of {shown} frames late ({100 * slow / max(shown, 1):.1f} %), {frozen} frozen, longest {longest} ms"
            for (model, system, app, page), (shown, slow, frozen, longest) in sorted(told.items())]

"""Editable chapter rails, their focus preview and the book's companion material."""

import json
import re

from library_design import (
    BG,
    CLEAR,
    GOLD,
    MUTED,
    WHITE,
    chip,
    frame,
    gradient,
    label,
    picture,
    rect,
    short,
    text,
)


def load_guide(out, book):
    source = out / "reader-cache" / (book["id"] + ".chapters.json")
    if not source.is_file():
        return None
    pack = json.loads(source.read_text())
    if pack.get("edition") != book["edition"]:
        return None
    starts = {s["start"]: i for i, s in enumerate(book["sections"])}
    seen = set()
    groups = []
    for part in pack["parts"]:
        cards = []
        for item in part["chapters"]:
            start, asset = item["start"], item["asset"]
            if (
                start not in starts
                or start in seen
                or not re.fullmatch(r"[a-zA-Z0-9_-]+", asset)
            ):
                raise ValueError(f"Invalid chapter card at {start}")
            if not (out / "assets" / (asset + ".webp")).is_file():
                return None  # A partially prepared edition keeps its working contents.
            i = starts[start]
            end = (
                book["sections"][i + 1]["start"]
                if i + 1 < len(book["sections"])
                else book["wordCount"]
            )
            cards.append(
                {key: item[key] for key in ("title", "teaser", "asset", "start")}
                | {"section": book["sections"][i]["title"], "end": end}
            )
            seen.add(start)
        if cards:
            groups.append({"name": part["name"], "chapters": cards})
    return {"edition": book["edition"], "parts": groups} if groups else None


def chapter_rows(meta):
    """Three cards fit comfortably across the 10-foot interface."""
    root = "TV contents " + meta["id"]
    pages = []
    for part in meta["guide"]["parts"]:
        cards = part["chapters"]
        for i in range(0, len(cards), 3):
            route = root if not pages else f"{root} / {len(pages) + 1}"
            pages.append(
                {"route": route, "part": part["name"], "cards": cards[i : i + 3]}
            )
    return pages


def chapter_tile(item, x, y, w, h, action, initial=False):
    layers = [
        picture(item["asset"], 0, 0, w, h - 85, 10),
        text(item["section"].upper(), 1, h - 77, w - 6, 13, MUTED, 630, tracking=1),
        text(item["title"], 0, h - 57, w - 5, 21, WHITE, 620, tracking=-0.65),
        text(short(item["teaser"], 82), 0, h - 30, w - 4, 13, MUTED, 470, lead=1.14),
    ]
    card = frame(
        item["section"] + " · " + item["title"],
        x,
        y,
        w,
        h,
        layers,
        CLEAR,
        10,
        action,
        initial,
    )
    card["metadata"]["chapterStart"] = item["start"]
    return card


def guide_screens(book, meta, screen):
    pages = chapter_rows(meta)
    root = pages[0]["route"]
    for i, page in enumerate(pages):
        card = page["cards"][0]
        backdrop = [
            picture(card["asset"], 0, 85, 1280, 297),
            rect(
                "Left shade", 0, 85, 1280, 297, gradient("#080A0DEF", "#080A0D00", 270)
            ),
            rect("Bottom shade", 0, 295, 1280, 88, gradient("#10111500", BG)),
        ]
        content = [
            label(book["display"] + "    /    " + page["part"], 54, 115, 820, GOLD),
            text(card["title"], 50, 151, 760, 58, WHITE, 570, True, tracking=-1.9),
            text(card["teaser"], 54, 240, 588, 23, WHITE, 460, lead=1.24),
            text(card["section"], 54, 333, 605, 17, MUTED, 600),
            text("Chapters", 51, 390, 350, 34, WHITE, 680, tracking=-1.2),
            chip("Parts", 931, 390, 83, root + " parts"),
            chip("Contents", 1026, 390, 116, "All sections " + book["id"]),
        ]
        for j, item in enumerate(page["cards"]):
            tile = chapter_tile(
                item,
                54 + 397 * j,
                453,
                377,
                221,
                f"TV episode {book['id']} {item['start']}",
                j == 0,
            )
            tile["metadata"]["episode"] = dict(
                item,
                part=page["part"],
                book=book["display"],
                edition=meta["edition"],
                index=meta["index"],
                wpm=meta["wpm"],
            )
            content.append(tile)
        if i:
            content.append(chip("‹", 840, 390, 39, pages[i - 1]["route"]))
            content[-1]["metadata"]["label"] = "Previous chapters"
        if i + 1 < len(pages):
            content.append(chip("›", 886, 390, 39, pages[i + 1]["route"]))
            content[-1]["metadata"]["label"] = "Next chapters"
        screen(
            page["route"],
            book["display"] + " · " + page["part"],
            "Library",
            content,
            backdrop,
        )
    parts = []
    for part in meta["guide"]["parts"]:
        start = next(p for p in pages if p["part"] == part["name"])
        item = dict(
            start["cards"][0],
            section=f"{len(part['chapters'])} chapters",
            title=part["name"],
        )
        parts.append((item, start["route"]))
    for offset in range(0, len(parts), 3):
        route = root + " parts" + (f" / {1 + offset // 3}" if offset else "")
        ui = [
            label(book["display"], 53, 126, 700, GOLD),
            text(
                "Parts of the book", 49, 172, 1130, 62, WHITE, 550, True, tracking=-1.8
            ),
        ]
        for j, (item, dest) in enumerate(parts[offset : offset + 3]):
            ui.append(chapter_tile(item, 53 + j * 398, 315, 378, 262, dest, j == 0))
        if offset:
            ui.append(
                chip(
                    "Previous",
                    53,
                    630,
                    135,
                    root + " parts" + (f" / {offset // 3}" if offset > 3 else ""),
                )
            )
        if offset + 3 < len(parts):
            ui.append(
                chip("Next", 1090, 630, 120, root + f" parts / {2 + offset // 3}")
            )
        screen(route, book["display"] + " · Parts", "Library", ui)


def feature_rail(book, meta, bookmark):
    pages = chapter_rows(meta)
    index = meta["index"] if bookmark else 0
    page = next(
        (p for p in pages if any(c["start"] <= index < c["end"] for c in p["cards"])),
        pages[0],
    )
    out = [
        text("Chapters", 51, 440, 600, 32, WHITE, 680, tracking=-1),
        chip("Browse all", 1085, 434, 136, "TV contents " + book["id"]),
    ]
    for j, item in enumerate(page["cards"]):
        card = chapter_tile(item, 53 + 397 * j, 490, 377, 198, page["route"])
        card["metadata"]["jumpFocus"] = item["start"]
        out.append(card)
    return out


def extras(book, hero, people, boards, notes, screen):
    from cinematic import tile

    identifier = book["id"]
    art = hero or book.get("art")
    ui = [
        label(book["display"], 54, 148, 825, GOLD),
        text("Inside the book", 51, 194, 1060, 68, WHITE, 540, True, tracking=-2.1),
    ]
    entries = []
    if people:
        entries.append(
            (
                "Explore the cast",
                "Character portraits",
                "Cast " + identifier,
                people[0]["image"],
                "tree",
            )
        )
    if boards:
        entries.append(
            (
                "Chapter recap",
                boards[0]["source"].get("chapter", ""),
                "Board " + boards[0]["id"],
                hero,
                "guide",
            )
        )
    entries.extend(
        [
            (
                "My notes",
                f"{len(notes)} saved",
                "Book notes " + identifier,
                None,
                "note",
            ),
            (
                "Visual boards",
                "Browse this book",
                "Book boards " + identifier,
                None,
                "boards",
            ),
        ]
    )
    width = (1174 - 15 * (len(entries) - 1)) // len(entries)
    for j, (name, detail, dest, image, symbol) in enumerate(entries):
        entry = tile(
            name, detail, 53 + j * (width + 15), width, dest, image, "#354044", symbol
        )
        entry["y"] = 449
        entry["metadata"]["initial"] = j == 0
        ui.append(entry)
    bg = (
        [
            picture(art, 0, 0, 1280, 550),
            rect("Contrast", 0, 0, 1280, 550, gradient("#11131955", BG)),
        ]
        if art
        else []
    )
    screen(
        "Book extras " + identifier,
        book["display"] + " · Inside the book",
        "Library",
        ui,
        bg,
    )
